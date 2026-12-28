//! What every window of Gyre is made of: a pen, what the person did, and controls that move like they have weight.

use crate::app;
use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::overlay::{cursor, screen_at};
use crate::speak::{self, Ask, Kind, Told};
use crate::surface::Surface;
use crate::text::{rgba, Text, FALLBACK};
use crate::words::tr;
use anyhow::Result;
use gyre_wheel::Spring;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::time::Instant;
use windows::core::{w, Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2};

pub type Rgb = [f32; 3];
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Area {
    pub fn mid(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn grow(&self, by: f32) -> Area {
        area(self.x - by, self.y - by, self.w + by * 2.0, self.h + by * 2.0)
    }
    pub fn has(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h
    }
}
pub fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
    Area { x, y, w, h }
}

// ---------- what the window hears ----------

#[derive(Debug, Clone, Copy)]
pub enum Heard {
    Move(i32, i32),
    Down,
    Up,
    Other,
    Turn(f32),
    Key(u16),
    Char(char),
    Out,
    /// Nothing the person did, but the window has to be drawn again.
    Stir,
}

#[derive(Default)]
pub struct Input {
    pub at: (f32, f32),
    pub down: bool,
    pub hit: bool,
    pub up: bool,
    /// The right button went down.
    pub other: bool,
    pub turn: f32,
    pub keys: Vec<u16>,
    pub chars: String,
}

// ---------- the accent ----------

/// The colours of what is pressed, picked or on. They follow the accent of the skin.
#[derive(Clone, Copy, Debug)]
pub struct Tone {
    /// A key's face runs from the first to the second.
    pub lit: Rgb,
    pub deep: Rgb,
    /// What stands under a key.
    pub side: Rgb,
    /// Text on it.
    pub text: Rgb,
    /// For thin things on the page, such as a line that fills.
    pub mark: Rgb,
    /// How strong it lies under the picked line of a list.
    pub beam: f32,
}

pub fn light(c: Rgb) -> f32 {
    let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}
/// How well one colour can be read on another: 1 is not at all, 21 is black on white.
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

const BLACK: Rgb = [0.0; 3];
const WHITE: Rgb = [1.0; 3];

impl Tone {
    pub fn of(skin: &gyre_skin::Skin) -> Tone {
        let (ink, paper) = colours(&skin.page);
        let accent = skin.color("accent");
        // an accent that is hard to see on the page is of no use here
        let seen = !crate::desk::high_contrast() && contrast(accent, paper) >= 2.4;
        Tone::from(if seen { accent } else { ink }, paper)
    }
    pub fn from(accent: Rgb, paper: Rgb) -> Tone {
        // white is easier to like on a colour, so the colour gives way a little for it
        let face = (0..=8).map(|i| mix(accent, BLACK, i as f32 * 0.035)).find(|c| contrast(*c, WHITE) >= 4.6);
        let (face, text) = match face {
            Some(f) => (f, [1.0, 0.985, 0.985]),
            None => (accent, [0.05, 0.04, 0.05]),
        };
        let white = text[0] > 0.5;
        let lit = mix(face, WHITE, if white { 0.05 } else { 0.22 });
        // the text of the page has to stay readable on a list's marker
        let ink = if light(paper) < 0.2 { [0.93; 3] } else { [0.08; 3] };
        let beam = [0.62, 0.5, 0.4, 0.32, 0.25].into_iter().find(|o| contrast(ink, mix(paper, lit, *o)) >= 5.0).unwrap_or(0.18);
        Tone {
            beam,
            lit,
            deep: mix(face, BLACK, if white { 0.46 } else { 0.10 }),
            side: mix(face, BLACK, if white { 0.70 } else { 0.42 }),
            text,
            mark: if contrast(accent, paper) >= 3.0 { accent } else { mix(accent, if light(paper) < 0.2 { WHITE } else { BLACK }, 0.3) },
        }
    }
}

impl Default for Tone {
    fn default() -> Tone {
        Tone::from([1.0, 0.086, 0.149], [0.027, 0.016, 0.039])
    }
}

// ---------- drawing ----------

/// Draws in the window's own units; `s` turns them into pixels.
fn shape(a: Area, r: f32, s: f32) -> D2D1_ROUNDED_RECT {
    let r = r.min(a.h / 2.0).min(a.w / 2.0) * s;
    D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: a.x * s, top: a.y * s, right: (a.x + a.w) * s, bottom: (a.y + a.h) * s }, radiusX: r, radiusY: r }
}

pub struct Pen<'a> {
    pub d: &'a ID2D1DeviceContext,
    pub text: &'a Text,
    pub s: f32,
}

