//! The languages Gyre speaks. English is written in the code; other languages are lists of "English = theirs".

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// Code, name, list.
pub const ALL: &[(&str, &str, &str)] = &[("en", "English", ""), ("fr", "Français", include_str!("../words/fr.txt"))];

type List = (Vec<(String, String)>, HashMap<&'static str, &'static str>);

fn lists() -> &'static HashMap<&'static str, List> {
    static LISTS: OnceLock<HashMap<&'static str, List>> = OnceLock::new();
    LISTS.get_or_init(|| {
        ALL.iter().map(|(code, _, text)| {
            let pairs = text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" = "));
            let mut open: Vec<(String, String)> = pairs.clone().filter(|p| p.0.contains("{}")).map(|p| (p.0.into(), p.1.into())).collect();
            // the longest pattern says the most
            open.sort_by_key(|p| std::cmp::Reverse(p.0.len()));
            (*code, (open, pairs.collect()))
        }).collect()
    })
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
        return (*t).into();
    }
    for (from, to) in open {
        if let Some(parts) = fill(text, from) {
            let mut o = to.clone();
            for p in parts {
                let t = tr(p).into_owned();
                o = o.replacen("{}", &t, 1);
            }
            return o.into();
        }
    }
    text.into()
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
    fn patterns_fill_in() {
        assert_eq!(fill("3 files, 2 MB", "{} files, {}"), Some(vec!["3", "2 MB"]));
        assert_eq!(fill("to JPG", "to {}"), Some(vec!["JPG"]));
        assert_eq!(fill("top", "to {}"), None);
        assert_eq!(fill("Get FFmpeg now", "Get {} now"), Some(vec!["FFmpeg"]));
    }
}
