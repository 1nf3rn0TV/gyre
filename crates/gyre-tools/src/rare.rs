//! Rare formats: 3D models, maps, drawings, old office files, game archives and a few hundred more.
//!
//! The work is done by the command line of Filee (MIT), which Gyre fetches when it is first needed.
//! What it can do is written in `rare/rare.txt`, so the wheel can offer it before it is there.

use crate::helper::{self, Helper, Missing};
use crate::kind::Kind;
use crate::{Cx, Temp, To};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::LazyLock;

pub struct Format {
    pub family: &'static str,
    pub id: &'static str,
    exts: Vec<&'static str>,
    writes: bool,
    /// What it can become, and the programs that needs besides Filee.
    to: Vec<(&'static str, &'static str)>,
}

static TABLE: LazyLock<Vec<Format>> = LazyLock::new(|| {
    include_str!("../rare/rare.txt").lines().filter_map(|l| {
        let mut p = l.split('|');
        Some(Format { family: p.next()?, id: p.next()?, exts: p.next()?.split(' ').collect(), writes: p.next()? == "w", to: p.next()?.split_whitespace().map(|t| t.split_once(':').unwrap_or((t, ""))).collect() })
    }).collect()
});

pub fn all() -> &'static [Format] {
    &TABLE
}

/// The format behind an extension. `tar.gz` counts as one.
pub fn of(ext: &str) -> Option<&'static Format> {
    TABLE.iter().find(|f| f.exts.contains(&ext) || f.id == ext)
}

pub fn kind(ext: &str) -> Kind {
    match of(ext).map(|f| f.family) {
        Some("image" | "vector") => Kind::Image,
        Some("pdf") => Kind::Pdf,
        Some("document" | "hwp" | "text" | "ebook") => Kind::Doc,
        Some("spreadsheet") => Kind::Sheet,
        Some("presentation") => Kind::Slides,
        Some("data") => Kind::Data,
        Some("video") => Kind::Video,
        Some("audio") => Kind::Audio,
        Some("archive") => Kind::Archive,
        Some("cad") => Kind::Cad,
        Some("font") => Kind::Font,
        Some("subtitle") => Kind::Subs,
        Some("model3d") => Kind::Model,
        Some("geo") => Kind::Map,
        _ => Kind::Other,
    }
}

/// The name Gyre uses for a format of the table, and the other way round.
const NAMES: &[(&str, &str)] = &[("tgz", "tar.gz"), ("txz", "tar.xz"), ("tbz2", "tar.bz2"), ("tzst", "tar.zst"), ("ppm", "pnm"), ("gerber", "gbr"), ("dbk", "docbook"), ("fcp7xml", "xml")];
fn ours(id: &'static str) -> &'static str {
    NAMES.iter().find(|n| n.0 == id).map_or(id, |n| n.1)
}
fn theirs(ext: &str) -> &str {
    NAMES.iter().find(|n| n.1 == ext && ext != "xml").map_or(ext, |n| n.0)
}

/// What a file with this extension can become. Those that need yet another program come last.
pub fn targets(ext: &str) -> Vec<&'static str> {
    let Some(f) = of(ext) else { return Vec::new() };
    let (near, far): (Vec<&(&str, &str)>, Vec<&(&str, &str)>) = f.to.iter().partition(|t| needs(t.1).into_iter().all(helper::is_ready));
    near.into_iter().chain(far).map(|t| ours(t.0)).collect()
}

pub fn can(ext: &str, target: &str) -> bool {
    of(ext).is_some_and(|f| f.to.iter().any(|t| t.0 == theirs(target)))
}

/// Whether it can do so without fetching yet another program.
pub fn ready(ext: &str, target: &str) -> bool {
    of(ext).is_some_and(|f| f.to.iter().any(|t| t.0 == theirs(target) && needs(t.1).into_iter().all(helper::is_ready)))
}

/// Whether the module can write this at all.
pub fn writes(target: &str) -> bool {
    of(theirs(target)).is_some_and(|f| f.writes)
}

