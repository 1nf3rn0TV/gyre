//! Doing what a slice, a preset or a command line asks for, whatever the files are.

use crate::exif::Exif;
use crate::helper::{self, Helper};
use crate::kind::{ext_of, kind_of, native, usual, Kind};
use crate::pic::{self, Save};
use crate::recipe::{number, Recipe, Step};
use crate::{archive, av, data, doc, exif, font, frames, layout, mail, minify, motion, names, paint, pdf, policy, prefs, print, rare, sheet, subs, tags, text, win, Cx, Temp, To};
use anyhow::{anyhow, bail, Context, Error, Result};
use image::{DynamicImage, GenericImageView};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Facts about a file, in the order they are shown.
pub type Facts = Vec<(String, String)>;

#[derive(Default)]
pub struct Done {
    /// What was made, in the order of the files.
    pub files: Vec<PathBuf>,
    /// Words that were read, for the clipboard.
    pub text: String,
    pub failed: Vec<(PathBuf, Error)>,
}

/// Steps that take all files at once and make one thing.
const GROUP: &str = " pdf join mix blend together film zip pack ";

pub fn is_group(verb: &str) -> bool {
    GROUP.contains(&format!(" {verb} "))
}

/// Run a recipe over files. Results go to `dir`.
pub fn run(files: &[PathBuf], recipe: &Recipe, dir: &Path, password: &str, cx: Cx) -> Result<Done> {
    if files.is_empty() { bail!("There are no files"); }
    if refused(files, recipe) { bail!(policy::WORDS) }
    // programs that help run in folders of their own
    let whole: Vec<PathBuf> = files.iter().map(|f| std::path::absolute(f).unwrap_or_else(|_| f.clone())).collect();
    let (files, dir) = (&whole[..], &*std::path::absolute(dir).unwrap_or_else(|_| dir.into()));
    if let Some(a) = recipe.asks().first() { bail!("This step needs {}", a.trim_start_matches('?').split(':').next().unwrap_or_default()); }
    let mut parts: Vec<&[Step]> = Vec::new();
    // how the results are called comes last
    let (steps, called) = match recipe.0.split_last() { Some((s, rest)) if s.verb == "called" && !rest.is_empty() => (rest, Some(s.args.join(" "))), _ => (&recipe.0[..], None) };
    let mut from = 0;
    for (i, s) in steps.iter().enumerate() {
        if is_group(&s.verb) {
            if i > from { parts.push(&steps[from..i]); }
            parts.push(&steps[i..=i]);
            from = i + 1;
        }
    }
    if from < steps.len() { parts.push(&steps[from..]); }
    if parts.is_empty() { bail!("There is nothing to do"); }
    let n = parts.len() as f32;
    let (mut now, mut done) = (files.to_vec(), Done::default());
    let mut keep = Vec::new();
    // the name each result comes from, and which file of all that was
    let mut origin: Vec<(String, usize)> = Vec::new();
    for (k, part) in parts.iter().enumerate() {
        let last = k + 1 == parts.len();
        let say = |f: f32| (cx.say)((k as f32 + f) / n);
        let cx = Cx { say: &say, cancel: cx.cancel };
        let t = if last { Temp::beside(dir)? } else { Temp::new()? };
        let out = t.0.clone();
        if is_group(&part[0].verb) {
            let mut to = To { dir: out, stem: group_name(files), word: String::new(), draft: !last };
            if files.len() == 1 && part[0].verb != "zip" { to.stem = crate::stem(&files[0]); }
            now = group(&now, &part[0], &to, password, cx)?;
            origin = vec![(to.stem.clone(), 0); now.len()];
        } else {
            let r = each(&now, part, &out, last, password, cx);
            done.text = r.iter().filter_map(|(_, r)| r.as_ref().ok()).map(|o| o.text.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\r\n\r\n");
            now = Vec::new();
            origin.clear();
            for (i, (f, r)) in r.into_iter().enumerate() {
                match r { Ok(o) => { origin.extend(o.files.iter().map(|_| (crate::stem(&f), i))); now.extend(o.files) } Err(e) => done.failed.push((f, e)) }
            }
        }
        keep.push(t);
        if cx.cancel.is_cancelled() { bail!("Cancelled"); }
        if now.is_empty() && !last { break; }
    }
    if now.is_empty() && done.text.is_empty() {
        return Err(if done.failed.is_empty() { anyhow!("Nothing was made") } else { done.failed.remove(0).1 });
    }
    if let (Some(p), Some(part)) = (&called, parts.last()) {
        let (t, word, wide) = (names::now(), word(part), files.len().to_string().len());
        for (f, (stem, i)) in now.iter_mut().zip(&origin).filter(|(f, _)| keep.last().is_some_and(|t| f.starts_with(&t.0))) {
            let own = names::clean(&names::fill(p, &|k| Some(match k { "name" => stem.clone(), "word" => word.clone(), "date" => t[..10].into(), "time" => t[11..].into(), "n" => format!("{:0wide$}", i + 1), _ => return None })));
            let ext = if f.is_dir() { String::new() } else { crate::kind::ext_of(f) };
            // a folder of its own, so that the name is free
            let d = f.with_file_name(format!("called {i}"));
            let _ = std::fs::create_dir(&d);
            let to = crate::free_name(&d, if own.is_empty() { stem } else { &own }, &ext);
            std::fs::rename(&*f, &to)?;
            *f = to;
        }
    }
    // only what is finished ever shows up beside the originals
    done.files = now.iter().map(|f| if f.starts_with(dir) && keep.last().is_some_and(|t| f.starts_with(&t.0)) { crate::settle(f, dir) } else { Ok(f.clone()) }).collect::<Result<_>>()?;
    (cx.say)(1.0);
    Ok(done)
}

/// One name for a group: the folder the files lie in.
fn group_name(files: &[PathBuf]) -> String {
    if let [one] = files { return if one.is_dir() { one.file_name().unwrap_or_default().to_string_lossy().into_owned() } else { crate::stem(one) }; }
    files[0].parent().and_then(|p| p.file_name()).map_or("Files".into(), |n| n.to_string_lossy().into_owned())
}

#[derive(Default)]
struct Out { files: Vec<PathBuf>, text: String }

fn each(files: &[PathBuf], steps: &[Step], dir: &Path, last: bool, password: &str, cx: Cx) -> Vec<(PathBuf, Result<Out>)> {
    let n = files.len();
    let far = Mutex::new(vec![0f32; n]);
    let one = |(i, f): (usize, &PathBuf)| {
        let say = |v: f32| { let all = { let mut a = far.lock().unwrap_or_else(|e| e.into_inner()); a[i] = v.clamp(0.0, 1.0); a.iter().sum::<f32>() }; (cx.say)(all / n as f32) };
        let cx = Cx { say: &say, cancel: cx.cancel };
        let r = cx.go_on().and_then(|_| {
            let to = To { dir: dir.into(), stem: crate::stem(f), word: word(steps), draft: !last };
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| chain(f, steps, &to, password, cx))).unwrap_or_else(|_| Err(anyhow!("Something went wrong inside Gyre")))
        });
        say(1.0);
        (f.clone(), r)
    };
    // pictures are worked on side by side; films and models already use the whole computer
    let light = files.iter().all(|f| kind_of(f) == Kind::Image) && !steps.iter().any(|s| matches!(s.verb.as_str(), "upscale" | "background"));
    if light && n > 1 {
        let pool = rayon::ThreadPoolBuilder::new().num_threads((std::thread::available_parallelism().map_or(4, |n| n.get()) / 2).clamp(1, 6)).build();
        if let Ok(p) = pool { return p.install(|| files.par_iter().enumerate().map(one).collect()); }
    }
    files.iter().enumerate().map(one).collect()
}

