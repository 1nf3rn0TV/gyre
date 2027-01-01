//! What each wheel offers for the files at hand. The slices themselves are in `menu/menu.txt`.

use crate::policy;
use crate::kind::{every, ext_of, kind_of, show, usual, Kind};
use crate::recipe::Recipe;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page { Convert, Tools, Actions, Mine }

impl Page {
    pub const ALL: [Page; 4] = [Page::Convert, Page::Tools, Page::Actions, Page::Mine];
    pub fn name(self) -> &'static str {
        match self { Page::Convert => "Convert", Page::Tools => "Tools", Page::Actions => "Actions", Page::Mine => "Mine" }
    }
    pub fn key(self) -> &'static str {
        match self { Page::Convert => "convert", Page::Tools => "tools", Page::Actions => "actions", Page::Mine => "mine" }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Slice {
    pub label: String,
    /// Second line in the middle while it is picked.
    pub says: String,
    pub recipe: String,
    /// The outer ring.
    pub subs: Vec<Slice>,
}

/// Room for slices in a wheel, and for choices in a ring.
pub const MOST: usize = 12;

struct Line { label: &'static str, says: Option<&'static str>, recipe: &'static str, many: Option<bool>, only: Vec<&'static str>, subs: Vec<Line> }

impl Line {
    fn read(t: &'static str) -> Line {
        // the first " = " parts the two halves; recipes use none with spaces
        let (left, recipe) = t.split_once(" = ").unwrap_or((t, ""));
        let mut left = left.trim();
        let mut only = vec![];
        let mut many = None;
        if let Some((e, r)) = left.strip_prefix('{').and_then(|l| l.split_once('}')) { only = e.split(' ').collect(); left = r.trim(); }
        if let Some(r) = left.strip_prefix("+ ") { many = Some(true); left = r; } else if let Some(r) = left.strip_prefix(". ") { many = Some(false); left = r; }
        let (label, says) = match left.strip_suffix(')').and_then(|l| l.split_once(" (")) { Some((l, s)) => (l, Some(s)), None => (left, None) };
        Line { label, says, recipe: recipe.trim(), many, only, subs: vec![] }
    }
    fn fits<'a>(&self, count: usize, mut files: impl Iterator<Item = &'a PathBuf>) -> bool {
        self.many.is_none_or(|m| m == (count > 1)) && match self.only.first() {
            None => true,
            // {! cbz cbr} is for all but these
            Some(&"!") => files.all(|f| !self.only.contains(&ext_of(f).as_str())),
            // {*motion} is only for photos with a film inside, {*rar} only where WinRAR is
            Some(&"*motion") => files.all(|f| crate::motion::has(f)),
            Some(&"*rar") => crate::archive::winrar().is_some(),
            _ => files.all(|f| self.only.contains(&ext_of(f).as_str())),
        }
    }
}

fn table() -> &'static BTreeMap<(&'static str, &'static str), Vec<Line>> {
    static T: OnceLock<BTreeMap<(&str, &str), Vec<Line>>> = OnceLock::new();
    T.get_or_init(|| {
        let mut all: BTreeMap<_, Vec<Line>> = BTreeMap::new();
        let mut at = ("", "");
        for l in include_str!("../menu/menu.txt").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if let Some(h) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) { at = h.split_once(' ').unwrap_or((h, "")); all.entry(at).or_default(); continue; }
            let Some(list) = all.get_mut(&at) else { continue };
            match l.strip_prefix("> ") { Some(s) => if let Some(p) = list.last_mut() { p.subs.push(Line::read(s)) }, None => list.push(Line::read(l)) }
        }
        all
    })
}

/// The name of a kind in the table and in settings.
pub fn key(k: Kind) -> &'static str {
    match k {
        Kind::Image => "image", Kind::Gif => "gif", Kind::Video => "video", Kind::Audio => "audio", Kind::Midi => "midi", Kind::Pdf => "pdf", Kind::Doc => "doc", Kind::Slides => "slides", Kind::Sheet => "sheet",
        Kind::Data => "data", Kind::Code => "code", Kind::Subs => "subs", Kind::Archive => "archive", Kind::Font => "font", Kind::Model => "model", Kind::Map => "map", Kind::Cad => "cad", Kind::Folder => "folder", Kind::Other => "other",
    }
}

