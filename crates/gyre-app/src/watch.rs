//! Folders Gyre keeps an eye on. A file that arrives there is worked on by itself.

use crate::app::{hand, Event};
use crate::jobs::{self, Job, Why};
use gyre_tools::kind::{ext_of, kind_of, known, usual};
use gyre_tools::recipe::{Recipe, Step};
use gyre_tools::{menu, run};
use std::collections::HashMap;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant, SystemTime};
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject, INFINITE};

/// What becomes of a file once its result is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Then {
    #[default]
    Keep,
    /// Into a folder named Originals. Files that wait there when Gyre starts are taken too.
    Move,
    /// The result takes its place, and it goes to the bin.
    Replace,
}

impl Then {
    pub const ALL: [(Then, &'static str, &'static str); 3] = [
        (Then::Keep, "keep", "Leave it where it is"),
        (Then::Move, "move", "Move it to Originals"),
        (Then::Replace, "replace", "Replace it"),
    ];
    pub fn id(self) -> &'static str {
        Then::ALL[self as usize].1
    }
    pub fn read(id: &str) -> Then {
        Then::ALL.iter().find(|t| t.1 == id).map_or(Then::Keep, |t| t.0)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rule {
    pub folder: PathBuf,
    pub name: String,
    pub recipe: String,
    /// `image gif`, or empty for all that fit.
    pub kinds: String,
    pub on: bool,
    pub then: Then,
    /// The folders inside it too.
    pub deep: bool,
    /// `heic, scan_*`, or empty for every file.
    pub only: String,
    /// Where results go. Empty means a folder named Gyre inside it.
    pub out: PathBuf,
    /// How results are called, such as `{name} {date}`. Empty means what the settings say.
    pub called: String,
}

/// Results go here, inside the folder, so they are never taken for new files.
pub const DONE: &str = "Gyre";
pub const ORIGINALS: &str = "Originals";

impl Rule {
    /// Two rules that differ in anything are two rules.
    fn key(&self) -> String {
        format!("{}\n{}\n{}\n{}{}\n{}\n{}\n{}", self.folder.display(), self.recipe, self.kinds, self.then.id(), self.deep, self.only, self.out.display(), self.called)
    }
    pub fn out(&self) -> PathBuf {
        if self.out.as_os_str().is_empty() { self.folder.join(DONE) } else { self.out.clone() }
    }
    /// Where the result of this file goes.
    fn place(&self, f: &Path) -> PathBuf {
        let own = f.parent().unwrap_or(&self.folder);
        if self.then == Then::Replace { return own.into() }
        self.out().join(own.strip_prefix(&self.folder).unwrap_or(Path::new("")))
    }
    pub fn steps(&self) -> anyhow::Result<Recipe> {
        let mut r = steps(&self.recipe)?;
        if !self.called.trim().is_empty() && !r.0.iter().any(|s| s.verb == "called") { r.0.push(Step { verb: "called".into(), args: vec![self.called.trim().into()] }); }
        Ok(r)
    }
    /// The files are worked on one by one, or together where that comes to the same.
    fn alone(&self, r: &Recipe) -> bool {
        r.0.iter().any(|s| run::is_group(&s.verb))
    }
    /// Is this file meant? Half-finished downloads are not.
    pub fn meant(&self, f: &Path) -> bool {
        let name = f.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let ext = ext_of(f);
        if name.starts_with(['.', '~']) || name.ends_with('~') || matches!(ext.as_str(), "" | "crdownload" | "part" | "partial" | "tmp" | "download" | "opdownload" | "ini" | "lnk" | "url") {
            return false;
        }
        let mut only = self.only.split([',', ';']).map(|o| o.trim().trim_start_matches('.').to_lowercase()).filter(|o| !o.is_empty()).peekable();
        if only.peek().is_some() && !only.any(|o| if o.contains(['*', '?']) { crate::cli::like(&name, &o) } else if known().any(|k| k == o) { usual(&ext) == usual(&o) } else { name.contains(&o) }) {
            return false;
        }
        if !self.kinds.is_empty() {
            return self.kinds.split(' ').any(|k| k == menu::key(kind_of(f)));
        }
        match self.recipe.strip_prefix("to ").and_then(|t| t.split([' ', '|']).next()) {
            Some(t) => ext != t && usual(&ext) != usual(t) && menu::common(&[f.to_path_buf()]).iter().any(|c| usual(c) == usual(t)),
            None => true,
        }
    }
}

/// Steps that can be done while nobody is there.
pub fn steps(recipe: &str) -> anyhow::Result<Recipe> {
    let r = menu::check(recipe)?;
    if let Some(s) = r.0.iter().find(|s| menu::is_app(&s.verb)) { anyhow::bail!("\"{}\" needs you, so it only works on the wheel", s.verb) }
    if let Some(a) = r.asks().first() { anyhow::bail!("Write the answer in place of {a}") }
    Ok(r)
}

static RULES: RwLock<Vec<Rule>> = RwLock::new(Vec::new());

pub fn rules() -> Vec<Rule> {
    RULES.read().unwrap_or_else(|e| e.into_inner()).clone()
}
pub fn set(v: Vec<Rule>) {
    *RULES.write().unwrap_or_else(|e| e.into_inner()) = v;
    nudge();
}

// ---------- what Gyre put there itself ----------

static MINE: Mutex<Vec<(PathBuf, Instant)>> = Mutex::new(Vec::new());

fn mine_now() -> MutexGuard<'static, Vec<(PathBuf, Instant)>> {
    MINE.lock().unwrap_or_else(|e| e.into_inner())
}

