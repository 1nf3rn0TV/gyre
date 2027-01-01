//! The engine for NVIDIA cards: smooth motion, upscaling and cutouts on CUDA. It runs in a process of its own,
//! `gyre --net <what> <model>`, so its libraries take no memory while nothing is done, and a driver that gives up
//! cannot take Gyre along. Work comes in line by line, so a film needs only one start.

use crate::helper::{self, Helper};
use crate::{onnx, win, Cx};
use anyhow::{anyhow, bail, Context, Result};
use gyre_engines::tools::hidden_command;
use image::{imageops, RgbImage};
use ort::session::Session;
use ort::value::TensorRef;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

// ---------- the side that asks ----------

/// Once it has failed, the usual engine is asked right away until Gyre starts again.
static BROKEN: AtomicBool = AtomicBool::new(false);

/// Whether CUDA should do it: the module is there, and the person did not pick something else.
pub fn wanted(key: &str) -> bool {
    matches!(crate::prefs::get(key).as_str(), "auto" | "cuda") && (win::nvidia() || test()) && helper::is_ready(Helper::Cuda) && !BROKEN.load(Ordering::Relaxed)
}

/// Developers can run all of this on the processor, slowly, to compare the results.
fn test() -> bool {
    std::env::var_os("GYRE_NET").is_some_and(|v| v == "cpu")
}

/// The usual engine steps in without a word, so developers get to see the reason.
pub(crate) fn why(e: &anyhow::Error) {
    if std::env::var_os("GYRE_NET").is_some() {
        eprintln!("CUDA: {e:#}");
    }
}

/// A running engine.
pub struct Net {
    child: Child,
    to: Option<ChildStdin>,
    from: mpsc::Receiver<String>,
}