impl Pen<'_> {
    pub fn rect(&self, a: Area) -> D2D_RECT_F {
        let s = self.s;
        D2D_RECT_F { left: a.x * s, top: a.y * s, right: (a.x + a.w) * s, bottom: (a.y + a.h) * s }
    }
    pub fn shape(&self, a: Area, r: f32) -> D2D1_ROUNDED_RECT {
        shape(a, r, self.s)
    }
    pub fn fill(&self, a: Area, r: f32, c: Rgb, o: f32) {
        unsafe {
            if let Ok(b) = self.d.CreateSolidColorBrush(&rgba(c, o), None) {
                self.d.FillRoundedRectangle(&self.shape(a, r), &b);
            }
        }
    }
    pub fn ring(&self, a: Area, r: f32, width: f32, c: Rgb, o: f32) {
        unsafe {
            if let Ok(b) = self.d.CreateSolidColorBrush(&rgba(c, o), None) {
                self.d.DrawRoundedRectangle(&self.shape(a, r), &b, width * self.s, None);
            }
        }
    }
    pub fn dot(&self, x: f32, y: f32, r: f32, c: Rgb, o: f32) {
        self.fill(area(x - r, y - r, r * 2.0, r * 2.0), r, c, o);
    }
    pub fn blend(&self, a: Area, across: bool, stops: &[(f32, Rgb, f32)]) -> Option<ID2D1LinearGradientBrush> {
        let list: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(p, c, o)| D2D1_GRADIENT_STOP { position: *p, color: rgba(*c, *o) }).collect();
        let r = self.rect(a);
        let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { X: r.left, Y: r.top },
            endPoint: if across { Vector2 { X: r.right, Y: r.top } } else { Vector2 { X: r.left, Y: r.bottom } },
        };
        unsafe {
            let t: ID2D1RenderTarget = self.d.cast().ok()?;
            let g = self.text.stops(self.d, &list)?;
            t.CreateLinearGradientBrush(&ends, None, &g).ok()
        }
    }
    pub fn wash(&self, a: Area, r: f32, across: bool, stops: &[(f32, Rgb, f32)]) {
        if let Some(b) = self.blend(a, across, stops) {
            unsafe { self.d.FillRoundedRectangle(&self.shape(a, r), &b) };
        }
    }
    /// A thin line around a shape that is lit from above.
    pub fn rim(&self, a: Area, r: f32, width: f32, c: Rgb, top: f32, bottom: f32) {
        let a = a.grow(-width / 2.0);
        if let Some(b) = self.blend(a, false, &[(0.0, c, top), (0.5, c, bottom + (top - bottom) * 0.12), (1.0, c, bottom)]) {
            unsafe { self.d.DrawRoundedRectangle(&self.shape(a, r - width / 2.0), &b, width * self.s, None) };
        }
    }
    /// Light that falls on a shape from this point.
    pub fn glow(&self, a: Area, r: f32, at: (f32, f32), far: f32, c: Rgb, o: f32) {
        if o < 0.004 { return; }
        let s = self.s;
        let stops = [(0.0, o), (0.45, o * 0.42), (1.0, 0.0)].map(|(p, o)| D2D1_GRADIENT_STOP { position: p, color: rgba(c, o) });
        let how = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: Vector2 { X: at.0 * s, Y: at.1 * s }, gradientOriginOffset: Vector2 { X: 0.0, Y: 0.0 }, radiusX: far * s, radiusY: far * s };
        unsafe {
            let Ok(t) = self.d.cast::<ID2D1RenderTarget>() else { return };
            let Some(g) = self.text.stops(self.d, &stops) else { return };
            if let Ok(b) = t.CreateRadialGradientBrush(&how, None, &g) { self.d.FillRoundedRectangle(&self.shape(a, r), &b); }
        }
    }
    /// A pane of dark glass, edged with light. `o` is how much of it there is.
    pub fn glass(&self, a: Area, r: f32, ink: Rgb, paper: Rgb, o: f32) {
        self.fill(a, r, paper, 0.52 * o);
        self.fill(a, r, ink, 0.05 * o);
        self.rim(a, r, 1.0, ink, 0.20 * o, 0.07 * o);
    }
    /// Everything drawn until `lift` fades out at the top and bottom of this area.
    pub fn veil(&self, a: Area, top: f32, bottom: f32) {
        speak::layer(Some(a), 1.0);
        let k = [0.0; 3];
        let stops = [(0.0, k, if top > 0.0 { 0.0 } else { 1.0 }), ((top.max(0.001) / a.h).min(0.5), k, 1.0), (1.0 - (bottom.max(0.001) / a.h).min(0.5), k, 1.0), (1.0, k, if bottom > 0.0 { 0.0 } else { 1.0 })];
        let brush = self.blend(a, false, &stops).and_then(|b| b.cast::<ID2D1Brush>().ok());
        let mut p = D2D1_LAYER_PARAMETERS1 {
            contentBounds: self.rect(a),
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(brush),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe {
            self.d.PushLayer(&p, None);
            ManuallyDrop::drop(&mut p.opacityBrush);
        }
    }
    /// Everything drawn until `lift` stays inside this area.
    pub fn veil_across(&self, a: Area) {
        self.veil(a, 0.0, 0.0);
    }
    /// Everything drawn until `lift` is this strong.
    pub fn dim(&self, a: Area, o: f32) {
        speak::layer(None, o);
        let p = D2D1_LAYER_PARAMETERS1 {
            contentBounds: self.rect(a),
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: o,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe { self.d.PushLayer(&p, None) };
    }
    pub fn lift(&self) {
        speak::lift();
        unsafe { self.d.PopLayer() };
    }
    /// A picture with round corners.
    pub fn image(&self, b: &ID2D1Bitmap1, a: Area, r: f32, o: f32) {
        self.zoomed(b, a, r, o, 1.0);
    }
    /// The same, with the picture larger than its frame.
    pub fn zoomed(&self, b: &ID2D1Bitmap1, a: Area, r: f32, o: f32, zoom: f32) {
        unsafe {
            let size = b.GetSize();
            let to = self.rect(area(a.x - a.w * (zoom - 1.0) / 2.0, a.y - a.h * (zoom - 1.0) / 2.0, a.w * zoom, a.h * zoom));
            let how = D2D1_BRUSH_PROPERTIES { opacity: o, transform: Matrix3x2 { M11: (to.right - to.left) / size.width.max(1.0), M12: 0.0, M21: 0.0, M22: (to.bottom - to.top) / size.height.max(1.0), M31: to.left, M32: to.top } };
            let kind = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
            if let Ok(brush) = self.d.CreateBitmapBrush(b, Some(&kind), Some(&how)) {
                self.d.FillRoundedRectangle(&self.shape(a, r), &brush);
            }
        }
    }
    /// A picture that lies at `at`, seen through a rounded window `a`.
    pub fn placed(&self, b: &ID2D1Bitmap1, a: Area, r: f32, at: Area, o: f32) {
        let size = unsafe { b.GetSize() };
        let (kx, ky) = (at.w * self.s / size.width.max(1.0), at.h * self.s / size.height.max(1.0));
        let how = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
        let place = D2D1_BRUSH_PROPERTIES { opacity: o, transform: Matrix3x2 { M11: kx, M12: 0.0, M21: 0.0, M22: ky, M31: at.x * self.s, M32: at.y * self.s } };
        unsafe {
            if let Ok(brush) = self.d.CreateBitmapBrush(b, Some(&how), Some(&place)) { self.d.FillRoundedRectangle(&self.shape(a, r), &brush); }
        }
    }
    pub fn line(&self, a: (f32, f32), b: (f32, f32), width: f32, c: Rgb, o: f32) {
        let s = self.s;
        unsafe {
            if let Ok(brush) = self.d.CreateSolidColorBrush(&rgba(c, o), None) {
                self.d.DrawLine(Vector2 { X: a.0 * s, Y: a.1 * s }, Vector2 { X: b.0 * s, Y: b.1 * s }, &brush, width * s, None);
            }
        }
    }
    /// A smooth line through points, with round ends. It covers itself only once, so it can be see-through.
    pub fn stroke(&self, v: &[(f32, f32)], width: f32, c: Rgb, o: f32) {
        let s = self.s;
        let at = |p: (f32, f32)| Vector2 { X: p.0 * s, Y: p.1 * s };
        let draw = || unsafe {
            let f = self.d.GetFactory()?;
            let g = f.CreatePathGeometry()?;
            let k = g.Open()?;
            k.BeginFigure(at(v[0]), D2D1_FIGURE_BEGIN_HOLLOW);
            for i in 1..v.len().max(1) - 1 {
                let m = ((v[i].0 + v[i + 1].0) / 2.0, (v[i].1 + v[i + 1].1) / 2.0);
                k.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: at(v[i]), point2: at(m) });
            }
            let z = v[v.len() - 1];
            k.AddLine(at(if v.len() == 1 { (z.0 + 0.01, z.1) } else { z }));
            k.EndFigure(D2D1_FIGURE_END_OPEN);
            k.Close()?;
            let how = f.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 2.0, ..Default::default() }, None)?;
            let b = self.d.CreateSolidColorBrush(&rgba(c, o), None)?;
            self.d.DrawGeometry(&g, &b, width * s, &how);
            Ok::<_, windows::core::Error>(())
        };
        if !v.is_empty() { let _ = draw(); }
    }
    /// An oval, filled when it has no width.
    pub fn oval(&self, a: Area, width: Option<f32>, c: Rgb, o: f32) {
        let e = D2D1_ELLIPSE { point: Vector2 { X: a.mid().0 * self.s, Y: a.mid().1 * self.s }, radiusX: a.w / 2.0 * self.s, radiusY: a.h / 2.0 * self.s };
        unsafe {
            if let Ok(b) = self.d.CreateSolidColorBrush(&rgba(c, o), None) {
                match width { Some(w) => self.d.DrawEllipse(&e, &b, w * self.s, None), None => self.d.FillEllipse(&e, &b) }
            }
        }
    }
    /// The sign for play.
    pub fn triangle(&self, x: f32, y: f32, w: f32, h: f32, c: Rgb, o: f32) {
        self.shape_of(&[(x, y), (x + w, y + h / 2.0), (x, y + h)], c, o);
    }
    /// A filled shape with straight sides.
    pub fn shape_of(&self, points: &[(f32, f32)], c: Rgb, o: f32) {
        let s = self.s;
        let at = |p: &(f32, f32)| Vector2 { X: p.0 * s, Y: p.1 * s };
        let draw = || unsafe {
            let g = self.d.GetFactory()?.CreatePathGeometry()?;
            let k = g.Open()?;
            k.BeginFigure(at(&points[0]), D2D1_FIGURE_BEGIN_FILLED);
            points[1..].iter().for_each(|p| k.AddLine(at(p)));
            k.EndFigure(D2D1_FIGURE_END_CLOSED);
            k.Close()?;
            let b = self.d.CreateSolidColorBrush(&rgba(c, o), None)?;
            self.d.FillGeometry(&g, &b, None);
            Ok::<_, windows::core::Error>(())
        };
        if points.len() > 2 {
            let _ = draw();
        }
    }
    pub fn cross(&self, x: f32, y: f32, r: f32, c: Rgb, o: f32) {
        self.line((x - r, y - r), (x + r, y + r), 1.8, c, o);
        self.line((x - r, y + r), (x + r, y - r), 1.8, c, o);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn say(&self, t: &str, font: &str, size: f32, weight: f32, x: f32, y: f32, width: f32, wrap: bool, c: Rgb, o: f32) -> (f32, f32) {
        self.name(&tr(t), font, size, weight, x, y, width, wrap, c, o)
    }
    /// Words that are not Gyre's, such as the name of a file or a device: they stay the same in every language.
    #[allow(clippy::too_many_arguments)]
    pub fn name(&self, t: &str, font: &str, size: f32, weight: f32, x: f32, y: f32, width: f32, wrap: bool, c: Rgb, o: f32) -> (f32, f32) {
        let s = self.s;
        // a title never breaks inside a word: other languages have longer ones, so it gets a little smaller
        let fit = if !wrap || font == FALLBACK { 1.0 } else {
            let most = t.split_whitespace().filter_map(|w| self.text.line(w, font, size * s, weight, 1e5, false).ok()).map(|l| l.w).fold(1.0, f32::max);
            (width * s / (most + 1.0)).clamp(0.5, 1.0)
        };
        match self.text.line(t, font, size * fit * s, weight, width * s, wrap) {
            Ok(l) => {
                l.draw(self.d, (x * s).round(), (y * s).round(), c, o);
                (l.w / s, l.h / s)
            }
            Err(_) => (0.0, 0.0),
        }
    }
    pub fn wide(&self, t: &str, size: f32, weight: f32) -> f32 {
        self.text.line(&tr(t), FALLBACK, size * self.s, weight, 4000.0, false).map_or(0.0, |l| l.w / self.s)
    }
    /// The same in the middle of a button or a tile. Other languages have longer words: they get a little smaller, and
    /// what still does not fit ends in dots, so nothing ever reaches over the edge.
    pub fn inside(&self, t: &str, size: f32, weight: f32, a: Area, pad: f32, c: Rgb, o: f32) {
        let t = tr(t);
        let (room, s) = ((a.w - pad * 2.0).max(8.0), self.s);
        let Ok(l) = self.text.line(&t, FALLBACK, size * s, weight, 4000.0, false) else { return };
        let fit = room * s / l.w.max(1.0);
        #[cfg(debug_assertions)]
        if fit < 1.0 && std::env::var_os("GYRE_TIGHT").is_some() { eprintln!("tight: {t} needs {:.0}, has {room:.0}", l.w / s); }
        let (x, y) = a.mid();
        if fit >= 0.84 { return l.middle(self.d, x * s, y * s, fit.min(1.0), c, o); }
        let size = size * 0.84;
        if let Ok(l) = self.text.line(&t, FALLBACK, size * s, weight, room * s, false) { l.middle(self.d, x * s, y * s, 1.0, c, o); }
    }
    pub fn mid(&self, t: &str, size: f32, weight: f32, x: f32, y: f32, c: Rgb, o: f32) {
        let t = tr(t);
        if let Ok(l) = self.text.line(&t, FALLBACK, size * self.s, weight, 4000.0, false) {
            l.middle(self.d, x * self.s, y * self.s, 1.0, c, o);
        }
    }
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

pub fn to_hsv(c: Rgb) -> [f32; 3] {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = hi - lo;
    let h = if d < 1e-5 {
        0.0
    } else if hi == c[0] {
        ((c[1] - c[2]) / d).rem_euclid(6.0)
    } else if hi == c[1] {
        (c[2] - c[0]) / d + 2.0
    } else {
        (c[0] - c[1]) / d + 4.0
    };
    [h / 6.0, if hi < 1e-5 { 0.0 } else { d / hi }, hi]
}

pub fn from_hsv([h, s, v]: [f32; 3]) -> Rgb {
    let f = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [f(5.0), f(3.0), f(1.0)]
}

/// Copy a picture to the graphics card for drawing.
pub fn bitmap(d: &ID2D1DeviceContext, img: &image::RgbaImage) -> Result<ID2D1Bitmap1> {
    Ready::from(img).bitmap(d)
}

/// The dots of a picture in the order the graphics card wants them. A large one takes a while, so that is done away from the window.
pub struct Ready {
    px: Vec<u8>,
    pub size: (u32, u32),
}

impl Ready {
    pub fn from(img: &image::RgbaImage) -> Ready {
        let mut px = img.as_raw().clone();
        for p in px.chunks_exact_mut(4) {
            let a = p[3] as u16;
            if a < 255 { p[..3].iter_mut().for_each(|v| *v = ((*v as u16 * a + 127) / 255) as u8); }
            p.swap(0, 2);
        }
        Ready { px, size: img.dimensions() }
    }
    pub fn bitmap(&self, d: &ID2D1DeviceContext) -> Result<ID2D1Bitmap1> {
        upload(d, &self.px, self.size)
    }
}

fn upload(d: &ID2D1DeviceContext, px: &[u8], (w, h): (u32, u32)) -> Result<ID2D1Bitmap1> {
    let how = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
    Ok(unsafe { d.CreateBitmap(D2D_SIZE_U { width: w.max(1), height: h.max(1) }, Some(px.as_ptr() as _), w * 4, &how)? })
}

// ---------- a window ----------

const CLASS: PCWSTR = w!("GyreWindow");

/// `at` is in pixels, `least` in the window's own units.
pub fn window(title: &str, style: WINDOW_STYLE, ex: WINDOW_EX_STYLE, at: Area, least: (f32, f32)) -> Result<HWND> {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = app::class(CLASS, Some(window_proc));
    });
    unsafe {
        let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | ex, CLASS, &HSTRING::from(&*tr(title)), style, at.x as i32, at.y as i32, at.w as i32, at.h as i32, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
        // Gyre sets the pointer itself
        SetClassLongPtrW(h, GCLP_HCURSOR, 0);
        windows::Win32::UI::Shell::DragAcceptFiles(h, true);
        SetWindowLongPtrW(h, GWLP_USERDATA, (least.0 as isize) | ((least.1 as isize) << 16));
        speak::join(h);
        Ok(h)
    }
}

pub struct Win {
    pub hwnd: HWND,
    pub surface: Surface,
    pub ui: Ui,
    pub time: f32,
    colour: Option<Rgb>,
    /// When something last happened. A window at rest is not drawn again and again.
    stirred: Instant,
    /// Something in it moves by itself.
    pub lively: bool,
    /// How far the ground has come in, and the closed wheel that carries it.
    grown: f32,
    ground: gyre_wheel::Wheel,
    /// Where the pointer was last.
    point: (f32, f32),
}

/// A debug build can pretend to be on a screen with larger pixels, for pictures and to see how things hold up there.
fn pretend() -> Option<f32> {
    std::env::var("GYRE_SCALE").ok().filter(|_| cfg!(debug_assertions)).and_then(|s| s.parse().ok())
}

/// How large Windows wants things in this window.
pub fn scale_of(h: HWND) -> f32 {
    pretend().unwrap_or_else(|| unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(h).max(96) as f32 / 96.0 })
}

