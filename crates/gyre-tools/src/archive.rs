//! Archives: opening nearly all of them, writing the usual ones.

use crate::helper::Helper;
use crate::kind::{ext_of, kind_of, Kind};
use crate::pdf::Locked;
use crate::{helper, Cx, Temp, To};
use anyhow::{anyhow, bail, Context, Result};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

/// The tar that comes with Windows. It reads far more than tar files.
fn tar() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:/Windows".into())).join("System32/tar.exe")
}

/// 7-Zip, installed by the user or fetched by Gyre, for the rare ones.
pub fn seven() -> Option<PathBuf> {
    let own = ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(|r| PathBuf::from(r).join("7-Zip/7z.exe")).find(|p| p.is_file());
    own.or_else(|| [helper::folder(Helper::SevenZip).join("7z.exe"), helper::folder(Helper::Rare).join("engines/7zip/7z.exe")].into_iter().find(|p| p.is_file()))
}

/// The full kind of a file: `a.tar.gz` is `tar.gz`.
pub fn kind(p: &Path) -> String {
    let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    for (a, b) in [(".tar.gz", "tar.gz"), (".tgz", "tar.gz"), (".tar.xz", "tar.xz"), (".txz", "tar.xz"), (".tar.zst", "tar.zst"), (".tzst", "tar.zst"), (".tar.bz2", "tar.bz2"), (".tbz2", "tar.bz2"), (".tbz", "tar.bz2")] {
        if n.ends_with(a) { return b.into(); }
    }
    match ext_of(p).as_str() {
        "jar" | "war" | "apk" | "xpi" | "nupkg" | "whl" | "vsix" | "msix" | "appx" | "ipa" | "skill" | "wbpz" | "zxp" | "apks" | "xapk" | "apkm" | "aab" | "cbz" | "epub" | "docx" | "pptx" | "xlsx" | "kmz" | "gyreskin" => "zip".into(),
        "cb7" => "7z".into(),
        "cbr" => "rar".into(),
        "cbt" => "tar".into(),
        e => e.into(),
    }
}

/// A place inside `dir` for a name from an archive, or nothing if the name tries to leave it.
fn place(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut p = dir.to_path_buf();
    let mut any = false;
    for s in name.split(['/', '\\']).filter(|s| !s.is_empty() && *s != ".") {
        if s == ".." { return None; }
        let s: String = s.chars().map(|c| if ":*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
        let s = s.trim_end_matches(['.', ' ']);
        let base = s.split('.').next().unwrap_or_default().to_ascii_lowercase();
        let device = matches!(base.as_str(), "con" | "prn" | "aux" | "nul") || base.len() == 4 && (base.starts_with("com") || base.starts_with("lpt")) && base.ends_with(|c: char| c.is_ascii_digit());
        p.push(if s.is_empty() { "_".into() } else if device { format!("_{s}") } else { s.to_string() });
        any = true;
    }
    any.then_some(p)
}

/// Old zip files keep names in the letters of the computer that made them.
fn name_of(raw: &[u8], given: &str) -> String {
    if raw.is_ascii() { return given.into(); }
    if let Ok(t) = std::str::from_utf8(raw) { return t.into(); }
    let mut w = vec![0u16; raw.len() * 2];
    let n = unsafe { windows::Win32::Globalization::MultiByteToWideChar(1, Default::default(), raw, Some(&mut w)) };
    if n > 0 { String::from_utf16_lossy(&w[..n as usize]) } else { given.into() }
}

struct Count<'a, R> { r: R, done: &'a mut u64, all: u64, cx: Cx<'a> }
impl<R: Read> Read for Count<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        if self.cx.cancel.is_cancelled() { return Err(std::io::Error::other("Cancelled")); }
        let n = self.r.read(b)?;
        *self.done += n as u64;
        if self.all > 0 { (self.cx.say)((*self.done as f32 / self.all as f32).min(0.999)); }
        Ok(n)
    }
}

fn room(dir: &Path, need: u64) -> Result<()> {
    if crate::win::free_space(dir).is_some_and(|f| need > f) {
        bail!("There is not enough room: this unpacks to {}", crate::size(need));
    }
    Ok(())
}