impl Net {
    pub fn start(what: &str, model: &Path) -> Result<Net> {
        let dir = helper::folder(if what == "inpaint" { Helper::Repair } else { Helper::Cuda });
        // its libraries look for each other by name
        let path = std::env::join_paths(std::iter::once(dir.clone()).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())))?;
        let mut child = hidden_command(std::env::current_exe()?).arg("--net").arg(what).arg(model).arg(dir).env("PATH", path).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let out = child.stdout.take().context("no output")?;
        let (tx, from) = mpsc::channel();
        std::thread::spawn(move || std::io::BufReader::new(out).lines().map_while(Result::ok).try_for_each(|l| tx.send(l)));
        let mut net = Net { to: child.stdin.take(), child, from };
        net.answer(Cx { say: &|_| {}, cancel: &crate::CancelToken::new() }, &mut || 0.0).inspect_err(|e| {
            if what != "inpaint" { BROKEN.store(true, Ordering::Relaxed); }
            why(e);
        })?;
        Ok(net)
    }
    /// Do one piece of work, and say how far it is.
    pub fn ask(&mut self, line: &[String], cx: Cx, far: &mut dyn FnMut() -> f32) -> Result<()> {
        let to = self.to.as_mut().context("It has stopped")?;
        writeln!(to, "{}", line.join("\t"))?;
        to.flush()?;
        self.answer(cx, far)
    }
    fn answer(&mut self, cx: Cx, far: &mut dyn FnMut() -> f32) -> Result<()> {
        loop {
            match self.from.recv_timeout(std::time::Duration::from_millis(60)) {
                Ok(l) if l == "ok" => return Ok(()),
                // other lines are the libraries talking to themselves
                Ok(l) => if let Some(why) = l.strip_prefix("no ") { bail!("{why}") },
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => bail!("The NVIDIA engine stopped"),
            }
            if cx.cancel.is_cancelled() {
                let _ = self.child.kill();
                bail!("Cancelled");
            }
            (cx.say)(far());
        }
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        // no more lines: it ends by itself, and is not waited for
        self.to = None;
        let mut n = 0;
        while matches!(self.child.try_wait(), Ok(None)) && n < 40 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            n += 1;
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The background model on CUDA: the same numbers in and out as `win::run_model`.
pub fn cut(model: &Path, side: usize, input: &[f32]) -> Result<Vec<f32>> {
    let t = crate::Temp::new()?;
    let (a, b) = (t.0.join("in"), t.0.join("out"));
    std::fs::write(&a, input.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?;
    let mut net = Net::start("cut", model)?;
    net.ask(&[a.display().to_string(), b.display().to_string(), side.to_string()], Cx { say: &|_| {}, cancel: &crate::CancelToken::new() }, &mut || 0.0)?;
    Ok(std::fs::read(b)?.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
}

/// Only the 512px neighbourhood crosses the process boundary.
pub fn inpaint(input: &image::RgbaImage) -> Result<RgbImage> {
    let model = helper::need(Helper::Repair)?;
    let t = crate::Temp::new()?;
    let (a,b) = (t.0.join("input"),t.0.join("result"));
    std::fs::write(&a,input.as_raw())?;
    let mut net = Net::start("inpaint",&model)?;
    net.ask(&[a.display().to_string(),b.display().to_string()], Cx { say:&|_| {}, cancel:&crate::CancelToken::new() }, &mut || 0.0)?;
    RgbImage::from_raw(512,512,std::fs::read(b)?).context("The repaired picture has the wrong size")
}

// ---------- the side that works ----------

/// `gyre --net smooth|enlarge|cut <model> <folder of the libraries>`.
pub fn main(args: &[String]) -> Result<()> {
    let [what, model, dir, ..] = args else { bail!("--net <what> <model> <folder>") };
    let say = |r: Result<()>| -> bool {
        let ok = r.is_ok();
        match r {
            Ok(()) => println!("ok"),
            Err(e) => println!("no {}", format!("{e:#}").replace(['\n', '\r'], " ").chars().take(400).collect::<String>()),
        }
        let _ = std::io::stdout().flush();
        ok
    };
    let mut w = match Work::new(what, Path::new(model), Path::new(dir)) {
        Ok(w) => w,
        Err(e) => { say(Err(e)); return Ok(()) }
    };
    say(Ok(()));
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let l: Vec<&str> = l.split('\t').collect();
        say(match what.as_str() {
            "inpaint" => w.inpaint(&l),
            "smooth" => w.smooth(&l),
            "enlarge" => w.enlarge(&l),
            _ => w.cut(&l),
        });
    }
    Ok(())
}

struct Work {
    model: PathBuf,
    /// The model, made for pictures of this size (or for any).
    net: Option<((usize, usize), Session)>,
    deep: bool,
    tile: usize,
    env: ort::environment::Environment,
}

impl Work {
    fn new(what: &str, model: &Path, dir: &Path) -> Result<Work> {
        // Microsoft's libraries that lie beside it count when Windows has none. Once loaded, they are found by name
        for f in ["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "msvcp140_1.dll"] { win::preload(&dir.join(f)); }
        // it can report to its makers how it is used; it must not
        let env = ort::init_from(dir.join("onnxruntime.dll")).map_err(|e| anyhow!("{e}"))?.with_name("gyre").with_telemetry(false).build().map_err(bad)?;
        let mut w = Work { model: model.into(), net: None, deep: false, tile: 0, env };
        // start with a small one, so that a card that cannot do it says so at once
        match what {
            "inpaint" => {
                let net = Session::builder(&w.env).map_err(bad)?.commit_from_file(model).map_err(bad)?;
                w.net = Some(((512,512),net));
            }
            "smooth" => w.ready((64, 64))?,
            "enlarge" => {
                w.ready((0, 0))?;
                let gb = win::nvidia_memory() / (1 << 30);
                w.tile = match (w.deep, gb) { (true, 0..5) => 160, (true, 5..8) => 240, (true, _) => 400, (false, 0..5) => 512, (false, _) => 960 };
            }
            _ => w.net = Some(((0, 0), session(&w.env, &std::fs::read(model)?)?)),
        }
        Ok(w)
    }
    fn ready(&mut self, size: (usize, usize)) -> Result<()> {
        if self.net.as_ref().is_none_or(|n| n.0 != size) {
            let any = size == (0, 0);
            // the picture bender counts in single points, for which the small numbers are too coarse
            let m = onnx::convert(&self.model, any, (!any).then_some(size))?;
            self.deep = m.deep;
            self.net = None;
            self.net = Some((size, session(&self.env, &m.bytes)?));
        }
        Ok(())
    }

    /// in, out, how many pictures to make, their kind, `x` for extra care.
    fn smooth(&mut self, l: &[&str]) -> Result<()> {
        let [from, to, want, ext, care] = l else { bail!("smooth takes 5") };
        let files = files(from, ext)?;
        let (n, want) = (files.len(), want.parse::<usize>()?);
        if n < 2 {
            bail!("There is only one picture");
        }
        let (w, h) = image::image_dimensions(&files[0])?;
        let (pw, ph) = ((w as usize).next_multiple_of(32).max(64), (h as usize).next_multiple_of(32).max(64));
        self.ready((pw, ph))?;
        let mut held: Vec<(usize, Vec<Vec<u8>>)> = vec![];
        let turns: &[usize] = if *care == "x" { &[0, 1, 2, 3] } else { &[0] };
        let writer = Writer::new();
        for i in 0..want {
            let at = i as f64 * n as f64 / want as f64;
            let (a, f) = if at as usize + 1 >= n { (n - 2, 1.0) } else { (at as usize, at.fract()) };
            let dst = Path::new(to).join(format!("{:06}.{ext}", i + 1));
            if !(1e-4..=0.9999).contains(&f) {
                std::fs::copy(&files[if f > 0.5 { a + 1 } else { a }], dst)?;
                continue;
            }
            held.retain(|h| h.0 == a || h.0 == a + 1);
            for k in [a, a + 1] {
                if !held.iter().any(|h| h.0 == k) {
                    let img = image::open(&files[k])?.to_rgb8();
                    if img.dimensions() != (w, h) {
                        bail!("The pictures are not all the same size");
                    }
                    let big = pad(&img, 0, 0, pw, ph);
                    held.push((k, turns.iter().map(|t| turned(&big, *t).into_raw()).collect()));
                }
            }
            let get = |k: usize, t: usize| held.iter().find(|h| h.0 == k).map(|h| &h.1[t][..]).context("lost a picture");
            let mut sum = vec![0u16; pw * ph * 3];
            for (t, turn) in turns.iter().enumerate() {
                let shape = [1usize, ph, pw, 3];
                let when = [f as f32];
                let net = &mut self.net.as_mut().context("no model")?.1;
                let out = net.run(ort::inputs![TensorRef::from_array_view((shape, get(a, t)?)).map_err(bad)?, TensorRef::from_array_view((shape, get(a + 1, t)?)).map_err(bad)?, TensorRef::from_array_view(([1usize, 1, 1, 1], &when[..])).map_err(bad)?]).map_err(bad)?;
                let (_, px) = out[0].try_extract_tensor::<u8>().map_err(bad)?;
                let px = RgbImage::from_raw(pw as u32, ph as u32, px.to_vec()).context("no picture")?;
                // the turns undo themselves
                sum.iter_mut().zip(turned(&px, *turn).as_raw()).for_each(|(s, p)| *s += *p as u16);
            }
            let k = turns.len() as u16;
            let full = RgbImage::from_raw(pw as u32, ph as u32, sum.into_iter().map(|v| ((v + k / 2) / k) as u8).collect()).context("no picture")?;
            writer.put(imageops::crop_imm(&full, 0, 0, w, h).to_image(), dst)?;
        }
        writer.end()
    }

    /// in, out, the size wanted, the kind to write, `x` for extra care, the size of a tile (0 lets Gyre choose).
    fn enlarge(&mut self, l: &[&str]) -> Result<()> {
        let [from, to, size, ext, care, tile] = l else { bail!("enlarge takes 6") };
        let size: u32 = size.parse()?;
        if let Some(t) = tile.parse::<usize>().ok().filter(|t| *t >= 32) {
            self.tile = t;
        }
        let writer = Writer::new();
        for f in files(from, "")? {
            let img = image::open(&f)?.to_rgb8();
            let turns: &[usize] = if *care == "x" { &[0, 1, 2, 3, 4, 5, 6, 7] } else { &[0] };
            let mut sum: Vec<u16> = vec![];
            let mut out = RgbImage::new(1, 1);
            for t in turns {
                let big = loop {
                    match self.grow(&turned(&img, *t)) {
                        Ok(b) => break b,
                        // too much for the memory of the card: smaller bites
                        Err(e) if self.tile > 64 && format!("{e:#}").to_lowercase().contains("alloc") => self.tile = (self.tile / 2).max(64),
                        Err(e) => return Err(e),
                    }
                };
                out = back(&big, *t);
                if turns.len() > 1 {
                    sum.resize(out.as_raw().len(), 0);
                    sum.iter_mut().zip(out.as_raw()).for_each(|(s, p)| *s += *p as u16);
                }
            }
            if turns.len() > 1 {
                out = RgbImage::from_raw(out.width(), out.height(), sum.into_iter().map(|v| ((v + 4) / 8) as u8).collect()).context("no picture")?;
            }
            // models know one size; the program for other cards brings it down the same way
            let (w, h) = (img.width() * size, img.height() * size);
            if out.width() != w {
                out = imageops::resize(&out, w, h, imageops::FilterType::CatmullRom);
            }
            let name = f.file_stem().context("no name")?.to_string_lossy().into_owned();
            writer.put(out, Path::new(to).join(format!("{name}.{ext}")))?;
        }
        writer.end()
    }
    /// One picture, tile by tile.
    fn grow(&mut self, img: &RgbImage) -> Result<RgbImage> {
        const EDGE: usize = 16;
        let (w, h) = (img.width() as usize, img.height() as usize);
        // all tiles are the same size, because every new size costs the card a moment
        let (tw, th) = (self.tile.min(w.next_multiple_of(8)), self.tile.min(h.next_multiple_of(8)));
        let net = &mut self.net.as_mut().context("no model")?.1;
        let mut out: Option<(usize, RgbImage)> = None;
        for y in (0..h).step_by(th) {
            for x in (0..w).step_by(tw) {
                let part = around(img, x as i32 - EDGE as i32, y as i32 - EDGE as i32, tw + EDGE * 2, th + EDGE * 2);
                let got = net.run(ort::inputs![TensorRef::from_array_view(([1usize, th + EDGE * 2, tw + EDGE * 2, 3], &part.as_raw()[..])).map_err(bad)?]).map_err(bad)?;
                let (shape, px) = got[0].try_extract_tensor::<u8>().map_err(bad)?;
                let k = shape[2] as usize / (tw + EDGE * 2);
                if k == 0 || px.len() != part.as_raw().len() * k * k {
                    bail!("This model gives a picture of an odd size");
                }
                let whole = &mut out.get_or_insert_with(|| (k, RgbImage::new((w * k) as u32, (h * k) as u32))).1;
                let (line, wide) = ((tw + EDGE * 2) * k * 3, w * k * 3);
                let long = tw.min(w - x) * k * 3;
                for r in 0..th.min(h - y) * k {
                    let from = (r + EDGE * k) * line + EDGE * k * 3;
                    let to = (y * k + r) * wide + x * k * 3;
                    whole.as_flat_samples_mut().samples[to..to + long].copy_from_slice(&px[from..from + long]);
                }
            }
        }
        Ok(out.context("no picture")?.1)
    }

    /// in, out, the side of the picture.
    fn inpaint(&mut self, l: &[&str]) -> Result<()> {
        let [from, to] = l else { bail!("Expected an image and a destination") };
        let data = std::fs::read(from)?;
        const N: usize = 512*512;
        if data.len() != 4*N { bail!("Invalid repair buffer"); }
        let mut pixels = vec![0f32;3*N];
        let mut mask = vec![0f32;N];
        for (i,p) in data.chunks_exact(4).enumerate() {
            for c in 0..3 { pixels[c*N+i] = p[c] as f32 / 255.0; }
            mask[i] = if p[3] > 0 { 1.0 } else { 0.0 };
        }
        let net = &mut self.net.as_mut().context("no model")?.1;
        let output = net.run(ort::inputs![
            TensorRef::from_array_view(([1usize,3,512,512],&pixels[..])).map_err(bad)?,
            TensorRef::from_array_view(([1usize,1,512,512],&mask[..])).map_err(bad)?
        ]).map_err(bad)?;
        let (_,v) = output[0].try_extract_tensor::<f32>().map_err(bad)?;
        if v.len()!=3*N || !v.iter().all(|n| n.is_finite()) { bail!("Invalid repair result"); }
        let bytes = (0..N).flat_map(|i| [0,1,2].map(|c| v[c*N+i].round() as u8)).collect::<Vec<_>>();
        std::fs::write(to, bytes)?;
        Ok(())
    }

    fn cut(&mut self, l: &[&str]) -> Result<()> {
        let [from, to, side] = l else { bail!("cut takes 3") };
        let side: usize = side.parse()?;
        let v: Vec<f32> = std::fs::read(from)?.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let net = &mut self.net.as_mut().context("no model")?.1;
        let out = net.run(ort::inputs![TensorRef::from_array_view(([1usize, 3, side, side], &v[..])).map_err(bad)?]).map_err(bad)?;
        let (_, v) = out[0].try_extract_tensor::<f32>().map_err(bad)?;
        std::fs::write(to, v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?;
        Ok(())
    }
}

fn bad<T>(e: ort::Error<T>) -> anyhow::Error {
    anyhow!("{e}")
}

fn session(env: &ort::environment::Environment, model: &[u8]) -> Result<Session> {
    use ort::ep::{cuda::ConvAlgorithmSearch, ArenaExtendStrategy, CUDA};
    let b = Session::builder(env).map_err(bad)?;
    // a quick look for the best way, rather than trying them all for every size
    let mut b = if test() { b } else {
        b.with_execution_providers([CUDA::default().with_conv_algorithm_search(ConvAlgorithmSearch::Heuristic).with_arena_extend_strategy(ArenaExtendStrategy::SameAsRequested).build().error_on_failure()]).map_err(bad)?
    };
    b.commit_from_memory(model).map_err(bad)
}

fn files(dir: &str, ext: &str) -> Result<Vec<PathBuf>> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)?.flatten().map(|e| e.path()).filter(|p| p.is_file() && (ext.is_empty() || p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)))).collect();
    v.sort();
    Ok(v)
}

