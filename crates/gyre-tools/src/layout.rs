//! What is on the pages of a PDF: words with their places, pictures, and the paragraphs, headings and tables they make.

use crate::doc::{Block, Doc, Run};
use crate::{pdf, pic, win};
use anyhow::{bail, Result};
use hayro_interpret::font::{Glyph, GlyphRun};
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::kurbo::{Affine, BezPath, Point, Rect};
use hayro_interpret::{interpret_page, BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageData, ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask};
use image::{DynamicImage, RgbImage, RgbaImage};
use std::collections::HashMap;
use std::path::Path;

/// One word. `x` is its left edge and `y` its base line, both from the top left, in points.
#[derive(Debug, Clone, Default)]
pub struct Word {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
}

pub struct Shot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub img: DynamicImage,
}

#[derive(Default)]
pub struct Page {
    pub w: f32,
    pub h: f32,
    pub words: Vec<Word>,
    pub shots: Vec<Shot>,
}

fn load(src: &Path, password: &str) -> Result<Pdf> {
    let data = std::fs::read(src)?;
    if password.is_empty() {
        if let Ok(p) = Pdf::new(data) {
            return Ok(p);
        }
    }
    // let the other reader deal with passwords and damage
    let mut d = pdf::open(src, password)?;
    let mut out = Vec::new();
    d.save_to(&mut out)?;
    Pdf::new(out).map_err(|_| anyhow::anyhow!("This PDF can not be read"))
}

/// Every page as a drawing.
pub fn svgs(src: &Path, password: &str) -> Result<Vec<String>> {
    let p = load(src, password)?;
    let cache = hayro_svg::RenderCache::new();
    let white = hayro_svg::SvgRenderSettings { bg_color: [255, 255, 255, 255] };
    Ok(p.pages().iter().map(|page| hayro_svg::convert(page, &cache, &InterpreterSettings::default(), &white)).collect())
}

pub fn read(src: &Path, password: &str) -> Result<Vec<Page>> {
    read_with(src, password, false)
}

fn read_with(src: &Path, password: &str, shots: bool) -> Result<Vec<Page>> {
    let p = load(src, password)?;
    let cache = InterpreterCache::new();
    let mut out = Vec::new();
    for page in p.pages().iter() {
        let (w, h) = page.render_dimensions();
        let t: Affine = hayro_interpret::TransformExt::to_kurbo(&page.initial_transform(true));
        let mut cx = Context::new(t, Rect::new(0.0, 0.0, w as f64, h as f64), &cache, p.xref(), InterpreterSettings::default());
        let mut r = Reader { page: Page { w, h, ..Default::default() }, fonts: HashMap::new(), end: None, shots };
        interpret_page(page, &mut cx, &mut r);
        let mut page = r.page;
        page.words.retain_mut(|w| { w.text = w.text.trim().to_string(); !w.text.is_empty() });
        page.words.dedup_by(|b, a| a.text == b.text && (a.x - b.x).abs() < a.size * 0.12 && (a.y - b.y).abs() < a.size * 0.12 && { a.bold = true; true });
        out.push(page);
    }
    Ok(out)
}

struct Reader {
    page: Page,
    fonts: HashMap<u128, (bool, bool, bool)>,
    /// Where the pen stands after the last letter.
    end: Option<(f32, f32)>,
    shots: bool,
}

