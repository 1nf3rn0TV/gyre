//! What can be put on a picture by hand: lines, shapes, words, pictures and signatures.
//! Places are shares of the picture, sizes are shares of its width, so they fit a preview and the real thing.

use crate::ui::{area, Area, Rgb};
use anyhow::Result;
use gyre_tools::svg::{self, Letters, LINE};
use image::{imageops, RgbaImage};
use std::path::PathBuf;

pub type Spot = (f32, f32);

pub const FONTS: [&str; 7] = ["Segoe UI", "Arial", "Impact", "Georgia", "Consolas", "Segoe Script", "Comic Sans MS"];

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Pen(Vec<Spot>),
    Marker(Vec<Spot>),
    Line,
    Arrow,
    Box,
    Ring,
    /// Style: 0 plain, 1 with an outline, 2 on a band.
    Text { text: String, font: usize, style: usize },
    Picture(PathBuf),
    /// Strokes inside its own place, from 0 to 1.
    Sign(Vec<Vec<Spot>>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub what: What,
    /// Two corners or ends. Words keep their middle in `a`.
    pub a: Spot,
    pub b: Spot,
    pub colour: Rgb,
    pub size: f32,
    pub solid: bool,
}

pub fn hex(c: Rgb) -> String {
    let c = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Black or white, whichever reads better on this colour.
pub fn against(c: Rgb) -> Rgb {
    if 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2] > 0.55 { [0.05; 3] } else { [1.0; 3] }
}

impl Mark {
    pub fn letters(&self, w: f32) -> Option<(Letters, Vec<String>)> {
        let What::Text { text, font, style } = &self.what else { return None };
        let size = (self.size * w).max(4.0);
        let l = Letters { font: FONTS[*font % FONTS.len()].into(), size, weight: if FONTS[*font % FONTS.len()] == "Impact" { 400 } else { 700 }, fill: hex(if *style == 2 { against(self.colour) } else { self.colour }), edge: (*style == 1).then(|| (hex(against(self.colour)), size * 0.14)) };
        let lines = l.wrap(text, w * 0.96);
        Some((l, lines))
    }

    /// Where it is, as shares of the picture.
    pub fn place(&self, w: f32, h: f32) -> Area {
        let around = |v: &[Spot]| {
            let (mut a, mut b) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
            for p in v { a = (a.0.min(p.0), a.1.min(p.1)); b = (b.0.max(p.0), b.1.max(p.1)); }
            area(a.0, a.1, b.0 - a.0, b.1 - a.1)
        };
        match &self.what {
            What::Pen(v) | What::Marker(v) => around(v),
            What::Text { .. } => {
                let Some((l, lines)) = self.letters(w) else { return Area::default() };
                let tw = lines.iter().map(|t| l.width(t)).fold(l.size * 0.5, f32::max) / w;
                let th = lines.len() as f32 * l.size * LINE / h;
                area(self.a.0 - tw / 2.0, self.a.1 - th / 2.0, tw, th)
            }
            _ => around(&[self.a, self.b]),
        }
    }

    fn points(&mut self, f: impl Fn(Spot) -> Spot) {
        self.a = f(self.a);
        self.b = f(self.b);
        if let What::Pen(v) | What::Marker(v) = &mut self.what {
            v.iter_mut().for_each(|p| *p = f(*p));
        }
    }
    pub fn shift(&mut self, dx: f32, dy: f32) {
        self.points(|p| (p.0 + dx, p.1 + dy));
    }
    /// Make it larger or smaller. `from` stays where it is.
    pub fn scale(&mut self, k: f32, from: Spot) {
        self.points(|p| (from.0 + (p.0 - from.0) * k, from.1 + (p.1 - from.1) * k));
        if matches!(self.what, What::Text { .. }) { self.size *= k; }
    }
    /// The picture under it was cut from one part to another.
    pub fn recut(&mut self, old: Area, new: Area) {
        self.points(|p| ((old.x + p.0 * old.w - new.x) / new.w, (old.y + p.1 * old.h - new.y) / new.h));
        self.size *= old.w / new.w;
    }
    /// The picture under it was turned to the right. `shape` is its old width over its height.
    pub fn turn(&mut self, shape: f32) {
        self.points(|p| (1.0 - p.1, p.0));
        self.size *= shape;
    }
    pub fn flip(&mut self) {
        self.points(|p| (1.0 - p.0, p.1));
    }
}

/// A smooth line through points.
fn path(v: &[Spot], w: f32, h: f32) -> String {
    let p: Vec<Spot> = v.iter().map(|p| (p.0 * w, p.1 * h)).collect();
    match &p[..] {
        [] => String::new(),
        [a] => format!("M{:.2} {:.2}l0.01 0", a.0, a.1),
        [a, .., z] => {
            let mut d = format!("M{:.2} {:.2}", a.0, a.1);
            for i in 1..p.len() - 1 {
                let m = ((p[i].0 + p[i + 1].0) / 2.0, (p[i].1 + p[i + 1].1) / 2.0);
                d += &format!("Q{:.2} {:.2} {:.2} {:.2}", p[i].0, p[i].1, m.0, m.1);
            }
            d + &format!("L{:.2} {:.2}", z.0, z.1)
        }
    }
}