impl Win {
    /// `size` is the inside, in the window's own units. `near` puts it around a point, or else in the middle of the screen.
    pub fn new(gpu: &Gpu, title: &str, size: (f32, f32), least: (f32, f32), near: Option<(i32, i32)>, style: WINDOW_STYLE, ex: WINDOW_EX_STYLE) -> Result<Win> {
        let (mut screen, mut scale) = screen_at(near.unwrap_or_else(cursor));
        if let Some(s) = pretend() { (screen, scale) = (RECT { left: 0, top: 0, right: 8000, bottom: 8000 }, s); }
        let mut r = RECT { left: 0, top: 0, right: (size.0 * scale) as i32, bottom: (size.1 * scale) as i32 };
        unsafe { windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut r, style, false, ex, (scale * 96.0) as u32)? };
        let (sw, sh) = (screen.right - screen.left, screen.bottom - screen.top);
        let (w, h) = ((r.right - r.left).min(sw), (r.bottom - r.top).min(sh));
        let (x, y) = near.map_or((screen.left + (sw - w) / 2, screen.top + (sh - h) / 2), |p| ((p.0 - w / 2).clamp(screen.left, screen.right - w), (p.1 - h / 2).clamp(screen.top, screen.bottom - h)));
        let hwnd = window(title, style, ex, area(x as f32, y as f32, w as f32, h as f32), least)?;
        let mut c = RECT::default();
        unsafe { GetClientRect(hwnd, &mut c)? };
        Ok(Win { hwnd, surface: Surface::new(gpu, hwnd, c.right.max(8) as u32, c.bottom.max(8) as u32)?, ui: Ui::new(scale), time: 0.0, colour: None, stirred: Instant::now(), lively: false, grown: 0.0, ground: gyre_wheel::Wheel::new(1, 0.0), point: (0.0, 0.0) })
    }

    pub fn hear(&mut self, h: Heard) {
        self.stirred = Instant::now();
        self.ui.hear(h);
    }
    pub fn stir(&mut self) {
        self.stirred = Instant::now();
    }
    pub fn awake(&self) -> bool {
        // the ground of the window in front moves, the others rest
        self.lively || self.stirred.elapsed().as_millis() < 1500 || self.ui.focus.is_some() || (!self.ui.still && unsafe { GetForegroundWindow() } == self.hwnd)
    }

    pub fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() }
    }
    /// Change the size of the inside, around the same middle. The window stays on the screen, and it only moves when
    /// its size really changes: this is called with every picture.
    pub fn fit(&self, w: f32, h: f32) {
        let s = self.ui.scale;
        unsafe {
            let (mut out, mut inside) = (RECT::default(), RECT::default());
            if GetWindowRect(self.hwnd, &mut out).is_err() || GetClientRect(self.hwnd, &mut inside).is_err() { return; }
            let had = (out.right - out.left, out.bottom - out.top);
            let screen = if pretend().is_some() { RECT { left: 0, top: 0, right: 8000, bottom: 8000 } } else { screen_at((out.left + had.0 / 2, out.top + had.1 / 2)).0 };
            let least = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA);
            let least = (((least & 0xffff) as f32 * s) as i32, ((least >> 16) as f32 * s) as i32);
            let new = (
                ((w * s) as i32 + had.0 - inside.right).max(least.0).min(screen.right - screen.left),
                ((h * s) as i32 + had.1 - inside.bottom).max(least.1).min(screen.bottom - screen.top),
            );
            if new == had { return; }
            let x = (out.left + (had.0 - new.0) / 2).clamp(screen.left, screen.right - new.0);
            let y = (out.top + (had.1 - new.1) / 2).clamp(screen.top, screen.bottom - new.1);
            let _ = SetWindowPos(self.hwnd, None, x, y, new.0, new.1, SWP_NOZORDER | SWP_NOACTIVATE);
            // Windows has limits of its own. A window that kept its size keeps its place as well
            let mut now = RECT::default();
            if GetWindowRect(self.hwnd, &mut now).is_ok() && (now.right - now.left, now.bottom - now.top) == had {
                let _ = SetWindowPos(self.hwnd, None, out.left, out.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }

    /// Start a frame on the skin's own moving ground. The pen draws until `end`.
    pub fn begin<'a>(&mut self, gpu: &'a Gpu, text: &'a Text, dress: &Dressed) -> Result<(Pen<'a>, f32, f32)> {
        self.begin_over(gpu, text, dress, None)
    }
    /// The same with a wheel behind everything.
    pub fn begin_over<'a>(&mut self, gpu: &'a Gpu, text: &'a Text, dress: &Dressed, peek: Option<Peek>) -> Result<(Pen<'a>, f32, f32)> {
        let (ink, paper) = colours(&dress.skin.page);
        self.start(gpu, text, dress, ink, paper, 1.0, peek)
    }
    /// The same on see-through ground, where the skin does not show.
    pub fn begin_on<'a>(&mut self, gpu: &'a Gpu, text: &'a Text, dress: &Dressed, ink: Rgb, paper: Rgb, solid: f32) -> Result<(Pen<'a>, f32, f32)> {
        self.start(gpu, text, dress, ink, paper, solid, None)
    }
    /// A frame with a whole wheel in it, on the ground that runs out from it. Its place and size are in the window's units.
    pub fn begin_round<'a>(&mut self, gpu: &'a Gpu, text: &'a Text, dress: &Dressed, wheel: &gyre_wheel::Wheel, centre: (&str, &str), at: (f32, f32), radius: f32) -> Result<(Pen<'a>, f32, f32)> {
        let (ink, paper) = colours(&dress.skin.page);
        let c = self.canvas(gpu, dress, ink, paper, 1.0)?;
        let s = self.ui.scale;
        self.grown = if self.ui.still { 1.0 } else { (self.grown + self.ui.dt / 0.9).min(1.0) };
        let far = (c.size.0 as f32).hypot(c.size.1 as f32) / (radius * s) + 0.6;
        let behind = if crate::desk::high_contrast() { crate::gpu::Behind::Desktop } else { crate::gpu::Behind::Ground { reveal: 0.5 + (1.0 - (1.0 - self.grown).powi(3)) * far } };
        if wheel.gone() {
            // it has folded away, and the ground stays
            let mut f = crate::gpu::Frame::new(&dress.skin, &self.ground, (at.0 * s, at.1 * s), c.size, radius * s, self.time + 9.0, behind);
            f.alone(0.0, (0.0, 0.0));
            gpu.draw(&c, &dress.ps, &f, None, None);
            return self.pen(gpu, text, &c);
        }
        crate::look::draw(gpu, text, &c, &crate::look::Look { dress, wheel, labels: &[], ring: &[], opens: (&[], &[]), page: None, centre, at: (at.0 * s, at.1 * s), radius: radius * s, time: self.time + 9.0, behind, picture: None, only: None })?;
        self.pen(gpu, text, &c)
    }
    /// Take the size of the window and the time, and give what the next picture is drawn on.
    fn canvas(&mut self, gpu: &Gpu, dress: &Dressed, ink: Rgb, paper: Rgb, solid: f32) -> Result<crate::gpu::Canvas> {
        self.ui.dt = self.ui.last.elapsed().as_secs_f32().min(0.05);
        self.ui.last = Instant::now();
        self.time += self.ui.dt;
        let mut r = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut r)?;
            self.ui.scale = scale_of(self.hwnd);
        }
        if r.right > 0 && r.bottom > 0 {
            self.surface.resize(gpu, r.right as u32, r.bottom as u32)?;
        }
        bar(self.hwnd, &mut self.colour, paper, ink);
        self.ui.start(self.hwnd);
        self.ui.tone = Tone::of(&dress.skin);
        self.ui.inks = (ink, paper);
        let c = self.surface.canvas(gpu)?.clone();
        gpu.clear(&c, [paper[0] * solid, paper[1] * solid, paper[2] * solid, solid]);
        Ok(c)
    }
    fn pen<'a>(&self, gpu: &'a Gpu, text: &'a Text, c: &crate::gpu::Canvas) -> Result<(Pen<'a>, f32, f32)> {
        unsafe {
            gpu.d2d.SetTarget(&c.bitmap);
            gpu.d2d.BeginDraw();
        }
        let s = self.ui.scale;
        Ok((Pen { d: &gpu.d2d, text, s }, c.size.0 as f32 / s, c.size.1 as f32 / s))
    }
    #[allow(clippy::too_many_arguments)]
    fn start<'a>(&mut self, gpu: &'a Gpu, text: &'a Text, dress: &Dressed, ink: Rgb, paper: Rgb, solid: f32, peek: Option<Peek>) -> Result<(Pen<'a>, f32, f32)> {
        let c = &self.canvas(gpu, dress, ink, paper, solid)?;
        let s = self.ui.scale;
        if solid >= 1.0 && !crate::desk::high_contrast() {
            // the middle lies outside, to the right, as on the pages of the big window
            self.grown = if self.ui.still { 1.0 } else { (self.grown + self.ui.dt / 0.8).min(1.0) };
            let (w, h) = (c.size.0 as f32, c.size.1 as f32);
            let radius = (w.max(h) * 0.42).clamp(170.0 * s, 300.0 * s);
            let at = (w + radius * 1.12, h * 0.40);
            // it bends around the pointer like the glass of the wheel
            let mouse = self.ui.input.at;
            let inside = mouse.0 >= 0.0 && !self.ui.still;
            if inside { self.point = mouse; }
            let bend = self.ui.flow(u32::MAX, inside as i32 as f32, 60.0, 15.0);
            let (px, py) = (self.ui.flow(u32::MAX - 1, self.point.0, 120.0, 21.0), self.ui.flow(u32::MAX - 2, self.point.1, 120.0, 21.0));
            let reveal = 0.8 + (1.0 - (1.0 - self.grown).powi(3)) * (at.0.hypot(h) / radius + 0.6);
            let mut f = crate::gpu::Frame::new(&dress.skin, &self.ground, at, c.size, radius, self.time + 9.0, crate::gpu::Behind::Ground { reveal });
            f.alone(bend, ((px * s - at.0) / radius, (at.1 - py * s) / radius));
            gpu.draw(c, &dress.ps, &f, None, None);
        }
        let calm = peek.is_none() && solid >= 1.0 && light(paper) > 0.2;
        if let Some(k) = peek {
            let at = (c.size.0 as f32 - k.from_right, k.top);
            let f = crate::gpu::Frame::new(&k.dress.skin, k.wheel, at, c.size, k.radius, self.time + 9.0, crate::gpu::Behind::Desktop);
            gpu.draw(c, &k.dress.ps, &f, None, None);
        }
        let (p, w, h) = self.pen(gpu, text, c)?;
        // on light paper dark patterns fight with the text, so they stay back
        if calm { p.fill(area(0.0, 0.0, w, h), 0.0, paper, 0.62); }
        Ok((p, w, h))
    }
    pub fn end(&mut self, gpu: &Gpu) -> Result<()> {
        self.ui.finish(self.hwnd, &gpu.d2d);
        unsafe {
            let end = gpu.d2d.EndDraw(None, None);
            gpu.d2d.SetTarget(None);
            end?;
        }
        self.surface.present()?;
        self.ui.point();
        self.ui.heard();
        Ok(())
    }
}

impl Drop for Win {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// A wheel that looks in from the corner of a window. In pixels.
pub struct Peek<'a> {
    pub dress: &'a Dressed,
    pub wheel: &'a gyre_wheel::Wheel,
    pub radius: f32,
    pub from_right: f32,
    pub top: f32,
}