/// What is added to the name, so the original keeps its own.
pub fn word(steps: &[Step]) -> String {
    let mut w: Vec<String> = Vec::new();
    for s in steps {
        let a = s.arg(0);
        let t = match (s.verb.as_str(), a) {
            ("to" | "extract" | "split", _) => continue,
            ("rotate" | "mirror" | "flip", _) => "turned".into(),
            ("resize", a) if a.len() > 1 && a.starts_with('x') => format!("{} high", &a[1..]),
            ("resize", a) if a.len() > 3 && a.ends_with('x') => format!("{} wide", a.trim_end_matches('x')),
            ("resize", a) => a.replace(['/', '\\', ':'], "x"),
            ("crop", "circle") => "round".into(),
            ("crop" | "cut" | "trim", _) => "cut".into(),
            ("compress", "lossless") | ("minify", _) => "min".into(),
            ("compress", _) => "small".into(),
            ("upscale", _) => "large".into(),
            ("background", "remove" | "") => "cut out".into(),
            ("frame", _) => "framed".into(),
            ("strip" | "clean" | "tidy", _) => "clean".into(),
            ("smooth", _) => "smooth".into(),
            ("slow" | "slowed", _) => "slow".into(),
            ("speed", a) => format!("{}x", a.trim_end_matches('x')),
            ("password", "remove") => "open".into(),
            ("password", _) => "locked".into(),
            ("hide" | "redact", _) => "hidden".into(),
            ("sound", "mute") => "silent".into(),
            ("look" | "adjust" | "lut" | "auto" | "gray" | "sharpen" | "denoise", _) => "look".into(),
            ("overlay" | "edit" | "meme" | "caption", _) => "edited".into(),
            ("stamp", _) => "marked".into(),
            ("print", a) => format!("print {}", a.replace(['/', '\\', ':'], "x")),
            ("motion", _) => "moving".into(),
            ("translate", a) => crate::translate::word(a),
            ("mend", _) => "mended".into(),
            (v, _) => v.to_string(),
        };
        if w.last() != Some(&t) { w.push(t); }
    }
    w.truncate(3);
    w.join(" ")
}

/// Steps one after the other for one file.
fn chain(src: &Path, steps: &[Step], to: &To, password: &str, cx: Cx) -> Result<Out> {
    let mut now = src.to_path_buf();
    let mut out = Out::default();
    let mut hold = Vec::new();
    let mut i = 0;
    while i < steps.len() {
        cx.go_on()?;
        let all = steps.len();
        let kind = kind_of(&now);
        // edits of a picture happen in memory, so nothing is lost between them
        let run = if kind == Kind::Image { steps[i..].iter().position(|s| s.verb == "to").map_or(all - i, |p| p + 1) } else { 1 };
        let last = i + run == all;
        let say = |f: f32| (cx.say)((i as f32 + f * run as f32) / all as f32);
        let cx = Cx { say: &say, cancel: cx.cancel };
        let t = Temp::new()?;
        let to = if last { to.clone() } else { To { dir: t.0.clone(), stem: to.stem.clone(), word: String::new(), draft: true } };
        out = if kind == Kind::Image { picture(&now, &steps[i..i + run], &to, password, cx)? } else { step(&now, kind, &steps[i], &to, password, cx)? };
        hold.push(t);
        i += run;
        if !last {
            now = match &out.files[..] { [one] if one.is_file() => one.clone(), [] => bail!("\"{}\" makes no file to go on with", steps[i - 1].verb), _ => bail!("\"{}\" makes several files, so nothing can follow it", steps[i - 1].verb) };
        }
    }
    // smaller means smaller
    if let ([one], Some(s)) = (&out.files[..], steps.last()) {
        if matches!(s.verb.as_str(), "compress" | "minify") && steps.len() == 1 && !to.draft && one.is_file() {
            let (a, b) = (src.metadata()?.len(), one.metadata()?.len());
            if b >= a {
                let _ = std::fs::remove_file(one);
                match s.num(0).filter(|m| *m > 1000.0) { Some(m) if a <= m as u64 => bail!("This file is already smaller than {}", crate::size(m as u64)), _ => bail!("This file is already as small as it gets") }
            }
        }
    }
    Ok(out)
}

fn files(v: Vec<PathBuf>) -> Result<Out> {
    Ok(Out { files: v, text: String::new() })
}
fn says(text: String) -> Result<Out> {
    if text.trim().is_empty() { bail!("Nothing was found") }
    Ok(Out { files: vec![], text })
}

// ---------- pictures ----------

/// Open any picture, also those only the module for rare formats knows.
pub fn open_picture(src: &Path, cx: Cx) -> Result<DynamicImage> {
    let ext = ext_of(src);
    let own = pic::open(src);
    let Err(e) = own else { return own };
    if rare::plain(&ext) != Some("png") { return Err(e); }
    // Windows and FFmpeg know these well, so a module would hardly help
    if !helper::is_ready(Helper::Rare) && matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "ico") { bail!("This picture is damaged, or it is something else"); }
    let t = Temp::new()?;
    let p = rare::convert(src, "png", &To::new(&t.0, src, ""), "", cx)?;
    pic::open(p.first().filter(|p| p.is_file()).ok_or(e)?)
}

/// The format a changed picture is saved in.
fn own_format(ext: &str, img: &DynamicImage) -> &'static str {
    let clear = img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p[3] < 250);
    match usual(ext) {
        "jpg" | "bmp" | "pnm" | "hdr" if clear => "png",
        e => ["jpg", "png", "webp", "avif", "bmp", "tiff", "tga", "qoi", "heic", "jp2", "ico", "icns", "exr", "hdr", "pnm"].into_iter().find(|k| *k == e).unwrap_or(if clear { "png" } else if matches!(e, "svg" | "svgz" | "gif" | "emf" | "wmf") { "png" } else { "jpg" }),
    }
}

fn save_for(target: &str, st: &Step) -> Save {
    let mut s = Save { quality: match target { "webp" => prefs::num("webp.quality"), "avif" => prefs::num("avif.quality"), "jpg" => prefs::num("jpg.quality"), _ => 88.0 } as u8, ..Default::default() };
    for a in st.args.iter().skip(1) {
        match a.as_str() {
            "lossless" => s.lossless = true,
            "best" => s.quality = 96,
            "small" => s.quality = 62,
            a => {
                if let Some(n) = a.strip_prefix("colours=").and_then(number) { s.colours = Some(n.clamp(2.0, 256.0) as usize); }
                else if let Some(n) = number(a) { if matches!(target, "ico" | "cur") { s.sizes.push(n as u32) } else if n <= 100.0 && !a.ends_with("px") { s.quality = n.max(1.0) as u8 } }
            }
        }
    }
    s
}

