//! Downloads: what waits, what runs and what is done. They have threads of their own, so a closed window changes
//! nothing, and after a restart they go on where they stopped.

use crate::jobs::{self, Finished, Job};
use crate::{app, desk, store};
use anyhow::{anyhow, bail, Result};
use gyre_tools::helper::{self, Helper};
use gyre_tools::load::{self, Look, Now, Want, What};
use gyre_tools::{prefs, CancelToken};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, Once};
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Is {
    #[default]
    Waits,
    Runs,
    Paused,
    Done,
    Failed,
}
const NAMES: [(&str, Is); 5] = [("waits", Is::Waits), ("runs", Is::Runs), ("paused", Is::Paused), ("done", Is::Done), ("failed", Is::Failed)];

#[derive(Clone, Debug, Default)]
pub struct State {
    pub is: Is,
    pub now: Now,
    /// How far it got, also while nothing says so.
    pub at: f32,
    pub title: String,
    pub thumb: String,
    pub files: Vec<PathBuf>,
    pub size: u64,
    pub why: String,
}

pub struct Load {
    pub id: u64,
    pub url: String,
    pub want: Want,
    /// The options as they were when it was asked for.
    opts: Vec<String>,
    pub to: PathBuf,
    state: Mutex<State>,
    stop: Mutex<CancelToken>,
    /// Held by the thread that works on it, so there is never a second one.
    busy: Mutex<()>,
    gone: AtomicBool,
    /// A card in the corner tells about it.
    pub carded: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Load {
    pub fn look<T>(&self, f: impl FnOnce(&State) -> T) -> T {
        f(&lock(&self.state))
    }
    fn change(&self, f: impl FnOnce(&mut State)) {
        f(&mut lock(&self.state))
    }
    pub fn is(&self) -> Is {
        self.look(|s| s.is)
    }
    /// The hidden folder where the parts come together. It is on the same disk as the result, so nothing is copied at the end.
    fn work(&self) -> PathBuf {
        self.to.join(format!(".gyre-{:x}", self.id))
    }
    pub fn title(&self) -> String {
        self.look(|s| if s.title.is_empty() { self.url.clone() } else { s.title.clone() })
    }
    fn needs(&self) -> bool {
        self.want.what != What::Picture
    }
}

static ALL: Mutex<Vec<Arc<Load>>> = Mutex::new(Vec::new());
static NEXT: AtomicU64 = AtomicU64::new(0);

fn file() -> PathBuf {
    store::home().join("downloads.json")
}

fn to_json(l: &Load) -> Value {
    let (s, w) = (l.look(Clone::clone), &l.want);
    json!({
        "id": l.id, "url": l.url, "to": l.to, "opts": l.opts,
        "what": match w.what { What::Film => "film", What::Sound => "sound", What::Mute => "mute", What::Picture => "picture" },
        "most": w.most, "side": w.side, "file": w.file, "from": w.from, "until": w.to, "before": w.before,
        "is": NAMES.iter().find(|n| n.1 == s.is).map_or("waits", |n| n.0), "at": s.at, "title": s.title, "thumb": s.thumb, "files": s.files, "size": s.size, "why": s.why,
    })
}

fn from_json(v: &Value) -> Option<Load> {
    let t = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let list = |k: &str| v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect::<Vec<_>>()).unwrap_or_default();
    let what = match t("what").as_str() { "sound" => What::Sound, "mute" => What::Mute, "picture" => What::Picture, _ => What::Film };
    let want = Want { what, most: v.get("most").and_then(Value::as_u64).unwrap_or(0) as u32, side: v.get("side").and_then(Value::as_u64).unwrap_or(0) as u32, file: t("file"), from: t("from"), to: t("until"), before: t("before") };
    let is = NAMES.iter().find(|n| n.0 == t("is")).map_or(Is::Waits, |n| n.1);
    let state = State { is, at: v.get("at").and_then(Value::as_f64).unwrap_or(0.0) as f32, title: t("title"), thumb: t("thumb"), files: list("files").into_iter().map(PathBuf::from).collect(), size: v.get("size").and_then(Value::as_u64).unwrap_or(0), why: t("why"), now: Now::default() };
    let to = PathBuf::from(t("to"));
    if !gyre_tools::link::is_link(&t("url")) || !to.is_absolute() { return None; }
    Some(Load { id: v.get("id").and_then(Value::as_u64)?, url: t("url"), want, opts: list("opts"), to, state: Mutex::new(state), stop: Default::default(), busy: Default::default(), gone: AtomicBool::new(false), carded: AtomicBool::new(false) })
}

