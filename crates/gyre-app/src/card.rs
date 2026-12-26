//! A small card in the corner for work that takes a while: what is being made, how far it is, and a button.

use crate::gpu::{Behind, Frame, Gpu};
use crate::jobs::Job;
use crate::look::Dressed;
use crate::overlay::{cursor, no_motion, screen_at};
use crate::shell;
use crate::surface::Surface;
use crate::text::{rgba, Text};
use anyhow::Result;
use gyre_wheel::{Spring, Wheel};
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 372.0;
const H: f32 = 92.0;
/// Clear space around the card inside its window.
const PAD: f32 = 10.0;
const STAYS: f32 = 6.0;

pub struct Card {
    pub hwnd: HWND,
    pub surface: Surface,
    job: Arc<Job>,
    wheel: Wheel,
    slide: Spring,
    press: Spring,
    place: (i32, i32),
    scale: f32,
    time: f32,
    last: Instant,
    /// Seconds since the work ended, not counting while the pointer is on the card.
    ended: f32,
    leaving: bool,
    pub gone: bool,
}

pub fn size(scale: f32) -> (i32, i32) {
    (((W + PAD * 2.0) * scale) as i32, ((H + PAD * 2.0) * scale) as i32)
}

impl Card {
    /// `row` counts cards from the bottom.
    pub fn new(gpu: &Gpu, hwnd: HWND, job: Arc<Job>, row: usize) -> Result<Card> {
        let (area, scale) = screen_at(cursor());
        let (w, h) = size(scale);
        let place = (area.right - w - (6.0 * scale) as i32, area.bottom - (h - (PAD * scale) as i32) * (row as i32 + 1) - (6.0 * scale) as i32);
        let surface = Surface::new(gpu, hwnd, w as u32, h as u32)?;
        unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), place.0, place.1, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW)? };
        let mut wheel = Wheel::new(6, 0.0);
        wheel.still = no_motion();
        let slide = if wheel.still { Spring::at(1.0) } else { Spring::default() };
        Ok(Card { hwnd, surface, job, wheel, slide, press: Spring::default(), place, scale, time: 0.0, last: Instant::now(), ended: 0.0, leaving: false, gone: false })
    }

    fn button(&self) -> D2D_RECT_F {
        let s = self.scale;
        let (r, y) = ((PAD + W - 14.0) * s, (PAD + H / 2.0) * s);
        D2D_RECT_F { left: r - 78.0 * s, top: y - 19.0 * s, right: r, bottom: y + 19.0 * s }
    }

    fn over(&self, r: D2D_RECT_F) -> bool {
        let p = cursor();
        let (x, y) = ((p.0 - self.place.0) as f32, (p.1 - self.place.1) as f32);
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }

    fn file(&self) -> Option<std::path::PathBuf> {
        self.job.look(|s| s.end.as_ref().and_then(|e| e.as_ref().ok()).and_then(|f| f.file.clone()))
    }

    pub fn click(&mut self) {
        if !self.over(self.button()) {
            return;
        }
        self.press.v = -9.0;
        let ended = self.job.look(|s| s.end.is_some());
        if !ended {
            self.job.cancel.cancel();
        } else if let Some(f) = self.file() {
            shell::reveal(&f);
        }
        if ended {
            self.leaving = true;
        }
    }

    pub fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        self.time += dt * dress.skin.number("speed");
        let (fraction, end) = self.job.look(|s| (s.fraction, s.end.clone()));
        let s = self.scale;
        let whole = D2D_RECT_F { left: 0.0, top: 0.0, right: self.surface.size.0 as f32, bottom: self.surface.size.1 as f32 };
        if end.is_some() && !self.over(whole) {
            self.ended += dt;
        }
        let stopped = matches!(&end, Some(Err(e)) if e == "Cancelled");
        if self.ended > STAYS || stopped {
            self.leaving = true;
        }
        for _ in 0..4 {
            self.slide.step(if self.leaving { 0.0 } else { 1.0 }, 170.0, 24.0, dt / 4.0);
            self.press.step(0.0, 300.0, 16.0, dt / 4.0);
        }
        if self.wheel.still {
            self.slide = Spring::at(if self.leaving { 0.0 } else { 1.0 });
        }
        if self.leaving && self.slide.x < 0.02 {
            self.gone = true;
        }
        // the small wheel looks around while it works, and lights up fully when it is done
        self.wheel.twist = dress.skin.shape.twist;
        self.wheel.goal = if end.is_some() { 1.0 } else { fraction };
        self.wheel.begin(if end.is_some() { gyre_wheel::Phase::Done } else { gyre_wheel::Phase::Working });
        self.wheel.picked = if end.is_some() { None } else { Some((self.time / 0.7) as usize % self.wheel.count) };
        self.wheel.step(dt, (self.time * 1.5).sin() * 0.75, (self.time * 1.5).cos() * 0.75);

        let skin = &dress.skin;
        let (ink, paper) = (skin.page.ink, skin.page.paper);
        let b = self.button();
        let hover = self.over(b);
        let has_file = self.file().is_some();
        let c = self.surface.canvas(gpu)?;
        gpu.clear(c, [0.0; 4]);
        let shift = (1.0 - self.slide.x) * (W + PAD * 2.0) * s;
        let show = self.slide.x.clamp(0.0, 1.0);
        let round = |r: D2D_RECT_F, k: f32| D2D1_ROUNDED_RECT { rect: r, radiusX: k, radiusY: k };
        unsafe {
            gpu.d2d.SetTarget(&c.bitmap);
            gpu.d2d.BeginDraw();
            let body = D2D_RECT_F { left: PAD * s + shift, top: PAD * s, right: (PAD + W) * s + shift, bottom: (PAD + H) * s };
            for i in 0..5 {
                let g = (i as f32 * 2.0 + 1.0) * s;
                let shade = gpu.d2d.CreateSolidColorBrush(&rgba([0.0; 3], 0.05 * show), None)?;
                let r = D2D_RECT_F { left: body.left - g, top: body.top - g * 0.6, right: body.right + g, bottom: body.bottom + g };
                gpu.d2d.FillRoundedRectangle(&round(r, 22.0 * s + g), &shade);
            }
            gpu.d2d.FillRoundedRectangle(&round(body, 22.0 * s), &gpu.d2d.CreateSolidColorBrush(&rgba(paper, 1.0), None)?);
            gpu.d2d.EndDraw(None, None)?;
            gpu.d2d.SetTarget(None);
        }
        let half = 33.0 * s;
        let at = ((PAD + H / 2.0) * s + shift, (PAD + H / 2.0) * s);
        let f = Frame::new(skin, &self.wheel, at, c.size, half * 0.74, self.time + 9.0, Behind::Thumb { half });
        gpu.draw(c, &dress.ps, &f, None, None);

        let (title, note) = match &end {
            None => (self.job.title.clone(), format!("{}, {:.0}%", self.job.says, fraction * 100.0)),
            Some(Ok(d)) => (self.job.title.clone(), format!("{}, {}", d.title, d.note)),
            Some(Err(e)) => ("Not done".to_string(), e.clone()),
        };
        let word = match &end {
            None => "Cancel",
            Some(Ok(_)) if has_file => "Show",
            _ => "Close",
        };
        unsafe {
            gpu.d2d.SetTarget(&c.bitmap);
            gpu.d2d.BeginDraw();
            let x = (PAD + H + 4.0) * s;
            let room = b.left - x - 12.0 * s;
            let font = &skin.page.font;
            let t = text.line(&title, font, 15.5 * s, 600.0, room, false)?;
            let n = text.line(&note, crate::text::FALLBACK, 13.5 * s, 400.0, room, false)?;
            let top = (PAD + H / 2.0) * s - (t.h + n.h + 2.0 * s) / 2.0;
            t.draw(&gpu.d2d, x + shift, top, ink, 1.0);
            n.draw(&gpu.d2d, x + shift, top + t.h + 2.0 * s, ink, 0.78);
            let k = self.press.x * 3.0 * s;
            let r = D2D_RECT_F { left: b.left + shift - k, top: b.top - k, right: b.right + shift + k, bottom: b.bottom + k };
            let solid = end.is_some();
            let fill = gpu.d2d.CreateSolidColorBrush(&rgba(ink, if solid { if hover { 0.88 } else { 1.0 } } else if hover { 0.22 } else { 0.12 }), None)?;
            gpu.d2d.FillRoundedRectangle(&round(r, 19.0 * s), &fill);
            let l = text.line(word, crate::text::FALLBACK, 13.5 * s, 600.0, 80.0 * s, false)?;
            l.middle(&gpu.d2d, (r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, 1.0, if solid { paper } else { ink }, 1.0);
            gpu.d2d.EndDraw(None, None)?;
            gpu.d2d.SetTarget(None);
        }
        self.surface.present()
    }
}