/// The window's own bar follows the skin.
pub fn bar(hwnd: HWND, now: &mut Option<Rgb>, paper: Rgb, ink: Rgb) {
    if now.is_some_and(|c| c.iter().zip(&paper).all(|(a, b)| (a - b).abs() < 0.004)) {
        return;
    }
    *now = Some(paper);
    let rgb = |c: Rgb| u32::from_le_bytes([(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 0]);
    let dark = (paper.iter().sum::<f32>() < 1.5) as i32;
    let put = |what, v: *const u32| unsafe {
        let _ = DwmSetWindowAttribute(hwnd, what, v as _, 4);
    };
    put(DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const i32 as _);
    put(DWMWA_CAPTION_COLOR, &rgb(paper));
    put(DWMWA_TEXT_COLOR, &rgb(ink));
    put(DWMWA_BORDER_COLOR, &rgb(mix(paper, ink, 0.16)));
}

/// A window that is more than the wheel or the studio.
pub trait Panel {
    fn win(&mut self) -> &mut Win;
    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()>;
    /// The menu that a right click opens.
    fn menu(&mut self, _gpu: &Gpu) -> Result<Option<Box<dyn Panel>>> {
        Ok(None)
    }
    /// The person closes it, and not Gyre.
    fn leave(&mut self) {}
    /// Files were dropped on it.
    fn files(&mut self, _files: Vec<std::path::PathBuf>) {}
    /// The shelf takes more files while it is open.
    fn shelf(&mut self) -> Option<&mut crate::shelf::Shelf> {
        None
    }
    fn news(&mut self) -> Option<&mut crate::news::News> {
        None
    }
    /// The file of a sticky note.
    fn note(&self) -> Option<&std::path::Path> {
        None
    }
}

// ---------- a colour ----------

/// A square for how strong and how light a colour is, and a bar for which one. The knobs glide to a click; in a drag
/// they soon hold on to the pointer. The colour itself changes at once, only what is shown takes this moment.
pub struct Picker {
    pub hsv: [f32; 3],
    pub at: [Spring; 3],
    /// 0 after a click, 1 a moment into a drag.
    pub grip: f32,
    /// A colour that is being typed.
    pub typed: String,
}

impl Picker {
    pub fn on(c: Rgb) -> Picker {
        let hsv = to_hsv(c);
        Picker { hsv, at: hsv.map(Spring::at), grip: 0.0, typed: String::new() }
    }
    pub fn aim(&mut self, c: Rgb) {
        self.hsv = to_hsv(c);
        self.typed.clear();
    }
    fn knobs(&self) -> [f32; 3] {
        [self.at[0].x.clamp(0.0, 0.9999), self.at[1].x.clamp(0.0, 1.0), self.at[2].x.clamp(0.0, 1.0)]
    }
    pub fn moving(&self) -> bool {
        self.at.iter().zip(&self.hsv).any(|(s, to)| s.x != *to)
    }
    /// The colour under the knobs, on their way.
    pub fn seen(&self) -> Rgb {
        from_hsv(self.knobs())
    }

    pub fn chase(&mut self, c: Rgb, dt: f32, jump: bool) {
        // changed somewhere else, such as by Reset
        if from_hsv(self.hsv).iter().zip(&c).any(|(a, b)| (a - b).abs() > 0.004) {
            self.hsv = to_hsv(c);
        }
        let near = self.at.iter().zip(&self.hsv).all(|(s, to)| (s.x - to).abs() < 0.001 && s.v.abs() < 0.02);
        if jump || near {
            self.at = self.hsv.map(Spring::at);
            return;
        }
        let w = 18.0 + 77.0 * self.grip * self.grip;
        let steps = (dt / 0.002).ceil().max(1.0);
        for _ in 0..steps as usize {
            for (s, to) in self.at.iter_mut().zip(self.hsv) {
                s.step(to, w * w, 2.0 * w, dt / steps);
            }
        }
    }

    /// `t` is how far it has unfolded. Gives a new colour.
    pub fn draw(&mut self, ui: &mut Ui, p: &Pen, id: u32, a: Area, t: f32, open: bool) -> Option<Rgb> {
        let (sq, hue) = (area(a.x, a.y, a.w, (a.h - 30.0) * t), area(a.x, a.y + (a.h - 18.0) * t, a.w, 18.0 * t));
        let seen = self.knobs();
        let full = from_hsv([seen[0], 1.0, 1.0]);
        p.fill(sq, 14.0, full, t);
        p.wash(sq, 14.0, true, &[(0.0, [1.0; 3], t), (1.0, [1.0; 3], 0.0)]);
        p.wash(sq, 14.0, false, &[(0.0, [0.0; 3], 0.0), (1.0, [0.0; 3], t)]);
        let rainbow: Vec<(f32, Rgb, f32)> = (0..7).map(|i| (i as f32 / 6.0, from_hsv([i as f32 / 6.0, 1.0, 1.0]), t)).collect();
        p.wash(hue, 9.0, true, &rainbow);
        if !open {
            return None;
        }
        // the square goes to the sides for how strong and up for how light, so for the keyboard it is two things
        let (_, in_sq, _) = ui.sign(id, sq, "Strength of the colour");
        ui.is(Kind::Slide { now: (self.hsv[1] * 100.0).round(), min: 0.0, max: 100.0, step: 1.0 });
        let strong = ui.moved(id, self.hsv[1] * 100.0, 0.0, 100.0, 1.0);
        ui.also(id + 2, sq, "Lightness of the colour", Kind::Slide { now: (self.hsv[2] * 100.0).round(), min: 0.0, max: 100.0, step: 1.0 });
        let bright = ui.moved(id + 2, self.hsv[2] * 100.0, 0.0, 100.0, 1.0);
        let (_, in_hue, _) = ui.sign(id + 1, hue, "Hue");
        ui.is(Kind::Slide { now: (self.hsv[0] * 360.0).round(), min: 0.0, max: 359.0, step: 1.0 });
        let round = ui.moved(id + 1, self.hsv[0] * 360.0, 0.0, 359.0, 1.0);
        let (mx, my) = ui.input.at;
        if in_sq {
            self.hsv[1] = ((mx - sq.x) / sq.w).clamp(0.0, 1.0);
            self.hsv[2] = 1.0 - ((my - sq.y) / sq.h).clamp(0.0, 1.0);
        }
        if in_hue {
            self.hsv[0] = ((mx - hue.x) / hue.w).clamp(0.0, 0.9999);
        }
        self.grip = if in_sq || in_hue { (self.grip + ui.dt / 0.22).min(1.0) } else { 0.0 };
        let mut done = None;
        for (i, new) in [round.map(|v| v / 360.0), strong.map(|v| v / 100.0), bright.map(|v| v / 100.0)].into_iter().enumerate() {
            if let Some(v) = new { self.hsv[i] = v; done = Some(from_hsv(self.hsv)); }
        }
        if in_sq || in_hue {
            self.typed.clear();
            done = Some(from_hsv(self.hsv));
        }
        // a colour can also be typed or pasted, when no field listens
        if ui.focus.is_none() {
            if ui.input.keys.contains(&VK_BACK.0) {
                self.typed.pop();
            }
            let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
            if ctrl && ui.input.keys.contains(&(b'V' as u16)) {
                if let Some(c) = crate::shell::paste_text().and_then(|t| gyre_skin::parse_hex(t.trim())) {
                    self.aim(c);
                    done = Some(c);
                }
            } else {
                for c in ui.input.chars.clone().chars().filter(char::is_ascii_hexdigit) {
                    if self.typed.len() >= 6 {
                        self.typed.clear();
                    }
                    self.typed.push(c.to_ascii_lowercase());
                    if self.typed.len() == 6 {
                        if let Some(c) = gyre_skin::parse_hex(&format!("#{}", self.typed)) {
                            self.hsv = to_hsv(c);
                            done = Some(c);
                        }
                    }
                }
            }
        }
        let (x, y) = (sq.x + seen[1] * sq.w, sq.y + (1.0 - seen[2]) * sq.h);
        // the square starts flat while it opens, so there may be no room for the marker yet: clamp would panic then
        let (x, y) = (x.clamp(sq.x + 9.0, sq.x + sq.w - 9.0), y.min(sq.y + sq.h - 9.0).max(sq.y + 9.0 * t));
        p.dot(x, y, 10.0 * t, [0.05; 3], 0.35 * t);
        p.dot(x, y, 9.0 * t, [1.0; 3], t);
        p.dot(x, y, 6.5 * t, from_hsv(seen), t);
        let hx = (hue.x + seen[0] * hue.w).clamp(hue.x + 9.0, hue.x + hue.w - 9.0);
        p.dot(hx, hue.y + hue.h / 2.0, 12.0 * t, [0.05; 3], 0.30 * t);
        p.dot(hx, hue.y + hue.h / 2.0, 11.0 * t, [1.0; 3], t);
        p.dot(hx, hue.y + hue.h / 2.0, 7.5 * t, full, t);
        done
    }
}

// ---------- text that is typed ----------

/// What is typed in a field. Positions count letters.
#[derive(Default, Clone)]
pub struct Field {
    pub text: String,
    pub at: usize,
    mark: usize,
    caret: [Spring; 2],
    pub hide: bool,
    /// Enter starts a new line.
    pub lines: bool,
    calm: f32,
    slide: f32,
    /// How far down it was scrolled.
    pub down: Scroll,
    /// Every letter as wide as the next, for code.
    pub mono: bool,
}

impl Field {
    pub fn new(text: &str) -> Field {
        let n = text.chars().count();
        Field { text: text.into(), at: n, ..Default::default() }
    }
    pub fn set(&mut self, text: &str) {
        self.text = text.into();
        self.at = text.chars().count();
        self.mark = self.at;
    }
    /// Write this where the caret is.
    pub fn insert(&mut self, text: &str) {
        self.put(text);
    }
    /// Pick everything, so the next letter replaces it.
    pub fn all(&mut self) {
        (self.mark, self.at) = (0, self.text.chars().count());
    }
    /// The same, with the first line in sight.
    pub fn all_from_top(&mut self) {
        (self.mark, self.at) = (self.text.chars().count(), 0);
    }
    /// The text up to this letter.
    pub fn upto(&self, i: usize) -> &str {
        &self.text[..self.byte(i)]
    }
    fn byte(&self, i: usize) -> usize {
        self.text.char_indices().nth(i).map_or(self.text.len(), |c| c.0)
    }
    pub fn picked(&self) -> (usize, usize) {
        (self.at.min(self.mark), self.at.max(self.mark))
    }
    fn put(&mut self, t: &str) {
        let (a, b) = self.picked();
        let (x, y) = (self.byte(a), self.byte(b));
        self.text.replace_range(x..y, t);
        self.at = a + t.chars().count();
        self.mark = self.at;
    }
    /// Row and letters before the caret in it.
    fn place(&self, at: usize) -> (usize, String) {
        let before = &self.text[..self.byte(at)];
        let row = before.matches('\n').count();
        let line = before.rsplit('\n').next().unwrap_or_default();
        (row, self.masked(line))
    }
    fn masked(&self, t: &str) -> String {
        if self.hide { "\u{2022}".repeat(t.chars().count()) } else { t.into() }
    }
    fn masked_all(&self) -> String {
        self.text.split('\n').map(|l| self.masked(l)).collect::<Vec<_>>().join("\n")
    }
    /// Answer keys and letters. True when the text changed.
    fn hear(&mut self, i: &mut Input) -> bool {
        let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        self.hear_with(i, (down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU)))
    }
    /// The same for keys that did not come to a window of ours.
    pub fn hear_with(&mut self, i: &mut Input, (ctrl, shift, alt): (bool, bool, bool)) -> bool {
        let before = self.text.clone();
        let n = self.text.chars().count();
        let word = |f: &Field, mut at: usize, by: isize| {
            let c: Vec<char> = f.text.chars().collect();
            loop {
                let next = at as isize + by;
                if next < 0 || next as usize > c.len() { return at; }
                at = next as usize;
                let (l, r) = (at.checked_sub(1).and_then(|i| c.get(i)), c.get(at));
                if l.is_none_or(|c| !c.is_alphanumeric()) && r.is_some_and(|c| c.is_alphanumeric()) || r.is_none() && by > 0 { return at; }
            }
        };
        i.keys.retain(|k| {
            let mut to = None;
            match VIRTUAL_KEY(*k) {
                VK_LEFT => to = Some(if ctrl { word(self, self.at, -1) } else if !shift && self.at != self.mark { self.picked().0 } else { self.at.saturating_sub(1) }),
                VK_RIGHT => to = Some(if ctrl { word(self, self.at, 1) } else if !shift && self.at != self.mark { self.picked().1 } else { (self.at + 1).min(n) }),
                VK_HOME => to = Some(self.text[..self.byte(self.at)].rfind('\n').map_or(0, |b| self.text[..b].chars().count() + 1)),
                VK_END => to = Some(self.at + self.text[self.byte(self.at)..].split('\n').next().unwrap_or_default().chars().count()),
                VK_UP | VK_DOWN if self.lines => {
                    let (row, line) = self.place(self.at);
                    let rows: Vec<usize> = self.text.split('\n').map(|l| l.chars().count()).collect();
                    let next = if VIRTUAL_KEY(*k) == VK_UP { row.checked_sub(1) } else { Some(row + 1).filter(|r| *r < rows.len()) };
                    to = Some(next.map_or(if row == 0 { 0 } else { n }, |r| rows[..r].iter().map(|l| l + 1).sum::<usize>() + rows[r].min(line.chars().count())));
                }
                VK_BACK | VK_DELETE => {
                    if self.at == self.mark {
                        self.mark = if VIRTUAL_KEY(*k) == VK_BACK { if ctrl { word(self, self.at, -1) } else { self.at.saturating_sub(1) } } else { (self.at + 1).min(n) };
                    }
                    self.put("");
                }
                VK_RETURN if self.lines && !ctrl => self.put("\n"),
                VIRTUAL_KEY(0x41) if ctrl && !alt => (self.mark, self.at) = (0, n),
                VIRTUAL_KEY(0x43 | 0x58) if ctrl && !alt && !self.hide => {
                    let (a, b) = self.picked();
                    if a != b {
                        let _ = crate::shell::copy_text(&self.text[self.byte(a)..self.byte(b)]);
                        if *k == 0x58 { self.put(""); }
                    }
                }
                VIRTUAL_KEY(0x56) if ctrl && !alt => {
                    let t = crate::shell::paste_text().unwrap_or_default().replace("\r\n", "\n");
                    self.put(&if self.lines { t } else { t.replace('\n', " ").trim().to_string() });
                }
                _ => return true,
            }
            if let Some(t) = to {
                self.at = t;
                if !shift { self.mark = t; }
            }
            self.calm = 0.0;
            false
        });
        if !i.chars.is_empty() {
            let c = std::mem::take(&mut i.chars);
            self.put(&c);
            self.calm = 0.0;
        }
        before != self.text
    }
}

/// How far a list has been scrolled.
#[derive(Default, Clone)]
pub struct Scroll {
    pub at: Spring,
    pub to: f32,
    pub tall: f32,
}