fn picture(src: &Path, steps: &[Step], to: &To, password: &str, cx: Cx) -> Result<Out> {
    let ext = ext_of(src);
    let first = &steps[0];
    // these leave the pixels alone
    if steps.len() == 1 {
        match first.verb.as_str() {
            "strip" => {
                if let Some(b) = exif::strip(&std::fs::read(src)?)? { let p = to.file(&ext); std::fs::write(&p, b)?; return files(vec![p]); }
            }
            "shift" => {
                let b = exif::shift_file(&std::fs::read(src)?, (first.num(0).unwrap_or(60.0)) as i64)?;
                let p = to.file(&ext);
                std::fs::write(&p, b)?;
                return files(vec![p]);
            }
            "info" if first.args.is_empty() => return says(show(&facts(src, password, cx)?)),
            "info" => return files(vec![tags::write(src, first, to, cx)?]),
            "rare" => return files(rare::preset(src, first.arg(0), to, password, cx)?),
            // the words in a picture are read, and said in another language
            "translate" => return says(crate::translate::say(&win::read_text(&open_picture(src, cx)?)?, first.arg(0), cx).map_err(|e| if e.to_string().starts_with("There are no words") { anyhow!("There is no text in this picture") } else { e })?),
            "extract" => {
                let b = std::fs::read(src)?;
                let p = to.named("film", "mp4");
                std::fs::write(&p, motion::film(&b).ok_or_else(|| anyhow!("There is no film inside this photo"))?)?;
                return files(vec![p]);
            }
            "print" => {
                // the size on paper is a note in the file
                let img = paint::step(&open_picture(src, cx)?, first)?.context("nothing")?;
                let e = if matches!(usual(&ext), "png") { "png" } else { "jpg" };
                let p = to.file(e);
                pic::save(&img, &p, &Save { quality: 95, ..Default::default() }, None, cx)?;
                std::fs::write(&p, exif::dots(&std::fs::read(&p)?, 300))?;
                return files(vec![p]);
            }
            "compress" if first.arg(0) == "lossless" && ext == "png" => { let p = to.file("png"); std::fs::write(&p, pic::tidy_png(&std::fs::read(src)?)?)?; return files(vec![p]); }
            "compress" | "minify" if matches!(ext.as_str(), "svg" | "svgz") => { let p = to.file("svg"); std::fs::write(&p, minify::svg(&layout_text(src)?))?; return files(vec![p]); }
            "to" if first.arg(0) == "pdf" && !matches!(ext.as_str(), "svg" | "svgz") => {
                let p = to.file("pdf");
                let page = if first.arg(1).is_empty() { prefs::get("pdf.page") } else { first.arg(1).into() };
                if pdf::from_pictures(&[src.to_path_buf()], &p, &page, cx).is_ok() { return files(vec![p]); }
            }
            "to" if !native(Kind::Image, &ext, first.arg(0)) && rare::can(&ext, first.arg(0)) && pic::open(src).is_err() => return files(rare::convert(src, first.arg(0), to, password, cx)?),
            "run" => return command(src, first, to, cx),
            "parts" => return files(vec![archive::cut(src, first.num_or(0, 25e6) as u64, to, cx)?]),
            _ => {}
        }
    }
    let mut img = open_picture(src, cx)?;
    let notes = prefs::on("picture.info").then(|| std::fs::read(src).ok().and_then(|b| Exif::find(&b))).flatten().map(Exif::upright);
    let notes = notes.filter(|_| !steps.iter().any(|s| s.verb == "strip"));
    let n = steps.len() as f32;
    let small = Cx { say: &|_| {}, cancel: cx.cancel };
    for (i, st) in steps.iter().enumerate() {
        cx.go_on()?;
        (cx.say)(i as f32 / n);
        match st.verb.as_str() {
            "to" => return write(&img, st, to, notes.as_ref(), cx),
            "strip" => {}
            "read" => {
                let codes = || paint::read_codes(&img).join("\r\n");
                return match st.arg(0) { "codes" => says(codes()).map_err(|_| anyhow!("There is no QR code in this picture")), _ => says(win::read_text(&img)?).map_err(|_| anyhow!("There is no text in this picture")) };
            }
            "upscale" => {
                let say = |f: f32| (cx.say)((i as f32 + f) / n);
                img = frames::upscale_picture(&img, st, Cx { say: &say, cancel: cx.cancel })?;
                if i + 1 == steps.len() {
                    if let t @ ("png" | "jpg" | "webp") = prefs::get("upscale.save").as_str() { return write(&img, &to_step(t), to, notes.as_ref(), cx); }
                }
            }
            "compress" => {
                let fmt = match usual(&ext) { e @ ("jpg" | "png" | "webp" | "avif") => e.to_string(), _ => if own_format("jpg", &img) == "png" { "png".into() } else { "jpg".into() } };
                let p = to.file(&fmt);
                if let Some(max) = st.num(0).filter(|m| *m > 1000.0) { pic::save_under(&img, &p, max as u64, cx)?; return files(vec![p]); }
                let (quality, lossless) = match st.arg(0) { "light" => (85, false), "strong" => (55, false), "lossless" => (100, true), _ => (74, false) };
                if st.arg(0) == "strong" { img = paint::step(&img, &step_of("resize", &["1920", "max"]))?.unwrap_or(img); }
                pic::save(&img, &p, &Save { quality, lossless, colours: (fmt == "png" && !lossless).then_some(256), sizes: vec![] }, None, small)?;
                return files(vec![p]);
            }
            "overlay" => {
                let mut px = img.to_rgba8();
                let top = image::open(st.arg(0)).context("The drawing is not there")?;
                let (x, y, w, h) = paint::over_place(top.dimensions(), px.width(), px.height());
                let top = if top.dimensions() == (w, h) { top } else { top.resize_exact(w, h, image::imageops::FilterType::Lanczos3) };
                image::imageops::overlay(&mut px, &top.to_rgba8(), x as i64, y as i64);
                img = DynamicImage::ImageRgba8(px);
            }
            v => {
                img = paint::step(&img, st)?.ok_or_else(|| anyhow!("Gyre does not know the step \"{v}\" for pictures"))?;
                if v == "background" && i + 1 == steps.len() && matches!(st.arg(0), "" | "remove") {
                    return write(&img, &to_step(&prefs::get("cutout.save")), to, None, cx);
                }
            }
        }
    }
    let e = own_format(&ext, &img);
    let mut st = to_step(e);
    if to.draft { st = to_step("png"); }
    write(&img, &st, to, notes.as_ref(), cx)
}

/// Someone's own program: `run tool.exe -i {file} {out.png}`. `{name}`, `{stem}` and `{folder}` work too.
fn command(src: &Path, st: &Step, to: &To, cx: Cx) -> Result<Out> {
    if st.arg(0).is_empty() { bail!("Say which program to run") }
    let mut made = Vec::new();
    let args: Vec<String> = st.args[1..].iter().map(|a| {
        let mut a = a.replace("{file}", &src.to_string_lossy()).replace("{name}", &src.file_name().unwrap_or_default().to_string_lossy()).replace("{stem}", &crate::stem(src)).replace("{folder}", &src.parent().unwrap_or(src).to_string_lossy());
        while let Some((l, r)) = a.split_once("{out.").and_then(|(l, r)| Some((l.to_string(), r.split_once('}')?))) { let p = to.file(r.0); a = format!("{l}{}{}", p.to_string_lossy(), r.1); made.push(p); }
        a
    }).collect();
    let mut c = gyre_engines::tools::hidden_command(PathBuf::from(st.arg(0)));
    // a batch file reads quotes in its own way, so Rust refuses arguments it can not pass safely
    let mut p = c.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|e| anyhow!("{} did not start: {e}", st.arg(0)))?;
    loop {
        if let Some(s) = p.try_wait()? { if !s.success() { bail!("The program ended with an error ({})", s.code().unwrap_or(-1)) } break; }
        if cx.cancel.is_cancelled() { let _ = p.kill(); let _ = p.wait(); bail!("Cancelled") }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    made.retain(|p| p.exists());
    let text = if made.is_empty() { "Done".into() } else { String::new() };
    Ok(Out { files: made, text })
}

fn layout_text(src: &Path) -> Result<String> {
    let b = std::fs::read(src)?;
    if b.starts_with(&[0x1f, 0x8b]) { let mut o = Vec::new(); std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&b[..]), &mut o)?; return Ok(text::decode(&o)); }
    Ok(text::decode(&b))
}

pub fn step_of(verb: &str, args: &[&str]) -> Step {
    Step { verb: verb.into(), args: args.iter().map(|a| a.to_string()).collect() }
}
fn to_step(t: &str) -> Step {
    step_of("to", &[t])
}

/// Save a picture as whatever `to …` asks for.
fn write(img: &DynamicImage, st: &Step, to: &To, notes: Option<&Exif>, cx: Cx) -> Result<Out> {
    let target = usual(st.arg(0)).to_string();
    let small = st.args.iter().skip(1).find_map(|a| a.strip_suffix("px")).map(|n| paint::step(img, &step_of("resize", &[n, "max"]))).transpose()?.flatten();
    let img = small.as_ref().unwrap_or(img);
    let p = to.file(&target);
    match target.as_str() {
        "pdf" => {
            let t = Temp::new()?;
            let half = t.0.join(if own_format("jpg", img) == "png" { "a.png" } else { "a.jpg" });
            pic::save(img, &half, &Save { quality: 93, ..Default::default() }, None, cx)?;
            pdf::from_pictures(&[half], &p, if st.arg(1).is_empty() { "fit" } else { st.arg(1) }, cx)?;
        }
        "svg" => std::fs::write(&p, pic::trace_step(img, st)?)?,
        "txt" => std::fs::write(&p, Some(win::read_text(img)?).filter(|t| !t.trim().is_empty()).ok_or_else(|| anyhow!("There is no text in this picture"))?)?,
        "docx" | "md" | "html" => { let t = win::read_text(img)?; if t.trim().is_empty() { bail!("There is no text in this picture"); } return files(vec![doc::write(&doc::plain(&t), &target, to)?]); }
        t if native(Kind::Image, "", t) || matches!(t, "cur" | "gif" | "dds") => pic::save(img, &p, &save_for(t, st), notes, cx)?,
        t if rare::can("png", t) => {
            let w = Temp::new()?;
            let half = w.0.join(format!("{}.png", to.stem));
            img.save(&half)?;
            return files(rare::convert(&half, t, to, "", cx)?);
        }
        t => bail!("A picture can not become {t}"),
    }
    files(vec![p])
}

// ---------- everything else ----------

