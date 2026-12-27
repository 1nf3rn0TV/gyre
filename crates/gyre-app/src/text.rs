//! Text through DirectWrite.

use anyhow::Result;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::{w, Interface, BOOL, HSTRING, PCWSTR};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_GRADIENT_STOP};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows_numerics::{Matrix3x2, Vector2};

/// The font for reading, the same as on the website.
pub const FALLBACK: &str = "Outfit, Segoe UI Variable Display, Segoe UI";
pub const CODE: &str = "JetBrains Mono, Cascadia Mono, Consolas";

/// The fonts of the built-in skins travel inside Gyre, so they look right on a PC that does not have them.
const OURS: [&[u8]; 8] = [
    include_bytes!("../fonts/outfit.ttf"),
    include_bytes!("../fonts/unbounded.ttf"),
    include_bytes!("../fonts/jetbrains-mono.ttf"),
    include_bytes!("../fonts/syncopate.ttf"),
    include_bytes!("../fonts/doto.ttf"),
    include_bytes!("../fonts/dela-gothic-one.ttf"),
    include_bytes!("../fonts/archivo.ttf"),
    include_bytes!("../fonts/tenor-sans.ttf"),
];

pub struct Text {
    dw: IDWriteFactory,
    /// Our own fonts, then the ones on this PC.
    fonts: Vec<IDWriteFontCollection>,
    /// Digits that are all as wide, so a number that counts does not shake.
    steady: Option<IDWriteTypography>,
    /// Every font family there is, by name.
    pub families: Vec<String>,
    found: RefCell<HashMap<String, (HSTRING, usize)>>,
    formats: RefCell<HashMap<(HSTRING, u32, i32), IDWriteTextFormat>>,
    /// Lines that were measured before, each with its words.
    known: RefCell<Known<(Rc<str>, Line)>>,
    /// The colours of blends, and the drawing device they were made for.
    blends: RefCell<(Option<ID2D1DeviceContext>, Known<ID2D1GradientStopCollection>)>,
}

/// Things that take a while to make and are asked for again with every picture, up to 240 times a second. What was not
/// asked for during the last few hundred new ones is forgotten.
pub struct Known<V> {
    new: HashMap<u64, V>,
    old: HashMap<u64, V>,
}
const KEPT: usize = 400;

impl<V> Default for Known<V> {
    fn default() -> Self {
        Known { new: HashMap::new(), old: HashMap::new() }
    }
}

impl<V: Clone> Known<V> {
    fn get(&mut self, key: u64) -> Option<V> {
        if let Some(v) = self.new.get(&key) {
            return Some(v.clone());
        }
        let v = self.old.remove(&key)?;
        self.put(key, v.clone());
        Some(v)
    }
    fn put(&mut self, key: u64, v: V) {
        if self.new.len() >= KEPT {
            self.old = std::mem::take(&mut self.new);
        }
        self.new.insert(key, v);
    }
}

fn number(of: impl std::hash::Hash) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    of.hash(&mut h);
    h.finish()
}

/// How a line is laid out. Lines that change after they were measured have a kind of their own, or stay out of the memory.
#[derive(Clone, Copy, PartialEq, Hash)]
enum How {
    Cut,
    Wrap,
    Centred,
    TwoRows,
}

fn ours(dw: &IDWriteFactory) -> Result<IDWriteFontCollection> {
    unsafe {
        let dw: IDWriteFactory5 = dw.cast()?;
        let loader = dw.CreateInMemoryFontFileLoader()?;
        dw.RegisterFontFileLoader(&loader)?;
        let set = dw.CreateFontSetBuilder()?;
        for f in OURS {
            set.AddFontFile(&loader.CreateInMemoryFontFileReference(&dw, f.as_ptr() as _, f.len() as u32, None)?)?;
        }
        Ok(dw.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()?)
    }
}

