//! The desktop around Gyre: what is picked in Explorer, pictures on the clipboard, the bin, sharing, and dragging out.

use crate::text::Wide;
use anyhow::{anyhow, bail, Context, Result};
use image::DynamicImage;
use std::path::{Path, PathBuf};
use windows::core::{implement, w, Interface, Ref, HRESULT, HSTRING, PCSTR, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::GetLongPathNameW;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn item(p: &Path) -> Result<IShellItem> {
    Ok(unsafe { SHCreateItemFromParsingName(Wide::new(p).ptr(), None::<&IBindCtx>)? })
}

unsafe fn taken(p: PWSTR) -> Option<PathBuf> {
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as _));
    s.map(PathBuf::from)
}

// ---------- folders and files ----------

/// "desktop", "downloads", "documents" or "pictures".
pub fn known(name: &str) -> Option<PathBuf> {
    let id = match name {
        "desktop" => &FOLDERID_Desktop,
        "downloads" => &FOLDERID_Downloads,
        "documents" => &FOLDERID_Documents,
        "pictures" => &FOLDERID_Pictures,
        cloud => return crate::clouds::find(cloud),
    };
    unsafe { taken(SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?) }
}

/// Where things land that have no folder of their own yet.
pub fn found_dir() -> PathBuf {
    let own = PathBuf::from(gyre_tools::prefs::get("save.found"));
    if own.is_dir() { own } else { known("downloads").unwrap_or_else(std::env::temp_dir) }
}

fn cancelled(e: &windows::core::Error) -> bool {
    e.code() == HRESULT::from_win32(ERROR_CANCELLED.0)
}

/// Ask for files. `exts` like `["png", "jpg"]`, or empty for any.
pub fn pick_files(title: &str, exts: &[&str], many: bool) -> Result<Vec<PathBuf>> {
    let _com = crate::shell::Com::new();
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetOptions(FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | if many { FOS_ALLOWMULTISELECT } else { Default::default() })?;
        d.SetTitle(&HSTRING::from(title))?;
        let (name, list) = (HSTRING::from(title), HSTRING::from(exts.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";")));
        if !exts.is_empty() {
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(list.as_ptr()) }])?;
        }
        match d.Show(None) {
            Ok(()) => {}
            Err(e) if cancelled(&e) => return Ok(vec![]),
            Err(e) => return Err(e.into()),
        }
        let r = d.GetResults()?;
        Ok((0..r.GetCount()?).filter_map(|i| taken(r.GetItemAt(i).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?)).collect())
    }
}