fn needs(engines: &str) -> Vec<Helper> {
    engines.split(',').filter_map(|e| Some(match e.trim() { "libreoffice" => Helper::Office, "calibre" => Helper::Calibre, "ghostscript" => Helper::Ghostscript, "tesseract" => Helper::Tesseract, "pandoc" => Helper::Pandoc, "ffmpeg" => Helper::Ffmpeg, _ => return None })).collect()
}

/// The everyday format a rare file goes through before Gyre's own tools work on it.
pub fn plain(ext: &str) -> Option<&'static str> {
    let f = of(ext)?;
    let want: &[&str] = match f.family {
        "image" | "vector" => &["png"],
        "document" | "hwp" | "text" => &["docx", "html", "pdf"],
        "ebook" => &["epub", "pdf"],
        "spreadsheet" => &["xlsx"],
        "presentation" => &["pptx", "pdf"],
        "data" => &["json", "csv"],
        "video" => &["mp4"],
        "audio" => &["wav", "flac"],
        "archive" => &["zip"],
        "font" => &["ttf", "otf"],
        "subtitle" => &["srt"],
        _ => return None,
    };
    want.iter().copied().find(|t| f.id != *t && f.to.iter().any(|o| o.0 == *t))
}

/// Run the command line of the module. Gives what it says at the end.
fn run(args: &[&std::ffi::OsStr], password: &str, cx: Cx) -> Result<Value> {
    let exe = helper::need(Helper::Rare)?;
    let mut path = vec![helper::folder(Helper::Ffmpeg), helper::folder(Helper::Pandoc)];
    path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let mut c = gyre_engines::tools::hidden_command(exe);
    c.args(args).arg("--json").env("PATH", std::env::join_paths(path)?);
    if !password.is_empty() { c.args(["--password", "-"]); }
    let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    if let Some(mut i) = p.stdin.take() { let _ = i.write_all(password.as_bytes()); }
    let mut out = p.stdout.take().context("no output")?;
    let last = std::thread::spawn(move || { let mut b = Vec::new(); let _ = out.read_to_end(&mut b); b });
    let err = p.stderr.take().context("no output")?;
    // progress comes line by line; reading it in another thread lets a cancel through at once
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || for l in BufReader::new(err).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    loop {
        if cx.cancel.is_cancelled() { let _ = p.kill(); let _ = p.wait(); bail!("Cancelled"); }
        match rx.recv_timeout(std::time::Duration::from_millis(40)) {
            Ok(l) => if let Some(f) = serde_json::from_str::<Value>(&l).ok().and_then(|v| v["fraction"].as_f64()) { (cx.say)(f as f32); },
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => break,
        }
    }
    let _ = p.wait();
    let b = last.join().unwrap_or_default();
    serde_json::from_slice(&b).map_err(|_| anyhow!("The module for rare formats did not answer"))
}

pub fn convert(src: &Path, target: &str, to: &To, password: &str, cx: Cx) -> Result<Vec<PathBuf>> {
    let ext = full_ext(src);
    let id = theirs(target);
    if let Some(t) = of(&ext).and_then(|f| f.to.iter().find(|t| t.0 == id)) {
        helper::need(Helper::Rare)?;
        for h in needs(t.1) { helper::need(h)?; }
        if matches!(of(&ext).map(|f| f.family), Some("video" | "audio")) { helper::need(Helper::Ffmpeg)?; }
    }
    ask(src, &["--to".as_ref(), id.as_ref()], to, password, cx)
}

/// Anything else the module can do, by the name it has there: `rare live-photo-iphone`.
pub fn preset(src: &Path, id: &str, to: &To, password: &str, cx: Cx) -> Result<Vec<PathBuf>> {
    helper::need(Helper::Rare)?;
    ask(src, &["--preset".as_ref(), id.as_ref()], to, password, cx)
}

/// Unpack an archive only the module knows.
pub fn extract(src: &Path, to: &To, password: &str, cx: Cx) -> Result<Vec<PathBuf>> {
    ask(src, &["--preset".as_ref(), "extract".as_ref()], to, password, cx)
}

fn full_ext(p: &Path) -> String {
    let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    // the longest that fits: `tar.gz` before `gz`
    n.match_indices('.').map(|(i, _)| n[i + 1..].to_string()).find(|e| of(e).is_some()).unwrap_or_else(|| crate::kind::ext_of(p))
}

