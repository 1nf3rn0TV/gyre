//! Work in the background: running a recipe, putting the result where it belongs, and taking it back.

use crate::{desk, shell};
use anyhow::{anyhow, bail, Context, Result};
use gyre_formats::CancelToken;
use gyre_tools::helper::{Helper, Missing};
use gyre_tools::kind::{ext_of, kind_of, show, Kind};
use gyre_tools::recipe::Recipe;
use gyre_tools::{prefs, run, Cx};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime};

/// "holiday" for one file, "12 files" for more.
pub fn title(files: &[PathBuf]) -> String {
    match files {
        [one] => one.file_stem().unwrap_or(one.as_os_str()).to_string_lossy().into_owned(),
        many => crate::words::tr(&format!("{} files", many.len())).into_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Finished {
    pub title: String,
    pub note: String,
    pub files: Vec<PathBuf>,
}

/// Why there is no result.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    Said(String),
    Cancelled,
    /// These have to be fetched first.
    Missing(Vec<Helper>),
    /// The file has a password, and this one did not open it.
    Locked,
}

impl Why {
    pub fn words(&self) -> String {
        match self {
            Why::Said(t) => t.clone(),
            Why::Cancelled => "Cancelled".into(),
            Why::Missing(h) => format!("This needs {}", h.first().map_or("a module", |h| h.info().name)),
            Why::Locked => "This file has a password".into(),
        }
    }
}

#[derive(Debug, Default)]
pub struct State {
    pub fraction: f32,
    /// Other work goes first.
    pub waiting: bool,
    /// Another title and other words than it began with.
    pub now: Option<(String, String)>,
    pub end: Option<std::result::Result<Finished, Why>>,
    /// Files that did not work while others did, and why.
    pub failed: Vec<(PathBuf, String)>,
    /// What was read, when it does not go to the clipboard.
    pub words: String,
}

pub struct Job {
    pub title: String,
    pub says: String,
    pub recipe: Recipe,
    pub files: Vec<PathBuf>,
    pub password: String,
    pub state: Mutex<State>,
    pub cancel: CancelToken,
    /// Work that waits for this.
    pub then: Option<Arc<Job>>,
    /// Steps of the app that wait for the result, such as copying it.
    pub after: Recipe,
    /// Where results go, when that is not what the settings say.
    pub to: Option<PathBuf>,
    /// Results take the place of their originals, whatever the settings say.
    pub over: bool,
    /// The result goes to the clipboard, and no file is left next to the original.
    pub clip: bool,
}

impl Job {
    pub fn cx<'a>(&'a self, say: &'a (dyn Fn(f32) + Sync)) -> Cx<'a> {
        Cx { say, cancel: &self.cancel }
    }
    /// How far it is.
    pub fn at(&self, f: f32) {
        self.change(|s| s.fraction = f.clamp(0.0, 1.0));
    }
    pub fn tell(&self, title: &str, says: &str) {
        self.change(|s| if s.now.as_ref().is_none_or(|n| n.0 != title || n.1 != says) { s.now = Some((title.into(), says.into())) });
    }
    pub fn look<T>(&self, f: impl FnOnce(&State) -> T) -> T {
        f(&self.state.lock().unwrap_or_else(|e| e.into_inner()))
    }
    pub fn change(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

pub fn start_then(recipe: Recipe, says: &str, files: Vec<PathBuf>, password: &str, after: Recipe) -> Arc<Job> {
    let job = Job { after, title: title(&files), says: says.into(), recipe, files, password: password.into(), state: Default::default(), cancel: CancelToken::new(), then: None, to: None, over: false, clip: false };
    begin(job, work)
}

/// The same work once more, now that its module or its password is there.
pub fn again(of: &Job, password: &str) -> Arc<Job> {
    let job = Job { title: of.title.clone(), says: of.says.clone(), recipe: of.recipe.clone(), files: of.files.clone(), password: password.into(), state: Default::default(), cancel: CancelToken::new(), then: None, after: of.after.clone(), to: of.to.clone(), over: of.over, clip: of.clip };
    begin(job, work)
}

/// The result goes to the clipboard, ready to be pasted. With no steps it is the file itself.
pub fn start_clip(recipe: Recipe, says: &str, files: Vec<PathBuf>) -> Arc<Job> {
    let name = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.as_nanos());
    let to = crate::store::copies_dir();
    tidy_copies(&to, Duration::from_secs(3600));
    let to = to.join(name.to_string());
    let _ = std::fs::create_dir_all(&to);
    let job = Job { title: title(&files), says: says.into(), recipe, files, password: String::new(), state: Default::default(), cancel: CancelToken::new(), then: None, after: Recipe::default(), to: Some(to), over: false, clip: true };
    begin(job, work)
}

/// Copies that were made for the clipboard and are old by now.
pub fn tidy_copies(dir: &Path, age: Duration) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t > age)) { let _ = std::fs::remove_dir_all(e.path()); }
    }
}

