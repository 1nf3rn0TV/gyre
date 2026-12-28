//! Everything Gyre does through Windows itself: the clipboard, folders, copying with admin rights,
//! the right click menu, starting with Windows, and the tray icon.

use crate::package;
use crate::text::Wide;
use crate::words::tr;
use anyhow::{anyhow, Result};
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

pub unsafe fn put(format: u32, bytes: &[u8]) -> Result<()> {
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

pub fn with_clipboard(f: impl FnOnce() -> Result<()>) -> Result<()> {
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
    let b = dropped(files);
    with_clipboard(|| unsafe { put(15, &b) })
}

/// A list of files the way Windows hands it around.
pub fn dropped(files: &[PathBuf]) -> Vec<u8> {
    let mut b: Vec<u8> = Vec::new();
    // DROPFILES: where the names start, a point, a flag, and "names are wide"
    for v in [20u32, 0, 0, 0, 1] {
        b.extend(v.to_le_bytes());
    }
    for f in files {
        b.extend(utf16(&f.to_string_lossy()));
    }
    b.extend([0, 0]);
    b
}

// ---------- folders ----------

/// COM for the length of a scope. Shell windows need it on their own thread.
pub struct Com;
impl Com {
    pub fn new() -> Com {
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

// ---------- right click menu and starting with Windows ----------

/// Written for this user only, so no admin rights are needed.
const MENU: &str = r"Software\Classes\*\shell\Gyre";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn reg_set(path: &str, name: &str, value: &str) -> Result<()> {
    let data = utf16(value);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, Wide::new(path).ptr(), Wide::new(name).ptr(), REG_SZ.0, Some(data.as_ptr() as _), data.len() as u32).ok()? };
    Ok(())
}

/// Many texts at once. Those of one key stand together, so each key is opened once.
pub fn reg_set_all(all: &[(String, &'static str, String)]) -> Result<()> {
    let mut at = 0;
    while at < all.len() {
        let end = all[at..].iter().position(|x| x.0 != all[at].0).map_or(all.len(), |n| at + n);
        unsafe {
            let mut k = HKEY::default();
            RegCreateKeyExW(HKEY_CURRENT_USER, Wide::new(&all[at].0).ptr(), None, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut k, None).ok()?;
            let r = all[at..end].iter().try_for_each(|(_, name, value)| match value.parse::<u32>() {
                // the one thing in a menu that has to be a number
                Ok(n) if *name == "CommandFlags" => RegSetValueExW(k, Wide::new(name).ptr(), None, REG_DWORD, Some(&n.to_le_bytes())).ok(),
                _ => RegSetValueExW(k, Wide::new(name).ptr(), None, REG_SZ, Some(&utf16(value))).ok(),
            });
            let _ = RegCloseKey(k);
            r?;
        }
        at = end;
    }
    Ok(())
}

pub fn reg_set_number(path: &str, name: &str, value: u32) -> Result<()> {
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, Wide::new(path).ptr(), Wide::new(name).ptr(), REG_DWORD.0, Some(&value as *const u32 as _), 4).ok()? };
    Ok(())
}

pub fn reg_get(path: &str, name: &str) -> Option<String> {
    reg_read(HKEY_CURRENT_USER, path, name)
}

/// A text of any length exactly as it stands there, and whether Windows fills in names such as %USERPROFILE%.
/// `None` when there is no such value; anything else that goes wrong is an error, so nobody writes over what they could not read.
pub fn reg_raw(path: &str, name: &str) -> Result<Option<(String, bool)>> {
    let (p, n) = (Wide::new(path), Wide::new(name));
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
    let (mut size, mut kind) = (0u32, REG_VALUE_TYPE(0));
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, p.ptr(), n.ptr(), flags, Some(&mut kind), None, Some(&mut size)) };
    if r == ERROR_FILE_NOT_FOUND { return Ok(None); }
    r.ok()?;
    let mut buf = vec![0u16; size as usize / 2 + 2];
    size = (buf.len() * 2) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, p.ptr(), n.ptr(), flags, Some(&mut kind), Some(buf.as_mut_ptr() as _), Some(&mut size)).ok()? };
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    Ok(Some((String::from_utf16(&buf[..end])?, kind == REG_EXPAND_SZ)))
}

