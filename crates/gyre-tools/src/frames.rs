//! Work that goes frame by frame: new frames in between with RIFE, larger ones with Real-ESRGAN.

use crate::av::{ffmpeg, split, Probe, EVEN, GIF, SDR};
use crate::helper::{self, Helper};
use crate::kind::ext_of;
use crate::recipe::{number, Step};
use crate::neural::{self, Net};
use crate::{prefs, Cx, Temp, To};
use anyhow::{anyhow, bail, Context, Result};
use gyre_engines::tools::hidden_command;
use image::DynamicImage;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Every frame of a film as a file, with the moment it appears.
struct Film {
    dir: PathBuf,
    ext: &'static str,
    /// Start of each frame in seconds, and the end of the last one.
    at: Vec<f64>,
    /// Whether a new scene starts with this frame.
    cut: Vec<bool>,
    /// Whether some of it is see-through.
    clear: bool,
}

impl Film {
    fn len(&self) -> usize {
        self.cut.len()
    }
    fn file(&self, i: usize) -> PathBuf {
        self.dir.join(format!("{:06}.{}", i + 1, self.ext))
    }
}

fn s(v: impl ToString) -> String {
    v.to_string()
}

/// Large videos that do not say how their colours are stored are read the way players do it.
fn colours(p: &Probe) -> &'static str {
    if p.height.min(p.width) >= 720 && !p.hdr && !p.matrix { ":in_color_matrix=bt709" } else { "" }
}

fn unpack(src: &Path, p: &Probe, gif: bool, dir: &Path, cx: Cx) -> Result<Film> {
    let ext = if gif { "png" } else { "jpg" };
    // half a byte for each pixel of a JPG, and as much again for what is made from it
    let need = (p.seconds * p.fps.max(1.0)) as u64 * p.width as u64 * p.height as u64 * if gif { 2 } else { 1 };
    if let Some(free) = crate::win::free_space(dir) {
        if free < need + (1 << 30) {
            bail!("This needs {} GB of free space on the disk", (need + (1 << 30)) / 1_000_000_000 + 1);
        }
    }
    std::fs::create_dir_all(dir)?;
    let full = if gif { s("null") } else { format!("{}scale=out_color_matrix=bt601:out_range=full{},format=yuvj420p", if p.hdr { format!("{SDR},") } else { s("") }, colours(p)) };
    let graph = format!("[0:v:0]split[a][b];[a]{full}[p];[b]scale=320:-2,select='gte(scene,0)',metadata=print:key=lavfi.scene_score:file=scenes.txt[c]");
    let mut a = vec![s("-i"), std::path::absolute(src)?.to_string_lossy().into_owned(), s("-filter_complex"), graph];
    a.extend(split(&format!("-map [c] -f null NUL -map [p] -fps_mode passthrough {}", if gif { "-pix_fmt rgba" } else { "-q:v 1 -qmin 1" })));
    ffmpeg(&a, Path::new(&format!("%06d.{ext}")), p.seconds, Some(dir), cx)?;
    let (mut at, mut cut) = (Vec::new(), Vec::new());
    for l in std::fs::read_to_string(dir.join("scenes.txt")).unwrap_or_default().lines() {
        if let Some(t) = l.split("pts_time:").nth(1) {
            at.push(t.trim().parse::<f64>().unwrap_or(0.0));
        } else if let Some(v) = l.strip_prefix("lavfi.scene_score=") {
            cut.push(v.parse::<f64>().unwrap_or(0.0) > 0.32);
        }
    }
    let n = std::fs::read_dir(dir)?.flatten().filter(|e| ext_of(&e.path()) == ext).count().min(at.len()).min(cut.len());
    if n == 0 {
        bail!("There are no pictures in this file");
    }
    at.truncate(n);
    cut.truncate(n);
    let first = at[0];
    at.iter_mut().for_each(|t| *t -= first);
    let step = if n > 1 { at[n - 1] / (n - 1) as f64 } else { p.seconds.max(0.1) };
    at.push((p.seconds - first).max(at[n - 1] + step * 0.5));
    let mut film = Film { dir: dir.into(), ext, at, cut, clear: false };
    if gif {
        film.clear = (0..n).into_par_iter().any(|i| image::open(film.file(i)).is_ok_and(|i| i.to_rgba8().pixels().any(|p| p[3] < 128)));
        if !film.clear {
            // the same kind of picture as the ones that will be drawn, or FFmpeg starts over in the middle
            (0..n).into_par_iter().try_for_each(|i| -> Result<()> { image::open(film.file(i))?.to_rgb8().save(film.file(i))?; Ok(()) })?;
        }
    }
    Ok(film)
}

