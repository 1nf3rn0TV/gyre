//! Everything Gyre does through Windows itself: the clipboard, folders, copying with admin rights,
//! the right click menu, starting with Windows, and the tray icon.

use crate::text::Wide;
use anyhow::{anyhow, Context, Result};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// ---------- clipboard ----------

unsafe fn put(format: u32, bytes: &[u8]) -> Result<()> {
    let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
    let p = GlobalLock(h) as *mut u8;
    if p.is_null() {
        return Err(anyhow!("no memory for the clipboard"));
    }
    p.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
    let _ = GlobalUnlock(h);
    SetClipboardData(format, Some(HANDLE(h.0)))?;
    Ok(())
}

fn with_clipboard(f: impl FnOnce() -> Result<()>) -> Result<()> {
    unsafe {
        // another app may be holding it for a moment
        let open = (0..20).any(|i| {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            OpenClipboard(None).is_ok()
        });
        if !open {
            return Err(anyhow!("Another app is using the clipboard"));
        }
        let r = EmptyClipboard().map_err(Into::into).and_then(|_| f());
        let _ = CloseClipboard();
        r
    }
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

pub fn copy_text(s: &str) -> Result<()> {
    with_clipboard(|| unsafe { put(13, &utf16(s)) })
}

pub fn paste_text() -> Option<String> {
    unsafe {
        OpenClipboard(None).ok()?;
        let text = GetClipboardData(13).ok().and_then(|h| {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let max = GlobalSize(g) / 2;
            let s = std::slice::from_raw_parts(p, max);
            let s = String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(max)]);
            let _ = GlobalUnlock(g);
            Some(s)
        });
        let _ = CloseClipboard();
        text
    }
}

/// Put files on the clipboard, so they can be pasted in a folder or a chat.
pub fn copy_files(files: &[PathBuf]) -> Result<()> {
    let mut b: Vec<u8> = Vec::new();
    // DROPFILES: where the names start, a point, a flag, and "names are wide"
    for v in [20u32, 0, 0, 0, 1] {
        b.extend(v.to_le_bytes());
    }
    for f in files {
        b.extend(utf16(&f.to_string_lossy()));
    }
    b.extend([0, 0]);
    with_clipboard(|| unsafe { put(15, &b) })
}

// ---------- folders ----------

/// COM for the length of a scope. Shell windows need it on their own thread.
struct Com;
impl Com {
    fn new() -> Com {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Com
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

pub fn pick_folder(button: &str) -> Result<Option<PathBuf>> {
    let _com = Com::new();
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
        d.SetOkButtonLabel(&HSTRING::from(button))?;
        d.SetTitle(&HSTRING::from("Gyre"))?;
        match d.Show(None) {
            Ok(()) => {}
            Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => return Ok(None),
            Err(e) => return Err(e.into()),
        }
        let name = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(name.to_string()?);
        CoTaskMemFree(Some(name.0 as _));
        Ok(Some(path))
    }
}
use windows::core::HRESULT;

/// Copy or move files the way Explorer does it: with its progress window, its "file already exists" question,
/// its undo, and its own admin prompt when the folder is protected. False when the person said no.
pub fn transfer(files: &[PathBuf], to: &Path, moving: bool, new_name_if_taken: bool) -> Result<bool> {
    let _com = Com::new();
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        let mut flags = FOF_NOCONFIRMMKDIR | FOF_ALLOWUNDO;
        if new_name_if_taken {
            flags |= FOF_RENAMEONCOLLISION;
        }
        op.SetOperationFlags(flags | FOFX_SHOWELEVATIONPROMPT | FOFX_ADDUNDORECORD)?;
        let item = |p: &Path| -> Result<IShellItem> { Ok(SHCreateItemFromParsingName(Wide::new(p).ptr(), None::<&IBindCtx>)?) };
        let dir = item(to)?;
        for f in files {
            if moving {
                op.MoveItem(&item(f)?, &dir, PCWSTR::null(), None)?;
            } else {
                op.CopyItem(&item(f)?, &dir, PCWSTR::null(), None)?;
            }
        }
        match op.PerformOperations() {
            Ok(()) => {}
            // cancelled by the person, in one of the ways the shell says so
            Err(e) if [0x8027_0000u32, 0x8007_04C7].contains(&(e.code().0 as u32)) => return Ok(false),
            Err(e) => return Err(e.into()),
        }
        Ok(!op.GetAnyOperationsAborted()?.as_bool())
    }
}