fn ask(src: &Path, how: &[&std::ffi::OsStr], to: &To, password: &str, cx: Cx) -> Result<Vec<PathBuf>> {
    let t = Temp::new()?;
    let mut a: Vec<&std::ffi::OsStr> = vec!["convert".as_ref(), src.as_os_str()];
    a.extend(how);
    a.extend(["-o".as_ref(), t.0.as_os_str()]);
    let v = run(&a, password, cx)?;
    let f = &v["files"][0];
    if f["state"] != "done" {
        if let Some(h) = f["needsEngines"].as_array().into_iter().flatten().filter_map(|e| e.as_str()).flat_map(needs).find(|h| !helper::is_ready(*h)) {
            return Err(anyhow!(Missing(h)));
        }
        let key = f["errorKey"].as_str().unwrap_or_default();
        if key.contains("password") { return Err(anyhow!(crate::pdf::Locked)); }
        bail!("{}", f["error"].as_str().or(v["error"].as_str()).unwrap_or("This file can not be converted"));
    }
    let made: Vec<PathBuf> = std::fs::read_dir(&t.0)?.flatten().map(|e| e.path()).collect();
    match &made[..] {
        [] => bail!("Nothing came out of this file"),
        [one] => {
            let dst = if one.is_dir() { crate::free_name(&to.dir, &to.name(), "") } else { to.file(&crate::kind::ext_of(one)) };
            shift(one, &dst)?;
            Ok(vec![dst])
        }
        // a map comes as several files that belong together, a film as many pictures
        many => {
            let dir = to.folder("files")?;
            for p in many { shift(p, &dir.join(p.file_name().unwrap_or_default()))?; }
            Ok(vec![dir])
        }
    }
}

/// Move, also to another drive.
pub fn shift(from: &Path, to: &Path) -> Result<()> {
    if std::fs::rename(from, to).is_ok() { return Ok(()); }
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? { let e = e?; shift(&e.path(), &to.join(e.file_name()))?; }
        std::fs::remove_dir(from)?;
    } else {
        std::fs::copy(from, to)?;
        std::fs::remove_file(from)?;
    }
    Ok(())
}

/// Fetch one of the larger programs through the module, which knows where each comes from and checks it.
pub fn engine(id: &str, cx: Cx) -> Result<()> {
    let v = run(&["engines".as_ref(), "install".as_ref(), id.as_ref()], "", cx)?;
    if v["state"] == "installed" { Ok(()) } else { bail!("{}", v["error"].as_str().unwrap_or("The download did not work")) }
}