/// Unpack into `dir`, which exists.
pub fn unpack(src: &Path, dir: &Path, password: &str, cx: Cx) -> Result<()> {
    match kind(src).as_str() {
        "zip" => unzip(src, dir, password, cx),
        "7z" => un7z(src, dir, password, cx),
        "gz" | "bz2" | "xz" | "zst" | "lzma" | "lz4" => single(src, dir, cx),
        "tar.zst" | "tar.xz" | "tar.gz" | "tar.bz2" | "tar" | "iso" | "cab" | "rar" | "cpgz" | "img" => {
            by_tar(src, dir, password, cx).or_else(|e| if e.is::<Locked>() && password.is_empty() { Err(e) } else { by_seven(src, dir, password, cx).map_err(|n| if n.is::<helper::Missing>() && !e.is::<Locked>() { e } else { n }) })
        }
        _ => {
            // deb, rpm, crx, msi, dmg, wim and whatever else may be one of these inside
            let b = head(src);
            if b.starts_with(b"PK") || b.starts_with(b"Cr24") { return unzip(src, dir, password, cx); }
            by_seven(src, dir, password, cx).or_else(|e| by_tar(src, dir, password, cx).map_err(|_| e)).or_else(|e| match crate::rare::of(&ext_of(src)) {
                Some(f) if f.family == "archive" && !e.is::<Locked>() => crate::rare::extract(src, &To { dir: dir.into(), stem: crate::stem(src), word: String::new(), draft: true }, password, cx).map(|_| ()),
                _ => Err(e),
            })
        }
    }
}

fn head(p: &Path) -> Vec<u8> {
    let mut b = Vec::new();
    let _ = File::open(p).map(|f| f.take(512).read_to_end(&mut b));
    b
}

fn unzip(src: &Path, dir: &Path, password: &str, cx: Cx) -> Result<()> {
    let mut z = zip::ZipArchive::new(BufReader::new(File::open(src)?)).map_err(|_| anyhow!("This archive is damaged"))?;
    let mut all = 0;
    for i in 0..z.len() {
        let f = z.by_index_raw(i)?;
        if f.encrypted() && password.is_empty() { return Err(anyhow!(Locked)); }
        all += f.size();
    }
    room(dir, all)?;
    let mut done = 0;
    for i in 0..z.len() {
        cx.go_on()?;
        let (name, folder, link, time) = { let f = z.by_index_raw(i)?; (name_of(f.name_raw(), &f.name().map(|n| n.into_owned()).unwrap_or_default()), f.is_dir(), f.is_symlink(), f.last_modified()) };
        let Some(p) = place(dir, &name) else { continue };
        if folder { std::fs::create_dir_all(&p)?; continue; }
        if link { continue; }
        if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
        let r = if password.is_empty() { z.by_index(i) } else { z.by_index_decrypt(i, password.as_bytes()) };
        let f = r.map_err(|e| if matches!(e, zip::result::ZipError::InvalidPassword) { anyhow!(Locked) } else { anyhow!("{name}: {e}") })?;
        let mut o = File::create(&p)?;
        std::io::copy(&mut Count { r: f, done: &mut done, all, cx }, &mut o).with_context(|| format!("{name} is damaged"))?;
        if let Some(t) = time.and_then(|t| stamp(t.year() as i64, t.month(), t.day(), t.hour(), t.minute(), t.second())) { let _ = o.set_modified(t); }
    }
    Ok(())
}

fn stamp(y: i64, m: u8, d: u8, h: u8, mi: u8, s: u8) -> Option<std::time::SystemTime> {
    let days = crate::exif::days(y, m as i64, d as i64);
    let secs = days * 86400 + h as i64 * 3600 + mi as i64 * 60 + s as i64;
    std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(u64::try_from(secs).ok()?))
}