/// Steps with numbers and words of one's own, for these files. On the wheel a window asks for them.
pub fn steps(files: &[PathBuf]) -> Vec<(&'static str, &'static str)> {
    let kinds: Vec<&str> = files.iter().map(|f| key(kind_of(f))).collect();
    let mut on = false;
    include_str!("../menu/steps.txt").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(|l| {
        if let Some(h) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) { on = h == "any" || !kinds.is_empty() && kinds.iter().all(|k| h.split(' ').any(|h| h == *k)); return None; }
        l.split_once(" ; ").filter(|_| on)
    }).filter(|(s, _)| Recipe::parse(s).is_ok_and(|r| !crate::run::refused(files, &r))).collect()
}

/// Every string of the wheels, for translating.
pub fn words() -> Vec<&'static str> {
    let mut v = Vec::new();
    for l in table().values().flatten() { for l in std::iter::once(l).chain(&l.subs) { v.push(l.label); v.extend(l.says); } }
    v.sort();
    v.dedup();
    v
}

/// Other words people use for this recipe.
pub fn also(recipe: &str) -> impl Iterator<Item = &'static str> + '_ {
    static T: OnceLock<Vec<(&str, &str)>> = OnceLock::new();
    T.get_or_init(|| include_str!("../menu/also.txt").lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" = ")).collect())
        .iter().filter(move |(r, _)| recipe.strip_prefix(r).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))).map(|(_, w)| *w)
}

/// "to TIFF" as a slice of its own.
pub fn plain(t: &str) -> Slice {
    Slice { label: show(t), says: format!("to {}", show(t)), recipe: format!("to {t}"), subs: vec![] }
}

// ---------- what the user changed ----------

/// A slice someone made.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Own {
    pub label: String,
    pub recipe: String,
    /// `image gif`, or empty for every kind.
    pub kinds: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Changes {
    /// `image tools` to the labels in the order they come. Labels that are not in it follow.
    pub order: BTreeMap<String, Vec<String>>,
    /// `image tools/Hide`.
    pub hidden: HashSet<String>,
    pub own: Vec<Own>,
}

static CHANGES: RwLock<Option<Changes>> = RwLock::new(None);

pub fn change(c: Changes) {
    *CHANGES.write().unwrap_or_else(|e| e.into_inner()) = Some(c);
}
pub fn changes() -> Changes {
    CHANGES.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

fn arrange(at: &str, mut v: Vec<Slice>, c: &Changes) -> Vec<Slice> {
    v.retain(|s| !c.hidden.contains(&format!("{at}/{}", s.label)));
    if let Some(o) = c.order.get(at) { v.sort_by_key(|s| o.iter().position(|l| *l == s.label).unwrap_or(usize::MAX)); }
    v
}

// ---------- the wheels ----------

/// Formats every one of these files can become.
pub fn common(files: &[PathBuf]) -> Vec<&'static str> {
    let mut sets = files.iter().map(|f| (kind_of(f), ext_of(f))).collect::<HashSet<_>>().into_iter().map(|(k, e)| every(k, &e));
    let Some(mut v) = files.first().map(|f| every(kind_of(f), &ext_of(f))) else { return vec![] };
    for s in sets.by_ref() { v.retain(|t| s.iter().any(|x| usual(x) == usual(t))); }
    v
}

fn slice(l: &Line, files: &[PathBuf], ok: &dyn Fn(&str) -> bool) -> Option<Slice> {
    offer(l, &|l| l.fits(files.len(), files.iter()) && ok(l.recipe))
}

fn offer(l: &Line, fits: &dyn Fn(&Line) -> bool) -> Option<Slice> {
    if !fits(l) { return None; }
    let mut low = l.label.to_string();
    // "Rotate" becomes "rotate", but JPG stays JPG
    if l.label.chars().nth(1).is_some_and(char::is_lowercase) && l.label.chars().filter(|c| c.is_uppercase()).count() == 1 { low = low.to_lowercase(); }
    let says = l.says.map_or_else(|| if l.recipe.starts_with("to ") { format!("to {}", l.label) } else { low.clone() }, String::from);
    let subs = l.subs.iter().filter(|s| fits(s)).map(|s| Slice { label: s.label.into(), says: s.says.map_or_else(|| under(if l.says.is_some() { &low } else { &says }, &lower(s.label)), String::from), recipe: s.recipe.into(), subs: vec![] }).collect();
    Some(Slice { label: l.label.into(), says, recipe: l.recipe.into(), subs })
}