/// Ask where to save.
pub fn save_as(name: &str, ext: &str) -> Result<Option<PathBuf>> {
    let _com = crate::shell::Com::new();
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetFileName(&HSTRING::from(name))?;
        d.SetDefaultExtension(&HSTRING::from(ext))?;
        match d.Show(None) {
            Ok(()) => Ok(taken(d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?)),
            Err(e) if cancelled(&e) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

pub fn open_with(file: &Path) -> Result<()> {
    let _com = crate::shell::Com::new();
    let f = Wide::new(file);
    let how = OPENASINFO { pcszFile: f.ptr(), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_EXEC | OAIF_HIDE_REGISTRATION };
    match unsafe { SHOpenWithDialog(None, &how) } {
        Err(e) if !cancelled(&e) => Err(e.into()),
        _ => Ok(()),
    }
}

// ---------- the bin ----------

/// Windows asks this before every file. Without room in the bin, or on a drive that has none, it would delete the file
/// for good, so then the answer is no.
#[implement(IFileOperationProgressSink)]
struct OnlyToTheBin;

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for OnlyToTheBin_Impl {
    fn PreDeleteItem(&self, how: u32, _: Ref<IShellItem>) -> windows::core::Result<()> {
        if how & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 { Err(E_ABORT.into()) } else { Ok(()) }
    }
    fn StartOperations(&self) -> windows::core::Result<()> { Ok(()) }
    fn FinishOperations(&self, _: HRESULT) -> windows::core::Result<()> { Ok(()) }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, _: HRESULT, _: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn UpdateProgress(&self, _: u32, _: u32) -> windows::core::Result<()> { Ok(()) }
    fn ResetTimer(&self) -> windows::core::Result<()> { Ok(()) }
    fn PauseTimer(&self) -> windows::core::Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> windows::core::Result<()> { Ok(()) }
}

/// A folder by its whole name. Some programs hand out short ones, such as C:\Users\MYNAME~1.
fn long(p: &Path) -> PathBuf {
    let p = &std::path::absolute(p).unwrap_or_else(|_| p.into());
    let mut b = vec![0u16; 4096];
    let n = unsafe { GetLongPathNameW(Wide::new(p).ptr(), Some(&mut b)) } as usize;
    if n == 0 || n > b.len() { p.to_path_buf() } else { PathBuf::from(String::from_utf16_lossy(&b[..n])) }
}

/// Files go to the bin, never away for good.
pub fn recycle(files: &[PathBuf]) -> Result<()> {
    // Windows only takes whole names with its own kind of slash here
    let files: Vec<PathBuf> = files.iter().map(|f| std::path::absolute(f).unwrap_or_else(|_| f.clone())).collect();
    // shell work wants a thread of its own kind, which the caller may not be
    std::thread::spawn(move || -> Result<()> {
        let _com = crate::shell::Com::new();
        unsafe {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            op.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOFX_RECYCLEONDELETE)?;
            let sink: IFileOperationProgressSink = OnlyToTheBin.into();
            for f in &files {
                op.DeleteItem(&item(f)?, &sink)?;
            }
            let done = op.PerformOperations();
            if op.GetAnyOperationsAborted()?.as_bool() || done.as_ref().is_err_and(|e| e.code() == E_ABORT) {
                bail!("There is no Recycle Bin for {}, so it stays", files.iter().find(|f| f.exists()).and_then(|f| f.file_name()).unwrap_or_default().to_string_lossy());
            }
            done?;
        }
        Ok(())
    })
    .join()
    .unwrap_or_else(|_| Err(anyhow!("The bin could not be used")))
}

/// Take a file out of the bin again, back to where it was. The newest one, when several had that name.
pub fn restore(file: &Path) -> Result<()> {
    let file = file.to_path_buf();
    std::thread::spawn(move || -> Result<()> {
        let _com = crate::shell::Com::new();
        let (dir, name) = (long(file.parent().context("no folder")?), file.file_name().context("no name")?.to_string_lossy().into_owned());
        unsafe {
            let bin: IShellFolder2 = {
                let f: IShellItem = SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
                f.BindToHandler(None::<&IBindCtx>, &BHID_SFObject)?
            };
            let mut list = None;
            bin.EnumObjects(HWND::default(), (SHCONTF_FOLDERS.0 | SHCONTF_NONFOLDERS.0 | SHCONTF_INCLUDEHIDDEN.0) as u32, &mut list).ok()?;
            let list = list.context("The bin is empty")?;
            let mut best: Option<(String, *mut Common::ITEMIDLIST)> = None;
            loop {
                let mut one = [std::ptr::null_mut()];
                let mut n = 0;
                if list.Next(&mut one, Some(&mut n)) != S_OK || n == 0 {
                    break;
                }
                let say = |col: u32| -> Option<String> {
                    let mut d = Common::SHELLDETAILS::default();
                    bin.GetDetailsOf(one[0], col, &mut d).ok()?;
                    let mut b = [0u16; 1024];
                    let mut words = d.str; // the struct is packed, so not in place
                    StrRetToBufW(&mut words, Some(one[0]), &mut b).ok()?;
                    Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]))
                };
                // column 1 is the folder it came from, 2 the day it was deleted. Windows may hide the ending of the name
                let mine = say(1).is_some_and(|d| long(Path::new(&d)) == dir) && say(0).is_some_and(|n| n == name || Some(n.as_str()) == file.file_stem().and_then(|s| s.to_str()));
                let when = say(2).unwrap_or_default();
                if mine {
                    if let Some(old) = best.replace((when, one[0])) {
                        CoTaskMemFree(Some(old.1 as _));
                    }
                } else {
                    CoTaskMemFree(Some(one[0] as _));
                }
            }
            let (_, id) = best.with_context(|| format!("{name} is no longer in the bin"))?;
            let menu: Result<IContextMenu, _> = bin.GetUIObjectOf(HWND::default(), &[id as *const _], None);
            let done = menu.and_then(|m| {
                let go = CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, fMask: 0x400, lpVerb: PCSTR(c"undelete".as_ptr() as _), nShow: SW_HIDE.0, ..Default::default() };
                m.InvokeCommand(&go)
            });
            CoTaskMemFree(Some(id as _));
            done?;
        }
        Ok(())
    })
    .join()
    .unwrap_or_else(|_| Err(anyhow!("The bin could not be used")))
}

