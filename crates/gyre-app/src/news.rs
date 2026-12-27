//! What is new: the notes of a version, and messages. The wheel of the skin looks in from the corner.

use crate::app::{self, Event};
use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::notes::{blocks, Block, Note};
use crate::pictures::Pictures;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::words::tr;
use crate::{shell, update};
use anyhow::Result;
use gyre_wheel::Wheel;
use std::collections::{HashMap, HashSet};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct News {
    win: Win,
    /// Shown whole.
    notes: Vec<Note>,
    /// Listed below, and unfolded on a click.
    older: Vec<Note>,
    open: HashSet<String>,
    read: HashMap<String, Vec<Block>>,
    /// How tall an unfolded one is.
    tall: HashMap<String, f32>,
    pictures: Pictures,
    scroll: Scroll,
    wheel: Wheel,
}

impl News {
    /// `calm` is for a window that comes up by itself: it does not take the keyboard away.
    pub fn new(gpu: &Gpu, notes: Vec<Note>, older: Vec<Note>, calm: bool) -> Result<News> {
        let win = Win::new(gpu, "What's new", (580.0, 720.0), (420.0, 420.0), None, WS_OVERLAPPEDWINDOW, if calm { WS_EX_TOPMOST | WS_EX_NOACTIVATE } else { WINDOW_EX_STYLE::default() })?;
        let mut wheel = Wheel::new(9, 0.0);
        wheel.still = crate::overlay::no_motion();
        wheel.begin(gyre_wheel::Phase::Open);
        Ok(News { win, notes, older, open: HashSet::new(), read: HashMap::new(), tall: HashMap::new(), pictures: Pictures::default(), scroll: Scroll::default(), wheel })
    }

    /// The same window with something else in it.
    pub fn say(&mut self, notes: Vec<Note>, older: Vec<Note>) {
        (self.notes, self.older) = (notes, older);
        self.scroll = Scroll::default();
    }
}

/// The picture of an address, once it is here.
fn picture(pictures: &mut Pictures, gpu: &Gpu, url: &str) -> Option<(windows::Win32::Graphics::Direct2D::ID2D1Bitmap1, (f32, f32))> {
    let from = url.to_string();
    pictures.get(gpu, url, move || {
        // while a note is being written its picture is only here yet
        let here = std::path::Path::new("news").join(from.rsplit('/').next()?);
        let b = if cfg!(debug_assertions) && here.is_file() { std::fs::read(here).ok()? } else { gyre_tools::net::get(&from, "", 12 << 20).ok()? };
        let i = image::load_from_memory(&b).ok()?;
        Some(if i.width() > 1400 { i.thumbnail(1400, 4000) } else { i }.to_rgba8())
    })
}

/// Draw blocks from `y` on, and give back where they end.
#[allow(clippy::too_many_arguments)]
fn write(p: &Pen, ui: &mut Ui, gpu: &Gpu, pictures: &mut Pictures, font: &str, of: &[Block], id: &mut u32, (x, mut y, w): (f32, f32, f32), ink: Rgb, paper: Rgb) -> f32 {
    for (i, b) in of.iter().enumerate() {
        match b {
            Block::Text { level, mark, deep, quote, spans } => {
                let (size, weight, f) = match level { 1 => (24.0, 650.0, font), 2 => (19.0, 650.0, font), 3 => (16.0, 650.0, font), _ => (15.0, 400.0, FALLBACK) };
                if *level > 0 && i > 0 { y += 12.0; }
                let mut dx = (*deep).saturating_sub(1) as f32 * 22.0 + if *deep > 0 { 22.0 } else { 0.0 };
                if *quote { dx += 18.0; }
                let Ok((l, links)) = p.text.rich(spans, f, size * p.s, weight, (w - dx) * p.s) else { continue };
                let h = l.h / p.s;
                if *quote { p.fill(area(x + 2.0, y, 3.0, h), 1.5, ink, 0.4); }
                match mark.as_str() {
                    "" => {}
                    "•" => p.dot(x + dx - 12.0, y + 10.5, 2.4, ink, 0.7),
                    m => { p.say(m, FALLBACK, 15.0, 600.0, x + dx - 22.0, y, 22.0, false, ink, 0.8); }
                }
                l.draw(p.d, ((x + dx) * p.s).round(), (y * p.s).round(), ink, if *level > 0 { 1.0 } else { 0.92 });
                for ((to, rects), name) in links.into_iter().zip(spans.iter().filter(|s| s.link.is_some())) {
                    for (row, r) in rects.into_iter().enumerate() {
                        *id += 1;
                        let a = area(x + dx + r[0] / p.s, y + r[1] / p.s, r[2] / p.s, r[3] / p.s);
                        let (over, _, click) = ui.touch(*id, a);
                        ui.named(&name.text);
                        // the rest of a link that goes on in the next row
                        if row > 0 { ui.told.pop(); }
                        let g = ui.flow(*id, over as i32 as f32, 300.0, 30.0);
                        p.fill(a.grow(3.0), 6.0, ink, 0.12 * g);
                        if click { shell::open(&to); }
                    }
                }
                y += h + if *level > 0 { 6.0 } else if *deep > 0 { 7.0 } else { 13.0 };
            }
            Block::Code(t) => {
                let l = p.text.line(t, crate::text::CODE, 13.0 * p.s, 400.0, (w - 32.0) * p.s, true);
                let Ok(l) = l else { continue };
                let h = l.h / p.s + 24.0;
                p.fill(area(x, y, w, h), 14.0, ink, 0.09);
                l.draw(p.d, ((x + 16.0) * p.s).round(), ((y + 12.0) * p.s).round(), ink, 0.95);
                y += h + 14.0;
            }
            Block::Picture(url) => y += show(p, gpu, pictures, url, (x, y, w), ink) + 14.0,
            Block::Line => { p.fill(area(x, y + 6.0, w, 1.0), 0.5, ink, 0.18); y += 20.0; }
        }
    }
    let _ = paper;
    y
}

