//! What can be done to one picture, or to a few of them together.

use crate::prefs;
use crate::recipe::{number, Step};
use crate::svg::{self, Letters};
use crate::win::{self, Area};
use anyhow::{anyhow, bail, Context, Result};
use image::imageops::{self, FilterType};
use image::{DynamicImage, GenericImageView, GrayAlphaImage, Rgba, RgbaImage};
use rayon::prelude::*;

/// Do one step to a picture. `None` when the step is not about pictures.
/// `name=value` among the words of a step.
pub fn named<'a>(s: &'a Step, name: &str) -> Option<&'a str> {
    s.args.iter().find_map(|a| a.strip_prefix(name)?.strip_prefix('='))
}

pub fn step(img: &DynamicImage, s: &Step) -> Result<Option<DynamicImage>> {
    Ok(Some(match s.verb.as_str() {
        "resize" => resize(img, s)?,
        "rotate" => rotate(img, s.arg(0))?,
        "mirror" => img.fliph(),
        "flip" => img.flipv(),
        "crop" => crop(img, s.arg(0))?,
        "straighten" => straighten(img, s.num_or(0, 0.0) as f32),
        "sticker" => sticker(img, s)?,
        "frame" => frame(img, &Style::read(s)),
        "meme" => over(img, &svg::meme(img.width(), img.height(), s.arg(0), s.arg(1), named(s, "size").and_then(number).unwrap_or(1.0) as f32))?,
        "caption" => caption(img, s.arg(0))?,
        "sharpen" => sharpen(img, s.num_or(0, 60.0) as f32 / 100.0),
        "denoise" => denoise(img, s.num_or(0, 50.0) as f32 / 100.0),
        "auto" => auto(img),
        "gray" => gray(img),
        "sepia" => each(img, |[r, g, b]| {
            let l = 0.3 * r + 0.59 * g + 0.11 * b;
            [l * 1.08 + 0.02, l * 0.93, l * 0.72]
        }),
        "invert" => each(img, |c| c.map(|v| 1.0 - v)),
        "adjust" => adjust(img, &Look::read(s)),
        "background" => background(img, s)?,
        "hide" => match (spots(s, img.width(), img.height()), named(s, "brush")) {
            (v, None) if v.is_empty() => hide(img, if s.arg(0).is_empty() { "faces" } else { s.arg(0) }, covering(s))?,
            (v, brush) => {
                match brush { Some(f) => hide_with(img, &v, &drawn(f, img.dimensions())?, covering(s), coarse(s)), None => cover(img, &v, covering(s)) }
            }
        },
        "scan" => scan(img),
        "round" => round(img, s.num_or(0, 8.0) as f32 / 100.0),
        "stamp" => stamp(img, s)?,
        "print" => print(img, s)?,
        _ => return Ok(None),
    }))
}

pub fn rotate(img: &DynamicImage, how: &str) -> Result<DynamicImage> {
    Ok(match how {
        "" | "right" | "90" => img.rotate90(),
        "left" | "-90" | "270" => img.rotate270(),
        "half" | "180" | "down" => img.rotate180(),
        "mirror" => img.fliph(),
        "flip" => img.flipv(),
        "tall" => if img.width() > img.height() { img.rotate90() } else { img.clone() },
        "wide" => if img.height() > img.width() { img.rotate90() } else { img.clone() },
        d => free_turn(img, number(d).ok_or_else(|| anyhow!("Gyre does not know the direction \"{d}\""))? as f32),
    })
}

/// Turn by any angle on a larger clear picture.
fn free_turn(img: &DynamicImage, deg: f32) -> DynamicImage {
    let (s, c) = deg.to_radians().sin_cos();
    let (w, h) = (img.width() as f32, img.height() as f32);
    let (nw, nh) = ((w * c.abs() + h * s.abs()).round(), (w * s.abs() + h * c.abs()).round());
    turned(img, s, c, nw as u32, nh as u32, 1.0)
}

/// Turn a little and zoom in, so no empty corner shows.
/// Sine, cosine and zoom of a straightened picture.
pub fn leaning(deg: f32, w: f32, h: f32) -> (f32, f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    let zoom = ((w * c.abs() + h * s.abs()) / w).max((w * s.abs() + h * c.abs()) / h);
    // the outermost pixels are mixed with nothing, so look a pixel further in
    (s, c, zoom * (1.0 + 3.0 / w.min(h).max(8.0)))
}

pub fn straighten(img: &DynamicImage, deg: f32) -> DynamicImage {
    let (s, c, zoom) = leaning(deg, img.width() as f32, img.height() as f32);
    let out = turned(img, s, c, img.width(), img.height(), zoom);
    if img.color().has_alpha() { out } else { DynamicImage::ImageRgb8(out.to_rgb8()) }
}

fn turned(img: &DynamicImage, s: f32, c: f32, nw: u32, nh: u32, zoom: f32) -> DynamicImage {
    let src = img.to_rgba8();
    let (cx, cy, ox, oy) = (src.width() as f32 / 2.0, src.height() as f32 / 2.0, nw as f32 / 2.0, nh as f32 / 2.0);
    fill(nw, nh, |x, y| {
        let (dx, dy) = ((x as f32 + 0.5 - ox) / zoom, (y as f32 + 0.5 - oy) / zoom);
        sample(&src, dx * c + dy * s + cx - 0.5, -dx * s + dy * c + cy - 0.5)
    })
}

/// Colour between pixels; clear outside the picture.
fn sample(img: &RgbaImage, x: f32, y: f32) -> [u8; 4] {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let mut sum = [0f32; 4];
    for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let (px, py) = (x0 as i64 + dx, y0 as i64 + dy);
        if px < 0 || py < 0 || px >= img.width() as i64 || py >= img.height() as i64 {
            continue;
        }
        let p = img.get_pixel(px as u32, py as u32).0;
        let a = p[3] as f32 * k;
        for i in 0..3 {
            sum[i] += p[i] as f32 * a;
        }
        sum[3] += a;
    }
    if sum[3] < 0.5 {
        return [0; 4];
    }
    [(sum[0] / sum[3]).round() as u8, (sum[1] / sum[3]).round() as u8, (sum[2] / sum[3]).round() as u8, sum[3].round() as u8]
}

/// Make a picture from a function, on every core.
fn fill(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4] + Sync) -> DynamicImage {
    let mut out = RgbaImage::new(w.max(1), h.max(1));
    let row = out.width() as usize * 4;
    out.as_mut().par_chunks_exact_mut(row).enumerate().for_each(|(y, line)| {
        for (x, p) in line.chunks_exact_mut(4).enumerate() {
            p.copy_from_slice(&f(x as u32, y as u32));
        }
    });
    DynamicImage::ImageRgba8(out)
}

fn each(img: &DynamicImage, f: impl Fn([f32; 3]) -> [f32; 3] + Sync) -> DynamicImage {
    let mut px = img.to_rgba8();
    px.as_mut().par_chunks_exact_mut(4).for_each(|p| {
        let c = f([p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]);
        for i in 0..3 {
            p[i] = (c[i].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    });
    like(img, px)
}

/// Keep a picture without see-through parts that way.
fn like(img: &DynamicImage, px: RgbaImage) -> DynamicImage {
    if img.color().has_alpha() { DynamicImage::ImageRgba8(px) } else { DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(px).to_rgb8()) }
}

// ---------- size ----------

/// `50%`, `2x`, `1920` (longest side), `800x600` (fit), `x720` (height), `10x15cm` (print, 300 dots per inch).
pub fn size_for(w: u32, h: u32, how: &str, exact: bool) -> Result<(u32, u32)> {
    let bad = || anyhow!("\"{how}\" is not a size");
    let how = how.trim().to_ascii_lowercase();
    let by = |k: f64| (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1));
    let to = if let Some(p) = how.strip_suffix('%') {
        by(number(p).ok_or_else(bad)? / 100.0)
    } else if let Some(k) = how.strip_suffix('x').filter(|k| number(k).is_some_and(|n| n <= 16.0)) {
        by(number(k).ok_or_else(bad)?)
    } else if let Some((a, b)) = how.trim_end_matches("cm").split_once('x') {
        let print = how.ends_with("cm");
        let n = |t: &str| -> Result<Option<f64>> { if t.is_empty() { Ok(None) } else { number(t).map(|v| if print { v / 2.54 * 300.0 } else { v }).map(Some).ok_or_else(bad) } };
        match (n(a)?, n(b)?) {
            (Some(a), Some(b)) if exact => (a.round() as u32, b.round() as u32),
            (Some(a), Some(b)) => {
                // a print of a tall photo is tall
                let (a, b) = if print && (w > h) != (a > b) { (b, a) } else { (a, b) };
                by((a / w as f64).min(b / h as f64))
            }
            (Some(a), None) => by(a / w as f64),
            (None, Some(b)) => by(b / h as f64),
            _ => return Err(bad()),
        }
    } else {
        by(number(&how).ok_or_else(bad)? / w.max(h) as f64)
    };
    if to.0 as u64 * to.1 as u64 > 400_000_000 || to.0 == 0 || to.1 == 0 {
        bail!("That size is too large");
    }
    Ok(to)
}

fn resize(img: &DynamicImage, s: &Step) -> Result<DynamicImage> {
    let how = into(s);
    let (w, h) = size_for(img.width(), img.height(), s.arg(0), !how.is_empty())?;
    if s.has("max") && (w > img.width() || h > img.height()) {
        return Ok(img.clone());
    }
    Ok(sized(img, w, h, how, behind(s), true).0)
}

/// What a `resize` does when the new size has another shape: `stretch`, `fill` cuts the edges off, `pad` adds a background.
/// Without one of these the picture keeps its shape and fits inside.
pub fn into(s: &Step) -> &'static str {
    ["stretch", "fill", "pad"].into_iter().find(|w| s.has(w)).unwrap_or("")
}
/// The background of `pad`: `back=blur`, `black`, `white`, `clear` or a colour such as `#f2323a`.
pub fn behind(s: &Step) -> &str {
    s.args.iter().find_map(|a| a.strip_prefix("back=")).unwrap_or("blur")
}