// ---------- clipboard ----------

fn png_format() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("PNG")) }
}

pub fn copy_picture(img: &DynamicImage) -> Result<()> {
    let (png, dib) = painted(img)?;
    crate::shell::with_clipboard(|| unsafe {
        crate::shell::put(png_format(), &png)?;
        crate::shell::put(8, &dib)
    })
}

#[cfg(test)]
pub static TAKEN: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(vec![]);

/// These files, and for a single picture the picture as well: chats and folders take the file, Paint and Word the picture.
#[cfg_attr(test, allow(unused_variables, unreachable_code))]
pub fn copy_made(files: &[PathBuf]) -> Result<()> {
    let list = crate::shell::dropped(files);
    let never = gyre_tools::CancelToken::new();
    let img = match files {
        [one] if gyre_tools::kind::kind_of(one) == gyre_tools::kind::Kind::Image => gyre_tools::run::open_picture(one, gyre_tools::Cx { say: &|_| {}, cancel: &never }).ok(),
        _ => None,
    };
    // the tests must not touch what the person at this computer has copied
    #[cfg(test)]
    { *TAKEN.lock().unwrap() = files.to_vec(); return Ok(()); }
    let img = img.filter(|i| i.width() as u64 * i.height() as u64 <= 24_000_000).and_then(|i| painted(&i).ok());
    crate::shell::with_clipboard(|| unsafe {
        crate::shell::put(15, &list)?;
        if let Some((png, dib)) = &img {
            crate::shell::put(png_format(), png)?;
            crate::shell::put(8, dib)?;
        }
        Ok(())
    })
}

/// A picture in the two ways that apps read from the clipboard.
fn painted(img: &DynamicImage) -> Result<(Vec<u8>, Vec<u8>)> {
    let px = img.to_rgba8();
    let (w, h) = px.dimensions();
    let mut png = Vec::new();
    px.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)?;
    // the old kind of picture as well, on white, for apps that know nothing newer
    let mut dib: Vec<u8> = Vec::with_capacity(40 + (w * h * 4) as usize);
    for v in [40u32, w, h, 0x0020_0001, 0, w * h * 4, 2835, 2835, 0, 0] {
        dib.extend(v.to_le_bytes());
    }
    for y in (0..h).rev() {
        for x in 0..w {
            let p = px.get_pixel(x, y);
            let on = |v: u8| ((v as u32 * p[3] as u32 + 255 * (255 - p[3] as u32)) / 255) as u8;
            dib.extend([on(p[2]), on(p[1]), on(p[0]), 255]);
        }
    }
    Ok((png, dib))
}

unsafe fn bytes(format: u32) -> Option<Vec<u8>> {
    let g = HGLOBAL(GetClipboardData(format).ok()?.0);
    let p = GlobalLock(g) as *const u8;
    if p.is_null() {
        return None;
    }
    let v = std::slice::from_raw_parts(p, GlobalSize(g)).to_vec();
    let _ = GlobalUnlock(g);
    Some(v)
}

/// What was copied last.
pub enum Clip {
    Files(Vec<PathBuf>),
    Picture(DynamicImage),
    Text(String),
}

pub fn clipboard() -> Option<Clip> {
    unsafe { OpenClipboard(None).ok()? };
    let got = unsafe {
        let files = GetClipboardData(15).ok().map(|h| dropped(HDROP(h.0))).filter(|f| !f.is_empty());
        let png = || bytes(png_format()).and_then(|b| image::load_from_memory_with_format(&b, image::ImageFormat::Png).ok());
        let dib = || {
            let d = bytes(8)?;
            // a file header in front makes it an ordinary BMP
            let n = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?));
            let bits = n(12)? >> 16;
            let table = if bits <= 8 { 4 * if n(32)? == 0 { 1 << bits } else { n(32)? } } else if n(16)? == 3 && n(0)? == 40 { 12 } else { 0 };
            let mut b = b"BM".to_vec();
            b.extend((14 + d.len() as u32).to_le_bytes());
            b.extend(0u32.to_le_bytes());
            b.extend((14 + n(0)? + table).to_le_bytes());
            b.extend(&d);
            let img = image::load_from_memory_with_format(&b, image::ImageFormat::Bmp).ok()?;
            // many apps leave the clear part empty and mean solid
            let mut px = img.to_rgba8();
            if px.pixels().all(|p| p[3] == 0) {
                px.pixels_mut().for_each(|p| p[3] = 255);
            }
            Some(DynamicImage::ImageRgba8(px))
        };
        files.map(Clip::Files).or_else(|| png().or_else(dib).map(Clip::Picture))
    };
    let _ = unsafe { CloseClipboard() };
    got.or_else(|| crate::shell::paste_text().filter(|t| !t.trim().is_empty()).map(Clip::Text))
}