impl Device<'_> for Reader {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'_>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'_>>, _: BlendMode, _: bool, _: bool) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, '_>, props: DrawProps<'_>, _: &DrawMode) {
        for g in run.glyphs() {
            let t = props.transform * g.transform();
            let at = t * Point::ZERO;
            let (wide, up, look) = match &**g {
                Glyph::Outline(o) => {
                    let key = o.identifier().font_key();
                    let look = *self.fonts.entry(key).or_insert_with(|| {
                        let f = o.font_data();
                        let name = f.as_ref().and_then(|f| f.postscript_name.clone()).unwrap_or_default().to_lowercase();
                        let is = |l: &[&str]| l.iter().any(|w| name.contains(w));
                        (f.as_ref().and_then(|f| f.weight).is_some_and(|w| w >= 600) || is(&["bold", "black", "heavy", "semibold"]), f.as_ref().is_some_and(|f| f.is_italic) || is(&["italic", "oblique"]), f.as_ref().is_some_and(|f| f.is_monospace) || is(&["mono", "courier", "consol"]))
                    });
                    (o.advance_width().unwrap_or(500.0), 1000.0, look)
                }
                // hand-made fonts say how wide a letter is in their own units, which is close enough
                Glyph::Type3(o) => (o.advance_width().unwrap_or(500.0), 1000.0, (false, false, false)),
            };
            let size = ((t * Point::new(0.0, up)) - at).hypot() as f32;
            let far = t * Point::new(wide as f64, 0.0);
            let (x, y, ex, ey) = (at.x as f32, at.y as f32, far.x as f32, far.y as f32);
            if !(size > 0.5 && size < 2000.0) {
                continue;
            }
            // words that stand on their side would only confuse the lines
            let flat = (ey - y).abs() < (ex - x).abs().max(0.01) * 0.5;
            let text = match g.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(s)) => s,
                None => String::new(),
            };
            let text: String = text.chars().map(|c| match c { '\u{fb01}' => "fi".into(), '\u{fb02}' => "fl".into(), '\u{fb00}' => "ff".into(), '\u{fb03}' => "ffi".into(), '\u{fb04}' => "ffl".into(), '\u{a0}' => " ".into(), '\u{ad}' => "-".into(), c if c.is_control() => String::new(), c => c.to_string() }).collect();
            if text.is_empty() || !flat {
                self.end = None;
                continue;
            }
            let near = self.end.is_some_and(|(lx, ly)| (ly - y).abs() < size * 0.15 && x - lx < size * 0.17 && x - lx > -size * 0.6);
            self.end = Some((ex, y));
            if text.trim().is_empty() {
                self.end = None;
                continue;
            }
            match self.page.words.last_mut() {
                Some(w) if near && (w.size - size).abs() < size * 0.35 => {
                    w.text += &text;
                    w.w = (ex - w.x).max(w.w);
                }
                _ => self.page.words.push(Word { text, x, y, w: ex - x, size, bold: look.0, italic: look.1, mono: look.2 }),
            }
        }
    }

    fn draw_image(&mut self, image: Image<'_, '_>, p: ImageDrawProps<'_>) {
        let Image::Raster(r) = image else { return };
        if !self.shots {
            return;
        }
        let page = &mut self.page;
        r.with_rgba(
            |i, a| {
                let (data, w, h) = match i {
                    ImageData::Rgb(c) => (c.data.to_vec(), c.width, c.height),
                    ImageData::Luma(l) => (l.data.iter().flat_map(|g| [*g; 3]).collect(), l.width, l.height),
                };
                let Some(rgb) = RgbImage::from_raw(w, h, data) else { return };
                let img = match a {
                    Some(a) if a.width == w && a.height == h => DynamicImage::ImageRgba8(RgbaImage::from_fn(w, h, |x, y| { let c = rgb.get_pixel(x, y); image::Rgba([c[0], c[1], c[2], a.data[(y * w + x) as usize]]) })),
                    _ => DynamicImage::ImageRgb8(rgb),
                };
                let b = p.transform.transform_rect_bbox(Rect::new(0.0, 0.0, w as f64, h as f64));
                let b = b.intersect(Rect::new(0.0, 0.0, page.w as f64, page.h as f64));
                if b.width() > 8.0 && b.height() > 8.0 {
                    page.shots.push(Shot { x: b.x0 as f32, y: b.y0 as f32, w: b.width() as f32, h: b.height() as f32, img });
                }
            },
            None,
        );
    }
}

/// Words that stand next to each other on one line, without a wide gap.
#[derive(Debug, Clone)]
struct Piece {
    words: Vec<Word>,
    x: f32,
    r: f32,
    y: f32,
    size: f32,
}