fn un7z(src: &Path, dir: &Path, password: &str, cx: Cx) -> Result<()> {
    use sevenz_rust2::{ArchiveReader, Error, Password};
    let lock = |e: Error| match e { Error::PasswordRequired | Error::MaybeBadPassword(_) => anyhow!(Locked), e if e.to_string() == "Cancelled" => anyhow!("Cancelled"), e => anyhow!("This archive can not be opened: {e}") };
    let mut z = ArchiveReader::open(src, Password::from(password)).map_err(lock)?;
    let all: u64 = z.archive().files.iter().map(|f| f.size()).sum();
    room(dir, all)?;
    let mut done = 0;
    z.for_each_entries(|e, r| {
        let Some(p) = place(dir, e.name()) else { return Ok(true) };
        if e.is_directory() { std::fs::create_dir_all(&p)?; return Ok(true); }
        if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
        let mut o = File::create(&p)?;
        std::io::copy(&mut Count { r, done: &mut done, all, cx }, &mut o)?;
        Ok(true)
    }).map_err(lock)
}

/// One file that was only made smaller, not packed with others.
fn single(src: &Path, dir: &Path, cx: Cx) -> Result<()> {
    let all = src.metadata()?.len();
    let mut done = 0;
    let r = Count { r: BufReader::new(File::open(src)?), done: &mut done, all, cx };
    let r = BufReader::new(r);
    let mut d: Box<dyn Read> = match ext_of(src).as_str() {
        "gz" => Box::new(flate2::bufread::MultiGzDecoder::new(r)),
        "bz2" => Box::new(bzip2::bufread::MultiBzDecoder::new(r)),
        "xz" => Box::new(lzma_rust2::XzReader::new(r, true)),
        "lzma" => Box::new(lzma_rust2::LzmaReader::new_mem_limit(r, 1 << 20, None)?),
        "lz4" => Box::new(lz4_flex::frame::FrameDecoder::new(r)),
        _ => Box::new(ruzstd::decoding::StreamingDecoder::new(r).map_err(|e| anyhow!("{e}"))?),
    };
    // `a.svg.gz` holds `a.svg`; without a name inside, look at what it is
    let mut first = vec![0; 512];
    let n = read_full(&mut d, &mut first)?;
    first.truncate(n);
    let is_tar = first.get(257..262) == Some(b"ustar");
    let name = crate::stem(src);
    let p = dir.join(if is_tar { format!("{name}.tar") } else if ext_of(Path::new(&name)).is_empty() { crate::doc::sniff(&first).map_or(name.clone(), |e| format!("{name}.{e}")) } else { name });
    let mut o = BufWriter::new(File::create(&p)?);
    o.write_all(&first)?;
    std::io::copy(&mut d, &mut o).context("This file is damaged")?;
    drop(o);
    if is_tar {
        by_tar(&p, dir, "", cx)?;
        std::fs::remove_file(&p)?;
    }
    Ok(())
}

fn read_full(r: &mut dyn Read, b: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < b.len() { match r.read(&mut b[n..])? { 0 => break, k => n += k } }
    Ok(n)
}

fn by_tar(src: &Path, dir: &Path, password: &str, cx: Cx) -> Result<()> {
    let mut c = gyre_engines::tools::hidden_command(tar());
    c.arg("-xf").arg(src).arg("-C").arg(dir);
    if !password.is_empty() { c.arg("--passphrase").arg(password); }
    let said = run(c, cx)?;
    if let Some(e) = said {
        let l = e.to_lowercase();
        if l.contains("encrypt") || l.contains("passphrase") || l.contains("password") { return Err(anyhow!(Locked)); }
        bail!("This archive can not be opened");
    }
    Ok(())
}

fn by_seven(src: &Path, dir: &Path, password: &str, cx: Cx) -> Result<()> {
    let Some(exe) = seven() else { return Err(anyhow!(helper::Missing(Helper::SevenZip))) };
    let mut c = gyre_engines::tools::hidden_command(exe);
    // without a password it would wait for one
    c.args(["x", "-y", "-bd", "-bso0", "-bsp0"]).arg(format!("-p{}", if password.is_empty() { "-" } else { password })).arg(format!("-o{}", dir.display())).arg(src);
    if let Some(e) = run(c, cx)? {
        if e.to_lowercase().contains("password") { return Err(anyhow!(Locked)); }
        bail!("This archive can not be opened");
    }
    Ok(())
}