pub fn dropped(h: HDROP) -> Vec<PathBuf> {
    unsafe {
        let n = DragQueryFileW(h, u32::MAX, None);
        (0..n)
            .map(|i| {
                let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
                let k = DragQueryFileW(h, i, Some(&mut b)) as usize;
                PathBuf::from(String::from_utf16_lossy(&b[..k]))
            })
            .filter(|p| p.exists())
            .collect()
    }
}

/// A name with the time in it, for a picture that never had one.
pub fn named_now(word: &str) -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{word} {}-{:02}-{:02} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Text becomes a file in the folder for found things: a link as a shortcut, anything else as plain text.
pub fn keep_text(t: &str) -> Result<PathBuf> {
    let t = t.trim();
    let dir = found_dir();
    if let Some(l) = link(t) {
        let host = l.split("//").nth(1).unwrap_or(&l).split(['/', '?', '#']).next().unwrap_or("Link").trim_start_matches("www.").to_string();
        let p = gyre_tools::free_name(&dir, &gyre_tools::mail::clean(&host), "url");
        std::fs::write(&p, format!("[InternetShortcut]\r\nURL={l}\r\n"))?;
        return Ok(p);
    }
    let first: String = t.lines().next().unwrap_or("Text").chars().take(40).collect();
    let name = gyre_tools::mail::clean(first.trim());
    let p = gyre_tools::free_name(&dir, if name.is_empty() { "Text" } else { &name }, "txt");
    std::fs::write(&p, t)?;
    Ok(p)
}

/// The address, when the text is nothing but one.
pub fn link(t: &str) -> Option<String> {
    let t = t.trim();
    let web = ["https://", "http://"].iter().any(|s| t.len() > s.len() && t.get(..s.len()).is_some_and(|h| h.eq_ignore_ascii_case(s)));
    (web && !t.contains(char::is_whitespace)).then(|| t.to_string())
}

pub fn keep_picture(img: &DynamicImage) -> Result<PathBuf> {
    let dir = known("pictures").map(|p| p.join("Screenshots")).filter(|p| p.is_dir()).unwrap_or_else(found_dir);
    let p = gyre_tools::free_name(&dir, &named_now("Screenshot"), "png");
    img.save(&p)?;
    Ok(p)
}

// ---------- what is picked in Explorer ----------

/// The files picked in the Explorer window in front, or on the desktop.
pub fn selection() -> Vec<PathBuf> {
    unsafe { picked() }.unwrap_or_default()
}

unsafe fn picked() -> Result<Vec<PathBuf>> {
    let front = GetForegroundWindow();
    let list: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
    let browser = |d: IDispatch| -> Result<IShellBrowser> { Ok(d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?) };
    let class = crate::overlay::class_of(front);
    let mut found = None;
    if class == "Progman" || class == "WorkerW" {
        let mut h = 0;
        found = list.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH).ok().and_then(|d| browser(d).ok());
    } else {
        // Windows 11 has tabs: several shell windows share one frame, and only the first tab window inside is shown
        let tab = FindWindowExW(Some(front), None, w!("ShellTabWindowClass"), None).ok();
        for i in 0..list.Count()? {
            let Ok(d) = list.Item(&VARIANT::from(i)) else { continue };
            if d.cast::<IWebBrowserApp>().and_then(|b| b.HWND()).is_ok_and(|h| h.0 == front.0 as isize) {
                if let Ok(b) = browser(d) {
                    if tab.is_none() || b.GetWindow().ok() == tab {
                        found = Some(b);
                        break;
                    }
                }
            }
        }
    }
    let view: IFolderView = found.context("no Explorer in front")?.QueryActiveShellView()?.cast()?;
    let items: IShellItemArray = view.Items(SVGIO_SELECTION)?;
    Ok((0..items.GetCount()?).filter_map(|i| taken(items.GetItemAt(i).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?)).collect())
}

// ---------- dragging out ----------

