//! From Clementine (MIT, Copyright (c) 2026 Tejas Lamba), see NOTICE.md. Gyre's changes: the drop effect is one the
//! source allows, percent-encoded names may hold any letter, things that are not files yet can be dropped as well
//! (pictures and links from a browser, attachments from a mail), and the Explorer selection search was left out.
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

/// What is being dragged. Things that are not files yet have only a name until they are dropped.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Dragged {
    pub paths: Vec<PathBuf>,
    pub promised: bool,
    text: Option<String>,
}

static DRAGGED: Mutex<Option<Dragged>> = Mutex::new(None);
/// What a promise turned out to be: names and contents.
static LANDED: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());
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
unsafe fn read(data: *mut c_void) -> Dragged {
    if data.is_null() {
        return Dragged::default();
    }
    let files = |paths| Dragged { paths, ..Default::default() };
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
            return files(out);
        }
    }

    // 1b. Files that are only made when they are dropped: pictures from a browser, attachments from a mail
    let names = promise::names(data);
    if !names.is_empty() {
        return Dragged { paths: names.into_iter().map(PathBuf::from).collect(), promised: true, text: None };
    }

    // 2. Try CF_UNICODETEXT (13) - VS Code, Cursor, Windsurf, JetBrains IDE file tree drag
    let fmt_text = FORMATETC { cfFormat: 13, ptd: std::ptr::null_mut(), dwAspect: 1, lindex: -1, tymed: 1 };
    let mut said = String::new();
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
                said = text.trim().to_string();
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
    if out.is_empty() && !said.is_empty() {
        // plain words or a link
        let name = if crate::desk::link(&said).is_some() { "Link.url" } else { "Text.txt" };
        return Dragged { paths: vec![name.into()], promised: true, text: Some(said) };
    }
    files(out)
}

/// `FileGroupDescriptorW` and `FileContents`.
mod promise {
    use std::ffi::c_void;
    use windows::core::Interface;
    use windows::Win32::System::Com::StructuredStorage::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
    use windows::Win32::System::Memory::*;
    use windows::Win32::System::Ole::ReleaseStgMedium;
    use windows::Win32::UI::Shell::*;

    fn ask(name: windows::core::PCWSTR, at: i32, how: i32) -> FORMATETC {
        FORMATETC { cfFormat: unsafe { RegisterClipboardFormatW(name) } as u16, ptd: std::ptr::null_mut(), dwAspect: 1, lindex: at, tymed: how as u32 }
    }

    pub unsafe fn names(data: *mut c_void) -> Vec<String> {
        let Some(d) = IDataObject::from_raw_borrowed(&data) else { return vec![] };
        let Ok(mut m) = d.GetData(&ask(CFSTR_FILEDESCRIPTORW, -1, TYMED_HGLOBAL.0)) else { return vec![] };
        let p = GlobalLock(m.u.hGlobal) as *const FILEGROUPDESCRIPTORW;
        let mut out = vec![];
        if !p.is_null() {
            let n = std::ptr::addr_of!((*p).cItems).read_unaligned() as usize;
            let list = std::ptr::addr_of!((*p).fgd) as *const FILEDESCRIPTORW;
            for i in 0..n.min(500) {
                let name = std::ptr::addr_of!((*list.add(i)).cFileName).read_unaligned();
                let s = String::from_utf16_lossy(&name[..name.iter().position(|c| *c == 0).unwrap_or(name.len())]);
                // a mail may promise a folder; only its files matter here
                out.push(s.rsplit(['\\', '/']).next().unwrap_or(&s).to_string());
            }
            let _ = GlobalUnlock(m.u.hGlobal);
        }
        ReleaseStgMedium(&mut m);
        out
    }

    pub unsafe fn contents(data: *mut c_void, at: usize) -> Option<Vec<u8>> {
        let d = IDataObject::from_raw_borrowed(&data)?;
        let mut m = d.GetData(&ask(CFSTR_FILECONTENTS, at as i32, TYMED_ISTREAM.0 | TYMED_HGLOBAL.0 | TYMED_ISTORAGE.0)).ok()?;
        let out = if m.tymed == TYMED_HGLOBAL.0 as u32 {
            let p = GlobalLock(m.u.hGlobal) as *const u8;
            let v = (!p.is_null()).then(|| std::slice::from_raw_parts(p, GlobalSize(m.u.hGlobal)).to_vec());
            let _ = GlobalUnlock(m.u.hGlobal);
            v
        } else if m.tymed == TYMED_ISTREAM.0 as u32 {
            m.u.pstm.as_ref().and_then(|s| drain(s))
        } else if m.tymed == TYMED_ISTORAGE.0 as u32 {
            m.u.pstg.as_ref().and_then(|s| mail(s))
        } else {
            None
        };
        ReleaseStgMedium(&mut m);
        out
    }