/// The state behind the controls of one window.
pub struct Ui {
    pub scale: f32,
    pub input: Input,
    pub held: Option<u32>,
    pub hand: bool,
    pub clip: Option<Area>,
    pub springs: HashMap<u32, Spring>,
    pub dt: f32,
    pub last: Instant,
    pub still: bool,
    /// The field that hears the keyboard.
    pub focus: Option<u32>,
    beam: bool,
    /// Another pointer than arrow and hand.
    pub cursor: Option<PCWSTR>,
    /// A choice that is unfolded.
    pub open: Vec<u32>,
    pub tone: Tone,
    /// The next row of choices is not in the colour of the accent.
    pub quiet: bool,
    old_clip: Option<Area>,
    /// The controls of this frame and of the last one, in their order: for the keyboard and for screen readers.
    pub told: Vec<Told>,
    was: Vec<Told>,
    /// What those are called that show no words.
    pub names: Vec<(u32, String)>,
    /// The control that the keyboard is on, when it is no field.
    pub ring: Option<u32>,
    /// Which one the person was on last, counted in the order of the frame.
    near: Option<usize>,
    /// Pressed without the pointer.
    press: Option<u32>,
    nudge: Option<(u32, Nudge)>,
    /// What a screen reader wrote in a field.
    put: Option<(u32, String)>,
    /// Scroll to the control that the keyboard went to.
    seek: Option<u32>,
    /// The two colours of the window.
    pub inks: (Rgb, Rgb),
    /// The next keys are meant for the page and not for walking around.
    pub raw: bool,
}

#[derive(Clone, Copy)]
enum Nudge {
    By(f32),
    To(f32),
}

/// How far a word from `x`, `w` wide, is under a marker: 0 is not at all.
pub fn under(x: f32, w: f32, mx: f32, mw: f32) -> f32 {
    let both = (x + w).min(mx + mw) - x.max(mx);
    ((both / w.max(1.0)) * 1.6 - 0.3).clamp(0.0, 1.0)
}

/// A pen for a picture that is no window of its own.
pub fn pen<'a>(gpu: &'a Gpu, text: &'a Text, s: f32) -> Pen<'a> {
    Pen { d: &gpu.d2d, text, s }
}

impl Ui {
    pub fn new(scale: f32) -> Ui {
        Ui { scale, raw: false, input: Input { at: (-1.0, -1.0), ..Default::default() }, held: None, hand: false, clip: None, springs: HashMap::new(), dt: 0.0, last: Instant::now(), still: crate::overlay::no_motion(), focus: None, beam: false, cursor: None, open: vec![], tone: Tone::default(), quiet: false, old_clip: None, told: vec![], was: vec![], names: vec![], ring: None, near: None, press: None, nudge: None, put: None, seek: None, inks: (WHITE, BLACK) }
    }

    pub fn hear(&mut self, h: Heard) {
        match h {
            Heard::Move(x, y) => self.input.at = (x as f32 / self.scale, y as f32 / self.scale),
            Heard::Down => (self.input.down, self.input.hit) = (true, true),
            Heard::Up => (self.input.down, self.input.up) = (false, true),
            Heard::Other => self.input.other = true,
            Heard::Turn(t) => self.input.turn += t,
            Heard::Key(k) => self.input.keys.push(k),
            Heard::Char(c) => self.input.chars.push(c),
            Heard::Stir => {}
            Heard::Out => {
                if !self.input.down {
                    self.input.at = (-1.0, -1.0);
                }
            }
        }
    }

    /// Everything the person did has been answered.
    pub fn heard(&mut self) {
        if self.input.up {
            self.held = None;
        }
        let i = &mut self.input;
        (i.hit, i.up, i.other, i.turn) = (false, false, false, 0.0);
        i.keys.clear();
        i.chars.clear();
        (self.press, self.nudge, self.put) = (None, None, None);
    }

    /// Go after something that the hand moves: most of the way in every picture, and never past it.
    pub fn chase(&mut self, id: u32, to: f32, quick: f32) -> f32 {
        let (still, dt) = (self.still, self.dt);
        let s = self.springs.entry(id).or_insert(Spring::at(to));
        *s = Spring::at(if still || (to - s.x).abs() < 1e-4 { to } else { s.x + (to - s.x) * (1.0 - (-dt * quick).exp()) });
        s.x
    }

    pub fn flow(&mut self, id: u32, to: f32, k: f32, d: f32) -> f32 {
        let (dt, still) = (self.dt, self.still);
        let s = self.springs.entry(id).or_insert_with(|| Spring::at(to));
        if still {
            *s = Spring::at(to);
        } else {
            for _ in 0..4 {
                s.step(to, k, d, dt / 4.0);
            }
        }
        s.x
    }

    /// A new frame of this window.
    pub fn start(&mut self, h: HWND) {
        self.hand = false;
        self.beam = false;
        self.cursor = None;
        self.clip = None;
        std::mem::swap(&mut self.was, &mut self.told);
        self.told.clear();
        self.names.clear();
        if self.input.hit { self.ring = None; }
        let before = (self.focus, self.ring);
        for (id, ask) in speak::asked(h) {
            match ask {
                Ask::Click if self.was.iter().any(|t| t.id == id && matches!(t.kind, Kind::Type { .. })) => self.go(id),
                Ask::Click => self.press = Some(id),
                Ask::Focus => self.go(id),
                Ask::Number(v) => self.nudge = Some((id, Nudge::To(v))),
                Ask::More => self.nudge = Some((id, Nudge::By(1.0))),
                Ask::Less => self.nudge = Some((id, Nudge::By(-1.0))),
                Ask::Text(t) => { self.go(id); self.put = Some((id, t)); }
            }
        }
        if !std::mem::take(&mut self.raw) { self.keyboard(); }
        speak::start(h, self.scale, before != (self.focus, self.ring));
    }

    /// The keyboard goes to this control.
    pub fn go(&mut self, id: u32) {
        let Some(i) = self.was.iter().position(|t| t.id == id) else { return };
        let types = matches!(self.was[i].kind, Kind::Type { .. });
        (self.focus, self.ring) = if types { (Some(id), None) } else { (None, Some(id)) };
        (self.near, self.seek) = (Some(i), Some(id));
    }

    /// Tab walks through all controls, Space and Enter press the one it stands on, and the arrow keys move a slider or
    /// pick the next of several.
    fn keyboard(&mut self) {
        let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        if self.input.keys.contains(&VK_TAB.0) && !down(VK_CONTROL) && !self.was.is_empty() {
            self.input.keys.retain(|k| *k != VK_TAB.0);
            let (n, back) = (self.was.len() as i32, down(VK_SHIFT));
            let by = if back { -1 } else { 1 };
            let on = self.focus.or(self.ring).and_then(|id| self.was.iter().position(|t| t.id == id));
            let from = match on.or(self.near.map(|i| i.min(self.was.len() - 1))) { Some(i) => i as i32, None => if back { n } else { -1 } };
            // of several that belong together one is a stop, and that is the picked one if there is one
            let group = on.map_or(0, |i| self.was[i].group);
            let stop = |t: &Told| t.group == 0 || t.group != group && (t.kind != Kind::Pick(false) || !self.was.iter().any(|o| o.group == t.group && o.kind == Kind::Pick(true)));
            if let Some(id) = (1..=n).map(|k| &self.was[(from + by * k).rem_euclid(n) as usize]).find(|t| stop(t)).map(|t| t.id) { self.go(id); }
        }
        let Some(i) = self.ring.and_then(|id| self.was.iter().position(|t| t.id == id)) else { return };
        let (on, was) = (self.was[i].clone(), &self.was);
        let slides = matches!(on.kind, Kind::Slide { .. });
        let picks = matches!(on.kind, Kind::Pick(_));
        let mut next = None;
        let (press, nudge, chars) = (&mut self.press, &mut self.nudge, &mut self.input.chars);
        self.input.keys.retain(|k| {
            let k = VIRTUAL_KEY(*k);
            let arrow = match k { VK_LEFT | VK_UP => -1, VK_RIGHT | VK_DOWN => 1, _ => 0 };
            match k {
                VK_RETURN | VK_SPACE if !slides => {
                    *press = Some(on.id);
                    chars.retain(|c| c != ' ');
                }
                // up is more
                VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_PRIOR | VK_NEXT if slides => {
                    let by = match k { VK_LEFT | VK_DOWN => -1.0, VK_RIGHT | VK_UP => 1.0, VK_PRIOR => 10.0, _ => -10.0 };
                    let had = match nudge { Some((id, Nudge::By(n))) if *id == on.id => *n, _ => 0.0 };
                    *nudge = Some((on.id, Nudge::By(had + by)));
                }
                VK_HOME | VK_END if slides => *nudge = Some((on.id, Nudge::To(if k == VK_HOME { f32::MIN } else { f32::MAX }))),
                // with Shift a tile is carried
                _ if arrow != 0 && on.group != 0 && !on.own && (picks || !down(VK_SHIFT)) => {
                    let of: Vec<&Told> = was.iter().filter(|t| t.group == on.group).collect();
                    let at = of.iter().position(|t| t.id == on.id).unwrap_or(0) as i32 + arrow;
                    if let Some(t) = of.get(at.max(0) as usize).filter(|_| at >= 0) { next = Some(t.id); }
                }
                _ => return true,
            }
            false
        });
        if let Some(id) = next {
            if picks { self.press = Some(id); }
            if on.kind != Kind::Pick(true) { self.go(id); }
        }
    }

    /// The last thing in a frame: the frame around the control that the keyboard is on, and what a screen reader hears.
    pub fn finish(&mut self, h: HWND, d: &ID2D1DeviceContext) {
        // picked with the arrow keys: the keyboard goes along with what is picked
        if let Some(r) = self.ring {
            let of = |list: &[Told]| list.iter().find(|t| t.id == r).map(|t| (t.group, t.kind.clone()));
            if let (Some((g, Kind::Pick(false))), Some((_, Kind::Pick(true)))) = (of(&self.told), of(&self.was)) {
                if let Some(t) = self.told.iter().find(|t| g != 0 && t.group == g && t.kind == Kind::Pick(true)) { (self.ring, self.seek) = (Some(t.id), Some(t.id)); }
            }
        }
        // the order in which one reads it
        self.told.sort_by_key(|t| t.place);
        const K: u32 = u32::MAX - 20;
        let on = self.ring.and_then(|r| self.told.iter().enumerate().find(|(_, t)| t.id == r)).map(|(i, t)| (i, t.area, t.clip.is_none_or(|c| c.has(t.area.mid()))));
        if let Some((i, ..)) = on { self.near = Some(i); }
        let shown = on.filter(|o| o.2);
        let old = self.springs.get(&K).map_or(0.0, |s| s.x);
        let o = self.flow(K, shown.is_some() as i32 as f32, 380.0, 34.0).clamp(0.0, 1.0);
        if let Some((_, a, _)) = shown {
            let to = [a.x, a.y, a.w, a.h];
            for (k, v) in (1..).zip(to) {
                // it comes out of the control itself, and from then on it glides
                if old < 0.02 { self.springs.insert(K + k, Spring::at(v)); } else { self.flow(K + k, v, 480.0, 38.0); }
            }
        }
        if o > 0.01 {
            let at = |k: u32| self.springs.get(&(K + k)).map_or(0.0, |s| s.x);
            let a = area(at(1), at(2), at(3), at(4)).grow(4.0 + 5.0 * (1.0 - o));
            let r = (a.h / 2.0).min(16.0);
            for (c, w, k) in [(self.inks.1, 5.5, 0.85), (self.inks.0, 2.4, 1.0)] {
                unsafe {
                    if let Ok(b) = d.CreateSolidColorBrush(&rgba(c, o * k), None) { d.DrawRoundedRectangle(&shape(a, r, self.scale), &b, w * self.scale, None); }
                }
            }
        }
        speak::tell(h, self);
    }

