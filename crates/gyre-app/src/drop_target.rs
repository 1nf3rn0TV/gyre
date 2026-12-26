//! From Clementine (MIT, Copyright (c) 2026 Tejas Lamba), see NOTICE.md. Gyre's changes: the drop effect is one the
//! source allows, percent-encoded names may hold any letter, and the Explorer selection search was left out.
//!
//! COM `IDropTarget` (`CF_HDROP` + `CF_UNICODETEXT` `file://` URI support for VS Code / Cursor / IDEs)
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{HWND, POINTL, S_OK};
use windows_sys::Win32::System::Com::{FORMATETC, STGMEDIUM};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Ole::*;
use windows_sys::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_ENTER: u32 = WM_APP + 10;
pub const WM_APP_DROP: u32 = WM_APP + 12;
pub const WM_APP_LEAVE: u32 = WM_APP + 13;

pub static PATHS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static TARGET: AtomicUsize = AtomicUsize::new(0);
static ALLOWED: AtomicU32 = AtomicU32::new(0);

#[repr(C)]
struct Vtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    enter: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, POINTL, *mut u32) -> HRESULT,
    over: unsafe extern "system" fn(*mut c_void, u32, POINTL, *mut u32) -> HRESULT,
    leave: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    drop: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, POINTL, *mut u32) -> HRESULT,
}
#[repr(C)]
struct Obj(*const Vtbl);
unsafe impl Sync for Obj {}

const IID_UNKNOWN: GUID = GUID { data1: 0, data2: 0, data3: 0, data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
const IID_DROPTARGET: GUID = GUID { data1: 0x122, data2: 0, data3: 0, data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };

fn same(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

static VTBL: Vtbl = Vtbl { qi, add_ref, release, enter, over, leave, drop };
static OBJ: Obj = Obj(&VTBL);

unsafe extern "system" fn qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let g = &*iid;
    if same(g, &IID_UNKNOWN) || same(g, &IID_DROPTARGET) {
        *out = this;
        S_OK
    } else {
        *out = std::ptr::null_mut();
        0x80004002u32 as i32
    }
}
unsafe extern "system" fn add_ref(_: *mut c_void) -> u32 {
    1
}
unsafe extern "system" fn release(_: *mut c_void) -> u32 {
    1
}

fn post(msg: u32, p: POINTL) {
    unsafe { PostMessageW(TARGET.load(Relaxed) as HWND, msg, p.x as isize as usize, p.y as isize) };
}

/// Parses `"file:///c%3A/dir/a%20b.png"` or quoted/plain path lines from VS Code / Cursor / IDEs.
pub fn parse_dropped_line(line: &str) -> Option<PathBuf> {
    let s = line.trim().trim_matches(|c| c == '"' || c == '\'');
    if s.is_empty() || s.starts_with('#') {
        return None;
    }
    let decoded = if let Some(rest) = s.strip_prefix("file:///").or_else(|| s.strip_prefix("FILE:///")) {
        let mut out: Vec<u8> = Vec::new();
        let bytes = rest.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                    if let Ok(b) = u8::from_str_radix(hex, 16) {
                        out.push(b);
                        i += 3;
                        continue;
                    }
                }
            }
            out.push(if bytes[i] == b'/' { b'\\' } else { bytes[i] });
            i += 1;
        }
        String::from_utf8(out).ok()?
    } else {
        s.to_string()
    };
    let p = PathBuf::from(&decoded);
    (p.is_absolute() && p.exists()).then_some(p)
}