/// The words for a choice of the outer ring: "resize, half", "copy to desktop". There is room for two short words, so a
/// long choice stands alone: "round corners".
fn under(slice: &str, choice: &str) -> String {
    let both = if slice.ends_with(" to") { format!("{slice} {choice}") } else { format!("{slice}, {choice}") };
    if slice == choice || both.chars().count() > 17 { choice.into() } else { both }
}

/// "Half turn" in the middle of a sentence; "A4" and "H.265" stay as they are.
fn lower(t: &str) -> String {
    let mut c = t.chars();
    match (c.next(), c.clone().next()) { (Some(a), Some(b)) if a.is_uppercase() && b.is_lowercase() => a.to_lowercase().chain(c).collect(), _ => t.into() }
}

/// One wheel for these files, without what the company does not want.
pub fn wheel(page: Page, files: &[PathBuf]) -> Vec<Slice> {
    let mut v = whole(page, files, false);
    if policy::any() {
        let gone = |r: &str| Recipe::parse(r).is_ok_and(|r| crate::run::refused(files, &r));
        v.retain_mut(|s| {
            s.subs.retain(|s| !gone(&s.recipe));
            if !gone(&s.recipe) { return true; }
            // the slice does what the first of its ring does
            match s.subs.first() { Some(f) => { s.recipe = f.recipe.clone(); true } None => false }
        });
    }
    v
}

/// The website lists optional actions even if the build machine lacks their programs.
pub fn catalogue(page: Page, files: &[PathBuf]) -> Vec<Slice> {
    whole(page, files, true)
}