    /// What the last control is. Without this it is something to press.
    pub fn is(&mut self, k: Kind) {
        if let Some(t) = self.told.last_mut() { t.kind = k; }
    }
    /// The last control is one of several that belong together. `own` when the page moves between them itself.
    pub fn one_of(&mut self, group: u32, on: bool, own: bool) {
        if let Some(t) = self.told.last_mut() { (t.kind, t.group, t.own) = (Kind::Pick(on), group, own); }
    }
    /// How the last control is called, when that is not written on it.
    pub fn called(&mut self, name: &str) {
        self.named(&tr(name));
    }
    /// The same with a name that is not Gyre's.
    pub fn named(&mut self, name: &str) {
        if let Some(t) = self.told.last() { self.names.push((t.id, name.into())); }
    }
    /// A control that shows no words, with its name.
    pub fn sign(&mut self, id: u32, a: Area, name: &str) -> (bool, bool, bool) {
        let out = self.touch(id, a);
        self.called(name);
        out
    }
    /// Something that the pointer does in another way.
    pub fn also(&mut self, id: u32, a: Area, name: &str, kind: Kind) -> bool {
        self.told.push(Told::new(id, kind, a, self.clip));
        self.called(name);
        self.pressed(id)
    }
    fn pressed(&mut self, id: u32) -> bool {
        self.press.take_if(|p| *p == id).is_some()
    }
    /// What a screen reader wrote in this field, in place of all that was there.
    pub fn written(&mut self, id: u32) -> Option<String> {
        self.put.take_if(|p| p.0 == id).map(|p| p.1)
    }
    /// Where the keyboard or a screen reader put a slider.
    pub fn moved(&mut self, id: u32, now: f32, min: f32, max: f32, step: f32) -> Option<f32> {
        let (_, n) = self.nudge.take_if(|n| n.0 == id)?;
        let v = match n { Nudge::By(k) => now + k * speak::stride(min, max, step), Nudge::To(v) => v.clamp(min, max) };
        Some(if step > 0.0 { min + ((v - min) / step).round() * step } else { v }.clamp(min, max))
    }
    /// The key that takes something away, a cross or a bin, and what it takes away.
    pub fn off(&mut self, id: u32, a: Area, word: &str, what: &str) -> bool {
        let out = self.touch(id, a).2;
        self.about(word, what);
        out
    }
    /// A name of a word of Gyre's and a thing that has a name of its own.
    pub fn about(&mut self, word: &str, what: &str) {
        self.named(&format!("{}, {what}", tr(word)));
    }
    /// The last control is a tile among others: the arrow keys walk over them, and with Shift they carry this one along.
    pub fn tile(&mut self, group: u32) {
        if let Some(t) = self.told.last_mut() { t.group = group; }
    }
    /// Where the keyboard wants to carry a tile: so many places on.
    pub fn carried(&mut self, id: u32, across: i32) -> i32 {
        if self.ring != Some(id) { return 0; }
        let n = [(VK_LEFT, -1), (VK_RIGHT, 1), (VK_UP, -across), (VK_DOWN, across)].into_iter().filter(|k| self.key(k.0)).map(|k| k.1).sum();
        if n != 0 { self.seek = Some(id); }
        n
    }
    /// How much further a list has to scroll to show the control that the keyboard went to. `ahead` is how much it
    /// already will.
    pub fn sought(&mut self, view: Area, ahead: f32) -> f32 {
        let same = |c: Area| (c.x - view.x).abs() + (c.y - view.y).abs() + (c.w - view.w).abs() + (c.h - view.h).abs() < 3.0;
        let Some(t) = self.seek.and_then(|id| self.was.iter().find(|t| t.id == id && t.clip.is_some_and(same))) else { return 0.0 };
        self.seek = None;
        const ROOM: f32 = 34.0;
        let (top, end) = (t.area.y - ahead - view.y - ROOM, t.area.y + t.area.h - ahead - view.y - view.h + ROOM);
        if top < 0.0 { top } else if end > 0.0 { end.min(top) } else { 0.0 }
    }
    /// Is this row of a list worth drawing? With the keyboard or a screen reader also those that come next.
    pub fn sees(&self, view: Area, r: Area) -> bool {
        let more = if self.ring.is_some() || speak::on() { view.h.max(400.0) } else { 0.0 };
        r.y <= view.y + view.h + more && r.y + r.h >= view.y - more
    }

    pub fn point(&self) {
        unsafe { SetCursor(LoadCursorW(None, if let Some(c) = self.cursor { c } else if self.beam { IDC_IBEAM } else if self.hand { IDC_HAND } else { IDC_ARROW }).ok()) };
    }
    /// Every key that went down, for whoever listens to them all.
    pub fn all_keys(&mut self) -> Vec<u16> {
        self.input.chars.clear();
        std::mem::take(&mut self.input.keys)
    }
    pub fn key(&mut self, k: VIRTUAL_KEY) -> bool {
        let had = self.input.keys.contains(&k.0);
        self.input.keys.retain(|c| *c != k.0);
        had
    }

    /// A number that two controls of the last picture share. The keyboard would press both.
    #[cfg(test)]
    pub fn twice(&self) -> Option<u32> {
        let all = if self.told.is_empty() { &self.was } else { &self.told };
        assert!(!all.is_empty(), "there is nothing to press");
        all.iter().enumerate().find(|(i, t)| all[..*i].iter().any(|o| o.id == t.id)).map(|(_, t)| t.id)
    }

    /// Hover, held, clicked.
    pub fn touch(&mut self, id: u32, a: Area) -> (bool, bool, bool) {
        let p = self.input.at;
        let inside = a.has(p) && self.clip.is_none_or(|c| c.has(p));
        self.told.push(Told::new(id, Kind::Press, a, self.clip));
        if inside && self.input.hit && self.held.is_none() {
            (self.held, self.near) = (Some(id), Some(self.told.len() - 1));
        }
        let mine = self.held == Some(id);
        let over = inside && (self.held.is_none() || mine);
        if over || mine {
            self.hand = true;
        }
        let key = self.pressed(id);
        // a key that is pressed from the keyboard goes down as well
        if key { self.springs.entry(id).and_modify(|s| s.v += 9.0); }
        (over || self.ring == Some(id), mine, key || mine && inside && self.input.up)
    }

    /// A key: lit from above, with a side under it, and it goes down when it is pressed. `solid` is how much of the
    /// accent is on it.
    #[allow(clippy::too_many_arguments)]
    pub fn button(&mut self, p: &Pen, id: u32, a: Area, label: &str, solid: f32, ink: Rgb, paper: Rgb) -> bool {
        let (b, c, click) = self.plate(p, id, a, solid, ink, paper);
        p.inside(label, if a.h > 44.0 { 15.5 } else { 14.0 }, 620.0, b, 10.0, c, 1.0);
        click
    }