/// Let the person drag these files out of a Gyre window. Comes back when they let go. True when they were moved.
pub fn drag_out(hwnd: HWND, files: &[PathBuf]) -> Result<bool> {
    unsafe {
        let ids: Vec<*mut Common::ITEMIDLIST> = files.iter().map(|f| ILCreateFromPathW(Wide::new(f).ptr())).filter(|i| !i.is_null()).collect();
        let list: Vec<*const Common::ITEMIDLIST> = ids.iter().map(|i| *i as *const _).collect();
        let data = SHCreateShellItemArrayFromIDLists(&list).and_then(|a| a.BindToHandler::<_, IDataObject>(None::<&IBindCtx>, &BHID_DataObject));
        ids.iter().for_each(|i| ILFree(Some(*i)));
        let r = SHDoDragDrop(Some(hwnd), &data?, None::<&IDropSource>, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK)?;
        Ok(r == DROPEFFECT_MOVE)
    }
}

// ---------- Windows' own share window ----------

pub fn share(hwnd: HWND, files: &[PathBuf]) -> Result<()> {
    use windows::ApplicationModel::DataTransfer::*;
    use windows::Foundation::TypedEventHandler;
    use windows::Storage::{IStorageItem, StorageFile, StorageFolder};
    use windows_collections::IIterable;
    let interop: IDataTransferManagerInterop = windows::core::factory::<DataTransferManager, IDataTransferManagerInterop>()?;
    let m: DataTransferManager = unsafe { interop.GetForWindow(hwnd)? };
    let title = crate::jobs::title(files);
    let files = files.to_vec();
    /// Files of Windows' storage may be used from every thread.
    struct Items(Vec<Option<IStorageItem>>);
    unsafe impl Send for Items {}
    impl Items {
        fn list(&self) -> IIterable<IStorageItem> {
            self.0.clone().into()
        }
    }
    let items = std::thread::spawn(move || -> Result<Items> {
        files
            .iter()
            .map(|f| {
                let h = HSTRING::from(f.as_path());
                Ok(Some(if f.is_dir() { StorageFolder::GetFolderFromPathAsync(&h)?.join()?.cast()? } else { StorageFile::GetFileFromPathAsync(&h)?.join()?.cast()? }))
            })
            .collect::<Result<_>>()
            .map(Items)
    })
    .join()
    .unwrap_or_else(|_| Err(anyhow!("Windows could not open the file for sharing")))?;
    m.DataRequested(&TypedEventHandler::new(move |_, a: windows::core::Ref<DataRequestedEventArgs>| {
        if let Some(a) = a.as_ref() {
            let d = a.Request()?.Data()?;
            d.Properties()?.SetTitle(&HSTRING::from(&title))?;
            d.SetStorageItemsReadOnly(&items.list())?;
        }
        Ok(())
    }))?;
    unsafe { interop.ShowShareUIForWindow(hwnd)? };
    Ok(())
}

// ---------- the old right click menu of Windows 11 ----------

const CLASSIC: &str = r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32";

pub fn windows_11() -> bool {
    crate::shell::reg_machine(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|b| b.parse::<u32>().ok()).is_some_and(|b| b >= 22000)
}

pub fn classic_menu() -> bool {
    crate::shell::reg_get(CLASSIC, "").is_some()
}

/// Shown after Explorer starts again, which the caller asks about.
pub fn set_classic_menu(on: bool) -> Result<()> {
    if on { crate::shell::reg_set(CLASSIC, "", "") } else { crate::shell::reg_remove(CLASSIC.trim_end_matches(r"\InprocServer32")) }
}

pub fn high_contrast() -> bool {
    use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    let mut h = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, Some(&mut h as *mut _ as _), Default::default()) }.is_ok() && h.dwFlags.contains(HCF_HIGHCONTRASTON)
}

/// Windows' own colours for text and paper, for people who need strong contrast.
pub fn system_colours() -> ([f32; 3], [f32; 3]) {
    use windows::Win32::Graphics::Gdi::*;
    let c = |i| {
        let v = unsafe { GetSysColor(i) };
        [v & 255, v >> 8 & 255, v >> 16 & 255].map(|v| v as f32 / 255.0)
    };
    (c(COLOR_WINDOWTEXT), c(COLOR_WINDOW))
}

/// How long nobody has touched the mouse or the keyboard.
pub fn away() -> std::time::Duration {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let ok = unsafe { GetLastInputInfo(&mut i) }.as_bool();
    std::time::Duration::from_millis(if ok { unsafe { GetTickCount() }.wrapping_sub(i.dwTime) as u64 } else { 0 })
}

