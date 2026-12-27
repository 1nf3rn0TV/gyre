//! Cloud folders that the person already has on this PC, and links to copies in them. Gyre itself never talks to a
//! cloud: it puts a file in the folder, and the program of that cloud does the rest.

use crate::{app, desk, shell, store};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::core::{HSTRING, PCSTR};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::Interface;

pub struct Cloud {
    /// The word in a recipe, such as `copy-to dropbox`.
    pub id: String,
    pub name: String,
    pub dir: PathBuf,
}

static FOUND: OnceLock<Vec<Cloud>> = OnceLock::new();

/// The clouds of this PC. Empty until they were looked for, so nothing ever waits for a slow drive.
pub fn all() -> &'static [Cloud] {
    FOUND.get().map_or(&[], |v| v)
}
pub fn look() {
    std::thread::spawn(|| { let _ = FOUND.set(search(&Places::here())); app::wake(); });
}
pub fn find(id: &str) -> Option<PathBuf> {
    all().iter().find(|c| c.id == id).map(|c| c.dir.clone())
}

/// Where the programs of the clouds write down their folders.
struct Places {
    home: PathBuf,
    apps: Vec<PathBuf>,
    onedrive: Vec<(&'static str, PathBuf)>,
    google: String,
    drives: bool,
}
impl Places {
    fn here() -> Places {
        let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
        Places {
            home: env("USERPROFILE").unwrap_or_default(),
            apps: ["APPDATA", "LOCALAPPDATA"].iter().filter_map(|k| env(k)).collect(),
            onedrive: [("OneDriveConsumer", "OneDrive"), ("OneDriveCommercial", "OneDrive for work"), ("OneDrive", "OneDrive")].into_iter().filter_map(|(k, n)| Some((n, env(k)?))).collect(),
            google: shell::reg_long(r"Software\Google\DriveFS", "PerAccountPreferences"),
            drives: true,
        }
    }
}

fn search(p: &Places) -> Vec<Cloud> {
    let mut out: Vec<Cloud> = vec![];
    let mut add = |name: &str, dir: PathBuf| {
        let same = |c: &Cloud| c.dir.as_os_str().eq_ignore_ascii_case(dir.as_os_str()) || c.name == name;
        if dir.is_absolute() && dir.is_dir() && !out.iter().any(same) { out.push(Cloud { id: name.to_lowercase().replace(' ', "-"), name: name.into(), dir }); }
    };
    for (n, d) in &p.onedrive { add(n, d.clone()); }
    // the settings of Google Drive say which drive it is
    if let Ok(v) = serde_json::from_str::<Value>(&p.google) {
        for a in v["per_account_preferences"].as_array().into_iter().flatten() {
            let Some(m) = a["value"]["mount_point_path"].as_str() else { continue };
            let m = if m.len() <= 3 { format!("{}:\\", m.trim_end_matches([':', '\\'])) } else { m.into() };
            if let Some(d) = mine(Path::new(&m)) { add("Google Drive", d); }
        }
    }
    if p.drives { if let Some(d) = labelled("google").and_then(|d| mine(&d)) { add("Google Drive", d); } }
    for n in ["My Drive", "Google Drive"] { add("Google Drive", p.home.join(n)); }
    add("iCloud Drive", p.home.join("iCloudDrive"));
    for a in &p.apps {
        let v: Value = std::fs::read(a.join("Dropbox/info.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        for (k, n) in [("personal", "Dropbox"), ("business", "Dropbox for work")] { if let Some(d) = v[k]["path"].as_str() { add(n, d.into()); } }
        let own = std::fs::read_to_string(a.join("Nextcloud/nextcloud.cfg")).unwrap_or_default();
        if let Some(d) = own.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.ends_with("localPath")).map(|(_, d)| d.trim().replace('/', "\\"))) { add("Nextcloud", d.into()); }
    }
    add("Box", p.home.join("Box"));
    if let Some(d) = std::fs::read_dir(p.home.join("Proton Drive")).into_iter().flatten().flatten().map(|d| d.path().join("My files")).find(|d| d.is_dir()) { add("Proton Drive", d); }
    add("MEGA", p.home.join("MEGA"));
    if p.drives { if let Some(d) = labelled("pcloud") { add("pCloud", d); } }
    out
}

/// "My Drive" in the language of the person: the first ordinary folder.
fn mine(root: &Path) -> Option<PathBuf> {
    let en = root.join("My Drive");
    if en.is_dir() { return Some(en); }
    let mut v: Vec<PathBuf> = std::fs::read_dir(root).ok()?.flatten().map(|d| d.path()).filter(|d| d.is_dir() && !d.file_name().is_some_and(|n| { let n = n.to_string_lossy(); n.starts_with(['.', '$']) || ["Shared drives", "Other computers"].contains(&&*n) })).collect();
    v.sort();
    v.into_iter().next()
}

/// A drive with this word in its name. Never one in the network, those can take very long.
fn labelled(word: &str) -> Option<PathBuf> {
    unsafe {
        let all = GetLogicalDrives();
        (3..26u32).filter(|i| all & (1 << i) != 0).map(|i| format!("{}:\\", (b'A' + i as u8) as char)).find(|r| {
            let h = HSTRING::from(r.as_str());
            let mut b = [0u16; 261];
            GetDriveTypeW(&h) == 3 && GetVolumeInformationW(&h, Some(&mut b), None, None, None, None).is_ok() && String::from_utf16_lossy(&b).to_lowercase().contains(word)
        }).map(PathBuf::from)
    }
}

// ---------- links to copies ----------

/// The address of a share, wherever it was copied.
fn is_share(t: &str) -> bool {
    let t = t.trim();
    t.starts_with("https://") && t.len() < 2000 && !t.contains(char::is_whitespace) && ["1drv.ms", "onedrive.live.com", "sharepoint.com", "drive.google.com", "docs.google.com", "icloud.com", "dropbox.com", "box.com", "proton.me", "mega.nz", "pcloud.", "pc.cd"].iter().any(|d| t.split('/').nth(2).is_some_and(|h| h.contains(d)))
}
/// A share link that was copied just now.
pub fn copied() -> Option<String> {
    match desk::clipboard() { Some(desk::Clip::Text(t)) if is_share(&t) => Some(t.trim().into()), _ => None }
}

/// Do what the menu of a file calls by one of these names. The first name that is there counts.
pub fn choose(file: &Path, names: &[&str]) -> Result<bool> {
    fn seek(cm: &IContextMenu, m: HMENU, names: &[&str], best: &mut Option<(usize, u32)>) {
        unsafe {
            if let Ok(c) = cm.cast::<IContextMenu3>() { let _ = c.HandleMenuMsg2(WM_INITMENUPOPUP, WPARAM(m.0 as usize), LPARAM(0), None); }
            for i in 0..GetMenuItemCount(Some(m)) {
                let mut b = [0u16; 200];
                let n = GetMenuStringW(m, i as u32, Some(&mut b), MF_BYPOSITION);
                let name = String::from_utf16_lossy(&b[..n.max(0) as usize]).replace('&', "").to_lowercase();
                let sub = GetSubMenu(m, i);
                if !sub.is_invalid() { seek(cm, sub, names, best); continue; }
                let Some(k) = names.iter().position(|w| name.trim_end_matches(['.', '…']) == w.to_lowercase()) else { continue };
                let off = GetMenuState(m, i as u32, MF_BYPOSITION) & (MF_GRAYED.0 | MF_DISABLED.0) != 0;
                if !off && best.is_none_or(|b| k < b.0) { *best = Some((k, GetMenuItemID(m, i))); }
            }
        }
    }
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(file), None::<&IBindCtx>)?;
        let cm: IContextMenu = item.BindToHandler(None::<&IBindCtx>, &BHID_SFUIObject)?;
        let m = CreatePopupMenu()?;
        let _ = cm.QueryContextMenu(m, 0, 1, 0x7FFF, CMF_NORMAL | CMF_EXPLORE);
        let mut best = None;
        seek(&cm, m, names, &mut best);
        let done = best.filter(|b| (1..0x7FFF).contains(&b.1)).map(|(_, id)| {
            let go = CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, lpVerb: PCSTR((id - 1) as usize as *const u8), nShow: SW_SHOWNORMAL.0, ..Default::default() };
            cm.InvokeCommand(&go)
        });
        let _ = DestroyMenu(m);
        Ok(match done { Some(r) => { r?; true } None => false })
    }
}