/// For the command line: the folder and what becomes of the originals are said with it.
pub fn start_as(recipe: Recipe, files: Vec<PathBuf>, password: &str, to: Option<&Path>, over: bool) -> Arc<Job> {
    let job = Job { title: title(&files), says: String::new(), recipe, files, password: password.into(), state: Default::default(), cancel: CancelToken::new(), then: None, after: Recipe::default(), to: to.map(Path::to_path_buf), over, clip: false };
    begin(job, work)
}

/// The same, with results that take the place of their originals.
pub fn start_over(recipe: Recipe, says: &str, files: Vec<PathBuf>, over: bool) -> Arc<Job> {
    let job = Job { title: title(&files), says: says.into(), recipe, files, password: String::new(), state: Default::default(), cancel: CancelToken::new(), then: None, after: Recipe::default(), to: None, over, clip: false };
    begin(job, work)
}

/// The same, with the results in this folder.
pub fn start_in(recipe: Recipe, says: &str, files: Vec<PathBuf>, password: &str, to: &Path, over: bool) -> Arc<Job> {
    let _ = std::fs::create_dir_all(to);
    let job = Job { title: title(&files), says: says.into(), recipe, files, password: password.into(), state: Default::default(), cancel: CancelToken::new(), then: None, after: Recipe::default(), to: Some(to.into()), over, clip: false };
    begin(job, work)
}

/// Other work that takes a moment, such as copying.
pub fn quick(title: &str, says: &str, files: Vec<PathBuf>, f: impl FnOnce(&Job) -> Result<Finished> + Send + 'static) -> Arc<Job> {
    begin(Job { title: title.into(), says: says.into(), recipe: Recipe::default(), files, password: String::new(), state: Default::default(), cancel: CancelToken::new(), then: None, after: Recipe::default(), to: None, over: false, clip: false }, f)
}

fn begin(job: Job, f: impl FnOnce(&Job) -> Result<Finished> + Send + 'static) -> Arc<Job> {
    let job = Arc::new(job);
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).push(Arc::downgrade(&job));
    let mine = job.clone();
    std::thread::spawn(move || {
        let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mine))).unwrap_or_else(|_| Err(anyhow!("Something went wrong inside Gyre")));
        let end = end.map_err(|e| why(&e, &mine));
        if end.is_ok() {
            crate::sound::play(crate::sound::Tone::Done);
        }
        mine.change(|s| {
            s.fraction = 1.0;
            s.waiting = false;
            s.end = Some(end);
        });
        crate::app::wake();
    });
    job
}

// ---------- modules on their way ----------

static COMING: Mutex<Vec<(String, Arc<Job>)>> = Mutex::new(Vec::new());

/// The fetch that is running for this module, or for one of its models.
pub fn coming(id: &str) -> Option<Arc<Job>> {
    let mut v = COMING.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|c| c.1.look(|s| s.end.is_none()));
    v.iter().find(|c| c.0 == id).map(|c| c.1.clone())
}

/// Fetch a module, then go on with the work that wanted it.
pub fn fetch(h: Helper, then: Option<Arc<Job>>) -> Arc<Job> {
    fetching(h.id(), h.info().name, then, move |cx| gyre_tools::helper::fetch(h, cx))
}