fn pieces(words: &[Word]) -> Vec<Piece> {
    let mut v = words.to_vec();
    v.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut rows: Vec<Vec<Word>> = Vec::new();
    for w in v {
        // small raised or lowered marks belong to the line they hang on
        match rows.iter_mut().rev().take(4).find(|r| { let l = &r[0]; (l.y - w.y).abs() < l.size.max(w.size) * 0.38 }) {
            Some(r) => { if w.size > r[0].size * 1.3 { r.insert(0, w) } else { r.push(w) } }
            None => rows.push(vec![w]),
        }
    }
    let mut out = Vec::new();
    for mut r in rows {
        let y = r[0].y;
        r.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut cur: Vec<Word> = Vec::new();
        for w in r {
            if let Some(l) = cur.last() {
                if w.x - (l.x + l.w) > l.size.max(w.size) * 1.35 {
                    out.push(piece(std::mem::take(&mut cur), y));
                }
            }
            cur.push(w);
        }
        if !cur.is_empty() {
            out.push(piece(cur, y));
        }
    }
    out
}

fn piece(words: Vec<Word>, y: f32) -> Piece {
    let size = words.iter().map(|w| w.size).fold(0.0, f32::max);
    Piece { x: words[0].x, r: words.iter().map(|w| w.x + w.w).fold(0.0, f32::max), y, size, words }
}

fn mid(mut v: Vec<f32>) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

enum Part {
    Lines(Vec<Piece>),
    Table(Vec<Vec<Vec<Word>>>, f32),
}

/// Cut a page into tables, columns and runs of lines, in the order one reads them.
fn cut(p: Vec<Piece>, out: &mut Vec<Part>, deep: u32) {
    if p.is_empty() {
        return;
    }
    // rows that have the same places filled in, one after the other, are a table
    let mut rows: Vec<Vec<Piece>> = Vec::new();
    for q in p {
        match rows.last_mut() {
            Some(r) if (r[0].y - q.y).abs() < q.size.max(r[0].size) * 0.4 => r.push(q),
            _ => rows.push(vec![q]),
        }
    }
    let mut i = 0;
    let mut rest: Vec<Piece> = Vec::new();
    while i < rows.len() {
        if let Some((n, t, y)) = table(&rows[i..]) {
            columns(std::mem::take(&mut rest), out, deep);
            out.push(Part::Table(t, y));
            i += n;
        } else {
            rest.extend(rows[i].iter().cloned());
            i += 1;
        }
    }
    columns(rest, out, deep);
}

/// How many rows from here on make a table, and its cells.
fn table(rows: &[Vec<Piece>]) -> Option<(usize, Vec<Vec<Vec<Word>>>, f32)> {
    if rows[0].len() < 2 {
        return None;
    }
    let size = rows[0][0].size;
    let mut n = 0;
    let mut skipped = 0;
    let mut cols: Vec<(f32, f32)> = rows[0].iter().map(|p| (p.x, p.r)).collect();
    let mut last = rows[0][0].y;
    for r in rows {
        if r[0].y - last > size * 4.5 {
            break;
        }
        // every piece has to land in one column, or open a new one between two others
        let mut c = cols.clone();
        let fits = r.iter().all(|p| {
            let hit: Vec<usize> = c.iter().enumerate().filter(|(_, c)| p.x < c.1 + size * 0.4 && p.r > c.0 - size * 0.4).map(|c| c.0).collect();
            match hit[..] {
                [k] => { c[k] = (c[k].0.min(p.x), c[k].1.max(p.r)); true }
                [] => { let at = c.partition_point(|c| c.0 < p.x); c.insert(at, (p.x, p.r)); true }
                _ => false,
            }
        });
        if !fits || (r.len() < 2 && skipped >= 1) {
            break;
        }
        skipped = if r.len() < 2 { skipped + 1 } else { 0 };
        cols = c;
        last = r[0].y;
        n += 1;
    }
    n -= skipped.min(n);
    // text in columns looks alike, but its lines are long and fill their column
    let long = rows[..n].iter().flatten().filter(|p| p.words.len() > 7).count();
    let all: usize = rows[..n].iter().map(Vec::len).sum();
    if n < 2 || cols.len() < 2 || long * 3 > all || (n == 2 && cols.len() == 2 && all < 4) {
        return None;
    }
    let mut t: Vec<Vec<Vec<Word>>> = Vec::new();
    for r in &rows[..n] {
        let mut row = vec![Vec::new(); cols.len()];
        for p in r {
            let k = cols.iter().position(|c| p.x < c.1 + size * 0.4 && p.r > c.0 - size * 0.4).unwrap_or(0);
            let cell: &mut Vec<Word> = &mut row[k];
            cell.extend(p.words.clone());
        }
        // a second line of a cell belongs to the row above
        let more = r.len() < 2 && row[0].is_empty();
        match t.last_mut() {
            Some(l) if more => l.iter_mut().zip(row).for_each(|(a, b)| a.extend(b)),
            _ => t.push(row),
        }
    }
    Some((n, t, rows[0][0].y))
}