/// A piece of text that has been measured and is ready to draw.
#[derive(Clone)]
pub struct Line {
    layout: IDWriteTextLayout,
    pub w: f32,
    pub h: f32,
    /// The words themselves, kept only while a screen reader listens.
    said: Option<Rc<str>>,
}

pub fn rgba(c: [f32; 3], a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a }
}

impl Text {
    pub fn new() -> Result<Text> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut system = None;
            dw.GetSystemFontCollection(&mut system, false)?;
            let system = system.ok_or_else(|| anyhow::anyhow!("no fonts"))?;
            let fonts: Vec<_> = ours(&dw).ok().into_iter().chain([system]).collect();
            let mut families = Vec::new();
            for (f, i) in fonts.iter().flat_map(|f| (0..f.GetFontFamilyCount()).map(move |i| (f, i))) {
                let names = f.GetFontFamily(i)?.GetFamilyNames()?;
                let (mut at, mut there) = (0, BOOL(0));
                let _ = names.FindLocaleName(w!("en-us"), &mut at, &mut there);
                let at = if there.as_bool() { at } else { 0 };
                let mut buf = vec![0u16; names.GetStringLength(at)? as usize + 1];
                names.GetString(at, &mut buf)?;
                families.push(String::from_utf16_lossy(&buf[..buf.len() - 1]));
            }
            families.sort_by_key(|f| f.to_lowercase());
            families.dedup();
            let steady = dw.CreateTypography().ok().filter(|t| t.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 }).is_ok());
            Ok(Text { dw, fonts, steady, families, found: Default::default(), formats: Default::default(), known: Default::default(), blends: Default::default() })
        }
    }

    /// The first font of a list like "Outfit, Bahnschrift" that is there, and which collection has it.
    pub fn family(&self, list: &str) -> (HSTRING, usize) {
        if let Some(f) = self.found.borrow().get(list) {
            return f.clone();
        }
        let has = |f: &str| {
            let f = HSTRING::from(f);
            let (mut i, mut there) = (0, BOOL(0));
            let at = self.fonts.iter().position(|c| unsafe { c.FindFamilyName(&f, &mut i, &mut there) }.is_ok() && there.as_bool())?;
            Some((f, at))
        };
        let hit = list.split(',').chain(FALLBACK.split(',')).map(str::trim).filter(|f| !f.is_empty()).find_map(has);
        let hit = hit.unwrap_or((HSTRING::from("Segoe UI"), self.fonts.len() - 1));
        self.found.borrow_mut().insert(list.into(), hit.clone());
        hit
    }

    /// Measure text. `width` is where it is cut with an ellipsis, or where it wraps when `wrap` is on.
    pub fn line(&self, text: &str, font: &str, size: f32, weight: f32, width: f32, wrap: bool) -> Result<Line> {
        let how = if wrap { How::Wrap } else { How::Cut };
        self.once(how, text, font, size, weight, width, || self.made(text, font, size, weight, width, wrap))
    }

    /// Wrapped text, each row centred.
    pub fn centred(&self, text: &str, font: &str, size: f32, weight: f32, width: f32) -> Result<Line> {
        self.once(How::Centred, text, font, size, weight, width, || {
            let l = self.made(text, font, size, weight, width, true)?;
            unsafe {
                l.layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                l.layout.SetMaxWidth(l.w.ceil() + 1.0)?;
            }
            Ok(l)
        })
    }

    /// From the memory, or made now.
    #[allow(clippy::too_many_arguments)]
    fn once(&self, how: How, text: &str, font: &str, size: f32, weight: f32, width: f32, make: impl FnOnce() -> Result<Line>) -> Result<Line> {
        let key = number((how, text, font, size.to_bits(), weight.to_bits(), width.to_bits()));
        let hit = self.known.borrow_mut().get(key).filter(|k| *k.0 == *text);
        let (words, l) = match hit {
            Some(k) => k,
            None => {
                let k = (Rc::from(text), make()?);
                self.known.borrow_mut().put(key, k.clone());
                k
            }
        };
        Ok(Line { said: crate::speak::takes().then_some(words), ..l })
    }

    /// The colours of a blend, ready for a brush. Making them costs more than drawing with them.
    pub fn stops(&self, d: &ID2D1DeviceContext, stops: &[D2D1_GRADIENT_STOP]) -> Option<ID2D1GradientStopCollection> {
        let mut b = self.blends.borrow_mut();
        if b.0.as_ref() != Some(d) {
            *b = (Some(d.clone()), Known::default());
        }
        let key = number(stops.iter().map(|s| [s.position, s.color.r, s.color.g, s.color.b, s.color.a].map(f32::to_bits)).collect::<Vec<_>>());
        if let Some(g) = b.1.get(key) {
            return Some(g);
        }
        let t: ID2D1RenderTarget = d.cast().ok()?;
        let g = unsafe { t.CreateGradientStopCollection(stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) }.ok()?;
        b.1.put(key, g.clone());
        Some(g)
    }

    /// Measured anew, for text that is changed afterwards.
    fn made(&self, text: &str, font: &str, size: f32, weight: f32, width: f32, wrap: bool) -> Result<Line> {
        unsafe {
            let (family, from) = self.family(font);
            let size = (size * 4.0).round().max(4.0) as u32;
            // letters made of dots need all the ink they can get
            let weight = if family == *w!("Doto").to_string().unwrap_or_default().as_str() { 900.0 } else { weight };
            let key = (family.clone(), size, (weight as i32).clamp(100, 950));
            let cached = self.formats.borrow().get(&key).cloned();
            let format = match cached {
                Some(f) => f,
                None => {
                    let f = self.dw.CreateTextFormat(
                        &family,
                        &self.fonts[from],
                        DWRITE_FONT_WEIGHT(key.2),
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size as f32 / 4.0,
                        w!("en-us"),
                    )?;
                    self.formats.borrow_mut().insert(key, f.clone());
                    f
                }
            };
            let wide: Vec<u16> = text.encode_utf16().collect();
            let layout = self.dw.CreateTextLayout(&wide, &format, width.max(1.0), 4096.0)?;
            layout.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            if !wrap {
                let dots = self.dw.CreateEllipsisTrimmingSign(&format)?;
                let cut = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
                layout.SetTrimming(&cut, &dots)?;
            }
            // a time, a speed, a percent
            if text.starts_with(|c: char| c.is_ascii_digit()) || text.contains('%') {
                if let Some(t) = &self.steady { layout.SetTypography(t, DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 })?; }
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m)?;
            Ok(Line { layout, w: m.width.min(width), h: m.height, said: crate::speak::takes().then(|| text.into()) })
        }
    }
}