/// `IDataObject::GetData` (vtable slot 3) for `CF_HDROP` (15) and `CF_UNICODETEXT` (13).
unsafe fn read_paths(data: *mut c_void) -> Vec<PathBuf> {
    if data.is_null() {
        return vec![];
    }
    let vt = *(data as *const *const usize);
    let get: unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut STGMEDIUM) -> HRESULT =
        std::mem::transmute(*vt.add(3));
    let mut out = vec![];

    // 1. Try CF_HDROP (15) - standard File Explorer & Desktop drag
    let fmt_hdrop = FORMATETC { cfFormat: 15, ptd: std::ptr::null_mut(), dwAspect: 1, lindex: -1, tymed: 1 };
    let mut stg: STGMEDIUM = std::mem::zeroed();
    if get(data, &fmt_hdrop, &mut stg) == S_OK {
        let h = stg.u.hGlobal as HDROP;
        if !h.is_null() {
            let n = DragQueryFileW(h, u32::MAX, std::ptr::null_mut(), 0);
            for i in 0..n {
                let len = DragQueryFileW(h, i, std::ptr::null_mut(), 0) as usize;
                let mut b = vec![0u16; len + 1];
                DragQueryFileW(h, i, b.as_mut_ptr(), b.len() as u32);
                let p = PathBuf::from(String::from_utf16_lossy(&b[..len]));
                if p.exists() && !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        ReleaseStgMedium(&mut stg);
        if !out.is_empty() {
            return out;
        }
    }

    // 2. Try CF_UNICODETEXT (13) - VS Code, Cursor, Windsurf, JetBrains IDE file tree drag
    let fmt_text = FORMATETC { cfFormat: 13, ptd: std::ptr::null_mut(), dwAspect: 1, lindex: -1, tymed: 1 };
    let mut stg2: STGMEDIUM = std::mem::zeroed();
    if get(data, &fmt_text, &mut stg2) == S_OK {
        let h = stg2.u.hGlobal;
        if !h.is_null() {
            let ptr = GlobalLock(h) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while len < 16384 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                GlobalUnlock(h);
                for line in text.lines() {
                    if let Some(p) = parse_dropped_line(line) {
                        if !out.contains(&p) {
                            out.push(p);
                        }
                    }
                }
            }
        }
        ReleaseStgMedium(&mut stg2);
    }
    out
}

/// Gyre never moves the original by itself, so it asks for a copy. Some apps only allow a link or a move;
/// saying no to those would show a "not allowed" cursor over the wheel.
unsafe fn answer(eff: *mut u32) {
    let allowed = ALLOWED.load(Relaxed);
    *eff = [DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE].into_iter().find(|e| allowed & e != 0).unwrap_or(DROPEFFECT_NONE);
}

unsafe extern "system" fn enter(_: *mut c_void, data: *mut c_void, _: u32, pt: POINTL, eff: *mut u32) -> HRESULT {
    *PATHS.lock().unwrap_or_else(|e| e.into_inner()) = read_paths(data);
    ALLOWED.store(*eff, Relaxed);
    answer(eff);
    post(WM_APP_ENTER, pt);
    S_OK
}
unsafe extern "system" fn over(_: *mut c_void, _: u32, _: POINTL, eff: *mut u32) -> HRESULT {
    answer(eff);
    S_OK
}
unsafe extern "system" fn leave(_: *mut c_void) -> HRESULT {
    post(WM_APP_LEAVE, POINTL { x: 0, y: 0 });
    S_OK
}
unsafe extern "system" fn drop(_: *mut c_void, _: *mut c_void, _: u32, pt: POINTL, eff: *mut u32) -> HRESULT {
    // "moved" would tell the source to delete its file
    *eff &= DROPEFFECT_COPY;
    post(WM_APP_DROP, pt);
    S_OK
}

/// Files of the drag that is over the wheel now.
pub fn take() -> Vec<PathBuf> {
    std::mem::take(&mut PATHS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Accept files on `window` and report to `listener`.
pub fn register(listener: usize, window: usize) -> Result<(), String> {
    TARGET.store(listener, Relaxed);
    match unsafe { RegisterDragDrop(window as HWND, &OBJ as *const Obj as *mut c_void) } {
        S_OK => Ok(()),
        e => Err(format!("Windows does not let Gyre receive files (0x{e:08X})")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vscode_file_uri_and_plain_path() {
        let exe = std::env::current_exe().unwrap();
        let s = exe.display().to_string();
        assert_eq!(parse_dropped_line(&s), Some(exe.clone()));
        let uri = format!("file:///{}", s.replace('\\', "/").replace(':', "%3A"));
        assert_eq!(parse_dropped_line(&uri), Some(exe));
        let odd = std::env::temp_dir().join(format!("gyr\u{e9} {}.txt", std::process::id()));
        std::fs::write(&odd, "x").unwrap();
        let s = odd.display().to_string().replace('\\', "/").replace('\u{e9}', "%C3%A9").replace(' ', "%20");
        assert_eq!(parse_dropped_line(&format!("file:///{s}")), Some(odd.clone()));
        std::fs::remove_file(odd).unwrap();
    }
}
