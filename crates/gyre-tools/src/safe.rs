//! Checksums, files that Windows blocks, and files that are to be gone for good.

use crate::Cx;
use anyhow::{bail, Context, Result};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::DeleteFileW;

fn feed<D: digest::Digest>(p: &Path, cx: Cx) -> Result<String> {
    let mut f = std::fs::File::open(p)?;
    let all = f.metadata()?.len().max(1);
    let (mut h, mut b, mut done) = (D::new(), vec![0u8; 1 << 20], 0u64);
    loop {
        cx.go_on()?;
        let n = f.read(&mut b)?;
        if n == 0 { break; }
        h.update(&b[..n]);
        done += n as u64;
        (cx.say)(done as f32 / all as f32);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// `md5`, `sha1`, `sha256` or `sha512`.
pub fn sum(p: &Path, kind: &str, cx: Cx) -> Result<String> {
    match kind {
        "md5" => feed::<md5::Md5>(p, cx),
        "sha1" => feed::<sha1::Sha1>(p, cx),
        "" | "sha256" => feed::<sha2_new::Sha256>(p, cx),
        "sha512" => feed::<sha2_new::Sha512>(p, cx),
        k => bail!("Gyre does not know the checksum \"{k}\""),
    }
}

/// The first checksum in a text, and what kind it is. Web pages write them with a name in front or behind.
pub fn find_sum(t: &str) -> Option<(String, &'static str)> {
    t.split(|c: char| !c.is_ascii_hexdigit()).find_map(|w| {
        let k = match w.len() { 32 => "md5", 40 => "sha1", 64 => "sha256", 128 => "sha512", _ => return None };
        Some((w.to_lowercase(), k))
    })
}

/// Take away the note that a file came from the internet, as the box in its properties does. Gives how many had one.
pub fn unblock(files: &[PathBuf], cx: Cx) -> Result<usize> {
    let mut n = 0;
    let mut open: Vec<PathBuf> = files.to_vec();
    while let Some(p) = open.pop() {
        cx.go_on()?;
        let m = std::fs::symlink_metadata(&p)?;
        // links to other places are not followed
        if m.is_symlink() { continue; }
        if m.is_dir() { open.extend(std::fs::read_dir(&p)?.flatten().map(|e| e.path())); continue; }
        if unsafe { DeleteFileW(&HSTRING::from(format!("{}:Zone.Identifier", p.display()))) }.is_ok() { n += 1; }
    }
    Ok(n)
}

/// Why this can not be shredded. Only plain files a person picked one by one can: no folders, no links, nothing that
/// belongs to Windows or to an installed app.
pub fn keep(p: &Path) -> Option<&'static str> {
    let Ok(m) = std::fs::symlink_metadata(p) else { return Some("This file is no longer there") };
    if m.is_symlink() { return Some("This is a link to another place"); }
    if !m.is_file() { return Some("Folders can not be shredded. Open the folder and pick the files"); }
    let Ok(real) = std::fs::canonicalize(p) else { return Some("This file can not be reached") };
    let owned = ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramData"].iter().filter_map(|k| std::env::var_os(k)).filter_map(|d| std::fs::canonicalize(d).ok()).any(|d| real.starts_with(d));
    if owned { return Some("This file belongs to Windows or to an app"); }
    None
}

/// How many files are shredded at once at most. More than this is more likely a slip than a wish.
pub const MOST: usize = 100;

/// Write over these files, then delete them. They do not go to the bin. Every file is checked before the first is touched.
pub fn shred(files: &[PathBuf], cx: Cx) -> Result<usize> {
    if files.len() > MOST { bail!("Gyre shreds {MOST} files at once at most") }
    if let Some(w) = files.iter().find_map(|f| keep(f)) { bail!("{w}") }
    let bytes: u64 = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum::<u64>().max(1);
    let mut done = 0u64;
    let mut noise = Noise(std::time::UNIX_EPOCH.elapsed().map_or(7, |d| d.as_nanos() as u64) | 1);
    let mut b = vec![0u8; 1 << 20];
    for f in files {
        cx.go_on()?;
        let mut o = std::fs::OpenOptions::new().write(true).open(f).with_context(|| format!("\"{}\" can not be written over", f.file_name().unwrap_or_default().to_string_lossy()))?;
        let len = o.metadata()?.len();
        let mut at = 0;
        while at < len {
            noise.fill(&mut b);
            let n = (len - at).min(b.len() as u64) as usize;
            o.write_all(&b[..n])?;
            at += n as u64;
            done += n as u64;
            (cx.say)((done as f64 / bytes as f64) as f32);
        }
        o.sync_all()?;
        o.set_len(0)?;
        drop(o);
        std::fs::remove_file(f)?;
    }
    Ok(files.len())
}

/// Bytes that say nothing about the file that was there.
struct Noise(u64);
impl Noise {
    fn fill(&mut self, b: &mut [u8]) {
        for c in b.chunks_mut(8) {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            c.copy_from_slice(&self.0.wrapping_mul(0x2545_f491_4f6c_dd1d).to_le_bytes()[..c.len()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gyre-safe-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn sums_are_found_and_right() {
        let d = dir("sums");
        let f = d.join("a.txt");
        std::fs::write(&f, "abc").unwrap();
        let never = crate::CancelToken::new();
        let cx = Cx { say: &|_| {}, cancel: &never };
        assert_eq!(sum(&f, "md5", cx).unwrap(), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(sum(&f, "sha1", cx).unwrap(), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(sum(&f, "sha256", cx).unwrap(), crate::net::hash_file(&f).unwrap());
        assert!(sum(&f, "sha512", cx).unwrap().starts_with("ddaf35a193617aba"));
        assert_eq!(find_sum("SHA1: A9993E364706816ABA3E25717850C26C9CD0D89D  a.txt").unwrap(), ("a9993e364706816aba3e25717850c26c9cd0d89d".into(), "sha1"));
        assert_eq!(find_sum("nothing here, only words and 12345"), None);
        // blocked, then not
        std::fs::write(format!("{}:Zone.Identifier", f.display()), "[ZoneTransfer]\r\nZoneId=3").unwrap();
        assert_eq!((unblock(std::slice::from_ref(&f), cx).unwrap(), unblock(std::slice::from_ref(&f), cx).unwrap()), (1, 0));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// This only asks what would be refused. Nothing here goes near the shredder.
    #[test]
    fn windows_folders_and_links_are_kept() {
        let d = dir("keep");
        let root = std::env::var("SystemRoot").unwrap();
        for p in [root.clone(), format!("{root}\\explorer.exe"), format!("{root}\\System32\\notepad.exe"), "C:\\".into(), d.display().to_string(), d.join("none.txt").display().to_string()] {
            assert!(keep(Path::new(&p)).is_some(), "{p}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Only ever a file this test has just made.
    #[test]
    fn a_shredded_file_is_gone() {
        let d = dir("shred");
        let f = d.join("secret.txt");
        std::fs::write(&f, vec![7u8; 3000]).unwrap();
        let never = crate::CancelToken::new();
        assert_eq!(shred(std::slice::from_ref(&f), Cx { say: &|_| {}, cancel: &never }).unwrap(), 1);
        assert!(!f.exists() && d.exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
