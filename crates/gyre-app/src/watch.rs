//! Folders Gyre keeps an eye on. A file that arrives there is worked on by itself.

use crate::app::{hand, Event};
use crate::jobs;
use gyre_tools::kind::{ext_of, kind_of};
use gyre_tools::menu;
use gyre_tools::recipe::Recipe;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rule {
    pub folder: PathBuf,
    pub name: String,
    pub recipe: String,
    /// `image gif`, or empty for all that fit.
    pub kinds: String,
    pub on: bool,
}

/// Results go here, inside the folder, so they are never taken for new files.
pub const DONE: &str = "Gyre";

static RULES: RwLock<Vec<Rule>> = RwLock::new(Vec::new());

pub fn rules() -> Vec<Rule> {
    RULES.read().unwrap_or_else(|e| e.into_inner()).clone()
}
pub fn set(v: Vec<Rule>) {
    *RULES.write().unwrap_or_else(|e| e.into_inner()) = v;
}

/// Is this file meant? Half-finished downloads are not.
fn meant(r: &Rule, f: &Path) -> bool {
    let name = f.file_name().unwrap_or_default().to_string_lossy().to_string();
    let ext = ext_of(f);
    if name.starts_with(['.', '~']) || matches!(ext.as_str(), "" | "crdownload" | "part" | "partial" | "tmp" | "download" | "opdownload" | "ini" | "lnk" | "url") {
        return false;
    }
    if !r.kinds.is_empty() {
        return r.kinds.split(' ').any(|k| k == menu::key(kind_of(f)));
    }
    match r.recipe.strip_prefix("to ").and_then(|t| t.split([' ', '|']).next()) {
        Some(t) => ext != t && gyre_tools::kind::usual(&ext) != gyre_tools::kind::usual(t) && menu::common(&[f.to_path_buf()]).iter().any(|c| gyre_tools::kind::usual(c) == gyre_tools::kind::usual(t)),
        None => true,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Seen {
    /// It was there from the start, or is done.
    Old,
    /// Its size and time, to see whether it still grows.
    Grows(u64, Option<SystemTime>),
}

#[derive(Default)]
pub struct Watcher {
    known: HashMap<PathBuf, HashMap<PathBuf, Seen>>,
}

impl Watcher {
    /// Look once. Gives the files that arrived whole since the last look.
    pub fn look(&mut self, rules: &[Rule]) -> Vec<(Rule, PathBuf)> {
        let mut out = vec![];
        self.known.retain(|k, _| rules.iter().any(|r| r.on && r.folder == *k));
        let mut folders: Vec<&PathBuf> = rules.iter().filter(|r| r.on).map(|r| &r.folder).collect();
        folders.sort();
        folders.dedup();
        for d in folders {
            let Ok(list) = std::fs::read_dir(d) else { continue };
            let first = !self.known.contains_key(d);
            let known = self.known.entry(d.clone()).or_default();
            let mut now = HashMap::new();
            for e in list.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())) {
                let (f, m) = (e.path(), e.metadata().ok());
                let size = Seen::Grows(m.as_ref().map_or(0, |m| m.len()), m.and_then(|m| m.modified().ok()));
                let state = match known.get(&f) {
                    _ if first => Seen::Old,
                    Some(Seen::Old) => Seen::Old,
                    // it stopped growing, and nobody holds it open for writing
                    Some(old) if *old == size && size != Seen::Grows(0, None) && std::fs::OpenOptions::new().read(true).append(true).open(&f).is_ok() => {
                        out.extend(rules.iter().filter(|r| r.on && r.folder == *d && meant(r, &f)).map(|r| (r.clone(), f.clone())));
                        Seen::Old
                    }
                    _ => size,
                };
                now.insert(f, state);
            }
            *known = now;
        }
        out
    }
}

pub fn start() {
    std::thread::spawn(|| {
        let mut w = Watcher::default();
        loop {
            std::thread::sleep(Duration::from_millis(1800));
            for (r, f) in w.look(&rules()) {
                let Ok(recipe) = Recipe::parse(&r.recipe) else { continue };
                let job = jobs::start_in(recipe, &r.name, vec![f], &r.folder.join(DONE));
                hand(Event::Watch(job));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_new_whole_files_that_fit_are_taken() {
        let d = std::env::temp_dir().join(format!("gyre-watch-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("old.png"), "x").unwrap();
        let rule = |recipe: &str, kinds: &str| Rule { folder: d.clone(), name: "n".into(), recipe: recipe.into(), kinds: kinds.into(), on: true };
        let rules = [rule("to jpg", ""), rule("resize 512", "gif")];
        let mut w = Watcher::default();
        assert!(w.look(&rules).is_empty(), "what was there stays as it is");
        for n in ["new.png", "already.jpg", "half.png.crdownload", "a.mp3", "b.gif"] { std::fs::write(d.join(n), "x").unwrap(); }
        assert!(w.look(&rules).is_empty(), "it may still grow");
        std::fs::write(d.join("new.png"), "xx").unwrap();
        let got: Vec<String> = w.look(&rules).into_iter().map(|(r, f)| format!("{} {}", r.recipe, f.file_name().unwrap().to_string_lossy())).collect();
        assert!(got.contains(&"resize 512 b.gif".to_string()) && !got.iter().any(|g| g.contains("new.png") || g.contains("already") || g.contains("half") || g.contains("mp3")), "{got:?}");
        assert_eq!(w.look(&rules).into_iter().map(|x| x.1).collect::<Vec<_>>(), vec![d.join("new.png")]);
        assert!(w.look(&rules).is_empty(), "and only once");
        std::fs::remove_dir_all(d).unwrap();
    }
}
