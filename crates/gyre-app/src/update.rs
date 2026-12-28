//! Keeps Gyre up to date. It asks GitHub for the newest release, fetches it, checks it and puts it in place of
//! this one. Nothing about the person or the PC is sent.

use crate::app::{hand, Event};
use crate::notes::{self, version, Note};
use crate::shell;
use crate::{desk, store};
use anyhow::{anyhow, bail, Context, Result};
use gyre_tools::{net, prefs, CancelToken, Cx};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;

pub const HERE: &str = env!("CARGO_PKG_VERSION");
const RELEASE: &str = "https://github.com/1nf3rn0TV/gyre/releases/latest/download/update.json";
const NEWS: &str = "https://gyre.rip/news.json";
pub const PAGE: &str = "https://github.com/1nf3rn0TV/gyre/releases/latest";

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Quiet,
    Looking,
    /// There is nothing newer.
    Newest,
    /// A newer one is there, and waits for a yes.
    Found(String),
    Getting(String, f32),
    /// It is on this PC and was tried: the next start is the new one.
    Ready(String, PathBuf),
    /// The installer owns the files. A second click must not start another swap.
    Restarting,
    Failed(String),
}

static NOW: Mutex<State> = Mutex::new(State::Quiet);
static BUSY: AtomicBool = AtomicBool::new(false);

