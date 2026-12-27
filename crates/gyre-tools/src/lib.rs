//! Everything Gyre can do to a file, apart from the wheel itself.

pub mod ai;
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
pub mod lend;
pub mod link;
pub mod load;
pub mod mail;
pub mod menu;
pub mod midi;
pub mod minify;
pub mod motion;
pub mod names;
pub mod net;
pub mod neural;
pub mod office;
pub mod onnx;
pub mod paint;
pub mod pdf;
pub mod pic;
pub mod policy;
pub mod prefs;
pub mod print;
pub mod rare;
pub mod recipe;
pub mod rtf;
pub mod run;
pub mod safe;
pub mod sheet;
pub mod subs;
pub mod svg;
pub mod tags;
pub mod text;
pub mod translate;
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
        let usual = if self.word.is_empty() { self.stem.clone() } else { format!("{} {}", self.stem, self.word) };
        let own = if self.draft { String::new() } else { prefs::get("save.name") };
        if own.trim().is_empty() || own == "{name} {word}" { return usual; }
        let now = names::now();
        let t = names::clean(&names::fill(&own, &|k| Some(match k { "name" => self.stem.clone(), "word" => self.word.clone(), "date" => now[..10].into(), "time" => now[11..].into(), _ => return None })));
        if t.is_empty() { usual } else { t }
    }
    /// A new folder for results that come in many files.
    pub fn folder(&self, word: &str) -> Result<PathBuf> {
        let name = if word.is_empty() { self.stem.clone() } else { format!("{} {word}", self.stem) };
        // making it is the claim, so two jobs never share one
        for d in names(&name, "").map(|n| self.dir.join(n)) {
            match std::fs::create_dir(&d) { Ok(()) => return Ok(d), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {} Err(e) => return Err(e.into()) }
        }
        Err(anyhow!("There is no free name for the folder"))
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
    // pictures of one job are made side by side, so a name that was given out counts as taken
    let mut taken = GIVEN.lock().unwrap_or_else(|e| e.into_inner());
    let p = names(stem, ext).map(|n| dir.join(n)).find(|p| !taken.contains(p) && !p.exists()).unwrap_or_else(|| dir.join(format!("{stem}.{ext}")));
    if is_work(dir) { taken.insert(p.clone()); }
    p
}

static GIVEN: std::sync::Mutex<std::collections::BTreeSet<PathBuf>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

/// `photo.jpg`, `photo (1).jpg`, `photo (2).jpg` and on.
fn names(stem: &str, ext: &str) -> impl Iterator<Item = String> {
    let (stem, end) = (stem.to_string(), if ext.is_empty() { String::new() } else { format!(".{ext}") });
    std::iter::once(format!("{stem}{end}")).chain((1..4096).map(move |n| format!("{stem} ({n}){end}")))
}

fn is_work(p: &Path) -> bool {
    p.ancestors().any(|a| a.file_name().is_some_and(|n| n.to_string_lossy().starts_with(".gyre-") || n.to_string_lossy().starts_with("gyre-work-")))
}

/// Move a finished file or folder to its place without ever replacing another one.
pub fn settle(from: &Path, dir: &Path) -> Result<PathBuf> {
    use windows::{core::HSTRING, Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS, ERROR_ACCESS_DENIED}, Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_COPY_ALLOWED}};
    let folder = from.is_dir();
    // `pack.tar.gz` becomes `pack (1).tar.gz`
    let whole = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let (stem, ext) = if folder { (whole.as_str(), "") } else { let s = stem(from); let n = s.len(); (&whole[..n], whole[n..].trim_start_matches('.')) };
    for n in names(stem, ext) {
        let to = dir.join(n);
        // a folder in the way answers "access denied", so look first
        if to.exists() { continue; }
        match unsafe { MoveFileExW(&HSTRING::from(from), &HSTRING::from(to.as_path()), MOVEFILE_COPY_ALLOWED) } {
            Ok(()) => return Ok(to),
            Err(e) if e.code() == ERROR_ALREADY_EXISTS.to_hresult() || e.code() == ERROR_FILE_EXISTS.to_hresult() => {}
            // a virus scanner may still be reading the new file
            Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() || e.code().0 as u32 & 0xffff == 32 => {
                std::thread::sleep(std::time::Duration::from_millis(250));
                unsafe { MoveFileExW(&HSTRING::from(from), &HSTRING::from(to.as_path()), MOVEFILE_COPY_ALLOWED) }?;
                return Ok(to);
            }
            Err(e) => return Err(e.into()),
        }
    }
    Err(anyhow!("There is no free name for the result"))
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
impl Temp {
    /// A hidden folder next to where the result will be, so putting it in place is instant and it gets the rights of that folder.
    pub fn beside(dir: &Path) -> Result<Temp> {
        use windows::{core::HSTRING, Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN}};
        let t = Temp::new()?;
        let d = dir.join(format!(".{}", t.0.file_name().unwrap_or_default().to_string_lossy().replacen("gyre-work", "gyre", 1)));
        std::fs::create_dir(&d)?;
        unsafe { let _ = SetFileAttributesW(&HSTRING::from(d.as_path()), FILE_ATTRIBUTE_HIDDEN); }
        // if Gyre is stopped in the middle, the next start finds it in this list
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(ledger(std::process::id())) { let _ = std::io::Write::write_all(&mut f, format!("{}\n", d.display()).as_bytes()); }
        Ok(Temp(d))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        GIVEN.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| !p.starts_with(&self.0));
    }
}

fn ledger(pid: u32) -> PathBuf {
    std::env::temp_dir().join(format!("gyre-open-{pid}.txt"))
}

/// Remove what an earlier Gyre left behind when it was stopped in the middle of something.
pub fn sweep() {
    use windows::Win32::{Foundation::CloseHandle, System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION}};
    let runs = |pid: u32| pid == std::process::id() || unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map(|h| { let _ = CloseHandle(h); }).is_ok() };
    for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if let Some(pid) = n.strip_prefix("gyre-open-").and_then(|n| n.strip_suffix(".txt")).and_then(|n| n.parse().ok()).filter(|p| !runs(*p)) {
            for d in std::fs::read_to_string(ledger(pid)).unwrap_or_default().lines().map(Path::new) {
                if d.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!(".gyre-{pid}-"))) { let _ = std::fs::remove_dir_all(d); }
            }
            let _ = std::fs::remove_file(e.path());
        } else if n.strip_prefix("gyre-work-").and_then(|n| n.split('-').next()).and_then(|n| n.parse().ok()).is_some_and(|p| !runs(p)) {
            let _ = std::fs::remove_dir_all(e.path());
        }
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
        1_000_000..1_000_000_000 => format!("{} MB", (n as f64 / 1e5).round() / 10.0),
        _ => format!("{} GB", (n as f64 / 1e7).round() / 100.0),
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
