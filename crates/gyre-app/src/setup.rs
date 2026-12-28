//! Putting Gyre on a PC, and taking it off again. The setup is Gyre itself: when its file has "setup" in its name it
//! opens the window of `installer.rs`. So there is one program to build and to sign, and the modules and their settings
//! look the same here as later in the app.

use crate::app::log;
use crate::text::Wide;
use crate::{shell, store};
use anyhow::{anyhow, bail, Context, Result};
use gyre_tools::helper::Helper;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::{w, Interface, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Where Windows lists what can be removed.
const LISTED: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Gyre";

pub fn is_setup() -> bool {
    std::env::current_exe().is_ok_and(|e| e.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup")))
}

/// Opened from inside a zip: WinRAR, 7-Zip and Explorer unpack to a place that is soon gone, and what Gyre would write
/// about itself into Windows would lead nowhere. So such a copy offers to install itself.
pub fn fleeting() -> bool {
    std::env::var_os("GYRE_HOME").is_none() && std::env::current_exe().is_ok_and(|e| !e.with_file_name("portable.txt").exists() && inside(&e, &std::env::temp_dir()))
}

fn inside(file: &Path, folder: &Path) -> bool {
    // both the long way round, because Windows may give one of them with short names
    match (file.canonicalize(), folder.canonicalize()) { (Ok(f), Ok(d)) => f.starts_with(d), _ => false }
}

/// The folder Gyre is installed in, when it was installed by this setup.
pub fn installed() -> Option<PathBuf> {
    shell::reg_get(LISTED, "InstallLocation").map(PathBuf::from).filter(|p| p.is_absolute())
}

/// The version of it.
pub fn version_there() -> Option<String> {
    installed().filter(|d| d.join("gyre.exe").exists()).and_then(|_| shell::reg_get(LISTED, "DisplayVersion"))
}

/// The folder of a Gyre that the MSI put here for everyone. Two of them would only fight over the same files and menus.
pub fn everyones() -> Option<PathBuf> {
    shell::reg_machine(r"Software\Gyre", "Folder").map(PathBuf::from).filter(|p| p.join("gyre.exe").exists())
}

/// Where to install when nothing else was said. No admin rights are needed there.
pub fn usual() -> PathBuf {
    installed().unwrap_or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Programs").join("Gyre"))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub to: PathBuf,
    pub desktop: bool,
    pub at_start: bool,
    pub in_menu: bool,
    /// `gyre` can be typed in every console.
    pub typed: bool,
    pub modules: Vec<Helper>,
}

impl Plan {
    pub fn new() -> Plan {
        let there = installed().is_some();
        Plan { to: usual(), desktop: there && shortcut(true).is_some_and(|p| p.exists()), at_start: !there || shell::starts_something(), in_menu: !there || shell::menu_of_something(), typed: crate::cli::everywhere(), modules: vec![] }
    }

    /// `/S /DIR=C:\Tools\Gyre /MODULES=ffmpeg,upscale /DESKTOP /PATH /NOSTART /NOMENU`
    pub fn read(args: &[String]) -> Result<Plan> {
        let mut p = Plan::new();
        for a in args {
            let (k, v) = a.split_once('=').unwrap_or((a, ""));
            match k.trim_start_matches(['/', '-']).to_lowercase().as_str() {
                "s" | "silent" | "verysilent" | "quiet" => {}
                "d" | "dir" => p.to = Some(PathBuf::from(v)).filter(|d| d.is_absolute()).context("/DIR wants a whole path, such as C:\\Tools\\Gyre")?,
                "modules" => p.modules = modules(v)?,
                "desktop" => p.desktop = true,
                "path" => p.typed = true,
                "nostart" => p.at_start = false,
                "nomenu" => p.in_menu = false,
                o => bail!("The setup does not know {o}"),
            }
        }
        Ok(p)
    }
}

pub fn modules(list: &str) -> Result<Vec<Helper>> {
    list.split([',', ' ']).filter(|m| !m.is_empty()).map(|m| Helper::ALL.into_iter().find(|h| h.id() == m).with_context(|| format!("There is no module {m}"))).collect()
}

pub const PARTS: [&str; 3] = ["Gyre itself", "Start menu and Windows search", "Right click menu and links"];

/// Ask a running Gyre to close, and wait for it.
pub fn close_running() -> Result<()> {
    for i in 0..60 {
        let Ok(h) = (unsafe { FindWindowW(w!("GyreMain"), None) }) else { return Ok(()) };
        if i == 0 {
            let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    bail!("Gyre is still running. Quit it from its icon next to the clock, then try again")
}

/// Do it. Answers with the installed exe, and says which part of `PARTS` it comes to.
pub fn put(p: &Plan, say: &dyn Fn(usize)) -> Result<PathBuf> {
    if let Some(d) = everyones() { bail!("Gyre is already installed for everyone on this PC, in {}", d.display()); }
    let me = std::env::current_exe()?;
    say(0);
    close_running()?;
    std::fs::create_dir_all(&p.to).map_err(|_| cannot(&p.to))?;
    let exe = p.to.join("gyre.exe");
    // a virus scanner may read a program that was just written or just ended
    crate::update::swap(&exe, &me, 100).map_err(|e| {
        log(&format!("setup, {}: {e}", exe.display()));
        cannot(&p.to)
    })?;
    let text = exe.display().to_string();
    say(1);
    if let Some(l) = shortcut(false) {
        link(&l, &exe, "")?;
    }
    if let Some(l) = shortcut(true) {
        if p.desktop { link(&l, &exe, "")? } else { let _ = std::fs::remove_file(l); }
    }
    for (k, v) in [
        ("DisplayName", "Gyre".into()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").to_string()),
        ("Publisher", "Yume".into()),
        ("DisplayIcon", text.clone()),
        ("InstallLocation", p.to.display().to_string()),
        ("UninstallString", format!("\"{text}\" --uninstall")),
        ("QuietUninstallString", format!("\"{text}\" --uninstall /S")),
        ("URLInfoAbout", "https://gyre.rip/".into()),
        ("HelpLink", "https://gyre.rip/docs/".into()),
        ("URLUpdateInfo", crate::update::PAGE.into()),
    ] {
        shell::reg_set(LISTED, k, &v)?;
    }
    for (k, v) in [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", (std::fs::metadata(&exe)?.len() / 1024) as u32)] {
        shell::reg_set_number(LISTED, k, v)?;
    }
    say(2);
    crate::explorer::set_of(&text, p.in_menu)?;
    shell::set_links_of(&text)?;
    shell::set_at_start_of(&text, p.at_start)?;
    crate::cli::set_everywhere_of(&text, p.typed)?;
    Ok(exe)
}

fn cannot(d: &Path) -> anyhow::Error {
    anyhow!("Gyre cannot write to {}. Pick a folder of your own, or take the MSI, which can ask for admin rights", d.display())
}

/// Start what was installed, and let it fetch the modules.
pub fn start(exe: &Path, modules: &[Helper]) -> Result<()> {
    let ids: Vec<&str> = modules.iter().map(|h| h.id()).collect();
    std::process::Command::new(exe).arg("--installed").arg(ids.join(",")).current_dir(exe.parent().context("no folder")?).spawn()?;
    Ok(())
}

/// Without a window, for WinGet and people with many PCs.
pub fn quiet(args: &[String]) -> Result<()> {
    let p = Plan::read(args)?;
    let exe = put(&p, &|_| {}).inspect_err(|e| log(&format!("setup: {e:#}")))?;
    start(&exe, &p.modules)
}

/// After an update the list of Windows names the new version.
pub fn is_now(version: &str) {
    let here = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    if installed().is_some() && installed() == here {
        let _ = shell::reg_set(LISTED, "DisplayVersion", version);
    }
}

pub fn folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        Some(PathBuf::from(s?))
    }
}

fn shortcut(desktop: bool) -> Option<PathBuf> {
    folder(if desktop { &FOLDERID_Desktop } else { &FOLDERID_Programs }).map(|d| d.join("Gyre.lnk"))
}

pub fn link(at: &Path, exe: &Path, args: &str) -> Result<()> {
    let _com = shell::Com::new();
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(Wide::new(exe).ptr())?;
        l.SetArguments(Wide::new(args).ptr())?;
        l.SetWorkingDirectory(Wide::new(exe.parent().unwrap_or(exe)).ptr())?;
        l.SetDescription(w!("Drag a file and press Shift"))?;
        std::fs::create_dir_all(at.parent().context("no folder")?)?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)?;
    }
    Ok(())
}

/// How much the modules and pictures of the skins take, in bytes.
pub fn weight(d: &Path) -> u64 {
    std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| if e.path().is_dir() { weight(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) }).sum()
}

