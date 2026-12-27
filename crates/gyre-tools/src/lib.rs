//! Everything Gyre can do to a file, apart from the wheel itself.

pub mod archive;
pub mod av;
pub mod data;
pub mod doc;
pub mod ebook;
pub mod exif;
pub mod font;
pub mod frames;
pub mod helper;
pub mod kind;
pub mod layout;
pub mod mail;
pub mod minify;
pub mod net;
pub mod office;
pub mod paint;
pub mod pdf;
pub mod pic;
pub mod prefs;
pub mod print;
pub mod rare;
pub mod recipe;
pub mod rtf;
pub mod sheet;
pub mod subs;
pub mod svg;
pub mod text;
pub mod win;
pub mod xml;

use anyhow::{anyhow, Result};
pub use gyre_formats::CancelToken;
use std::path::{Path, PathBuf};

/// What a tool needs to know about the world while it works.
#[derive(Clone, Copy)]
pub struct Cx<'a> {
    /// How far along it is, 0 to 1.
    pub say: &'a (dyn Fn(f32) + Sync),
    pub cancel: &'a CancelToken,
}

impl Cx<'_> {
    pub fn go_on(&self) -> Result<()> {
        if self.cancel.is_cancelled() { Err(anyhow!("Cancelled")) } else { Ok(()) }
    }
}

/// Where a result goes and what it is called.
#[derive(Debug, Clone)]
pub struct To {
    pub dir: PathBuf,
    pub stem: String,
    /// Added to the name, such as "small". Empty when only the format changes.
    pub word: String,
    /// More steps follow, so keep all the quality there is.
    pub draft: bool,
}

impl To {
    pub fn new(dir: &Path, src: &Path, word: &str) -> To {
        To { dir: dir.into(), stem: stem(src), word: word.into(), draft: false }
    }
    pub fn file(&self, ext: &str) -> PathBuf {
        free_name(&self.dir, &self.name(), ext)
    }
    pub fn named(&self, word: &str, ext: &str) -> PathBuf {
        free_name(&self.dir, &format!("{} {word}", self.stem), ext)
    }
    pub fn name(&self) -> String {
        if self.word.is_empty() { self.stem.clone() } else { format!("{} {}", self.stem, self.word) }
    }
    /// A new folder for results that come in many files.
    pub fn folder(&self, word: &str) -> Result<PathBuf> {
        let name = if word.is_empty() { self.stem.clone() } else { format!("{} {word}", self.stem) };
        let d = std::iter::once(name.clone()).chain((1..4096).map(|n| format!("{name} ({n})"))).map(|n| self.dir.join(n)).find(|p| !p.exists());
        let d = d.ok_or_else(|| anyhow!("There is no free name for the folder"))?;
        std::fs::create_dir_all(&d)?;
        Ok(d)
    }
}

/// "holiday" for "holiday.jpg", and "pack" for "pack.tar.gz".
pub fn stem(p: &Path) -> String {
    let s = p.file_stem().unwrap_or(p.as_os_str()).to_string_lossy().into_owned();
    match s.to_ascii_lowercase().strip_suffix(".tar") {
        Some(k) if !k.is_empty() => s[..k.len()].to_string(),
        _ => s,
    }
}

/// A free name next to the others: `photo half.jpg`, then `photo half (1).jpg`.
pub fn free_name(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let dot = if ext.is_empty() { "" } else { "." };
    let first = dir.join(format!("{stem}{dot}{ext}"));
    std::iter::once(first.clone())
        .chain((1..4096).map(|n| dir.join(format!("{stem} ({n}){dot}{ext}"))))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// A folder for work in progress that is gone when this is dropped.
pub struct Temp(pub PathBuf);

impl Temp {
    pub fn new() -> Result<Temp> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let now = std::time::UNIX_EPOCH.elapsed()?.as_nanos();
        let d = std::env::temp_dir().join(format!("gyre-work-{}-{now:x}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&d)?;
        Ok(Temp(d))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A key that sorts `page 2` before `page 10`.
pub fn natural(s: &str) -> String {
    let (mut o, mut n) = (String::new(), String::new());
    for c in s.to_lowercase().chars().chain(['\0']) {
        if c.is_ascii_digit() { n.push(c); continue; }
        if !n.is_empty() { o += &format!("{:0>18}", std::mem::take(&mut n)); }
        o.push(c);
    }
    o
}

/// A size as people say it.
pub fn size(n: u64) -> String {
    match n {
        0..1000 => format!("{n} bytes"),
        1000..1_000_000 => format!("{} KB", n / 1000),
        1_000_000..1_000_000_000 => format!("{:.1} MB", n as f64 / 1e6),
        _ => format!("{:.2} GB", n as f64 / 1e9),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn cx() -> Cx<'static> {
        static NO: std::sync::OnceLock<CancelToken> = std::sync::OnceLock::new();
        Cx { say: &|_| {}, cancel: NO.get_or_init(CancelToken::new) }
    }

    #[test]
    fn names_do_not_clash() {
        let t = Temp::new().unwrap();
        std::fs::write(t.0.join("a b.jpg"), "").unwrap();
        assert_eq!(To::new(&t.0, Path::new("x/a.png"), "b").file("jpg"), t.0.join("a b (1).jpg"));
        assert_eq!(stem(Path::new("pack.tar.gz")), "pack");
        assert_eq!(To::new(&t.0, Path::new("a.zip"), "").folder("").unwrap(), t.0.join("a"));
        assert_eq!(To::new(&t.0, Path::new("a.zip"), "").folder("").unwrap(), t.0.join("a (1)"));
    }
}