/// Run to the end, or stop when asked. Gives what it complained about if it failed.
fn run(mut c: std::process::Command, cx: Cx) -> Result<Option<String>> {
    let mut p = c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn()?;
    let mut err = p.stderr.take();
    let said = std::thread::spawn(move || { let mut b = Vec::new(); if let Some(e) = err.as_mut() { let _ = e.read_to_end(&mut b); } String::from_utf8_lossy(&b).into_owned() });
    let end = loop {
        if let Some(s) = p.try_wait()? { break s; }
        if cx.cancel.is_cancelled() { let _ = p.kill(); let _ = p.wait(); bail!("Cancelled"); }
        std::thread::sleep(std::time::Duration::from_millis(25));
    };
    let said = said.join().unwrap_or_default();
    Ok((!end.success()).then_some(said))
}

/// Unpack next to the archive. A folder that is alone inside is not put in another one.
pub fn extract(src: &Path, to: &To, password: &str, cx: Cx) -> Result<PathBuf> {
    std::fs::create_dir_all(&to.dir)?;
    let work = to.dir.join(format!(".gyre-{}-{:x}", std::process::id(), std::time::UNIX_EPOCH.elapsed()?.as_nanos()));
    std::fs::create_dir_all(&work)?;
    let done = (|| -> Result<PathBuf> {
        unpack(src, &work, password, cx)?;
        let mut inside: Vec<PathBuf> = std::fs::read_dir(&work)?.flatten().map(|e| e.path()).collect();
        // what a Mac leaves behind
        inside.retain(|p| !(p.ends_with("__MACOSX") && std::fs::remove_dir_all(p).is_ok() || p.ends_with(".DS_Store") && std::fs::remove_file(p).is_ok()));
        if inside.is_empty() { bail!("There is nothing in this archive"); }
        let one = if let [p] = &inside[..] { Some(p.clone()) } else { None };
        let (from, end) = match one {
            Some(p) if p.is_dir() => (p.clone(), free_dir(&to.dir, &p.file_name().unwrap_or_default().to_string_lossy())),
            Some(p) => (p.clone(), crate::free_name(&to.dir, &crate::stem(&p), &ext_of(&p))),
            None => (work.clone(), free_dir(&to.dir, &to.name())),
        };
        std::fs::rename(&from, &end)?;
        Ok(end)
    })();
    let _ = std::fs::remove_dir_all(&work);
    done
}

fn free_dir(dir: &Path, name: &str) -> PathBuf {
    crate::free_name(dir, name, "")
}

/// Names and sizes of what is inside, without unpacking.
pub fn list(src: &Path) -> Result<Vec<(String, u64)>> {
    match kind(src).as_str() {
        "zip" => {
            let mut z = zip::ZipArchive::new(BufReader::new(File::open(src)?)).map_err(|_| anyhow!("This archive is damaged"))?;
            (0..z.len()).map(|i| { let f = z.by_index_raw(i)?; Ok((name_of(f.name_raw(), &f.name().map(|n| n.into_owned()).unwrap_or_default()), f.size(), f.is_dir())) }).filter(|r: &Result<_>| !r.as_ref().is_ok_and(|r| r.2)).map(|r| r.map(|r| (r.0, r.1))).collect()
        }
        "7z" => Ok(sevenz_rust2::Archive::open(src).map_err(|e| anyhow!("{e}"))?.files.iter().filter(|f| !f.is_directory()).map(|f| (f.name().to_string(), f.size())).collect()),
        _ => {
            let o = gyre_engines::tools::hidden_command(tar()).arg("-tvf").arg(src).output()?;
            if !o.status.success() { bail!("This archive can not be read"); }
            // -rw-r--r--  0 name  group  123 Jan 01 12:00 path with spaces
            Ok(String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.starts_with('d')).filter_map(|l| {
                let mut rest = l;
                let mut size = 0;
                for i in 0..8 { rest = rest.trim_start(); let e = rest.find(char::is_whitespace)?; if i == 4 { size = rest[..e].parse().unwrap_or(0); } rest = &rest[e..]; }
                Some((rest.trim_start().to_string(), size))
            }).collect())
        }
    }
}