fn step(src: &Path, kind: Kind, st: &Step, to: &To, password: &str, cx: Cx) -> Result<Out> {
    step_in(src, kind, st, to, password, true, cx)
}

/// `again` lets a file go through an everyday format when its own does not know the step. Once is enough: a step the
/// second one does not know either would go round forever.
fn step_in(src: &Path, kind: Kind, st: &Step, to: &To, password: &str, again: bool, cx: Cx) -> Result<Out> {
    let ext = ext_of(src);
    match st.verb.as_str() {
        "to" => return files(convert(src, kind, st, to, password, cx)?),
        "info" if st.args.is_empty() => return says(show(&facts(src, password, cx)?)),
        "count" | "read" if is_comic(&ext) => {
            let w = Temp::new()?;
            let mut all = Vec::new();
            for p in archive::pictures(src, &w.0, password, cx)? { cx.go_on()?; all.push(win::read_text(&pic::open(&p)?)?); }
            return says(if st.verb == "count" { format!("Words: {}", all.join(" ").split_whitespace().count()) } else { all.join("\r\n\r\n") }).map_err(|_| anyhow!("There is no text in these pictures"));
        }
        "count" => return says(show(&doc::count(src, password, cx)?)),
        // what is said becomes subtitles first
        "translate" if matches!(kind, Kind::Audio | Kind::Video) => {
            let t = Temp::new()?;
            let half = |f: f32| (cx.say)(f * 0.5);
            let p = av::to(src, kind, "srt", &to_step("srt"), &To { dir: t.0.clone(), stem: to.stem.clone(), word: String::new(), draft: true }, Cx { say: &half, cancel: cx.cancel })?;
            return files(vec![crate::translate::file(&p, Kind::Subs, st.arg(0), to, "", Cx { say: &|f| (cx.say)(0.5 + f * 0.5), cancel: cx.cancel })?]);
        }
        "translate" => {
            // old files become new ones first, so that everything stays where it is on the page
            let new = match ext.as_str() { "doc" | "dot" | "rtf" | "wps" => "docx", "ppt" | "pps" => "pptx", "xls" | "xlsb" => "xlsx", _ => "" };
            if !new.is_empty() && password.is_empty() {
                let t = Temp::new()?;
                if let [p] = &convert(src, kind, &to_step(new), &To { dir: t.0.clone(), stem: to.stem.clone(), word: String::new(), draft: true }, "", Cx { say: &|_| {}, cancel: cx.cancel })?[..] {
                    return files(vec![crate::translate::file(p, kind_of(p), st.arg(0), to, "", cx)?]);
                }
            }
            return files(vec![crate::translate::file(src, kind, st.arg(0), to, password, cx)?]);
        }
        "parts" => return files(vec![archive::cut(src, st.num_or(0, 25e6) as u64, to, cx)?]),
        "rare" => return files(rare::preset(src, st.arg(0), to, password, cx)?),
        "info" if kind != Kind::Pdf && tags::can(src) => return files(vec![tags::write(src, st, to, cx)?]),
        "mend" if kind != Kind::Subs => {
            let p = to.file(&ext);
            std::fs::write(&p, text::mend(&std::fs::read(src)?).ok_or_else(|| anyhow!("The letters in this file are fine"))?)?;
            return files(vec![p]);
        }
        "glue" => return files(vec![archive::glue(src, to, cx)?]),
        "run" => return command(src, st, to, cx),
        "qr" => {
            let p = to.file("png");
            let s = qr(text::read(src)?.trim())?;
            crate::svg::draw(&s, 1024, 1024)?.save(&p)?;
            return files(vec![p]);
        }
        "extract" if kind == Kind::Archive => return files(vec![archive::extract(src, to, password, cx)?]),
        "extract" if matches!(ext.as_str(), "eml" | "msg") => return files(mail::attachments(src, to)?),
        "extract" if matches!(ext.as_str(), "docx" | "docm" | "pptx" | "pptm" | "xlsx" | "xlsm" | "odt" | "odp" | "ods" | "epub") => return files(vec![media(src, to)?]),
        "extract" if matches!(ext.as_str(), "ttc" | "otc") => return files(vec![font::split(src, to)?]),
        // Converting an unsupported document to PDF first loses any attachments.
        "extract" => return Err(unknown(st, &ext)),
        "password" if kind == Kind::Archive => {
            let t = Temp::new()?;
            let gone = st.arg(0) == "remove";
            archive::unpack(src, &t.0, if gone { if st.arg(1).is_empty() { password } else { st.arg(1) } } else { password }, cx)?;
            let mut all: Vec<PathBuf> = std::fs::read_dir(&t.0)?.flatten().map(|e| e.path()).collect();
            all.sort();
            let p = to.file(if archive::kind(src) == "7z" { "7z" } else { "zip" });
            archive::pack(&all, &p, if gone { "" } else if st.arg(0) == "set" { st.arg(1) } else { st.arg(0) }, cx)?;
            return files(vec![p]);
        }
        "read" => {
            return match (kind, st.arg(0)) {
                (Kind::Audio | Kind::Video, _) => { let t = Temp::new()?; let p = av::to(src, kind, "txt", &to_step("txt"), &To::new(&t.0, src, ""), cx)?; says(text::read(&p)?) }
                (Kind::Pdf, "codes") => { let mut all = Vec::new(); pdf::draw(src, password, 200.0, cx, &mut |_, _, i| { all.extend(paint::read_codes(&i)); Ok(()) })?; says(all.join("\r\n")).map_err(|_| anyhow!("There is no QR code in this PDF")) }
                (Kind::Pdf, _) => {
                    let pages = layout::read(src, password)?;
                    if pages.iter().any(|p| !p.words.is_empty()) { return says(layout::plain(&pages)); }
                    let mut all = Vec::new();
                    pdf::draw(src, password, 200.0, cx, &mut |_, _, i| { all.push(win::read_text(&i)?); Ok(()) })?;
                    says(all.join("\r\n\r\n")).map_err(|_| anyhow!("There is no text in this PDF"))
                }
                _ => says(doc::to_text(&doc::read(src, password, cx)?)),
            };
        }
        _ => {}
    }
    let known = match kind {
        Kind::Gif | Kind::Video => av::step(src, st, to, cx)?,
        Kind::Audio => av::audio(src, st, to, cx)?,
        Kind::Pdf => pdf::step(src, st, to, password, cx)?,
        Kind::Sheet if st.verb == "compress" && matches!(ext.as_str(), "xlsx" | "xlsm" | "ods") => Some(vec![shrink(src, st, to)?]),
        Kind::Sheet => sheet::step(src, st, to, password, cx)?,
        Kind::Data => data::step(src, st, to)?.or(if ext == "xml" || ext == "json" { minify::step(src, st, to)? } else { None }),
        Kind::Code => minify::step(src, st, to)?,
        Kind::Subs => subtitles(src, st, to)?,
        Kind::Doc if matches!(ext.as_str(), "html" | "htm") => minify::step(src, st, to)?,
        Kind::Doc | Kind::Slides if st.verb == "compress" && matches!(ext.as_str(), "docx" | "docm" | "pptx" | "pptm" | "odt" | "odp" | "epub") => Some(vec![shrink(src, st, to)?]),
        _ => None,
    };
    if let Some(v) = known { return if v.is_empty() { Ok(Out { files: vec![], text: "There are no mistakes in this file".into() }) } else { files(v) }; }
    // a rare file goes through an everyday format, and a document through PDF, to use the same tools
    let t = Temp::new()?;
    let half = match kind {
        Kind::Doc | Kind::Slides => Some("pdf"),
        _ => rare::plain(&ext),
    };
    if let Some(h) = half.filter(|h| again && *h != ext) {
        let p = convert(src, kind, &to_step(h), &To { dir: t.0.clone(), stem: to.stem.clone(), word: String::new(), draft: true }, password, cx)?;
        if let [p] = &p[..] {
            if p.is_file() {
                let r = if kind_of(p) == Kind::Image { picture(p, std::slice::from_ref(st), to, password, cx) } else { step_in(p, kind_of(p), st, to, password, false, cx) };
                // it speaks of the file someone gave, not of what it became on the way
                return r.map_err(|e| if e.to_string().starts_with("Gyre does not know the step") { unknown(st, &ext) } else { e });
            }
        }
    }
    Err(unknown(st, &ext))
}