fn device(key: &str) -> Vec<String> {
    match prefs::get(key).as_str() {
        "cpu" => split("-g -1"),
        "auto" | "cuda" => vec![],
        n => split(&format!("-g {n}")),
    }
}

/// What does the work: the program for every card, or CUDA.
enum Engine {
    Any(PathBuf),
    Cuda(std::sync::Mutex<Net>, PathBuf),
}

impl Engine {
    /// CUDA when it is there and wanted, otherwise the usual program.
    fn pick(h: Helper, what: &str, model: &Path, key: &str) -> Result<Engine> {
        let exe = helper::need(h)?;
        if neural::wanted(key) {
            if let Ok(n) = Net::start(what, model) {
                return Ok(Engine::Cuda(std::sync::Mutex::new(n), exe));
            }
        }
        Ok(Engine::Any(exe))
    }
    /// Work through a folder: `args` is for the program, `line` for CUDA.
    fn run(&self, args: &[String], line: &[String], out: &Path, count: usize, cx: Cx) -> Result<()> {
        let exe = match self {
            Engine::Any(exe) => exe,
            Engine::Cuda(net, exe) => {
                std::fs::create_dir_all(out)?;
                let mut net = net.lock().map_err(|_| anyhow!("It has stopped"))?;
                let mut far = || std::fs::read_dir(out).map_or(0, |d| d.count()) as f32 / count.max(1) as f32;
                match net.ask(line, cx, &mut far) {
                    Ok(()) => return Ok(()),
                    // the program for every card runs on NVIDIA as well
                    Err(e) if !cx.cancel.is_cancelled() => { neural::why(&e); std::fs::remove_dir_all(out)?; exe }
                    e => return e,
                }
            }
        };
        run(exe, args, out, count, cx)
    }
}

/// Run one of the graphics card programs over a folder and watch how many files come out.
fn run(exe: &Path, args: &[String], out: &Path, count: usize, cx: Cx) -> Result<()> {
    std::fs::create_dir_all(out)?;
    let mut child = hidden_command(exe).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?;
    let err = child.stderr.take().map(|mut e| std::thread::spawn(move || { let mut t = String::new(); let _ = std::io::Read::read_to_string(&mut e, &mut t); t }));
    let code = loop {
        if let Some(c) = child.try_wait()? {
            break c;
        }
        if cx.cancel.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Cancelled");
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
        let done = std::fs::read_dir(out).map_or(0, |d| d.count());
        (cx.say)(done as f32 / count.max(1) as f32);
    };
    let done = std::fs::read_dir(out)?.count();
    if !code.success() || done < count {
        let t = err.and_then(|e| e.join().ok()).unwrap_or_default();
        let why = t.lines().rev().find(|l| l.contains("fail") || l.contains("invalid") || l.contains("error")).unwrap_or("the graphics card gave no answer");
        bail!("It stopped: {}", why.trim());
    }
    Ok(())
}

fn link(from: &Path, to: &Path) -> Result<()> {
    if std::fs::hard_link(from, to).is_err() {
        std::fs::copy(from, to)?;
    }
    Ok(())
}

/// The largest rate a GIF can have, since it counts in hundredths of a second.
fn gif_rate(r: f64) -> f64 {
    100.0 / (100.0 / r).round().max(2.0)
}