fn vector(m: &Mark, w: f32, h: f32) -> String {
    let c = hex(m.colour);
    let line = (m.size * w).max(0.6);
    let (a, b) = ((m.a.0 * w, m.a.1 * h), (m.b.0 * w, m.b.1 * h));
    let (x, y, bw, bh) = (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs());
    let pen = format!("fill=\"none\" stroke=\"{c}\" stroke-width=\"{line:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"");
    let shape = if m.solid { format!("fill=\"{c}\"") } else { pen.clone() };
    match &m.what {
        What::Pen(v) => format!("<path d=\"{}\" {pen}/>", path(v, w, h)),
        What::Marker(v) => format!("<path d=\"{}\" {} opacity=\".45\"/>", path(v, w, h), pen.replace(&format!("stroke-width=\"{line:.2}\""), &format!("stroke-width=\"{:.2}\"", line * 4.0))),
        What::Line => format!("<path d=\"M{:.2} {:.2}L{:.2} {:.2}\" {pen}/>", a.0, a.1, b.0, b.1),
        What::Arrow => {
            let long = (b.0 - a.0).hypot(b.1 - a.1).max(0.1);
            let (ux, uy) = ((b.0 - a.0) / long, (b.1 - a.1) / long);
            let head = (line * 4.2).min(long);
            let neck = (b.0 - ux * head * 0.8, b.1 - uy * head * 0.8);
            let side = head * 0.52;
            format!("<path d=\"M{:.2} {:.2}L{:.2} {:.2}\" {pen}/><path d=\"M{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}z\" fill=\"{c}\" stroke=\"{c}\" stroke-width=\"{:.2}\" stroke-linejoin=\"round\"/>", a.0, a.1, neck.0, neck.1, b.0, b.1, b.0 - ux * head - uy * side, b.1 - uy * head + ux * side, b.0 - ux * head + uy * side, b.1 - uy * head - ux * side, line * 0.5)
        }
        What::Box => format!("<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{bw:.2}\" height=\"{bh:.2}\" rx=\"{:.2}\" {shape}/>", line * 0.8),
        What::Ring => format!("<ellipse cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" {shape}/>", x + bw / 2.0, y + bh / 2.0, bw / 2.0, bh / 2.0),
        What::Sign(v) => v.iter().map(|s| {
            let s: Vec<Spot> = s.iter().map(|p| ((x + p.0 * bw) / w, (y + p.1 * bh) / h)).collect();
            format!("<path d=\"{}\" {}/>", path(&s, w, h), pen.replace(&format!("stroke-width=\"{line:.2}\""), &format!("stroke-width=\"{:.2}\"", (bw * 0.012).max(0.8))))
        }).collect(),
        What::Text { style, .. } => {
            let Some((l, lines)) = m.letters(w) else { return String::new() };
            let high = lines.len() as f32 * l.size * LINE;
            let top = m.a.1 * h - high / 2.0;
            let mut o = String::new();
            if *style == 2 {
                for (i, t) in lines.iter().enumerate().filter(|t| !t.1.trim().is_empty()) {
                    let tw = l.width(t) + l.size * 0.7;
                    o += &format!("<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{tw:.2}\" height=\"{:.2}\" rx=\"{:.2}\" fill=\"{c}\"/>", m.a.0 * w - tw / 2.0, top + i as f32 * l.size * LINE - l.size * 0.06, l.size * (LINE + 0.14), l.size * 0.24);
                }
            }
            o + &l.lines(&lines, m.a.0 * w, top, "middle")
        }
        What::Picture(_) => String::new(),
    }
}

/// One mark by itself on clear ground, and the place of that picture. So it can be moved without drawing everything again.
pub fn alone(m: &Mark, w: f32, h: f32) -> Result<(RgbaImage, Area)> {
    let a = m.place(w, h);
    let line = m.size * w;
    let room = 3.0 + match m.what { What::Picture(_) => -3.0, What::Text { .. } => line * 0.6, What::Marker(_) | What::Arrow => line * 2.4, _ => line };
    let (x, y) = (a.x * w - room, a.y * h - room);
    let (bw, bh) = ((a.w * w + room * 2.0).max(1.0), (a.h * h + room * 2.0).max(1.0));
    let k = (3000.0 / bw.max(bh)).min(1.0);
    let (pw, ph) = (((bw * k).ceil() as u32).max(1), ((bh * k).ceil() as u32).max(1));
    let img = match &m.what {
        What::Picture(f) => gyre_tools::pic::open(f)?.resize_exact(pw, ph, imageops::FilterType::Triangle).to_rgba8(),
        _ => svg::draw(&format!("{}<g transform=\"scale({k}) translate({:.3} {:.3})\">{}</g></svg>", svg::open(pw, ph), -x, -y, vector(m, w, h)), pw, ph)?,
    };
    Ok((img, area(x / w, y / h, pw as f32 / k / w, ph as f32 / k / h)))
}

/// Put everything on a picture.
pub fn draw(img: &mut RgbaImage, marks: &[Mark]) -> Result<()> {
    let (w, h) = img.dimensions();
    let mut some = String::new();
    let flush = |img: &mut RgbaImage, some: &mut String| -> Result<()> {
        if !some.is_empty() {
            imageops::overlay(img, &svg::draw(&format!("{}{some}</svg>", svg::open(w, h)), w, h)?, 0, 0);
            some.clear();
        }
        Ok(())
    };
    for m in marks {
        if let What::Picture(f) = &m.what {
            flush(img, &mut some)?;
            let a = m.place(w as f32, h as f32);
            let (pw, ph) = ((a.w * w as f32).round().max(1.0) as u32, (a.h * h as f32).round().max(1.0) as u32);
            // a picture that is gone is left out, the rest still counts
            if let Ok(p) = gyre_tools::pic::open(f) {
                imageops::overlay(img, &p.resize_exact(pw.min(12_000), ph.min(12_000), imageops::FilterType::Triangle).to_rgba8(), (a.x * w as f32).round() as i64, (a.y * h as f32).round() as i64);
            }
        } else {
            some += &vector(m, w as f32, h as f32);
        }
    }
    flush(img, &mut some)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(what: What) -> Mark {
        Mark { what, a: (0.25, 0.25), b: (0.75, 0.75), colour: [1.0, 0.0, 0.0], size: 0.02, solid: false }
    }

    #[test]
    fn marks_land_where_they_should_and_survive_a_cut() {
        let mut img = RgbaImage::from_pixel(400, 200, image::Rgba([255; 4]));
        draw(&mut img, &[mark(What::Line)]).unwrap();
        assert_eq!(img.get_pixel(200, 100).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(20, 100).0, [255; 4]);
        // the same line after its left half was cut away
        let mut m = mark(What::Line);
        m.recut(area(0.0, 0.0, 1.0, 1.0), area(0.5, 0.0, 0.5, 1.0));
        assert_eq!((m.a.0, m.b.0, m.size), (-0.5, 0.5, 0.04));
        // four turns to the right change nothing
        let (mut t, mut shape) = (mark(What::Pen(vec![(0.1, 0.2), (0.3, 0.4)])), 2.0);
        for _ in 0..4 { t.turn(shape); shape = 1.0 / shape; }
        assert!((t.a.0 - 0.25).abs() < 1e-5 && (t.size - 0.02).abs() < 1e-6);
    }

    /// A mark that is drawn alone and laid over the picture looks the same as one that is drawn into it.
    #[test]
    fn a_mark_alone_is_the_same_mark() {
        let sign = What::Sign(vec![vec![(0.0, 0.0), (0.5, 1.0), (1.0, 0.2)]]);
        for what in [What::Text { text: "Hello there".into(), font: 1, style: 1 }, What::Text { text: "One\ntwo".into(), font: 2, style: 2 }, What::Box, What::Ring, What::Arrow, sign, What::Marker(vec![(0.3, 0.3), (0.5, 0.6), (0.7, 0.4)])] {
            let mut m = mark(what.clone());
            if let What::Text { .. } = what { (m.a, m.size) = ((0.5, 0.5), 0.06); }
            let (w, h) = (600u32, 400u32);
            let ground = RgbaImage::from_pixel(w, h, image::Rgba([40, 90, 160, 255]));
            let (mut all, mut laid) = (ground.clone(), ground);
            draw(&mut all, std::slice::from_ref(&m)).unwrap();
            let (img, at) = alone(&m, w as f32, h as f32).unwrap();
            imageops::overlay(&mut laid, &img, (at.x * w as f32).round() as i64, (at.y * h as f32).round() as i64);
            let sum = |i: &RgbaImage| i.pixels().map(|p| p[0] as i64 + p[1] as i64 + p[2] as i64).sum::<i64>();
            let far = all.pixels().zip(laid.pixels()).filter(|(a, b)| a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 150)).count();
            assert!(far < 500, "{what:?}: {far} pixels are far off");
            assert!((sum(&all) - sum(&laid)).abs() < sum(&all) / 400, "{what:?}: something is cut off");
        }
    }

    #[test]
    fn words_have_a_place_and_can_grow() {
        let mut m = mark(What::Text { text: "Hello there".into(), font: 1, style: 2 });
        (m.a, m.size) = ((0.5, 0.5), 0.05);
        let a = m.place(1000.0, 500.0);
        assert!((a.x + a.w / 2.0 - 0.5).abs() < 0.01 && a.w > 0.2 && a.w < 0.4, "{a:?}");
        m.scale(2.0, m.a);
        assert!((m.place(1000.0, 500.0).w / a.w - 2.0).abs() < 0.05);
        let mut img = RgbaImage::new(500, 250);
        draw(&mut img, &[m]).unwrap();
        assert!(img.pixels().any(|p| p[0] == 255 && p[3] == 255) && img.get_pixel(2, 2)[3] == 0);
    }
}