fn unknown(st: &Step, ext: &str) -> Error {
    anyhow!("Gyre does not know the step \"{}\" for {} files", st.verb, if ext.is_empty() { "these".into() } else { ext.to_uppercase() })
}

/// One file in another format.
fn convert(src: &Path, kind: Kind, st: &Step, to: &To, password: &str, cx: Cx) -> Result<Vec<PathBuf>> {
    let ext = ext_of(src);
    let target = usual(st.arg(0)).to_string();
    let t = target.as_str();
    let one = |p: PathBuf| Ok(vec![p]);
    // Word, Excel and PowerPoint write their own old formats best
    if !native(kind, &ext, t) && password.is_empty() && print::office_can(&ext, t) {
        let p = to.file(t);
        if print::office(src, &p, t).is_ok() { return one(p); }
        let _ = std::fs::remove_file(&p);
    }
    if !native(kind, &ext, t) {
        let near = rare::ready(&ext, t);
        // `doc` to `dotx` needs LibreOffice, but `doc` to `docx` and on does not
        let new = match t { "xls" | "xlsb" => "xlsx", "doc" => "docx", "ppt" | "odp" => "pptx", _ => "" };
        if native(kind, &ext, new) && print::office_can(new, t) {
            let w = Temp::new()?;
            let p = convert(src, kind, &to_step(new), &To { dir: w.0.clone(), stem: to.stem.clone(), word: String::new(), draft: true }, password, cx)?;
            let dst = to.file(t);
            if print::office(p.first().context("nothing")?, &dst, t).is_ok() { return one(dst); }
            let _ = std::fs::remove_file(&dst);
        }
        let half = rare::plain(&ext).filter(|h| !near && native(kind, &ext, h) && rare::ready(h, t));
        if let Some(h) = half {
            let w = Temp::new()?;
            let p = convert(src, kind, &to_step(h), &To { dir: w.0.clone(), stem: to.stem.clone(), word: String::new(), draft: true }, password, cx)?;
            return rare::convert(p.first().context("nothing")?, t, to, "", cx);
        }
        if rare::can(&ext, t) { return rare::convert(src, t, to, password, cx); }
        // two steps when there is no direct way
        if let Some(h) = rare::plain(&ext).filter(|h| native(kind_of(Path::new(&format!("a.{h}"))), h, t) || *h == t) {
            let w = Temp::new()?;
            let p = rare::convert(src, h, &To { dir: w.0.clone(), stem: to.stem.clone(), word: String::new(), draft: true }, password, cx)?;
            let p = p.first().context("nothing")?;
            let k = kind_of(p);
            return if k == Kind::Image { picture(p, std::slice::from_ref(st), to, password, cx).map(|o| o.files) } else { convert(p, k, st, to, password, cx) };
        }
        if kind != Kind::Gif { bail!("{} files can not become {}", if ext.is_empty() { "These".into() } else { ext.to_uppercase() }, crate::kind::show(t)); }
    }
    match kind {
        Kind::Gif if !matches!(t, "mp4" | "webp" | "apng" | "webm" | "mov" | "avif" | "mkv" | "png" | "jpg") => picture(src, std::slice::from_ref(st), to, password, cx).map(|o| o.files),
        Kind::Gif | Kind::Video | Kind::Audio => one(av::to(src, kind, t, st, to, cx)?),
        Kind::Midi => {
            let w = Temp::new()?;
            let wav = w.0.join(format!("{}.wav", to.stem));
            std::fs::write(&wav, crate::midi::play(&std::fs::read(src)?, cx)?)?;
            if t == "wav" { let p = to.file("wav"); rare::shift(&wav, &p)?; return one(p); }
            one(av::to(&wav, Kind::Audio, t, st, to, cx)?)
        }
        Kind::Pdf => match t {
            "png" | "jpg" | "svg" | "tiff" | "webp" | "avif" | "cbz" | "gif" | "bmp" => pdf::to_pictures(src, t, st, to, password, cx),
            "xlsx" | "csv" | "json" => sheet::convert(src, t, st, to, password, cx),
            _ => one(doc::convert(src, t, to, password, cx)?),
        },
        Kind::Doc if is_comic(&ext) => {
            if t == "txt" { let o = step(src, kind, &step_of("read", &[]), to, password, cx)?; let p = to.file("txt"); std::fs::write(&p, o.text)?; return one(p); }
            if t == "zip" || t == "cbz" { return one(archive::convert(src, t, to, password, cx)?); }
            let w = Temp::new()?;
            let half = |f: f32| (cx.say)(f * 0.5);
            let p = archive::pictures(src, &w.0, password, Cx { say: &half, cancel: cx.cancel })?;
            let dst = to.file(t);
            if t == "pdf" { pdf::from_pictures(&p, &dst, "fit", cx)?; return one(dst); }
            let mut d = doc::Doc { title: to.stem.clone(), ..Default::default() };
            for p in p { let b = std::fs::read(&p)?; let b = if matches!(doc::sniff(&b), Some("jpg" | "png" | "gif")) { b } else { pic::jpg(&pic::open(&p)?, 90)? }; d.blocks.extend(doc::picture(b, 1.0)); }
            one(doc::write(&d, t, to)?)
        }
        Kind::Doc if t == "zip" => one(if matches!(ext.as_str(), "eml" | "msg") {
            let w = Temp::new()?;
            let f = mail::attachments(src, &To::new(&w.0, src, ""))?;
            let p = to.file("zip");
            archive::pack(&f, &p, "", cx)?;
            p
        } else {
            let w = Temp::new()?;
            let f = mail::unpack(src, "eml", &To::new(&w.0, src, ""), cx)?;
            let p = to.file("zip");
            archive::pack(&[f], &p, "", cx)?;
            p
        }),
        Kind::Doc | Kind::Slides if matches!(t, "png" | "jpg") => {
            let w = Temp::new()?;
            let half = |f: f32| (cx.say)(f * 0.6);
            let p = doc::convert(src, "pdf", &To::new(&w.0, src, ""), password, Cx { say: &half, cancel: cx.cancel })?;
            pdf::to_pictures(&p, t, st, to, "", cx)
        }
        Kind::Doc if matches!(t, "xlsx" | "csv") => sheet::convert(src, t, st, to, password, cx),
        Kind::Doc if matches!(ext.as_str(), "pst" | "ost" | "mbox") => one(mail::unpack(src, t, to, cx)?),
        Kind::Doc | Kind::Slides => one(doc::convert(src, t, to, password, cx)?),
        Kind::Sheet if matches!(t, "vcf" | "ics") => data::convert(src, t, st, to, cx),
        Kind::Sheet => sheet::convert(src, t, st, to, password, cx),
        Kind::Data => data::convert(src, t, st, to, cx),
        Kind::Code => {
            let words = text::read(src)?;
            let page = || minify::page(&words, &ext, &src.file_name().unwrap_or_default().to_string_lossy());
            let p = to.file(t);
            match t {
                "pdf" => print::html(&page(), &p)?,
                "html" => std::fs::write(&p, page())?,
                "txt" => std::fs::write(&p, words)?,
                "md" => std::fs::write(&p, format!("```{ext}\n{}\n```\n", words.trim_end()))?,
                _ => return one(doc::write(&doc::Doc { blocks: vec![doc::Block::Code(words)], ..Default::default() }, t, to)?),
            }
            one(p)
        }
        Kind::Subs => { let p = to.file(t); std::fs::write(&p, subs::convert(&text::read(src)?, &ext, t)?)?; one(p) }
        Kind::Archive => one(archive::convert(src, t, to, password, cx)?),
        Kind::Font => one(font::convert(src, t, to, cx)?),
        Kind::Map => {
            let v: serde_json::Value = if ext == "geojson" { serde_json::from_str(text::read(src)?.trim_start_matches('\u{feff}')).context("This map is damaged")? } else {
                let w = Temp::new()?;
                let p = rare::convert(src, "geojson", &To::new(&w.0, src, ""), password, cx)?;
                serde_json::from_slice(&std::fs::read(p.first().context("nothing")?)?)?
            };
            let s = rare::map_svg(&v)?;
            let p = to.file(t);
            if t == "svg" { std::fs::write(&p, s)?; } else {
                let k = usvg_size(&s);
                crate::svg::draw(&s, k.0 * 2, k.1 * 2)?.save(&p)?;
            }
            one(p)
        }
        Kind::Folder => { let p = to.file(t); archive::pack(&[src.to_path_buf()], &p, password, cx)?; one(p) }
        _ => bail!("Gyre can not turn this into {}", crate::kind::show(t)),
    }
}