pub fn reg_set_raw(path: &str, name: &str, value: &str, fills_in: bool) -> Result<()> {
    let data = utf16(value);
    let kind = if fills_in { REG_EXPAND_SZ } else { REG_SZ };
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, Wide::new(path).ptr(), Wide::new(name).ptr(), kind.0, Some(data.as_ptr() as _), (data.len()) as u32).ok()? };
    Ok(())
}

/// Tell running programs, so a new console knows the change at once.
pub fn environment_changed() {
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("Environment").0 as isize), SMTO_ABORTIFHUNG, 2000, None) };
}

pub fn reg_machine(path: &str, name: &str) -> Option<String> {
    reg_read(HKEY_LOCAL_MACHINE, path, name)
}

pub fn reg_remove(path: &str) -> Result<()> {
    let gone = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, Wide::new(path).ptr()) };
    if gone != ERROR_FILE_NOT_FOUND {
        gone.ok()?;
    }
    Ok(())
}

fn reg_read(root: HKEY, path: &str, name: &str) -> Option<String> {
    let mut buf = vec![0u16; 2048];
    let mut n = (buf.len() * 2) as u32;
    unsafe { RegGetValueW(root, Wide::new(path).ptr(), Wide::new(name).ptr(), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut n)).ok().ok()? };
    buf.truncate((n as usize / 2).saturating_sub(1));
    Some(String::from_utf16_lossy(&buf))
}

/// A text of any length, empty when there is none.
pub fn reg_long(path: &str, name: &str) -> String {
    reg_raw(path, name).ok().flatten().map(|v| v.0).unwrap_or_default()
}

/// Take a key away when nothing is in it.
pub fn reg_tidy(path: &str) {
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, Wide::new(path).ptr(), None, KEY_READ, &mut k).is_err() { return; }
        let (mut keys, mut values) = (1u32, 1u32);
        let r = RegQueryInfoKeyW(k, None, None, None, Some(&mut keys), None, None, Some(&mut values), None, None, None, None);
        let _ = RegCloseKey(k);
        if r.is_ok() && keys == 0 && values == 0 { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, Wide::new(path).ptr()); }
    }
}

pub fn menus_changed() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

pub fn exe() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default().trim_start_matches(r"\\?\").to_string()
}

fn menu_command(exe: &str) -> String {
    format!("\"{exe}\" --open \"%1\"")
}
fn run_command(exe: &str) -> String {
    format!("\"{exe}\" --quiet")
}

pub fn in_menu() -> bool {
    if package::is() { return package::in_menu(); }
    reg_get(&format!(r"{MENU}\command"), "") == Some(menu_command(&exe()))
}

/// Whether some Gyre is in the menu, not just this one.
pub fn menu_of_something() -> bool {
    reg_get(&format!(r"{MENU}\command"), "").is_some()
}
pub fn starts_something() -> bool {
    reg_get(RUN, "Gyre").is_some()
}

pub fn set_menu(on: bool) -> Result<()> {
    if package::is() { return package::set_menu(on); }
    crate::explorer::set_of(&exe(), on)
}

pub fn at_start() -> bool {
    if package::is() { return package::at_start(); }
    reg_get(RUN, "Gyre") == Some(run_command(&exe()))
}

pub fn set_at_start(on: bool) -> Result<()> {
    if package::is() { return package::set_at_start(on); }
    set_at_start_of(&exe(), on)
}