/// These files are results, or came back from the bin. They are not worked on again.
pub fn mine(files: &[PathBuf]) {
    let rules = RULES.read().unwrap_or_else(|e| e.into_inner());
    let mut m = mine_now();
    m.retain(|x| x.1.elapsed() < Duration::from_secs(120));
    m.extend(files.iter().filter(|f| rules.iter().any(|r| f.starts_with(&r.folder))).map(|f| (f.clone(), Instant::now())));
}

// ---------- what arrives ----------

/// Its size and time. A file that was saved again is a new one.
type Version = (u64, Option<SystemTime>);

fn version(f: &Path) -> Option<Version> {
    f.metadata().ok().map(|m| (m.len(), m.modified().ok()))
}

#[derive(Clone, Copy, PartialEq)]
enum Seen {
    /// It was there from the start, or is done.
    Old(Version),
    /// It may still grow.
    Grows(Version),
}

#[derive(Default)]
pub struct Watcher {
    known: HashMap<String, HashMap<PathBuf, Seen>>,
}

/// A file that arrived whole.
pub type Arrived = (Rule, PathBuf, Version);

fn walk(d: &Path, r: &Rule, out: &mut Vec<(PathBuf, Version)>) {
    let Ok(list) = std::fs::read_dir(d) else { return };
    for e in list.flatten() {
        let (Ok(t), Ok(m)) = (e.file_type(), e.metadata()) else { continue };
        // hidden and system files are nobody's work, and a link could lead anywhere
        if out.len() > 50_000 || t.is_symlink() || m.file_attributes() & 6 != 0 { continue }
        let p = e.path();
        if t.is_file() {
            out.push((p, (m.len(), m.modified().ok())));
        } else if r.deep && p != r.folder.join(DONE) && p != r.folder.join(ORIGINALS) && p != r.out() {
            walk(&p, r, out);
        }
    }
}

/// Nobody is writing to it any more.
fn whole(f: &Path) -> bool {
    std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(f).is_ok()
}