/// Bring a picture to this size. Also says where all of it is in the new one, as parts of its width and height.
pub fn sized(img: &DynamicImage, w: u32, h: u32, how: &str, back: &str, people: bool) -> (DynamicImage, [f32; 4]) {
    let whole = [0.0, 0.0, 1.0, 1.0];
    let (iw, ih, shape) = (img.width() as f32, img.height() as f32, w as f32 / h as f32);
    match how {
        "fill" => {
            let (x, y, cw, ch) = around(img, shape, people);
            let (kw, kh) = (cw as f32, ch as f32);
            (img.crop_imm(x, y, cw, ch).resize_exact(w, h, FilterType::Lanczos3), [-(x as f32) / kw, -(y as f32) / kh, iw / kw, ih / kh])
        }
        "pad" => {
            let k = (w as f32 / iw).min(h as f32 / ih);
            let (pw, ph) = (((iw * k).round() as u32).clamp(1, w), ((ih * k).round() as u32).clamp(1, h));
            let small = img.resize_exact(pw, ph, FilterType::Lanczos3);
            if (pw, ph) == (w, h) { return (small, whole); }
            let (x, y) = ((w - pw) / 2, (h - ph) / 2);
            let flat = match back { "black" => Some([0.0; 3]), "white" => Some([1.0; 3]), b => colour(b) };
            let mut all = match flat {
                Some(c) => RgbaImage::from_pixel(w, h, Rgba([(c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8, 255])),
                None if back == "clear" => RgbaImage::new(w, h),
                None => {
                    let mut b = blurred(img, w, h, 5.0);
                    b.pixels_mut().for_each(|p| *p = Rgba([(p[0] as f32 * 0.8) as u8, (p[1] as f32 * 0.8) as u8, (p[2] as f32 * 0.8) as u8, 255]));
                    b
                }
            };
            imageops::overlay(&mut all, &small.to_rgba8(), x as i64, y as i64);
            let at = [x as f32 / w as f32, y as f32 / h as f32, pw as f32 / w as f32, ph as f32 / h as f32];
            let all = DynamicImage::ImageRgba8(all);
            (if back == "clear" { all } else { DynamicImage::ImageRgb8(all.to_rgb8()) }, at)
        }
        _ => (img.resize_exact(w, h, FilterType::Lanczos3), whole),
    }
}

// ---------- cropping ----------

/// Where to cut: `square`, `16:9`, `circle`, `trim`, or `x,y,w,h` in pixels or percent.
pub fn crop(img: &DynamicImage, how: &str) -> Result<DynamicImage> {
    let (w, h) = img.dimensions();
    match how {
        "" | "square" => return Ok(cut_around(img, 1.0)),
        "circle" => {
            let sq = cut_around(img, 1.0);
            return Ok(round(&sq, 0.5));
        }
        "trim" => return Ok(trim(img)),
        _ => {}
    }
    if let Some((a, b)) = how.split_once(':').or_else(|| how.split_once('/')) {
        let (a, b) = (number(a).unwrap_or(0.0), number(b).unwrap_or(0.0));
        if a <= 0.0 || b <= 0.0 {
            bail!("\"{how}\" is not a shape");
        }
        return Ok(cut_around(img, (a / b) as f32));
    }
    let v: Vec<&str> = how.split(',').collect();
    let [x, y, cw, ch] = v[..] else { bail!("\"{how}\" is not a way to crop") };
    let get = |t: &str, all: u32| -> Result<i64> {
        let n = number(t).ok_or_else(|| anyhow!("\"{how}\" is not a way to crop"))?;
        Ok(if t.ends_with('%') { n / 100.0 * all as f64 } else { n }.round() as i64)
    };
    let (x, y, cw, ch) = (get(x, w)?.clamp(0, w as i64 - 1), get(y, h)?.clamp(0, h as i64 - 1), get(cw, w)?.max(1), get(ch, h)?.max(1));
    Ok(img.crop_imm(x as u32, y as u32, cw.min(w as i64 - x) as u32, ch.min(h as i64 - y) as u32))
}

/// The faces in a picture, looked for in a small copy so it takes no time.
fn faces(img: &DynamicImage) -> Vec<Area> {
    let k = (img.width().max(img.height()) as f32 / 900.0).max(1.0);
    let small = if k > 1.0 { img.thumbnail((img.width() as f32 / k) as u32, (img.height() as f32 / k) as u32) } else { img.clone() };
    win::faces(&small).unwrap_or_default().into_iter().map(|a| Area { x: a.x * k, y: a.y * k, w: a.w * k, h: a.h * k }).collect()
}

/// The largest part of this shape that keeps the people in it.
fn cut_around(img: &DynamicImage, shape: f32) -> DynamicImage {
    let (x, y, w, h) = around(img, shape, true);
    img.crop_imm(x, y, w, h)
}
/// Where that part is. Without looking for people it is the middle, a little higher in a tall photo, where faces are.
fn around(img: &DynamicImage, shape: f32, people: bool) -> (u32, u32, u32, u32) {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let (cw, ch) = if w / h > shape { ((h * shape).round().max(1.0), h) } else { (w, (w / shape).round().max(1.0)) };
    // nothing is lost when the shape is nearly right already
    let f = if people && (w - cw > w * 0.04 || h - ch > h * 0.04) { faces(img) } else { vec![] };
    let big = f.iter().map(|a| a.w).fold(0.0, f32::max);
    // small faces far behind do not count
    let f: Vec<&Area> = f.iter().filter(|a| a.w > big * 0.4).collect();
    let (x, y) = if f.is_empty() {
        ((w - cw) / 2.0, (h - ch) * if people { 0.42 } else { 0.5 })
    } else {
        let (l, r) = (f.iter().map(|a| a.x).fold(f32::MAX, f32::min), f.iter().map(|a| a.x + a.w).fold(0.0, f32::max));
        let (t, b) = (f.iter().map(|a| a.y).fold(f32::MAX, f32::min), f.iter().map(|a| a.y + a.h).fold(0.0, f32::max));
        (((l + r) / 2.0 - cw / 2.0).clamp(0.0, w - cw), ((t + b) / 2.0 - ch * 0.42).clamp(0.0, h - ch))
    };
    (x as u32, y as u32, cw as u32, ch as u32)
}

/// A print at 300 dots per inch: `print 10x15cm`, or `print 3.5x4.5cm sheet` for as many as fit on a 10 x 15 card.
/// `head` makes the face as large as passport offices want it.
fn print(img: &DynamicImage, s: &Step) -> Result<DynamicImage> {
    let inch = s.arg(0).ends_with("in");
    let t = s.arg(0).trim_end_matches("cm").trim_end_matches("in");
    let (a, b) = t.split_once('x').and_then(|(a, b)| Some((number(a)?, number(b)?))).filter(|(a, b)| (0.5..=120.0).contains(a) && (0.5..=120.0).contains(b)).ok_or_else(|| anyhow!("Say the size of the print, such as 10x15cm"))?;
    let px = |v: f64| (v / if inch { 1.0 } else { 2.54 } * 300.0).round() as u32;
    let head = s.has("head");
    // a wide picture makes a wide print, but a passport photo always stands
    let (w, h) = if !head && (img.width() > img.height()) != (a > b) { (px(b), px(a)) } else { (px(a), px(b)) };
    let shape = w as f32 / h as f32;
    let one = match if head { faces(img).into_iter().max_by(|a, b| a.w.total_cmp(&b.w)) } else { None } {
        Some(f) => {
            // from the chin to the top of the hair is about a third more than what the finder calls a face
            let tall = (f.h * 1.36 / 0.75).min(img.height() as f32).min(img.width() as f32 / shape);
            let (cw, ch) = (tall * shape, tall);
            let (x, y) = ((f.x + f.w / 2.0 - cw / 2.0).clamp(0.0, img.width() as f32 - cw), (f.y + f.h / 2.0 - ch * 0.5).clamp(0.0, img.height() as f32 - ch));
            img.crop_imm(x as u32, y as u32, cw as u32, ch as u32)
        }
        None => cut_around(img, shape),
    }.resize_exact(w, h, FilterType::Lanczos3);
    if !s.has("sheet") { return Ok(one); }
    // a card from any photo shop, with a thin gray line to cut along
    let (sw, sh) = if inch { (px(6.0), px(4.0)) } else { (px(15.0), px(10.0)) };
    let gap = 24;
    let fit = |sw: u32, sh: u32| ((sw - gap) / (w + gap), (sh - gap) / (h + gap));
    let (sw, sh) = if fit(sh, sw).0 * fit(sh, sw).1 > fit(sw, sh).0 * fit(sw, sh).1 { (sh, sw) } else { (sw, sh) };
    let (cols, rows) = fit(sw, sh);
    if cols * rows == 0 { bail!("This print is too large for a sheet") }
    let mut o = image::RgbImage::from_pixel(sw, sh, image::Rgb([255; 3]));
    let small = crate::pic::over_white(&one);
    let (x0, y0) = ((sw - cols * (w + gap) + gap) / 2, (sh - rows * (h + gap) + gap) / 2);
    for r in 0..rows {
        for c in 0..cols {
            let (x, y) = (x0 + c * (w + gap), y0 + r * (h + gap));
            for (px, py) in (x - 1..=x + w).flat_map(|px| [(px, y - 1), (px, y + h)]).chain((y - 1..=y + h).flat_map(|py| [(x - 1, py), (x + w, py)])) { o.put_pixel(px, py, image::Rgb([200; 3])); }
            imageops::replace(&mut o, &small, x as i64, y as i64);
        }
    }
    Ok(DynamicImage::ImageRgb8(o))
}

/// Words or a logo on top: `stamp text "© Yume" at=bottom-right size=30 clear=70 colour=#fff`, `stamp picture logo.png`.
/// Words with no place go all over the picture, so nobody can cut them off.
pub fn stamp(img: &DynamicImage, s: &Step) -> Result<DynamicImage> {
    let opt = |k: &str| s.args.iter().find_map(|a| a.strip_prefix(&format!("{k}=")));
    let (w, h) = (img.width() as f32, img.height() as f32);
    let at = opt("at").unwrap_or_default();
    let clear = opt("clear").and_then(number).map(|v| (v as f32 / 100.0).clamp(0.02, 1.0));
    let size = opt("size").and_then(number).map(|v| (v as f32 / 100.0).clamp(0.02, 1.0));
    // a little room to the edge, the same on both sides
    let edge = w.min(h) * 0.035;
    let spot = |tw: f32, th: f32, at: &str| {
        let x = if at.contains("left") { edge } else if at.contains("right") { w - edge - tw } else { (w - tw) / 2.0 };
        let y = if at.contains("top") { edge } else if at.contains("bottom") { h - edge - th } else { (h - th) / 2.0 };
        (x, y)
    };
    if s.arg(0) == "picture" {
        let top = crate::pic::open(std::path::Path::new(s.arg(1))).map_err(|_| anyhow!("The picture for the stamp is not there"))?.to_rgba8();
        let tw = (w * size.unwrap_or(0.22)).max(1.0);
        let th = tw * top.height() as f32 / top.width().max(1) as f32;
        let (tw, th) = if th > h * 0.9 { (tw * h * 0.9 / th, h * 0.9) } else { (tw, th) };
        let mut top = imageops::resize(&top, tw.round().max(1.0) as u32, th.round().max(1.0) as u32, FilterType::Lanczos3);
        let o = clear.unwrap_or(0.9);
        top.pixels_mut().for_each(|p| p[3] = (p[3] as f32 * o) as u8);
        let (x, y) = spot(tw, th, if at.is_empty() { "bottom right" } else { at });
        let mut px = img.to_rgba8();
        imageops::overlay(&mut px, &top, x as i64, y as i64);
        return Ok(like(img, px));
    }
    let t = if s.arg(0) == "text" { s.arg(1) } else { s.arg(0) };
    if t.trim().is_empty() { bail!("Say what to write on the picture") }
    let fill = opt("colour").and_then(colour).map_or("#fff".into(), |c| { let c = c.map(|v| (v * 255.0) as u8); format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) });
    let mut l = Letters { font: opt("font").unwrap_or("Segoe UI").into(), size: 100.0, weight: 600, fill, edge: None };
    let wide = l.width(t).max(1.0);
    let mut o = svg::open(img.width(), img.height());
    if at.is_empty() || at == "all" {
        // rows that lean, each a little further than the one above
        l.size = (100.0 * w.max(h) * size.unwrap_or(0.24) / wide).clamp(8.0, w.max(h) * 0.12);
        let (step_x, step_y) = (l.width(t) + l.size * 2.4, l.size * 3.6);
        let reach = (w * w + h * h).sqrt() / 2.0 + step_x;
        l.edge = Some(("#000".into(), l.size * 0.05));
        o += &format!("<g opacity=\"{}\" transform=\"translate({} {}) rotate(-28)\">", clear.unwrap_or(0.24), w / 2.0, h / 2.0);
        let mut y = -reach;
        let mut row = 0;
        while y < reach {
            let mut x = -reach - if row % 2 == 1 { step_x / 2.0 } else { 0.0 };
            while x < reach { o += &l.lines(&[t.to_string()], x, y, "start"); x += step_x; }
            y += step_y;
            row += 1;
        }
        o += "</g>";
    } else {
        l.size = (100.0 * w * size.unwrap_or(0.3) / wide).clamp(8.0, h * 0.3).min(w.min(h) * if size.is_some() { 1.0 } else { 0.055 });
        l.edge = Some(("#000".into(), l.size * 0.09));
        let (x, y) = spot(l.width(t), l.size * svg::LINE, at);
        o += &format!("<g opacity=\"{}\">{}</g>", clear.unwrap_or(0.85), l.lines(&[t.to_string()], x, y, "start"));
    }
    over(img, &(o + "</svg>"))
}

/// Cut away an even border.
pub fn trim(img: &DynamicImage) -> DynamicImage {
    let px = img.to_rgba8();
    let (w, h) = px.dimensions();
    let c = px.get_pixel(0, 0).0;
    let same = |x: u32, y: u32| {
        let p = px.get_pixel(x, y).0;
        (p[3] < 8 && c[3] < 8) || p.iter().zip(c).all(|(a, b)| a.abs_diff(b) < 14)
    };
    let row = |y: u32| (0..w).all(|x| same(x, y));
    let col = |x: u32| (0..h).all(|y| same(x, y));
    let top = (0..h).take_while(|&y| row(y)).count() as u32;
    if top == h {
        return img.clone();
    }
    let low = (0..h).rev().take_while(|&y| row(y)).count() as u32;
    let left = (0..w).take_while(|&x| col(x)).count() as u32;
    let right = (0..w).rev().take_while(|&x| col(x)).count() as u32;
    img.crop_imm(left, top, w - left - right, h - top - low)
}

/// Distance to the edge of a rounded box around the middle; negative inside.
fn round_box(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let (qx, qy) = (x.abs() - hw + r, y.abs() - hh + r);
    qx.max(qy).min(0.0) + (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() - r
}

/// Round the corners. `share` is the radius as a share of the shorter side.
pub fn round(img: &DynamicImage, share: f32) -> DynamicImage {
    let mut px = img.to_rgba8();
    let (w, h) = (px.width() as f32, px.height() as f32);
    let r = w.min(h) * share.clamp(0.0, 0.5);
    for (x, y, p) in px.enumerate_pixels_mut() {
        let d = round_box(x as f32 + 0.5 - w / 2.0, y as f32 + 0.5 - h / 2.0, w / 2.0, h / 2.0, r);
        p[3] = (p[3] as f32 * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
    }
    DynamicImage::ImageRgba8(px)
}

// ---------- frame ----------

/// A picture on a background, with room around it.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    /// `auto`, `dark`, `glow`, `blur`, `white`, `clear`, a colour, or two colours as `#aabbcc-#ddeeff`.
    pub back: String,
    /// Room around the picture and corner radius, as shares of its shorter side.
    pub pad: f32,
    pub radius: f32,
    pub shadow: f32,
    /// `plain`, `window`, `polaroid` or `border`.
    pub kind: String,
    /// The shape of the whole, such as 16:9.
    pub shape: Option<f32>,
    /// Leave the place of the picture clear, for a video underneath.
    pub hole: bool,
}

/// Where the parts of a frame go.
struct Place {
    size: (f32, f32),
    pad: f32,
    bar: f32,
    left: f32,
    top: f32,
}

fn place(w: f32, h: f32, st: &Style) -> Place {
    let short = w.min(h);
    let pad = (short * st.pad).round();
    let bar = if st.kind == "window" { (short * 0.052).max(18.0).min(w * 0.09).round() } else { 0.0 };
    let foot = if st.kind == "polaroid" { (short * 0.2).round() } else { pad };
    let (mut fw, mut fh) = (w + pad * 2.0, h + bar + pad + foot);
    let own = h + bar + pad + foot;
    if let Some(s) = st.shape {
        if fw / fh > s { fh = (fw / s).round() } else { fw = (fh * s).round() }
    }
    let (left, top) = (((fw - w) / 2.0).round(), (pad + (fh - own) / 2.0).round());
    Place { size: (fw, fh), pad, bar, left, top }
}

/// The size of a framed picture, and where the picture lies in it.
pub fn frame_place(w: u32, h: u32, st: &Style) -> (u32, u32, u32, u32) {
    let p = place(w as f32, h as f32, st);
    (p.size.0 as u32, p.size.1 as u32, p.left as u32, (p.top + p.bar) as u32)
}

impl Default for Style {
    fn default() -> Self {
        Style { back: "auto".into(), pad: 0.09, radius: 0.025, shadow: 0.5, kind: "plain".into(), shape: None, hole: false }
    }
}

impl Style {
    /// The words `read` takes.
    pub fn words(&self) -> Vec<String> {
        let mut v = vec![format!("back={}", self.back), format!("pad={:.1}", self.pad * 100.0), format!("radius={:.1}", self.radius * 100.0), format!("shadow={:.0}", self.shadow * 100.0), format!("kind={}", self.kind)];
        v.extend(self.shape.map(|s| format!("shape={s:.4}:1")));
        v
    }
    /// `frame soft`, `frame window`, or `frame back=#112233-#445566 pad=12 radius=4 shadow=60 shape=16:9`.
    pub fn read(s: &Step) -> Style {
        let mut o = Style::default();
        for a in &s.args {
            match a.as_str() {
                "screenshot" => {
                    o.kind = "window".into();
                    o.back = "#47337b-#e47765".into();
                    o.pad = 0.125;
                    o.shadow = 0.68;
                }
                "soft" => {}
                "dark" | "glow" | "blur" => o.back = a.clone(),
                "white" => {
                    o.back = "white".into();
                    o.shadow = 0.35;
                }
                "clear" => {
                    o.back = "clear".into();
                    o.pad = 0.07;
                }
                "window" => o.kind = "window".into(),
                "border" => {
                    o = Style { back: "#ffffff".into(), pad: 0.04, radius: 0.0, shadow: 0.0, kind: "border".into(), shape: None, hole: false };
                }
                "polaroid" => o = Style { back: "#ffffff".into(), pad: 0.055, radius: 0.0, shadow: 0.0, kind: "polaroid".into(), shape: None, hole: false },
                a => {
                    if let Some((k, v)) = a.split_once('=') {
                        let n = number(v).unwrap_or(0.0) as f32 / 100.0;
                        match k {
                            "back" => o.back = v.into(),
                            "pad" => o.pad = n.clamp(0.0, 1.0),
                            "radius" => o.radius = n.clamp(0.0, 0.5),
                            "shadow" => o.shadow = n.clamp(0.0, 1.0),
                            "kind" => o.kind = v.into(),
                            "shape" => o.shape = v.split_once(':').and_then(|(a, b)| Some((number(a)? / number(b)?) as f32)).filter(|v| v.is_finite() && *v > 0.05),
                            _ => {}
                        }
                    }
                }
            }
        }
        o
    }
}

pub fn colour(s: &str) -> Option<[f32; 3]> {
    let h = s.trim().trim_start_matches('#');
    let h = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
    let v = u32::from_str_radix(&h, 16).ok().filter(|_| h.len() == 6)?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8].map(|c| c as f32 / 255.0))
}

