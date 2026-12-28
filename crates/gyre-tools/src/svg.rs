//! Drawing SVG, which is also how Gyre writes text, arrows and boxes on pictures.

use anyhow::{anyhow, Context, Result};
use image::RgbaImage;
use resvg::{tiny_skia, usvg};
use std::path::Path;
use std::sync::OnceLock;

fn fonts() -> &'static usvg::FontdbResolver {
    static F: OnceLock<usvg::FontdbResolver> = OnceLock::new();
    F.get_or_init(usvg::FontdbResolver::system)
}

fn tree(data: &[u8], beside: Option<&Path>) -> Result<usvg::Tree> {
    let opt = usvg::Options { resources_dir: beside.map(Into::into), font_family: "Segoe UI".into(), ..Default::default() };
    let with = usvg::Resolvers { font: fonts(), ..Default::default() };
    usvg::Tree::from_data(data, &opt, &with).map_err(|e| anyhow!("This SVG can not be read: {e}"))
}

/// Load the fonts early, so the first text is there at once.
pub fn warm_up() {
    fonts();
}

/// Draw an SVG at its own size, or so its longest side is `longest`.
pub fn draw_file(path: &Path, longest: Option<u32>) -> Result<RgbaImage> {
    let t = tree(&std::fs::read(path)?, path.parent())?;
    let own = t.size().width().max(t.size().height());
    // most SVG files are icons a few pixels wide: draw those large enough to be useful
    let scale = longest.map_or(if own < 512.0 { 1024.0 / own } else { 1.0 }, |l| l as f32 / own).min(12_000.0 / own);
    paint(&t, scale, 0, 0)
}

/// Draw SVG text on a clear picture of exactly this size.
pub fn draw(svg: &str, w: u32, h: u32) -> Result<RgbaImage> {
    let t = tree(svg.as_bytes(), None)?;
    paint(&t, w as f32 / t.size().width(), w, h)
}

fn paint(t: &usvg::Tree, scale: f32, w: u32, h: u32) -> Result<RgbaImage> {
    let (w, h) = if w > 0 { (w, h) } else { ((t.size().width() * scale).round().max(1.0) as u32, (t.size().height() * scale).round().max(1.0) as u32) };
    let mut pix = tiny_skia::Pixmap::new(w, h).context("This picture is too large")?;
    resvg::render(t, tiny_skia::Transform::from_scale(scale, scale), &mut pix.as_mut());
    let mut out = pix.take();
    for p in out.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    RgbaImage::from_raw(w, h, out).context("no picture")
}

pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}

/// How words are drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Letters {
    pub font: String,
    pub size: f32,
    pub weight: u32,
    pub fill: String,
    /// The outline's colour and width.
    pub edge: Option<(String, f32)>,
}

impl Letters {
    fn attrs(&self) -> String {
        let edge = self.edge.as_ref().map_or(String::new(), |(c, w)| format!(" stroke=\"{c}\" stroke-width=\"{w}\" stroke-linejoin=\"round\" paint-order=\"stroke\""));
        format!("font-family=\"{}, Segoe UI, Segoe UI Emoji\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\"{edge}", escape(&self.font), self.size, self.weight, self.fill)
    }