impl Watcher {
    /// Look once. Gives the files that arrived whole since the last look.
    pub fn look(&mut self, rules: &[Rule]) -> Vec<Arrived> {
        let mut out = vec![];
        self.known.retain(|k, _| rules.iter().any(|r| r.on && r.key() == *k));
        let mut used = vec![];
        for r in rules.iter().filter(|r| r.on && r.folder.is_dir()) {
            let first = !self.known.contains_key(&r.key());
            let known = self.known.entry(r.key()).or_default();
            let (mut now, mut there) = (HashMap::new(), vec![]);
            walk(&r.folder, r, &mut there);
            for (f, v) in there {
                let own = mine_now().iter().any(|m| m.0 == f);
                if own { used.push(f.clone()); }
                let state = match known.get(&f) {
                    _ if own => Seen::Old(v),
                    _ if first && r.then != Then::Move => Seen::Old(v),
                    Some(Seen::Old(o)) if *o == v => Seen::Old(v),
                    // it stopped growing, and nobody holds it open for writing
                    Some(Seen::Grows(o)) if *o == v && v.0 > 0 && r.meant(&f) && whole(&f) => {
                        out.push((r.clone(), f.clone(), v));
                        Seen::Old(v)
                    }
                    Some(Seen::Grows(o)) if *o == v && v.0 > 0 && !r.meant(&f) => Seen::Old(v),
                    _ => Seen::Grows(v),
                };
                now.insert(f, state);
            }
            *known = now;
        }
        // every rule has seen them now
        mine_now().retain(|m| !used.contains(&m.0));
        out
    }

    /// Something may still grow, so look again soon.
    fn waits(&self) -> bool {
        self.known.values().flat_map(HashMap::values).any(|s| matches!(s, Seen::Grows(v) if v.0 > 0))
    }
}

// ---------- the work ----------

/// How it went with a folder since Gyre started.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tally {
    pub done: usize,
    /// These did not work, and why.
    pub failed: Vec<(PathBuf, String)>,
}

static LOG: Mutex<Vec<(String, Tally)>> = Mutex::new(Vec::new());
static AGAIN: Mutex<Vec<Arrived>> = Mutex::new(Vec::new());

fn log<T>(r: &Rule, f: impl FnOnce(&mut Tally) -> T) -> T {
    let mut l = LOG.lock().unwrap_or_else(|e| e.into_inner());
    let k = r.key();
    let i = l.iter().position(|x| x.0 == k).unwrap_or_else(|| { l.push((k, Tally::default())); l.len() - 1 });
    f(&mut l[i].1)
}

pub fn tally(r: &Rule) -> Tally {
    #[cfg(debug_assertions)]
    if std::env::var_os("GYRE_TALLY").is_some() {
        let n = r.folder.as_os_str().len();
        return Tally { done: n, failed: (0..n % 3).map(|i| (r.folder.join(format!("scan {i}.png")), "Another app is using this file".into())).collect() };
    }
    log(r, |t| t.clone())
}

/// Work on the files that failed once more.
pub fn again(r: &Rule) {
    let v = log(r, |t| std::mem::take(&mut t.failed));
    AGAIN.lock().unwrap_or_else(|e| e.into_inner()).extend(v.into_iter().filter_map(|(f, _)| version(&f).map(|v| (r.clone(), f, v))));
    nudge();
}

struct Task {
    rule: Rule,
    files: Vec<(PathBuf, Version)>,
    due: Instant,
    second: bool,
}

/// Takes what arrives and sees it through.
pub struct Keeper {
    eye: Watcher,
    todo: Vec<Task>,
    runs: Vec<(Task, Arc<Job>)>,
    /// How long a file that failed waits for its second turn. What kept it may be gone by then.
    pause: Duration,
    /// For files that are locked.
    password: String,
}

impl Default for Keeper {
    fn default() -> Keeper {
        Keeper { eye: Watcher::default(), todo: vec![], runs: vec![], pause: Duration::from_secs(20), password: String::new() }
    }
}

impl Keeper {
    pub fn busy(&self) -> bool {
        self.eye.waits() || !self.todo.is_empty() || !self.runs.is_empty()
    }