/// Fetch one more model for a module.
pub fn fetch_model(h: Helper, m: &'static gyre_tools::helper::Model) -> Arc<Job> {
    fetching(&format!("{}/{}", h.id(), m.id), m.name, None, move |cx| gyre_tools::helper::fetch_model(h, m, cx))
}

fn fetching(id: &str, name: &str, then: Option<Arc<Job>>, f: impl FnOnce(Cx) -> Result<()> + Send + 'static) -> Arc<Job> {
    if let Some(j) = coming(id).filter(|_| then.is_none()) {
        return j;
    }
    let before = coming(id);
    let job = Job { title: name.into(), says: "getting it".into(), recipe: Recipe::default(), files: vec![], password: String::new(), state: Default::default(), cancel: CancelToken::new(), then, after: Recipe::default(), to: None, over: false, clip: false };
    let job = begin(job, move |j| {
        match before {
            // someone else is fetching it already: follow along
            Some(b) => loop {
                let (f, end) = b.look(|s| (s.fraction, s.end.clone()));
                j.change(|s| s.fraction = f);
                j.cx(&|_| {}).go_on()?;
                match end {
                    Some(Ok(_)) => break,
                    Some(Err(e)) => bail!("{}", e.words()),
                    None => std::thread::sleep(Duration::from_millis(60)),
                }
            },
            None => f(j.cx(&|f| j.change(|s| s.fraction = f.clamp(0.0, 1.0))))?,
        }
        Ok(Finished { title: "Ready".into(), note: "it can be used now".into(), files: vec![] })
    });
    COMING.lock().unwrap_or_else(|e| e.into_inner()).push((id.into(), job.clone()));
    job
}

/// Copy or move files to a folder. Windows asks about names that are taken, and for admin rights when it must.
pub fn carry(files: &[PathBuf], dir: &Path, mv: bool) -> Result<Finished> {
    let there: Vec<bool> = files.iter().map(|f| f.file_name().is_some_and(|n| dir.join(n).exists())).collect();
    if !shell::transfer(files, dir, mv, false)? {
        bail!("Cancelled");
    }
    let mut p = Past { label: format!("{}, {}", title(files), if mv { "moved" } else { "copied" }), made: vec![], binned: vec![], moved: vec![], when: SystemTime::now(), undone: false };
    let mut now = vec![];
    for (f, taken) in files.iter().zip(there) {
        let to = dir.join(f.file_name().unwrap_or_default());
        if !taken && to.exists() {
            if mv { p.moved.push((f.clone(), to.clone())) } else { p.made.push(to.clone()) }
        }
        now.push(to);
    }
    remember(p);
    Ok(Finished { title: if mv { "Moved" } else { "Copied" }.into(), note: format!("{} {}", crate::words::sense("to", "folder"), dir.file_name().unwrap_or(dir.as_os_str()).to_string_lossy()), files: now })
}

fn why(e: &anyhow::Error, job: &Job) -> Why {
    if job.cancel.is_cancelled() {
        Why::Cancelled
    } else if let Some(m) = e.chain().find_map(|c| c.downcast_ref::<Missing>()) {
        Why::Missing(vec![m.0])
    } else if e.chain().any(|c| c.is::<gyre_tools::pdf::Locked>()) {
        Why::Locked
    } else {
        Why::Said(plain(e))
    }
}

/// The shortest true thing to say about an error.
pub fn plain(e: &anyhow::Error) -> String {
    let full = format!("{e:#}");
    let text = if full.contains("No space left") || full.contains("os error 112") {
        "The disk is full".to_string()
    } else if full.contains("os error 32") {
        "Another app is using this file".to_string()
    } else if full.contains("os error 2)") || full.contains("os error 3)") {
        "This file is no longer there".to_string()
    } else {
        e.to_string()
    };
    let mut c = text.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or(text)
}

/// Can this app put a file in this folder without admin rights?
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".gyre-{}-{:x}", std::process::id(), std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.subsec_nanos())));
    let ok = std::fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Where results are made. A protected folder gets a stand-in, and Windows asks for admin rights at the end.