/// More frames per second. `how` is a rate, `2x`, or nothing for the usual; `slow` stretches time.
pub fn smooth(src: &Path, p: &Probe, how: &str, slow: f64, to: &To, cx: Cx) -> Result<PathBuf> {
    let gif = ext_of(src) == "gif";
    let usual = prefs::num(if gif { "smooth.gif" } else { "smooth.video" });
    let own = p.fps.max(1.0);
    let rate = match how.strip_suffix('x').and_then(number) {
        Some(k) => own * k.clamp(1.0, 16.0),
        None => match number(how) {
            Some(r) => r,
            // slow motion keeps the speed of the film, unless that is a slide show
            None if slow > 1.0 && !gif => own.clamp(24.0, 60.0),
            None => usual,
        },
    }
    .clamp(1.0, 240.0);
    let rate = if gif { gif_rate(rate) } else { rate };
    if slow <= 1.0 && rate <= own * 1.02 {
        bail!("This already has {} frames per second", own.round());
    }
    let engine = Engine::pick(Helper::Rife, "smooth", &helper::folder(Helper::Rife).join("rife-v4.6").join("flownet.param"), "smooth.device")?;
    let t = Temp::new()?;
    let film = unpack(src, p, gif, &t.0.join("in"), Cx { say: &|f| (cx.say)(f * 0.08), cancel: cx.cancel })?;
    match draw(&engine, src, p, &film, rate, slow, gif, to, &t.0, Cx { say: &|f| (cx.say)(0.08 + f * 0.92), cancel: cx.cancel }) {
        Err(e) if !cx.cancel.is_cancelled() && e.to_string().starts_with("It stopped") => {
            // no card that can do it: FFmpeg has a simpler way of its own
            blend(src, p, rate, slow, gif, to, cx).map_err(|_| e)
        }
        r => r,
    }
}

fn blend(src: &Path, p: &Probe, rate: f64, slow: f64, gif: bool, to: &To, cx: Cx) -> Result<PathBuf> {
    let ext = if gif { "gif" } else { "mp4" };
    let dst = to.file(ext);
    let f = format!("[0:v:0]setpts=PTS*{slow},minterpolate=fps={rate:.4}:mi_mode=mci:mc_mode=aobmc:me_mode=bidir:vsbmc=1,{}[v]", if gif { GIF } else { EVEN });
    let mut a = vec![s("-i"), src.to_string_lossy().into_owned(), s("-filter_complex"), f, s("-map"), s("[v]")];
    if gif {
        a.extend(split("-loop 0"));
    } else {
        if p.sound.is_some() {
            a.extend(split("-map 0:a:0 -af"));
            a.push(crate::av::tempo(1.0 / slow));
        }
        a.extend(split("-c:v libx264 -preset fast -crf 18 -pix_fmt yuv420p -c:a aac -b:a 224k -movflags +faststart"));
    }
    ffmpeg(&a, &dst, p.seconds * slow, None, cx)?;
    Ok(dst)
}

/// Whether two frames are too different to be one movement.
fn apart(a: &Path, b: &Path) -> bool {
    let small = |p: &Path| image::open(p).ok().map(|i| i.resize_exact(48, 48, image::imageops::FilterType::Triangle).to_rgb8());
    let (Some(a), Some(b)) = (small(a), small(b)) else { return true };
    let d: u64 = a.as_raw().iter().zip(b.as_raw()).map(|(a, b)| a.abs_diff(*b) as u64).sum();
    d as f64 / a.as_raw().len() as f64 > 20.0
}

