//! What a company has decided for its PCs. The values stand under Software\\Policies\\Gyre, where only administrators can write,
//! and those for the whole PC win over those for one person.

use crate::helper::Helper;
use anyhow::{bail, Result};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::System::Registry::*;

/// Everything that can be turned off, with the name of its value in the registry.
pub const OFF: [(&str, &str); 10] = [
    ("internet", "NoInternet"), ("ai", "NoAi"), ("modules", "NoModules"), ("downloads", "NoDownloads"), ("devices", "NoDevices"),
    ("phone", "NoPhone"), ("workshop", "NoWorkshop"), ("updates", "NoUpdates"), ("news", "NoNews"), ("agents", "NoAgents"),
];
pub const WORDS: &str = "Your company has turned this off";

#[derive(Default, Debug, PartialEq)]
struct Rules {
    off: Vec<&'static str>,
    /// Settings with a value of their own.
    set: BTreeMap<String, String>,
    /// Where modules come from in place of the internet.
    from: Option<PathBuf>,
}

impl Rules {
    fn off(&self, what: &str) -> bool {
        self.off.contains(&what) || matches!(what, "downloads" | "workshop" | "updates" | "news") && self.off.contains(&"internet")
    }
    /// The value a setting has whatever the person chose, which is `now`.
    fn fixed(&self, key: &str, now: &str) -> Option<String> {
        let own = self.set.get(key).cloned();
        let is = |v: &str| Some(v.to_string());
        match key {
            "app.updates" if self.off("updates") => is("off"),
            "app.news" if self.off("news") => is("no"),
            "dev.reach" if self.off("devices") => is("off"),
            // without the internet the devices in the same network still find each other
            "dev.reach" if self.off("internet") && own.as_deref().unwrap_or(now) == "far" => is("near"),
            "mod.folder" if self.from.is_some() => self.from.as_ref().map(|f| f.display().to_string()),
            _ => own,
        }
    }
    fn refuses(&self, h: Helper) -> bool {
        match h {
            Helper::Rife | Helper::Upscale | Helper::Repair | Helper::Cutout | Helper::Whisper | Helper::Cuda | Helper::CudaSpeech | Helper::Translate | Helper::CudaTranslate => self.off("ai"),
            Helper::Links => self.off("downloads"),
            Helper::Tunnel => self.off("internet"),
            _ => false,
        }
    }
    fn stops(&self, verb: &str) -> bool {
        match verb {
            "load" | "download" | "downloads" => self.off("downloads"),
            "send" | "devices" | "tell" => self.off("devices"),
            "phone" => self.off("phone"),
            "translate" => self.off("ai"),
            _ => false,
        }
    }
}

unsafe fn text(root: HKEY, path: &str, name: &str) -> Option<String> {
    let mut b = vec![0u16; 4096];
    let mut n = (b.len() * 2) as u32;
    RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
    b.truncate((n as usize / 2).saturating_sub(1));
    Some(String::from_utf16_lossy(&b)).filter(|s| !s.trim().is_empty())
}

unsafe fn number(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)).ok().ok().map(|_| v)
}

unsafe fn names(root: HKEY, path: &str) -> Vec<String> {
    let mut k = HKEY::default();
    let mut v = vec![];
    if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut k).is_err() { return v; }
    for i in 0..500 {
        let mut b = [0u16; 256];
        let mut n = b.len() as u32;
        if RegEnumValueW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() { break; }
        v.push(String::from_utf16_lossy(&b[..n as usize]));
    }
    let _ = RegCloseKey(k);
    v
}

fn read(path: &str) -> Rules {
    let mut r = Rules::default();
    let deep = format!("{path}\\Settings");
    unsafe {
        for (what, name) in OFF {
            if number(HKEY_LOCAL_MACHINE, path, name).or_else(|| number(HKEY_CURRENT_USER, path, name)).is_some_and(|v| v != 0) { r.off.push(what); }
        }
        r.from = text(HKEY_LOCAL_MACHINE, path, "ModulesFolder").or_else(|| text(HKEY_CURRENT_USER, path, "ModulesFolder")).map(PathBuf::from);
        for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            for n in names(root, &deep) { if let Some(v) = text(root, &deep, &n) { r.set.insert(n, v); } }
        }
    }
    r
}