/// What was there last time.
fn read() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let Some(v) = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return };
        let l: Vec<Arc<Load>> = v.as_array().into_iter().flatten().filter_map(from_json).map(Arc::new).collect();
        NEXT.store(l.iter().map(|l| l.id).max().unwrap_or(0), Relaxed);
        *lock(&ALL) = l;
    });
}

fn keep() {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let all = lock(&ALL).clone();
    // a long list of finished ones helps nobody
    let done = all.iter().filter(|l| l.is() == Is::Done).count().saturating_sub(200);
    let mut skip = done;
    let v: Vec<Value> = all.iter().filter(|l| { let old = l.is() == Is::Done && skip > 0; if old { skip -= 1; } !old }).map(|l| to_json(l)).collect();
    if v.is_empty() { let _ = std::fs::remove_file(file()); return; }
    if let Err(e) = store::write(&file(), &Value::from(v).to_string()) { app::log(&format!("The list of downloads: {e:#}")); }
}

/// All downloads, the newest last.
pub fn all() -> Vec<Arc<Load>> {
    read();
    lock(&ALL).clone()
}

/// At the start of Gyre: go on with what was cut off.
pub fn go_on() {
    if !file().exists() { return; }
    for l in all() {
        l.change(|s| if s.is == Is::Runs { s.is = Is::Waits });
    }
    turn();
}

pub fn busy() -> bool {
    lock(&ALL).iter().any(|l| matches!(l.is(), Is::Runs | Is::Waits))
}

/// Where downloads go.
pub fn folder() -> PathBuf {
    let own = prefs::get("load.folder");
    Some(PathBuf::from(own.trim())).filter(|d| d.is_absolute()).or_else(|| desk::known("downloads")).unwrap_or_else(std::env::temp_dir)
}

/// Counts up from the time, so a folder that was left behind is never taken for a new one.
fn new_id() -> u64 {
    let now = std::time::UNIX_EPOCH.elapsed().map_or(1, |d| d.as_millis() as u64);
    NEXT.fetch_update(Relaxed, Relaxed, |n| Some(now.max(n + 1))).map_or(now, |n| now.max(n + 1))
}

/// Put one in the queue. `look` is what the page said, when it was read before.
pub fn add(url: &str, want: Want, look: Option<&Look>, to: Option<PathBuf>) -> Arc<Load> {
    read();
    let state = State { title: look.map(|l| l.title.clone()).unwrap_or_default(), thumb: look.map(|l| l.thumb.clone()).unwrap_or_default(), ..Default::default() };
    let l = Arc::new(Load { id: new_id(), url: url.trim().into(), opts: load::args(&want), want, to: to.unwrap_or_else(folder), state: Mutex::new(state), stop: Default::default(), busy: Default::default(), gone: AtomicBool::new(false), carded: AtomicBool::new(false) });
    if let Some(j) = look.map(|l| &l.json).filter(|j| !j.is_empty()) {
        // the page was just read, so it starts without reading it again
        if hidden(&l.work()).is_ok() { let _ = std::fs::write(l.work().join("page.json"), j); }
    }
    lock(&ALL).push(l.clone());
    keep();
    turn();
    l
}