/// Two colours that suit a picture: its own strongest colour, and a neighbour of it.
pub fn own_colours(img: &DynamicImage) -> ([f32; 3], [f32; 3]) {
    let small = img.thumbnail(48, 48).to_rgba8();
    let mut bins = [[0f32; 4]; 12];
    for p in small.pixels().filter(|p| p[3] > 100) {
        let (h, s, v) = hsv([p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]);
        let k = s * v + 0.002;
        let b = &mut bins[((h * 12.0) as usize).min(11)];
        b[0] += h * k;
        b[1] += s * k;
        b[3] += k;
    }
    let best = bins.iter().max_by(|a, b| a[3].total_cmp(&b[3])).copied().unwrap_or([0.6, 0.0, 0.0, 1.0]);
    let (h, s) = (best[0] / best[3].max(1e-6), (best[1] / best[3].max(1e-6)).clamp(0.0, 0.72));
    // gray pictures get a quiet blue
    let (h, s) = if s < 0.12 { (0.61, 0.28) } else { (h, s.max(0.3)) };
    // warm colours move towards pink, never towards brown
    let turn = if h < 0.2 || h > 0.86 { -0.11 } else { 0.09 };
    (rgb(h, s * 0.62, 0.96), rgb((h + turn).rem_euclid(1.0), s, 0.7))
}

pub fn hsv([r, g, b]: [f32; 3]) -> (f32, f32, f32) {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0.0 { 0.0 } else if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h / 6.0, if max == 0.0 { 0.0 } else { d / max }, max)
}
pub fn rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + h * 6.0) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    })
}

fn blurred(img: &DynamicImage, w: u32, h: u32, soft: f32) -> RgbaImage {
    let k = (160.0 / w.max(h) as f32).min(1.0);
    let small = img.resize_to_fill(((w as f32 * k) as u32).max(2), ((h as f32 * k) as u32).max(2), FilterType::Triangle).to_rgba8();
    let small = imageops::blur(&small, soft);
    imageops::resize(&small, w, h, FilterType::CatmullRom)
}

pub fn frame(img: &DynamicImage, st: &Style) -> DynamicImage {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let short = w.min(h);
    let Place { size: (fw, fh), pad, bar, left, top } = place(w, h, st);
    let r = short * st.radius;
    let (hw, hh) = (w / 2.0, (h + bar) / 2.0);
    let (cx, cy) = (left + hw, top + hh);
    let src = img.to_rgba8();
    let clear = st.back == "clear";
    let flat = colour(&st.back).or((st.back == "white").then_some([0.965, 0.968, 0.975]));
    let two = st.back.split_once('-').and_then(|(a, b)| Some((colour(a)?, colour(b)?)));
    let own = own_colours(img);
    let blur = (st.back == "blur").then(|| blurred(img, fw as u32, fh as u32, 5.0));
    let glow = (st.back == "glow").then(|| blurred(img, fw as u32, fh as u32, 14.0));
    let spread = (short * 0.055).max(4.0);
    fill(fw as u32, fh as u32, |x, y| {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        // a fine noise so wide gradients have no steps
        let n = ((x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177) >> 24) as f32 / 255.0 - 0.5;
        let t = (px / fw * 0.55 + py / fh * 0.45).clamp(0.0, 1.0);
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
        let mut c = if let Some(b) = &blur {
            let p = b.get_pixel(x, y).0;
            [0, 1, 2].map(|i| p[i] as f32 / 255.0 * 0.8)
        } else if let Some(b) = &glow {
            let p = b.get_pixel(x, y).0;
            let d = round_box(px - cx, py - cy, hw, hh, r).max(0.0);
            let k = (-d / (pad.max(8.0) * 0.55)).exp();
            [0, 1, 2].map(|i| 0.035 + p[i] as f32 / 255.0 * k * 1.05)
        } else if let Some(c) = flat {
            c
        } else if let Some((a, b)) = two {
            mix(a, b, t)
        } else if st.back == "dark" {
            let d = ((px / fw - 0.3).powi(2) + (py / fh - 0.1).powi(2)).sqrt();
            mix([0.135, 0.14, 0.155], [0.045, 0.047, 0.055], d.min(1.0))
        } else {
            mix(own.0, own.1, t * t * (3.0 - 2.0 * t))
        };
        c = c.map(|v| v + n / 255.0 * 1.6);
        let mut a = if clear { 0.0 } else { 1.0 };
        if st.shadow > 0.0 {
            let d = round_box(px - cx, py - cy - spread * 0.55, hw - spread * 0.3, hh - spread * 0.3, r + spread * 0.5);
            let k = 1.0 / (1.0 + (d / (spread * 0.42)).exp()) * st.shadow;
            // and a thin one right under it, so it sits on the page
            let d2 = round_box(px - cx, py - cy - spread * 0.08, hw, hh, r);
            let k = 1.0 - (1.0 - k) * (1.0 - (-d2.max(0.0) / (spread * 0.14)).exp() * st.shadow * 0.35);
            if clear {
                c = [0.0; 3];
                a = k;
            } else {
                c = c.map(|v| v * (1.0 - k * 0.86));
            }
        }
        let inside = (0.5 - round_box(px - cx, py - cy, hw, hh, r)).clamp(0.0, 1.0);
        if inside > 0.0 {
            let (ix, iy) = (px - left, py - top - bar);
            let (over, oa) = if iy < 0.0 {
                let mut b = [0.93, 0.935, 0.945];
                for (i, dot) in [[1.0, 0.37, 0.34], [1.0, 0.74, 0.18], [0.16, 0.79, 0.25]].into_iter().enumerate() {
                    let d = ((ix - bar * (0.62 + i as f32 * 0.52)).powi(2) + (iy + bar / 2.0).powi(2)).sqrt() - bar * 0.155;
                    b = mix(b, dot, (0.5 - d).clamp(0.0, 1.0));
                }
                (b, 1.0)
            } else {
                let p = src.get_pixel((ix as u32).min(src.width() - 1), (iy as u32).min(src.height() - 1)).0;
                ([p[0], p[1], p[2]].map(|v| v as f32 / 255.0), p[3] as f32 / 255.0)
            };
            if st.hole && iy >= 0.0 {
                a *= 1.0 - inside;
            }
            let k = if st.hole && iy >= 0.0 { 0.0 } else { inside * oa };
            let sum = k + a * (1.0 - k);
            if sum > 0.0 {
                c = [0, 1, 2].map(|i| (over[i] * k + c[i] * a * (1.0 - k)) / sum);
            }
            a = sum;
        }
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        [b(c[0]), b(c[1]), b(c[2]), b(a)]
    })
    .pipe(|i| if clear || st.hole { i } else { DynamicImage::ImageRgb8(i.to_rgb8()) })
}

trait Pipe: Sized {
    fn pipe<T>(self, f: impl FnOnce(Self) -> T) -> T {
        f(self)
    }
}
impl Pipe for DynamicImage {}

// ---------- words ----------

/// Where a drawing of one shape goes on a picture of another: whole, and in the middle.
pub fn over_place(top: (u32, u32), w: u32, h: u32) -> (u32, u32, u32, u32) {
    let (a, b) = (top.0.max(1) as f32 / top.1.max(1) as f32, w as f32 / h as f32);
    // the same shape, give or take a rounded pixel
    if (a / b - 1.0).abs() < 0.02 { return (0, 0, w, h); }
    let (tw, th) = if a > b { (w, ((w as f32 / a).round() as u32).max(1)) } else { (((h as f32 * a).round() as u32).max(1), h) };
    ((w - tw) / 2, (h - th) / 2, tw, th)
}

/// Draw an SVG of the same size on top.
pub fn over(img: &DynamicImage, svg: &str) -> Result<DynamicImage> {
    let top = svg::draw(svg, img.width(), img.height())?;
    let mut px = img.to_rgba8();
    imageops::overlay(&mut px, &top, 0, 0);
    Ok(like(img, px))
}

/// A white band above the picture with words in it.
pub fn caption(img: &DynamicImage, text: &str) -> Result<DynamicImage> {
    let (w, h) = img.dimensions();
    let l = Letters { font: "Arial".into(), size: (w as f32 / 14.0).max(9.0), weight: 700, fill: "#111".into(), edge: None };
    let lines = l.even(text, w as f32 * 0.92);
    let band = (lines.len() as f32 * l.size * svg::LINE + l.size * 0.9).ceil() as u32;
    let s = format!("{}<rect width=\"{w}\" height=\"{band}\" fill=\"#fff\"/>{}</svg>", svg::open(w, band), l.lines(&lines, w as f32 / 2.0, l.size * 0.4, "middle"));
    let mut out = RgbaImage::new(w, h + band);
    imageops::replace(&mut out, &svg::draw(&s, w, band)?, 0, 0);
    imageops::replace(&mut out, &img.to_rgba8(), 0, band as i64);
    Ok(like(img, out))
}

// ---------- light and colour ----------

fn gray(img: &DynamicImage) -> DynamicImage {
    each(img, |[r, g, b]| [0.2126 * r + 0.7152 * g + 0.0722 * b; 3])
}

/// The sliders of the editor, each from -100 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Look {
    pub light: f32,
    pub contrast: f32,
    pub colour: f32,
    pub warmth: f32,
    pub shadows: f32,
    pub highlights: f32,
    pub fade: f32,
    pub vignette: f32,
}

impl Look {
    /// The words `read` takes.
    pub fn words(&self) -> Vec<String> {
        [("light", self.light), ("contrast", self.contrast), ("colour", self.colour), ("warmth", self.warmth), ("shadows", self.shadows), ("highlights", self.highlights), ("fade", self.fade), ("vignette", self.vignette)].iter().filter(|v| v.1 != 0.0).map(|(k, v)| format!("{k}={v:.0}")).collect()
    }
    /// `adjust light=10 contrast=20`.
    pub fn read(s: &Step) -> Look {
        let mut o = Look::default();
        for (k, v) in s.args.iter().filter_map(|a| a.split_once('=')) {
            let v = number(v).unwrap_or(0.0) as f32;
            match k {
                "light" => o.light = v,
                "contrast" => o.contrast = v,
                "colour" | "color" => o.colour = v,
                "warmth" => o.warmth = v,
                "shadows" => o.shadows = v,
                "highlights" => o.highlights = v,
                "fade" => o.fade = v,
                "vignette" => o.vignette = v,
                _ => {}
            }
        }
        o
    }
    pub fn at(&self, c: [f32; 3]) -> [f32; 3] {
        let k = |v: f32| v / 100.0;
        let mut c = c.map(|v| v * 2f32.powf(k(self.light) * 1.1));
        c[0] *= 1.0 + k(self.warmth) * 0.16;
        c[2] *= 1.0 - k(self.warmth) * 0.16;
        let l = (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]).clamp(0.0, 1.0);
        let lift = k(self.shadows) * 0.42 * (1.0 - l).powi(3) * (l * 4.0).min(1.0) + k(self.highlights) * 0.36 * l.powi(3);
        let s = 1.0 + k(self.colour) * if self.colour > 0.0 { 0.9 } else { 1.0 };
        let con = if self.contrast > 0.0 { 1.0 + k(self.contrast) * 0.9 } else { 1.0 + k(self.contrast) * 0.7 };
        c = c.map(|v| {
            let v = l + (v - l) * s + lift;
            let v = 0.5 + (v - 0.5) * con;
            v + (0.5 - v) * 0.3 * k(self.fade.max(0.0)) + 0.05 * k(self.fade.max(0.0))
        });
        c
    }
}