    /// One look, and all that follows from it. Gives the work that began.
    pub fn step(&mut self, rules: &[Rule]) -> Vec<Arc<Job>> {
        self.finish();
        self.todo.retain(|t| rules.iter().any(|r| r.on && *r == t.rule));
        let mut new = self.eye.look(rules);
        new.append(&mut AGAIN.lock().unwrap_or_else(|e| e.into_inner()));
        for (rule, f, v) in new {
            let alone = rule.steps().map_or(true, |r| rule.alone(&r));
            let due = Instant::now();
            match self.todo.iter_mut().find(|t| !alone && !t.second && t.rule == rule && t.files.len() < 200 && t.files[0].0.parent() == f.parent()) {
                Some(t) => t.files.push((f, v)),
                None => self.todo.push(Task { rule, files: vec![(f, v)], due, second: false }),
            }
        }
        // what leaves the file alone goes first when two rules want the same one
        self.todo.sort_by_key(|t| t.rule.then);
        let mut begun = vec![];
        let mut later = vec![];
        for mut t in std::mem::take(&mut self.todo) {
            t.files.retain(|f| f.0.exists());
            if t.files.is_empty() { continue }
            let held = |o: &Task| o.files.iter().any(|a| t.files.iter().any(|b| a.0 == b.0));
            if t.due > Instant::now() || self.runs.iter().any(|r| held(&r.0)) || later.iter().any(held) { later.push(t); continue }
            let Ok(recipe) = t.rule.steps() else { continue };
            let files: Vec<PathBuf> = t.files.iter().map(|f| f.0.clone()).collect();
            let job = jobs::start_in(recipe, &t.rule.name, files, &self.password, &t.rule.place(&t.files[0].0), t.rule.then == Then::Replace);
            begun.push(job.clone());
            self.runs.push((t, job));
        }
        self.todo = later;
        begun
    }

    fn finish(&mut self) {
        for (t, job) in std::mem::take(&mut self.runs) {
            let Some((end, failed)) = job.look(|s| s.end.clone().map(|e| (e, s.failed.clone()))) else { self.runs.push((t, job)); continue };
            // nothing came of it, so no empty folder stays
            if t.rule.then != Then::Replace { let _ = std::fs::remove_dir(t.rule.place(&t.files[0].0)); }
            let failed: Vec<(PathBuf, String)> = match &end {
                Ok(_) => failed,
                Err(Why::Cancelled) => continue,
                Err(e) => t.files.iter().map(|f| (f.0.clone(), e.words())).collect(),
            };
            let good: Vec<&(PathBuf, Version)> = t.files.iter().filter(|f| !failed.iter().any(|x| x.0 == f.0)).collect();
            log(&t.rule, |l| l.done += good.len());
            if t.rule.then == Then::Move {
                let made = end.as_ref().map(|e| e.files.clone()).unwrap_or_default();
                for (f, v) in good {
                    // one that was saved again meanwhile waits for its own turn
                    if version(f) != Some(*v) { continue }
                    let to = t.rule.folder.join(ORIGINALS).join(f.parent().and_then(|p| p.strip_prefix(&t.rule.folder).ok()).unwrap_or(Path::new("")));
                    if let Ok(now) = std::fs::create_dir_all(&to).map_err(Into::into).and_then(|_| gyre_tools::settle(f, &to)) { jobs::moved(&made, f, &now); }
                }
            }
            if failed.is_empty() { continue }
            if t.second || matches!(end, Err(Why::Missing(_) | Why::Locked)) {
                log(&t.rule, |l| l.failed.extend(failed));
            } else {
                let files = t.files.iter().filter(|f| failed.iter().any(|x| x.0 == f.0)).cloned().collect();
                self.todo.push(Task { rule: t.rule, files, due: Instant::now() + self.pause, second: true });
            }
        }
    }
}

// ---------- waiting without work ----------

static WAKE: AtomicIsize = AtomicIsize::new(0);

/// The rules changed, or somebody asked for something.
fn nudge() {
    let h = WAKE.load(Ordering::Acquire);
    if h != 0 { let _ = unsafe { SetEvent(HANDLE(h as _)) }; }
}

/// Windows says when something changes in a folder, so an idle Gyre does nothing at all.
#[derive(Default)]
struct Bell {
    of: Vec<(PathBuf, bool)>,
    on: Vec<HANDLE>,
    /// A folder that can not tell, such as one on some network drives, is looked at now and then.
    deaf: bool,
}