/// A picture over the whole width, or room for it while it comes.
fn show(p: &Pen, gpu: &Gpu, pictures: &mut Pictures, url: &str, (x, y, w): (f32, f32, f32), ink: Rgb) -> f32 {
    match picture(pictures, gpu, url) {
        Some((b, (bw, bh))) => {
            let wide = w.min(bw);
            let h = wide * bh / bw.max(1.0);
            p.image(&b, area(x, y, wide, h), 16.0, 1.0);
            h
        }
        None if pictures.busy() => { p.fill(area(x, y, w, 180.0), 16.0, ink, 0.07); 180.0 }
        None => 0.0,
    }
}

impl Panel for News {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }
    fn news(&mut self) -> Option<&mut News> {
        Some(self)
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let skin = &dress.skin;
        let (ink, paper) = colours(&skin.page);
        let s = self.win.ui.scale;
        let (dt, time) = (self.win.ui.dt, self.win.time);
        self.wheel.twist = skin.shape.twist;
        self.wheel.picked = Some(((time / 1.9) as usize * 2) % self.wheel.count);
        self.wheel.step(dt, (time * 0.4).sin() * 0.7, (time * 0.4).cos() * 0.7);
        let behind = Peek { dress, wheel: &self.wheel, radius: 150.0 * s, from_right: 74.0 * s, top: 34.0 * s };
        let (p, w, h) = self.win.begin_over(gpu, text, dress, Some(behind))?;
        // the wheel fades into the page
        p.wash(area(0.0, 0.0, w, 200.0), 0.0, false, &[(0.0, paper, 0.0), (0.35, paper, 0.12), (0.64, paper, 0.80), (1.0, paper, 0.84)]);
        p.fill(area(0.0, 200.0, w, h), 0.0, paper, 0.84);
        let ui = &mut self.win.ui;
        let esc = ui.key(VK_ESCAPE);
        let (x, room) = (34.0, w - 68.0);
        let foot = 78.0;
        let off = ui.scroll(&p, area(0.0, 0.0, w, h - foot), &mut self.scroll);
        let mut y = 40.0 - off;
        let top = y;
        let mut id = 2000;
        for (i, n) in self.notes.iter().enumerate() {
            if i > 0 { y += 34.0; }
            let wide = if i == 0 { (room - 196.0).max(240.0) } else { room };
            if !n.date.is_empty() || n.release {
                let small = match (n.release, n.date.is_empty()) { (true, false) => format!("{} {}, {}", tr("Version"), n.id, n.date), (true, true) => format!("{} {}", tr("Version"), n.id), _ => n.date.clone() };
                y += p.say(&small, FALLBACK, 13.5, 600.0, x, y, wide, false, ink, 0.84).1 + 4.0;
            }
            // the maker's own words are not translated
            if let Ok(l) = p.text.line(&n.title, &skin.page.font, if i == 0 { 38.0 } else { 26.0 } * p.s, 650.0, wide * p.s, true) {
                l.draw(p.d, ((x - 1.0) * p.s).round(), (y * p.s).round(), ink, 1.0);
                y += l.h / p.s + 18.0;
            }
            if !n.picture.is_empty() { y += show(&p, gpu, &mut self.pictures, &n.picture, (x, y, room), ink) + 18.0; }
            let b = self.read.entry(n.id.clone()).or_insert_with(|| blocks(&n.text));
            y = write(&p, ui, gpu, &mut self.pictures, &skin.page.font, b, &mut id, (x, y, room), ink, paper);
            if let Some((name, to)) = &n.button {
                let bw = p.wide(name, 14.0, 600.0) + 44.0;
                id += 5;
                if ui.button(&p, 5000 + i as u32 * 5, area(x, y + 4.0, bw, 42.0), name, 1.0, ink, paper) { shell::open(to); }
                y += 58.0;
            }
        }
        if !self.older.is_empty() {
            y += 26.0;
            y += p.say("Earlier versions", &skin.page.font, 20.0, 650.0, x, y, room, false, ink, 1.0).1 + 10.0;
            for (i, n) in self.older.iter().enumerate() {
                let a = area(x - 10.0, y, room + 20.0, 42.0);
                let key = 6000 + i as u32 * 5;
                let (over, _, click) = ui.touch(key, a);
                let is = self.open.contains(&n.id);
                ui.is(crate::speak::Kind::Fold(is));
                let g = ui.flow(key, over as i32 as f32, 300.0, 30.0);
                let t = ui.flow(key + 1, is as i32 as f32, 240.0, 28.0).clamp(0.0, 1.0);
                p.fill(a, 12.0, ink, 0.05 + 0.05 * g);
                p.say(&n.title, FALLBACK, 15.0, 600.0, x + 6.0, y + 11.0, room - 130.0, false, ink, 1.0);
                let dw = p.wide(&n.date, 13.0, 400.0);
                p.say(&n.date, FALLBACK, 13.0, 400.0, x + room - dw - 26.0, y + 12.0, dw + 4.0, false, ink, 0.84);
                // an arrow that turns over
                let (cx, cy, k) = (x + room - 8.0, y + 21.0, 1.0 - 2.0 * t);
                p.line((cx - 5.0, cy - 2.6 * k), (cx, cy + 2.6 * k), 1.8, ink, 0.9);
                p.line((cx, cy + 2.6 * k), (cx + 5.0, cy - 2.6 * k), 1.8, ink, 0.9);
                if click && !self.open.remove(&n.id) { self.open.insert(n.id.clone()); }
                y += 48.0;
                if t > 0.02 {
                    let b = self.read.entry(n.id.clone()).or_insert_with(|| blocks(&n.text));
                    let from = y + 6.0;
                    // it slides open: measured by drawing, clipped by what is open now
                    let tall = self.tall.get(&n.id).copied().unwrap_or(0.0);
                    p.dim(area(0.0, from, w, tall * t), 1.0);
                    let end = write(&p, ui, gpu, &mut self.pictures, &skin.page.font, b, &mut id, (x + 6.0, from, room - 12.0), ink, paper);
                    p.lift();
                    self.tall.insert(n.id.clone(), end - from + 10.0);
                    y = from + (end - from + 10.0) * t;
                }
            }
        }
        self.scroll.tall = y - top + 40.0;
        ui.end_scroll(&p);
        // what can be done with it
        let mut bx = x;
        let state = update::state();
        let main = match &state { update::State::Ready(..) => Some("Restart Gyre"), update::State::Found(_) => Some("Get it"), _ => None };
        if let Some(name) = main {
            let bw = p.wide(&tr(name), 14.0, 600.0) + 44.0;
            if ui.button(&p, 1, area(bx, h - 60.0, bw, 42.0), name, 1.0, ink, paper) {
                match state { update::State::Ready(..) => app::send(Event::Restart(false)), _ => update::take() }
            }
            bx += bw + 8.0;
        }
        for (i, (name, to)) in [("All versions", update::PAGE.trim_end_matches("/latest")), ("Website", "https://1nf3rn0tv.github.io/gyre/")].into_iter().enumerate() {
            let bw = p.wide(&tr(name), 14.0, 600.0) + 40.0;
            if ui.button(&p, 5 + i as u32 * 5, area(bx, h - 60.0, bw, 42.0), name, 0.0, ink, paper) { shell::open(to); }
            bx += bw + 8.0;
        }
        self.win.end(gpu)?;
        self.win.lively = !self.wheel.still || self.pictures.busy();
        if esc { app::send(Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}