pub fn adjust(img: &DynamicImage, l: &Look) -> DynamicImage {
    let out = each(img, |c| l.at(c));
    if l.vignette == 0.0 {
        return out;
    }
    let mut px = out.to_rgba8();
    let (w, h) = (px.width() as f32, px.height() as f32);
    for (x, y, p) in px.enumerate_pixels_mut() {
        let d = ((x as f32 / w - 0.5).powi(2) + (y as f32 / h - 0.5).powi(2)) * 2.0;
        let k = 1.0 - l.vignette / 100.0 * d * d.sqrt();
        for i in 0..3 {
            p[i] = (p[i] as f32 * k).clamp(0.0, 255.0) as u8;
        }
    }
    like(img, px)
}

/// Bring out the light and the colours, gently.
fn auto(img: &DynamicImage) -> DynamicImage {
    let small = img.thumbnail(256, 256).to_rgb8();
    let mut h = [[0u32; 256]; 3];
    for p in small.pixels() {
        for i in 0..3 {
            h[i][p[i] as usize] += 1;
        }
    }
    let n = small.width() * small.height();
    let edge = |h: &[u32; 256], share: f32, up: bool| -> f32 {
        let mut sum = 0;
        let it: Box<dyn Iterator<Item = usize>> = if up { Box::new(0..256) } else { Box::new((0..256).rev()) };
        for i in it {
            sum += h[i];
            if sum as f32 > n as f32 * share {
                return i as f32 / 255.0;
            }
        }
        if up { 0.0 } else { 1.0 }
    };
    let lo = [0, 1, 2].map(|i| edge(&h[i], 0.004, true));
    let hi = [0, 1, 2].map(|i| edge(&h[i], 0.004, false));
    // most of the stretch is shared, so a sunset stays a sunset
    let (all_lo, all_hi) = (lo.iter().copied().fold(1.0, f32::min), hi.iter().copied().fold(0.0, f32::max));
    let lo = lo.map(|v| (all_lo * 0.7 + v * 0.3).min(0.3));
    let hi = hi.map(|v| (all_hi * 0.7 + v * 0.3).max(0.55));
    let mean = small.pixels().map(|p| 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32).sum::<f32>() / n as f32 / 255.0;
    let gamma = (0.46f32.ln() / mean.clamp(0.08, 0.92).ln()).clamp(0.72, 1.25);
    each(img, |c| {
        let c = [0, 1, 2].map(|i| ((c[i] - lo[i]) / (hi[i] - lo[i])).clamp(0.0, 1.0).powf(gamma));
        let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        c.map(|v| l + (v - l) * 1.1)
    })
}

pub fn sharpen(img: &DynamicImage, k: f32) -> DynamicImage {
    let px = img.to_rgba8();
    let soft = imageops::fast_blur(&px, 1.1);
    let mut out = px.clone();
    out.as_mut().par_chunks_exact_mut(4).zip(soft.as_raw().par_chunks_exact(4)).for_each(|(p, s)| {
        // sharpen the light only, so colours get no fringes
        let l = |c: &[u8]| 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
        let d = (l(p) - l(s)) * k * 1.8;
        for c in &mut p[..3] {
            *c = (*c as f32 + d).clamp(0.0, 255.0) as u8;
        }
    });
    like(img, out)
}

/// Smooth noise away and keep edges: every pixel becomes the mean of the neighbours that look like it.
fn denoise(img: &DynamicImage, k: f32) -> DynamicImage {
    let src = img.to_rgba8();
    let (w, h) = src.dimensions();
    let s = 1.0 / (2.0 * (10.0 + 40.0 * k).powi(2));
    let out = fill(w, h, |x, y| {
        let c = src.get_pixel(x, y).0;
        let (mut sum, mut all) = ([0f32; 3], 0f32);
        for dy in -3i32..=3 {
            for dx in -3i32..=3 {
                let p = src.get_pixel((x as i32 + dx).clamp(0, w as i32 - 1) as u32, (y as i32 + dy).clamp(0, h as i32 - 1) as u32).0;
                let d: f32 = (0..3).map(|i| (p[i] as f32 - c[i] as f32).powi(2)).sum();
                let g = (-(dx * dx + dy * dy) as f32 / 10.0 - d * s).exp();
                for i in 0..3 {
                    sum[i] += p[i] as f32 * g;
                }
                all += g;
            }
        }
        [(sum[0] / all) as u8, (sum[1] / all) as u8, (sum[2] / all) as u8, c[3]]
    });
    like(img, out.to_rgba8())
}

/// Make a photo of a page look like a scan: find the sheet, pull it straight, clean the paper.
pub fn scan(img: &DynamicImage) -> DynamicImage {
    let flat = match sheet(img) {
        Some(q) => {
            let far = |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
            let (w, h) = (far(q[0], q[1]).max(far(q[3], q[2])), far(q[0], q[3]).max(far(q[1], q[2])));
            pull(img, q, w as u32, h as u32)
        }
        None => img.clone(),
    };
    // the paper's own light, without the ink: the brightest value around each place
    let g = flat.to_rgb8();
    let k = (g.width().max(g.height()) as f32 / 120.0).max(1.0);
    let (sw, sh) = (((g.width() as f32 / k) as u32).max(1), ((g.height() as f32 / k) as u32).max(1));
    let mut paper = image::RgbaImage::new(sw, sh);
    for (x, y, p) in paper.enumerate_pixels_mut() {
        let mut max = [0u8; 3];
        for yy in (y as f32 * k) as u32..(((y + 1) as f32 * k) as u32).min(g.height()) {
            for xx in (x as f32 * k) as u32..(((x + 1) as f32 * k) as u32).min(g.width()) {
                let c = g.get_pixel(xx, yy);
                for i in 0..3 {
                    max[i] = max[i].max(c[i]);
                }
            }
        }
        *p = Rgba([max[0], max[1], max[2], 255]);
    }
    let paper = imageops::resize(&imageops::blur(&paper, 3.0), g.width(), g.height(), FilterType::Triangle);
    let out = fill(g.width(), g.height(), |x, y| {
        let (c, p) = (g.get_pixel(x, y), paper.get_pixel(x, y));
        let v = [0, 1, 2].map(|i| {
            let t = (c[i] as f32 / (p[i] as f32).max(40.0) / 0.93).min(1.0);
            (((t - 0.12) / 0.88).max(0.0).powf(1.25) * 255.0) as u8
        });
        [v[0], v[1], v[2], 255]
    });
    DynamicImage::ImageRgb8(out.to_rgb8())
}

/// The corners of the bright sheet in a photo: top left, top right, bottom right, bottom left.
pub fn sheet(img: &DynamicImage) -> Option<[(f32, f32); 4]> {
    let k = 320.0 / img.width().max(img.height()) as f32;
    let small = imageops::blur(&img.resize_exact(((img.width() as f32 * k) as u32).max(8), ((img.height() as f32 * k) as u32).max(8), FilterType::Triangle).to_luma8(), 2.0);
    let (w, h) = small.dimensions();
    // the split between paper and table that keeps both even
    let mut hist = [0f64; 256];
    small.pixels().for_each(|p| hist[p[0] as usize] += 1.0);
    let total: f64 = hist.iter().sum();
    let all: f64 = hist.iter().enumerate().map(|(i, n)| i as f64 * n).sum();
    let (mut n, mut sum, mut best, mut cut) = (0.0, 0.0, 0.0, 128u8);
    for (i, c) in hist.iter().enumerate() {
        n += c;
        sum += i as f64 * c;
        if n > 0.0 && n < total {
            let v = (all * n / total - sum).powi(2) / (n * (total - n));
            if v > best {
                best = v;
                cut = i as u8;
            }
        }
    }
    // the largest bright patch
    let on = |x: u32, y: u32| small.get_pixel(x, y)[0] > cut;
    let mut seen = vec![false; (w * h) as usize];
    let mut patch: Vec<(u32, u32)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if seen[(y * w + x) as usize] || !on(x, y) {
                continue;
            }
            let (mut stack, mut one) = (vec![(x, y)], Vec::new());
            seen[(y * w + x) as usize] = true;
            while let Some((x, y)) = stack.pop() {
                one.push((x, y));
                for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                    if nx < w && ny < h && !seen[(ny * w + nx) as usize] && on(nx, ny) {
                        seen[(ny * w + nx) as usize] = true;
                        stack.push((nx, ny));
                    }
                }
            }
            if one.len() > patch.len() {
                patch = one;
            }
        }
    }
    let share = patch.len() as f32 / (w * h) as f32;
    // a page lies on something: what runs along two sides of the photo is the sky or a wall
    let along = |f: &dyn Fn(u32, u32) -> bool, long: u32| patch.iter().filter(|p| f(p.0, p.1)).count() as u32 * 5 > long * 2;
    let sides = [along(&|x, _| x == 0, h), along(&|x, _| x == w - 1, h), along(&|_, y| y == 0, w), along(&|_, y| y == h - 1, w)];
    if !(0.12..0.97).contains(&share) || sides.iter().filter(|s| **s).count() > 1 {
        return None;
    }
    let pick = |f: fn(f32, f32) -> f32| patch.iter().map(|&(x, y)| (x as f32, y as f32)).max_by(|a, b| f(a.0, a.1).total_cmp(&f(b.0, b.1)));
    let q = [pick(|x, y| -x - y)?, pick(|x, y| x - y)?, pick(|x, y| x + y)?, pick(|x, y| y - x)?];
    // a sheet fills the four corners found; a lamp or a cloud does not
    let area = (0..4).map(|i| { let (a, b) = (q[i], q[(i + 1) % 4]); a.0 * b.1 - b.0 * a.1 }).sum::<f32>().abs() / 2.0;
    if area < 0.1 * (w * h) as f32 || (patch.len() as f32 / area - 1.0).abs() > 0.22 {
        return None;
    }
    Some(q.map(|(x, y)| ((x + 0.5) / k, (y + 0.5) / k)))
}

/// Pull four corners of a picture onto a straight rectangle.
pub fn pull(img: &DynamicImage, q: [(f32, f32); 4], w: u32, h: u32) -> DynamicImage {
    let src = img.to_rgba8();
    let [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] = q;
    let (dx1, dx2, sx) = (x1 - x2, x3 - x2, x0 - x1 + x2 - x3);
    let (dy1, dy2, sy) = (y1 - y2, y3 - y2, y0 - y1 + y2 - y3);
    let d = dx1 * dy2 - dx2 * dy1;
    if d.abs() < 1e-6 || w < 2 || h < 2 {
        return img.clone();
    }
    let (g, hh) = ((sx * dy2 - dx2 * sy) / d, (dx1 * sy - sx * dy1) / d);
    let (a, b, c) = (x1 - x0 + g * x1, x3 - x0 + hh * x3, x0);
    let (dd, e, f) = (y1 - y0 + g * y1, y3 - y0 + hh * y3, y0);
    let out = fill(w.min(9000), h.min(9000), |x, y| {
        let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
        let k = g * u + hh * v + 1.0;
        let (sx, sy) = (((a * u + b * v + c) / k - 0.5).clamp(0.0, src.width() as f32 - 1.0), ((dd * u + e * v + f) / k - 0.5).clamp(0.0, src.height() as f32 - 1.0));
        sample(&src, sx, sy)
    });
    like(img, out.to_rgba8())
}

// ---------- hiding things ----------

/// How something is hidden. All three throw the pixels away, so nothing can be brought back.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Cover {
    #[default]
    Blur,
    Pixels,
    Solid,
}

/// `hide ... solid`, `hide ... pixels`, or soft.
pub fn covering(s: &Step) -> Cover {
    if s.has("solid") { Cover::Solid } else if s.has("pixels") { Cover::Pixels } else { Cover::Blur }
}

/// How large one block under the brush is, as a share of the longer side.
pub fn coarse(s: &Step) -> f32 {
    named(s, "coarse").and_then(number).map_or(0.03, |n| n as f32).clamp(0.006, 0.2)
}

/// So many blocks fit across and down.
pub fn blocks(w: u32, h: u32, coarse: f32) -> (u32, u32) {
    let one = (w.max(h) as f32 * coarse).max(2.0);
    (((w as f32 / one).round() as u32).max(1), ((h as f32 / one).round() as u32).max(1))
}

/// One pull of a brush. Places are shares of the picture, the width of the brush is a share of its width.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub path: Vec<(f32, f32)>,
    pub size: f32,
    /// 0 has a sharp border, 1 none at all.
    pub soft: f32,
    /// It puts something there, or takes it away.
    pub on: bool,
}