fn is_comic(ext: &str) -> bool {
    matches!(ext, "cbz" | "cbr" | "cb7" | "cbt")
}

/// Width and height a drawing says it has.
fn usvg_size(s: &str) -> (u32, u32) {
    let v = s.split("viewBox=\"0 0 ").nth(1).and_then(|s| s.split('"').next()).unwrap_or("800 600");
    let (w, h) = v.split_once(' ').unwrap_or(("800", "600"));
    (w.parse().unwrap_or(800), h.parse().unwrap_or(600))
}

fn subtitles(src: &Path, st: &Step, to: &To) -> Result<Option<Vec<PathBuf>>> {
    let ext = ext_of(src);
    let t = text::read(src)?;
    let own = match ext.as_str() { "ssa" => "ass", "sub" => "srt", "dfxp" => "ttml", e => e }.to_string();
    let out = match st.verb.as_str() {
        "shift" => { let mut c = subs::read(&t, &ext); subs::shift(&mut c, st.num_or(0, 1.0), st.num_or(1, 1.0)); subs::write(&c, &own)? }
        "mend" => match subs::mend(&t) { Some(t) => t, None => { let c = subs::read(&t, &ext); subs::write(&c, &own)? } },
        // without [music] and names of speakers
        "clean" => {
            let mut c = subs::read(&t, &ext);
            for q in &mut c {
                let mut o = String::new();
                let mut deep = 0;
                for k in q.text.chars() { match k { '[' | '(' => deep += 1, ']' | ')' => deep = (deep - 1i32).max(0), k if deep == 0 => o.push(k), _ => {} } }
                q.text = o.lines().map(|l| l.trim().trim_start_matches('-').trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
            }
            c.retain(|q| !q.text.trim().is_empty());
            subs::write(&c, &own)?
        }
        _ => return Ok(None),
    };
    let p = to.file(&own);
    std::fs::write(&p, out)?;
    Ok(Some(vec![p]))
}

/// The pictures and films inside a document.
fn media(src: &Path, to: &To) -> Result<PathBuf> {
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(src)?)).map_err(|_| anyhow!("This document is damaged"))?;
    let mut dir = None;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let n = f.name()?.to_string();
        let e = ext_of(Path::new(&n));
        if f.is_dir() || !matches!(kind_of(Path::new(&format!("a.{e}"))), Kind::Image | Kind::Gif | Kind::Video | Kind::Audio) { continue; }
        if dir.is_none() { dir = Some(to.folder("pictures")?); }
        let d = dir.as_ref().context("no folder")?;
        std::io::copy(&mut f, &mut std::fs::File::create(crate::free_name(d, &mail::clean(&crate::stem(Path::new(&n))), &e))?)?;
    }
    dir.ok_or_else(|| anyhow!("There are no pictures in this document"))
}

/// A lighter document: the pictures inside get smaller, the words stay as they are.
fn shrink(src: &Path, st: &Step, to: &To) -> Result<PathBuf> {
    use zip::{write::SimpleFileOptions, CompressionMethod};
    let (side, q) = match st.arg(0) { "light" => (2200u32, 84u8), "strong" => (1100, 55), _ => (1600, 74) };
    let p = to.file(&ext_of(src));
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(src)?)).map_err(|_| anyhow!("This document is damaged"))?;
    let mut o = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&p)?));
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let n = f.name()?.to_string();
        if f.is_dir() { continue; }
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut b)?;
        if let e @ ("jpg" | "jpeg" | "png") = ext_of(Path::new(&n)).as_str() {
            if let Ok(img) = image::load_from_memory(&b) {
                let img = if img.width().max(img.height()) > side { img.resize(side, side, image::imageops::FilterType::Lanczos3) } else { img };
                let small = if e == "png" { pic::png(&img, &Save { colours: Some(256), ..Default::default() }) } else { pic::jpg(&img, q) };
                if let Ok(s) = small { if s.len() < b.len() { b = s; } }
            }
        }
        // the first entry of these files must lie open
        o.start_file(n.as_str(), SimpleFileOptions::default().compression_method(if n == "mimetype" { CompressionMethod::Stored } else { CompressionMethod::Deflated }).compression_level(if n == "mimetype" { None } else { Some(9) }))?;
        std::io::Write::write_all(&mut o, &b)?;
    }
    o.finish()?;
    Ok(p)
}

// ---------- several files ----------

fn group(files: &[PathBuf], st: &Step, to: &To, password: &str, cx: Cx) -> Result<Vec<PathBuf>> {
    let mut list = files.to_vec();
    // a folder stands for what is in it, unless it is to be packed
    if !matches!(st.verb.as_str(), "zip" | "pack") {
        list = files.iter().flat_map(|f| if f.is_dir() { let mut v: Vec<PathBuf> = std::fs::read_dir(f).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect(); v.sort_by_key(|p| crate::natural(&p.to_string_lossy())); v } else { vec![f.clone()] }).collect();
    }
    let kinds: Vec<Kind> = list.iter().map(|f| kind_of(f)).collect();
    let all = |k: &[Kind]| kinds.iter().all(|x| k.contains(x));
    let one = |p: PathBuf| Ok(vec![p]);
    match st.verb.as_str() {
        "zip" | "pack" => {
            let k = if st.verb == "zip" || st.arg(0).is_empty() { "zip" } else { st.arg(0) };
            let pw = st.args.iter().position(|a| a == "locked").and_then(|i| st.args.get(i + 1)).map_or("", String::as_str);
            if st.has("each") {
                let mut out = Vec::new();
                for f in files { let p = crate::free_name(&to.dir, &crate::stem(f), k); archive::pack(std::slice::from_ref(f), &p, pw, cx)?; out.push(p); }
                return Ok(out);
            }
            let p = to.file(k);
            archive::pack(files, &p, pw, cx)?;
            one(p)
        }
        "pdf" => one(one_pdf(&list, st, to, password, cx)?),
        "join" if all(&[Kind::Pdf]) => one(one_pdf(&list, st, to, password, cx)?),
        "join" | "mix" | "blend" if all(&[Kind::Video, Kind::Gif, Kind::Audio]) => one(av::join(&list, to, if st.verb == "join" { st.arg(0) } else { &st.verb }, cx)?),
        "join" if all(&[Kind::Sheet]) => one(sheet::join(&list, to, cx)?),
        "join" if all(&[Kind::Subs]) => {
            let mut c = Vec::new();
            for f in &list { c.extend(subs::read(&text::read(f)?, &ext_of(f))); }
            c.sort_by(|a, b| a.from.total_cmp(&b.from));
            let p = to.file("srt");
            std::fs::write(&p, subs::write(&c, "srt")?)?;
            one(p)
        }
        "join" if all(&[Kind::Image, Kind::Gif]) => together(&list, &paint::Board { how: "stack".into(), gap: 0.0, ..Default::default() }, to, cx),
        "join" if all(&[Kind::Doc, Kind::Slides, Kind::Code, Kind::Data]) => {
            // text stays text; anything with a look becomes one document
            let e = usual(&ext_of(&list[0])).to_string();
            let mut d = doc::Doc::default();
            if list.iter().all(|f| usual(&ext_of(f)) == e) && matches!(e.as_str(), "txt" | "md" | "csv" | "css" | "js" | "sql") {
                let t: Vec<String> = list.iter().map(|f| text::read(f).map(|t| t.trim_end().to_string())).collect::<Result<_>>()?;
                let p = to.file(&e);
                std::fs::write(&p, t.join("\n\n") + "\n")?;
                return one(p);
            }
            for f in &list { d.blocks.extend(doc::read(f, password, cx)?.blocks); }
            one(doc::write(&d, "docx", to)?)
        }
        "together" => together(&list, &paint::Board::read(st), to, cx),
        "film" => {
            list.sort_by_key(|p| crate::natural(&p.to_string_lossy()));
            let t = if st.arg(0).is_empty() { "gif" } else { st.arg(0) };
            one(av::from_pictures(&list, to, t, st.num(1).unwrap_or(if t == "gif" { 0.5 } else { 2.0 }), cx)?)
        }
        v => bail!("These files can not be put together with \"{v}\""),
    }
}