impl Bell {
    fn wait(&mut self, rules: &[Rule], wake: HANDLE) {
        let of: Vec<(PathBuf, bool)> = rules.iter().filter(|r| r.on).map(|r| (r.folder.clone(), r.deep)).take(60).collect();
        if of != self.of || self.deaf {
            self.close();
            for (d, deep) in &of {
                match unsafe { FindFirstChangeNotificationW(&HSTRING::from(d.as_path()), *deep, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE) } {
                    Ok(h) => self.on.push(h),
                    Err(_) => self.deaf = true,
                }
            }
            self.of = of;
        }
        let mut all = vec![wake];
        all.extend(&self.on);
        let most = if self.of.is_empty() { INFINITE } else if self.deaf { 4000 } else { 60_000 };
        unsafe { WaitForMultipleObjects(&all, false, most) };
        for h in &self.on {
            if unsafe { WaitForSingleObject(*h, 0) } == WAIT_OBJECT_0 { let _ = unsafe { FindNextChangeNotification(*h) }; }
        }
    }
    fn close(&mut self) {
        for h in self.on.drain(..) { let _ = unsafe { FindCloseChangeNotification(h) }; }
        self.deaf = false;
    }
}
impl Drop for Bell {
    fn drop(&mut self) {
        self.close();
    }
}

/// Look after the rules for as long as `on` says so.
pub fn keep(password: &str, mut begun: impl FnMut(Arc<Job>), on: impl Fn() -> bool) {
    let Ok(wake) = (unsafe { CreateEventW(None, false, false, None) }) else { return };
    WAKE.store(wake.0 as isize, Ordering::Release);
    let (mut k, mut bell) = (Keeper { password: password.into(), ..Default::default() }, Bell::default());
    while on() {
        k.step(&rules()).into_iter().for_each(&mut begun);
        if k.busy() { std::thread::sleep(Duration::from_millis(1100)) } else { bell.wait(&rules(), wake) }
    }
    WAKE.store(0, Ordering::Release);
    let _ = unsafe { CloseHandle(wake) };
}

