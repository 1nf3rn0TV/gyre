//! New names for many files at once, and the names of results.

use crate::{exif, kind::ext_of};
use anyhow::{bail, Result};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    /// `{name} {n}`; see `fill`.
    pub pattern: String,
    /// Words to look for in the name, and what takes their place.
    pub find: String,
    pub with: String,
    /// The first number.
    pub from: usize,
    pub case: Case,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Case { #[default] Keep, Small, Large, Title }

/// The day and time in this PC's own time.
fn local(t: SystemTime) -> String {
    use windows::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    let n = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() / 100) as u64 + 116_444_736_000_000_000;
    let f = FILETIME { dwLowDateTime: n as u32, dwHighDateTime: (n >> 32) as u32 };
    let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let ok = unsafe { FileTimeToSystemTime(&f, &mut u).and_then(|_| SystemTimeToTzSpecificLocalTime(None, &u, &mut l)) }.is_ok();
    let s = if ok { l } else { u };
    format!("{:04}-{:02}-{:02} {:02}.{:02}.{:02}", s.wYear, s.wMonth, s.wDay, s.wHour, s.wMinute, s.wSecond)
}

pub fn now() -> String {
    local(SystemTime::now())
}

/// When a photo was taken, or when any other file was last changed.
fn when(f: &Path) -> String {
    if matches!(ext_of(f).as_str(), "jpg" | "jpeg" | "png" | "webp" | "heic" | "tiff" | "tif" | "dng" | "cr2" | "nef" | "arw") {
        // the notes stand near the start
        let mut b = vec![0u8; 256 << 10];
        let n = std::fs::File::open(f).and_then(|mut f| std::io::Read::read(&mut f, &mut b)).unwrap_or(0);
        if let Some(t) = exif::Exif::find(&b[..n]).and_then(|e| e.tags().into_iter().find(|t| t.id == 0x9003 && t.text.len() >= 19)) {
            return format!("{} {}", t.text[..10].replace(':', "-"), t.text[11..19].replace(':', "."));
        }
    }
    f.metadata().and_then(|m| m.modified()).map_or(String::new(), local)
}

/// Put what is known in place of `{name}`, `{n}`, `{date}` and the others. `{n:3}` writes 001.
pub fn fill(pattern: &str, get: &dyn Fn(&str) -> Option<String>) -> String {
    let mut o = String::new();
    let mut rest = pattern;
    while let Some((a, b)) = rest.split_once('{') {
        o += a;
        let Some((k, r)) = b.split_once('}') else { o.push('{'); rest = b; continue };
        match get(k) { Some(v) => o += &v, None => o += &format!("{{{k}}}") }
        rest = r;
    }
    o += rest;
    o.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What Windows takes as a name.
pub fn clean(name: &str) -> String {
    let t: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c }).collect();
    let t = t.trim().trim_end_matches(['.', ' ']).to_string();
    // names such as CON belong to Windows
    let base = t.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let own = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.ends_with(|c: char| c.is_ascii_digit()));
    if own { format!("{t}_") } else { t }
}

/// The new name of every file, in order. An empty name means it can not be done.
pub fn plan(files: &[PathBuf], p: &Plan) -> Vec<String> {
    let wide = (p.from + files.len()).saturating_sub(1).to_string().len();
    let mut seen = std::collections::HashSet::new();
    files.iter().enumerate().map(|(i, f)| {
        let ext = if f.is_dir() { String::new() } else { f.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy())) };
        let whole = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let old = whole[..whole.len() - ext.len()].to_string();
        let old = if p.find.is_empty() { old } else { swap(&old, &p.find, &p.with) };
        let day = std::cell::OnceCell::new();
        let day = || day.get_or_init(|| when(f)).clone();
        let name = fill(if p.pattern.trim().is_empty() { "{name}" } else { &p.pattern }, &|k| Some(match k {
            "name" => old.clone(),
            "n" => format!("{:0wide$}", p.from + i),
            "date" => day().split(' ').next().unwrap_or_default().into(),
            "time" => day().split(' ').nth(1).unwrap_or_default().into(),
            "year" => day().get(..4).unwrap_or_default().into(),
            "folder" => f.parent().and_then(|p| p.file_name()).map_or(String::new(), |n| n.to_string_lossy().into_owned()),
            "ext" => ext.trim_start_matches('.').into(),
            k => return k.strip_prefix("n:").and_then(|w| w.parse::<usize>().ok()).map(|w| format!("{:0w$}", p.from + i, w = w.min(9))),
        }));
        let name = match p.case { Case::Keep => name, Case::Small => name.to_lowercase(), Case::Large => name.to_uppercase(), Case::Title => title(&name) };
        let name = clean(&name);
        if name.is_empty() { return String::new(); }
        // two files never get one name
        let mut out = format!("{name}{ext}");
        let mut k = 2;
        while !seen.insert((f.parent().map(Path::to_path_buf), out.to_lowercase())) { out = format!("{name} ({k}){ext}"); k += 1; }
        out
    }).collect()
}