fn columns(p: Vec<Piece>, out: &mut Vec<Part>, deep: u32) {
    if p.is_empty() {
        return;
    }
    let lines = |mut p: Vec<Piece>, out: &mut Vec<Part>| { p.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))); out.push(Part::Lines(p)) };
    if deep > 6 || p.len() < 4 {
        return lines(p, out);
    }
    let size = mid(p.iter().map(|p| p.size).collect());
    let (l, r) = (p.iter().map(|p| p.x).fold(f32::MAX, f32::min), p.iter().map(|p| p.r).fold(0.0, f32::max));
    // an empty strip from top to bottom, with a good number of lines on both sides
    let mut edges: Vec<(f32, f32)> = p.iter().map(|p| (p.x, p.r)).collect();
    edges.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut far = edges[0].1;
    let mut best: Option<(f32, f32)> = None;
    for e in &edges {
        if e.0 - far > size * 0.9 && best.is_none_or(|b| e.0 - far > b.1) {
            best = Some(((e.0 + far) / 2.0, e.0 - far));
        }
        far = far.max(e.1);
    }
    if let Some((x, _)) = best {
        let (a, b): (Vec<_>, Vec<_>) = p.iter().cloned().partition(|p| p.x < x);
        if a.len() >= 3 && b.len() >= 3 {
            columns(a, out, deep + 1);
            return columns(b, out, deep + 1);
        }
    }
    // a wide line, such as a title, may stand in the way of a strip that is there below it
    if let Some(i) = p.iter().position(|q| q.r - q.x > (r - l) * 0.62) {
        let y = p[i].y;
        let (up, rest): (Vec<_>, Vec<_>) = p.iter().cloned().partition(|q| q.y < y - size * 0.4);
        let (own, down): (Vec<_>, Vec<_>) = rest.into_iter().partition(|q| q.y < y + size * 0.4);
        let split = |v: &[Piece]| { let m = (l + r) / 2.0; v.iter().filter(|q| q.r < m + size).count() >= 3 && v.iter().filter(|q| q.x > m - size).count() >= 3 };
        if split(&up) || split(&down) {
            columns(up, out, deep + 1);
            lines(own, out);
            return columns(down, out, deep + 1);
        }
    }
    lines(p, out)
}

/// The size most of the words are written in.
fn usual_size(pages: &[Page]) -> f32 {
    let mut n: HashMap<i32, usize> = HashMap::new();
    for w in pages.iter().flat_map(|p| &p.words) {
        *n.entry((w.size * 2.0).round() as i32).or_default() += w.text.chars().count();
    }
    n.into_iter().max_by_key(|n| n.1).map_or(11.0, |n| n.0 as f32 / 2.0)
}

fn runs(words: &[Word]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for w in words {
        match out.last_mut() {
            Some(r) if r.bold == w.bold && r.italic == w.italic && r.code == w.mono => { r.text += " "; r.text += &w.text; }
            Some(r) => { r.text.push(' '); out.push(Run { text: w.text.clone(), bold: w.bold, italic: w.italic, code: w.mono, ..Default::default() }) }
            None => out.push(Run { text: w.text.clone(), bold: w.bold, italic: w.italic, code: w.mono, ..Default::default() }),
        }
    }
    out
}