fn whole(page: Page, files: &[PathBuf], catalogue: bool) -> Vec<Slice> {
    let Some(first) = files.first() else { return vec![] };
    let c = if catalogue { Changes::default() } else { changes() };
    let kinds: Vec<Kind> = files.iter().map(|f| kind_of(f)).collect();
    let mixed = kinds.iter().any(|k| *k != kinds[0]);
    let k = key(kinds[0]);
    let lines = |k: &'static str, p: &'static str| table().get(&(k, p)).map_or(&[][..], Vec::as_slice);
    match page {
        Page::Convert => {
            let to = common(files);
            let target = |r: &str| r.strip_prefix("to ").map(|r| r.split(' ').next().unwrap_or(r).to_string());
            let ok = |r: &str| match target(r) { Some(t) => to.iter().any(|x| usual(x) == usual(&t)), None => !mixed || r == "pdf" };
            let mut v: Vec<Slice> = lines(k, "convert").iter().filter_map(|l| slice(l, files, &ok)).collect();
            v = arrange(&format!("{k} convert"), v, &c);
            v.truncate(MOST - 1);
            let used: HashSet<String> = v.iter().filter_map(|s| target(&s.recipe)).collect();
            let left: Vec<&str> = to.iter().copied().filter(|t| !used.contains(usual(t)) && !used.contains(*t)).collect();
            if v.len() + left.len() <= MOST - 1 { v.extend(left.iter().map(|t| plain(t))); return v; }
            // the wheel shows what people use, the ring behind More the next ones, a window all of them
            let room = 6usize.saturating_sub(v.len());
            v.extend(left.iter().take(room).map(|t| plain(t)));
            let rest = &left[room.min(left.len())..];
            let mut subs: Vec<Slice> = rest.iter().take(if rest.len() > MOST { MOST - 1 } else { MOST }).map(|t| plain(t)).collect();
            if rest.len() > MOST { subs.push(Slice { label: "All".into(), says: format!("all {} formats", to.len()), recipe: "formats".into(), subs: vec![] }); }
            v.push(Slice { label: "More".into(), says: "more formats".into(), recipe: "formats".into(), subs });
            v
        }
        Page::Tools => {
            // Count the whole selection for "+" and ".", but test each kind's extension
            // rules on just its files. ZIP + DOCX can be unpacked, ZIP + TXT cannot.
            let fits = |l: &Line, kind: Kind| l.fits(files.len(), files.iter().zip(&kinds).filter_map(|(f, k)| (*k == kind).then_some(f)));
            let groups: HashSet<_> = kinds.iter().copied().collect();
            let all = |r: &str| {
                if !mixed { return true; }
                if matches!(r, "join" | "order | join") && !groups.iter().all(|k| matches!(k, Kind::Video | Kind::Gif | Kind::Audio)) && !groups.iter().all(|k| matches!(k, Kind::Doc | Kind::Slides | Kind::Code | Kind::Data)) {
                    return false;
                }
                groups.iter().all(|&k| lines(key(k), "tools").iter().any(|l| {
                    (l.recipe == r && fits(l, k)) || l.subs.iter().any(|s| s.recipe == r && fits(l, k) && fits(s, k))
                }))
            };
            let mut v: Vec<Slice> = lines(k, "tools").iter().filter_map(|l| offer(l, &|s| fits(s, kinds[0]) && all(s.recipe))).collect();
            if mixed {
                v.retain_mut(|s| {
                    // a window shows one kind at a time, so what does it at once takes its place
                    s.subs.retain(|s| !s.recipe.starts_with("edit"));
                    if s.recipe.starts_with("edit") { if let Some(f) = s.subs.first() { s.recipe = f.recipe.clone(); } }
                    s.label != "Together" && !s.recipe.starts_with("edit")
                });
                // A moving photo has this on the outer ring under Read, which an archive lacks.
                if all("extract") && !v.iter().any(|s| s.recipe == "extract" || s.subs.iter().any(|c| c.recipe == "extract")) {
                    v.push(Slice { label: "Take out".into(), says: "take out".into(), recipe: "extract".into(), subs: vec![] });
                }
                let paper = files.iter().all(|f| matches!(kind_of(f), Kind::Pdf | Kind::Image | Kind::Gif) || every(kind_of(f), &ext_of(f)).contains(&"pdf"));
                if paper && !v.iter().any(|s| s.recipe == "pdf") { v.extend(lines("mixed", "tools").iter().filter_map(|l| slice(l, files, &|_| true))); }
                if kinds.iter().all(|k| matches!(k, Kind::Video | Kind::Gif)) && !v.iter().any(|s| s.recipe == "join") { v.push(Slice { label: "Join".into(), says: "join".into(), recipe: "join".into(), subs: vec![] }); }
            }
            let mut v = arrange(&format!("{k} tools"), v, &c);
            v.truncate(MOST);
            v
        }
        Page::Actions => {
            let ok = |r: &str| match r { "copy-picture" => files.len() == 1 && kinds[0] == Kind::Image, "install" => kinds.iter().all(|k| *k == Kind::Font), "compare" | "copy-hash" => files.len() == 1 && first.is_file(), "parts 25mb" => files.len() == 1 && first.is_file(), _ => true };
            let mut v = arrange("any actions", lines("any", "actions").iter().filter_map(|l| {
                offer(l, &|s| (catalogue && s.only.first() == Some(&"*rar") || s.fits(files.len(), files.iter())) && ok(s.recipe))
            }).collect(), &c);
            v.truncate(MOST);
            v
        }
        Page::Mine => c.own.iter().filter(|o| kinds.iter().all(|k| o.kinds.is_empty() || o.kinds.split(' ').any(|n| n == key(*k)))).take(MOST).map(|o| Slice { label: o.label.clone(), says: lower(&o.label), recipe: o.recipe.clone(), subs: vec![] }).collect(),
    }
}

/// The labels of a wheel as it comes, for the page that arranges them.
pub fn labels(kind: &str, page: Page) -> Vec<&'static str> {
    table().iter().find(|t| t.0 .0 == kind && t.0 .1 == page.key()).map(|t| t.1.iter().map(|l| l.label).collect()).unwrap_or_default()
}

/// Every word the wheel can show: names of slices and what stands in the middle.
pub fn texts() -> Vec<&'static str> {
    fn add(v: &mut Vec<&'static str>, l: &Line) {
        v.push(l.label);
        v.extend(l.says);
        l.subs.iter().for_each(|s| add(v, s));
    }
    let mut v = vec![];
    table().values().flatten().for_each(|l| add(&mut v, l));
    v
}

/// Kinds that have a wheel of their own to arrange.
pub fn kinds() -> Vec<&'static str> {
    let mut v: Vec<&str> = table().keys().filter(|k| k.1 == "tools" && k.0 != "mixed").map(|k| k.0).collect();
    v.sort_by_key(|k| ["image", "gif", "video", "audio", "pdf", "doc", "slides", "sheet"].iter().position(|x| x == k).unwrap_or(99));
    v
}