    /// Outlook hands over a mail as a storage: keep it as the .msg file it is.
    unsafe fn mail(s: &IStorage) -> Option<Vec<u8>> {
        let mem = CreateILockBytesOnHGlobal(Default::default(), true).ok()?;
        let to = StgCreateDocfileOnILockBytes(&mem, STGM_CREATE | STGM_READWRITE | STGM_SHARE_EXCLUSIVE, 0).ok()?;
        s.CopyTo(None, None, &to).ok()?;
        to.Commit(STGC_DEFAULT.0 as u32).ok()?;
        let mut st = STATSTG::default();
        mem.Stat(&mut st, STATFLAG_NONAME.0 as u32).ok()?;
        let mut v = vec![0u8; st.cbSize as usize];
        let mut n = 0;
        mem.ReadAt(0, v.as_mut_ptr() as _, v.len() as u32, Some(&mut n)).ok()?;
        v.truncate(n as usize);
        Some(v)
    }

    unsafe fn drain(s: &IStream) -> Option<Vec<u8>> {
        // some apps hand over a stream that was already read
        let _ = s.Seek(0, STREAM_SEEK_SET, None);
        let mut all = Vec::new();
        let mut b = vec![0u8; 1 << 18];
        loop {
            let mut n = 0u32;
            if s.Read(b.as_mut_ptr() as _, b.len() as u32, Some(&mut n)).is_err() || all.len() > 2_000_000_000 {
                return None;
            }
            if n == 0 {
                return Some(all);
            }
            all.extend_from_slice(&b[..n as usize]);
        }
    }
}

/// Gyre never moves the original by itself, so it asks for a copy. Some apps only allow a link or a move;
/// saying no to those would show a "not allowed" cursor over the wheel.
unsafe fn answer(eff: *mut u32) {
    let allowed = ALLOWED.load(Relaxed);
    *eff = [DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE].into_iter().find(|e| allowed & e != 0).unwrap_or(DROPEFFECT_NONE);
}

unsafe extern "system" fn enter(_: *mut c_void, data: *mut c_void, _: u32, pt: POINTL, eff: *mut u32) -> HRESULT {
    crate::overlay::pace("Windows says a drag came in");
    *DRAGGED.lock().unwrap_or_else(|e| e.into_inner()) = Some(read(data));
    crate::overlay::pace("read");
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
unsafe extern "system" fn drop(_: *mut c_void, data: *mut c_void, _: u32, pt: POINTL, eff: *mut u32) -> HRESULT {
    let d = now();
    if d.promised && d.text.is_none() {
        // the other app only hands these over now, while it waits for an answer
        let got = d.paths.iter().enumerate().filter_map(|(i, p)| Some((p.to_string_lossy().into_owned(), promise::contents(data, i)?))).collect();
        *LANDED.lock().unwrap_or_else(|e| e.into_inner()) = got;
    }
    // "moved" would tell the source to delete its file
    *eff &= DROPEFFECT_COPY;
    post(WM_APP_DROP, pt);
    S_OK
}

/// What the drag over the wheel holds.
pub fn now() -> Dragged {
    DRAGGED.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

/// Turn what was dropped into real files.
pub fn keep() -> anyhow::Result<Vec<PathBuf>> {
    let d = now();
    if !d.promised {
        return Ok(d.paths);
    }
    if let Some(t) = &d.text {
        return Ok(vec![crate::desk::keep_text(t)?]);
    }
    let dir = crate::desk::found_dir();
    let got = std::mem::take(&mut *LANDED.lock().unwrap_or_else(|e| e.into_inner()));
    if got.is_empty() {
        anyhow::bail!("The other app did not hand over its file");
    }
    got.into_iter()
        .map(|(name, b)| {
            let clean = gyre_tools::mail::clean(&name);
            let p = std::path::Path::new(&clean);
            let to = gyre_tools::free_name(&dir, &gyre_tools::stem(p), &p.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default());
            std::fs::write(&to, b)?;
            Ok(to)
        })
        .collect()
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