fn mark(t: &str) -> Option<(Option<u32>, &str)> {
    let c = t.chars().next()?;
    if "•‣▪●○◦■–·∙\u{f0b7}\u{f0a7}".contains(c) && (t.chars().count() == 1 || t[c.len_utf8()..].starts_with(' ')) {
        return Some((None, t[c.len_utf8()..].trim_start()));
    }
    let n: String = t.chars().take_while(char::is_ascii_digit).collect();
    let rest = &t[n.len()..];
    (!n.is_empty() && n.len() < 3 && (rest.starts_with(". ") || rest.starts_with(") "))).then(|| (n.parse().ok(), rest[1..].trim_start()))
}

/// The document as headings, paragraphs, lists, tables and pictures.
pub fn doc(src: &Path, password: &str, cx: crate::Cx) -> Result<Doc> {
    let mut pages = read_with(src, password, true)?;
    if pages.iter().all(|p| p.words.is_empty()) && win::can_read_text() {
        // a scan: read it off the pictures
        let shown = win::Pages::from_bytes(&std::fs::read(src)?, password)?;
        let n = pages.len();
        for (i, p) in pages.iter_mut().enumerate() {
            cx.go_on()?;
            (cx.say)(i as f32 / n as f32 * 0.9);
            let img = shown.draw_at(i as u32, 200.0)?;
            let k = p.w / img.width() as f32;
            for l in win::read_words(&img)? {
                let size = mid(l.iter().map(|w| w.at.h * k).collect()) * 1.25;
                let y = l.iter().map(|w| (w.at.y + w.at.h * 0.82) * k).sum::<f32>() / l.len().max(1) as f32;
                p.words.extend(l.into_iter().map(|w| Word { text: w.text, x: w.at.x * k, y, w: w.at.w * k, size, ..Default::default() }));
            }
            p.shots.clear();
        }
    }
    if pages.iter().all(|p| p.words.is_empty() && p.shots.is_empty()) {
        bail!("There is no text in this PDF");
    }
    let base = usual_size(&pages);
    // sizes above the usual one, largest first, become the levels of headings
    let mut big: Vec<i32> = pages.iter().flat_map(|p| &p.words).filter(|w| w.size > base * 1.14).map(|w| (w.size * 2.0).round() as i32).collect();
    big.sort_unstable_by(|a, b| b.cmp(a));
    big.dedup_by(|a, b| (*a - *b).abs() <= 1);
    let level = |s: f32| -> Option<u8> { (s > base * 1.14).then(|| (big.iter().position(|b| (*b as f32 / 2.0) <= s + 0.6).unwrap_or(5) as u8 + 1).min(6)) };
    let again = furniture(&pages);
    let mut out = Doc::default();
    let count = pages.len();
    for (i, p) in pages.into_iter().enumerate() {
        cx.go_on()?;
        if i > 0 && !matches!(out.blocks.last(), None | Some(Block::Break)) {
            out.blocks.push(Block::Break);
        }
        let words: Vec<Word> = p.words.iter().filter(|w| !again.iter().any(|(y, t)| (w.y - y).abs() < 3.0 && t.contains(&digits(&w.text)))).cloned().collect();
        let mut parts = Vec::new();
        cut(pieces(&words), &mut parts, 0);
        let mut blocks: Vec<(f32, Block)> = Vec::new();
        for part in parts {
            match part {
                Part::Table(t, y) => blocks.push((y, Block::Table(t.into_iter().map(|r| r.into_iter().map(|c| runs(&c)).collect()).collect()))),
                Part::Lines(l) => paragraphs(l, &level, &mut blocks),
            }
        }
        // pictures go in front of the first thing below them, but whole-page scans and tiny marks stay out
        let mut at = 0.0f32;
        for s in &p.shots {
            if s.w * s.h > p.w * p.h * 0.9 && !p.words.is_empty() || s.w.min(s.h) < 14.0 {
                continue;
            }
            let b = Block::Picture { data: if s.img.color().has_alpha() { pic::png(&s.img, &pic::Save::default())? } else { pic::jpg(&s.img, 88)? }, ext: if s.img.color().has_alpha() { "png" } else { "jpg" }.into(), wide: s.w / p.w };
            let k = blocks.iter().position(|b| b.0 > s.y.max(at)).unwrap_or(blocks.len());
            blocks.insert(k, (s.y, b));
            at = at.max(0.0);
        }
        out.blocks.extend(blocks.into_iter().map(|b| b.1));
        (cx.say)(0.9 + 0.1 * i as f32 / count as f32);
    }
    // a sentence that goes on after a page break is one paragraph
    let mut k = 1;
    while k + 1 < out.blocks.len() {
        if matches!(out.blocks[k], Block::Break) {
            let open = matches!(&out.blocks[k - 1], Block::Para(r) if r.last().is_some_and(|r| r.text.trim_end().ends_with(|c: char| c.is_lowercase() || c == ',' || c == '-')));
            let on = matches!(&out.blocks[k + 1], Block::Para(r) if r.first().is_some_and(|r| r.text.starts_with(char::is_lowercase)));
            if open && on {
                let Block::Para(more) = out.blocks.remove(k + 1) else { unreachable!() };
                out.blocks.remove(k);
                if let Block::Para(r) = &mut out.blocks[k - 1] {
                    glue(r, more);
                }
                continue;
            }
        }
        k += 1;
    }
    let facts = pdf::facts(src, password).unwrap_or_default();
    let of = |k: &str| facts.iter().find(|f| f.0 == k).map(|f| f.1.clone()).unwrap_or_default();
    (out.title, out.author) = (of("Title"), of("Author"));
    Ok(out)
}