/// For tests and pictures: NoAi NoDownloads app.sounds=yes
#[cfg(debug_assertions)]
fn made_up(t: &str) -> Rules {
    let mut r = Rules::default();
    for w in t.split_whitespace() {
        match w.split_once('=') {
            Some(("ModulesFolder", v)) => r.from = Some(v.into()),
            Some((k, v)) => { r.set.insert(k.into(), v.into()); }
            None => r.off.extend(OFF.iter().find(|o| o.1 == w).map(|o| o.0)),
        }
    }
    r
}

/// Read once, when Gyre starts.
fn rules() -> &'static Rules {
    static R: OnceLock<Rules> = OnceLock::new();
    R.get_or_init(|| {
        #[cfg(debug_assertions)]
        if let Ok(t) = std::env::var("GYRE_POLICY") { return made_up(&t); }
        read("Software\\Policies\\Gyre")
    })
}

/// Whether the company has any say here.
pub fn any() -> bool {
    *rules() != Rules::default()
}
pub fn off(what: &str) -> bool {
    rules().off(what)
}
pub fn fixed(key: &str, now: &str) -> Option<String> {
    rules().fixed(key, now)
}
/// Whether a person cannot change this setting.
pub fn locked(key: &str) -> bool {
    any() && rules().fixed(key, "").is_some()
}
pub fn refuses(h: Helper) -> bool {
    rules().refuses(h)
}
pub fn stops(verb: &str) -> bool {
    rules().stops(verb)
}
/// An error in plain words when this is not wanted.
pub fn allow(what: &str) -> Result<()> {
    if off(what) || stops(what) { bail!(WORDS) }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_company_can_turn_things_off() {
        let r = made_up("NoAi NoInternet app.sounds=yes dev.folder=X:/in");
        assert!(r.off("ai") && r.off("downloads") && r.off("updates") && !r.off("devices") && !r.off("phone"));
        assert_eq!(r.fixed("app.updates", "auto").as_deref(), Some("off"));
        assert_eq!((r.fixed("dev.reach", "far").as_deref(), r.fixed("dev.reach", "off")), (Some("near"), None));
        assert_eq!((r.fixed("app.sounds", "no").as_deref(), r.fixed("app.loud", "60")), (Some("yes"), None));
        assert!(r.refuses(Helper::Upscale) && r.refuses(Helper::Links) && !r.refuses(Helper::Ffmpeg) && !r.refuses(Helper::Tesseract));
        assert!(r.stops("load") && !r.stops("send") && !Rules::default().stops("load"));
        let r = made_up("NoDevices ModulesFolder=//server/gyre");
        assert_eq!((r.fixed("dev.reach", "far").as_deref(), r.fixed("mod.folder", "").as_deref()), (Some("off"), Some("//server/gyre")));
    }

    #[test]
    fn the_registry_is_read() {
        // the same reader, on a key of the test's own
        let path = format!("Software\\GyreTest{}", std::process::id());
        let run = |a: &[&str]| assert!(std::process::Command::new("reg").args(a).output().unwrap().status.success());
        let k = format!("HKCU\\{path}");
        run(&["add", &k, "/v", "NoAi", "/t", "REG_DWORD", "/d", "1", "/f"]);
        run(&["add", &k, "/v", "NoPhone", "/t", "REG_DWORD", "/d", "0", "/f"]);
        run(&["add", &k, "/v", "ModulesFolder", "/t", "REG_SZ", "/d", "D:\\modules", "/f"]);
        run(&["add", &format!("{k}\\Settings"), "/v", "jpg.quality", "/t", "REG_SZ", "/d", "95", "/f"]);
        let r = read(&path);
        run(&["delete", &k, "/f"]);
        assert_eq!(r, Rules { off: vec!["ai"], from: Some("D:\\modules".into()), set: [("jpg.quality".to_string(), "95".to_string())].into() });
        assert_eq!(read(&path), Rules::default());
    }
}