fn hidden(d: &Path) -> Result<()> {
    std::fs::create_dir_all(d)?;
    let _ = unsafe { SetFileAttributesW(&HSTRING::from(d), FILE_ATTRIBUTE_HIDDEN) };
    Ok(())
}

/// The modules that have to come first.
pub fn missing() -> Vec<Helper> {
    [Helper::Links, Helper::Ffmpeg].into_iter().filter(|h| !helper::is_ready(*h)).collect()
}

/// Fetch them, then start what waits.
pub fn get_modules() {
    static ONE: AtomicBool = AtomicBool::new(false);
    if ONE.swap(true, Relaxed) { return; }
    let jobs: Vec<Arc<Job>> = missing().into_iter().map(|h| jobs::fetch(h, None)).collect();
    std::thread::spawn(move || {
        let mut bad = None;
        for j in jobs {
            loop {
                match j.look(|s| s.end.clone()) {
                    None => std::thread::sleep(Duration::from_millis(80)),
                    Some(Err(e)) => { bad = Some(e.words()); break }
                    Some(Ok(_)) => break,
                }
            }
        }
        ONE.store(false, Relaxed);
        match bad {
            Some(e) => {
                for l in all().iter().filter(|l| l.is() == Is::Waits && l.needs()) { l.change(|s| (s.is, s.why) = (Is::Failed, e.clone())); }
                keep();
                app::wake();
            }
            None => turn(),
        }
    });
}

/// Start as many as may run side by side.
fn turn() {
    let mut start = vec![];
    let mut wait = false;
    {
        let all = lock(&ALL);
        let mut free = (prefs::num("load.many").max(1.0) as usize).saturating_sub(all.iter().filter(|l| l.is() == Is::Runs).count());
        let ready = missing().is_empty();
        for l in all.iter().filter(|l| l.is() == Is::Waits) {
            if free == 0 { break; }
            if l.needs() && !ready { wait = true; continue; }
            l.change(|s| { s.is = Is::Runs; s.why.clear(); s.now = Now { says: "Starting".into(), ..Default::default() }; });
            free -= 1;
            start.push(l.clone());
        }
    }
    if wait { get_modules(); }
    for l in start {
        std::thread::spawn(move || {
            work(&l);
            keep();
            turn();
            app::wake();
        });
    }
    app::wake();
}

fn work(l: &Arc<Load>) {
    let _one = lock(&l.busy);
    let stop = lock(&l.stop).clone();
    if l.is() != Is::Runs || l.gone.load(Relaxed) { return; }
    let mut say = |n: &Now| {
        l.change(|s| {
            let calm = if s.now.speed > 0.0 && n.speed > 0.0 { s.now.speed * 0.85 + n.speed * 0.15 } else { n.speed };
            s.now = Now { speed: calm, left: if calm > 0.0 { n.of.saturating_sub(n.have) as f64 / calm } else { 0.0 }, ..n.clone() };
            if let Some(at) = n.at { s.at = at; }
            if s.title.is_empty() { s.title = n.title.clone(); }
            if s.thumb.is_empty() { s.thumb = n.thumb.clone(); }
        });
        app::wake();
    };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        hidden(&l.work())?;
        load::save(&l.url, &l.want, &l.opts, &l.work(), &l.to, &stop, &mut say)
    })).unwrap_or_else(|_| Err(anyhow!("Something went wrong inside Gyre")));
    match r {
        Ok(files) => {
            l.change(|s| {
                (s.is, s.at) = (Is::Done, 1.0);
                s.why = if s.now.without.is_empty() { String::new() } else { format!("The page did not give its {}", s.now.without) };
                s.size = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
                if s.title.is_empty() { s.title = jobs::title(&files); }
                s.files = files;
            });
            if l.carded.load(Relaxed) { return; }
            if in_front() {
                crate::sound::play(crate::sound::Tone::Done);
            } else {
                let end = finished(l);
                app::hand(app::Event::Watch(jobs::quick(&l.title(), "", vec![], move |_| Ok(end))));
            }
        }
        // whoever stopped it has said what it is now
        Err(_) if stop.is_cancelled() => {}
        Err(e) => l.change(|s| (s.is, s.why) = (Is::Failed, jobs::plain(&e))),
    }
}