fn digits(t: &str) -> String {
    t.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect()
}

/// Page numbers and running titles: the same words at the same height on most pages.
fn furniture(pages: &[Page]) -> Vec<(f32, Vec<String>)> {
    if pages.len() < 3 {
        return Vec::new();
    }
    let mut seen: HashMap<(i32, String), usize> = HashMap::new();
    for p in pages {
        let mut own: Vec<(i32, String)> = p.words.iter().filter(|w| w.y < p.h * 0.09 || w.y > p.h * 0.91).map(|w| ((w.y / 3.0).round() as i32, digits(&w.text))).collect();
        own.sort();
        own.dedup();
        own.into_iter().for_each(|o| *seen.entry(o).or_default() += 1);
    }
    let mut out: HashMap<i32, Vec<String>> = HashMap::new();
    for ((y, t), n) in seen {
        if n * 2 > pages.len() {
            out.entry(y).or_default().push(t);
        }
    }
    out.into_iter().map(|(y, t)| (y as f32 * 3.0, t)).collect()
}

fn glue(a: &mut Vec<Run>, b: Vec<Run>) {
    let hyphen = a.last().is_some_and(|r| { let t = r.text.trim_end(); t.ends_with('-') && t.chars().rev().nth(1).is_some_and(char::is_alphabetic) }) && b.first().is_some_and(|r| r.text.starts_with(char::is_lowercase));
    if let Some(l) = a.last_mut() {
        let t = l.text.trim_end().len();
        l.text.truncate(if hyphen { t - 1 } else { t });
        if !hyphen {
            l.text.push(' ');
        }
    }
    for r in b {
        match a.last_mut() {
            Some(l) if l.same_look(&r) => l.text += &r.text,
            _ => a.push(r),
        }
    }
}