pub fn start() {
    std::thread::spawn(|| keep("", |job| hand(Event::Watch(job)), || true));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gyre-watch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn picture(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        image::RgbImage::from_fn(40, 30, |x, y| image::Rgb([x as u8 * 6, y as u8 * 8, 90])).save(p).unwrap();
    }
    fn names(d: &Path) -> Vec<String> {
        fn into(root: &Path, d: &Path, v: &mut Vec<String>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                if e.path().is_dir() { into(root, &e.path(), v) } else { v.push(e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/")) }
            }
        }
        let mut v = vec![];
        into(d, d, &mut v);
        v.sort();
        v
    }
    /// Look until nothing is left to do.
    fn through(k: &mut Keeper, rules: &[Rule]) -> usize {
        let mut n = 0;
        for _ in 0..400 {
            n += k.step(rules).len();
            if !k.busy() { return n }
            std::thread::sleep(Duration::from_millis(15));
        }
        panic!("it never ends");
    }

    #[test]
    fn only_new_whole_files_that_fit_are_taken() {
        let d = dir("new");
        std::fs::write(d.join("old.png"), "x").unwrap();
        let rule = |recipe: &str, kinds: &str| Rule { folder: d.clone(), name: "n".into(), recipe: recipe.into(), kinds: kinds.into(), on: true, ..Default::default() };
        let rules = [rule("to jpg", ""), rule("resize 512", "gif")];
        let mut w = Watcher::default();
        assert!(w.look(&rules).is_empty(), "what was there stays as it is");
        for n in ["new.png", "already.jpg", "half.png.crdownload", "a.mp3", "b.gif"] { std::fs::write(d.join(n), "x").unwrap(); }
        std::fs::write(d.join("empty.png"), "").unwrap();
        assert!(w.look(&rules).is_empty(), "it may still grow");
        std::fs::write(d.join("new.png"), "xx").unwrap();
        let got: Vec<String> = w.look(&rules).into_iter().map(|(r, f, _)| format!("{} {}", r.recipe, f.file_name().unwrap().to_string_lossy())).collect();
        assert_eq!(got, ["to jpg b.gif", "resize 512 b.gif"]);
        // somebody still writes to it
        let held = std::fs::OpenOptions::new().append(true).open(d.join("new.png")).unwrap();
        assert!(w.look(&rules).is_empty());
        drop(held);
        assert_eq!(w.look(&rules).into_iter().map(|x| x.1).collect::<Vec<_>>(), vec![d.join("new.png")]);
        assert!(w.look(&rules).is_empty(), "and only once");
        std::fs::write(d.join("new.png"), "saved again").unwrap();
        assert!(w.look(&rules).is_empty() && w.look(&rules).len() == 1, "a file that was saved again is new");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn names_that_are_meant() {
        let r = |only: &str| Rule { recipe: "compress".into(), only: only.into(), ..Default::default() };
        let yes = |only: &str, f: &str| r(only).meant(Path::new(f));
        assert!(yes("", "a.png") && yes("png, heic", "a.PNG") && yes("*.png", "a.png") && yes("jpg", "a.jpeg") && yes("scan_*", "Scan_1.png") && yes("shot", "Screenshot 1.png"));
        assert!(!yes("heic", "a.png") && !yes("scan_*", "a scan_1.png") && !yes("", "~$a.docx") && !yes("", "a.tmp"));
        assert!(steps("to jpg | copy").is_err() && steps("resize ?size").is_err() && steps("to jpg | called \"{name} web\"").is_ok());
    }

    #[test]
    fn keep_move_and_replace() {
        let d = dir("then");
        let rule = |n: &str, recipe: &str, then: Then| Rule { folder: d.join(n), name: n.into(), recipe: recipe.into(), on: true, then, ..Default::default() };
        let rules = [
            Rule { called: "{name} {n} web".into(), ..rule("keep", "to jpg", Then::Keep) },
            Rule { deep: true, ..rule("move", "to jpg", Then::Move) },
            rule("replace", "resize 20 | to webp", Then::Replace),
        ];
        set(rules.to_vec());
        for n in ["keep", "move", "replace"] { picture(&d.join(n).join("before.png")); }
        let mut k = Keeper { pause: Duration::from_millis(60), ..Default::default() };
        assert_eq!(through(&mut k, &rules), 1, "only the folder that empties itself takes what waits there");
        for n in ["keep", "move", "replace"] { picture(&d.join(n).join("new.png")); }
        picture(&d.join("move/inside/deep.png"));
        std::fs::write(d.join("move/broken.png"), "no picture").unwrap();
        let began = through(&mut k, &rules);
        assert_eq!(began, 5, "one for each folder, and a second turn for what was broken");
        assert_eq!(names(&d), [
            "keep/Gyre/new 1 web.jpg", "keep/before.png", "keep/new.png",
            "move/Gyre/before.jpg", "move/Gyre/inside/deep.jpg", "move/Gyre/new.jpg", "move/Originals/before.png", "move/Originals/inside/deep.png", "move/Originals/new.png", "move/broken.png",
            "replace/before.png", "replace/new.webp",
        ]);
        let t = tally(&rules[1]);
        assert!(t.done == 3 && t.failed.len() == 1 && t.failed[0].0.ends_with("broken.png"), "{t:?}");
        // the mended file goes through when it is tried again
        picture(&d.join("move/broken.png"));
        assert_eq!(through(&mut k, &rules), 1);
        // taking it back does not start it all over
        let i = jobs::past().into_iter().find(|p| p.1.moved.iter().any(|m| m.0.ends_with("broken.png"))).unwrap().0;
        jobs::undo(i).unwrap();
        assert!(d.join("move/broken.png").exists() && !d.join("move/Gyre/broken.jpg").exists());
        assert_eq!(through(&mut k, &rules), 0);
        set(vec![]);
        std::fs::remove_dir_all(d).unwrap();
    }
}