/// A piece of a picture with what is around it. Past its border it is seen as in a mirror.
fn around(img: &RgbImage, x: i32, y: i32, w: usize, h: usize) -> RgbImage {
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let fold = |v: i32, n: i32| if n < 2 { 0 } else { let v = v.rem_euclid(2 * n - 2); if v < n { v } else { 2 * n - 2 - v } };
    if x >= 0 && y >= 0 && x + w as i32 <= iw && y + h as i32 <= ih {
        return pad(img, x, y, w, h);
    }
    let cols: Vec<usize> = (0..w as i32).map(|c| fold(x + c, iw) as usize * 3).collect();
    let mut out = Vec::with_capacity(w * h * 3);
    for r in 0..h as i32 {
        let row = &img.as_raw()[(fold(y + r, ih) * iw * 3) as usize..][..iw as usize * 3];
        cols.iter().for_each(|c| out.extend_from_slice(&row[*c..c + 3]));
    }
    RgbImage::from_raw(w as u32, h as u32, out).unwrap_or_default()
}

/// A piece of a picture; past its border the last points go on.
fn pad(img: &RgbImage, x: i32, y: i32, w: usize, h: usize) -> RgbImage {
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let src = img.as_raw();
    let mut out = vec![0u8; w * h * 3];
    for (r, line) in out.chunks_exact_mut(w * 3).enumerate() {
        let row = &src[((y + r as i32).clamp(0, ih - 1) * iw * 3) as usize..][..iw as usize * 3];
        let a = (-x).clamp(0, w as i32) as usize;
        let b = (iw - x).clamp(a as i32, w as i32) as usize;
        for px in line[..a * 3].chunks_exact_mut(3) { px.copy_from_slice(&row[..3]); }
        if b > a {
            let s = (x + a as i32) as usize * 3;
            line[a * 3..b * 3].copy_from_slice(&row[s..s + (b - a) * 3]);
        }
        for px in line[b * 3..].chunks_exact_mut(3) { px.copy_from_slice(&row[row.len() - 3..]); }
    }
    RgbImage::from_raw(w as u32, h as u32, out).unwrap_or_default()
}