/// Take Gyre off this PC. Everything it added to Windows goes; settings and skins stay when `keep`.
pub fn leave(keep: bool) -> Result<()> {
    close_running()?;
    crate::agents::forget();
    shell::remove()?;
    for l in [shortcut(false), shortcut(true)].into_iter().flatten() {
        let _ = std::fs::remove_file(l);
    }
    // only folders that are named after Gyre and belong to it
    let mut gone = vec![store::modules_dir(), store::cache_dir(), store::workshop_dir(), store::home().join("updates")];
    if !keep {
        gone.push(store::skins_dir());
        for f in ["settings.toml", "problems.txt", "agents.jsonl"] {
            let _ = std::fs::remove_file(store::home().join(f));
        }
    }
    for d in gone {
        if d.is_dir() {
            if let Err(e) = std::fs::remove_dir_all(&d) {
                log(&format!("{} stays: {e}", d.display()));
            }
        }
    }
    // these are only empty when nothing of value is left in them
    for d in [store::home(), store::modules_dir().parent().unwrap_or(Path::new("")).to_path_buf()] {
        let _ = std::fs::remove_dir(d);
    }
    let dir = installed();
    shell::reg_remove(LISTED)?;
    if let Some(d) = dir {
        // an exe that runs can be moved, so its folder can go. Windows clears the temporary folder by itself
        let exe = d.join("gyre.exe");
        let away = std::env::temp_dir().join(format!("gyre-removed-{}.exe", std::process::id()));
        if crate::update::moved(&exe, &away, 30).is_err() {
            let _ = std::fs::remove_file(&exe);
        }
        for f in ["gyre.old", "gyre.new"] {
            let _ = std::fs::remove_file(d.join(f));
        }
        let _ = std::env::set_current_dir(std::env::temp_dir());
        let _ = std::fs::remove_dir(d);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_in_a_zip_is_noticed() {
        let d = std::env::temp_dir().join(format!("7zO{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("gyre.exe");
        std::fs::write(&f, "").unwrap();
        assert!(inside(&f, &std::env::temp_dir()) && !inside(&std::env::current_exe().unwrap(), &d));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_quiet_setup_reads_its_wishes() {
        let a = |t: &str| t.split(' ').map(String::from).collect::<Vec<_>>();
        let p = Plan::read(&a(r"/S /DIR=C:\Tools\Gyre /MODULES=ffmpeg,upscale /DESKTOP /PATH /NOSTART /NOMENU")).unwrap();
        assert_eq!(p, Plan { to: r"C:\Tools\Gyre".into(), desktop: true, at_start: false, in_menu: false, typed: true, modules: vec![Helper::Ffmpeg, Helper::Upscale] });
        for bad in ["/S /DIR=here", "/S /MODULES=ffmpeg,virus", "/S /FORMAT"] {
            assert!(Plan::read(&a(bad)).is_err(), "{bad}");
        }
    }
}