// ---------- writing ----------

/// Every file under these, with the name it gets inside. Folders that hold nothing are kept too.
fn gather(files: &[PathBuf], out: &mut Vec<(PathBuf, String, bool)>, cx: Cx) -> Result<()> {
    fn go(p: &Path, name: String, out: &mut Vec<(PathBuf, String, bool)>, cx: Cx, deep: u32) -> Result<()> {
        cx.go_on()?;
        let m = p.symlink_metadata()?;
        // a link could lead anywhere, even back here
        if m.file_type().is_symlink() || deep > 200 { return Ok(()); }
        if !m.is_dir() { out.push((p.into(), name, false)); return Ok(()); }
        let mut kids: Vec<_> = std::fs::read_dir(p)?.flatten().map(|e| e.path()).collect();
        kids.sort_by_key(|k| crate::natural(&k.to_string_lossy()));
        if kids.is_empty() { out.push((p.into(), name.clone(), true)); }
        for k in kids {
            let n = format!("{name}/{}", k.file_name().unwrap_or_default().to_string_lossy());
            go(&k, n, out, cx, deep + 1)?;
        }
        Ok(())
    }
    let mut used = std::collections::HashSet::new();
    for f in files {
        let own = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let (s, e) = (crate::stem(f), ext_of(f));
        let mut n = own.clone();
        let mut i = 1;
        while !used.insert(n.to_lowercase()) { n = if f.is_dir() || e.is_empty() { format!("{own} ({i})") } else { format!("{s} ({i}).{e}") }; i += 1; }
        go(f, n, out, cx, 0)?;
    }
    Ok(())
}

/// WinRAR on this PC. Nobody else may write RAR files.
pub fn winrar() -> Option<PathBuf> {
    static IT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    IT.get_or_init(|| ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(|k| std::env::var_os(k)).map(|r| PathBuf::from(r).join("WinRAR").join("Rar.exe")).find(|p| p.is_file())).clone()
}

fn rar_up(files: &[PathBuf], dst: &Path, password: &str, cx: Cx) -> Result<()> {
    let exe = winrar().ok_or_else(|| anyhow!("RAR files can only be made with WinRAR, which is not on this PC"))?;
    let mut c = gyre_engines::tools::hidden_command(exe);
    c.args(["a", "-r", "-ep1", "-idq", "-o+", "-y"]);
    if !password.is_empty() { c.arg(format!("-hp{password}")); }
    c.arg("--").arg(dst).args(files);
    if let Some(e) = run(c, cx)? { bail!("WinRAR could not do this: {}", e.lines().find(|l| !l.trim().is_empty()).unwrap_or_default()) }
    Ok(())
}

pub fn pack(files: &[PathBuf], dst: &Path, password: &str, cx: Cx) -> Result<()> {
    if ext_of(dst) == "rar" { return rar_up(files, dst, password, cx).inspect_err(|_| { let _ = std::fs::remove_file(dst); }); }
    let mut all = Vec::new();
    gather(files, &mut all, cx)?;
    let r = match kind(dst).as_str() {
        "zip" => zip_up(&all, dst, password, ext_of(dst) == "cbz", cx),
        "7z" => seven_up(&all, dst, password, cx),
        k => tar_up(files, dst, k, cx),
    };
    if r.is_err() { let _ = std::fs::remove_file(dst); }
    r
}