struct Place {
    dir: PathBuf,
    real: Option<PathBuf>,
}

impl Place {
    /// What the settings say about results.
    fn chosen(first: &Path) -> Result<Place> {
        let own = first.parent().context("this file has no folder")?.to_path_buf();
        let dir = match prefs::get("save.where").as_str() {
            "folder" => Some(PathBuf::from(prefs::get("save.folder"))).filter(|d| d.is_dir()).unwrap_or(own),
            "ask" => shell::pick_folder("Save here")?.ok_or_else(|| anyhow!("Cancelled"))?,
            _ => own,
        };
        Place::new(dir)
    }

    fn new(dir: PathBuf) -> Result<Place> {
        if writable(&dir) {
            return Ok(Place { dir, real: None });
        }
        let stand_in = std::env::temp_dir().join(format!("gyre-out-{}-{:x}", std::process::id(), std::time::UNIX_EPOCH.elapsed()?.as_nanos()));
        std::fs::create_dir_all(&stand_in)?;
        Ok(Place { dir: stand_in, real: Some(dir) })
    }

    fn deliver(&self, made: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
        let Some(real) = &self.real else { return Ok(made) };
        let sent = if made.is_empty() { Ok(true) } else { shell::transfer(&made, real, true, true) };
        let _ = std::fs::remove_dir_all(&self.dir);
        if sent? {
            Ok(made.iter().filter_map(|m| m.file_name().map(|n| real.join(n))).collect())
        } else {
            Err(anyhow!("Not saved: this folder needs admin rights"))
        }
    }
}

// ---------- one after the other ----------

/// Words that were read stay with the work instead of being copied.
pub static PRINT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Work that has not ended, whatever shows it.
static OPEN: Mutex<Vec<std::sync::Weak<Job>>> = Mutex::new(Vec::new());

pub fn busy() -> bool {
    let mut v = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|j| j.upgrade().is_some_and(|j| j.look(|s| s.end.is_none())));
    !v.is_empty()
}

static BUSY: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// A place in the queue for work that uses the whole computer.
struct Turn;
impl Turn {
    fn wait(job: &Job) -> Result<Turn> {
        let most = prefs::num("save.jobs").max(1.0) as usize;
        let mut n = BUSY.0.lock().unwrap_or_else(|e| e.into_inner());
        while *n >= most {
            job.change(|s| s.waiting = true);
            if job.cancel.is_cancelled() {
                bail!("Cancelled");
            }
            n = BUSY.1.wait_timeout(n, Duration::from_millis(150)).unwrap_or_else(|e| e.into_inner()).0;
        }
        *n += 1;
        job.change(|s| s.waiting = false);
        Ok(Turn)
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        *BUSY.0.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        BUSY.1.notify_one();
    }
}

fn heavy(job: &Job) -> bool {
    job.files.iter().any(|f| matches!(kind_of(f), Kind::Video | Kind::Gif | Kind::Audio)) || job.recipe.0.iter().any(|s| matches!(s.verb.as_str(), "upscale" | "background" | "film" | "translate"))
}

