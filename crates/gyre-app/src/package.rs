//! Gyre as a package from the Microsoft Store. There Windows brings new versions, starts Gyre with the PC and shows it
//! in the right click menu, all from what the package says (`tools/store.py`). What a package writes to the registry
//! stays its own, so the entries of `explorer.rs` would reach nobody.

use anyhow::{bail, Result};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::core::{h, PWSTR};
use windows::ApplicationModel::Activation::ActivationKind;
use windows::ApplicationModel::{AppInstance, StartupTask, StartupTaskState as Is};
use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::Storage::Packaging::Appx::{GetCurrentPackageFamilyName, GetCurrentPackagePath};

fn ask(f: impl Fn(*mut u32, Option<PWSTR>) -> WIN32_ERROR) -> Option<String> {
    let mut n = 0;
    let _ = f(&mut n, None);
    let mut text = vec![0u16; n as usize];
    if n == 0 || f(&mut n, Some(PWSTR(text.as_mut_ptr()))).is_err() { return None; }
    Some(String::from_utf16_lossy(&text[..(n as usize).saturating_sub(1)]))
}

/// The name Windows knows the package by. A program that another package started has the name of that one, so the
/// place counts as well.
fn family() -> Option<&'static str> {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    NAME.get_or_init(|| {
        let at = ask(|n, t| unsafe { GetCurrentPackagePath(n, t) })?;
        if !within(&std::env::current_exe().ok()?, Path::new(&at)) { return None; }
        ask(|n, t| unsafe { GetCurrentPackageFamilyName(n, t) })
    }).as_deref()
}

fn within(exe: &Path, folder: &Path) -> bool {
    let plain = |p: &Path| PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase());
    plain(exe).starts_with(plain(folder))
}

pub fn is() -> bool {
    family().is_some()
}

/// The folder every other program sees under the same name, which is not so for the rest of AppData.
pub fn data() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Packages").join(family()?).join("LocalState"))
}

/// The part in the right click menu (`gyre-menu`) looks for this file, because Windows cannot take the entry away.
fn no_menu() -> Option<PathBuf> {
    Some(data()?.join("no-menu"))
}

pub fn in_menu() -> bool {
    no_menu().is_some_and(|f| !f.exists())
}

pub fn set_menu(on: bool) -> Result<()> {
    let Some(f) = no_menu() else { return Ok(()) };
    if !on { return crate::store::write(&f, ""); }
    match std::fs::remove_file(f) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()), _ => Ok(()) }
}

/// Windows answers these from another thread, and the one with the windows must not wait for that with its hands full.
fn aside<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    std::thread::spawn(f).join().unwrap_or_else(|_| bail!("Windows did not answer"))
}

pub fn at_start() -> bool {
    aside(|| Ok(matches!(StartupTask::GetAsync(h!("Gyre"))?.join()?.State()?, Is::Enabled | Is::EnabledByPolicy))).unwrap_or(false)
}

pub fn set_at_start(on: bool) -> Result<()> {
    aside(move || {
        let task = StartupTask::GetAsync(h!("Gyre"))?.join()?;
        if !on { return Ok(task.Disable()?); }
        match task.RequestEnableAsync()?.join()? {
            Is::DisabledByUser => bail!("Windows keeps this off. Turn Gyre on in the Task Manager, under Startup apps"),
            Is::DisabledByPolicy => bail!("{}", gyre_tools::policy::WORDS),
            _ => Ok(()),
        }
    })
}

/// Windows started Gyre because the PC did, so no window opens.
pub fn with_windows() -> bool {
    is() && aside(|| Ok(AppInstance::GetActivatedEventArgs()?.Kind()? == ActivationKind::StartupTask)).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_own_folder_counts() {
        let at = Path::new(r"C:\Program Files\WindowsApps\Yume.Gyre_0.3.0.0_x64__abc");
        assert!(within(&at.join("gyre.exe"), at));
        assert!(within(Path::new(r"\\?\c:\program files\windowsapps\yume.gyre_0.3.0.0_x64__abc\gyre.exe"), at));
        assert!(!within(Path::new(r"C:\Tools\gyre.exe"), at));
        // cargo runs this, not the Store
        assert!(!is() && data().is_none() && !in_menu());
    }
}