/// Open the folder a file is in, with the file selected.
pub fn reveal(file: &Path) {
    let arg = format!("/select,\"{}\"", file.display());
    let _ = std::process::Command::new("explorer.exe").raw_arg(arg).spawn();
}

pub fn open(path: &str) {
    unsafe { ShellExecuteW(None, w!("open"), Wide::new(path).ptr(), None, None, SW_SHOWNORMAL) };
}

pub fn terminal(dir: &Path) -> Result<()> {
    const NEW_CONSOLE: u32 = 0x10;
    let wt = std::process::Command::new("wt.exe").arg("-d").arg(dir).spawn();
    if wt.is_err() {
        std::process::Command::new("powershell.exe").current_dir(dir).creation_flags(NEW_CONSOLE).spawn()?;
    }
    Ok(())
}

// ---------- text in pictures ----------

/// The windows crate keeps pointers into Windows' text reader for good, so COM must stay loaded once it is used:
/// shut down in between, those pointers lead nowhere. This also lets any thread read text.
fn keep_com() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = unsafe { CoIncrementMTAUsage() };
    });
}

pub fn can_read_text() -> bool {
    static YES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *YES.get_or_init(|| {
        keep_com();
        std::thread::spawn(|| windows::Media::Ocr::OcrEngine::TryCreateFromUserProfileLanguages().is_ok()).join().unwrap_or(false)
    })
}

/// Windows' own text recognition. Nothing leaves this PC.
pub fn read_text(file: &Path) -> Result<String> {
    use windows::Graphics::Imaging::*;
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::*;
    keep_com();
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().context("Windows has no text recognition for your language")?;
    let img = gyre_engines::native::open(file)?;
    let max = OcrEngine::MaxImageDimension()?;
    let img = if img.width().max(img.height()) > max { img.resize(max, max, image::imageops::FilterType::Triangle) } else { img };
    // small text reads much better when it is enlarged
    let img = if img.width().max(img.height()) < 1000 { img.resize(img.width() * 2, img.height() * 2, image::imageops::FilterType::CatmullRom) } else { img };
    let px = img.to_rgba8();
    let bgra: Vec<u8> = px.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    let writer = DataWriter::new()?;
    writer.WriteBytes(&bgra)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Bgra8, px.width() as i32, px.height() as i32)?;
    let found = engine.RecognizeAsync(&bitmap)?.join()?;
    let lines: Vec<String> = found.Lines()?.into_iter().filter_map(|l| l.Text().ok()).map(|t| t.to_string()).collect();
    Ok(lines.join("\r\n"))
}

// ---------- right click menu and starting with Windows ----------

/// Written for this user only, so no admin rights are needed.
const MENU: &str = r"Software\Classes\*\shell\Gyre";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn reg_set(path: &str, name: &str, value: &str) -> Result<()> {
    let data = utf16(value);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, Wide::new(path).ptr(), Wide::new(name).ptr(), REG_SZ.0, Some(data.as_ptr() as _), data.len() as u32).ok()? };
    Ok(())
}

fn reg_get(path: &str, name: &str) -> Option<String> {
    let mut buf = vec![0u16; 2048];
    let mut n = (buf.len() * 2) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, Wide::new(path).ptr(), Wide::new(name).ptr(), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut n)).ok().ok()? };
    buf.truncate((n as usize / 2).saturating_sub(1));
    Some(String::from_utf16_lossy(&buf))
}

fn exe() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default().trim_start_matches(r"\\?\").to_string()
}

fn menu_command(exe: &str) -> String {
    format!("\"{exe}\" --open \"%1\"")
}
fn run_command(exe: &str) -> String {
    format!("\"{exe}\" --quiet")
}

pub fn in_menu() -> bool {
    reg_get(&format!(r"{MENU}\command"), "") == Some(menu_command(&exe()))
}