pub fn state() -> State {
    NOW.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
fn set(s: State) {
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = s;
    crate::app::wake();
}

/// In words, for the settings.
pub fn words() -> Option<String> {
    Some(match state() {
        State::Quiet => return None,
        State::Looking => "Looking for a newer version".into(),
        State::Newest => "This is the newest version".into(),
        State::Found(v) => format!("Gyre {v} is here"),
        State::Getting(v, f) => format!("Fetching Gyre {v}, {:.0}%", f * 100.0),
        State::Ready(v, _) => format!("Gyre {v} is ready"),
        State::Restarting => RESTART_TITLE.into(),
        State::Failed(e) => format!("No update: {e}"),
    })
}

fn dir() -> PathBuf {
    store::home().join("updates")
}

/// How often the new one could not be put in place by itself. After that it waits for a click, or for the way out.
static QUIET_TRIES: AtomicU32 = AtomicU32::new(0);
const ENOUGH: u32 = 5;

/// Look now and then, for as long as Gyre runs.
pub fn start() {
    std::thread::spawn(|| {
        clean();
        // tests with a folder in place of the web do not wait for hours
        let quick = local("/").is_some();
        std::thread::sleep(Duration::from_secs(if quick { 2 } else { 12 }));
        loop {
            if prefs::get("app.updates") != "off" {
                look(false);
            }
            for _ in 0..60 {
                std::thread::sleep(Duration::from_secs(if quick { 5 } else { 60 }));
                // the new one takes over when nobody is looking. Windows Installer would ask for admin rights, so
                // that one waits for a click
                if matches!(state(), State::Ready(..)) && !from_msi() && prefs::get("app.updates") == "auto" && QUIET_TRIES.load(Relaxed) < ENOUGH && (quick || desk::away() > Duration::from_secs(240)) {
                    hand(Event::Restart(true));
                }
            }
        }
    });
}

/// What an earlier version left behind.
fn clean() {
    if let Ok(exe) = std::env::current_exe() {
        for old in ["old", "new"].map(String::from).into_iter().chain((2..=50).map(|n| format!("old{n}"))) {
            let _ = std::fs::remove_file(exe.with_extension(old));
        }
    }
    for f in std::fs::read_dir(dir()).into_iter().flatten().flatten().map(|f| f.path()) {
        let name = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if name.strip_prefix("gyre-").is_some_and(|v| version(v) <= version(HERE)) {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// How the notes of all versions are doing, for the window that shows them.
#[derive(Clone, PartialEq)]
pub enum Fetch {
    Not,
    Busy,
    Here,
    Failed(String),
}
static NOTES: Mutex<Fetch> = Mutex::new(Fetch::Not);

pub fn fetched() -> Fetch {
    NOTES.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Get the notes of all versions, for someone who opens the window before Gyre has looked for a new one.
pub fn fetch_notes() {
    let set = |f: Fetch| *NOTES.lock().unwrap_or_else(|e| e.into_inner()) = f;
    if fetched() == Fetch::Busy { return; }
    set(Fetch::Busy);
    std::thread::spawn(move || {
        let got = gyre_tools::policy::allow("news").and_then(|_| ask(RELEASE)).map(|v| notes::learn(notes::list(v.get("notes").unwrap_or(&Value::Null), true)));
        set(match got {
            Ok(()) => Fetch::Here,
            Err(e) => {
                crate::app::log(&format!("no notes: {e:#}"));
                Fetch::Failed(crate::jobs::plain(&e))
            }
        });
    });
}

/// Look for a newer version and for messages. `asked` when a person pressed the button.
pub fn look(asked: bool) {
    if gyre_tools::policy::off("updates") && gyre_tools::policy::off("news") {
        if asked { set(State::Failed(gyre_tools::policy::WORDS.into())); }
        return;
    }
    if BUSY.swap(true, Relaxed) {
        return;
    }
    if gyre_tools::policy::off("updates") {
        if asked { set(State::Failed(gyre_tools::policy::WORDS.into())); }
    } else if crate::package::is() {
        // the Store brings new versions, and Windows would not let Gyre change its own files
        if asked { shell::open("ms-windows-store://downloadsandupdates"); }
    } else if !matches!(state(), State::Ready(..) | State::Restarting) {
        if asked {
            set(State::Looking);
        }
        if let Err(e) = newer(asked) {
            let e = crate::jobs::plain(&e);
            crate::app::log(&format!("no update: {e}"));
            set(if asked { State::Failed(e) } else { State::Quiet });
        }
    }
    if let Err(e) = gyre_tools::policy::allow("news").and_then(|_| messages()) {
        crate::app::log(&format!("no messages: {e:#}"));
    }
    BUSY.store(false, Relaxed);
}

/// Fetch the version that was found.
pub fn take() {
    std::thread::spawn(|| {
        if !BUSY.swap(true, Relaxed) {
            if let Err(e) = newer(true) {
                set(State::Failed(crate::jobs::plain(&e)));
            }
            BUSY.store(false, Relaxed);
        }
    });
}

/// A small file from the web. While Gyre is built, it can come from a folder instead.
fn ask(url: &str) -> Result<Value> {
    let bytes = match local(url) {
        Some(p) => std::fs::read(p)?,
        None => net::get(url, "", 2 << 20)?,
    };
    serde_json::from_slice(&bytes).context("The answer could not be read")
}

fn local(url: &str) -> Option<PathBuf> {
    let d = cfg!(debug_assertions).then(|| std::env::var_os("GYRE_UPDATES")).flatten()?;
    Some(PathBuf::from(d).join(url.rsplit('/').next()?))
}

pub struct Newest {
    pub version: String,
    url: String,
    sha: String,
}

/// `{"version": "0.2.0", "notes": [...], "files": {"x64": {"exe": {"url", "sha256"}, "msi": {...}}, "arm64": {...}}}`
fn read(v: &Value, msi: bool) -> Result<Newest> {
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(String::from).with_context(|| format!("The answer has no {k}"));
    let f = v.get("files").and_then(|f| f.get(desk::processor())).and_then(|f| f.get(if msi { "msi" } else { "exe" })).context("There is no file for this PC")?;
    let n = Newest { version: text(v, "version")?, url: text(f, "url")?, sha: text(f, "sha256")? };
    if !n.url.starts_with("https://github.com/1nf3rn0TV/gyre/releases/download/") || n.sha.len() != 64 {
        bail!("The answer points somewhere else");
    }
    Ok(n)
}

fn newer(asked: bool) -> Result<()> {
    let v = ask(RELEASE)?;
    notes::learn(notes::list(v.get("notes").unwrap_or(&Value::Null), true));
    let msi = from_msi();
    let n = read(&v, msi)?;
    if version(&n.version) <= version(HERE) {
        set(if asked { State::Newest } else { State::Quiet });
        return Ok(());
    }
    if !asked && prefs::get("app.updates") == "ask" {
        if state() != State::Found(n.version.clone()) {
            set(State::Found(n.version.clone()));
            hand(Event::Update);
        }
        return Ok(());
    }
    let to = dir().join(format!("gyre-{}.{}", n.version, if msi { "msi" } else { "exe" }));
    std::fs::create_dir_all(dir())?;
    if !net::hash_file(&to).is_ok_and(|h| h.eq_ignore_ascii_case(&n.sha)) {
        let never = CancelToken::new();
        let say = |f: f32| set(State::Getting(n.version.clone(), f));
        match local(&n.url) {
            Some(p) => {
                std::fs::copy(p, &to)?;
                if !net::hash_file(&to)?.eq_ignore_ascii_case(&n.sha) {
                    bail!("The download did not arrive as it should. Nothing was kept.");
                }
            }
            None => net::download(&n.url, &to, &n.sha, Cx { say: &say, cancel: &never })?,
        }
    }
    trust(&to)?;
    if !msi {
        runs(&to, &n.version)?;
    }
    set(State::Ready(n.version, to));
    hand(Event::Update);
    Ok(())
}

fn messages() -> Result<()> {
    if !prefs::on("app.news") {
        return Ok(());
    }
    let all = notes::list(&ask(NEWS)?, false);
    if prefs::get("app.read").is_empty() {
        // someone who starts with Gyre today does not need the messages of last year. Something has to be written
        // down even when there are none yet, or the first one would be missed
        notes::was_read(&all.iter().map(|n| n.id.clone()).max().unwrap_or_default().max("0".into()));
    }
    let new = notes::unread(&all).into_iter().max_by(|a, b| a.id.cmp(&b.id));
    notes::learn(all);
    // it counts as read when it was opened or closed, so it comes back when Gyre restarts before that
    static SHOWN: Mutex<String> = Mutex::new(String::new());
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = new.filter(|n| n.id > *shown) {
        *shown = n.id.clone();
        hand(Event::Message(Box::new(n)));
    }
    Ok(())
}

/// Once Gyre is signed, only a Gyre with the same signature can follow it.
fn trust(new: &Path) -> Result<()> {
    if let Some(mine) = std::env::current_exe().ok().and_then(|p| desk::signer(&p)) {
        if desk::signer(new).as_ref() != Some(&mine) {
            let _ = std::fs::remove_file(new);
            bail!("The new version is not signed like this one, so it was thrown away");
        }
    }
    Ok(())
}

/// The new one has to say its name before it takes over. This finds a broken file, and one for another kind of PC.
fn runs(new: &Path, v: &str) -> Result<()> {
    let out = gyre_engines::tools::hidden_command(new).arg("--version").output().context("The new version does not start on this PC")?;
    if String::from_utf8_lossy(&out.stdout).trim() != format!("Gyre {v}") {
        bail!("The new version does not start on this PC");
    }
    Ok(())
}

/// Installed by Windows Installer, which wants to do updates itself.
fn from_msi() -> bool {
    let Some(d) = shell::reg_machine(r"Software\Gyre", "Folder") else { return false };
    std::env::current_exe().is_ok_and(|e| e.parent().is_some_and(|p| p == Path::new(d.trim_end_matches('\\'))))
}

pub const RESTART_TITLE: &str = "Updating Gyre…";
pub const RESTART_NOTE: &str = "Gyre will restart automatically.";
const READ_TIME: Duration = Duration::from_millis(1350);

/// Only one caller can take the downloaded file. Keep its identity for a retry.
fn claim_restart(now: &mut State) -> Option<(String, PathBuf)> {
    let State::Ready(v, file) = now else { return None };
    let ready = (v.clone(), file.clone());
    *now = State::Restarting;
    Some(ready)
}

/// Called on the window thread. Keep it free to paint and take messages even if a scanner
/// holds the executable for a few seconds. Only the worker waits for the notice to be readable.
pub fn restart(calm: bool) -> Result<()> {
    let Some((v, file)) = claim_restart(&mut NOW.lock().unwrap_or_else(|e| e.into_inner())) else { return Ok(()) };
    crate::app::wake();
    let ready = State::Ready(v.clone(), file.clone());
    let began = std::time::Instant::now();
    let worker = std::thread::Builder::new().name("gyre-update".into()).spawn(move || {
        let start = || -> Result<()> {
            if let Some(exe) = install(&v, &file)? {
                std::process::Command::new(exe).arg("--again").arg(std::process::id().to_string()).spawn()
                    .context("Gyre could not start the new version")?;
            }
            Ok(())
        };
        match start() {
            Ok(()) => {
                if !calm {
                    std::thread::sleep(READ_TIME.saturating_sub(began.elapsed()));
                }
                hand(Event::FinishRestart);
            }
            Err(e) => {
                // Keep the downloaded file and let the person try again.
                set(State::Ready(v, file));
                crate::app::log(&format!("no update: {e:#}"));
                if !calm || failed_quietly() {
                    hand(Event::Tell("Gyre is still open".into(), "Try Restart again shortly.".into()));
                }
            }
        }
    });
    if let Err(e) = worker {
        set(ready);
        return Err(e.into());
    }
    Ok(())
}

/// Put the new one in place. Answers with what to start, unless something else will start it.
fn install(v: &str, file: &Path) -> Result<Option<PathBuf>> {
    let exe = std::env::current_exe()?;
    if from_msi() {
        // this exe is about to be replaced, so a copy of it waits for the end
        let helper = dir().join("helper.exe");
        std::fs::copy(&exe, &helper)?;
        std::process::Command::new(helper).arg("--after-msi").arg(file).arg(&exe).arg(std::process::id().to_string()).spawn()?;
        return Ok(None);
    }
    swap(&exe, file, 20).map_err(|e| anyhow!("Gyre could not write to its folder. Get the new version from the website. ({e})"))?;
    crate::setup::is_now(v);
    Ok(Some(exe))
}

/// Gyre is closing anyway, so its next start can be the new one.
pub fn on_the_way_out() {
    let State::Ready(v, file) = state() else { return };
    if !from_msi() {
        if let Err(e) = install(&v, &file) {
            crate::app::log(&format!("no update: {e:#}"));
        }
    }
}

/// Put a new program in the place of another one, or of none. A running exe can be renamed, but not written to.
/// `tries` is how often a file that somebody reads is asked for, ten times a second. When it does not work, the old
/// program is back where it was.
pub fn swap(exe: &Path, new: &Path, tries: u32) -> std::io::Result<()> {
    let next = exe.with_extension("new");
    // an AI app may still run the one before, and a program that runs can not be replaced
    let old = std::iter::once("old".to_string()).chain((2..).map(|n| format!("old{n}"))).map(|e| exe.with_extension(e)).take(50).find(|o| std::fs::remove_file(o).is_ok() || !o.exists()).unwrap_or_else(|| exe.with_extension("old"));
    let there = exe.exists();
    let done = std::fs::copy(new, &next).and_then(|_| if there { moved(exe, &old, tries) } else { Ok(()) }).and_then(|_| {
        moved(&next, exe, tries).inspect_err(|_| {
            if there { let _ = moved(&old, exe, tries); }
        })
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&next);
    }
    done
}

/// Virus scanners read a new program for a moment, and a file that somebody reads cannot be renamed. They let go soon.
pub fn moved(from: &Path, to: &Path, tries: u32) -> std::io::Result<()> {
    let mut left = tries;
    loop {
        match std::fs::rename(from, to) {
            Err(e) if left > 0 && matches!(e.raw_os_error(), Some(5 | 32 | 33)) => std::thread::sleep(Duration::from_millis(100)),
            r => return r,
        }
        left -= 1;
    }
}

/// It did not work while nobody was looking. True when it is time to say so: once, after a few tries.
pub fn failed_quietly() -> bool {
    QUIET_TRIES.fetch_add(1, Relaxed) + 1 == ENOUGH
}

/// The new process can start loading while the old windows fade. Wait for their owner
/// to release the single-instance lock, without adding a fixed gap after the fade.
/// Older versions did not supply their process ID.
pub fn wait_for_exit(pid: Option<&String>, legacy_ms: u64) {
    use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    let Some(pid) = pid.and_then(|s| s.parse::<u32>().ok()) else {
        std::thread::sleep(Duration::from_millis(legacy_ms));
        return;
    };
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(h, 30_000);
            let _ = windows::Win32::Foundation::CloseHandle(h);
        }
    }
}

/// The copy that waits for Windows Installer: `--after-msi <msi> <exe> [pid]`.
pub fn after_msi(args: &[String]) -> Result<()> {
    let [msi, exe, rest @ ..] = args else { bail!("--after-msi <msi> <exe> [pid]") };
    wait_for_exit(rest.first(), 1500);
    let done = std::process::Command::new("msiexec.exe").arg("/i").arg(msi).args(["/passive", "/norestart"]).status()?;
    // The old instance was already gone before Windows Installer started.
    std::process::Command::new(exe).arg("--again").arg(std::process::id().to_string()).spawn()?;
    if !done.success() {
        bail!("Windows Installer answered {done}");
    }
    Ok(())
}

/// The notes to show whole, and those to list below: everything after the version this person knew, or only the newest.
pub fn whats_new(seen: &str) -> (Vec<Note>, Vec<Note>) {
    let mut v = notes::releases();
    let known = version(if seen.is_empty() { HERE } else { seen });
    let n = v.iter().filter(|n| version(&n.id) > known).count().max(1);
    let older = v.split_off(n.min(v.len()));
    (v, older)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_ready_update_can_restart_and_its_file_can_be_retried() {
        let mut now = State::Getting("2.0.0".into(), 0.9);
        assert!(claim_restart(&mut now).is_none());
        assert!(matches!(now, State::Getting(..)));
        let file = PathBuf::from("updates/gyre-2.0.0.exe");
        now = State::Ready("2.0.0".into(), file.clone());
        let (version, path) = claim_restart(&mut now).unwrap();
        assert_eq!(now, State::Restarting);
        assert!(claim_restart(&mut now).is_none(), "second click while swapping");
        now = State::Ready(version, path);
        assert_eq!(claim_restart(&mut now), Some(("2.0.0".into(), file)));
    }

    #[test]
    fn an_update_is_only_taken_from_the_releases_of_gyre() {
        let make = |url: &str, sha: &str| serde_json::json!({"version": "9.0.0", "files": {desk::processor(): {"exe": {"url": url, "sha256": sha}}}});
        let sha = "0".repeat(64);
        let good = "https://github.com/1nf3rn0TV/gyre/releases/download/v9.0.0/Gyre-Setup-x64.exe";
        assert_eq!(read(&make(good, &sha), false).unwrap().version, "9.0.0");
        assert!(read(&make(good, "abc"), false).is_err());
        assert!(read(&make(good, &sha), true).is_err(), "there is no msi in it");
        for bad in ["http://github.com/1nf3rn0TV/gyre/releases/download/a.exe", "https://github.com/someone/gyre/releases/download/a.exe", "https://example.org/a.exe"] {
            assert!(read(&make(bad, &sha), false).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_new_one_takes_the_place_of_the_old_one() {
        let t = gyre_tools::Temp::new().unwrap();
        let (exe, new) = (t.0.join("gyre.exe"), t.0.join("gyre-9.exe"));
        std::fs::write(&exe, "old").unwrap();
        std::fs::write(&new, "new").unwrap();
        swap(&exe, &new, 20).unwrap();
        assert_eq!((std::fs::read(&exe).unwrap(), std::fs::read(exe.with_extension("old")).unwrap()), (b"new".to_vec(), b"old".to_vec()));
        // and once more, over the leftovers of the first time
        std::fs::write(&new, "newer").unwrap();
        swap(&exe, &new, 20).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"newer");
        assert!(!exe.with_extension("new").exists());
        // when it cannot work, the old one stays
        std::fs::remove_file(&new).unwrap();
        assert!(swap(&exe, &new, 20).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"newer");
    }

    /// Virus scanners read a new program for a moment, and Windows does not rename a file that somebody reads.
    #[test]
    fn a_program_that_somebody_reads_is_waited_for() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = std::env::temp_dir().join(format!("gyre-swap-busy-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (exe, new) = (d.join("gyre.exe"), d.join("new.exe"));
        std::fs::write(&exe, "old").unwrap();
        std::fs::write(&new, "new").unwrap();
        // reading, and others may read as well, but not rename
        let read = || std::fs::OpenOptions::new().read(true).share_mode(1).open(&exe).unwrap();
        let held = read();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            drop(held);
        });
        swap(&exe, &new, 20).unwrap();
        t.join().unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        // nothing there yet: the setup on a new PC
        let fresh = d.join("fresh.exe");
        swap(&fresh, &new, 20).unwrap();
        assert!(std::fs::read_to_string(&fresh).unwrap() == "new" && !fresh.with_extension("old").exists());
        // when it never lets go, the old one stays whole and nothing is left lying around
        std::fs::write(&new, "newer").unwrap();
        let held = read();
        assert!(swap(&exe, &new, 20).is_err());
        drop(held);
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        assert!(!exe.with_extension("new").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