fn work(job: &Job) -> Result<Finished> {
    let missing = run::missing(&job.files, &job.recipe);
    if let Some(m) = missing.first() {
        return Err(anyhow!(Missing(*m)));
    }
    // a window that waited for a module
    if job.recipe.0.is_empty() && job.clip {
        desk::copy_made(&job.files)?;
        return Ok(Finished { title: "Copied".into(), note: "ready to paste".into(), files: vec![] });
    }
    if job.recipe.0.is_empty() {
        next(job, job.files.clone());
        return Ok(Finished { title: "Ready".into(), note: String::new(), files: vec![] });
    }
    let first = job.files.first().context("There are no files")?;
    // words that are read need no folder
    let place = if job.recipe.0.iter().any(|s| matches!(s.verb.as_str(), "read" | "count" | "check")) && job.recipe.0.len() == 1 { Place { dir: std::env::temp_dir(), real: None } } else if let Some(d) = &job.to { Place::new(d.clone())? } else { Place::chosen(first)? };
    let _turn = if heavy(job) { Some(Turn::wait(job)?) } else { None };
    let say = |f: f32| job.change(|s| s.fraction = f.clamp(0.0, 1.0));
    let done = run::run(&job.files, &job.recipe, &place.dir, &job.password, Cx { say: &say, cancel: &job.cancel });
    let done = match done {
        Ok(d) => d,
        Err(e) => {
            if place.real.is_some() {
                let _ = std::fs::remove_dir_all(&place.dir);
            }
            return Err(e);
        }
    };
    let text = done.text.trim().to_string();
    if done.files.is_empty() {
        if text.is_empty() {
            return Err(anyhow!("Nothing was made"));
        }
        let words = text.split_whitespace().count();
        if PRINT.load(std::sync::atomic::Ordering::Relaxed) {
            job.change(|s| s.words = text);
            return Ok(Finished::default());
        }
        shell::copy_text(&text)?;
        return Ok(Finished { title: "Copied".into(), note: if words == 1 { "1 word".into() } else { format!("{words} words") }, files: vec![] });
    }
    let bytes: u64 = done.files.iter().map(|f| weight(f)).sum();
    let mut made = place.deliver(done.files)?;
    crate::watch::mine(&made);
    let mut binned = vec![];
    let good: Vec<PathBuf> = job.files.iter().filter(|f| { let f = std::path::absolute(f).unwrap_or_else(|_| f.to_path_buf()); !done.failed.iter().any(|x| x.0 == f) }).cloned().collect();
    let last = job.recipe.0.iter().rev().find(|s| s.verb != "called").map_or("", |s| &s.verb);
    if (job.over || prefs::get("save.where") == "replace" && job.to.is_none()) && made.len() == good.len() && !run::is_group(last) {
        (made, binned) = replace(&good, made)?;
        crate::watch::mine(&made);
    }
    if !done.failed.is_empty() {
        let v = done.failed.iter().map(|(f, e)| (f.clone(), plain(e))).collect();
        job.change(|s| s.failed = v);
    }
    if job.clip {
        desk::copy_made(&made)?;
        let note = if done.failed.is_empty() { "ready to paste".into() } else { format!("{} done, {} did not work", made.len(), done.failed.len()) };
        return Ok(Finished { title: "Copied".into(), note, files: vec![] });
    }
    next(job, made.clone());
    if prefs::on("save.copy") && job.to.is_none() {
        let _ = shell::copy_files(&made);
    }
    if prefs::on("save.show") && job.to.is_none() {
        if let Some(f) = made.first() {
            shell::reveal(f);
        }
    }
    let note = match (&made[..], done.failed.len()) {
        ([one], 0) => format!("{}, {}", if one.is_dir() { "Folder".into() } else { show(&ext_of(one)) }, gyre_tools::size(bytes)),
        (_, 0) => format!("{} files, {}", made.len(), gyre_tools::size(bytes)),
        (_, n) => format!("{} done, {n} did not work", made.len()),
    };
    remember(Past { label: format!("{}, {}", job.title, job.says), made: made.clone(), binned, moved: vec![], when: SystemTime::now(), undone: false });
    Ok(Finished { title: "Done".into(), note, files: made })
}

/// The steps of the app that come after the work.
fn next(job: &Job, files: Vec<PathBuf>) {
    if !job.after.0.is_empty() {
        crate::app::hand(crate::app::Event::Do(gyre_tools::menu::Slice { label: job.title.clone(), says: job.says.clone(), recipe: job.after.to_string(), ..Default::default() }, files));
    }
}

pub fn weight(p: &Path) -> u64 {
    if p.is_dir() { std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| weight(&e.path())).sum() } else { p.metadata().map_or(0, |m| m.len()) }
}

/// Every result takes the place of its original, which goes to the bin.
fn replace(files: &[PathBuf], made: Vec<PathBuf>) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
    desk::recycle(files)?;
    let mut out = Vec::new();
    for (f, m) in files.iter().zip(made) {
        let to = f.with_extension(m.extension().unwrap_or_default());
        out.push(if !to.exists() && std::fs::rename(&m, &to).is_ok() { to } else { m });
    }
    Ok((out, files.to_vec()))
}