fn together(list: &[PathBuf], how: &paint::Board, to: &To, cx: Cx) -> Result<Vec<PathBuf>> {
    let imgs: Vec<DynamicImage> = list.iter().map(|f| { cx.go_on()?; open_picture(f, cx) }).collect::<Result<_>>()?;
    let names: Vec<String> = list.iter().map(|f| crate::stem(f)).collect();
    let img = paint::together(&imgs, &names, how)?;
    let p = To { word: how.how.clone(), ..to.clone() }.file(if how.back == "clear" || list.iter().all(|f| ext_of(f) == "png") { "png" } else { "jpg" });
    pic::save(&img, &p, &Save { quality: 92, ..Default::default() }, None, cx)?;
    Ok(vec![p])
}

/// Pictures, PDFs and documents as one PDF, in the order they were given.
fn one_pdf(list: &[PathBuf], st: &Step, to: &To, password: &str, cx: Cx) -> Result<PathBuf> {
    let dst = to.file("pdf");
    let page = if st.arg(0).is_empty() { prefs::get("pdf.page") } else { st.arg(0).into() };
    if list.iter().all(|f| kind_of(f) == Kind::Image) { pdf::from_pictures(list, &dst, &page, cx)?; return Ok(dst); }
    let t = Temp::new()?;
    let mut parts = Vec::new();
    let mut k = 0;
    while k < list.len() {
        cx.go_on()?;
        (cx.say)(k as f32 / list.len() as f32 * 0.9);
        let small = Cx { say: &|_| {}, cancel: cx.cancel };
        match kind_of(&list[k]) {
            Kind::Pdf => { parts.push(list[k].clone()); k += 1; }
            Kind::Image | Kind::Gif => {
                let n = list[k..].iter().take_while(|f| matches!(kind_of(f), Kind::Image | Kind::Gif)).count();
                let p = t.0.join(format!("{k}.pdf"));
                pdf::from_pictures(&list[k..k + n], &p, &page, small)?;
                parts.push(p);
                k += n;
            }
            other => { parts.extend(convert(&list[k], other, &to_step("pdf"), &To { dir: t.0.clone(), stem: k.to_string(), word: String::new(), draft: true }, password, small)?); k += 1; }
        }
    }
    pdf::join(&parts, &dst, cx)?;
    Ok(dst)
}

// ---------- facts ----------

pub fn show(f: &Facts) -> String {
    f.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\r\n")
}

/// Everything worth knowing about a file.
pub fn facts(src: &Path, password: &str, cx: Cx) -> Result<Facts> {
    let m = src.metadata()?;
    let kind = kind_of(src);
    let ext = ext_of(src);
    let mut f: Facts = vec![("Name".into(), src.file_name().unwrap_or_default().to_string_lossy().into_owned())];
    let mut add = |k: &str, v: String| if !v.is_empty() { f.push((k.into(), v)) };
    if src.is_dir() {
        let (mut n, mut b) = (0u64, 0u64);
        let mut todo = vec![src.to_path_buf()];
        while let Some(d) = todo.pop() { cx.go_on()?; for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let Ok(m) = e.metadata() else { continue }; if m.is_dir() { todo.push(e.path()) } else { n += 1; b += m.len(); } } }
        add("Files", n.to_string());
        add("Size", crate::size(b));
        return Ok(f);
    }
    add("Size", crate::size(m.len()));
    if let Some(d) = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) { let (y, mo, d) = exif::date(d.as_secs() as i64 / 86400); add("Changed", format!("{y:04}-{mo:02}-{d:02}")); }
    let more: Result<Facts> = (|| Ok(match kind {
        Kind::Image => {
            let img = open_picture(src, cx)?;
            let mut v: Facts = vec![("Pixels".into(), format!("{} x {}", img.width(), img.height()))];
            if let Some(e) = Exif::find(&std::fs::read(src)?) {
                v.extend(e.tags().iter().filter_map(|t| Some((t.name()?.to_string(), t.text.clone()))));
                if let Some((a, b)) = e.place() { v.push(("Place".into(), format!("{a:.5}, {b:.5}"))); }
            }
            v
        }
        Kind::Gif | Kind::Video | Kind::Audio => {
            let p = av::probe(src)?;
            let s = p.seconds.round() as u64;
            let mut v: Facts = vec![("Length".into(), if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) })];
            if let Some(c) = &p.picture { v.push(("Picture".into(), format!("{} x {}, {} frames a second, {}", p.width, p.height, (p.fps * 100.0).round() / 100.0, c.to_uppercase()))); }
            if let Some(c) = &p.sound { v.push(("Sound".into(), format!("{}, {} channel{}, {} Hz", c.to_uppercase(), p.channels, if p.channels == 1 { "" } else { "s" }, p.rate))); }
            if !p.subs.is_empty() { v.push(("Subtitles".into(), p.subs.len().to_string())); }
            if p.seconds > 0.0 { v.push(("Data rate".into(), format!("{:.0} kbit/s", m.len() as f64 * 8.0 / p.seconds / 1000.0))); }
            v
        }
        Kind::Pdf => pdf::facts(src, password)?,
        Kind::Font => font::facts(src)?,
        Kind::Sheet => sheet::facts(src, cx)?,
        Kind::Doc | Kind::Slides => doc::count(src, password, cx)?,
        Kind::Archive => { let l = archive::list(src)?; vec![("Files inside".into(), l.len().to_string()), ("Size unpacked".into(), crate::size(l.iter().map(|f| f.1).sum()))] }
        Kind::Subs => { let c = subs::read(&text::read(src)?, &ext); vec![("Lines".into(), c.len().to_string())] }
        _ => vec![],
    }))();
    match more { Ok(v) => f.extend(v), Err(e) if e.is::<pdf::Locked>() || e.is::<helper::Missing>() => return Err(e), Err(_) => {} }
    if m.len() < 4 << 30 { f.push(("SHA-256".into(), crate::net::hash_file(src)?)); }
    Ok(f)
}

/// A QR code for a link, a text or a Wi-Fi network.
pub fn qr(t: &str) -> Result<String> {
    let q = qrcode::QrCode::with_error_correction_level(t.as_bytes(), if t.len() < 300 { qrcode::EcLevel::Q } else { qrcode::EcLevel::L }).map_err(|_| anyhow!("This text is too long for a QR code"))?;
    let w = q.width();
    let mut d = String::new();
    for (i, c) in q.to_colors().into_iter().enumerate() { if c == qrcode::Color::Dark { d += &format!("M{} {}h1v1h-1z", i % w + 4, i / w + 4); } }
    let s = w + 8;
    Ok(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {s} {s}\" width=\"{0}\" height=\"{0}\" shape-rendering=\"crispEdges\"><rect width=\"{s}\" height=\"{s}\" fill=\"#fff\"/><path d=\"{d}\" fill=\"#17161c\"/></svg>", s * 16))
}

/// The modules a recipe needs for these files and that are not there yet.
pub fn missing(files: &[PathBuf], recipe: &Recipe) -> Vec<Helper> {
    needed(files, recipe).into_iter().filter(|h| !helper::is_ready(*h) && !policy::refuses(*h) && !(*h == Helper::Translate && crate::ai::ready())).collect()
}

/// Whether the company lets nobody do this.
pub fn refused(files: &[PathBuf], recipe: &Recipe) -> bool {
    policy::any() && (recipe.0.iter().any(|s| policy::stops(&s.verb)) || needed(files, recipe).into_iter().any(policy::refuses))
}