/// Ready-made chains to start from.
pub const PRESETS: &[(&str, &str, &str, &str)] = &[
    ("Web photo", "At most 1920 pixels, no camera info, WebP", "resize 1920 max | strip | to webp 82", "image"),
    ("Emoji", "A square of 128 pixels under 256 KB", "crop square | resize 128 | compress 256kb", "image gif"),
    ("Sticker", "The subject on its own, 512 pixels, WebP", "background remove | crop trim | resize 512 | to webp", "image"),
    ("Profile picture", "A round picture of 512 pixels", "crop circle | resize 512", "image"),
    ("Post", "4:5 for a feed, 1350 pixels high, JPG", "crop 4:5 | resize 1350 max | to jpg 90", "image"),
    ("Screenshot to share", "A soft frame and hidden private data", "hide personal | frame soft", "image"),
    ("Scan to PDF", "Flat, sharp pages in one A4 file", "scan | pdf a4", "image"),
    ("Product photo", "White background, square, 2000 pixels", "background white | crop square | resize 2000 max | to jpg 92", "image"),
    ("Chat video", "720p and under 10 MB", "resize 720p | compress 10mb", "video"),
    ("Story", "9:16 with even sound", "crop 9:16 | sound even", "video"),
    ("Smooth GIF", "50 frames a second under 10 MB", "smooth 50 | compress 10mb", "gif"),
    ("Slowed + reverb", "And a gentle fade at the end", "slowed | fade out 4", "audio"),
    ("Podcast voice", "Clear voice, no silence, MP3", "sound voice | silence | to mp3 128", "audio"),
    ("E-mail PDF", "Small and without file info", "clean | compress strong", "pdf"),
];

/// A slice somebody shared with everyone.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shared {
    pub label: String,
    pub says: String,
    pub recipe: String,
    pub kinds: String,
    pub by: String,
}

impl Shared {
    /// Only plain work on files goes around. Nothing that deletes, moves, sends, installs or names a place on a PC.
    pub fn new(label: &str, says: &str, recipe: &str, kinds: &str, by: &str) -> anyhow::Result<Shared> {
        const NOT: &[&str] = &["shred", "unblock", "install", "rename", "copy-to", "move-to", "open-with", "reveal", "terminal", "send", "phone", "load", "run", "paper", "print", "facts", "edit", "formats", "order", "password"];
        let one = |what: &str, t: &str, most: usize| -> anyhow::Result<String> {
            let t = t.trim();
            if t.is_empty() { anyhow::bail!("Fill in {what}") }
            if t.chars().count() > most { anyhow::bail!("{what} is longer than {most} letters") }
            if t.chars().any(char::is_control) { anyhow::bail!("{what} has to stand on one line") }
            Ok(t.into())
        };
        let s = Shared { label: one("the name", label, 24)?, says: one("what it does", says, 80)?, recipe: one("the steps", recipe, 300)?, kinds: one("the kinds of files", &kinds.split_whitespace().collect::<Vec<_>>().join(" "), 80)?, by: by.trim().into() };
        let r = check(&s.recipe)?;
        if let Some(v) = r.0.iter().find(|v| NOT.contains(&v.verb.as_str())) { anyhow::bail!("The step \"{}\" can not be shared, only used at home", v.verb) }
        if let Some(a) = r.0.iter().flat_map(|v| &v.args).find(|a| a.contains(['\\', '/', ':']) && !a.split(':').all(|n| n.parse::<f64>().is_ok())) { anyhow::bail!("\"{a}\" looks like a place on your PC, which others do not have") }
        let known = self::kinds();
        if let Some(k) = s.kinds.split(' ').find(|k| !known.contains(k)) { anyhow::bail!("There is no kind of file called {k}. There are: {}", known.join(", ")) }
        Ok(s)
    }

    pub fn read(v: &serde_json::Value) -> Option<Shared> {
        let t = |k: &str| v[k].as_str().unwrap_or_default();
        Shared::new(t("name"), t("says"), t("steps"), t("kinds"), t("by")).ok()
    }
}

