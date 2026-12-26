//! What each wheel offers for the files being dragged, and doing it.

use crate::shell;
use anyhow::{anyhow, Context, Result};
use gyre_engines::quick::{self, Quick};
use gyre_engines::{engine_for, is_runnable, pdf};
use gyre_formats::{by_path, common_targets, CancelToken, Category, Job as Plan, Options, Progress};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const KINDS: [&str; 3] = ["Convert", "Tools", "Actions"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Convert(&'static str),
    Quick(Quick),
    ReadText,
    CopyPath,
    CopyFile,
    CopyTo,
    MoveTo,
    Zip,
    Terminal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Slice {
    pub label: String,
    /// Second line in the middle while this slice is picked.
    pub says: String,
    pub action: Action,
}

const IMAGES: &[&str] = &["jpg", "png", "webp", "avif", "pdf", "gif", "ico", "tiff", "bmp"];
const VIDEOS: &[&str] = &["mp4", "webm", "gif", "mp3", "mov", "mkv", "wav", "avi", "m4a"];
const SOUNDS: &[&str] = &["mp3", "wav", "flac", "m4a", "ogg", "opus", "aac", "aiff"];

fn show(ext: &str) -> String {
    if ext == "webp" { "WebP".into() } else { ext.to_uppercase() }
}

pub fn slices(kind: usize, files: &[PathBuf]) -> Vec<Slice> {
    let quick = |label: &str, says: &str, action| Slice { label: label.into(), says: says.into(), action };
    match kind {
        0 => {
            let Some(sources) = files.iter().map(|f| by_path(f).filter(|s| s.can_read && f.is_file())).collect::<Option<Vec<_>>>() else {
                return vec![];
            };
            let to = common_targets(&sources);
            let order = match sources.first().map(|s| s.category) {
                Some(Category::Image) => IMAGES,
                Some(Category::Video) => VIDEOS,
                Some(Category::Audio) => SOUNDS,
                _ => &["png", "jpg"],
            };
            order
                .iter()
                .filter_map(|e| to.iter().find(|t| t.ext == *e))
                .filter(|t| sources.iter().all(|s| is_runnable(s, t)))
                .take(8)
                .map(|t| Slice { label: show(t.ext), says: format!("to {}", show(t.ext)), action: Action::Convert(t.ext) })
                .collect()
        }
        1 => {
            let offered = if files.iter().all(|f| f.is_file()) { quick::offered(files) } else { vec![] };
            let mut out: Vec<Slice> = offered
                .into_iter()
                .filter(|q| *q != Quick::OnePdf || files.len() > 1)
                .map(|q| Slice { label: q.label().into(), says: q.label().to_lowercase().replace(" mb", " MB").replace("pdf", "PDF"), action: Action::Quick(q) })
                .collect();
            if !files.is_empty() && files.iter().all(|f| by_path(f).is_some_and(|s| s.category == Category::Image && s.ext != "gif")) && shell::can_read_text() {
                out.push(quick("Read text", "copy its text", Action::ReadText));
            }
            out
        }
        _ if files.is_empty() => vec![],
        _ => vec![
            quick("Copy path", "copy path", Action::CopyPath),
            quick("Copy", "to clipboard", Action::CopyFile),
            quick("Copy to", "pick a folder", Action::CopyTo),
            quick("Move to", "pick a folder", Action::MoveTo),
            quick("Zip", "into one zip", Action::Zip),
            quick("Terminal", "open here", Action::Terminal),
        ],
    }
}

/// "holiday" for one file, "12 files" for more.
pub fn title(files: &[PathBuf]) -> String {
    match files {
        [one] => one.file_stem().unwrap_or(one.as_os_str()).to_string_lossy().into_owned(),
        many => format!("{} files", many.len()),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finished {
    pub title: String,
    pub note: String,
    /// Shown in its folder when asked.
    pub file: Option<PathBuf>,
}

#[derive(Debug, Default)]
pub struct State {
    pub fraction: f32,
    pub end: Option<std::result::Result<Finished, String>>,
}

/// Work that runs in the background.
pub struct Job {
    pub title: String,
    pub says: String,
    pub state: Mutex<State>,
    pub cancel: CancelToken,
}

impl Job {
    pub fn look<T>(&self, f: impl FnOnce(&State) -> T) -> T {
        f(&self.state.lock().unwrap_or_else(|e| e.into_inner()))
    }
    fn change(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

pub fn start(slice: &Slice, files: Vec<PathBuf>) -> Arc<Job> {
    let job = Arc::new(Job { title: title(&files), says: slice.says.clone(), state: Default::default(), cancel: CancelToken::new() });
    let (mine, action) = (job.clone(), slice.action);
    std::thread::spawn(move || {
        let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(action, &files, &mine)))
            .unwrap_or_else(|_| Err(anyhow!("Something went wrong inside Gyre")));
        mine.change(|s| {
            s.fraction = 1.0;
            s.end = Some(end.map_err(|e| plain(&e)));
        });
    });
    job
}

/// The shortest true thing to say about an error.
fn plain(e: &anyhow::Error) -> String {
    let full = format!("{e:#}");
    let text = if full.contains("No space left") || full.contains("os error 112") {
        "The disk is full".to_string()
    } else if full.contains("os error 32") {
        "Another app is using this file".to_string()
    } else {
        e.to_string()
    };
    let mut c = text.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or(text)
}

pub fn size(bytes: u64) -> String {
    match bytes {
        0..=999 => format!("{bytes} B"),
        1_000..=999_499 => format!("{:.0} KB", bytes as f64 / 1e3),
        999_500..=999_499_999 => format!("{:.1} MB", bytes as f64 / 1e6),
        _ => format!("{:.2} GB", bytes as f64 / 1e9),
    }
}

/// Can this app put a file in this folder without admin rights?
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".gyre-{}-{:x}", std::process::id(), std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.subsec_nanos())));
    let ok = std::fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Where results are made. A protected folder gets a stand-in, and Windows asks for admin rights at the end.
struct Place {
    dir: PathBuf,
    real: Option<PathBuf>,
}

impl Place {
    fn beside(file: &Path) -> Result<Place> {
        let dir = file.parent().context("this file has no folder")?.to_path_buf();
        if writable(&dir) {
            return Ok(Place { dir, real: None });
        }
        let stand_in = std::env::temp_dir().join(format!("gyre-out-{}-{:x}", std::process::id(), std::time::UNIX_EPOCH.elapsed()?.as_nanos()));
        std::fs::create_dir_all(&stand_in)?;
        Ok(Place { dir: stand_in, real: Some(dir) })
    }

    fn deliver(&self, made: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
        let Some(real) = &self.real else { return Ok(made) };
        let sent = shell::transfer(&made, real, true, true);
        let _ = std::fs::remove_dir_all(&self.dir);
        if sent? {
            Ok(made.iter().filter_map(|m| m.file_name().map(|n| real.join(n))).collect())
        } else {
            Err(anyhow!("Not saved: this folder needs admin rights"))
        }
    }
}

fn run(action: Action, files: &[PathBuf], job: &Job) -> Result<Finished> {
    let first = files.first().context("no files")?;
    match action {
        Action::CopyTo | Action::MoveTo => {
            let done = match shell::pick_folder(if action == Action::MoveTo { "Move here" } else { "Copy here" })? {
                Some(to) => shell::transfer(files, &to, action == Action::MoveTo, false)?,
                None => false,
            };
            return Ok(Finished { title: if done { "Done" } else { "Cancelled" }.into(), note: String::new(), file: None });
        }
        Action::Terminal => {
            shell::terminal(if first.is_dir() { first } else { first.parent().unwrap_or(first) })?;
            return Ok(Finished { title: "Opened".into(), note: String::new(), file: None });
        }
        Action::ReadText => {
            let mut all = Vec::new();
            for (i, f) in files.iter().enumerate() {
                all.push(shell::read_text(f)?);
                job.change(|s| s.fraction = (i + 1) as f32 / files.len() as f32);
            }
            let text = all.join("\r\n\r\n").trim().to_string();
            if text.is_empty() {
                return Err(anyhow!("No text found in this picture"));
            }
            let words = text.split_whitespace().count();
            shell::copy_text(&text)?;
            return Ok(Finished { title: "Copied".into(), note: format!("{words} word{}", if words == 1 { "" } else { "s" }), file: None });
        }
        _ => {}
    }

    let place = Place::beside(first)?;
    let total = files.len() as f32;
    let (mut made, mut failed) = (Vec::new(), Vec::new());
    let whole = matches!(action, Action::Zip) || (action == Action::Quick(Quick::OnePdf) && files.len() > 1);
    if whole {
        let mut sink = |p: Progress| {
            if let Progress::Running { fraction, .. } = p {
                job.change(|s| s.fraction = fraction);
            }
        };
        let folder = first.parent().and_then(|p| p.file_name()).map_or("Files".into(), |n| n.to_string_lossy().into_owned());
        let stem = if files.len() == 1 { title(files) } else { folder };
        let dst = quick::free_name(&place.dir, &stem, if action == Action::Zip { "zip" } else { "pdf" });
        let r = if action == Action::Zip { zip_all(files, &dst, &mut sink, &job.cancel) } else { pdf::write(files, &dst, &mut sink, &job.cancel) };
        if let Err(e) = r {
            let _ = std::fs::remove_file(&dst);
            return Err(e);
        }
        made.push(dst);
    } else {
        for (i, f) in files.iter().enumerate() {
            if job.cancel.is_cancelled() {
                break;
            }
            let mut sink = |p: Progress| {
                if let Progress::Running { fraction, .. } = p {
                    job.change(|s| s.fraction = (i as f32 + fraction.clamp(0.0, 1.0)) / total);
                }
            };
            let r = match action {
                Action::Convert(ext) => Plan::plan(f, ext, Options { output_dir: Some(place.dir.clone()), ..Default::default() })
                    .map_err(anyhow::Error::from)
                    .and_then(|p| engine_for(&p).convert(&p, &mut sink, &job.cancel).map(|o| o.out)),
                Action::Quick(q) => quick::run(q, f, &place.dir, &mut sink, &job.cancel),
                _ => unreachable!("handled above"),
            };
            match r {
                Ok(p) => made.push(p),
                Err(e) => failed.push(e),
            }
            job.change(|s| s.fraction = (i + 1) as f32 / total);
        }
    }
    if job.cancel.is_cancelled() {
        for m in &made {
            let _ = std::fs::remove_file(m);
        }
        return Err(anyhow!("Cancelled"));
    }
    if made.is_empty() {
        return Err(failed.into_iter().next().unwrap_or_else(|| anyhow!("Nothing was made")));
    }
    let count = made.len();
    let bytes: u64 = made.iter().filter_map(|m| m.metadata().ok()).map(|m| m.len()).sum();
    let made = place.deliver(made)?;
    let note = match (&made[..], failed.len()) {
        ([one], 0) => format!("{}, {}", one.extension().map_or("File".into(), |e| show(&e.to_string_lossy())), size(bytes)),
        (_, 0) => format!("{count} files, {}", size(bytes)),
        (_, n) => format!("{count} done, {n} did not work"),
    };
    Ok(Finished { title: "Done".into(), note, file: made.into_iter().next() })
}

fn zip_all(files: &[PathBuf], dst: &Path, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<()> {
    use std::io::{Read, Write};
    let mut list = Vec::new();
    fn walk(p: &Path, name: String, out: &mut Vec<(PathBuf, String, u64)>) -> Result<()> {
        let m = std::fs::symlink_metadata(p)?;
        if m.is_dir() {
            out.push((p.to_path_buf(), format!("{name}/"), 0));
            for d in std::fs::read_dir(p)? {
                let d = d?;
                walk(&d.path(), format!("{name}/{}", d.file_name().to_string_lossy()), out)?;
            }
        } else if m.is_file() {
            out.push((p.to_path_buf(), name, m.len()));
        }
        Ok(())
    }
    for f in files {
        walk(f, f.file_name().context("no name")?.to_string_lossy().into_owned(), &mut list)?;
    }
    let total = list.iter().map(|l| l.2).sum::<u64>().max(1);
    let mut z = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(dst)?));
    let (mut done, mut buf) = (0u64, vec![0u8; 1 << 18]);
    for (path, name, len) in list {
        let o = zip::write::SimpleFileOptions::default().large_file(len > 0xF000_0000);
        if name.ends_with('/') {
            z.add_directory(name, o)?;
            continue;
        }
        z.start_file(name, o)?;
        let mut f = std::fs::File::open(&path).with_context(|| format!("could not open {}", path.display()))?;
        loop {
            if cancel.is_cancelled() {
                return Err(anyhow!("cancelled"));
            }
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            z.write_all(&buf[..n])?;
            done += n as u64;
            sink(Progress::Running { fraction: (done as f64 / total as f64).min(1.0) as f32, rate: None, eta: None });
        }
    }
    z.finish()?.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gyre-jobs-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn wait(j: &Job) -> std::result::Result<Finished, String> {
        for _ in 0..1500 {
            if let Some(e) = j.look(|s| s.end.clone()) {
                return e;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("never ended")
    }
    fn named(kind: usize, files: &[PathBuf], label: &str) -> Slice {
        slices(kind, files).into_iter().find(|s| s.label == label).unwrap_or_else(|| panic!("no {label}"))
    }

    #[test]
    fn wheels_only_show_what_fits() {
        let d = dir("fit");
        let (img, txt) = (d.join("a.png"), d.join("b.txt"));
        image::RgbImage::new(8, 8).save(&img).unwrap();
        std::fs::write(&txt, "hi").unwrap();
        let labels = |k, f: &[PathBuf]| slices(k, f).into_iter().map(|s| s.label).collect::<Vec<_>>();
        let one = [img.clone()];
        assert_eq!(labels(0, &one)[..2], ["JPG", "WebP"]);
        assert!(!labels(0, &one).contains(&"PNG".to_string()));
        assert!(!labels(1, &one).contains(&"One PDF".to_string()), "one picture to PDF is on the Convert wheel");
        assert!(labels(0, &[img, txt.clone()]).is_empty());
        assert!(labels(1, &[txt.clone()]).is_empty());
        assert_eq!(labels(2, &[txt]).len(), 6);
        assert!(labels(2, &[]).is_empty());
        for k in 0..3 {
            assert!(labels(k, &one).len() <= gyre_skin::MAX_SLICES);
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn converting_a_group_keeps_going_when_one_file_is_broken() {
        let d = dir("group");
        let files: Vec<PathBuf> = (0..3).map(|i| d.join(format!("{i}.png"))).collect();
        image::RgbImage::new(20, 10).save(&files[0]).unwrap();
        std::fs::write(&files[1], "this is not a picture").unwrap();
        image::RgbImage::new(20, 10).save(&files[2]).unwrap();
        let end = wait(&start(&named(0, &files, "JPG"), files.clone())).unwrap();
        assert_eq!(end.note, "2 done, 1 did not work");
        assert!(d.join("0.jpg").exists() && d.join("2.jpg").exists() && !d.join("1.jpg").exists());
        let bad = wait(&start(&named(0, &files, "JPG"), vec![files[1].clone()])).unwrap_err();
        assert!(!bad.is_empty() && bad.chars().next().unwrap().is_uppercase());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn zip_keeps_folders_and_letters_from_any_language() {
        let d = dir("zip");
        let inner = d.join("pack").join("été");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::write(inner.join("a.txt"), "hello").unwrap();
        std::fs::write(d.join("b.txt"), "b".repeat(9000)).unwrap();
        let files = vec![d.join("pack"), d.join("b.txt")];
        let end = wait(&start(&named(2, &files, "Zip"), files)).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(end.file.unwrap()).unwrap()).unwrap();
        let names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().to_string()).collect();
        assert!(names.contains(&"pack/été/a.txt".to_string()) && names.contains(&"b.txt".to_string()), "{names:?}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn many_pictures_make_one_pdf() {
        let d = dir("pdf");
        let files: Vec<PathBuf> = (0..3).map(|i| d.join(format!("{i}.png"))).collect();
        files.iter().for_each(|f| image::RgbImage::new(20, 30).save(f).unwrap());
        let end = wait(&start(&named(1, &files, "One PDF"), files)).unwrap();
        let b = std::fs::read(end.file.unwrap()).unwrap();
        assert!(String::from_utf8_lossy(&b).contains("/Count 3"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn sizes_read_naturally() {
        assert_eq!([size(512), size(48_300), size(999_600), size(3_400_000)], ["512 B", "48 KB", "1.0 MB", "3.4 MB"]);
    }
}