/// A map drawn as lines and dots.
pub fn map_svg(v: &Value) -> Result<String> {
    // each shape is its points and whether it is closed
    fn walk(v: &Value, out: &mut Vec<(Vec<(f64, f64)>, u8)>) {
        let p = |v: &Value| Some((v[0].as_f64()?, v[1].as_f64()?));
        let line = |v: &Value| v.as_array().into_iter().flatten().filter_map(p).collect::<Vec<_>>();
        let c = &v["coordinates"];
        match v["type"].as_str().unwrap_or_default() {
            "FeatureCollection" => v["features"].as_array().into_iter().flatten().for_each(|f| walk(f, out)),
            "Feature" => walk(&v["geometry"], out),
            "GeometryCollection" => v["geometries"].as_array().into_iter().flatten().for_each(|f| walk(f, out)),
            "Point" => out.extend(p(c).map(|p| (vec![p], 0))),
            "MultiPoint" => out.extend(line(c).into_iter().map(|p| (vec![p], 0))),
            "LineString" => out.push((line(c), 1)),
            "MultiLineString" => out.extend(c.as_array().into_iter().flatten().map(|l| (line(l), 1))),
            "Polygon" => out.extend(c.as_array().into_iter().flatten().map(|l| (line(l), 2))),
            "MultiPolygon" => out.extend(c.as_array().into_iter().flatten().flat_map(|p| p.as_array().into_iter().flatten()).map(|l| (line(l), 2))),
            _ => {}
        }
    }
    let mut s = Vec::new();
    walk(v, &mut s);
    // the flat map everyone knows
    let flat = |(x, y): (f64, f64)| (x, y.clamp(-85.0, 85.0).to_radians().tan().asinh().to_degrees());
    s.iter_mut().flat_map(|s| s.0.iter_mut()).for_each(|p| *p = flat(*p));
    let all = || s.iter().flat_map(|s| s.0.iter());
    let (x0, x1) = all().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (y0, y1) = all().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    if x0 > x1 { bail!("There is nothing to draw in this map"); }
    let k = 1120.0 / (x1 - x0).max(y1 - y0).max(1e-9);
    let (w, h) = ((x1 - x0) * k + 80.0, (y1 - y0) * k + 80.0);
    let (w, h) = (w.max(240.0), h.max(240.0));
    let (ox, oy) = ((w - (x1 - x0) * k) / 2.0, (h - (y1 - y0) * k) / 2.0);
    let at = |p: &(f64, f64)| format!("{:.1} {:.1}", ox + (p.0 - x0) * k, h - oy - (p.1 - y0) * k);
    let mut o = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w:.0} {h:.0}\" width=\"{w:.0}\" height=\"{h:.0}\"><rect width=\"100%\" height=\"100%\" fill=\"#f6f5fa\"/><g fill=\"none\" stroke=\"#5b3fd6\" stroke-width=\"3\" stroke-linejoin=\"round\" stroke-linecap=\"round\">");
    for (p, _) in s.iter().filter(|s| s.1 == 2) { o += &format!("<path d=\"M{}Z\" fill=\"#5b3fd6\" fill-opacity=\".16\" stroke-width=\"1.5\"/>", p.iter().map(at).collect::<Vec<_>>().join("L")); }
    for (p, _) in s.iter().filter(|s| s.1 == 1) { o += &format!("<path d=\"M{}\"/>", p.iter().map(at).collect::<Vec<_>>().join("L")); }
    for (p, _) in s.iter().filter(|s| s.1 == 0) { let a = at(&p[0]); let (x, y) = a.split_once(' ').unwrap_or_default(); o += &format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"6\" fill=\"#fff\"/>"); }
    Ok(o + "</g></svg>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_makes_sense() {
        assert!(all().len() > 300);
        assert!(targets("stl").starts_with(&["obj", "glb", "3mf", "png"]));
        assert!(!targets("stl").contains(&"mp3"));
        assert!(targets("rar").contains(&"tar.gz") && can("rar", "tar.gz"));
        assert_eq!((kind("dcm"), kind("gpx"), kind("nothing")), (Kind::Image, Kind::Map, Kind::Other));
        assert_eq!((plain("kra"), plain("hwp"), plain("png")), (Some("png"), Some("docx"), None));
        assert_eq!(full_ext(Path::new("a.b.TAR.gz")), "tar.gz");
    }

    #[test]
    fn a_map_is_drawn() {
        let v: Value = serde_json::from_str(r#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"Point","coordinates":[2,48]}},{"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[0,40],[5,40],[5,50],[0,40]]]}}]}"#).unwrap();
        let s = map_svg(&v).unwrap();
        assert!(s.contains("<circle") && s.matches("<path").count() == 1);
        assert!(map_svg(&Value::Null).is_err());
    }

    /// Needs the module: `GYRE_HELPERS=…`.
    #[test]
    fn rare_files_are_converted() {
        if !helper::is_ready(Helper::Rare) { return; }
        let t = Temp::new().unwrap();
        let p = t.0.join("é cube.obj");
        std::fs::write(&p, "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 1\nf 1 2 3\nf 1 3 4\nf 1 2 4\nf 2 3 4\n").unwrap();
        let r = convert(&p, "stl", &To::new(&t.0, &p, ""), "", crate::tests::cx()).unwrap();
        assert_eq!(r[0].file_name().unwrap().to_str().unwrap(), "é cube.stl");
        assert_eq!(std::fs::metadata(&r[0]).unwrap().len(), 84 + 4 * 50);
        std::fs::write(&p, "nonsense").unwrap();
        assert!(convert(&p, "stl", &To::new(&t.0, &p, ""), "", crate::tests::cx()).is_err());
    }
}
