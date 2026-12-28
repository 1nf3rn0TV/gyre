//! The languages Gyre speaks. English is written in the code; other languages are lists of "English = theirs".

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// Code, name, list.
pub const ALL: &[(&str, &str, &str)] = &[("en", "English", ""), ("fr", "Français", include_str!("../words/fr.txt"))];

type List = (Vec<Pattern>, HashMap<Cow<'static, str>, Cow<'static, str>>);

struct Pattern {
    from: String,
    to: String,
    /// Says enough by itself to be told from the name of a file.
    sure: bool,
}

fn lists() -> &'static HashMap<&'static str, List> {
    static LISTS: OnceLock<HashMap<&'static str, List>> = OnceLock::new();
    LISTS.get_or_init(|| ALL.iter().map(|(code, _, text)| (*code, list(text))).collect())
}

fn list(text: &'static str) -> List {
    let mut whole = HashMap::new();
    let mut open = vec![];
    let pairs: Vec<_> = text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" = ")).collect();
    let mut add = |from: Cow<'static, str>, to: Cow<'static, str>| {
        if from.contains("{}") {
            let sure = from.matches("{}").count() > 1 || from.chars().filter(|c| c.is_alphabetic()).count() > 6;
            open.push(Pattern { from: from.into(), to: to.into(), sure });
        } else {
            whole.entry(from).or_insert(to);
        }
    };
    for (from, to) in &pairs { add((*from).into(), (*to).into()); }
    // a message begins with a capital when it stands alone
    for (from, to) in &pairs {
        if from.starts_with(|c: char| c.is_lowercase()) { add(capital(from).into(), capital(to).into()); }
    }
    // the longest pattern says the most
    open.sort_by_key(|p| std::cmp::Reverse(p.from.len()));
    (open, whole)
}

fn capital(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Names of files stay as they are, also when they begin like one of Gyre's sentences.
fn is_file(t: &str) -> bool {
    t.rsplit_once('.').is_some_and(|(name, end)| !name.is_empty() && !name.ends_with(' ') && (1..=5).contains(&end.len()) && end.bytes().all(|b| b.is_ascii_alphanumeric()) && end.bytes().any(|b| b.is_ascii_alphabetic()))
}

static NOW: RwLock<&str> = RwLock::new("en");

/// "auto" follows Windows.
pub fn choose(code: &str) {
    let mut buf = [0u16; 85];
    let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut buf) } as usize;
    let mine = String::from_utf16_lossy(&buf[..n.saturating_sub(1)]).to_lowercase();
    let want = if code == "auto" { &mine } else { code };
    let hit = ALL.iter().find(|l| want.starts_with(l.0)).map_or("en", |l| l.0);
    if let Ok(mut now) = NOW.write() {
        *now = hit;
    }
}

pub fn now() -> &'static str {
    NOW.read().map_or("en", |n| *n)
}