pub fn set_at_start_of(e: &str, on: bool) -> Result<()> {
    if on {
        return reg_set(RUN, "Gyre", &run_command(e));
    }
    let gone = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, Wide::new(RUN).ptr(), w!("Gyre")) };
    if gone != ERROR_FILE_NOT_FOUND {
        gone.ok()?;
    }
    Ok(())
}

/// The plain window of Windows, for when Gyre cannot open one of its own.
pub fn say(text: &str) {
    unsafe { MessageBoxW(None, Wide::new(&*crate::words::tr(text)).ptr(), w!("Gyre"), MB_OK | MB_ICONINFORMATION) };
}

/// Links such as gyre://skin/vinyl, for the button "Add to Gyre" on the website.
const LINKS: &str = r"Software\Classes\gyre";

pub fn set_links_of(e: &str) -> Result<()> {
    reg_set(LINKS, "", "URL:Gyre")?;
    reg_set(LINKS, "URL Protocol", "")?;
    reg_set(&format!(r"{LINKS}\DefaultIcon"), "", &format!("\"{e}\",0"))?;
    reg_set(&format!(r"{LINKS}\shell\open\command"), "", &format!("\"{e}\" --link \"%1\""))
}

/// Takes everything Gyre added to Windows out again. Settings and skins stay until their folder is deleted.
pub fn remove() -> Result<()> {
    crate::explorer::set_of("", false)?;
    set_at_start(false)?;
    crate::cli::set_everywhere_of("", false)?;
    reg_remove(LINKS)
}

/// Gyre can be moved to another folder. If the old place is gone, the entries follow to the new one.
/// An entry of another Gyre that is still there is left alone.
pub fn follow_exe() {
    if package::is() { return; }
    let lost = |v: Option<String>| v.and_then(|v| Some(!Path::new(v.strip_prefix('"')?.split('"').next()?).exists())).unwrap_or(false);
    if lost(reg_get(&format!(r"{MENU}\command"), "")) {
        let _ = set_menu(true);
    }
    if lost(reg_get(RUN, "Gyre")) {
        let _ = set_at_start(true);
    }
    if lost(crate::cli::everywhere_exe()) {
        let _ = crate::cli::set_everywhere(true);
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
    Tools,
    Pause,
    Menu,
    Start,
    Skins,
    Shelf,
    Note,
    Float,
    Load,
    Send,
    Phone,
    Codes,
    Undo,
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
        let add = |id: usize, name: &str, on: bool| AppendMenuW(m, MF_STRING | tick(on), id, &HSTRING::from(&*tr(name)));
        let line = || AppendMenuW(m, MF_SEPARATOR, 0, None);
        let _ = add(1, "Open Gyre", false);
        let _ = SetMenuDefaultItem(m, 1, 0);
        let _ = add(15, "Tools", false);
        let _ = add(7, "Shelf", false);
        let _ = add(9, "New sticky note", false);
        for (id, name, what) in [(12, "Download what I copied", "load"), (13, "Send what I copied", "send"), (14, "Connect a phone", "phone")] {
            if !gyre_tools::policy::stops(what) { let _ = add(id, name, false); }
        }
        let _ = add(11, "Float what I copied", false);
        let _ = add(10, "Read a QR code on the screen", false);
        let _ = line();
        let _ = add(8, "Undo last", false);
        let _ = add(5, "Skins folder", false);
        let _ = line();
        let _ = add(3, "Right click menu", in_menu());
        let _ = add(4, "Start with Windows", at_start());
        let _ = add(2, "Pause", paused);
        let _ = line();
        let _ = add(6, "Quit", false);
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
            7 => Some(Pick::Shelf),
            8 => Some(Pick::Undo),
            9 => Some(Pick::Note),
            10 => Some(Pick::Codes),
            11 => Some(Pick::Float),
            12 => Some(Pick::Load),
            13 => Some(Pick::Send),
            14 => Some(Pick::Phone),
            15 => Some(Pick::Tools),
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
}