#[allow(clippy::too_many_arguments)]
fn draw(engine: &Engine, src: &Path, p: &Probe, film: &Film, rate: f64, slow: f64, gif: bool, to: &To, work: &Path, cx: Cx) -> Result<PathBuf> {
    let n = film.len();
    let steps: Vec<f64> = (0..n).map(|i| film.at[i + 1] - film.at[i]).collect();
    let usual = { let mut v = steps.clone(); v.sort_by(f64::total_cmp); v[v.len() / 2].max(0.001) };
    let even = steps[..n.saturating_sub(1)].iter().all(|d| (d - usual).abs() < usual * 0.12 + 0.0011);
    let keep = prefs::on("smooth.cuts");
    // the end of a GIF runs into its start
    let round = gif && prefs::on("smooth.loop") && n > 2 && !(keep && apart(&film.file(n - 1), &film.file(0)));
    // how many pictures RIFE makes for each step of the film
    let per = if even { (usual * slow * rate).max(1.0) } else { (steps.iter().copied().filter(|d| *d < 0.4).fold(usual, f64::max) * slow * rate).ceil().clamp(2.0, 16.0) };
    // the frame to show at a moment: the one it starts from, and how far on
    let spot = |t: f64| {
        let i = film.at[..n].partition_point(|a| *a <= t + 1e-6).max(1) - 1;
        let f = ((t - film.at[i]) / steps[i].max(1e-6)).clamp(0.0, 0.9999);
        let next = if i + 1 < n { Some(i + 1) } else if round { Some(0) } else { None };
        match next {
            None => (i, 0.0),
            Some(j) if keep && film.cut[j] && j != 0 => (i, 0.0),
            // a picture that stands still on purpose keeps standing until just before the next
            Some(_) if steps[i] > 0.4 => (i, ((t - (film.at[i + 1] - 0.12)) / 0.12).clamp(0.0, 0.9999)),
            Some(_) => (i, f),
        }
    };
    let total = (film.at[n] * slow * rate).round().max(1.0) as usize;
    let clear = film.clear;
    let seq = work.join("seq");
    std::fs::create_dir_all(&seq)?;
    // so a chunk ends on a whole picture
    let chunk = if gif { n } else { (90..240).min_by_key(|c| { let v = *c as f64 * per; ((v - v.round()).abs() * 1e6) as i64 }).unwrap_or(120) };
    let (mut parts, mut done) = (Vec::new(), 0usize);
    let mut a = 0;
    while a < n {
        cx.go_on()?;
        let b = (a + chunk).min(n);
        let more = usize::from(b < n || round);
        let share = |f: f32| (cx.say)((a as f32 + f * (b - a) as f32) / n as f32 * 0.96);
        let dir = work.join("part");
        let make = |alpha: bool| -> Result<PathBuf> {
            let out = work.join(if alpha { "soft" } else { "out" });
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_dir_all(&out);
            std::fs::create_dir_all(&dir)?;
            for (k, i) in (a..b + more).enumerate() {
                let to = dir.join(format!("{:06}.{}", k + 1, film.ext));
                let from = film.file(i % n);
                if clear {
                    // RIFE knows no see-through, so that goes on its own
                    let px = image::open(from)?.to_rgba8();
                    if alpha {
                        image::RgbImage::from_fn(px.width(), px.height(), |x, y| image::Rgb([px.get_pixel(x, y)[3]; 3])).save(to)?;
                    } else {
                        DynamicImage::ImageRgba8(px).to_rgb8().save(to)?;
                    }
                } else {
                    link(&from, &to)?;
                }
            }
            let count = b - a + more;
            let want = (count as f64 * per).round() as usize;
            let line = [s(dir.display()), s(out.display()), s(want), s(film.ext), s(if prefs::on("smooth.best") { "x" } else { "" })];
            let mut args = vec![s("-i"), s(dir.display()), s("-o"), s(out.display()), s("-n"), s(want), s("-m"), s(helper::folder(Helper::Rife).join("rife-v4.6").display()), s("-f"), format!("%06d.{}", film.ext)];
            args.extend(device("smooth.device"));
            if prefs::on("smooth.best") {
                args.push(s("-x"));
            }
            if p.width.max(p.height) > 2600 {
                args.push(s("-u"));
            }
            if count > 1 {
                engine.run(&args, &line, &out, want, Cx { say: &|f| share(if clear { if alpha { 0.5 + f * 0.5 } else { f * 0.5 } } else { f }), cancel: cx.cancel })?;
            }
            Ok(out)
        };
        let out = make(false)?;
        let soft = if clear { let keep = work.join("keep"); let _ = std::fs::remove_dir_all(&keep); std::fs::rename(&out, &keep)?; Some((keep, make(true)?)) } else { None };
        let start = parts.len();
        while done < total {
            let (i, f) = spot(done as f64 / rate / slow);
            if i >= b {
                break;
            }
            let k = ((i - a) as f64 + f) * per;
            let k = if f > 0.0 { k.round() as usize } else { ((i - a) as f64 * per).round() as usize };
            let to = seq.join(format!("{:06}.{}", done + 1, film.ext));
            // source pictures stay as they are
            if f <= 1e-6 || (k as f64 / per - (i - a) as f64).abs() < 1e-6 {
                link(&film.file(i), &to)?;
            } else if let Some((rgb, a)) = &soft {
                let name = format!("{:06}.{}", k + 1, film.ext);
                let (mut c, m) = (image::open(rgb.join(&name))?.to_rgba8(), image::open(a.join(&name))?.to_luma8());
                for (p, m) in c.pixels_mut().zip(m.pixels()) {
                    p[3] = m[0];
                }
                c.save(to)?;
            } else {
                std::fs::copy(out.join(format!("{:06}.{}", k + 1, film.ext)), &to)?;
            }
            done += 1;
        }
        parts.push(done);
        if !gif {
            let from = if start == 0 { 0 } else { parts[start - 1] };
            segment(&seq, from, done, rate, work, start, Cx { say: &|_| {}, cancel: cx.cancel })?;
            for i in from..done {
                let _ = std::fs::remove_file(seq.join(format!("{:06}.jpg", i + 1)));
            }
        }
        a = b;
    }
    let last = Cx { say: &|f| (cx.say)(0.96 + f * 0.04), cancel: cx.cancel };
    if gif {
        let dst = to.file("gif");
        ffmpeg(&[split(&format!("-framerate {rate:.4} -i %06d.png -filter_complex")), vec![s(GIF)], split("-loop 0")].concat(), &std::path::absolute(&dst)?, total as f64 / rate, Some(&seq), last)?;
        return Ok(dst);
    }
    finish(src, p, parts.len(), slow, total as f64 / rate, to, work, last)
}

