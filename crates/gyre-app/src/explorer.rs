//! Gyre in the menus of Explorer: every slice of the wheel by right click, the desktop, Send to and Open with.
//! All of it is written for this user only, in Windows' own way, so nothing of Gyre runs inside Explorer.

use crate::{setup, shell};
use crate::words::tr;
use anyhow::Result;
use gyre_tools::menu::{self, Page, Slice};
use gyre_tools::{kind, policy, prefs};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

const FILES: &str = r"Software\Classes\*\shell\Gyre";
const FOLDERS: &str = r"Software\Classes\Directory\shell\Gyre";
const DESKTOP: &str = r"Software\Classes\Directory\Background\shell\Gyre";
const TREES: &str = r"Software\Classes\Gyre.Menu";
const SEND: &str = "send";
const APP: &str = r"Software\Classes\Applications\gyre.exe";

fn of_kind(ext: &str) -> String {
    format!(r"Software\Classes\SystemFileAssociations\.{ext}\shell\Gyre")
}

/// What a new name for this key and value makes, all in one list, so it can be compared and tested without Windows.
type Writes = Vec<(String, &'static str, String)>;

/// Windows fills in words after a % in a command, and quotes end an argument.
fn command(exe: &str, how: &str, recipe: &str) -> String {
    format!("\"{exe}\" {how} \"{}\"", recipe.replace('%', "%%").replace('"', "\\\""))
}

/// The entries of one submenu.
fn list(w: &mut Writes, tree: &str, exe: &str, slices: &[Slice]) {
    for (i, s) in slices.iter().enumerate() {
        let at = format!(r"{TREES}\{tree}\shell\{i:02}");
        w.push((at.clone(), "MUIVerb", tr(&s.label).replace('&', "&&")));
        // the whole selection, up to 100 files
        w.push((at.clone(), "MultiSelectModel", "Player".into()));
        w.push((format!(r"{at}\command"), "", format!("{} \"%1\"", command(exe, "--do", &s.recipe))));
    }
}

fn wheels(f: &PathBuf, real: &[Slice]) -> [(Page, Vec<Slice>); 4] {
    Page::ALL.map(|p| {
        let mut v = menu::wheel(p, std::slice::from_ref(f));
        if p == Page::Actions {
            // some need a real file, which the entries will have
            for s in real { if !v.iter().any(|x| x.recipe == s.recipe) { v.push(s.clone()); } }
        }
        (p, v)
    })
}

/// Everything there is to write, and the extensions it is for.
fn plan(exe: &str, full: bool) -> (Writes, Vec<String>) {
    let mut w: Writes = vec![];
    let icon = format!("\"{exe}\",0");
    let open = format!("\"{exe}\" --open \"%1\"");
    let head = |w: &mut Writes, at: &str, name: &str, tree: Option<&str>| {
        w.push((at.into(), "Icon", icon.clone()));
        w.push((at.into(), "MultiSelectModel", "Player".into()));
        match tree {
            Some(t) => { w.push((at.into(), "MUIVerb", name.into())); w.push((at.into(), "ExtendedSubCommandsKey", format!(r"Gyre.Menu\{t}"))); }
            None => { w.push((at.into(), "", name.into())); w.push((format!(r"{at}\command"), "", open.clone())); }
        }
    };
    // for files that nothing else is known about
    head(&mut w, FILES, &tr("Open in Gyre"), None);
    head(&mut w, FOLDERS, &tr("Open in Gyre"), None);
    w.push((APP.into(), "FriendlyAppName", "Gyre".into()));
    w.push((format!(r"{APP}\DefaultIcon"), "", icon.clone()));
    w.push((format!(r"{APP}\shell\open\command"), "", open.clone()));
    if !full { return (w, vec![]); }

    let real = menu::wheel(Page::Actions, &[PathBuf::from(exe)]);
    // most kinds share their submenus, so each different one is written once
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut one = |w: &mut Writes, name: &str, root: &str, f: PathBuf| {
        // Windows shows 16 entries of one tree at most, so each wheel is a tree of its own
        for (p, s) in wheels(&f, &real) {
            if s.is_empty() { continue; }
            let tree = seen.entry(format!("{}{s:?}", p.key())).or_insert_with(|| {
                let t = format!("{name}.{}", p.key());
                list(w, &t, exe, &s);
                t
            });
            head(w, &format!("{root}{}", p.key()), &format!("Gyre: {}", tr(p.name())), Some(tree));
        }
    };
    let exts: BTreeSet<&str> = kind::known().collect();
    for e in &exts { one(&mut w, e, &of_kind(e), format!("x.{e}").into()); }
    // a folder that is always there
    one(&mut w, "folder", FOLDERS, std::env::temp_dir());

    head(&mut w, DESKTOP, "Gyre", Some("desktop"));
    for (i, (name, go)) in GO.iter().filter(|g| !policy::stops(g.1)).enumerate() {
        let at = format!(r"{TREES}\desktop\shell\{i:02}");
        w.push((at.clone(), "MUIVerb", tr(name).into()));
        w.push((format!(r"{at}\command"), "", command(exe, "--go", go)));
    }
    (w, exts.into_iter().map(String::from).collect())
}

/// The devices that things can go to, with their numbers. None while nothing is linked.
fn devices() -> Vec<(String, String)> {
    if policy::stops("send") { return vec![]; }
    gyre_devices::linked(&crate::store::home()).into_iter().map(|(c, _)| (c.name, c.id)).collect()
}

/// "Send to" with every device in it, for all files and folders. It is a list of its own, so a new device does not write the whole menu again.
fn sends(exe: &str, all: &[(String, String)]) -> Writes {
    let mut w: Writes = vec![];
    if all.is_empty() { return w; }
    for root in [FILES, FOLDERS] {
        let at = format!("{root}{SEND}");
        w.push((at.clone(), "Icon", format!("\"{exe}\",0")));
        w.push((at.clone(), "MultiSelectModel", "Player".into()));
        w.push((at.clone(), "MUIVerb", format!("Gyre: {}", tr("Send to"))));
        w.push((at, "ExtendedSubCommandsKey", format!(r"Gyre.Menu\{SEND}")));
    }
    let mut one = |i: usize, name: String, recipe: &str, line: bool| {
        let at = format!(r"{TREES}\{SEND}\shell\{i:02}");
        w.push((at.clone(), "MUIVerb", name));
        w.push((at.clone(), "MultiSelectModel", "Player".into()));
        // a line above it
        if line { w.push((at.clone(), "CommandFlags", "32".into())); }
        w.push((format!(r"{at}\command"), "", format!("{} \"%1\"", command(exe, "--do", recipe))));
    };
    // Windows shows 16 at most
    let good: Vec<_> = all.iter().filter(|d| !d.1.is_empty() && d.1.chars().all(|c| c.is_ascii_alphanumeric())).take(14).collect();
    for (i, (name, id)) in good.iter().enumerate() { one(i, plain(name), &format!("send {id}"), false); }
    one(good.len(), tr("Choose a device").into(), "send", !good.is_empty());
    w
}

/// Somebody else gave a device its name. With an @ in front Windows would go and look for the words in a file.
fn plain(name: &str) -> String {
    let t: String = name.chars().filter(|c| !c.is_control()).take(60).collect();
    let t = t.trim().trim_start_matches('@').trim().replace('&', "&&");
    if t.is_empty() { tr("Device").into() } else { t }
}

fn mark_of(w: &Writes) -> String {
    let mut h = std::hash::DefaultHasher::new();
    w.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn write_sends(exe: &str) -> Result<()> {
    let w = sends(exe, &devices());
    for k in [format!("{FILES}{SEND}"), format!("{FOLDERS}{SEND}"), format!(r"{TREES}\{SEND}")] { shell::reg_remove(&k)?; }
    shell::reg_set_all(&w)?;
    shell::reg_set(TREES, "devices", &mark_of(&w))
}

/// A device may have come, gone or got another name. Many calls in a row are one.
pub fn follow_devices() {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static SOON: AtomicBool = AtomicBool::new(false);
    if cfg!(test) || SOON.swap(true, Relaxed) { return; }
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(2));
        SOON.store(false, Relaxed);
        follow();
    });
}