fn zip_up(all: &[(PathBuf, String, bool)], dst: &Path, password: &str, store: bool, cx: Cx) -> Result<()> {
    use zip::{write::SimpleFileOptions, AesMode, CompressionMethod, ZipWriter};
    let total: u64 = all.iter().filter_map(|f| f.0.metadata().ok()).map(|m| m.len()).sum();
    let mut done = 0;
    let mut z = ZipWriter::new(BufWriter::new(File::create(dst)?));
    for (p, name, folder) in all {
        cx.go_on()?;
        let m = p.metadata()?;
        // pictures, sound and films are small already
        let packed = store || matches!(kind_of(p), Kind::Video | Kind::Audio | Kind::Archive) || matches!(ext_of(p).as_str(), "jpg" | "jpeg" | "png" | "webp" | "avif" | "heic" | "gif" | "docx" | "xlsx" | "pptx" | "epub");
        let mut o = SimpleFileOptions::default().compression_method(if packed { CompressionMethod::Stored } else { CompressionMethod::Deflated }).large_file(m.len() > u32::MAX as u64 / 2);
        if let Some(t) = m.modified().ok().and_then(|t| dos(t)) { o = o.last_modified_time(t); }
        if *folder { z.add_directory(name.as_str(), o)?; continue; }
        if password.is_empty() { z.start_file(name.as_str(), o)?; } else { z.start_file(name.as_str(), o.with_aes_encryption(AesMode::Aes256, password))?; }
        let f = File::open(p).with_context(|| format!("{name} can not be read"))?;
        std::io::copy(&mut Count { r: f, done: &mut done, all: total, cx }, &mut z)?;
    }
    z.finish()?.flush()?;
    Ok(())
}

fn dos(t: std::time::SystemTime) -> Option<zip::DateTime> {
    let s = t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    let (y, m, d) = crate::exif::date(s / 86400);
    zip::DateTime::from_date_and_time(u16::try_from(y).ok()?, m as u8, d as u8, (s / 3600 % 24) as u8, (s / 60 % 60) as u8, (s % 60) as u8).ok()
}

fn seven_up(all: &[(PathBuf, String, bool)], dst: &Path, password: &str, cx: Cx) -> Result<()> {
    use sevenz_rust2::{encoder_options::{AesEncoderOptions, Lzma2Options}, ArchiveEntry, ArchiveWriter, Password};
    let total: u64 = all.iter().filter_map(|f| f.0.metadata().ok()).map(|m| m.len()).sum();
    let mut done = 0;
    let mut z = ArchiveWriter::create(dst).map_err(|e| anyhow!("{e}"))?;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get() as u32);
    let lzma = Lzma2Options::from_level_mt(6, threads, 1 << 26);
    if password.is_empty() { z.set_content_methods(vec![lzma.into()]); } else { z.set_content_methods(vec![AesEncoderOptions::new(Password::from(password)).into(), lzma.into()]); z.set_encrypt_header(true); }
    for (p, name, folder) in all {
        cx.go_on()?;
        let e = ArchiveEntry::from_path(p, name.clone());
        if *folder { z.push_archive_entry::<&[u8]>(e, None).map_err(|e| anyhow!("{e}"))?; continue; }
        let f = BufReader::new(File::open(p).with_context(|| format!("{name} can not be read"))?);
        z.push_archive_entry(e, Some(Count { r: f, done: &mut done, all: total, cx })).map_err(|e| anyhow!("{e}"))?;
    }
    z.finish()?;
    Ok(())
}

fn tar_up(files: &[PathBuf], dst: &Path, kind: &str, cx: Cx) -> Result<()> {
    let mut c = gyre_engines::tools::hidden_command(tar());
    c.args(match kind { "tar.gz" => &["-czf"][..], "tar.xz" => &["-cJf"], "tar.bz2" => &["-cjf"], "tar.zst" => &["--zstd", "-cf"], "iso" => &["--format", "iso9660", "-cf"], "tar" => &["-cf"], k => bail!("Gyre can not write {k}") }).arg(dst);
    for f in files {
        // names, not whole paths
        c.arg("-C").arg(f.parent().unwrap_or(Path::new("."))).arg(Path::new(".").join(f.file_name().unwrap_or_default()));
    }
    if let Some(e) = run(c, cx)? { bail!("The archive could not be written: {}", e.lines().next().unwrap_or_default()); }
    Ok(())
}