/// What the clouds call it. Never the plain "Share" of Windows, that is something else.
const WORDS: [&str; 14] = ["Copy link", "Copy Dropbox link", "Copy shared link", "Share with Google Drive", "Share with iCloud", "Share with Dropbox", "Share with Box", "Copier le lien", "Copier le lien Dropbox", "Partager avec Google Drive", "Link kopieren", "Dropbox-Link kopieren", "Copiar vínculo", "Copia collegamento"];

/// Put a copy in the folder of a cloud and ask the cloud for a link. False when it has no such entry.
pub fn lend(c: &Cloud, file: &Path, minutes: u32, go_on: &dyn Fn() -> bool) -> Result<(PathBuf, bool)> {
    let dir = c.dir.join("Gyre links");
    std::fs::create_dir_all(&dir)?;
    let to = crate::devices::free(&dir, &file.file_name().context("no name")?.to_string_lossy());
    std::fs::copy(file, &to).with_context(|| format!("{} did not take the copy", c.name))?;
    remember(json!({"file": to, "until": if minutes == 0 { 0 } else { now() + minutes as u64 * 60 }, "cloud": c.name}));
    let _com = shell::Com::new();
    // a cloud only offers a link once it knows the file
    for _ in 0..10 {
        if choose(&to, &WORDS)? { return Ok((to, true)); }
        for _ in 0..20 { if !go_on() { bail!("Cancelled") } std::thread::sleep(Duration::from_millis(100)); }
    }
    Ok((to, false))
}