/// What the menu of the desktop has. The words after are for `gyre --go`.
pub const GO: &[(&str, &str)] = &[("Wheel for what I copied", "copied"), ("New sticky note", "note"), ("Download what I copied", "load"), ("Send what I copied", "send"), ("Connect a phone", "phone"), ("Float what I copied", "float"), ("Read a QR code on the screen", "qr"), ("Shelf", "shelf"), ("Open Gyre", "gyre")];

/// Everything the entries depend on. While it is the same, there is nothing to write.
fn mark(exe: &str, full: bool) -> String {
    let c = menu::changes();
    let mut hidden: Vec<&String> = c.hidden.iter().collect();
    hidden.sort();
    let all = format!("{exe} {full} {:?} {} {} {hidden:?} {:?} {:?} {}", policy::OFF.map(|o| policy::off(o.0)), env!("CARGO_PKG_VERSION"), tr("Open in Gyre"), c.order, c.own, gyre_tools::archive::winrar().is_some());
    let mut h = std::hash::DefaultHasher::new();
    all.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn send_to() -> Option<PathBuf> {
    setup::folder(&windows::Win32::UI::Shell::FOLDERID_SendTo).map(|d| d.join("Gyre.lnk"))
}

/// The setup does this for the Gyre it installs.
pub fn set_of(exe: &str, on: bool) -> Result<()> {
    clear()?;
    if on {
        let full = prefs::get("app.menu") != "short";
        let (w, exts) = plan(exe, full);
        shell::reg_set_all(&w)?;
        shell::reg_set(TREES, "for", &exts.join(" "))?;
        shell::reg_set(TREES, "mark", &mark(exe, full))?;
        if full { write_sends(exe)?; }
        if let Some(l) = send_to() { setup::link(&l, std::path::Path::new(exe), "--open")?; }
    }
    shell::menus_changed();
    Ok(())
}

fn clear() -> Result<()> {
    // the list says what an older Gyre wrote, which may know other kinds
    let old = shell::reg_long(TREES, "for");
    let exts: BTreeSet<String> = old.split(' ').map(String::from).chain(kind::known().map(String::from)).filter(|e| !e.is_empty()).collect();
    for e in exts {
        let at = of_kind(&e);
        for p in Page::ALL { shell::reg_remove(&format!("{at}{}", p.key()))?; }
        for up in [at.trim_end_matches(r"\Gyre"), at.trim_end_matches(r"\shell\Gyre")] { shell::reg_tidy(up); }
    }
    for p in Page::ALL { shell::reg_remove(&format!("{FOLDERS}{}", p.key()))?; }
    for k in [FILES, FOLDERS, DESKTOP, TREES, APP] { shell::reg_remove(k)?; }
    for k in [FILES, FOLDERS] { shell::reg_remove(&format!("{k}{SEND}"))?; }
    if let Some(l) = send_to() { let _ = std::fs::remove_file(l); }
    Ok(())
}

/// The slices, the language or the place of Gyre may have changed. Quick when nothing did.
pub fn follow() {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    std::thread::spawn(|| {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if crate::package::is() || !shell::in_menu() { return; }
        let exe = shell::exe();
        let full = prefs::get("app.menu") != "short";
        let r = if shell::reg_get(TREES, "mark") != Some(mark(&exe, full)) {
            set_of(&exe, true)
        } else if full && shell::reg_get(TREES, "devices") != Some(mark_of(&sends(&exe, &devices()))) {
            write_sends(&exe).map(|_| shell::menus_changed())
        } else {
            Ok(())
        };
        if let Err(e) = r { crate::app::log(&format!("The right click menu: {e:#}")); }
    });
}

/// The studio test hides a slice while Explorer's test expects the default menu.
/// Both use the same process-wide list of changes.
#[cfg(test)]
pub(crate) static MENU_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_gets_its_own_slices() {
        let _menu = MENU_TEST.lock().unwrap();
        let (w, exts) = plan(r"C:\a b\gyre.exe", true);
        assert!(exts.len() > 200 && w.len() < 9500, "{} kinds, {} values", exts.len(), w.len());
        let value = |at: &str, name: &str| w.iter().find(|x| x.0 == at && x.1 == name).map(|x| x.2.clone());
        // follow the menu of a photo down to "PNG"
        let find = |ext: &str, page: &str, label: &str| -> Option<String> {
            let sub = value(&format!("{}{page}", of_kind(ext)), "ExtendedSubCommandsKey")?;
            let under = |t: &str, label: &str| w.iter().find(|x| x.0.starts_with(&format!(r"Software\Classes\{t}\shell\")) && x.1 == "MUIVerb" && x.2 == label).map(|x| x.0.clone());
            value(&format!(r"{}\command", under(&sub, label)?), "")
        };
        assert_eq!(find("jpg", "convert", "PNG").as_deref(), Some(r#""C:\a b\gyre.exe" --do "to png" "%1""#));
        assert_eq!(find("jpg", "convert", "JPG"), None, "it is one already");
        assert!(find("mp4", "convert", "GIF").is_some() && find("pdf", "tools", "Merge").is_none());
        assert!(find("mp3", "actions", "Copy").is_some());
        // no name stands twice, and each submenu that is named is there
        let names: BTreeSet<_> = w.iter().map(|x| (&x.0, x.1)).collect();
        assert_eq!(names.len(), w.len());
        for x in w.iter().filter(|x| x.1 == "ExtendedSubCommandsKey") { assert!(w.iter().any(|y| y.0.starts_with(&format!(r"Software\Classes\{}\shell\", x.2))), "{}", x.2); }
        assert_eq!(command("g", "--do", r#"text "50%""#), r#""g" --do "text \"50%%\"""#);
    }

    #[test]
    fn devices_are_a_click_away() {
        assert!(sends("g", &[]).is_empty(), "nothing is linked, nothing is shown");
        let d = |n: &str, id: &str| (n.to_string(), id.to_string());
        let w = sends(r"C:\a b\gyre.exe", &[d("Laptop", "ab12"), d("@shell32.dll,-1", "cd34"), d("Tom & Ann", "ef56"), d("bad", "x\" --do shred")]);
        let value = |at: &str, name: &str| w.iter().find(|x| x.0.ends_with(at) && x.1 == name).map(|x| x.2.as_str());
        assert_eq!(value(r"\send\shell\00\command", ""), Some(r#""C:\a b\gyre.exe" --do "send ab12" "%1""#));
        assert_eq!((value(r"shell\00", "MUIVerb"), value(r"shell\01", "MUIVerb"), value(r"shell\02", "MUIVerb")), (Some("Laptop"), Some("shell32.dll,-1"), Some("Tom && Ann")));
        assert_eq!((value(r"shell\03", "MUIVerb"), value(r"shell\03", "CommandFlags"), value(r"shell\02", "CommandFlags")), (Some("Choose a device"), Some("32"), None));
        assert_eq!(value(r"shell\03\command", ""), Some(r#""C:\a b\gyre.exe" --do "send" "%1""#));
        let many: Vec<_> = (0..40).map(|i| d(&format!("PC {i}"), &format!("a{i}"))).collect();
        assert!(sends("g", &many).iter().filter(|x| x.1 == "MUIVerb" && x.0.starts_with(TREES)).count() <= 16);
        assert_ne!(mark_of(&w), mark_of(&sends("g", &many)));
    }

    /// What Explorer itself shows for a file. `cargo test -p gyre-app explorer_shows -- --ignored`, only while no Gyre is installed.
    /// With GYRE_HOME at a folder with devices it looks for those as well.
    #[test]
    #[ignore]
    fn explorer_shows_the_submenus() {
        use windows::core::{Interface, HSTRING};
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::System::Com::IBindCtx;
        use windows::Win32::UI::Shell::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        assert!(!shell::menu_of_something(), "a Gyre is in the menu already");
        let _com = shell::Com::new();
        let t = std::time::Instant::now();
        set_of(r"C:\Gyre test\gyre.exe", true).unwrap();
        let wrote = t.elapsed();
        let dir = std::env::temp_dir().join(format!("gyre-menu-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        fn read(cm: &IContextMenu, m: HMENU, deep: usize, out: &mut Vec<String>) {
            unsafe {
                if let Ok(c) = cm.cast::<IContextMenu3>() { let _ = c.HandleMenuMsg2(WM_INITMENUPOPUP, WPARAM(m.0 as usize), LPARAM(0), None); }
                for i in 0..GetMenuItemCount(Some(m)) {
                    let mut b = [0u16; 200];
                    let n = GetMenuStringW(m, i as u32, Some(&mut b), MF_BYPOSITION);
                    let name = String::from_utf16_lossy(&b[..n.max(0) as usize]);
                    if deep == 0 && !name.contains("Gyre") { continue; }
                    out.push(format!("{}{name}", "  ".repeat(deep)));
                    let s = GetSubMenu(m, i);
                    if !s.is_invalid() { read(cm, s, deep + 1, out); }
                }
            }
        }
        let menu = |name: &str| -> Vec<String> {
            let f = dir.join(name);
            if name.contains('.') { std::fs::write(&f, b"x").unwrap() } else { std::fs::create_dir_all(&f).unwrap() }
            unsafe {
                let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(f.as_path()), None::<&IBindCtx>).unwrap();
                let cm: IContextMenu = item.BindToHandler(None::<&IBindCtx>, &BHID_SFUIObject).unwrap();
                let m = CreatePopupMenu().unwrap();
                let _ = cm.QueryContextMenu(m, 0, 1, 0x7FFF, CMF_NORMAL | CMF_EXPLORE);
                let mut v = vec![];
                read(&cm, m, 0, &mut v);
                v
            }
        };
        let all: Vec<_> = ["a.jpg", "a.mp4", "a.zzz", "folder"].map(|n| (n, menu(n))).into();
        set_of("", false).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        for (n, v) in &all { println!("{n}\n{}", v.join("\n")); }
        println!("{} values written in {wrote:?}", plan("x", true).0.len());
        assert!(!shell::menu_of_something() && shell::reg_long(TREES, "for").is_empty());
        let has = |i: usize, l: &str| all[i].1.iter().any(|x| x == l);
        for (name, _) in devices() {
            // the names, a line, and the way to all of them
            assert!([0, 2, 3].iter().all(|i| has(*i, &format!("  {}", plain(&name)))), "{name}");
            let v = &all[2].1;
            let end = v.iter().position(|x| x == "  Choose a device").unwrap();
            assert_eq!((v[end - 1].trim(), &v[end - devices().len() - 2]), ("", &"Gyre: Send to".to_string()));
        }
        assert!(has(0, "  PNG") && has(0, "  Rotate") && has(0, "Open in Gyre") && has(3, "Open in Gyre") && has(1, "  MP3") && has(3, "  ZIP") && has(2, "Open in Gyre"));
    }
}