/// From one kind of archive to another.
pub fn convert(src: &Path, target: &str, to: &To, password: &str, cx: Cx) -> Result<PathBuf> {
    let t = Temp::new()?;
    let half = |a: f32, b: f32| move |f: f32| (cx.say)(a + f * (b - a));
    unpack(src, &t.0, password, Cx { say: &half(0.0, 0.5), cancel: cx.cancel })?;
    let mut inside: Vec<PathBuf> = std::fs::read_dir(&t.0)?.flatten().map(|e| e.path()).collect();
    inside.sort();
    let dst = to.file(target);
    pack(&inside, &dst, "", Cx { say: &half(0.5, 1.0), cancel: cx.cancel })?;
    Ok(dst)
}

/// The pictures of a comic or of an archive of pictures, in reading order, unpacked into a folder.
pub fn pictures(src: &Path, dir: &Path, password: &str, cx: Cx) -> Result<Vec<PathBuf>> {
    unpack(src, dir, password, cx)?;
    let mut all = Vec::new();
    gather(&[dir.to_path_buf()], &mut all, cx)?;
    let mut p: Vec<PathBuf> = all.into_iter().filter(|f| !f.2 && matches!(kind_of(&f.0), Kind::Image | Kind::Gif) && !f.1.contains("__MACOSX")).map(|f| f.0).collect();
    p.sort_by_key(|p| crate::natural(&p.to_string_lossy()));
    if p.is_empty() { bail!("There are no pictures in this file"); }
    Ok(p)
}

/// Cut a large file into parts that fit somewhere: `film.mp4.001`, `film.mp4.002`.
pub fn cut(src: &Path, size: u64, to: &To, cx: Cx) -> Result<PathBuf> {
    let all = src.metadata()?.len();
    if all <= size { bail!("This file is already smaller than that"); }
    if all / size > 998 { bail!("That would make too many parts"); }
    let dir = to.folder("parts")?;
    let name = src.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut f = File::open(src)?;
    let mut done = 0;
    for i in 1.. {
        if f.stream_position()? >= all { break; }
        let mut o = File::create(dir.join(format!("{name}.{i:03}")))?;
        std::io::copy(&mut Count { r: (&mut f).take(size), done: &mut done, all, cx }, &mut o)?;
    }
    Ok(dir)
}

/// Put parts together again. Any one of them will do.
pub fn glue(part: &Path, to: &To, cx: Cx) -> Result<PathBuf> {
    let base = part.with_extension("");
    let parts: Vec<PathBuf> = (1..1000).map(|i| PathBuf::from(format!("{}.{i:03}", base.display()))).take_while(|p| p.is_file()).collect();
    if parts.is_empty() { bail!("The first part, ending in .001, is not here"); }
    let all: u64 = parts.iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum();
    room(&to.dir, all)?;
    let dst = crate::free_name(&to.dir, &crate::stem(&base), &ext_of(&base));
    let mut o = File::create(&dst)?;
    let mut done = 0;
    for p in parts { std::io::copy(&mut Count { r: File::open(p)?, done: &mut done, all, cx }, &mut o)?; }
    Ok(dst)
}

/// Whether a zip or 7z asks for a password.
pub fn is_locked(src: &Path) -> bool {
    match kind(src).as_str() {
        "zip" => File::open(src).ok().and_then(|f| zip::ZipArchive::new(BufReader::new(f)).ok()).is_some_and(|mut z| (0..z.len()).any(|i| z.by_index_raw(i).is_ok_and(|f| f.encrypted()))),
        "7z" => matches!(sevenz_rust2::Archive::open(src), Err(sevenz_rust2::Error::PasswordRequired | sevenz_rust2::Error::MaybeBadPassword(_))),
        _ => false,
    }
}

/// The bytes of a file from `from` on, for formats that hide an archive behind something else.
pub fn tail(src: &Path, from: u64) -> Result<Vec<u8>> {
    let mut f = File::open(src)?;
    f.seek(SeekFrom::Start(from))?;
    let mut b = Vec::new();
    f.read_to_end(&mut b)?;
    Ok(b)
}