pub fn set_menu(on: bool) -> Result<()> {
    if on {
        let e = exe();
        reg_set(MENU, "", "Open in Gyre")?;
        reg_set(MENU, "Icon", &format!("\"{e}\",0"))?;
        // one entry for the whole selection, up to 100 files
        reg_set(MENU, "MultiSelectModel", "Player")?;
        reg_set(&format!(r"{MENU}\command"), "", &menu_command(&e))?;
    } else {
        let gone = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, Wide::new(MENU).ptr()) };
        if gone != ERROR_FILE_NOT_FOUND {
            gone.ok()?;
        }
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    Ok(())
}

pub fn at_start() -> bool {
    reg_get(RUN, "Gyre") == Some(run_command(&exe()))
}

pub fn set_at_start(on: bool) -> Result<()> {
    if on {
        return reg_set(RUN, "Gyre", &run_command(&exe()));
    }
    let gone = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, Wide::new(RUN).ptr(), w!("Gyre")) };
    if gone != ERROR_FILE_NOT_FOUND {
        gone.ok()?;
    }
    Ok(())
}

/// Takes everything Gyre added to Windows out again. Settings and skins stay until their folder is deleted.
pub fn remove() -> Result<()> {
    set_menu(false)?;
    set_at_start(false)
}

/// Gyre can be moved to another folder. If the old place is gone, the entries follow to the new one.
/// An entry of another Gyre that is still there is left alone.
pub fn follow_exe() {
    let lost = |v: Option<String>| v.and_then(|v| Some(!Path::new(v.strip_prefix('"')?.split('"').next()?).exists())).unwrap_or(false);
    if lost(reg_get(&format!(r"{MENU}\command"), "")) {
        let _ = set_menu(true);
    }
    if lost(reg_get(RUN, "Gyre")) {
        let _ = set_at_start(true);
    }
}

// ---------- tray ----------

pub const WM_TRAY: u32 = WM_APP + 30;

fn note(hwnd: HWND, tip: &str) -> NOTIFYICONDATAW {
    let mut n = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: WM_TRAY,
        hIcon: icon(true),
        ..Default::default()
    };
    for (o, c) in n.szTip.iter_mut().zip(tip.encode_utf16().take(120)) {
        *o = c;
    }
    n.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    n
}

pub fn icon(small: bool) -> HICON {
    unsafe {
        let size = GetSystemMetrics(if small { SM_CXSMICON } else { SM_CXICON });
        let me: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        let own = LoadImageW(Some(me), PCWSTR(1 as _), IMAGE_ICON, size, size, LR_SHARED);
        own.map(|h| HICON(h.0)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default()
    }
}

pub fn tray(hwnd: HWND, paused: bool) {
    let n = note(hwnd, if paused { "Gyre is paused" } else { "Gyre: hold a file, then press Shift" });
    unsafe {
        if !Shell_NotifyIconW(NIM_MODIFY, &n).as_bool() {
            let _ = Shell_NotifyIconW(NIM_ADD, &n);
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &n);
        }
    }
}

pub fn remove_tray(hwnd: HWND) {
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &note(hwnd, "")) };
}

pub enum Pick {
    Open,
    Pause,
    Menu,
    Start,
    Skins,
    Quit,
}

/// Follow the dark or light mode of Windows in the tray menu. These two calls have no official name,
/// so they are only used when they are where they have been since Windows 10 1903.
fn dark_menus() {
    unsafe {
        let Ok(ux) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        let at = |n: usize| GetProcAddress(ux, windows::core::PCSTR(n as _));
        if let (Some(set), Some(flush)) = (at(135), at(136)) {
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            set(1);
            flush();
        }
    }
}