impl Text {
    /// A word on a slice that has this much room, and how much smaller it has to be. Several words may stand in two lines.
    pub fn label(&self, text: &str, font: &str, size: f32, weight: f32, width: f32, room: f32) -> Result<(Line, f32)> {
        let one = self.line(text, font, size, weight, width, false)?;
        let fit = (room / one.w).min(1.0);
        // the break that leaves the shorter longest line
        let longest = |i: usize| text[..i].chars().count().max(text[i + 1..].chars().count());
        let Some(at) = text.match_indices(' ').map(|m| m.0).min_by_key(|i| longest(*i)).filter(|_| fit < 0.92) else { return Ok((one, fit)) };
        let rows = format!("{}\n{}", &text[..at], &text[at + 1..]);
        let two = self.once(How::TwoRows, &rows, font, size, weight, width, || {
            let mut two = self.made(&rows, font, size, weight, width, false)?;
            unsafe {
                two.layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                two.layout.SetMaxWidth(two.w)?;
                two.layout.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, size * 1.08, size * 0.86)?;
            }
            two.h = size * 2.16;
            Ok(two)
        })?;
        let small = (room / two.w).min(1.0);
        if small < fit * 1.12 { return Ok((one, fit)); }
        Ok((two, small))
    }
}

/// A link in a text: where it goes, and the places it stands, as x, y, width and height.
pub type Link = (String, Vec<[f32; 4]>);