fn finished(l: &Load) -> Finished {
    Finished { title: "Downloaded".into(), note: format!("{} {}", crate::words::sense("to", "folder"), l.to.file_name().unwrap_or(l.to.as_os_str()).to_string_lossy()), files: l.look(|s| s.files.clone()) }
}

fn in_front() -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid == std::process::id()
}

pub fn pause(l: &Load) {
    if !matches!(l.is(), Is::Runs | Is::Waits) { return; }
    l.change(|s| s.is = Is::Paused);
    lock(&l.stop).cancel();
    keep();
    turn();
}

/// Go on with it, or try it again.
pub fn again(l: &Load) {
    if !matches!(l.is(), Is::Paused | Is::Failed) { return; }
    *lock(&l.stop) = CancelToken::new();
    l.change(|s| { s.is = Is::Waits; s.why.clear(); });
    keep();
    turn();
}

/// Take it off the list. What is finished stays where it is; what is not goes.
pub fn remove(l: &Arc<Load>) {
    l.gone.store(true, Relaxed);
    l.change(|s| if s.is != Is::Done { s.is = Is::Paused });
    lock(&l.stop).cancel();
    lock(&ALL).retain(|x| x.id != l.id);
    keep();
    let l = l.clone();
    std::thread::spawn(move || {
        let _one = lock(&l.busy);
        if l.work().is_dir() { let _ = std::fs::remove_dir_all(l.work()); }
        turn();
    });
}

pub fn clear_done() {
    lock(&ALL).retain(|l| l.is() != Is::Done);
    keep();
}

/// A card in the corner that follows it.
pub fn card(l: Arc<Load>) -> Arc<Job> {
    l.carded.store(true, Relaxed);
    let title = l.title();
    jobs::quick(&title, "downloading", vec![], move |j| {
        loop {
            let s = l.look(Clone::clone);
            j.tell(&l.title(), &if s.is == Is::Runs { s.now.says.clone() } else { says(&l, &s) });
            j.at(s.at);
            if j.cancel.is_cancelled() { remove(&l); bail!("Cancelled"); }
            if l.gone.load(Relaxed) { j.cancel.cancel(); bail!("Cancelled"); }
            match s.is {
                Is::Done => return Ok(finished(&l)),
                Is::Failed => bail!("{}", s.why),
                _ => std::thread::sleep(Duration::from_millis(60)),
            }
        }
    })
}