fn paragraphs(l: Vec<Piece>, level: &dyn Fn(f32) -> Option<u8>, out: &mut Vec<(f32, Block)>) {
    let right = l.iter().map(|p| p.r).fold(0.0, f32::max);
    let left = mid(l.iter().map(|p| p.x).collect());
    // the usual step from one line to the next
    let mut steps: Vec<f32> = l.windows(2).map(|w| w[1].y - w[0].y).filter(|s| *s > 1.0).collect();
    steps.sort_by(f32::total_cmp);
    let step = steps.get(steps.len() / 3).copied().unwrap_or(14.0);
    let mut prev: Option<Piece> = None;
    for p in l {
        let r = runs(&p.words);
        let text: String = r.iter().map(|r| r.text.as_str()).collect();
        let lv = level(p.size);
        let start = mark(&text);
        let same = prev.as_ref().is_some_and(|q| {
            let near = p.y - q.y < step.max(p.size * 1.15) * 1.32;
            let alike = (p.size - q.size).abs() < p.size * 0.12;
            let indent = p.x - q.x > p.size * 0.9 && start.is_none() && (q.x - left).abs() < p.size && lv.is_none() && !matches!(out.last(), Some((_, Block::Item { .. })));
            // a line that stops early ends its paragraph
            let full = q.r > right - (right - left) * 0.22 || lv.is_some();
            near && alike && !indent && full && start.is_none() && p.y > q.y
        });
        let bold = !p.words.is_empty() && p.words.iter().all(|w| w.bold);
        match out.last_mut() {
            Some((_, Block::Head(l, a))) if same && Some(*l) == lv => glue(a, r),
            Some((_, Block::Para(a) | Block::Item { runs: a, .. })) if same && lv.is_none() => glue(a, r),
            _ => {
                let b = match (lv, start) {
                    (Some(l), _) => Block::Head(l, r.into_iter().map(|r| Run { bold: false, ..r }).collect()),
                    (None, Some((n, rest))) => {
                        let mut r = r;
                        let mut cut = text.len() - rest.len();
                        while cut > 0 && !r.is_empty() {
                            let k = cut.min(r[0].text.len());
                            r[0].text.drain(..k);
                            cut -= k;
                            if r[0].text.is_empty() { r.remove(0); }
                        }
                        Block::Item { level: if p.x > left + p.size * 1.6 { 1 } else { 0 }, number: n, runs: r }
                    }
                    // a short line in bold on its own is a small heading
                    (None, None) if bold && text.chars().count() < 80 && !text.ends_with(['.', ':', ',']) => Block::Head(4, r.into_iter().map(|r| Run { bold: false, ..r }).collect()),
                    _ => Block::Para(r),
                };
                out.push((p.y, b));
            }
        }
        prev = Some(p);
    }
}

/// The tables of the document, or its words as rows when it has none.
pub fn tables(src: &Path, password: &str) -> Result<Vec<(String, Vec<Vec<String>>)>> {
    let mut out = Vec::new();
    let plain = |w: &[Word]| w.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    for (i, p) in read(src, password)?.into_iter().enumerate() {
        let mut parts = Vec::new();
        cut(pieces(&p.words), &mut parts, 0);
        for part in parts {
            if let Part::Table(t, _) = part {
                out.push((format!("Page {}", i + 1), t.iter().map(|r| r.iter().map(|c| plain(c)).collect()).collect()));
            }
        }
    }
    Ok(out)
}

/// The words of the pages, line by line, with the gaps between columns kept.
pub fn plain(pages: &[Page]) -> String {
    let mut out = String::new();
    for (i, p) in pages.iter().enumerate() {
        if i > 0 {
            out += "\r\n\u{c}";
        }
        let mut parts = Vec::new();
        cut(pieces(&p.words), &mut parts, 0);
        for part in parts {
            let rows: Vec<(f32, f32, String)> = match part {
                Part::Table(t, y) => t.iter().map(|r| (y, 0.0, r.iter().map(|c| c.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\t"))).collect(),
                Part::Lines(l) => l.into_iter().map(|p| (p.y, p.size, p.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "))).collect(),
            };
            let mut last = f32::MAX;
            for (y, size, t) in rows {
                if y - last > size * 1.9 && size > 0.0 {
                    out += "\r\n";
                }
                last = y;
                out += &t;
                out += "\r\n";
            }
            out += "\r\n";
        }
    }
    out.trim().to_string() + "\r\n"
}