impl Text {
    /// Wrapped text with bold words, code and links in it.
    pub fn rich(&self, spans: &[crate::notes::Span], font: &str, size: f32, weight: f32, width: f32) -> Result<(Line, Vec<Link>)> {
        let whole: String = spans.iter().map(|s| s.text.as_str()).collect();
        let line = self.made(&whole, font, size, weight, width, true)?;
        let mut links: Vec<Link> = vec![];
        let mut at = 0;
        for s in spans {
            let r = DWRITE_TEXT_RANGE { startPosition: at, length: s.text.encode_utf16().count() as u32 };
            at += r.length;
            unsafe {
                if s.bold { line.layout.SetFontWeight(DWRITE_FONT_WEIGHT(650), r)?; }
                if s.slant { line.layout.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, r)?; }
                if s.code {
                    let (f, from) = self.family(CODE);
                    line.layout.SetFontCollection(&self.fonts[from], r)?;
                    line.layout.SetFontFamilyName(&f, r)?;
                }
                if let Some(to) = &s.link {
                    line.layout.SetUnderline(true, r)?;
                    links.push((to.clone(), vec![[r.startPosition as f32, r.length as f32, 0.0, 0.0]]));
                }
            }
        }
        // places are only known once every word has its shape
        for (_, rects) in &mut links {
            let (from, n) = (rects[0][0] as u32, rects[0][1] as u32);
            let mut found = [DWRITE_HIT_TEST_METRICS::default(); 12];
            let mut count = 0;
            unsafe { line.layout.HitTestTextRange(from, n, 0.0, 0.0, Some(&mut found), &mut count)? };
            *rects = found[..count as usize].iter().map(|m| [m.left, m.top, m.width, m.height]).collect();
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { line.layout.GetMetrics(&mut m)? };
        Ok((Line { w: m.width, h: m.height, ..line }, links))
    }
}

impl Text {
    /// Wrapped text whose letters look different: how many letters, and how they look (see `page.rs`).
    pub fn styled(&self, text: &str, size: f32, weight: f32, width: f32, looks: &[(u32, u8)], right: bool) -> Result<Line> {
        use crate::page::*;
        let line = self.made(text, FALLBACK, size, weight, width, true)?;
        let mut at = 0;
        for (n, look) in looks {
            let r = DWRITE_TEXT_RANGE { startPosition: at, length: *n };
            at += n;
            unsafe {
                if look & BOLD != 0 { line.layout.SetFontWeight(DWRITE_FONT_WEIGHT(700), r)?; }
                if look & SLANT != 0 { line.layout.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, r)?; }
                if look & UNDER != 0 { line.layout.SetUnderline(true, r)?; }
                if look & STRIKE != 0 { line.layout.SetStrikethrough(true, r)?; }
            }
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            if right { line.layout.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?; }
            line.layout.GetMetrics(&mut m)?;
        }
        Ok(Line { w: m.width, h: m.height, ..line })
    }
}