/// The eight ways a picture can lie: mirrored, upside down, both, and those lying on their side.
fn turned(img: &RgbImage, way: usize) -> RgbImage {
    let mut i = if way >= 4 { imageops::rotate90(&imageops::flip_vertical(img)) } else { img.clone() };
    if way & 1 != 0 { imageops::flip_horizontal_in_place(&mut i); }
    if way & 2 != 0 { imageops::flip_vertical_in_place(&mut i); }
    i
}

fn back(img: &RgbImage, way: usize) -> RgbImage {
    let mut i = img.clone();
    if way & 2 != 0 { imageops::flip_vertical_in_place(&mut i); }
    if way & 1 != 0 { imageops::flip_horizontal_in_place(&mut i); }
    if way >= 4 { imageops::flip_vertical(&imageops::rotate270(&i)) } else { i }
}

/// Writes pictures while the card is on to the next.
struct Writer {
    to: mpsc::SyncSender<(RgbImage, PathBuf)>,
    hands: Vec<std::thread::JoinHandle<Result<()>>>,
}

impl Writer {
    fn new() -> Writer {
        let (to, from) = mpsc::sync_channel::<(RgbImage, PathBuf)>(6);
        let from = std::sync::Arc::new(std::sync::Mutex::new(from));
        let hands = (0..4).map(|_| {
            let from = from.clone();
            std::thread::spawn(move || loop {
                let next = from.lock().map_err(|_| anyhow!("stopped"))?.recv();
                let Ok((img, to)) = next else { return Ok(()) };
                // under another name until it is whole, since the other side counts them
                let half = to.with_extension("part");
                let mut f = std::io::BufWriter::new(std::fs::File::create(&half)?);
                if to.extension().is_some_and(|e| e == "jpg") {
                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, 97).encode_image(&img)?;
                } else {
                    use image::ImageEncoder;
                    image::codecs::png::PngEncoder::new_with_quality(&mut f, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub).write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgb8)?;
                }
                f.flush()?;
                drop(f);
                std::fs::rename(half, to)?;
            })
        }).collect();
        Writer { to, hands }
    }
    fn put(&self, img: RgbImage, to: PathBuf) -> Result<()> {
        self.to.send((img, to)).map_err(|_| anyhow!("The pictures could not be written"))
    }
    fn end(self) -> Result<()> {
        drop(self.to);
        self.hands.into_iter().try_for_each(|h| h.join().map_err(|_| anyhow!("The pictures could not be written"))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_undo_themselves_and_edges_go_on() {
        let img = RgbImage::from_fn(5, 3, |x, y| image::Rgb([x as u8 * 10, y as u8 * 10, 7]));
        for way in 0..8 {
            let t = turned(&img, way);
            assert_eq!(t.dimensions(), if way >= 4 { (3, 5) } else { (5, 3) });
            assert_eq!(back(&t, way), img, "{way}");
        }
        for way in 0..4 {
            assert_eq!(turned(&turned(&img, way), way), img, "{way}");
        }
        let p = pad(&img, -2, -1, 10, 6);
        assert_eq!((p.get_pixel(0, 0), p.get_pixel(3, 2), p.get_pixel(9, 5)), (img.get_pixel(0, 0), img.get_pixel(1, 1), img.get_pixel(4, 2)));
        assert_eq!(pad(&img, 7, 0, 2, 2).get_pixel(1, 1), img.get_pixel(4, 1));
    }
}