    /// A key with nothing on it yet. Gives where its face is, the colour for what goes on it, and a click.
    pub fn plate(&mut self, p: &Pen, id: u32, a: Area, solid: f32, ink: Rgb, paper: Rgb) -> (Area, Rgb, bool) {
        let (over, held, click) = self.touch(id, a);
        let press = self.flow(id, held as i32 as f32, 1100.0, 48.0).clamp(0.0, 1.1);
        let glow = self.flow(id + 500, over as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
        let t = self.tone;
        let depth = if a.h >= 40.0 { 4.0 } else { 3.0 };
        let r = if a.h >= 40.0 { 12.0 } else { 10.5 };
        let down = depth * (0.28 * glow).max(press);
        let b = area(a.x, a.y + down, a.w, a.h - depth);
        let dark = light(paper) < 0.2;
        // the plain key is a darker or lighter piece of the page
        let (lit, deep, side) = (mix(paper, ink, if dark { 0.20 } else { 0.05 }), mix(paper, ink, if dark { 0.115 } else { 0.13 }), mix(paper, BLACK, if dark { 0.35 } else { 0.38 }));
        let of = |plain: Rgb, key: Rgb| mix(plain, key, solid.clamp(0.0, 1.0));
        p.fill(area(a.x, b.y, a.w, a.y + a.h - b.y), r, of(side, t.side), 1.0);
        p.wash(b, r, false, &[(0.0, of(lit, t.lit), 1.0), (1.0, of(deep, t.deep), 1.0)]);
        p.glow(b, r, (self.input.at.0.clamp(b.x, b.x + b.w), self.input.at.1.clamp(b.y, b.y + b.h)), 74.0, of(ink, mix(t.lit, WHITE, 0.35)), glow * (0.10 + 0.34 * solid));
        p.rim(b, r, 1.0, WHITE, if dark || solid > 0.5 { 0.16 + 0.16 * solid } else { 0.7 }, 0.03);
        (b, of(ink, t.text), click)
    }

    /// Work with no known percentage. The light travels gently between the ends.
    pub fn activity(&self, p: &Pen, a: Area, time: f32) {
        let t = if self.still { 0.5 } else { 0.5 - 0.5 * (time * 4.2).cos() };
        let w = a.w * 0.28;
        self.filled(p, area(a.x + (a.w - w) * t, a.y, w, a.h));
    }
    /// A piece of a line that fills, in the colour of the accent.
    pub fn filled(&self, p: &Pen, a: Area) {
        p.wash(a, a.h / 2.0, true, &[(0.0, mix(self.tone.mark, self.tone.deep, 0.62), 1.0), (1.0, self.tone.mark, 1.0)]);
    }
    /// A card of glass that comes forward a little under the pointer.
    pub fn card(&self, p: &Pen, a: Area, r: f32, ink: Rgb, paper: Rgb, g: f32) {
        p.glass(a, r, ink, paper, 1.0);
        p.glow(a, r, self.input.at, 190.0, ink, 0.07 * g);
    }
    /// What lies under the picked line of a list: the accent, running out to the right.
    pub fn beam(&self, p: &Pen, a: Area, r: f32, ink: Rgb) {
        let o = self.tone.beam;
        p.wash(a, r, true, &[(0.0, self.tone.lit, o), (1.0, self.tone.deep, o * 0.32)]);
        p.rim(a, r, 1.0, ink, 0.18, 0.04);
    }
    /// The cap of a key on the keyboard.
    pub fn cap(&self, p: &Pen, a: Area, name: &str, ink: Rgb, paper: Rgb) {
        let dark = light(paper) < 0.2;
        p.fill(a, 9.0, mix(paper, BLACK, 0.4), 1.0);
        let b = area(a.x, a.y, a.w, a.h - 3.0);
        p.wash(b, 9.0, false, &[(0.0, mix(paper, ink, if dark { 0.24 } else { 0.03 }), 1.0), (1.0, mix(paper, ink, if dark { 0.15 } else { 0.10 }), 1.0)]);
        p.rim(b, 9.0, 1.0, WHITE, if dark { 0.24 } else { 0.7 }, 0.03);
        p.mid(name, 13.5, 620.0, b.x + b.w / 2.0, b.y + b.h / 2.0, ink, 1.0);
    }

    /// The lit piece that lies under what is picked.
    pub fn marker(&self, p: &Pen, a: Area, r: f32, o: f32) {
        let t = self.tone;
        p.wash(a, r, false, &[(0.0, t.lit, o), (1.0, t.deep, o)]);
        p.rim(a, r, 1.0, WHITE, 0.30 * o, 0.04 * o);
    }

    /// A drawn box with a drawn tick, which is there as far as `t` says.
    pub fn tick(&self, p: &Pen, b: Area, t: f32, ink: Rgb) {
        p.ring(b, b.h * 0.32, 1.8, ink, 0.6 * (1.0 - t));
        self.marker(p, b, b.h * 0.32, t);
        let (cx, cy) = b.mid();
        let mid = (cx - 1.2, cy + 3.8);
        let (p1, p2) = ((t * 2.0).min(1.0), (t * 2.0 - 1.0).max(0.0));
        p.line((cx - 5.0, cy), (cx - 5.0 + (mid.0 - cx + 5.0) * p1, cy + (mid.1 - cy) * p1), 2.0, self.tone.text, p1);
        if p2 > 0.0 { p.line(mid, (mid.0 + 6.4 * p2, mid.1 - 7.6 * p2), 2.0, self.tone.text, 1.0); }
    }

    /// A row of choices with one marker that slides between them.
    #[allow(clippy::too_many_arguments)]
    pub fn segments(&mut self, p: &Pen, id: u32, x: f32, y: f32, h: f32, names: &[&str], at: usize, ink: Rgb, paper: Rgb, stretch: Option<f32>) -> (f32, Option<usize>) {
        let mut widths: Vec<f32> = names.iter().map(|n| p.wide(n, 13.5, 600.0) + 28.0).collect();
        if let Some(full) = stretch {
            let spare = (full - 6.0 - widths.iter().sum::<f32>()).max(0.0) / names.len() as f32;
            widths.iter_mut().for_each(|w| *w += spare);
        }
        let total: f32 = widths.iter().sum();
        p.glass(area(x, y, total + 6.0, h), h, ink, paper, 1.0);
        let left: f32 = widths[..at].iter().sum();
        let mx = self.flow(id, left, 330.0, 30.0);
        let mw = self.flow(id + 1, widths[at], 330.0, 30.0);
        let m = area(x + 3.0 + mx, y + 3.0, mw, h - 6.0);
        // the way through the app is glass, like the bar of the website: red is for what is set or done
        let quiet = std::mem::take(&mut self.quiet);
        if quiet {
            p.fill(m, h, ink, 0.17);
            p.rim(m, h, 1.0, ink, 0.22, 0.04);
        } else {
            self.marker(p, m, h, 1.0);
        }
        let on = if quiet { ink } else { self.tone.text };
        let (mut cx, mut picked) = (x + 3.0, None);
        for (i, n) in names.iter().enumerate() {
            let (over, _, click) = self.touch(id + 10 + i as u32, area(cx, y, widths[i], h));
            self.one_of(id.max(1), i == at, false);
            // text turns to the other colour as the marker passes under it
            p.mid(n, 13.5, 600.0, cx + widths[i] / 2.0, y + h / 2.0, mix(ink, on, under(cx - x - 3.0, widths[i], mx, mw)), if over || i == at { 1.0 } else { 0.84 });
            if click && i != at {
                picked = Some(i);
            }
            cx += widths[i];
        }
        (total + 6.0, picked)
    }

    pub fn switch(&mut self, p: &Pen, id: u32, row: Area, on: bool, ink: Rgb, paper: Rgb) -> bool {
        let (over, held, click) = self.touch(id, row);
        self.is(Kind::Switch(on));
        let t = self.flow(id, on as i32 as f32, 420.0, 30.0);
        let g = self.flow(id + 1, over as i32 as f32, 260.0, 30.0);
        let squash = self.flow(id + 2, held as i32 as f32, 500.0, 30.0) * 4.0;
        let a = area(row.x + row.w - 48.0, row.y + (row.h - 28.0) / 2.0, 48.0, 28.0);
        let on = t.clamp(0.0, 1.0);
        p.fill(a, 14.0, paper, 0.5);
        p.fill(a, 14.0, ink, (0.13 + 0.07 * g) * (1.0 - on));
        p.rim(a, 14.0, 1.0, ink, 0.16 * (1.0 - on), 0.08 * (1.0 - on));
        self.marker(p, a, 14.0, on);
        p.glow(a, 14.0, (a.x + a.w * 0.5, a.y), 40.0, WHITE, 0.16 * g * on);
        let (w, x) = (20.0 + squash, a.x + 4.0 + (20.0 - squash) * t);
        p.fill(area(x, a.y + 5.0, w, 20.0), 10.0, BLACK, 0.25);
        p.fill(area(x, a.y + 4.0, w, 20.0), 10.0, mix(ink, self.tone.text, on), 1.0);
        click
    }

    /// A line of text to type in. True when it changed.
    #[allow(clippy::too_many_arguments)]
    pub fn field(&mut self, p: &Pen, id: u32, a: Area, f: &mut Field, hint: &str, size: f32, ink: Rgb, paper: Rgb) -> bool {
        let written = self.written(id).is_some_and(|t| {
            let t = t.replace("\r\n", "\n");
            let t = if f.lines { t } else { t.replace(['\r', '\n'], " ") };
            let changed = t != f.text;
            f.set(&t);
            changed
        });
        self.told.push(Told::new(id, Kind::Type { text: String::new(), at: 0, mark: 0, hide: f.hide, lines: f.lines, hint: tr(hint).into_owned() }, a, self.clip));
        let me = self.told.len() - 1;
        let inside = a.has(self.input.at) && self.clip.is_none_or(|c| c.has(self.input.at));
        if self.input.hit && self.held.is_none() {
            if inside { (self.held, self.focus, self.near) = (Some(id), Some(id), Some(me)); } else if self.focus == Some(id) { self.focus = None; }
        }
        if inside || self.held == Some(id) { self.beam = true; }
        let mine = self.focus == Some(id);
        let g = self.flow(id, mine as i32 as f32, 300.0, 28.0).clamp(0.0, 1.0);
        let h = self.flow(id + 1, inside as i32 as f32, 300.0, 28.0).clamp(0.0, 1.0);
        let r = 12.0;
        p.fill(a, r, paper, 0.55);
        p.fill(a, r, ink, 0.05 + 0.03 * h);
        p.ring(area(a.x + 0.75, a.y + 0.75, a.w - 1.5, a.h - 1.5), r, 1.5, mix(ink, self.tone.mark, g), 0.14 + 0.10 * h + 0.76 * g);
        let changed = written || mine && f.hear(&mut self.input);
        if speak::on() {
            if let Kind::Type { text, at, mark, .. } = &mut self.told[me].kind { (*text, *at, *mark) = (f.masked_all(), f.at, f.mark); }
        }
        let face = if f.mono { crate::text::CODE } else { FALLBACK };
        let row = p.text.line("Ag", face, size * p.s, 500.0, 1000.0, false).map_or(size * 1.35, |l| l.h / p.s);
        let width = |t: &str| p.text.line(&format!("{t}\u{200b}."), face, size * p.s, 500.0, 20_000.0, false).map_or(0.0, |l| l.w / p.s) - p.text.line(".", face, size * p.s, 500.0, 100.0, false).map_or(0.0, |l| l.w / p.s);
        let top = if f.lines { a.y + 11.0 } else { a.y + (a.h - row) / 2.0 };
        let (caret, tall) = (f.at, a.h - 22.0);
        if f.lines {
            f.down.tall = f.text.matches('\n').count() as f32 * row + row;
            let most = (f.down.tall - tall).max(0.0);
            if inside && most > 0.0 && self.input.turn != 0.0 { f.down.to -= notch(std::mem::take(&mut self.input.turn), a.h); }
            f.down.to = f.down.to.clamp(0.0, most);
            let to = f.down.to;
            glide(&mut f.down.at, to, self.dt, self.still);
        }
        let top = top - f.down.at.x;
        let (cr, before) = f.place(f.at);
        let cx = width(&before);
        let room = a.w - 28.0;
        // keep the caret in sight
        f.slide = f.slide.min(cx).max(cx - room + 2.0).max(0.0);
        if self.held == Some(id) {
            let at = (self.input.at.0 - a.x - 14.0 + f.slide, (self.input.at.1 - top) / row);
            let rows: Vec<&str> = f.text.split('\n').collect();
            let r = (at.1.max(0.0) as usize).min(rows.len() - 1);
            let line = f.masked(rows[r]);
            let (mut best, mut far) = (0, f32::MAX);
            for n in 0..=line.chars().count() {
                let d = (width(&line.chars().take(n).collect::<String>()) - at.0).abs();
                if d < far { (best, far) = (n, d); } else { break; }
            }
            let to = rows[..r].iter().map(|l| l.chars().count() + 1).sum::<usize>() + best;
            f.at = to;
            if self.input.hit { f.mark = to; }
            f.calm = 0.0;
        }
        let (cr, cx) = if self.held == Some(id) { let (r, b) = f.place(f.at); (r, width(&b)) } else { (cr, cx) };
        // keep it in sight up and down as well, but only when it went somewhere
        if f.lines && (changed || f.at != caret || f.calm == 0.0) {
            let y = cr as f32 * row;
            f.down.to = f.down.to.min(y).max(y + row - tall).max(0.0);
        }
        let still = self.still || !mine;
        for (c, to) in f.caret.iter_mut().zip([cx, cr as f32 * row]) {
            if still || (c.x == 0.0 && c.v == 0.0) { *c = Spring::at(to) } else { for _ in 0..4 { c.step(to, 900.0, 58.0, self.dt / 4.0); } }
        }
        f.calm += self.dt;
        p.veil_across(area(a.x + 8.0, a.y + 2.0, a.w - 16.0, a.h - 4.0));
        let x = a.x + 14.0 - f.slide;
        // a long text costs no more than the lines that show
        let seen = |r: usize| { let y = top + r as f32 * row; y + row > a.y && y < a.y + a.h };
        if mine && f.at != f.mark {
            let ((r0, b0), (r1, b1)) = (f.place(f.picked().0), f.place(f.picked().1));
            for (r, l) in f.text.split('\n').enumerate().skip(r0).take(r1 - r0 + 1).filter(|x| seen(x.0)) {
                let from = if r == r0 { width(&b0) } else { 0.0 };
                let to = if r == r1 { width(&b1) } else { width(&f.masked(l)) + 6.0 };
                p.fill(area(x + from, top + r as f32 * row, to - from, row), 4.0, ink, 0.24);
            }
        }
        if f.text.is_empty() {
            p.say(hint, FALLBACK, size, 400.0, x, top, room, false, ink, 0.55);
        }
        for (r, l) in f.text.split('\n').enumerate().filter(|x| seen(x.0)) {
            if let Ok(l) = p.text.line(&f.masked(l), face, size * p.s, 500.0, 20_000.0, false) {
                l.draw(p.d, x * p.s, (top + r as f32 * row) * p.s, ink, 1.0);
            }
        }
        if mine {
            let blink = if f.calm < 0.5 { 1.0 } else { 0.5 + 0.5 * ((f.calm - 0.5) * 5.4).cos() };
            p.fill(area(x + f.caret[0].x - 0.8, top + f.caret[1].x + 1.0, 1.8, row - 2.0), 1.0, ink, blink);
        }
        p.lift();
        let _ = paper;
        changed
    }

    /// A number to drag. Gives the new number, and whether the hand let go.
    #[allow(clippy::too_many_arguments)]
    pub fn slider(&mut self, p: &Pen, id: u32, a: Area, now: f32, min: f32, max: f32, step: f32, ink: Rgb) -> Option<(f32, bool)> {
        let (over, held, _) = self.touch(id, area(a.x - 8.0, a.y, a.w + 16.0, a.h));
        self.is(Kind::Slide { now, min, max, step });
        let key = self.moved(id, now, min, max, step);
        let g = self.flow(id + 1, (over || held) as i32 as f32, 320.0, 24.0);
        let end = (now - min) / (max - min).max(1e-6);
        // the knob is under the finger, and only a click far away from it is seen as a short glide
        let t = if held { self.chase(id + 2, end, 48.0) } else { self.flow(id + 2, end, 420.0, 36.0) }.clamp(0.0, 1.0);
        let (ty, x) = (a.y + a.h / 2.0, a.x + 8.0 + t * (a.w - 16.0));
        p.fill(area(a.x, ty - 2.5, a.w, 5.0), 2.5, ink, 0.18);
        self.filled(p, area(a.x, ty - 2.5, x - a.x, 5.0));
        p.dot(x, ty + 1.0, 8.0 + 2.0 * g, BLACK, 0.30);
        p.dot(x, ty, 8.0 + 2.0 * g, ink, 1.0);
        if let Some(v) = key { return (v != now).then_some((v, true)); }
        if !held { return None; }
        let want = min + ((self.input.at.0 - a.x - 8.0) / (a.w - 16.0)).clamp(0.0, 1.0) * (max - min);
        let want = if step > 0.0 { min + ((want - min) / step).round() * step } else { want };
        let want = want.clamp(min, max);
        (want != now || self.input.up).then_some((want, self.input.up))
    }

    /// One of several. A few fit in a row; more unfold below. Gives the height and what was picked.
    #[allow(clippy::too_many_arguments)]
    pub fn choice(&mut self, p: &Pen, id: u32, a: (f32, f32, f32), names: &[&str], at: usize, ink: Rgb, paper: Rgb) -> (f32, Option<usize>) {
        let (x, y, w) = a;
        let need: f32 = names.iter().map(|n| p.wide(n, 13.5, 600.0) + 28.0).sum();
        if need + 6.0 <= w {
            return (36.0, self.segments(p, id, x, y, 36.0, names, at, ink, paper, Some(w)).1);
        }
        let open = self.open.contains(&id);
        let t = self.flow(id + 3, open as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
        let (over, _, click) = self.touch(id, area(x, y, w, 36.0));
        self.is(Kind::Fold(open));
        let g = self.flow(id + 1, over as i32 as f32, 320.0, 24.0);
        p.glass(area(x, y, w, 36.0), 18.0, ink, paper, 1.0);
        p.fill(area(x, y, w, 36.0), 18.0, ink, 0.03 + 0.05 * g);
        p.say(names.get(at).copied().unwrap_or("Pick one"), FALLBACK, 13.5, 600.0, x + 16.0, y + 8.5, w - 60.0, false, ink, 1.0);
        let (mx, my, d) = (x + w - 20.0, y + 18.0 - 2.0 + 4.0 * t, 4.0 * (1.0 - 2.0 * t));
        p.line((mx - 5.0, my - d / 2.0 + 1.0), (mx, my + d / 2.0 + 1.0), 1.8, ink, 0.9);
        p.line((mx, my + d / 2.0 + 1.0), (mx + 5.0, my - d / 2.0 + 1.0), 1.8, ink, 0.9);
        // it stays unfolded until it is folded again, so the next pick is one click away
        if click { if open { self.open.retain(|i| *i != id); } else { self.open.push(id); } }
        if t < 0.01 { return (36.0, None); }
        // the choices flow like words
        let (mut cx, mut cy, mut picked, mut rows) = (x, y + 44.0, None, vec![]);
        for (i, n) in names.iter().enumerate() {
            let cw = p.wide(n, 13.5, 600.0) + 26.0;
            if cx + cw > x + w && cx > x { (cx, cy) = (x, cy + 38.0); }
            let r = area(cx, y + (cy - y) * (0.6 + 0.4 * t), cw, 32.0);
            let (over, _, click) = if open { self.touch(id + 10 + i as u32, r) } else { (false, false, false) };
            if open { self.is(Kind::Pick(i == at)); }
            p.fill(r, 16.0, paper, 0.45 * t);
            p.fill(r, 16.0, ink, t * if over { 0.20 } else { 0.09 });
            rows.push((r, *n));
            if click { picked = Some(i); }
            cx += cw + 6.0;
        }
        if let Some((r, _)) = rows.get(at) {
            let to = [r.x - x, r.y - y, r.w];
            let [gx, gy, gw] = std::array::from_fn(|i| self.flow(id + 5_000_000 * (i as u32 + 1), to[i], 420.0, 38.0));
            self.marker(p, area(x + gx, y + gy, gw, 32.0), 16.0, t);
        }
        for (i, (r, n)) in rows.iter().enumerate() {
            p.mid(n, 13.5, 600.0, r.x + r.w / 2.0, r.y + 16.0, if i == at { self.tone.text } else { ink }, t);
        }
        (36.0 + (cy + 38.0 - y - 36.0) * t, picked)
    }

    /// Everything until `end_scroll` moves with the mouse wheel. Gives how far it has moved.
    pub fn scroll(&mut self, p: &Pen, view: Area, s: &mut Scroll) -> f32 {
        if view.has(self.input.at) && self.input.turn != 0.0 {
            s.to -= notch(std::mem::take(&mut self.input.turn), view.h);
        }
        s.to += self.sought(view, s.to - s.at.x);
        s.to = s.to.clamp(0.0, (s.tall - view.h).max(0.0));
        glide(&mut s.at, s.to, self.dt, self.still);
        self.old_clip = self.clip;
        self.clip = Some(view);
        p.veil(view, s.at.x.clamp(0.0, 18.0), (s.tall - view.h - s.at.x).clamp(0.0, 26.0));
        s.at.x
    }
    pub fn end_scroll(&mut self, p: &Pen) {
        p.lift();
        self.clip = self.old_clip.take();
    }

    /// A list in a column, with one marker that glides to the one in use.
    pub fn column(&mut self, p: &Pen, id: u32, a: (f32, f32, f32), names: &[&str], at: usize, ink: Rgb) -> Option<usize> {
        self.column_from(p, id, a, names, at, ink, 14.0)
    }
    /// The same with the names further in, so that something fits in front of them.
    #[allow(clippy::too_many_arguments)]
    pub fn column_from(&mut self, p: &Pen, id: u32, a: (f32, f32, f32), names: &[&str], at: usize, ink: Rgb, inset: f32) -> Option<usize> {
        let (x, y, w) = a;
        let row = 40.0;
        let my = self.flow(id, at as f32 * row, 330.0, 30.0);
        let m = area(x, y + my, w, row - 4.0);
        self.beam(p, m, 12.0, ink);
        let mut picked = None;
        for (i, n) in names.iter().enumerate() {
            let r = area(x, y + i as f32 * row, w, row - 4.0);
            let (over, _, click) = self.touch(id + 10 + i as u32, r);
            self.one_of(id.max(1), i == at, false);
            let g = self.flow(id + 200 + i as u32, (over || i == at) as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            p.say(n, FALLBACK, 14.5, 600.0, x + inset, r.y + 8.5, w - inset - 6.0, false, ink, 0.80 + 0.20 * g);
            if click && i != at { picked = Some(i); }
        }
        picked
    }

    /// A name, a number and a slider under them. True while it changes.
    #[allow(clippy::too_many_arguments)]
    pub fn slide(&mut self, p: &Pen, id: u32, a: (f32, f32, f32), name: &str, shown: &str, now: &mut f32, range: (f32, f32, f32), ink: Rgb) -> bool {
        let (x, y, w) = a;
        p.say(name, FALLBACK, 13.5, 600.0, x, y, w * 0.7, false, ink, 0.92);
        let sw = p.wide(shown, 13.5, 500.0);
        p.say(shown, FALLBACK, 13.5, 500.0, x + w - sw, y, sw + 4.0, false, ink, 0.86);
        match self.slider(p, id, area(x, y + 19.0, w, 26.0), *now, range.0, range.1, range.2, ink) {
            Some((v, _)) if v != *now => { *now = v; true }
            _ => false,
        }
    }

    pub fn body(&mut self, p: &Pen, t: &str, x: f32, y: f32, w: f32, ink: Rgb) -> f32 {
        p.say(t, FALLBACK, 14.5, 400.0, x, y, w, true, ink, 0.86).1
    }

}

/// How far a list goes with the mouse wheel: as many lines as Windows is set to.
pub fn notch(turn: f32, page: f32) -> f32 {
    let mut lines = 3u32;
    let _ = unsafe { SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, Some(&mut lines as *mut _ as _), Default::default()) };
    // so many mean a whole page
    turn * if lines > 100 { page * 0.9 } else { (lines as f32 * 100.0 / 3.0).min(page * 0.9) }
}

/// Follow the hand: fastest in the first picture, then softer and softer. The same at every rate of pictures.
pub fn glide(s: &mut Spring, to: f32, dt: f32, still: bool) {
    if still {
        *s = Spring::at(to);
    } else if dt > 0.0 {
        let was = s.x;
        s.x += (to - s.x) * (1.0 - (-dt * 21.0).exp());
        if (to - s.x).abs() < 0.002 { s.x = to; }
        s.v = (s.x - was) / dt;
    }
}

unsafe extern "system" fn window_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let hear = |e| app::send(app::Event::Heard(h.0 as isize, e));
    let xy = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    if let Some(r) = speak::hear(h, m, wp, lp) { return r; }
    match m {
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            hear(Heard::Move(xy.0, xy.1));
        }
        0x02A3 => hear(Heard::Out), // WM_MOUSELEAVE
        WM_LBUTTONDOWN => {
            SetCapture(h);
            hear(Heard::Move(xy.0, xy.1));
            hear(Heard::Down);
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            hear(Heard::Up);
        }
        WM_RBUTTONDOWN => {
            hear(Heard::Move(xy.0, xy.1));
            hear(Heard::Other);
        }
        WM_MOUSEWHEEL => hear(Heard::Turn((wp.0 >> 16) as i16 as f32 / 120.0)),
        WM_KEYDOWN => hear(Heard::Key(wp.0 as u16)),
        WM_MBUTTONDOWN => hear(Heard::Key(VK_MBUTTON.0)),
        WM_XBUTTONDOWN => hear(Heard::Key(VK_MBUTTON.0 + (wp.0 >> 16) as u16)),
        WM_SYSKEYDOWN if wp.0 as u16 != VK_F4.0 => hear(Heard::Key(wp.0 as u16)),
        WM_CHAR => {
            // an emoji comes in two halves
            static FIRST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let (now, first) = (wp.0 as u32, FIRST.swap(0, std::sync::atomic::Ordering::Relaxed));
            let now = match now {
                0xD800..=0xDBFF => {
                    FIRST.store(now, std::sync::atomic::Ordering::Relaxed);
                    return LRESULT(0);
                }
                0xDC00..=0xDFFF if first != 0 => 0x10000 + ((first - 0xD800) << 10) + (now - 0xDC00),
                n => n,
            };
            if let Some(c) = char::from_u32(now).filter(|c| !c.is_control()) {
                hear(Heard::Char(c));
            }
        }
        WM_CLOSE => app::send(app::Event::Closed(h.0 as isize)),
        WM_ERASEBKGND => return LRESULT(1),
        WM_GETMINMAXINFO => {
            let s = scale_of(h);
            let i = &mut *(lp.0 as *mut MINMAXINFO);
            let least = GetWindowLongPtrW(h, GWLP_USERDATA);
            if least != 0 {
                i.ptMinTrackSize = POINT { x: ((least & 0xffff) as f32 * s) as i32, y: ((least >> 16) as f32 * s) as i32 };
            }
        }
        WM_DPICHANGED => {
            let r = &*(lp.0 as *const RECT);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        // Windows runs its own loop while a window is moved or resized. The timer keeps the wheel alive in it.
        WM_ENTERSIZEMOVE => {
            SetTimer(Some(h), 1, 8, None);
        }
        WM_EXITSIZEMOVE => {
            let _ = KillTimer(Some(h), 1);
        }
        WM_TIMER | WM_SIZE => {
            hear(Heard::Stir);
            app::while_moving(Some(h));
        }
        WM_PAINT => {
            hear(Heard::Stir);
            return DefWindowProcW(h, m, wp, lp);
        }
        WM_DROPFILES => {
            let d = windows::Win32::UI::Shell::HDROP(wp.0 as _);
            app::send(app::Event::Dropped(h.0 as isize, crate::desk::dropped(d)));
            windows::Win32::UI::Shell::DragFinish(d);
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}


/// Text and paper of the windows: the skin's, or Windows' own for people who need strong contrast.
pub fn colours(page: &gyre_skin::Page) -> (Rgb, Rgb) {
    if crate::desk::high_contrast() { crate::desk::system_colours() } else { (page.ink, page.paper) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list moves in the first picture after the mouse wheel, and is nearly there a tenth of a second later. It ends
    /// at the same place at 60 and at 240 pictures a second.
    #[test]
    fn a_list_follows_the_mouse_wheel_at_once() {
        let at = |hz: f32, secs: f32| { let mut s = Spring::default(); for _ in 0..(secs * hz).round() as i32 { glide(&mut s, 100.0, 1.0 / hz, false); } s.x };
        assert!(at(144.0, 1.0 / 144.0) > 12.0, "{}", at(144.0, 1.0 / 144.0));
        assert!(at(144.0, 0.1) > 85.0 && at(144.0, 0.25) > 99.0);
        assert!((at(60.0, 0.1) - at(240.0, 0.1)).abs() < 0.5);
        assert_eq!(at(60.0, 2.0), 100.0);
    }

    /// A window that asks for less height than Windows allows it stays where it is, however often it asks.
    #[test]
    fn a_window_that_is_too_small_does_not_fall_down() {
        let gpu = Gpu::new().unwrap();
        let w = Win::new(&gpu, "Gyre test", (420.0, 460.0), (360.0, 260.0), None, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU, WINDOW_EX_STYLE::default()).unwrap();
        let place = || { let mut r = RECT::default(); unsafe { GetWindowRect(w.hwnd, &mut r).unwrap() }; r };
        w.fit(420.0, 166.0);
        let first = place();
        for _ in 0..200 { w.fit(420.0, 166.0); }
        assert_eq!(place(), first, "it moved");
        // and one that is taller than the screen ends up on it
        for _ in 0..50 { w.fit(420.0, 9000.0); }
        let (r, screen) = (place(), screen_at((first.left, first.top)).0);
        assert!(r.top >= screen.top && r.bottom <= screen.bottom, "{r:?} is not inside {screen:?}");
    }


    #[test]
    fn everything_picked_can_be_read_in_every_skin() {
        let more = std::fs::read_dir("../../workshop").unwrap().flatten().filter(|d| d.path().join("skin.toml").exists());
        let skins: Vec<gyre_skin::Skin> = gyre_skin::built_in().into_iter().chain(more.map(|d| { let r = |n: &str| std::fs::read_to_string(d.path().join(n)).unwrap(); gyre_skin::Skin::parse("x", &r("skin.toml"), &r("wheel.glsl")).unwrap() })).collect();
        assert!(skins.len() >= 12);
        for s in &skins {
            let (t, paper) = (Tone::of(s), s.page.paper);
            for (what, a, b, least) in [
                ("the top of a key", t.text, t.lit, 4.0), ("a key", t.text, t.deep, 4.0), ("a line that fills", t.mark, paper, 2.4),
                ("the picked line", s.page.ink, mix(paper, t.lit, t.beam), 4.5),
            ] {
                let c = contrast(a, b);
                assert!(c >= least, "{}: {what} has only {c:.1}", s.name);
            }
        }
    }
}