impl Line {
    /// Where the caret stands before this letter: x, y and height.
    pub fn caret(&self, at: u32) -> (f32, f32, f32) {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        let _ = unsafe { self.layout.HitTestTextPosition(at, false, &mut x, &mut y, &mut m) };
        (x, y, m.height)
    }
    /// The letter whose near side is at this place.
    pub fn letter(&self, x: f32, y: f32) -> u32 {
        let (mut after, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        let _ = unsafe { self.layout.HitTestPoint(x, y, &mut after, &mut inside, &mut m) };
        m.textPosition + if after.as_bool() { m.length } else { 0 }
    }
    /// The places of some letters: x, y, width, height.
    pub fn places(&self, from: u32, n: u32) -> Vec<[f32; 4]> {
        let mut found = vec![DWRITE_HIT_TEST_METRICS::default(); 64];
        let mut count = 0;
        if n == 0 || unsafe { self.layout.HitTestTextRange(from, n, 0.0, 0.0, Some(&mut found), &mut count) }.is_err() { return vec![]; }
        found[..(count as usize).min(64)].iter().map(|m| [m.left, m.top, m.width, m.height]).collect()
    }

    pub fn draw(&self, d: &ID2D1DeviceContext, x: f32, y: f32, c: [f32; 3], a: f32) {
        self.zoomed(d, x, y, 1.0, c, a);
    }

    /// Draw with the text's middle at a point.
    pub fn middle(&self, d: &ID2D1DeviceContext, x: f32, y: f32, zoom: f32, c: [f32; 3], a: f32) {
        self.zoomed(d, x - self.w * zoom / 2.0, y - self.h * zoom / 2.0, zoom, c, a);
    }

    fn zoomed(&self, d: &ID2D1DeviceContext, x: f32, y: f32, zoom: f32, c: [f32; 3], a: f32) {
        if a < 0.004 {
            return;
        }
        if let Some(t) = &self.said { crate::speak::word(t, (x, y, self.w * zoom, self.h * zoom), a); }
        unsafe {
            let Ok(brush) = d.CreateSolidColorBrush(&rgba(c, a.min(1.0)), None) else { return };
            d.SetTransform(&Matrix3x2 { M11: zoom, M12: 0.0, M21: 0.0, M22: zoom, M31: x, M32: y });
            d.DrawTextLayout(Vector2 { X: 0.0, Y: 0.0 }, &self.layout, &brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
            d.SetTransform(&Matrix3x2::identity());
        }
    }
}

/// A null-terminated copy for Windows calls that take a plain pointer.
pub struct Wide(Vec<u16>);
impl Wide {
    pub fn new(s: impl AsRef<std::ffi::OsStr>) -> Wide {
        use std::os::windows::ffi::OsStrExt;
        Wide(s.as_ref().encode_wide().chain([0]).collect())
    }
    pub fn ptr(&self) -> PCWSTR {
        PCWSTR(self.0.as_ptr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_line_is_measured_once() {
        let t = Text::new().unwrap();
        let ask = |w: f32| t.line("Turn it into a PNG", FALLBACK, 14.0, 400.0, w, true).unwrap();
        let (a, b) = (ask(300.0), ask(300.0));
        assert_eq!(a.layout, b.layout);
        assert_ne!(a.layout, ask(60.0).layout, "another width breaks elsewhere");
        // a centred one is another line, and leaves the plain one as it was
        let c = t.centred("Turn it into a PNG", FALLBACK, 14.0, 400.0, 300.0).unwrap();
        assert_ne!(a.layout, c.layout);
        assert_eq!(unsafe { ask(300.0).layout.GetTextAlignment() }, DWRITE_TEXT_ALIGNMENT_LEADING);
        // two rows on a slice are kept as well
        let two = || t.label("Remove background", FALLBACK, 14.0, 600.0, 400.0, 70.0).unwrap().0;
        assert_eq!(two().layout, two().layout);
        assert!((two().h - 14.0 * 2.16).abs() < 0.01);
    }

    #[test]
    fn lines_nobody_asks_for_any_more_are_forgotten() {
        let t = Text::new().unwrap();
        let ask = |s: &str| t.line(s, FALLBACK, 14.0, 400.0, 300.0, false).unwrap();
        let kept = ask("always there");
        for i in 0..KEPT * 5 {
            ask(&format!("{i} of many"));
            assert_eq!(ask("always there").layout, kept.layout);
        }
        let k = t.known.borrow();
        assert!(k.new.len() <= KEPT && k.old.len() <= KEPT);
    }
}