// ---------- what was done ----------

/// Something that was done, so it can be found again or taken back. Kept only until Gyre closes.
#[derive(Debug, Clone)]
pub struct Past {
    pub label: String,
    pub made: Vec<PathBuf>,
    /// Originals in the bin.
    pub binned: Vec<PathBuf>,
    /// From where to where.
    pub moved: Vec<(PathBuf, PathBuf)>,
    pub when: SystemTime,
    pub undone: bool,
}

static PAST: Mutex<Vec<Past>> = Mutex::new(Vec::new());

pub fn remember(p: Past) {
    let mut v = PAST.lock().unwrap_or_else(|e| e.into_inner());
    v.push(p);
    if v.len() > 80 {
        v.remove(0);
    }
}

/// The original of this result was put away afterwards, so taking it back brings it home too.
pub fn moved(made: &[PathBuf], from: &Path, to: &Path) {
    let mut v = PAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = v.iter_mut().rev().find(|p| p.made == made) {
        p.moved.push((from.into(), to.into()));
    }
}

/// Newest first.
pub fn past() -> Vec<(usize, Past)> {
    PAST.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().enumerate().rev().collect()
}

/// Put things back the way they were. New files go to the bin, never away for good.
pub fn undo(i: usize) -> Result<String> {
    let p = PAST.lock().unwrap_or_else(|e| e.into_inner()).get(i).cloned().context("There is nothing to undo")?;
    if p.undone {
        bail!("This was undone already");
    }
    let there: Vec<PathBuf> = p.made.iter().filter(|m| m.exists()).cloned().collect();
    if !there.is_empty() {
        desk::recycle(&there)?;
    }
    // they come back to where they were, not as new work
    crate::watch::mine(&p.binned);
    crate::watch::mine(&p.moved.iter().map(|m| m.0.clone()).collect::<Vec<_>>());
    for f in &p.binned {
        desk::restore(f)?;
    }
    for (from, to) in &p.moved {
        if to.exists() && !from.exists() {
            std::fs::rename(to, from).or_else(|_| shell::transfer(std::slice::from_ref(to), from.parent().unwrap_or(from), true, false).map(|_| ()))?;
        }
    }
    if let Some(p) = PAST.lock().unwrap_or_else(|e| e.into_inner()).get_mut(i) {
        p.undone = true;
    }
    Ok(p.label)
}