/// Whether a path stays below where it starts.
pub fn is_inside(p: &Path) -> bool {
    p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(t: &Temp) -> PathBuf {
        let d = t.0.join("stuff");
        std::fs::create_dir_all(d.join("sub/empty")).unwrap();
        std::fs::write(d.join("é ü.txt"), "words ".repeat(400)).unwrap();
        std::fs::write(d.join("sub/b.bin"), vec![7u8; 5000]).unwrap();
        d
    }

    #[test]
    fn every_archive_goes_round() {
        let t = Temp::new().unwrap();
        let d = tree(&t);
        for (i, k) in ["zip", "7z", "tar.gz", "tar.xz", "tar.zst", "tar.bz2", "tar", "iso"].iter().enumerate() {
            let p = t.0.join(format!("a{i}.{k}"));
            pack(&[d.clone()], &p, "", crate::tests::cx()).unwrap_or_else(|e| panic!("{k}: {e:#}"));
            let out = t.0.join(format!("out{i}"));
            std::fs::create_dir(&out).unwrap();
            let r = extract(&p, &To::new(&out, &p, ""), "", crate::tests::cx()).unwrap_or_else(|e| panic!("{k}: {e:#}"));
            assert!(r.ends_with("stuff"), "{k}: {}", r.display());
            assert_eq!(std::fs::read(r.join("é ü.txt")).unwrap_or_else(|e| panic!("{k}: {e}")).len(), 2400, "{k}");
            assert_eq!(std::fs::read(r.join("sub/b.bin")).unwrap().len(), 5000, "{k}");
            if !k.contains("iso") { assert!(r.join("sub/empty").is_dir(), "{k}"); }
            assert!(list(&p).unwrap().iter().any(|f| f.0.ends_with("sub/b.bin") && f.1 == 5000), "{k}: {:?}", list(&p));
        }
    }

    #[test]
    fn a_password_is_asked_for_and_works() {
        let t = Temp::new().unwrap();
        let d = tree(&t);
        for k in ["zip", "7z"] {
            let p = t.0.join(format!("p.{k}"));
            pack(&[d.clone()], &p, "sésame", crate::tests::cx()).unwrap();
            assert!(is_locked(&p), "{k}");
            let to = To::new(&t.0.join(k), &p, "");
            assert!(extract(&p, &to, "", crate::tests::cx()).unwrap_err().is::<Locked>(), "{k}");
            assert!(extract(&p, &to, "wrong", crate::tests::cx()).unwrap_err().is::<Locked>(), "{k}");
            assert!(extract(&p, &to, "sésame", crate::tests::cx()).unwrap().join("sub/b.bin").is_file(), "{k}");
        }
    }

    #[test]
    fn nothing_leaves_the_folder() {
        let d = Path::new("C:/x");
        assert_eq!(place(d, "../a"), None);
        assert_eq!(place(d, "/etc/a"), Some(d.join("etc").join("a")));
        assert_eq!(place(d, "C:\\a"), Some(d.join("C_").join("a")));
        assert_eq!(place(d, "a/con.txt"), Some(d.join("a").join("_con.txt")));
    }

    #[test]
    fn parts_and_single_files() {
        let t = Temp::new().unwrap();
        let f = t.0.join("big.dat");
        std::fs::write(&f, (0..25_000u32).map(|i| i as u8).collect::<Vec<_>>()).unwrap();
        let d = cut(&f, 10_000, &To::new(&t.0, &f, ""), crate::tests::cx()).unwrap();
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 3);
        let g = glue(&d.join("big.dat.002"), &To::new(&d, &f, ""), crate::tests::cx()).unwrap();
        assert_eq!(std::fs::read(g).unwrap(), std::fs::read(&f).unwrap());
        let z = t.0.join("note.txt.gz");
        let mut e = flate2::write::GzEncoder::new(File::create(&z).unwrap(), Default::default());
        e.write_all(b"hello").unwrap();
        e.finish().unwrap();
        let r = extract(&z, &To::new(&t.0, &z, ""), "", crate::tests::cx()).unwrap();
        assert_eq!((r.file_name().unwrap().to_str().unwrap(), std::fs::read(&r).unwrap()), ("note.txt", b"hello".to_vec()));
    }
}