    /// The width of one line, in the same units as the size.
    pub fn width(&self, line: &str) -> f32 {
        if line.trim().is_empty() {
            return 0.0;
        }
        let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9000\" height=\"400\" xml:space=\"preserve\"><text x=\"0\" y=\"200\" {}>{}</text></svg>", self.attrs(), escape(line));
        tree(svg.as_bytes(), None).map_or(0.0, |t| t.root().abs_bounding_box().map_or(0.0, |b| b.width()))
    }

    /// Break text into lines that fit. Line breaks in the text are kept.
    pub fn wrap(&self, text: &str, room: f32) -> Vec<String> {
        let mut out = Vec::new();
        for part in text.split('\n') {
            let mut line = String::new();
            for word in part.split_whitespace() {
                let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if !line.is_empty() && self.width(&next) > room {
                    out.push(std::mem::replace(&mut line, word.to_string()));
                } else {
                    line = next;
                }
            }
            out.push(line);
        }
        out
    }

    /// Like `wrap`, with lines of about the same length, so no word is left alone at the end.
    pub fn even(&self, text: &str, room: f32) -> Vec<String> {
        let first = self.wrap(text, room);
        let (mut lo, mut hi, mut best) = (room * 0.35, room, first.clone());
        for _ in 0..7 {
            let mid = (lo + hi) / 2.0;
            let l = self.wrap(text, mid);
            if l.len() <= first.len() && l.iter().all(|t| self.width(t) <= room) {
                hi = mid;
                best = l;
            } else {
                lo = mid;
            }
        }
        best
    }

    /// Lines of text as SVG. `x` is the left, middle or right of the text, `y` the top of the first line.
    pub fn lines(&self, lines: &[String], x: f32, y: f32, anchor: &str) -> String {
        let mut o = format!("<g {} text-anchor=\"{anchor}\">", self.attrs());
        for (i, l) in lines.iter().enumerate() {
            o += &format!("<text xml:space=\"preserve\" x=\"{x:.2}\" y=\"{:.2}\">{}</text>", y + self.size * (0.94 + i as f32 * LINE), escape(l));
        }
        o + "</g>"
    }
}

/// The height of a line, as a share of the text size.
pub const LINE: f32 = 1.16;

pub fn open(w: u32, h: u32) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">")
}

/// Classic picture jokes: a line at the top, a line at the bottom, white with a black edge.
pub fn meme(w: u32, h: u32, top: &str, bottom: &str, large: f32) -> String {
    let large = large.clamp(0.2, 2.5);
    let (wf, hf) = (w as f32, h as f32);
    let mut o = open(w, h);
    let one = |text: &str, low: bool| {
        if text.trim().is_empty() {
            return String::new();
        }
        let text = text.to_uppercase();
        let mut l = Letters { font: "Impact".into(), size: ((wf / 8.5).min(hf / 5.0) * large).max(8.0), weight: 400, fill: "#fff".into(), edge: None };
        let lines = loop {
            let lines = l.even(&text, wf * 0.92);
            let tall = lines.len() as f32 * l.size * LINE;
            let wide = lines.iter().map(|t| l.width(t)).fold(0.0, f32::max);
            if (tall <= hf * if large > 1.0 { 0.48 } else { 0.36 } && wide <= wf * 0.95) || l.size < 9.0 {
                break lines;
            }
            l.size *= 0.88;
        };
        l.edge = Some(("#000".into(), l.size * 0.14));
        let tall = lines.len() as f32 * l.size * LINE;
        l.lines(&lines, wf / 2.0, if low { hf - tall - hf * 0.025 } else { hf * 0.02 }, "middle")
    };
    o += &one(top, false);
    o += &one(bottom, true);
    o + "</svg>"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_measured_wrapped_and_drawn() {
        let l = Letters { font: "Segoe UI".into(), size: 40.0, weight: 600, fill: "#f00".into(), edge: None };
        assert!(l.width("wwwwww") > l.width("iiiiii") * 1.8);
        let lines = l.wrap("one two three four five six", 200.0);
        assert!(lines.len() > 1 && lines.iter().all(|t| l.width(t) <= 200.0), "{lines:?}");
        let img = draw(&format!("{}{}</svg>", open(300, 80), l.lines(&["A <b> & \"c\"".into()], 10.0, 10.0, "start")), 300, 80).unwrap();
        assert!(img.pixels().any(|p| p.0 == [255, 0, 0, 255]));
    }

    #[test]
    fn a_long_joke_still_fits() {
        let img = draw(&meme(600, 400, "when the converter you made converts", &"a very long line ".repeat(9), 1.0), 600, 400).unwrap();
        // the edge of the picture stays clear and there is white and black in it
        assert!((0..400).all(|y| img.get_pixel(0, y)[3] == 0 && img.get_pixel(599, y)[3] == 0));
        for c in [255u8, 0] {
            assert!(img.pixels().any(|p| p.0 == [c, c, c, 255]));
        }
    }
}