/// Turn some of the pictures into a piece of film.
fn segment(seq: &Path, from: usize, to: usize, rate: f64, work: &Path, k: usize, cx: Cx) -> Result<()> {
    let crf = match prefs::get("video.quality").as_str() { "small" => 22, "best" => 14, _ => 17 };
    let a = split(&format!("-framerate {rate:.6} -start_number {} -i %06d.jpg -frames:v {} -vf {EVEN},scale=in_color_matrix=bt601:in_range=full:out_color_matrix=bt709:out_range=limited,format=yuv420p -c:v libx264 -preset fast -crf {crf} -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv", from + 1, to - from));
    ffmpeg(&a, &work.join(format!("{k}.mkv")), (to - from) as f64 / rate, Some(seq), cx)
}

/// Put the pieces together, with the sound of the film they came from.
#[allow(clippy::too_many_arguments)]
fn finish(src: &Path, p: &Probe, parts: usize, slow: f64, seconds: f64, to: &To, work: &Path, cx: Cx) -> Result<PathBuf> {
    std::fs::write(work.join("list.txt"), (0..parts).map(|i| format!("file '{i}.mkv'\n")).collect::<String>())?;
    let own = ext_of(src);
    let ext = if matches!(own.as_str(), "mkv" | "mov" | "m4v") { own.as_str() } else { "mp4" };
    let dst = to.file(ext);
    let mut a = split("-f concat -safe 0 -i list.txt -i");
    a.push(std::path::absolute(src)?.to_string_lossy().into_owned());
    a.extend(split("-map 0:v:0 -map 1:a? -c:v copy"));
    if slow != 1.0 {
        a.extend([s("-af"), crate::av::tempo(1.0 / slow)]);
    }
    a.extend(split(if slow == 1.0 && matches!(p.sound.as_deref(), Some("aac" | "mp3" | "ac3")) { "-c:a copy" } else { "-c:a aac -b:a 224k" }));
    if ext != "mkv" {
        a.extend(split("-movflags +faststart"));
    }
    ffmpeg(&a, &std::path::absolute(&dst)?, seconds, Some(work), cx)?;
    Ok(dst)
}

// ---------- larger ----------

/// Which model to run, and the sizes it can make: name, folder, sizes.
fn model(st: &Step, moving: bool) -> Result<(String, PathBuf, &'static [u32])> {
    let own = prefs::of(st, "upscale", "folder");
    let id = prefs::of(st, "upscale", "model");
    if let Some(name) = id.strip_prefix("own:") {
        let dir = PathBuf::from(own);
        if !dir.join(format!("{name}.param")).is_file() {
            bail!("The model {name} is not in the folder with your own models");
        }
        let two = name.contains("2x") || name.contains("x2");
        return Ok((name.into(), dir, if two { &[2] } else { &[4] }));
    }
    let all = Helper::Upscale.info().models;
    // the careful models would take hours for a film
    let id = if moving && !st.args.iter().any(|a| a.starts_with("model=")) { "fast".into() } else { id };
    let m = all.iter().find(|m| m.id == id).or(Helper::Upscale.model()).context("no model")?;
    if !helper::has_model(Helper::Upscale, m) {
        prefs::set("upscale.model", m.id);
        return Err(anyhow!(helper::Missing(Helper::Upscale)));
    }
    let file = Path::new(helper::file_of(m)).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = helper::folder(Helper::Upscale).join("models");
    Ok(match file.strip_suffix("-x4") { Some(f) => (f.into(), dir, &[2, 3, 4]), None => (file, dir, &[4]) })
}