/// Is every step known, so a recipe someone typed can be saved?
pub fn check(recipe: &str) -> anyhow::Result<Recipe> {
    const VERBS: &str = " to compress resize rotate mirror flip crop straighten frame sticker meme caption sharpen denoise auto gray sepia invert adjust background hide scan round upscale strip shift read info count overlay \
        trim cut speed reverse boomerang loop smooth slow sound subs lut look steady fade pictures clean slowed nightcore silence channels bleep pages password stamp sign flatten searchable redact archive \
        split tidy sort turn pretty minify check mend extract parts glue qr pdf join mix blend together film zip pack run stamp print motion rare rename unblock shred compare install paper copy copy-path copy-name copy-to move-to reveal terminal share shelf float load phone send facts edit open-with copy-picture copy-hash formats called order translate ";
    let r = Recipe::parse(recipe)?;
    if r.0.is_empty() { anyhow::bail!("Write at least one step") }
    if let Some(s) = r.0.iter().find(|s| !VERBS.contains(&format!(" {} ", s.verb))) { anyhow::bail!("Gyre does not know the step \"{}\"", s.verb) }
    if let Some(i) = r.0.iter().position(|s| s.verb == "called") {
        if i == 0 || r.0[i + 1..].iter().any(|s| !is_app(&s.verb)) { anyhow::bail!("\"called\" comes last, after the work") }
        if r.0[i].args.is_empty() { anyhow::bail!("Say how the result is called, such as: called \"{{name}} web\"") }
        if is_app(&r.0[i - 1].verb) { anyhow::bail!("\"called\" needs a step that makes a file") }
    }
    Ok(r)
}

/// Steps the app does itself, because they need a window or the clipboard.
pub fn is_app(recipe: &str) -> bool {
    matches!(recipe.split(' ').next().unwrap_or_default(), "edit" | "formats" | "facts" | "copy" | "copy-path" | "copy-name" | "copy-picture" | "copy-hash" | "copy-to" | "move-to" | "reveal" | "terminal" | "open-with" | "share" | "shelf" | "float" | "load" | "phone" | "send" | "rename" | "unblock" | "shred" | "compare" | "install" | "paper" | "order")
}