pub fn undo_last() -> Result<String> {
    let last = past().into_iter().find(|p| !p.1.undone).context("There is nothing to undo")?;
    undo(last.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gyre_tools::menu::{self, Page};

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gyre-jobs-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn wait(j: &Job) -> std::result::Result<Finished, Why> {
        for _ in 0..1500 {
            if let Some(e) = j.look(|s| s.end.clone()) {
                return e;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("never ended")
    }
    fn go(page: Page, files: &[PathBuf], label: &str) -> std::result::Result<Finished, Why> {
        let s = menu::wheel(page, files);
        let s = s.iter().flat_map(|s| std::iter::once(s).chain(&s.subs)).find(|s| s.label == label).unwrap_or_else(|| panic!("no {label}"));
        wait(&start_then(Recipe::parse(&s.recipe).unwrap(), &s.says, files.to_vec(), "", Recipe::default()))
    }

    /// What Copy makes is on the clipboard as a file and as a picture, and nothing appears next to the original.
    #[test]
    fn a_copy_leaves_no_file_behind() {
        let d = std::env::temp_dir().join(format!("gyre-clip-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.png");
        image::RgbImage::from_pixel(40, 20, image::Rgb([200, 30, 60])).save(&f).unwrap();
        let job = start_clip(Recipe::parse("rotate right").unwrap(), "turned", vec![f.clone()]);
        wait(&job).unwrap();
        let got = std::mem::take(&mut *desk::TAKEN.lock().unwrap());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "nothing next to the original");
        assert_eq!(image::image_dimensions(&got[0]).unwrap(), (20, 40));
        assert!(got[0].starts_with(crate::store::copies_dir()));
        std::fs::remove_dir_all(got[0].parent().unwrap()).unwrap();
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn wheels_only_show_what_fits() {
        let d = dir("fit");
        let (img, txt) = (d.join("a.png"), d.join("b.txt"));
        image::RgbImage::new(8, 8).save(&img).unwrap();
        std::fs::write(&txt, "hi").unwrap();
        let labels = |p, f: &[PathBuf]| menu::wheel(p, f).into_iter().map(|s| s.label).collect::<Vec<_>>();
        let one = [img.clone()];
        assert_eq!(labels(Page::Convert, &one)[..2], ["JPG", "WebP"]);
        assert!(!labels(Page::Convert, &one).contains(&"PNG".to_string()));
        assert!(!labels(Page::Tools, &one).contains(&"Together".to_string()), "one picture has nothing to go together with");
        assert!(labels(Page::Tools, &[img.clone(), img]).contains(&"Together".to_string()));
        assert!(labels(Page::Actions, &[txt]).len() > 6);
        assert!(labels(Page::Actions, &[]).is_empty());
        for p in Page::ALL {
            assert!(labels(p, &one).len() <= gyre_skin::MAX_SLICES);
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn converting_a_group_keeps_going_when_one_file_is_broken() {
        let d = dir("group");
        let files: Vec<PathBuf> = (0..3).map(|i| d.join(format!("{i}.png"))).collect();
        image::RgbImage::new(20, 10).save(&files[0]).unwrap();
        std::fs::write(&files[1], "this is not a picture").unwrap();
        image::RgbImage::new(20, 10).save(&files[2]).unwrap();
        let end = go(Page::Convert, &files, "JPG").unwrap();
        assert_eq!(end.note, "2 done, 1 did not work");
        assert!(d.join("0.jpg").exists() && d.join("2.jpg").exists() && !d.join("1.jpg").exists());
        let bad = go(Page::Convert, &files[1..2], "JPG").unwrap_err();
        assert!(matches!(&bad, Why::Said(t) if t.chars().next().unwrap().is_uppercase()), "{bad:?}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn zip_keeps_folders_and_letters_from_any_language() {
        let d = dir("zip");
        let inner = d.join("pack").join("été");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::write(inner.join("a.txt"), "hello").unwrap();
        std::fs::write(d.join("b.txt"), "b".repeat(9000)).unwrap();
        let end = go(Page::Actions, &[d.join("pack"), d.join("b.txt")], "Zip").unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&end.files[0]).unwrap()).unwrap();
        let names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().to_string()).collect();
        assert!(names.contains(&"pack/été/a.txt".to_string()) && names.contains(&"b.txt".to_string()), "{names:?}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn many_pictures_make_one_pdf_and_it_can_be_undone() {
        let d = dir("pdf");
        let files: Vec<PathBuf> = (0..3).map(|i| d.join(format!("{i}.png"))).collect();
        files.iter().for_each(|f| image::RgbImage::new(20, 30).save(f).unwrap());
        let end = go(Page::Tools, &files, "One PDF").unwrap();
        let facts = gyre_tools::pdf::facts(&end.files[0], "").unwrap();
        assert!(facts.iter().any(|(k, v)| k == "Pages" && v == "3"), "{facts:?}");
        let i = past().into_iter().find(|p| p.1.made == end.files).unwrap().0;
        undo(i).unwrap();
        assert!(!end.files[0].exists() && files.iter().all(|f| f.exists()));
        assert!(undo(i).is_err(), "only once");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_replaced_file_comes_back() {
        let d = dir("replace");
        let f = d.join(format!("shot {}.png", std::process::id()));
        image::RgbImage::new(20, 30).save(&f).unwrap();
        let before = std::fs::read(&f).unwrap();
        let made = d.join("shot small.jpg");
        std::fs::write(&made, "jpg").unwrap();
        let (now, binned) = replace(std::slice::from_ref(&f), vec![made]).unwrap();
        assert_eq!(now, [f.with_extension("jpg")]);
        assert!(!f.exists());
        desk::restore(&binned[0]).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), before);
        std::fs::remove_dir_all(d).unwrap();
    }
}