/// The models in the folder the user named, or the ones of Upscayl when it is installed.
pub fn own_models() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(prefs::get("upscale.folder")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| ext_of(p) == "param" && p.with_extension("bin").is_file()).map(|p| crate::stem(&p)).collect();
    v.sort();
    v
}

/// Where Upscayl keeps its models, if it is on this PC.
pub fn upscayl_models() -> Option<PathBuf> {
    ["ProgramFiles", "LOCALAPPDATA"].iter().filter_map(std::env::var_os).flat_map(|d| [PathBuf::from(&d).join("Upscayl"), PathBuf::from(d).join("Programs").join("Upscayl")]).map(|d| d.join("resources").join("models")).find(|d| d.is_dir())
}

#[allow(clippy::too_many_arguments)]
fn enlarge(engine: &Engine, from: &Path, to: &Path, st: &Step, (name, dir, sizes): &(String, PathBuf, &'static [u32]), k: f64, count: usize, ext: &str, cx: Cx) -> Result<u32> {
    let size = sizes.iter().copied().find(|s| *s as f64 >= k).or(sizes.last().copied()).unwrap_or(4);
    let mut a = vec![s("-i"), s(from.display()), s("-o"), s(to.display()), s("-n"), name.clone(), s("-s"), s(size), s("-m"), s(dir.display()), s("-t"), prefs::of(st, "upscale", "tile"), s("-f"), s(ext)];
    a.extend(device("upscale.device"));
    let care = prefs::of(st, "upscale", "best") == "yes";
    if care {
        a.push(s("-x"));
    }
    engine.run(&a, &[s(from.display()), s(to.display()), s(size), s(ext), s(if care { "x" } else { "" }), prefs::of(st, "upscale", "tile")], to, count, cx)?;
    Ok(size)
}

/// The file with the plan of a model. Of those that come in three sizes, the largest can do all.
fn plan((name, dir, _): &(String, PathBuf, &'static [u32])) -> PathBuf {
    let one = dir.join(format!("{name}.param"));
    if one.is_file() { one } else { dir.join(format!("{name}-x4.param")) }
}

/// Make a picture larger and sharper: `upscale 4x model=drawing`.
pub fn upscale_picture(img: &DynamicImage, st: &Step, cx: Cx) -> Result<DynamicImage> {
    let k = size(st);
    let m = model(st, false)?;
    let t = Temp::new()?;
    let (w, h) = (img.width(), img.height());
    if w as f64 * h as f64 * k * k > 400e6 {
        bail!("The result would have more than 400 million pixels");
    }
    let twice = prefs::of(st, "upscale", "twice") == "yes" || k > 4.0;
    let mut now = img.clone();
    let rounds = if twice { 2 } else { 1 };
    let engine = Engine::pick(Helper::Upscale, "enlarge", &plan(&m), "upscale.device")?;
    for r in 0..rounds {
        let (a, b) = (t.0.join(format!("a{r}")), t.0.join(format!("b{r}")));
        std::fs::create_dir_all(&a)?;
        now.save(a.join("p.png"))?;
        let left = k * w as f64 / now.width() as f64;
        enlarge(&engine, &a, &b, st, &m, if twice && r == 0 { m.2[0] as f64 } else { left }, 1, "png", Cx { say: &|f| (cx.say)((r as f32 + f * 0.9) / rounds as f32), cancel: cx.cancel })?;
        now = image::open(b.join("p.png"))?;
    }
    let (nw, nh) = ((w as f64 * k).round() as u32, (h as f64 * k).round() as u32);
    Ok(if (now.width(), now.height()) == (nw, nh) { now } else { now.resize_exact(nw, nh, image::imageops::FilterType::Lanczos3) })
}

fn size(st: &Step) -> f64 {
    st.args.iter().filter(|a| !a.contains('=')).find_map(|a| number(a)).unwrap_or_else(|| prefs::num("upscale.scale")).clamp(1.0, 16.0)
}

/// The same for every frame of a GIF or a video.
pub fn upscale_film(src: &Path, p: &Probe, st: &Step, to: &To, cx: Cx) -> Result<PathBuf> {
    let gif = ext_of(src) == "gif";
    let k = size(st).min(4.0);
    let m = model(st, true)?;
    let engine = Engine::pick(Helper::Upscale, "enlarge", &plan(&m), "upscale.device")?;
    if (p.width.max(p.height) as f64 * k) > 8200.0 {
        bail!("The result would be larger than 8K");
    }
    let t = Temp::new()?;
    let film = unpack(src, p, gif, &t.0.join("in"), Cx { say: &|f| (cx.say)(f * 0.05), cancel: cx.cancel })?;
    let n = film.len();
    let (w, h) = ((p.width as f64 * k / 2.0).round() as u32 * 2, (p.height as f64 * k / 2.0).round() as u32 * 2);
    if gif {
        let out = t.0.join("out");
        enlarge(&engine, &film.dir_only(&t.0)?, &out, st, &m, k, n, "png", Cx { say: &|f| (cx.say)(0.05 + f * 0.85), cancel: cx.cancel })?;
        let list = (0..n).fold(s("ffconcat version 1.0\n"), |l, i| l + &format!("file '{:06}.png'\noption framerate 100\nduration {:.4}\n", i + 1, film.at[i + 1] - film.at[i])) + &format!("file '{n:06}.png'\noption framerate 100\n");
        std::fs::write(out.join("list.txt"), list)?;
        let dst = to.file("gif");
        ffmpeg(&[split("-f concat -safe 0 -i list.txt -filter_complex"), vec![format!("scale={w}:{h}:flags=lanczos,{GIF}")], split(&format!("-t {:.4} -loop 0 -final_delay {:.0}", film.at[n], ((film.at[n] - film.at[n - 1]) * 100.0).max(2.0)))].concat(), &std::path::absolute(&dst)?, film.at[n], Some(&out), Cx { say: &|f| (cx.say)(0.9 + f * 0.1), cancel: cx.cancel })?;
        return Ok(dst);
    }
    let rate = if film.at[n] > 0.0 { n as f64 / film.at[n] } else { p.fps };
    let rate = if (rate - p.fps).abs() / p.fps < 0.02 { p.fps } else { rate };
    let mut parts = 0;
    let seq = t.0.join("seq");
    std::fs::create_dir_all(&seq)?;
    for a in (0..n).step_by(60) {
        let b = (a + 60).min(n);
        let (dir, out) = (t.0.join("part"), t.0.join("out"));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&dir)?;
        for i in a..b {
            std::fs::rename(film.file(i), dir.join(format!("{:06}.jpg", i + 1)))?;
        }
        enlarge(&engine, &dir, &out, st, &m, k, b - a, "jpg", Cx { say: &|f| (cx.say)(0.05 + (a as f32 + f * (b - a) as f32) / n as f32 * 0.92), cancel: cx.cancel })?;
        let crf = match prefs::get("video.quality").as_str() { "small" => 24, "best" => 15, _ => 19 };
        let args = split(&format!("-framerate {rate:.6} -start_number {} -i %06d.jpg -vf scale={w}:{h}:flags=lanczos:in_color_matrix=bt601:in_range=full:out_color_matrix=bt709:out_range=limited,format=yuv420p -c:v libx264 -preset fast -crf {crf} -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv", a + 1));
        ffmpeg(&args, &t.0.join(format!("{parts}.mkv")), (b - a) as f64 / rate, Some(&out), Cx { say: &|_| {}, cancel: cx.cancel })?;
        parts += 1;
    }
    finish(src, p, parts, 1.0, film.at[n], to, &t.0, Cx { say: &|f| (cx.say)(0.97 + f * 0.03), cancel: cx.cancel })
}

impl Film {
    /// A folder with nothing but the frames.
    fn dir_only(&self, work: &Path) -> Result<PathBuf> {
        let d = work.join("only");
        std::fs::create_dir_all(&d)?;
        for i in 0..self.len() {
            link(&self.file(i), &d.join(format!("{:06}.{}", i + 1, self.ext)))?;
        }
        Ok(d)
    }
}