/// A path that need not exist, for asking what a format could become.
pub fn sample(ext: &str) -> PathBuf {
    Path::new("a").with_extension(ext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_words_belong_to_real_recipes() {
        let all: Vec<&str> = table().values().flatten().flat_map(|l| std::iter::once(l.recipe).chain(l.subs.iter().map(|s| s.recipe))).chain(["formats"]).collect();
        let none: Vec<&str> = include_str!("../menu/also.txt").lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" = ")).map(|l| l.0)
            .filter(|r| !all.iter().any(|a| a.strip_prefix(r).is_some_and(|x| x.is_empty() || x.starts_with(' ')))).collect();
        assert!(none.is_empty(), "no recipe starts with {none:?}");
        assert!(also("background blur").count() == 2 && also("backgrounds").count() == 0);
    }

    #[test]
    fn steps_with_numbers_can_be_read() {
        let mut n = 0;
        for l in include_str!("../menu/steps.txt").lines().filter(|l| !l.is_empty() && !l.starts_with(['#', '['])) {
            let (s, says) = l.split_once(" ; ").unwrap_or_else(|| panic!("{l}"));
            check(s).unwrap_or_else(|e| panic!("{s}: {e}"));
            assert!(!says.is_empty() && !l.contains('\u{2014}'), "{l}");
            n += 1;
        }
        assert!(n > 50);
        let of = |e: &str| steps(&[sample(e)]).into_iter().map(|s| s.0.split(' ').next().unwrap()).collect::<Vec<_>>();
        assert!(of("png").contains(&"adjust") && !of("png").contains(&"redact") && of("pdf").contains(&"redact") && of("mp3").contains(&"trim") && !of("mp3").contains(&"crop") && of("bin") == ["parts"]);
    }

    #[test]
    fn every_slice_is_a_recipe_that_can_be_read() {
        for ((k, p), list) in table() {
            assert!(list.len() <= MOST + 2, "{k} {p} has {}", list.len());
            for l in list.iter().flat_map(|l| std::iter::once(l).chain(&l.subs)) {
                assert!(l.subs.len() <= MOST, "{k} {p} {}", l.label);
                let r = check(l.recipe).unwrap_or_else(|e| panic!("{k} {p} {}: {e}", l.label));
                assert!(l.label.chars().count() <= 20, "{}", l.label);
                assert_eq!(Recipe::parse(&r.to_string()).unwrap(), r, "{}", l.recipe);
            }
        }
        for p in PRESETS { check(p.2).unwrap(); }
    }

    #[test]
    fn only_harmless_slices_go_around() {
        let of = |r: &str, k: &str| Shared::new("Name", "What it does", r, k, "me").map(|_| ()).map_err(|e| e.to_string());
        for good in ["crop 9:16 | sound even", "resize 1920 max | to webp 82 | copy", "trim 0:10 0:20", "compress 10mb | called \"{name} small\""] { assert_eq!(of(good, "video image"), Ok(()), "{good}"); }
        for bad in ["shred", "to png | move-to D:\\x", "stamp C:/me/logo.png", "stamp \"\\\\pc\\logo.png\"", "to png | send Laptop", "fly", ""] { assert!(of(bad, "image").is_err(), "{bad}"); }
        assert!(of("to png", "cars").is_err() && of("to png", "").is_err());
        assert!(Shared::new("Two\nlines", "x", "to png", "image", "").is_err());
    }

    /// Every slice in the folder workshop/slices of the source.
    #[test]
    fn the_shared_slices_are_right() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../workshop/slices");
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f.path()).unwrap()).unwrap_or_else(|e| panic!("{:?}: {e}", f.path()));
            assert!(Shared::read(&v).is_some_and(|s| !s.by.is_empty()), "{:?}", f.path());
        }
    }

    #[test]
    fn wheels_never_overflow() {
        for (kind, exts) in [("image", "jpg png webp svg psd heic nef ico"), ("other", "gif mp4 mkv mp3 wav mid pdf docx txt html epub cbz pst pptx xlsx csv json xml js srt zip 7z ttf ttc stl geojson dxf gcode bin")] {
            for e in exts.split(' ') {
                for n in 1..3 {
                    let f = vec![sample(e); n];
                    for p in Page::ALL {
                        let w = wheel(p, &f);
                        assert!(w.len() <= MOST && w.iter().all(|s| s.subs.len() <= MOST), "{kind} {e} {p:?} {}", w.len());
                        let mut seen = HashSet::new();
                        assert!(w.iter().all(|s| seen.insert(s.label.clone())), "{e} {p:?} has a slice twice");
                    }
                    assert!(e == "bin" || !wheel(Page::Convert, &f).is_empty(), "{e}");
                }
            }
        }
        let w = wheel(Page::Convert, &[sample("jpg")]);
        assert!(w.iter().all(|s| s.label != "JPG") && w[0].label == "PNG" && w.last().unwrap().label == "More");
        assert_eq!(wheel(Page::Tools, &[sample("jpg")]).iter().find(|s| s.label == "Rotate").unwrap().subs.len(), 6);
    }

    #[test]
    fn mixed_tools_check_each_files_own_rules_in_either_order() {
        for (a, b, extract, compress) in [
            ("zip", "md", false, false), ("zip", "ttf", false, false),
            ("zip", "docx", true, false), ("zip", "ttc", true, false),
            ("docm", "pptm", true, true), ("pptx", "xlsm", true, true),
            ("docx", "csv", false, false), ("docx", "xlsx", true, true),
        ] {
            for pair in [[sample(a), sample(b)], [sample(b), sample(a)]] {
                let tools = wheel(Page::Tools, &pair);
                let has = |r: &str| tools.iter().any(|s| s.recipe == r || s.subs.iter().any(|sub| sub.recipe == r));
                assert_eq!(has("extract"), extract, "{pair:?}");
                assert_eq!(has("compress"), compress, "{pair:?}");
                assert!(!has("join"), "{pair:?}");
            }
        }
        let files = [sample("zip"), sample("docx"), sample("txt")];
        assert!(!wheel(Page::Tools, &files).iter().any(|s| s.recipe == "extract"));
    }

    #[test]
    fn older_office_outputs_are_available_from_the_format_picker() {
        for (ext, old) in [("docx", "doc"), ("xlsx", "xls"), ("pptx", "ppt")] {
            assert!(common(&[sample(ext)]).contains(&old), "{ext} -> {old}");
            assert!(crate::rare::can(ext, old) && crate::rare::writes(old));
        }
    }

    #[test]
    fn a_mix_gets_what_fits_all_of_it() {
        let w = wheel(Page::Tools, &[sample("jpg"), sample("pdf")]);
        assert!(w.iter().any(|s| s.recipe == "pdf") && w.iter().any(|s| s.label == "Rotate"));
        assert!(w.iter().find(|s| s.label == "Rotate").unwrap().subs.iter().all(|s| s.label != "Mirror"));
        assert!(wheel(Page::Tools, &[sample("mp4"), sample("gif")]).iter().any(|s| s.recipe == "join"));
        assert!(wheel(Page::Convert, &[sample("jpg"), sample("docx")]).iter().any(|s| s.label == "PDF"));
    }
}