pub fn tray_menu(hwnd: HWND, paused: bool) -> Option<Pick> {
    dark_menus();
    unsafe {
        let m = CreatePopupMenu().ok()?;
        let tick = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        let add = |id: usize, name: PCWSTR, on: bool| AppendMenuW(m, MF_STRING | tick(on), id, name);
        let line = || AppendMenuW(m, MF_SEPARATOR, 0, None);
        let _ = add(1, w!("Open Gyre"), false);
        let _ = SetMenuDefaultItem(m, 1, 0);
        let _ = add(5, w!("Skins folder"), false);
        let _ = line();
        let _ = add(3, w!("Right click menu"), in_menu());
        let _ = add(4, w!("Start with Windows"), at_start());
        let _ = add(2, w!("Pause"), paused);
        let _ = line();
        let _ = add(6, w!("Quit"), false);
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // without this the menu stays open when you click elsewhere
        let _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, p.x, p.y, None, hwnd, None);
        let _ = DestroyMenu(m);
        match picked.0 {
            1 => Some(Pick::Open),
            2 => Some(Pick::Pause),
            3 => Some(Pick::Menu),
            4 => Some(Pick::Start),
            5 => Some(Pick::Skins),
            6 => Some(Pick::Quit),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_survive_spaces_in_the_path() {
        assert_eq!(menu_command(r"C:\Program Files\Gyre\gyre.exe"), r#""C:\Program Files\Gyre\gyre.exe" --open "%1""#);
        assert_eq!(run_command(r"C:\a b\gyre.exe"), r#""C:\a b\gyre.exe" --quiet"#);
    }

    #[test]
    fn registry_values_come_back_as_written() {
        let path = format!(r"Software\Gyre\test-{}", std::process::id());
        reg_set(&path, "", "héllo \"x\" %1").unwrap();
        assert_eq!(reg_get(&path, "").as_deref(), Some("héllo \"x\" %1"));
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, Wide::new(&path).ptr()).ok().unwrap() };
        assert_eq!(reg_get(&path, ""), None);
    }

    #[test]
    fn copying_into_a_folder_gives_a_new_name_when_taken() {
        let d = std::env::temp_dir().join(format!("gyre-transfer-{}", std::process::id()));
        std::fs::create_dir_all(d.join("to")).unwrap();
        std::fs::write(d.join("a.txt"), "new").unwrap();
        std::fs::write(d.join("to/a.txt"), "old").unwrap();
        let to = d.join("to");
        let files = vec![d.join("a.txt")];
        let ok = std::thread::spawn(move || transfer(&files, &to, false, true)).join().unwrap().unwrap();
        assert!(ok);
        assert_eq!(std::fs::read_to_string(d.join("to/a.txt")).unwrap(), "old");
        assert_eq!(std::fs::read_dir(d.join("to")).unwrap().count(), 2);
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Other tests keep COM loaded and would hide a reader that is gone too early, so this one gets a process of its own.
    #[test]
    fn text_reading_works_with_nothing_else_loaded() {
        let me = std::env::current_exe().unwrap();
        let end = std::process::Command::new(me).args(["--exact", "shell::tests::reads_text_from_a_picture"]).output().unwrap();
        assert!(end.status.success(), "{}: {}", end.status, String::from_utf8_lossy(&end.stdout));
    }

    #[test]
    fn reads_text_from_a_picture() {
        if !can_read_text() {
            return;
        }
        // drawn with the app's own text engine, so no picture has to be stored
        let gpu = crate::gpu::Gpu::new().unwrap();
        let text = crate::text::Text::new().unwrap();
        let t = gpu.texture(640, 160).unwrap();
        let c = crate::gpu::Canvas::on(&gpu, &t).unwrap();
        gpu.clear(&c, [1.0; 4]);
        unsafe {
            gpu.d2d.SetTarget(&c.bitmap);
            gpu.d2d.BeginDraw();
            text.line("Holiday 2026", "Segoe UI", 64.0, 400.0, 620.0, false).unwrap().draw(&gpu.d2d, 40.0, 30.0, [0.0; 3], 1.0);
            gpu.d2d.EndDraw(None, None).unwrap();
        }
        let (px, w, h) = gpu.read(&t).unwrap();
        let p = std::env::temp_dir().join(format!("gyre-ocr-{}.png", std::process::id()));
        image::save_buffer(&p, &px, w, h, image::ColorType::Rgba8).unwrap();
        let got = read_text(&p).unwrap();
        std::fs::remove_file(p).unwrap();
        assert!(got.contains("Holiday") && got.contains("2026"), "{got}");
    }
}