/// This text in the chosen language. `{}` in a list stands for anything, such as a number or a name.
pub fn tr(text: &str) -> Cow<'_, str> {
    let now = now();
    if now == "en" || text.is_empty() {
        return text.into();
    }
    let Some((open, whole)) = lists().get(now) else { return text.into() };
    if let Some(t) = whole.get(text) {
        return (&**t).into();
    }
    // looking through all patterns takes a moment, and windows ask for the same texts sixty times a second
    thread_local!(static KNOWN: std::cell::RefCell<(&'static str, HashMap<String, Option<String>>)> = Default::default());
    if let Some(t) = KNOWN.with_borrow(|k| if k.0 == now { k.1.get(text).cloned() } else { None }) {
        return t.map_or(text.into(), Cow::Owned);
    }
    let found = small(text, whole).or_else(|| pattern(text, open));
    KNOWN.with_borrow_mut(|k| {
        if k.0 != now || k.1.len() > 3000 { *k = (now, HashMap::new()); }
        k.1.insert(text.into(), found.clone());
    });
    found.map_or(text.into(), Cow::Owned)
}

/// "best" in the middle of a sentence is the "Best" of the list.
fn small(text: &str, whole: &HashMap<Cow<'static, str>, Cow<'static, str>>) -> Option<String> {
    let mut c = text.chars();
    let first = c.next().filter(|f| f.is_lowercase())?;
    let big: String = first.to_uppercase().chain(c).collect();
    let t = whole.get(&*big)?;
    let mut c = t.chars();
    let first = c.next()?;
    // GIF stays GIF
    Some(if c.clone().next().is_some_and(char::is_uppercase) { t.to_string() } else { first.to_lowercase().chain(c).collect() })
}

fn pattern(text: &str, open: &[Pattern]) -> Option<String> {
    let file = is_file(text);
    // "to WebP, lossless" is "to WebP" and "Lossless". Sizes and formats such as 1280 or 4K stay as they are
    let pair = || {
        let (a, b) = text.rsplit_once(", ").filter(|_| !file)?;
        let whole = &lists().get(now())?.1;
        let b = whole.get(b).map(|b| b.to_string()).or_else(|| small(b, whole)).or_else(|| (!b.chars().any(char::is_lowercase)).then(|| b.to_string()))?;
        Some(format!("{}, {b}", tr(a)))
    };
    let sure = open.iter().filter(|p| p.sure).any(|p| fill(text, &p.from).is_some());
    if let Some(t) = if sure { None } else { pair() } { return Some(t); }
    for p in open.iter().filter(|p| p.sure || !file) {
        if let Some(parts) = fill(text, &p.from) {
            let mut o = p.to.clone();
            for p in parts {
                let t = tr(p).into_owned();
                o = o.replacen("{}", &t, 1);
            }
            return Some(o);
        }
    }
    #[cfg(debug_assertions)]
    untold(text);
    None
}

/// A word that other languages say in several ways: `to (device)` in a list is this "to" and no other.
pub fn sense(word: &'static str, of: &str) -> Cow<'static, str> {
    let key = format!("{word} ({of})");
    match lists().get(now()).and_then(|(_, whole)| whole.get(key.as_str())) {
        Some(t) => t.clone(),
        None => word.into(),
    }
}

/// For whoever works on a language: `GYRE_UNTOLD=list.txt` collects what is on the screen and in no list.
#[cfg(debug_assertions)]
fn untold(text: &str) {
    use std::io::Write;
    static SEEN: std::sync::Mutex<Option<std::collections::HashSet<String>>> = std::sync::Mutex::new(None);
    let Some(to) = std::env::var_os("GYRE_UNTOLD") else { return };
    if !text.chars().any(char::is_alphabetic) { return; }
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.get_or_insert_default().insert(text.into()) {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(to) {
            let _ = writeln!(f, "{}", text.replace('\n', "\\n"));
        }
    }
}

/// What stands at each `{}`, when the text fits the pattern.
fn fill<'a>(text: &'a str, pattern: &str) -> Option<Vec<&'a str>> {
    let mut parts = pattern.split("{}");
    let mut rest = text.strip_prefix(parts.next()?)?;
    let mut out = Vec::new();
    let mut parts = parts.peekable();
    while let Some(p) = parts.next() {
        let at = if p.is_empty() && parts.peek().is_none() { rest.len() } else if parts.peek().is_none() { rest.ends_with(p).then(|| rest.len() - p.len())? } else { rest.find(p)? };
        if at == 0 {
            return None;
        }
        out.push(&rest[..at]);
        rest = &rest[at + p.len()..];
    }
    rest.is_empty().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_translated_inside_a_sentence() {
        choose("fr");
        let t = ["to WebP, lossless", "upscale 2x", "to JPG, 80%", "to GIF", "resize, 1280", "resize, 4K"].map(|t| tr(t).into_owned());
        choose("en");
        assert_eq!(t, ["en WebP, sans perte", "agrandir 2x", "en JPG, 80%", "en GIF", "taille, 1280", "taille, 4K"]);
    }

    #[test]
    fn every_list_fits_the_english() {
        for (code, _, text) in ALL {
            let mut seen = std::collections::HashSet::new();
            for l in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
                let (from, to) = l.split_once(" = ").unwrap_or_else(|| panic!("{code}: {l}"));
                assert_eq!(from.matches("{}").count(), to.matches("{}").count(), "{code}: {l}");
                assert!(!to.trim().is_empty() && !to.contains(" = "), "{code}: {l}");
                assert!(seen.insert(from), "{code}: twice: {from}");
            }
        }
    }

    /// Whoever adds a slice, a setting or a module adds its words to every language too.
    #[test]
    fn nothing_on_the_wheel_or_in_the_settings_is_forgotten() {
        use gyre_tools::prefs::{How, Opt};
        let mut all = gyre_tools::menu::texts();
        all.extend(gyre_tools::menu::PRESETS.iter().flat_map(|p| [p.0, p.1]));
        let mut opts = |list: &'static [Opt]| for o in list {
            all.extend([o.name, o.says]);
            if let How::Pick(of) = &o.how { all.extend(of.iter().map(|o| o.1)); }
        };
        gyre_tools::prefs::ALL.iter().chain(crate::options::ALL).for_each(|g| opts(g.1));
        for h in gyre_tools::helper::Helper::ALL {
            let i = h.info();
            opts(i.opts);
        }
        for h in gyre_tools::helper::Helper::ALL {
            let i = h.info();
            all.extend([h.title(), i.does]);
            all.extend(i.models.iter().flat_map(|m| [m.name, m.says]));
        }
        for (code, _, _) in &ALL[1..] {
            let (open, whole) = &lists()[code];
            // names of formats, sizes and programs are the same everywhere
            let same = |t: &str| t.split_whitespace().all(|w| w.chars().filter(|c| c.is_alphabetic()).count() < 2 || !w.chars().any(char::is_alphabetic) || w.chars().any(|c| c.is_ascii_digit()) || w.chars().filter(|c| c.is_uppercase()).count() > 1);
            let mut left: Vec<&str> = all.iter().copied().filter(|t| !same(t) && !whole.contains_key(*t) && pattern(t, open).is_none()).collect();
            left.sort_unstable();
            left.dedup();
            assert!(left.is_empty(), "words/{code}.txt has no: {left:#?}");
        }
    }

    #[test]
    fn french_leaves_names_alone() {
        let (open, whole) = &lists()["fr"];
        let say = |t: &str| {
            if let Some(t) = whole.get(t) { return t.to_string(); }
            pattern(t, open).unwrap_or_else(|| t.into())
        };
        assert_eq!(say("Copy"), "Copier");
        assert_eq!(say("3 files"), "3 fichiers");
        assert_eq!(say("Cut out"), "Retirer");
        assert_eq!(say("Cut 1.5 s"), "Couper 1.5 s");
        assert_eq!(say("Cut this.mp4"), "Cut this.mp4");
        assert_eq!(say("to do.txt"), "to do.txt");
        assert_eq!(say("Pages of a.pdf"), "Pages de a.pdf");
        assert_eq!(say("This file has no folder"), "Ce fichier n'a pas de dossier");
    }

    #[test]
    fn patterns_fill_in() {
        assert_eq!(fill("3 files, 2 MB", "{} files, {}"), Some(vec!["3", "2 MB"]));
        assert_eq!(fill("to JPG", "to {}"), Some(vec!["JPG"]));
        assert_eq!(fill("top", "to {}"), None);
        assert_eq!(fill("Get FFmpeg now", "Get {} now"), Some(vec!["FFmpeg"]));
    }
}