/// One line about how it goes.
pub fn says(l: &Load, s: &State) -> String {
    match s.is {
        Is::Runs => match s.now.at {
            Some(a) => format!("{}, {:.0}%", s.now.says, (a * 100.0).floor()),
            None => s.now.says.clone(),
        },
        Is::Waits => match [Helper::Links, Helper::Ffmpeg].iter().filter(|_| l.needs()).find_map(|h| Some((h, jobs::coming(h.id())?))) {
            Some((h, j)) => format!("Getting {} first, {:.0}%", h.info().name, j.look(|s| s.fraction) * 100.0),
            None => "Waits for its turn".into(),
        },
        Is::Paused if s.at > 0.0 => format!("Paused at {:.0}%", (s.at * 100.0).floor()),
        Is::Paused => "Paused".into(),
        Is::Failed => s.why.clone(),
        Is::Done => {
            let gone = s.files.first().is_none_or(|f| !f.exists());
            if gone { "Not in its folder any more".into() } else { format!("{}, {}{}", l.want.says(), gyre_tools::size(s.size), if s.why.is_empty() { String::new() } else { format!(". {}", s.why) }) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_survives_a_restart() {
        let want = Want { what: What::Mute, most: 720, side: 546, file: "mkv".into(), from: "1:20".into(), to: "2:00".into(), before: "03 ".into() };
        let l = Load { id: 7, url: "https://a.org/x".into(), opts: load::args(&want), want, to: PathBuf::from("C:\\Films"), state: Mutex::new(State { is: Is::Paused, at: 0.5, title: "A \"film\"".into(), files: vec!["C:\\a.mp4".into()], size: 9, ..Default::default() }), stop: Default::default(), busy: Default::default(), gone: AtomicBool::new(false), carded: AtomicBool::new(false) };
        let v: Value = serde_json::from_str(&to_json(&l).to_string()).unwrap();
        let b = from_json(&v).unwrap();
        assert_eq!((b.id, &b.url, &b.want, &b.opts, &b.to), (l.id, &l.url, &l.want, &l.opts, &l.to));
        assert_eq!((b.is(), b.title(), b.look(|s| (s.at, s.files.clone(), s.size))), (Is::Paused, l.title(), l.look(|s| (s.at, s.files.clone(), s.size))));
        assert!(from_json(&json!({"id": 1, "url": "file:///c:/x", "to": "C:\\"})).is_none() && from_json(&json!({"id": 1, "url": "https://a.org", "to": "here"})).is_none());
        assert_eq!(says(&b, &b.look(Clone::clone)), "Paused at 50%");
    }

    /// `GYRE_LINK=https://… cargo test -p gyre-app the_queue_works -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn the_queue_works() {
        let home = std::env::temp_dir().join(format!("gyre-loads-{}", std::process::id()));
        std::env::set_var("GYRE_HOME", &home);
        let url = std::env::var("GYRE_LINK").unwrap();
        let to = home.join("films");
        prefs::set("load.many", "2");
        let t = std::time::Instant::now();
        let w = |s: &str| Want::read(&s.split(' ').map(String::from).collect::<Vec<_>>());
        let l: Vec<Arc<Load>> = ["480 mp4", "mp3", "360 mkv"].iter().map(|s| add(&url, w(s), None, Some(to.clone()))).collect();
        assert_eq!(l.iter().map(|l| l.is()).collect::<Vec<_>>(), [Is::Runs, Is::Runs, Is::Waits]);
        let (mut said, mut held, mut back) = (vec![String::new(); 3], None, false);
        while t.elapsed().as_secs() < 100 && !l.iter().all(|l| l.is() == Is::Done) {
            for (i, l) in l.iter().enumerate() {
                let s = l.look(Clone::clone);
                let now = says(l, &s).split(',').next().unwrap().to_string();
                if now != said[i] { println!("{:5.1} s  {i} {}, {:.1} MB/s", t.elapsed().as_secs_f32(), says(l, &s), s.now.speed / 1e6); said[i] = now; }
                assert_ne!(s.is, Is::Failed, "{}", s.why);
            }
            if held.is_none() && l[0].look(|s| s.at > 0.3) {
                pause(&l[0]);
                held = Some(std::time::Instant::now());
                let v: Value = serde_json::from_slice(&std::fs::read(file()).unwrap()).unwrap();
                assert_eq!((v[0]["is"].as_str(), v.as_array().unwrap().len()), (Some("paused"), 3));
            }
            if !back && held.is_some_and(|h| h.elapsed().as_millis() > 2500) {
                assert_eq!((l[0].is(), l[2].is() != Is::Waits), (Is::Paused, true), "the next one took its place");
                back = true;
                again(&l[0]);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        for l in &l { println!("{} {:?}", says(l, &l.look(Clone::clone)), l.look(|s| s.files.clone())); }
        assert!(l.iter().all(|l| l.is() == Is::Done));
        let left: Vec<_> = std::fs::read_dir(&to).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 3, "{left:?}");
        clear_done();
        assert!(!file().exists());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