fn needed(files: &[PathBuf], recipe: &Recipe) -> Vec<Helper> {
    let mut v = Vec::new();
    let mut add = |h: Helper| if !v.contains(&h) { v.push(h) };
    let kinds: Vec<Kind> = files.iter().map(|f| kind_of(f)).collect();
    if kinds.iter().any(|k| matches!(k, Kind::Gif | Kind::Video | Kind::Audio)) || recipe.first() == "film" { add(Helper::Ffmpeg); }
    for s in &recipe.0 {
        match s.verb.as_str() {
            "smooth" | "slow" => add(Helper::Rife),
            "rare" => add(Helper::Rare),
            "upscale" => add(Helper::Upscale),
            "translate" => { add(Helper::Translate); if kinds.iter().any(|k| matches!(k, Kind::Audio | Kind::Video)) && recipe.first() == "translate" { add(Helper::Whisper); } }
            "background" => {
                if paint::named(s, "mask").is_none() { add(Helper::Cutout); }
                if s.has("inpaint") { add(Helper::Repair); }
            }
            "to" => for (f, k) in files.iter().zip(&kinds) {
                let (e, t) = (ext_of(f), usual(s.arg(0)));
                if !native(*k, &e, t) && rare::can(&e, t) { add(Helper::Rare); }
                if *k == Kind::Image && matches!(t, "webp" | "avif" | "jxl" | "jp2") { add(Helper::Ffmpeg); }
                if matches!(k, Kind::Audio | Kind::Video) && matches!(t, "txt" | "srt" | "vtt") { add(Helper::Whisper); }
            },
            "subs" if matches!(s.arg(0), "write") || s.arg(1).is_empty() && matches!(s.arg(0), "add" | "burn") => add(Helper::Whisper),
            "read" if kinds.iter().any(|k| matches!(k, Kind::Audio | Kind::Video)) => add(Helper::Whisper),
            _ => {}
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(files: &[PathBuf], recipe: &str, dir: &Path) -> Result<Done> {
        run(files, &Recipe::parse(recipe)?, dir, "", crate::tests::cx())
    }

    fn photo(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        image::RgbImage::from_fn(320, 200, |x, y| image::Rgb([(x * 7 % 256) as u8, (y * 5 % 256) as u8, ((x * y) % 256) as u8])).save(&p).unwrap();
        p
    }

    #[test]
    fn a_picture_goes_through_a_chain() {
        let t = Temp::new().unwrap();
        let p = photo(&t.0, "é photo.png");
        let r = go(&[p.clone()], "rotate left | resize 50% | to jpg 70", &t.0).unwrap();
        assert_eq!(r.files[0].file_name().unwrap().to_str().unwrap(), "é photo turned 50%.jpg");
        assert_eq!(image::open(&r.files[0]).unwrap().dimensions(), (100, 160));
        for (s, end) in [("to webp lossless", "webp"), ("to ico 16 32", "ico"), ("to pdf a4", "pdf"), ("to svg bw", "svg"), ("to tiff", "tiff"), ("compress", "png"), ("frame dark", "png"), ("crop circle", "png"), ("to cur", "cur"), ("strip", "png"), ("adjust light=20", "png")] {
            let r = go(&[p.clone()], s, &t.0).unwrap_or_else(|e| panic!("{s}: {e:#}"));
            assert!(r.files[0].extension().unwrap() == end && r.files[0].metadata().unwrap().len() > 60, "{s}: {:?}", r.files);
        }
        assert!(go(&[p.clone()], "info", &t.0).unwrap().text.contains("Pixels: 320 x 200"));
        assert!(go(&[p.clone()], "nonsense", &t.0).is_err());
        assert!(go(&[p], "caption ?text", &t.0).err().unwrap().to_string().contains("text"));
    }

    #[test]
    fn results_are_called_what_was_asked() {
        let t = Temp::new().unwrap();
        let a: Vec<PathBuf> = ["a.png", "b.png"].iter().map(|n| photo(&t.0, n)).collect();
        let names = |r: Done| r.files.iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(names(go(&a, "resize 50% | to jpg | called \"{name} web {n}\"", &t.0).unwrap()), ["a web 1.jpg", "b web 2.jpg"]);
        assert_eq!(names(go(&a, "to jpg | called holiday", &t.0).unwrap()), ["holiday.jpg", "holiday (1).jpg"]);
        assert_eq!(names(go(&a, "pdf | called \"all of it\"", &t.0).unwrap()), ["all of it.pdf"]);
        assert_eq!(names(go(&a[..1], "rotate left | called \"{name}: {word}?\"", &t.0).unwrap()), ["a- turned-.png"]);
        for bad in ["called x", "to jpg | called", "called x | to jpg", "copy | called x"] { assert!(crate::menu::check(bad).is_err(), "{bad}"); }
        assert!(crate::menu::check("to jpg | called x | copy").is_ok());
    }

    #[test]
    fn groups_and_what_follows() {
        let t = Temp::new().unwrap();
        let a: Vec<PathBuf> = ["a.png", "b.jpg", "c.png"].iter().map(|n| photo(&t.0, n)).collect();
        let r = go(&a, "resize 50% | pdf", &t.0).unwrap();
        assert!(r.files.len() == 1 && pdf::facts(&r.files[0], "").unwrap()[0].1 == "3");
        let r = go(&a, "to jpg | zip", &t.0).unwrap();
        assert_eq!(archive::list(&r.files[0]).unwrap().len(), 3);
        assert_eq!(go(&a, "together side", &t.0).unwrap().files.len(), 1);
        let broken = t.0.join("broken.png");
        std::fs::write(&broken, b"no").unwrap();
        let r = go(&[a[0].clone(), broken.clone()], "to jpg", &t.0).unwrap();
        assert_eq!((r.files.len(), r.failed.len()), (1, 1));
        assert!(go(&[broken], "to jpg", &t.0).is_err());
        let r = go(&a, "pack 7z each", &t.0).unwrap();
        assert_eq!(r.files.len(), 3);
        // two pictures that become the same name, and the same job twice at once
        let twin = [photo(&t.0, "t.png"), photo(&t.0, "t.jpg")];
        assert_ne!(go(&twin, "to webp lossless", &t.0).map(|r| r.files[0] == r.files[1]).unwrap(), true);
        let all: Vec<PathBuf> = std::thread::scope(|s| { let h: Vec<_> = (0..4).map(|_| s.spawn(|| go(&a[..1], "rotate", &t.0).unwrap().files.remove(0))).collect(); h.into_iter().map(|h| h.join().unwrap()).collect() });
        assert!(all.iter().collect::<std::collections::HashSet<_>>().len() == 4 && all.iter().all(|f| image::open(f).is_ok()));
        assert!(std::fs::read_dir(&t.0).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().starts_with(".gyre")));
    }

    #[test]
    fn extract_keeps_the_original_file_type_in_errors() {
        let t = Temp::new().unwrap();
        let mut files = vec![];
        for ext in ["docm", "pptm", "xlsm"] {
            let path = t.0.join(format!("book.{ext}"));
            std::fs::write(&path, crate::office::pack(&[("media/photo.png".into(), b"photo".to_vec())]).unwrap()).unwrap();
            files.push(path);
        }
        let note = t.0.join("note.md");
        std::fs::write(&note, "A note").unwrap();
        files.push(note.clone());
        let done = go(&files, "extract", &t.0).unwrap();
        assert_eq!(done.files.len(), 3);
        for dir in done.files { assert_eq!(std::fs::read(dir.join("photo.png")).unwrap(), b"photo"); }
        assert_eq!(done.failed.len(), 1);
        assert_eq!(done.failed[0].0, note);
        assert!(done.failed[0].1.to_string().contains("MD files"));
    }

    #[test]
    fn text_and_data_and_code() {
        let t = Temp::new().unwrap();
        let w = |n: &str, c: &str| { let p = t.0.join(n); std::fs::write(&p, c).unwrap(); p };
        let md = w("a.md", crate::doc::tests::SAMPLE);
        let js = w("b.js", "function  a ( ) { return 1 }  // x\n");
        let json = w("c.json", "[{\"a\":1},{\"a\":2}]");
        let srt = w("d.srt", "1\n00:00:01,000 --> 00:00:02,000\n[music] Hello\n");
        for (f, s) in [(&md, "to docx"), (&md, "to html"), (&js, "minify"), (&js, "to html"), (&js, "to docx"), (&json, "to csv"), (&json, "to xlsx"), (&json, "pretty"), (&json, "to yaml"), (&srt, "shift 2"), (&srt, "clean"), (&srt, "to vtt")] {
            let r = go(std::slice::from_ref(f), s, &t.0).unwrap_or_else(|e| panic!("{s}: {e:#}"));
            assert!(r.files[0].metadata().unwrap().len() > 2, "{s}");
        }
        assert!(go(&[md.clone()], "count", &t.0).unwrap().text.contains("Words: "));
        assert!(go(&[json], "check", &t.0).unwrap().text.contains("no mistakes"));
        assert!(go(&[md.clone(), md], "join", &t.0).unwrap().files[0].extension().unwrap() == "md");
        assert!(qr("https://example.com").unwrap().contains("<path"));
    }
}