/// Go over what is there with one more stroke. The gray is what the last strokes said, the alpha how sure they are.
pub fn sweep(img: &mut GrayAlphaImage, s: &Stroke) {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let r = (s.size * w / 2.0).max(0.6);
    let hard = (r * (1.0 - s.soft.clamp(0.0, 1.0))).min(r - 1.0).max(0.0);
    let p: Vec<(f32, f32)> = s.path.iter().map(|p| (p.0 * w, p.1 * h)).collect();
    let Some(first) = p.first() else { return };
    let lines: Vec<_> = if p.len() == 1 { vec![(*first, *first)] } else { p.windows(2).map(|v| (v[0], v[1])).collect() };
    let far = r + 1.0;
    let wide = img.width() as usize;
    let v = if s.on { 255.0 } else { 0.0f32 };
    img.par_chunks_exact_mut(wide * 2).enumerate().for_each(|(y, row)| {
        let y = y as f32 + 0.5;
        let mut near: Vec<f32> = vec![];
        let (mut from, mut to) = (wide, 0);
        for (a, b) in &lines {
            if y < a.1.min(b.1) - far || y > a.1.max(b.1) + far { continue; }
            if near.is_empty() { near = vec![f32::MAX; wide]; }
            let (x0, x1) = (((a.0.min(b.0) - far).max(0.0) as usize).min(wide), ((a.0.max(b.0) + far).max(0.0) as usize).min(wide));
            (from, to) = (from.min(x0), to.max(x1));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = dx * dx + dy * dy;
            for (x, d) in near[x0..x1].iter_mut().enumerate() {
                let (px, py) = ((x0 + x) as f32 + 0.5 - a.0, y - a.1);
                let t = if long > 0.0 { ((px * dx + py * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
                *d = d.min((px - dx * t).powi(2) + (py - dy * t).powi(2));
            }
        }
        for x in from..to {
            if near[x] > r * r { continue; }
            let k = 1.0 - ((near[x].sqrt() - hard) / (r - hard)).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            let (g, a) = (row[x * 2] as f32, row[x * 2 + 1] as f32 / 255.0);
            let all = a + k * (1.0 - a);
            if all <= 0.0 { continue; }
            row[x * 2] = ((g * a * (1.0 - k) + v * k) / all).round() as u8;
            row[x * 2 + 1] = (all * 255.0).round() as u8;
        }
    });
}

/// What was painted in the editor, as large as the picture.
pub fn drawn(file: &str, (w, h): (u32, u32)) -> Result<GrayAlphaImage> {
    let i = image::open(file).context("What was painted is not there any more")?.to_luma_alpha8();
    Ok(if i.dimensions() == (w, h) { i } else { imageops::resize(&i, w, h, FilterType::Triangle) })
}

/// Hide places and what the brush went over. Where it took something away, the picture is as it was.
pub fn hide_with(img: &DynamicImage, areas: &[Area], brush: &GrayAlphaImage, how: Cover, coarse: f32) -> DynamicImage {
    if areas.is_empty() { return veil(img, brush, how, coarse); }
    let was = img.to_rgba8();
    let mut px = cover(img, areas, how).to_rgba8();
    px.par_chunks_exact_mut(4).zip(was.par_chunks_exact(4)).zip(brush.par_chunks_exact(2)).for_each(|((p, w), b)| {
        let k = (255 - b[0]) as f32 / 255.0 * b[1] as f32 / 255.0;
        if k > 0.0 { p.iter_mut().zip(w).for_each(|(v, w)| *v = (*v as f32 + (*w as f32 - *v as f32) * k).round() as u8); }
    });
    veil(&like(img, px), brush, how, coarse)
}

/// Hide what the brush went over.
pub fn veil(img: &DynamicImage, brush: &GrayAlphaImage, how: Cover, coarse: f32) -> DynamicImage {
    let mut px = img.to_rgba8();
    let (w, h) = px.dimensions();
    let (nx, ny) = blocks(w, h, coarse);
    let soft = (how != Cover::Solid).then(|| {
        let few = imageops::resize(&px, nx, ny, FilterType::Triangle);
        imageops::resize(&few, w, h, if how == Cover::Pixels { FilterType::Nearest } else { FilterType::Triangle })
    });
    px.par_chunks_exact_mut(4).zip(brush.par_chunks_exact(2)).enumerate().for_each(|(i, (p, b))| {
        // more than half covered is covered whole, or what is under it would shine through the border
        let k = (b[0] as f32 / 255.0 * b[1] as f32 / 255.0 * 1.7).min(1.0);
        if k <= 0.0 { return; }
        let to = soft.as_ref().map_or([12, 12, 14, 255], |s| { let q = i * 4; [s.as_raw()[q], s.as_raw()[q + 1], s.as_raw()[q + 2], p[3]] });
        for (v, t) in p.iter_mut().zip(to) { *v = (*v as f32 + (t as f32 - *v as f32) * k).round() as u8; }
    });
    like(img, px)
}

/// Cover places with large blocks, or black.
pub fn cover(img: &DynamicImage, areas: &[Area], how: Cover) -> DynamicImage {
    let mut px = img.to_rgba8();
    let (w, h) = (px.width() as f32, px.height() as f32);
    for a in areas {
        let (x0, y0) = (a.x.clamp(0.0, w) as u32, a.y.clamp(0.0, h) as u32);
        let (x1, y1) = ((a.x + a.w).clamp(0.0, w).ceil() as u32, (a.y + a.h).clamp(0.0, h).ceil() as u32);
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        if how == Cover::Solid {
            for y in y0..y1 {
                for x in x0..x1 {
                    px.put_pixel(x, y, Rgba([12, 12, 14, 255]));
                }
            }
            continue;
        }
        let long = (x1 - x0).max(y1 - y0);
        let n = long.min(6);
        let (nx, ny) = (((x1 - x0) * n / long).max(1), ((y1 - y0) * n / long).max(1));
        let part = imageops::crop_imm(&px, x0, y0, x1 - x0, y1 - y0).to_image();
        let few = imageops::resize(&part, nx, ny, FilterType::Triangle);
        let back = imageops::resize(&few, x1 - x0, y1 - y0, if how == Cover::Pixels { FilterType::Nearest } else { FilterType::Triangle });
        imageops::replace(&mut px, &back, x0 as i64, y0 as i64);
    }
    like(img, px)
}

/// Places to hide: `faces`, `personal` (addresses, numbers, cards) or `text`.
pub fn places(img: &DynamicImage, what: &str) -> Result<Vec<Area>> {
    let grow = |a: Area, k: f32| Area { x: a.x - a.w * k, y: a.y - a.h * k, w: a.w * (1.0 + 2.0 * k), h: a.h * (1.0 + 2.0 * k) };
    match what {
        "faces" => Ok(win::faces(img)?.into_iter().map(|a| grow(a, 0.14)).collect()),
        "text" | "personal" => {
            let mut out = Vec::new();
            for line in win::read_words(img)? {
                let hit = if what == "text" { vec![true; line.len()] } else { personal(&line.iter().map(|w| w.text.as_str()).collect::<Vec<_>>()) };
                out.extend(line.iter().zip(hit).filter(|(_, h)| *h).map(|(w, _)| Area { x: w.at.x - w.at.h * 0.2, y: w.at.y - w.at.h * 0.18, w: w.at.w + w.at.h * 0.4, h: w.at.h * 1.36 }));
            }
            Ok(out)
        }
        _ => bail!("Gyre can not hide \"{what}\""),
    }
}

/// Areas a step names in percent of the picture: `hide 10,20,30,5 50,50,10,10`.
pub fn spots(s: &Step, w: u32, h: u32) -> Vec<Area> {
    s.args.iter().filter(|a| a.contains(',')).filter_map(|a| {
        let v: Vec<f32> = a.split(',').filter_map(|n| number(n).map(|n| n as f32 / 100.0)).collect();
        let [x, y, aw, ah] = v[..] else { return None };
        (aw > 0.0 && ah > 0.0).then_some(Area { x: x * w as f32, y: y * h as f32, w: aw * w as f32, h: ah * h as f32 })
    }).collect()
}

fn hide(img: &DynamicImage, what: &str, how: Cover) -> Result<DynamicImage> {
    let found = places(img, what)?;
    if found.is_empty() {
        bail!("{}", match what { "faces" => "No face was found", "personal" => "No address or number was found", _ => "No text was found" });
    }
    Ok(cover(img, &found, if what == "faces" { how } else { Cover::Solid }))
}

/// Which words of a line are someone's: e-mail, phone, card, IBAN, network address, key.
pub fn personal(words: &[&str]) -> Vec<bool> {
    let mut hit = vec![false; words.len()];
    let digits = |w: &str| w.chars().filter(char::is_ascii_digit).count();
    for (i, w) in words.iter().enumerate() {
        let t = w.trim_matches(|c: char| !c.is_alphanumeric());
        let ip = t.split('.').count() == 4 && t.split('.').all(|p| p.parse::<u8>().is_ok());
        let key = t.len() >= 20 && t.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) && digits(t) >= 3 && t.chars().any(|c| c.is_ascii_alphabetic());
        hit[i] = (w.contains('@') && w.len() > 3) || ip || key || (digits(t) >= 9 && t.chars().all(|c| c.is_ascii_digit() || " .-()/+".contains(c)));
        // OCR often cuts "name @ site.com" in three
        if *w == "@" {
            for j in [i.wrapping_sub(1), i + 1] {
                if j < words.len() {
                    hit[j] = true;
                }
            }
        }
    }
    // numbers written in groups: phones, cards, IBAN
    let mut i = 0;
    while i < words.len() {
        let part = |w: &str| w.len() <= 8 && digits(w) >= 1 && w.chars().all(|c| c.is_ascii_digit() || ".-()/+".contains(c) || c.is_ascii_uppercase());
        let mut j = i;
        let mut n = 0;
        while j < words.len() && part(words[j]) {
            n += digits(words[j]);
            j += 1;
        }
        let date = j - i <= 3 && words[i..j].iter().any(|w| w.contains('/') || w.contains(':'));
        if n >= 9 && !date {
            hit[i..j].fill(true);
        }
        i = j.max(i + 1);
    }
    hit
}

// ---------- background ----------

/// `background remove`, `white`, `blur`, or a colour, with `model=`, `edge=`, `grow=`, `clean=` and `trim=` when the settings should not count.
/// `mask=` is a gray picture of what is in front, or `none` for all of it, and `fix=` what was painted over it by hand.
pub fn background(img: &DynamicImage, st: &Step) -> Result<DynamicImage> {
    let (w, h) = img.dimensions();
    let mut mask = match named(st, "mask") {
        Some("none") => vec![1.0; (w * h) as usize],
        Some(f) => {
            let m = image::open(f).context("The cut is not there any more")?.to_luma8();
            let small = img.resize_exact(m.width(), m.height(), FilterType::Triangle).to_rgb8();
            follow(img, &small, &m.iter().map(|v| *v as f32 / 255.0).collect::<Vec<_>>())
        }
        None => cutout(img, st)?,
    };
    if (st.has("repair") || st.has("inpaint")) && named(st, "mask") != Some("none") {
        removal_mask(img, &mut mask, st.has("inpaint"));
    }
    if let Some(f) = named(st, "fix") { fix(&mut mask, &drawn(f, (w, h))?); }
    behind_it(img, &mask, st, 0.0)
}

/// Take what was painted by hand over what was found.
pub fn fix(mask: &mut [f32], by: &GrayAlphaImage) {
    mask.par_iter_mut().zip(by.par_chunks_exact(2)).for_each(|(m, p)| { let a = p[1] as f32 / 255.0; *m += (p[0] as f32 / 255.0 - *m) * a; });
}

/// Turn a subject matte into a keep mask. Include nearby dark cast shadows
/// only for an automatic selection. Hand-painted corrections come afterwards.
pub fn removal_mask(img: &DynamicImage, mask: &mut [f32], shadows: bool) {
    for a in mask.iter_mut() { *a = 1.0 - *a; }
    if !shadows { return; }
    let (w,h) = img.dimensions();
    let area = mask.iter().filter(|&&a| a < 0.5).count() as f32;
    if area < 64.0 { return; }
    // Estimate local paper brightness from the outer part of a narrow ring.
    let scale = (512.0/w.max(h) as f32).min(1.0);
    let (sw,sh) = ((w as f32*scale).round().max(1.0) as u32,(h as f32*scale).round().max(1.0) as u32);
    let thumb = image::GrayImage::from_fn(sw,sh,|i,j| {
        let idx = (j*h/sh)*w+i*w/sw;
        image::Luma([if mask[idx as usize] < 0.8 {255} else {0}])
    });
    let nearby = imageops::fast_blur(&thumb,(area.sqrt()*scale*0.06).clamp(1.0,28.0));
    let lum = img.thumbnail_exact(sw,sh).to_luma8();
    let mut samples: Vec<_> = nearby.iter().zip(lum.iter()).filter_map(|(&a,&v)| (2..=40).contains(&a).then_some(v)).collect();
    if samples.len()<12 { return; }
    let mid = samples.len()/2;
    let cutoff = *samples.select_nth_unstable(mid).1 as f32*0.62;
    let extra = image::GrayImage::from_fn(sw,sh,|i,j| {
        let a = nearby.get_pixel(i,j)[0];
        let v = lum.get_pixel(i,j)[0] as f32;
        image::Luma([if a>85 || (a>1 && v<cutoff) {255} else {0}])
    });
    let soft = imageops::fast_blur(&extra,1.8);
    if soft.iter().filter(|&&a| a < 5).count() < soft.len()/12 { return; }
    for (i,p) in mask.iter_mut().enumerate() {
        let (x,y) = (i as u32%w,i as u32/w);
        if soft.get_pixel(x*sw/w,y*sh/h)[0] > 4 { *p = 0.0; }
    }
}

/// Fit the selected area and a margin of context into LaMa's fixed input.
/// Keep the untouched pixels at their original resolution.
fn inpaint(img: &DynamicImage, keep: &[f32]) -> Result<DynamicImage> {
    let (w,h) = img.dimensions();
    let (mut x0,mut y0,mut x1,mut y1) = (w,h,0,0);
    for (i,_) in keep.iter().enumerate().filter(|(_,a)| **a < 0.90) {
        let (x,y) = (i as u32%w,i as u32/w);
        x0=x0.min(x); y0=y0.min(y); x1=x1.max(x+1); y1=y1.max(y+1);
    }
    if x0>=x1 || y0>=y1 { return Ok(img.clone()); }
    let side = ((x1-x0).max(y1-y0)*2).max(128);
    let (cw,ch) = (side.min(w),side.min(h));
    let x = ((x0+x1)/2).saturating_sub(cw/2).min(w-cw);
    let y = ((y0+y1)/2).saturating_sub(ch/2).min(h-ch);
    let mask = image::GrayImage::from_fn(cw,ch,|i,j| image::Luma([if keep[((j+y)*w+i+x) as usize]<0.9 {255} else {0}]));
    let m = imageops::resize(&mask,512,512,FilterType::Triangle);
    let soft = imageops::fast_blur(&m,2.0);
    if !soft.iter().any(|&a| a < 2) { bail!("Leave some background for the repair"); }
    let mut tile = img.crop_imm(x,y,cw,ch).resize_exact(512,512,FilterType::Triangle).into_rgba8();
    for (p,a) in tile.pixels_mut().zip(soft.iter()) { p[3] = if *a >= 2 {255} else {0}; }
    let result = imageops::resize(&crate::neural::inpaint(&tile)?,cw,ch,FilterType::CatmullRom);
    let feather = imageops::fast_blur(&mask,(cw.max(ch) as f32/320.0).clamp(0.7,8.0));
    let mut out = img.to_rgba8();
    for (i,j,p) in result.enumerate_pixels() {
        let weight = (feather.get_pixel(i,j)[0] as f32 / 110.0).min(1.0);
        if weight == 0.0 { continue; }
        let dst = out.get_pixel_mut(x+i,y+j);
        for c in 0..3 { dst[c] = (dst[c] as f32*(1.0-weight)+p[c] as f32*weight).round() as u8; }
    }
    Ok(DynamicImage::ImageRgba8(out))
}

/// Extend surrounding colour into the hole, starting at the coarsest level
/// with context. Never sample pixels from the object being removed.
fn repair(img: &DynamicImage, keep: &[f32]) -> Result<DynamicImage> {
    let (w,h) = img.dimensions();
    if keep.len() != w as usize * h as usize { bail!("The mask is the wrong size"); }
    if !keep.iter().any(|&a| a > 0.95) { bail!("Leave some background for the repair"); }
    let mut px = img.to_rgba8();
    let mut known = image::GrayImage::from_fn(w,h,|x,y| image::Luma([if keep[(y*w+x) as usize] > 0.95 {255} else {0}]));
    // Small expansion removes the antialiased edge from the sample.
    if w.min(h) >= 128 {
        let dilated = imageops::fast_blur(&known, 1.2);
        if dilated.iter().any(|&n| n == 255) {
            for (p,n) in known.iter_mut().zip(dilated.iter()) { if *n < 255 { *p = 0; } }
        }
    }
    fn extend(px: &mut RgbaImage, known: &image::GrayImage) {
        let (w,h) = px.dimensions();
        if (w == 1 && h == 1) || known.iter().all(|&n| n != 0) { return; }
        let (sw,sh) = (w.div_ceil(2),h.div_ceil(2));
        let mut good = image::GrayImage::new(sw,sh);
        let mut small = RgbaImage::from_fn(sw,sh,|x,y| {
            let mut sum = [0u32;4];
            let mut count = 0;
            for j in 2*y..(2*y+2).min(h) {
                for i in 2*x..(2*x+2).min(w) {
                    if known.get_pixel(i,j)[0] == 0 { continue; }
                    count += 1;
                    for (a,b) in sum.iter_mut().zip(px.get_pixel(i,j).0) { *a += b as u32; }
                }
            }
            if count > 0 { good.put_pixel(x,y,image::Luma([255])); }
            Rgba(sum.map(|a| (a/count.max(1)) as u8))
        });
        extend(&mut small, &good);
        let large = imageops::resize(&small,w,h,FilterType::Triangle);
        for ((p,q),n) in px.pixels_mut().zip(large.pixels()).zip(known.iter()) {
            if *n == 0 { *p = *q; }
        }
    }
    extend(&mut px,&known);
    Ok(DynamicImage::ImageRgba8(px))
}

/// A transparent 512px sticker with a rounded outline from a two-pass distance map.
fn sticker(img: &DynamicImage, st: &Step) -> Result<DynamicImage> {
    let r = st.num_or(0,12.0).clamp(0.0,48.0) as u32;
    let rgb = colour(if st.arg(1).is_empty() { "#ffffff" } else { st.arg(1) }).context("Choose a hex outline colour")?;
    let side = 512 - 2*(r+2);
    let subject = trim(img).resize(side,side,FilterType::Lanczos3).into_rgba8();
    let mut out = RgbaImage::new(512,512);
    imageops::overlay(&mut out,&subject,((512-subject.width())/2).into(),((512-subject.height())/2).into());
    let mut dist: Vec<f32> = out.pixels().map(|p| if p[3] >= 128 {0.0} else {1024.0}).collect();
    for _ in 0..2 {
        for y in 1..511 {
            for x in 1..511 {
                let i = y*512+x;
                dist[i] = dist[i].min(1.0+dist[i-1].min(dist[i-512]))
                    .min(std::f32::consts::SQRT_2+dist[i-513].min(dist[i-511]));
            }
        }
        dist.reverse();
    }
    if r > 0 {
        for (p,d) in out.pixels_mut().zip(dist) {
            let a = p[3] as f32 / 255.0;
            let b = (r as f32+0.5-d).clamp(0.0,1.0)*(1.0-a);
            if b <= 0.0 { continue; }
            for i in 0..3 { p[i] = ((a*p[i] as f32+b*255.0*rgb[i])/(a+b)).round() as u8; }
            p[3] = ((a+b)*255.0).round() as u8;
        }
    }
    Ok(DynamicImage::ImageRgba8(out))
}

#[test]
fn repairs_and_stickers_preserve_context() {
    let img = DynamicImage::ImageRgba8(RgbaImage::from_fn(80,60,|x,y| if (30..50).contains(&x) && (20..40).contains(&y) { Rgba([255,0,0,255]) } else { Rgba([8,52,71,255]) }));
    let framed = frame(&img, &Style::read(&crate::run::step_of("frame",&["screenshot"])));
    assert!(framed.height() > img.height());
    let mask: Vec<_> = img.to_rgba8().pixels().map(|p| if p[0]==255 {0.0} else {1.0}).collect();
    let mut subject: Vec<f32> = mask.iter().map(|a| 1.0 - *a).collect();
    removal_mask(&img,&mut subject,false);
    assert_eq!(subject,mask);
    let done = repair(&img,&mask).unwrap();
    assert!(done.to_rgba8().pixels().all(|p| p.0 == [8,52,71,255]));
    assert!(repair(&img,&vec![0.0;4800]).is_err());
    let cut = DynamicImage::ImageRgba8(RgbaImage::from_fn(80,60,|x,y| if mask[(y*80+x) as usize]==0.0 { Rgba([255,0,0,255]) } else { Rgba([0;4]) }));
    let made = sticker(&cut,&crate::run::step_of("sticker",&["14","#00ff00"])).unwrap();
    assert_eq!(made.dimensions(),(512,512));
    assert_eq!(made.get_pixel(0,0)[3],0);
    assert_eq!(made.get_pixel(8,256).0,[0,255,0,255]);
    assert_eq!(made.get_pixel(256,256).0,[255,0,0,255]);
}

/// Put something behind what is in front. `ghost` lets that much of the old background shine through, for the editor.
pub fn behind_it(img: &DynamicImage, mask: &[f32], st: &Step, ghost: f32) -> Result<DynamicImage> {
    let how = st.args.iter().map(String::as_str).find(|a| !a.contains('=')).unwrap_or("remove");
    if how == "repair" { return repair(img, mask); }
    if how == "inpaint" { return inpaint(img, mask); }
    let flat = match how {
        "remove" | "blur" => None,
        "white" => Some([1.0f32; 3]),
        "black" => Some([0.0; 3]),
        c => Some(colour(c).ok_or_else(|| anyhow!("Gyre does not know the background \"{how}\""))?),
    };
    let (w, h) = img.dimensions();
    let src = img.to_rgba8();
    let near = (prefs::of(st, "cutout", "clean") == "yes").then(|| inner_colours(&src, mask));
    // what is in front, without the old background shining through its edges
    let front = |x: u32, y: u32| {
        let i = (y * w + x) as usize;
        let (p, a) = (src.get_pixel(x, y).0, mask[i] * src.get_pixel(x, y)[3] as f32 / 255.0);
        let c = [p[0], p[1], p[2]].map(|v| v as f32 / 255.0);
        let c = match &near {
            Some(n) if a > 0.0 && a < 0.985 => { let k = (1.0 - a) * n[i][3].min(1.0); [0, 1, 2].map(|j| c[j] + (n[i][j] - c[j]) * k) }
            _ => c,
        };
        (c, a)
    };
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut out = if how == "remove" {
        fill(w, h, |x, y| {
            let (c, a) = front(x, y);
            if a >= ghost { return [b(c[0]), b(c[1]), b(c[2]), b(a)]; }
            let p = src.get_pixel(x, y).0;
            [p[0], p[1], p[2], b(ghost * p[3] as f32 / 255.0)]
        })
    } else {
        let soft = (how == "blur").then(|| blurred(img, w, h, 2.4));
        let o = fill(w, h, |x, y| {
            let (c, a) = front(x, y);
            let under = soft.as_ref().map_or(flat.unwrap_or([1.0; 3]), |s| { let q = s.get_pixel(x, y).0; [q[0], q[1], q[2]].map(|v| v as f32 / 255.0) });
            let p = src.get_pixel(x, y).0;
            let m = |i: usize| b(c[i] * a + (under[i] + (p[i] as f32 / 255.0 - under[i]) * ghost) * (1.0 - a));
            [m(0), m(1), m(2), 255]
        });
        DynamicImage::ImageRgb8(o.to_rgb8())
    };
    if prefs::of(st, "cutout", "trim") == "yes" {
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for (i, a) in mask.iter().enumerate().filter(|m| *m.1 > 0.04) {
            let _ = a;
            let (x, y) = (i as u32 % w, i as u32 / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        if x1 >= x0 && y1 >= y0 {
            out = out.crop_imm(x0, y0, x1 - x0 + 1, y1 - y0 + 1);
        }
    }
    Ok(out)
}

/// The colour a pixel would have if the subject went on there; the fourth value says how sure that is.
fn inner_colours(src: &RgbaImage, mask: &[f32]) -> Vec<[f32; 4]> {
    let (w, h) = (src.width() as usize, src.height() as usize);
    let r = (w.min(h) / 260).max(3);
    let mut four: Vec<Vec<f32>> = (0..4).into_par_iter().map(|c| {
        let mut v: Vec<f32> = src.pixels().zip(mask).map(|(p, a)| { let s = ((a - 0.9) * 10.0).clamp(0.0, 1.0); if c == 3 { s } else { p[c] as f32 / 255.0 * s } }).collect();
        soften(&mut v, w, h, r);
        v
    }).collect();
    let sure = four.pop().unwrap_or_default();
    (0..w * h).into_par_iter().map(|i| { let k = sure[i].max(1e-5); [four[0][i] / k, four[1][i] / k, four[2][i] / k, (sure[i] * 14.0).min(1.0)] }).collect()
}

/// Two box blurs, which is close to a smooth one.
fn soften(v: &mut Vec<f32>, w: usize, h: usize, r: usize) {
    if r == 0 || w == 0 || h == 0 {
        return;
    }
    let line = |a: &[f32], out: &mut [f32]| {
        let n = a.len();
        let mut sum = a[0] * r as f32;
        for i in 0..r.min(n) { sum += a[i]; }
        if r > n { sum += a[n - 1] * (r - n) as f32; }
        for i in 0..n {
            sum += a[(i + r).min(n - 1)];
            out[i] = sum / (2 * r + 1) as f32;
            sum -= a[i.saturating_sub(r)];
        }
    };
    for _ in 0..2 {
        for (w, h) in [(w, h), (h, w)] {
            // rows, then turn it over so the next round does the columns
            let mut t = vec![0f32; v.len()];
            t.par_chunks_exact_mut(w).zip(v.par_chunks_exact(w)).for_each(|(o, a)| line(a, o));
            v.par_chunks_exact_mut(h).enumerate().for_each(|(x, col)| for (y, p) in col.iter_mut().enumerate() { *p = t[y * w + x]; });
        }
    }
}

/// What is in front, 0 to 1 for each pixel.
pub fn cutout(img: &DynamicImage, st: &Step) -> Result<Vec<f32>> {
    use crate::helper::{self, Helper};
    const SEEN: ([f32; 3], [f32; 3]) = ([0.485, 0.456, 0.406], [0.229, 0.224, 0.225]);
    let id = prefs::of(st, "cutout", "model");
    let m = Helper::Cutout.info().models.iter().find(|m| m.id == id).or(Helper::Cutout.model()).ok_or_else(|| anyhow!("no model"))?;
    let model = helper::folder(Helper::Cutout).join(helper::file_of(m));
    if !model.is_file() {
        return Err(anyhow!(helper::Missing(Helper::Cutout)));
    }
    let (side, (mean, std)) = match m.id {
        "general" => (1024usize, ([0.5; 3], [1.0; 3])),
        "drawing" => (1024, (SEEN.0, [1.0; 3])),
        "fine" => (1024, SEEN),
        _ => (320, SEEN),
    };
    let small = img.resize_exact(side as u32, side as u32, FilterType::Triangle).to_rgb8();
    let max = small.as_raw().iter().copied().max().unwrap_or(255).max(1) as f32;
    let mut input = vec![0f32; 3 * side * side];
    for (i, p) in small.pixels().enumerate() {
        for c in 0..3 {
            input[c * side * side + i] = (p[c] as f32 / max - mean[c]) / std[c];
        }
    }
    let cuda = crate::neural::wanted("cutout.device").then(|| crate::neural::cut(&model, side, &input).ok()).flatten();
    let out = match cuda { Some(o) => o, None => win::run_model(&model, side, &input, prefs::of(st, "cutout", "device") == "cpu")? };
    let mut out = out.get(..side * side).ok_or_else(|| anyhow!("The background model gave no answer"))?.to_vec();
    if m.id == "fine" {
        out.iter_mut().for_each(|v| *v = 1.0 / (1.0 + (-*v).exp()));
    }
    let (lo, hi) = out.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
    out.iter_mut().for_each(|v| *v = (*v - lo) / (hi - lo).max(1e-6));
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut full = follow(img, &small, &out);
    // move the border, then soften it
    let grow = number(&prefs::of(st, "cutout", "grow")).unwrap_or(0.0) as f32;
    if grow.abs() >= 0.25 {
        let r = grow.abs().ceil() as usize;
        soften(&mut full, w, h, r);
        let at = 0.5 - grow.signum() * (grow.abs() / (r as f32 * 2.0)).min(0.5) * 0.9;
        let wide = (0.7 / r as f32).clamp(0.08, 0.5);
        full.par_iter_mut().for_each(|v| *v = ((*v - at) / wide + 0.5).clamp(0.0, 1.0));
    }
    let edge = number(&prefs::of(st, "cutout", "edge")).unwrap_or(0.0) as f32;
    if edge >= 0.5 {
        soften(&mut full, w, h, edge.round().max(1.0) as usize);
    }
    Ok(full)
}

/// Bring a small mask to full size so its border follows the picture (a guided filter).
fn follow(img: &DynamicImage, small: &image::RgbImage, mask: &[f32]) -> Vec<f32> {
    let (sw, sh) = (small.width() as usize, small.height() as usize);
    let gray = |p: &[u8]| (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
    let g: Vec<f32> = small.pixels().map(|p| gray(&p.0)).collect();
    let r = (sw.max(sh) / 340).max(1);
    let mean = |f: &dyn Fn(usize) -> f32| { let mut v: Vec<f32> = (0..sw * sh).map(f).collect(); soften(&mut v, sw, sh, r); v };
    let (mg, mm, gg, gm) = (mean(&|i| g[i]), mean(&|i| mask[i]), mean(&|i| g[i] * g[i]), mean(&|i| g[i] * mask[i]));
    let mut a: Vec<f32> = (0..sw * sh).map(|i| (gm[i] - mg[i] * mm[i]) / (gg[i] - mg[i] * mg[i] + 2e-4)).collect();
    let mut b: Vec<f32> = (0..sw * sh).map(|i| mm[i] - a[i] * mg[i]).collect();
    soften(&mut a, sw, sh, r);
    soften(&mut b, sw, sh, r);
    let (w, h) = (img.width() as usize, img.height() as usize);
    let px = img.to_rgb8();
    let at = |v: &[f32], x: f32, y: f32| {
        let (x, y) = (x.clamp(0.0, sw as f32 - 1.001), y.clamp(0.0, sh as f32 - 1.001));
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let q = |i: usize, j: usize| v[j * sw + i];
        (q(i, j) * (1.0 - fx) + q(i + 1, j) * fx) * (1.0 - fy) + (q(i, j + 1) * (1.0 - fx) + q(i + 1, j + 1) * fx) * fy
    };
    let (kx, ky) = (sw as f32 / w as f32, sh as f32 / h as f32);
    let mut out = vec![0f32; w * h];
    out.par_chunks_exact_mut(w).enumerate().for_each(|(y, line)| for (x, o) in line.iter_mut().enumerate() {
        let (sx, sy) = ((x as f32 + 0.5) * kx - 0.5, (y as f32 + 0.5) * ky - 0.5);
        let plain = at(mask, sx, sy);
        let fine = at(&a, sx, sy) * gray(&px.get_pixel(x as u32, y as u32).0) + at(&b, sx, sy);
        // only the border needs the picture's help
        let k = (at(&mm, sx, sy) * (1.0 - at(&mm, sx, sy)) * 8.0).min(1.0);
        let v = (plain + (fine - plain) * k).clamp(0.0, 1.0);
        *o = ((v - 0.03) / 0.94).clamp(0.0, 1.0);
    });
    out
}

// ---------- several pictures ----------

/// How pictures are laid out together.
#[derive(Debug, Clone, PartialEq)]
pub struct Board {
    /// `grid`, `side`, `stack`, `tiles` or `sheet` (with their names).
    pub how: String,
    /// Room between them and rounded corners, in thousandths of the width.
    pub gap: f32,
    pub round: f32,
    pub back: String,
    /// The shape of the whole, such as 1:1, for `tiles` and `grid`.
    pub shape: Option<f32>,
    /// How wide the whole becomes, for `tiles` and `grid`.
    pub wide: f32,
}

impl Default for Board {
    fn default() -> Self {
        Board { how: "grid".into(), gap: 6.0, round: 0.0, back: "#ffffff".into(), shape: None, wide: 2400.0 }
    }
}

impl Board {
    /// `together grid gap=10 round=8 back=#112233 shape=1:1`.
    pub fn read(s: &Step) -> Board {
        let mut o = Board::default();
        for a in &s.args {
            match a.split_once('=') {
                None => { o.how = a.clone(); if matches!(a.as_str(), "side" | "stack") { o.gap = 0.0; } }
                Some(("gap", v)) => o.gap = number(v).unwrap_or(0.0).clamp(0.0, 100.0) as f32,
                Some(("round", v)) => o.round = number(v).unwrap_or(0.0).clamp(0.0, 200.0) as f32,
                Some(("back", v)) => o.back = v.into(),
                Some(("shape", v)) => o.shape = v.split_once(':').and_then(|(a, b)| Some((number(a)? / number(b)?) as f32)).filter(|v| v.is_finite() && *v > 0.05),
                _ => {}
            }
        }
        o
    }
}

/// The best way to split a board into cells of its pictures: as many as there are, all of it filled.
fn tiles(shapes: &[f32], w: f32, h: f32, gap: f32) -> Vec<Area> {
    let n = shapes.len();
    let (mut best, mut least) = (Vec::new(), f32::MAX);
    // rows of pictures, and the same turned on its side; the one that cuts the least away wins
    for flip in [false, true] {
        for rows in 1..=n {
            let (long, wide) = if flip { (h, w) } else { (w, h) };
            let rh = (wide - gap * (rows + 1) as f32) / rows as f32;
            if rh <= 0.0 { continue }
            let (mut cells, mut i, mut loss) = (Vec::new(), 0, 0.0);
            for r in 0..rows {
                let here = (n - i).div_ceil(rows - r);
                let cw = (long - gap * (here + 1) as f32) / here as f32;
                if cw <= 0.0 { loss = f32::MAX; break }
                for k in 0..here {
                    let (x, y) = (gap + k as f32 * (cw + gap), gap + r as f32 * (rh + gap));
                    let a = if flip { Area { x: y, y: x, w: rh, h: cw } } else { Area { x, y, w: cw, h: rh } };
                    let q = (a.w / a.h) / shapes[i];
                    loss += 1.0 - q.min(1.0 / q);
                    cells.push(a);
                    i += 1;
                }
            }
            if loss < least { (best, least) = (cells, loss); }
        }
    }
    best
}

/// Lay pictures out together.
pub fn together(imgs: &[DynamicImage], names: &[String], board: &Board) -> Result<DynamicImage> {
    if imgs.is_empty() {
        bail!("There is no picture");
    }
    let clear = board.back == "clear";
    let back = colour(&board.back).unwrap_or([1.0; 3]).map(|v| (v * 255.0).round() as u8);
    let canvas = |w: u32, h: u32| RgbaImage::from_pixel(w, h, Rgba([back[0], back[1], back[2], if clear { 0 } else { 255 }]));
    let done = |o: RgbaImage| if clear { DynamicImage::ImageRgba8(o) } else { DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(o).to_rgb8()) };
    let soft = |i: RgbaImage, width: f32| if board.round > 0.0 { let r = board.round / 1000.0 * width / i.width().min(i.height()).max(1) as f32; round(&DynamicImage::ImageRgba8(i), r).to_rgba8() } else { i };
    let how = board.how.as_str();
    let mean = |f: fn(&DynamicImage) -> u32| { let mut v: Vec<u32> = imgs.iter().map(f).collect(); v.sort(); v[v.len() / 2] };
    match how {
        "side" | "stack" => {
            let side = how == "side";
            let line = if side { mean(|i| i.height()) } else { mean(|i| i.width()) }.min(2400);
            let sized: Vec<RgbaImage> = imgs.iter().map(|i| {
                let k = line as f32 / if side { i.height() } else { i.width() } as f32;
                i.resize_exact(((i.width() as f32 * k).round() as u32).max(1), ((i.height() as f32 * k).round() as u32).max(1), FilterType::Lanczos3).to_rgba8()
            }).collect();
            let gap = (board.gap / 1000.0 * line as f32 * 1.5).round() as u32;
            let long: u32 = sized.iter().map(|i| if side { i.width() } else { i.height() } + gap).sum::<u32>() + gap;
            let line = line + gap * 2;
            if long as u64 * line as u64 > 400_000_000 {
                bail!("That would be too large");
            }
            let mut out = if side { canvas(long, line) } else { canvas(line, long) };
            let gap = gap as i64;
            let mut at = gap;
            for i in sized {
                let (x, y) = if side { (at, gap) } else { (gap, at) };
                at += if side { i.width() } else { i.height() } as i64 + gap;
                imageops::overlay(&mut out, &soft(i, line as f32), x, y);
            }
            Ok(done(out))
        }
        // every cell is filled, so pictures are cut to fit
        "tiles" => {
            let width = board.wide;
            let height = (width / board.shape.unwrap_or(1.0)).round();
            let shapes: Vec<f32> = imgs.iter().map(|i| i.width() as f32 / i.height() as f32).collect();
            let mut out = canvas(width as u32, height as u32);
            for (i, a) in imgs.iter().zip(tiles(&shapes, width, height, board.gap / 1000.0 * width)) {
                let (w, h) = ((a.w.round() as u32).max(1), (a.h.round() as u32).max(1));
                let t = i.resize_to_fill(w, h, FilterType::Lanczos3).to_rgba8();
                imageops::overlay(&mut out, &soft(t, width), a.x.round() as i64, a.y.round() as i64);
            }
            Ok(done(out))
        }
        "sheet" => {
            let cols = (imgs.len() as f32).sqrt().ceil().clamp(2.0, 6.0) as u32;
            let (cell, gap, label) = (420u32, 24u32, 44u32);
            let rows = (imgs.len() as u32).div_ceil(cols);
            let (w, h) = (cols * (cell + gap) + gap, rows * (cell + gap + label) + gap);
            let mut out = canvas(w, h);
            let dark = back.iter().map(|v| *v as u32).sum::<u32>() < 380 && !clear;
            let l = Letters { font: "Segoe UI".into(), size: 19.0, weight: 400, fill: if dark { "#eee" } else { "#333" }.into(), edge: None };
            let mut text = svg::open(w, h);
            for (n, i) in imgs.iter().enumerate() {
                let (x, y) = (gap + n as u32 % cols * (cell + gap), gap + n as u32 / cols * (cell + gap + label));
                let t = i.resize(cell, cell, FilterType::Lanczos3).to_rgba8();
                imageops::overlay(&mut out, &t, (x + (cell - t.width()) / 2) as i64, (y + (cell - t.height()) / 2) as i64);
                let mut name = names.get(n).cloned().unwrap_or_default();
                while name.chars().count() > 4 && l.width(&name) > cell as f32 {
                    name = name.trim_end_matches('…').chars().take(name.chars().count().saturating_sub(3)).collect::<String>() + "…";
                }
                text += &l.lines(&[name], (x + cell / 2) as f32, (y + cell + 8) as f32, "middle");
            }
            imageops::overlay(&mut out, &svg::draw(&(text + "</svg>"), w, h)?, 0, 0);
            Ok(done(out))
        }
        _ => {
            // rows of equal height, as few as fit a calm shape
            let shapes: Vec<f32> = imgs.iter().map(|i| i.width() as f32 / i.height() as f32).collect();
            let (width, gap) = (board.wide, (board.gap / 1000.0 * board.wide).round());
            let most = width / 1.5;
            let total: f32 = shapes.iter().sum();
            let rows = ((total / board.shape.unwrap_or(1.35)).sqrt().round() as usize).clamp(1, imgs.len());
            let each = total / rows as f32;
            let (mut lines, mut line, mut sum) = (Vec::new(), Vec::new(), 0.0);
            for (i, s) in shapes.iter().enumerate() {
                if !line.is_empty() && lines.len() + 1 < rows && sum + s / 2.0 > each {
                    lines.push(std::mem::take(&mut line));
                    sum = 0.0;
                }
                line.push(i);
                sum += s;
            }
            lines.push(line);
            let high = |l: &[usize]| (width - gap * (l.len() as f32 + 1.0)) / l.iter().map(|&i| shapes[i]).sum::<f32>();
            let height: f32 = gap + lines.iter().map(|l| high(l).min(most) + gap).sum::<f32>();
            let mut out = canvas(width as u32, height.round() as u32);
            let mut y = gap;
            for l in &lines {
                let full = high(l);
                let h = full.min(most);
                let mut x = gap + (width - 2.0 * gap - (width - 2.0 * gap) * h / full) / 2.0;
                for &i in l {
                    let w = shapes[i] * h;
                    let t = imgs[i].resize_exact((w.round() as u32).max(1), (h.round() as u32).max(1), FilterType::Lanczos3).to_rgba8();
                    imageops::overlay(&mut out, &soft(t, width), x.round() as i64, y.round() as i64);
                    x += w + gap;
                }
                y += h + gap;
            }
            Ok(done(out))
        }
    }
}

/// Words in QR codes, looking twice when the picture is large.
pub fn read_codes(img: &DynamicImage) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for side in [1000, 2000, 500] {
        let g = if img.width().max(img.height()) > side { img.resize(side, side, FilterType::Triangle).to_luma8() } else { img.to_luma8() };
        for flip in [false, true] {
            let g = if flip { let mut g = g.clone(); imageops::invert(&mut g); g } else { g.clone() };
            let (w, h) = (g.width() as usize, g.height() as usize);
            let mut p = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| g.get_pixel(x as u32, y as u32)[0]);
            for t in p.detect_grids().into_iter().filter_map(|g| g.decode().ok()) {
                if !out.contains(&t.1) {
                    out.push(t.1);
                }
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::Recipe;

    fn quarters(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| image::Rgb(match (x * 2 < w, y * 2 < h) { (true, true) => [255, 0, 0], (false, true) => [0, 255, 0], (true, false) => [0, 0, 255], _ => [255, 255, 255] })))
    }
    fn go(img: &DynamicImage, r: &str) -> DynamicImage {
        let mut i = img.clone();
        for s in Recipe::parse(r).unwrap().0 {
            i = step(&i, &s).unwrap().unwrap_or_else(|| panic!("{r}"));
        }
        i
    }

    #[test]
    fn turning_goes_the_way_it_says() {
        let i = quarters(40, 20);
        let at = |i: &DynamicImage, x, y| i.get_pixel(x, y).0;
        let r = go(&i, "rotate right");
        assert_eq!((r.dimensions(), at(&r, 19, 0), at(&r, 0, 0)), ((20, 40), [255, 0, 0, 255], [0, 0, 255, 255]));
        let l = go(&i, "rotate left");
        assert_eq!(at(&l, 0, 39), [255, 0, 0, 255]);
        assert_eq!(go(&i, "rotate right | rotate left"), i);
        assert_eq!(go(&i, "rotate half"), go(&i, "mirror | flip"));
        assert_eq!(go(&i, "rotate 45").get_pixel(0, 0)[3], 0);
        assert_eq!(go(&i, "straighten 5").dimensions(), (40, 20));
        assert!(rotate(&i, "sideways").is_err());
    }

    #[test]
    fn sizes_are_understood() {
        for (t, want) in [("50%", (2000, 1500)), ("1920", (1920, 1440)), ("2x", (8000, 6000)), ("800x800", (800, 600)), ("x720", (960, 720)), ("640x", (640, 480)), ("10x15cm", (1575, 1181))] {
            assert_eq!(size_for(4000, 3000, t, false).unwrap(), want, "{t}");
        }
        assert_eq!(size_for(400, 300, "50x50", true).unwrap(), (50, 50));
        assert!(size_for(4000, 3000, "large", false).is_err());
        assert!(size_for(4000, 3000, "90000", false).is_err());
        assert_eq!(go(&quarters(40, 20), "resize 400 max").dimensions(), (40, 20));
    }

    #[test]
    fn another_shape_is_stretched_cut_or_padded() {
        // left half red and blue, right half green and white, one above the other
        let i = quarters(400, 200);
        let at = |i: &DynamicImage, x: u32, y: u32| i.get_pixel(x, y).0;
        assert_eq!(go(&i, "resize 100x100").dimensions(), (100, 50));
        for how in ["stretch", "fill", "pad", "pad back=white", "pad back=clear", "pad back=#102030"] {
            assert_eq!(go(&i, &format!("resize 100x100 {how}")).dimensions(), (100, 100), "{how}");
        }
        let red = at(&i, 5, 5);
        let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 6);
        assert!(near(at(&go(&i, "resize 100x100 stretch"), 10, 10), red));
        assert!(near(at(&go(&i, "resize 100x100 fill"), 10, 10), red));
        let p = go(&i, "resize 100x100 pad back=#102030");
        assert!(near(at(&p, 10, 5), [16, 32, 48, 255]) && near(at(&p, 10, 35), red) && near(at(&p, 90, 95), [16, 32, 48, 255]));
        assert_eq!(at(&go(&i, "resize 100x100 pad back=clear"), 10, 5)[3], 0);
        // and it says where the picture went
        assert_eq!(sized(&i, 100, 100, "pad", "black", true).1, [0.0, 0.25, 1.0, 0.5]);
        assert_eq!(sized(&i, 100, 100, "fill", "", false).1, [-0.5, 0.0, 2.0, 1.0]);
        assert_eq!(sized(&i, 80, 40, "pad", "clear", true).1, [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn cropping() {
        let i = quarters(400, 200);
        for (t, want) in [("square", (200, 200)), ("16:9", (356, 200)), ("1:2", (100, 200)), ("10,20,30,40", (30, 40)), ("50%,0,50%,50%", (200, 100)), ("390,0,90,90", (10, 90))] {
            assert_eq!(go(&i, &format!("crop {t}")).dimensions(), want, "{t}");
        }
        let c = go(&i, "crop circle");
        assert_eq!((c.get_pixel(0, 0)[3], c.get_pixel(100, 100)[3]), (0, 255));
        let mut b = RgbaImage::from_pixel(100, 80, Rgba([250, 250, 250, 255]));
        imageops::replace(&mut b, &go(&i, "resize 40x20").to_rgba8(), 30, 25);
        assert_eq!(go(&DynamicImage::ImageRgba8(b), "crop trim").dimensions(), (40, 20));
    }

    #[test]
    fn frames_leave_the_picture_alone() {
        let i = quarters(400, 300);
        for k in ["soft", "dark", "glow", "blur", "white", "clear", "window", "polaroid", "border", "back=#112233-#445566 pad=20 shape=1:1"] {
            let f = go(&i, &format!("frame {k}"));
            assert!(f.width() > 400 && f.height() > 300, "{k}");
            let mid = f.get_pixel(f.width() / 2 - 60, f.height() / 2 - 60).0;
            assert_eq!(mid, [255, 0, 0, 255], "{k}");
        }
        assert_eq!(go(&i, "frame clear").get_pixel(0, 0)[3], 0);
        let s = go(&i, "frame shape=1:1");
        assert_eq!(s.width(), s.height());
    }

    #[test]
    fn personal_things_are_spotted() {
        let hits = |t: &str| {
            let w: Vec<&str> = t.split(' ').collect();
            personal(&w).iter().zip(&w).filter(|(h, _)| **h).map(|(_, w)| *w).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(hits("Write to anna@site.org today"), "anna@site.org");
        assert_eq!(hits("Call 06 12 34 56 78 now"), "06 12 34 56 78");
        assert_eq!(hits("Card 4111 1111 1111 1111 ok"), "4111 1111 1111 1111");
        assert_eq!(hits("IBAN FR76 3000 6000 0112 3456 7890 189"), "FR76 3000 6000 0112 3456 7890 189");
        assert_eq!(hits("server 192.168.1.20 up"), "192.168.1.20");
        assert_eq!(hits("On 27/12/2026 we sold 1250 of 3000 items in 2026"), "");
    }

    #[test]
    fn a_photographed_page_is_pulled_straight() {
        let mut i = RgbaImage::from_pixel(600, 500, Rgba([60, 50, 45, 255]));
        let q = [(120.0, 60.0), (470.0, 90.0), (500.0, 440.0), (90.0, 420.0)];
        for (x, y, p) in i.enumerate_pixels_mut() {
            let inside = (0..4).all(|k| { let (a, b): ((f32, f32), (f32, f32)) = (q[k], q[(k + 1) % 4]); (b.0 - a.0) * (y as f32 - a.1) - (b.1 - a.1) * (x as f32 - a.0) > 0.0 });
            if inside { *p = Rgba([225, 220, 205, 255]); }
        }
        let i = DynamicImage::ImageRgba8(i);
        let found = sheet(&i).unwrap();
        for (a, b) in found.iter().zip(q) {
            assert!((a.0 - b.0).abs() < 12.0 && (a.1 - b.1).abs() < 12.0, "{found:?}");
        }
        let s = go(&i, "scan").to_rgb8();
        let white = s.pixels().filter(|p| p[0] > 245).count() as f32 / (s.width() * s.height()) as f32;
        assert!(white > 0.93, "{white}");
        assert!(sheet(&quarters(300, 300)).is_none());
    }

    #[test]
    fn looks_change_what_they_say() {
        let i = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(8, 8, image::Rgb([100, 120, 140])));
        let l = |i: &DynamicImage| i.get_pixel(4, 4).0;
        assert_eq!(l(&go(&i, "adjust light=0")), [100, 120, 140, 255]);
        assert!(l(&go(&i, "adjust light=50"))[0] > 120);
        let w = l(&go(&i, "adjust warmth=100"));
        assert!(w[0] > 105 && w[2] < 135);
        let g = l(&go(&i, "gray"));
        assert!(g[0] == g[1] && g[1] == g[2]);
        assert_eq!(go(&i, "adjust colour=-100"), go(&i, "gray"));
        for r in ["auto", "sharpen", "denoise", "sepia", "invert", "caption hello", "meme a b", "round 10"] {
            go(&quarters(60, 40), r);
        }
    }

    #[test]
    fn pictures_go_together() {
        let v: Vec<_> = [(400, 300), (300, 400), (500, 200), (200, 200), (400, 300)].map(|(w, h)| quarters(w, h)).into();
        let names: Vec<String> = (0..5).map(|n| format!("a rather long picture name that must be cut {n}.jpg")).collect();
        for how in ["grid", "side", "stack", "sheet"] {
            let o = together(&v, &names, &Board { how: how.into(), ..Board::default() }).unwrap();
            assert!(o.width() >= 400 && o.height() >= 200, "{how} {:?}", o.dimensions());
        }
        let b = |t: &str| together(&v, &names, &Board::read(&Recipe::parse(t).unwrap().0[0])).unwrap();
        assert!(b("together side").width() > b("together stack").width());
        // all of a board with a shape is filled
        let t = b("together tiles shape=2:1 gap=10 round=20 back=#ff0000");
        assert_eq!((t.width(), t.height()), (2400, 1200));
        assert_eq!(t.to_rgb8().get_pixel(3, 3).0, [255, 0, 0]);
        assert_eq!(b("together tiles back=clear gap=30").to_rgba8().get_pixel(3, 3).0[3], 0);
    }

    #[test]
    fn a_brush_puts_there_and_takes_away() {
        let mut m = GrayAlphaImage::new(100, 50);
        let s = |y: f32, on: bool| Stroke { path: vec![(0.1, y), (0.9, y)], size: 0.2, soft: 0.0, on };
        sweep(&mut m, &s(0.5, true));
        assert_eq!((m.get_pixel(50, 25).0, m.get_pixel(50, 3).0, m.get_pixel(50, 33).0[1]), ([255, 255], [0, 0], 255));
        sweep(&mut m, &s(0.5, false));
        assert_eq!(m.get_pixel(50, 25).0, [0, 255], "the last stroke wins");
        let mut m = GrayAlphaImage::new(100, 50);
        sweep(&mut m, &Stroke { path: vec![(0.5, 0.5)], size: 0.4, soft: 1.0, on: true });
        let a = |x| m.get_pixel(x, 25).0[1];
        assert!(a(50) > 245 && (90..170).contains(&a(60)) && a(68) < 20 && a(72) == 0, "a soft one fades: {} {} {}", a(50), a(60), a(68));
    }

    #[test]
    fn the_brush_hides_only_where_it_was() {
        let i = quarters(200, 200);
        let mut m = GrayAlphaImage::new(200, 200);
        sweep(&mut m, &Stroke { path: vec![(0.5, 0.2), (0.5, 0.3)], size: 0.2, soft: 0.0, on: true });
        for how in [Cover::Blur, Cover::Pixels, Cover::Solid] {
            let o = veil(&i, &m, how, 0.1);
            assert_eq!(o.get_pixel(20, 50), i.get_pixel(20, 50), "{how:?}");
            assert_eq!(o.get_pixel(100, 120), i.get_pixel(100, 120), "{how:?}");
            if how == Cover::Solid { assert_eq!(o.get_pixel(100, 50).0, [12, 12, 14, 255]); }
        }
        // a place that was found, and half of it brought back
        let mut m = GrayAlphaImage::new(200, 200);
        sweep(&mut m, &Stroke { path: vec![(0.5, 0.0), (0.5, 1.0)], size: 0.4, soft: 0.0, on: false });
        let o = hide_with(&i, &[Area { x: 100.0, y: 100.0, w: 90.0, h: 90.0 }], &m, Cover::Solid, 0.1);
        assert_eq!((o.get_pixel(120, 150), o.get_pixel(170, 150).0), (i.get_pixel(120, 150), [12, 12, 14, 255]));
        let mut m = GrayAlphaImage::new(200, 200);
        sweep(&mut m, &Stroke { path: vec![(0.5, 0.2), (0.5, 0.3)], size: 0.2, soft: 0.0, on: true });
        // the border between two colours is gone under a soft brush
        assert_ne!(veil(&i, &m, Cover::Blur, 0.1).get_pixel(98, 50), i.get_pixel(98, 50));
    }

    #[test]
    fn a_cut_by_hand_needs_no_module() {
        let d = crate::Temp::new().unwrap();
        let mut m = GrayAlphaImage::new(100, 100);
        sweep(&mut m, &Stroke { path: vec![(0.25, 0.25)], size: 0.3, soft: 0.0, on: false });
        let f = d.0.join("with a space.png");
        m.save(&f).unwrap();
        let i = quarters(200, 200);
        let st = |how: &str, mask: &str| Step { verb: "background".into(), args: vec![how.into(), format!("mask={mask}"), format!("fix={}", f.display()), "trim=no".into()] };
        let o = background(&i, &st("remove", "none")).unwrap();
        assert_eq!((o.get_pixel(50, 50).0[3], o.get_pixel(150, 50).0), (0, i.get_pixel(150, 50).0));
        assert_eq!(background(&i, &st("#0000ff", "none")).unwrap().get_pixel(50, 50).0, [0, 0, 255, 255]);
        // nothing is in front, and the brush brings one place back
        let none = d.0.join("none.png");
        image::GrayImage::new(50, 50).save(&none).unwrap();
        let mut m = GrayAlphaImage::new(100, 100);
        sweep(&mut m, &Stroke { path: vec![(0.75, 0.75)], size: 0.3, soft: 0.0, on: true });
        m.save(&f).unwrap();
        let o = background(&i, &st("remove", &none.display().to_string())).unwrap();
        assert_eq!((o.get_pixel(150, 150).0, o.get_pixel(50, 50).0[3]), (i.get_pixel(150, 150).0, 0));
        // the recipe says the same after it was written down
        let r = crate::recipe::Recipe(vec![st("remove", "none")]);
        assert_eq!(crate::recipe::Recipe::parse(&r.to_string()).unwrap(), r);
    }

    #[test]
    fn hidden_places_can_not_be_read() {
        let i = quarters(200, 200);
        let a = [Area { x: -5.0, y: 50.0, w: 100.0, h: 40.0 }];
        assert_eq!(cover(&i, &a, Cover::Solid).get_pixel(20, 60).0, [12, 12, 14, 255]);
        assert_eq!(cover(&i, &a, Cover::Solid).get_pixel(20, 20).0, [255, 0, 0, 255]);
        cover(&i, &a, Cover::Blur);
        cover(&i, &a, Cover::Pixels);
    }
}