/// Large and small letters are the same when looking for words.
fn swap(t: &str, find: &str, with: &str) -> String {
    let (low, want) = (t.to_lowercase(), find.to_lowercase());
    // some letters change their length when they get small
    if low.len() != t.len() { return t.replace(find, with); }
    let (mut o, mut at) = (String::new(), 0);
    while let Some(i) = low[at..].find(&want) { o += &t[at..at + i]; o += with; at += i + want.len(); }
    o + &t[at..]
}

fn title(t: &str) -> String {
    let mut o = String::new();
    let mut start = true;
    for c in t.chars() {
        if start { o.extend(c.to_uppercase()); } else { o.extend(c.to_lowercase()); }
        start = !(c.is_alphanumeric() || c == '\'');
    }
    o
}

/// Rename for real. Gives from where to where, for undo. Nothing is ever written over.
pub fn apply(files: &[PathBuf], names: &[String]) -> Result<Vec<(PathBuf, PathBuf)>> {
    let pairs: Vec<(PathBuf, PathBuf)> = files.iter().zip(names).filter(|(_, n)| !n.is_empty()).map(|(f, n)| (f.clone(), f.with_file_name(n))).filter(|(a, b)| a != b).collect();
    if pairs.is_empty() { bail!("Every file has this name already") }
    let own: std::collections::HashSet<String> = files.iter().map(|f| f.to_string_lossy().to_lowercase()).collect();
    for (_, b) in &pairs {
        if b.exists() && !own.contains(&b.to_string_lossy().to_lowercase()) { bail!("There is already a file called \"{}\"", b.file_name().unwrap_or_default().to_string_lossy()) }
    }
    // a becomes b while b becomes a: everything steps aside first
    let aside: Vec<PathBuf> = pairs.iter().enumerate().map(|(i, (a, _))| a.with_file_name(format!(".gyre-{}-{i}.tmp", std::process::id()))).collect();
    let mut done = 0;
    let first: std::io::Result<()> = pairs.iter().zip(&aside).try_for_each(|((a, _), t)| std::fs::rename(a, t).inspect(|_| done += 1));
    let r = first.and_then(|_| {
        let mut k = 0;
        let r = pairs.iter().zip(&aside).try_for_each(|((_, b), t)| std::fs::rename(t, b).inspect(|_| k += 1));
        if r.is_err() { for (_, (b, t)) in pairs.iter().map(|p| &p.1).zip(&aside).enumerate().take(k) { let _ = std::fs::rename(b, t); } }
        r
    });
    if let Err(e) = r {
        for ((a, _), t) in pairs.iter().zip(&aside).take(done) { let _ = std::fs::rename(t, a); }
        return Err(e.into());
    }
    Ok(pairs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_files_get_new_names_and_can_swap_them() {
        let d = std::env::temp_dir().join(format!("gyre-names-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f: Vec<PathBuf> = ["1.txt", "2.txt", "IMG_7 Copy.txt"].iter().map(|n| { let p = d.join(n); std::fs::write(&p, n).unwrap(); p }).collect();
        let p = |pattern: &str| Plan { pattern: pattern.into(), from: 1, ..Default::default() };
        assert_eq!(plan(&f, &p("Trip {n:3}")), ["Trip 001.txt", "Trip 002.txt", "Trip 003.txt"]);
        assert_eq!(plan(&f, &p("same")), ["same.txt", "same (2).txt", "same (3).txt"]);
        assert_eq!(plan(&f[2..], &Plan { find: "copy".into(), with: "".into(), case: Case::Title, ..p("{name}") }), ["Img_7.txt"]);
        assert_eq!(plan(&f[..1], &p("a:b?")), ["a-b-.txt"]);
        assert_eq!(plan(&f[..1], &p("con")), ["con_.txt"]);
        // 1 and 2 change places
        let done = apply(&f[..2], &["2.txt".into(), "1.txt".into()]).unwrap();
        assert_eq!((std::fs::read_to_string(&f[0]).unwrap(), done.len()), ("2.txt".into(), 2));
        assert!(apply(&f[..1], &["IMG_7 Copy.txt".into()]).is_err());
        assert!(f.iter().all(|f| f.exists()));
        std::fs::remove_dir_all(d).unwrap();
    }
}
