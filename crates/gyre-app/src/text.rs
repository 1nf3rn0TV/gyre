//! Text through DirectWrite.

use anyhow::Result;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::{w, BOOL, HSTRING, PCWSTR};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows_numerics::{Matrix3x2, Vector2};

pub const FALLBACK: &str = "Segoe UI Variable Display, Segoe UI";

pub struct Text {
    dw: IDWriteFactory,
    fonts: IDWriteFontCollection,
    /// Every font family on this PC, by name.
    pub families: Vec<String>,
    found: RefCell<HashMap<String, HSTRING>>,
    formats: RefCell<HashMap<(HSTRING, u32, i32), IDWriteTextFormat>>,
}

/// A piece of text that has been measured and is ready to draw.
#[derive(Clone)]
pub struct Line {
    layout: IDWriteTextLayout,
    pub w: f32,
    pub h: f32,
}

pub fn rgba(c: [f32; 3], a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a }
}

impl Text {
    pub fn new() -> Result<Text> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut fonts = None;
            dw.GetSystemFontCollection(&mut fonts, false)?;
            let fonts = fonts.ok_or_else(|| anyhow::anyhow!("no fonts"))?;
            let mut families = Vec::new();
            for i in 0..fonts.GetFontFamilyCount() {
                let names = fonts.GetFontFamily(i)?.GetFamilyNames()?;
                let (mut at, mut there) = (0, BOOL(0));
                let _ = names.FindLocaleName(w!("en-us"), &mut at, &mut there);
                let at = if there.as_bool() { at } else { 0 };
                let mut buf = vec![0u16; names.GetStringLength(at)? as usize + 1];
                names.GetString(at, &mut buf)?;
                families.push(String::from_utf16_lossy(&buf[..buf.len() - 1]));
            }
            families.sort_by_key(|f| f.to_lowercase());
            families.dedup();
            Ok(Text { dw, fonts, families, found: Default::default(), formats: Default::default() })
        }
    }

    /// The first font of a list like "Outfit, Bahnschrift" that this PC has.
    pub fn family(&self, list: &str) -> HSTRING {
        if let Some(f) = self.found.borrow().get(list) {
            return f.clone();
        }
        let has = |f: &str| unsafe {
            let (mut i, mut there) = (0, BOOL(0));
            self.fonts.FindFamilyName(&HSTRING::from(f), &mut i, &mut there).is_ok() && there.as_bool()
        };
        let hit = list.split(',').chain(FALLBACK.split(',')).map(str::trim).find(|f| !f.is_empty() && has(f));
        let hit = HSTRING::from(hit.unwrap_or("Segoe UI"));
        self.found.borrow_mut().insert(list.into(), hit.clone());
        hit
    }

    /// Measure text. `width` is where it is cut with an ellipsis, or where it wraps when `wrap` is on.
    pub fn line(&self, text: &str, font: &str, size: f32, weight: f32, width: f32, wrap: bool) -> Result<Line> {
        unsafe {
            let family = self.family(font);
            let size = (size * 4.0).round().max(4.0) as u32;
            let key = (family.clone(), size, (weight as i32).clamp(100, 950));
            let cached = self.formats.borrow().get(&key).cloned();
            let format = match cached {
                Some(f) => f,
                None => {
                    let f = self.dw.CreateTextFormat(
                        &family,
                        None,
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
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m)?;
            Ok(Line { layout, w: m.width.min(width), h: m.height })
        }
    }
}

/// A link in a text: where it goes, and the places it stands, as x, y, width and height.
pub type Link = (String, Vec<[f32; 4]>);

impl Text {
    /// Wrapped text with bold words, code and links in it.
    pub fn rich(&self, spans: &[crate::notes::Span], font: &str, size: f32, weight: f32, width: f32) -> Result<(Line, Vec<Link>)> {
        let whole: String = spans.iter().map(|s| s.text.as_str()).collect();
        let line = self.line(&whole, font, size, weight, width, true)?;
        let mut links: Vec<Link> = vec![];
        let mut at = 0;
        for s in spans {
            let r = DWRITE_TEXT_RANGE { startPosition: at, length: s.text.encode_utf16().count() as u32 };
            at += r.length;
            unsafe {
                if s.bold { line.layout.SetFontWeight(DWRITE_FONT_WEIGHT(650), r)?; }
                if s.slant { line.layout.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, r)?; }
                if s.code { line.layout.SetFontFamilyName(&self.family("Cascadia Mono, Consolas"), r)?; }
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
        let line = self.line(text, FALLBACK, size, weight, width, true)?;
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

    /// Wrapped text, each row centred.
    pub fn centred(self) -> Line {
        let _ = unsafe { self.layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER) };
        let _ = unsafe { self.layout.SetMaxWidth(self.w.ceil() + 1.0) };
        self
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