/// What this PC really has, also when this Gyre was made for the other kind.
pub fn processor() -> &'static str {
    use windows::Win32::System::SystemInformation::{IMAGE_FILE_MACHINE, IMAGE_FILE_MACHINE_ARM64};
    use windows::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
    let (mut here, mut real) = (IMAGE_FILE_MACHINE::default(), IMAGE_FILE_MACHINE::default());
    let ok = unsafe { IsWow64Process2(GetCurrentProcess(), &mut here, Some(&mut real)) }.is_ok();
    if ok && real == IMAGE_FILE_MACHINE_ARM64 { "arm64" } else { "x64" }
}

/// Whose signature is in this file. None when it has none, or one that Windows does not trust.
pub fn signer(file: &Path) -> Option<String> {
    use windows::Win32::Security::Cryptography::{CertGetNameStringW, CERT_NAME_SIMPLE_DISPLAY_TYPE};
    use windows::Win32::Security::WinTrust::*;
    let name = crate::text::Wide::new(file);
    let mut info = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: name.ptr(), ..Default::default() };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut info },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    let mut what = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    unsafe {
        let good = WinVerifyTrust(HWND::default(), &mut what, &mut data as *mut _ as _) == 0;
        let mut out = None;
        if good {
            let p = WTHelperProvDataFromStateData(data.hWVTStateData);
            let s = if p.is_null() { std::ptr::null_mut() } else { WTHelperGetProvSignerFromChain(p, 0, false, 0) };
            if !s.is_null() && (*s).csCertChain > 0 && !(*s).pasCertChain.is_null() {
                let mut buf = [0u16; 256];
                let n = CertGetNameStringW((*(*s).pasCertChain).pCert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut buf));
                out = Some(String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)])).filter(|t| !t.is_empty());
            }
        }
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND::default(), &mut what, &mut data as *mut _ as _);
        out
    }
}

#[cfg(test)]
mod signed {
    #[test]
    fn a_signature_is_found_where_there_is_one() {
        // a file of Edge carries its signature inside; ours has none
        let edge = std::path::Path::new(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe");
        if edge.exists() {
            assert_eq!(super::signer(edge).as_deref(), Some("Microsoft Corporation"));
        }
        assert_eq!(super::signer(&std::env::current_exe().unwrap()), None);
        assert!(["x64", "arm64"].contains(&super::processor()));
    }
}

#[cfg(test)]
mod bin {
    use super::*;
    use windows::Win32::Storage::FileSystem::GetShortPathNameW;

    #[test]
    fn a_file_named_by_a_short_path_comes_back() {
        let d = std::env::temp_dir().join(format!("Gyre folder with a long name {}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut b = vec![0u16; 1024];
        let n = unsafe { GetShortPathNameW(Wide::new(&*d).ptr(), Some(&mut b)) } as usize;
        // drives without short names give the long one back, which has to work as well
        let short = PathBuf::from(String::from_utf16_lossy(&b[..n]));
        let f = short.join(format!("note {}.txt", std::process::id()));
        std::fs::write(&f, "keep me").unwrap();
        recycle(std::slice::from_ref(&f)).unwrap();
        assert!(!f.exists());
        restore(&f).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "keep me");
        std::fs::remove_dir_all(d).unwrap();
    }
}

/// Install fonts for this person only, as Windows does without admin rights.
pub fn install_fonts(files: &[PathBuf]) -> Result<usize> {
    use windows::Win32::Graphics::Gdi::AddFontResourceW;
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Windows has no folder for fonts")?).join("Microsoft\\Windows\\Fonts");
    std::fs::create_dir_all(&dir)?;
    for f in files {
        let name = gyre_tools::font::full_name(f)?;
        let to = dir.join(f.file_name().context("no name")?);
        if to != *f { std::fs::copy(f, &to)?; }
        let kind = if gyre_tools::kind::ext_of(f) == "otf" { "OpenType" } else { "TrueType" };
        crate::shell::reg_set("Software\\Microsoft\\Windows NT\\CurrentVersion\\Fonts", &format!("{name} ({kind})"), &to.display().to_string())?;
        if unsafe { AddFontResourceW(&HSTRING::from(to.as_path())) } == 0 { anyhow::bail!("Windows does not take this font") }
    }
    // apps that listen show it at once
    unsafe { let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_FONTCHANGE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None); }
    Ok(files.len())
}