// ---------- what was lent ----------

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
static LIST: Mutex<()> = Mutex::new(());
fn place() -> PathBuf {
    store::home().join("links.json")
}
fn list() -> Vec<Value> {
    std::fs::read(place()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
pub fn remember(v: Value) {
    let _one = LIST.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = list();
    all.push(v);
    let _ = store::write(&place(), &Value::from(all).to_string());
}
/// What is the same files, as long as nobody changes them.
pub fn key(files: &[PathBuf]) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    for f in files { (f, f.metadata().ok().map(|m| (m.len(), m.modified().ok()))).hash(&mut h); }
    format!("{:016x}", h.finish())
}
/// A link that still works for the same files: address, who keeps it, until when.
pub fn known(key: &str) -> Option<(String, String, u64)> {
    let v = list();
    v.iter().rev().find(|l| l["key"] == key && l["until"].as_u64().is_some_and(|u| u > now() + 60)).map(|l| (l["url"].as_str().unwrap_or_default().into(), l["host"].as_str().unwrap_or_default().into(), l["until"].as_u64().unwrap_or(0)))
}
pub fn forget(key: &str) {
    let _one = LIST.lock().unwrap_or_else(|e| e.into_inner());
    let _ = store::write(&place(), &Value::from(list().into_iter().filter(|l| l["key"] != key).collect::<Vec<_>>()).to_string());
}
/// Take back the copies whose time is over. They go to the bin.
pub fn tidy() {
    let _one = LIST.lock().unwrap_or_else(|e| e.into_inner());
    let all = list();
    let (over, stay): (Vec<Value>, Vec<Value>) = all.into_iter().partition(|l| l["until"].as_u64().is_some_and(|u| u > 0 && u < now()));
    if over.is_empty() { return; }
    for f in over.iter().filter_map(|l| l["file"].as_str()).map(PathBuf::from) {
        // only what Gyre put there itself
        let ours = f.parent().and_then(|d| d.file_name()).is_some_and(|n| n == "Gyre links");
        if ours && f.is_file() { if let Err(e) = desk::recycle(&[f]) { app::log(&format!("A copy in a cloud stayed: {e:#}")); } }
    }
    let _ = store::write(&place(), &Value::from(stay).to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clouds_are_found_where_their_programs_say() {
        let t = gyre_tools::Temp::new().unwrap();
        let d = |n: &str| { let p = t.0.join(n); std::fs::create_dir_all(&p).unwrap(); p };
        let (home, app) = (d("home"), d("app"));
        for n in ["home/iCloudDrive", "home/Box", "home/Proton Drive/me@x/My files", "od", "od work", "drop", "next", "g/Mon Drive", "g/.shortcut-targets-by-id", "app/Dropbox", "app/Nextcloud"] { d(n); }
        std::fs::write(app.join("Dropbox/info.json"), json!({"personal": {"path": t.0.join("drop")}}).to_string()).unwrap();
        std::fs::write(app.join("Nextcloud/nextcloud.cfg"), format!("[Accounts]\n0\\Folders\\1\\localPath={}/\n", t.0.join("next").display().to_string().replace('\\', "/"))).unwrap();
        let p = Places { home, apps: vec![app], onedrive: vec![("OneDrive", t.0.join("od")), ("OneDrive for work", t.0.join("od work")), ("OneDrive", t.0.join("od"))], google: json!({"per_account_preferences": [{"value": {"mount_point_path": t.0.join("g")}}]}).to_string(), drives: false };
        let v = search(&p);
        let ids: Vec<&str> = v.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["onedrive", "onedrive-for-work", "google-drive", "icloud-drive", "dropbox", "nextcloud", "box", "proton-drive"]);
        assert!(v[2].dir.ends_with("Mon Drive"));
        assert!(search(&Places { home: t.0.join("nobody"), apps: vec![], onedrive: vec![], google: "x".into(), drives: false }).is_empty());
    }

    #[test]
    fn a_share_link_is_known_when_it_is_copied() {
        for y in ["https://1drv.ms/i/s!Abc", "https://www.dropbox.com/scl/fi/x/a.jpg?dl=0", "https://contoso-my.sharepoint.com/:i:/g/x", "https://drive.google.com/file/d/1/view"] { assert!(is_share(y), "{y}"); }
        for n in ["https://example.org/dropbox.com", "http://1drv.ms/x", "dropbox.com", "https://1drv.ms/a b"] { assert!(!is_share(n), "{n}"); }
    }

    /// The menu of Windows itself, with something harmless in it.
    #[test]
    #[ignore]
    fn an_entry_of_the_menu_is_pressed() {
        let t = gyre_tools::Temp::new().unwrap();
        let f = t.0.join("a.txt");
        std::fs::write(&f, "x").unwrap();
        let _com = shell::Com::new();
        assert!(!choose(&f, &["No such thing"]).unwrap());
        assert!(choose(&f, &["No such thing", "Create shortcut"]).unwrap());
        assert_eq!(std::fs::read_dir(&t.0).unwrap().count(), 2);
    }
}
