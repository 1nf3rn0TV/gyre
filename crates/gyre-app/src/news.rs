//! What is new: the notes of a version, and messages. The wheel of the skin looks in from the corner, and what is new
//! stands in two columns.

use crate::app::{self, Event};
use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::notes::{blocks, day, point, Block, Note, Span};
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

/// What the window is about.
pub enum Of {
    /// What is new since this version. Empty: only the newest.
    Since(String),
    Message(Box<Note>),
    /// Exactly these, to photograph.
    These(Vec<Note>, Vec<Note>),
}

impl Of {
    fn lists(&self) -> (Vec<Note>, Vec<Note>) {
        match self {
            Of::Since(v) => update::whats_new(v),
            Of::Message(n) => (vec![(**n).clone()], crate::notes::releases()),
            Of::These(a, b) => (a.clone(), b.clone()),
        }
    }
}

pub struct News {
    win: Win,
    of: Of,
    /// What was known when the lists were made.
    times: u32,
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
    pub fn new(gpu: &Gpu, of: Of, calm: bool) -> Result<News> {
        let win = Win::new(gpu, "What's new", (660.0, 780.0), (440.0, 460.0), None, WS_OVERLAPPEDWINDOW, if calm { WS_EX_TOPMOST | WS_EX_NOACTIVATE } else { WINDOW_EX_STYLE::default() })?;
        let mut wheel = Wheel::new(9, 0.0);
        wheel.still = crate::overlay::no_motion();
        wheel.begin(gyre_wheel::Phase::Open);
        let mut me = News { win, of: Of::These(vec![], vec![]), times: 0, notes: vec![], older: vec![], open: HashSet::new(), read: HashMap::new(), tall: HashMap::new(), pictures: Pictures::default(), scroll: Scroll::default(), wheel };
        me.say(of);
        Ok(me)
    }

    /// The same window with something else in it.
    pub fn say(&mut self, of: Of) {
        self.of = of;
        self.scroll = Scroll::default();
        self.renew();
        // the list of all versions may not have come yet: Gyre only looks for it some time after it starts
        if !matches!(self.of, Of::These(..)) && (self.notes.iter().any(|n| n.text.is_empty()) || self.older.is_empty()) { update::fetch_notes(); }
    }

    /// Take what is known by now.
    fn renew(&mut self) {
        self.times = crate::notes::times();
        (self.notes, self.older) = self.of.lists();
        self.read.clear();
        self.tall.clear();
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

/// Text with links that can be clicked. Gives how tall it is.
#[allow(clippy::too_many_arguments)]
fn rich(p: &Pen, ui: &mut Ui, spans: &[Span], font: &str, (size, weight): (f32, f32), id: &mut u32, (x, y, w): (f32, f32, f32), ink: Rgb, o: f32) -> f32 {
    let Ok((l, links)) = p.text.rich(spans, font, size * p.s, weight, w * p.s) else { return 0.0 };
    l.draw(p.d, (x * p.s).round(), (y * p.s).round(), ink, o);
    for ((to, rects), name) in links.into_iter().zip(spans.iter().filter(|s| s.link.is_some())) {
        for (row, r) in rects.into_iter().enumerate() {
            *id += 1;
            let a = area(x + r[0] / p.s, y + r[1] / p.s, r[2] / p.s, r[3] / p.s);
            let (over, _, click) = ui.touch(*id, a);
            ui.named(&name.text);
            // the rest of a link that goes on in the next row
            if row > 0 { ui.told.pop(); }
            let g = ui.flow(*id, over as i32 as f32, 300.0, 30.0);
            p.fill(a.grow(3.0), 6.0, ink, 0.12 * g);
            if click { shell::open(&to); }
        }
    }
    l.h / p.s
}

/// Draw blocks from `y` on, and give back where they end.
#[allow(clippy::too_many_arguments)]
fn write(p: &Pen, ui: &mut Ui, gpu: &Gpu, pictures: &mut Pictures, font: &str, of: &[Block], id: &mut u32, (x, mut y, w): (f32, f32, f32), ink: Rgb) -> f32 {
    let mut i = 0;
    while let Some(b) = of.get(i) {
        // points with a name stand side by side, as many as there are in a row
        let run: Vec<_> = of[i..].iter().map_while(point).collect();
        if !run.is_empty() {
            i += run.len();
            let n = if w >= 460.0 { 2 } else { 1 };
            let (gap, cw) = (30.0, if n == 2 { (w - 30.0) / 2.0 } else { w });
            for row in run.chunks(n) {
                let mut tall: f32 = 0.0;
                for (k, (name, words)) in row.iter().enumerate() {
                    let cx = x + k as f32 * (cw + gap);
                    let h = p.name(name, FALLBACK, 15.5, 650.0, cx, y, cw, true, ink, 1.0).1 + 3.0;
                    tall = tall.max(h + rich(p, ui, words, FALLBACK, (14.0, 400.0), id, (cx, y + h, cw), ink, 0.8));
                }
                y += tall + 18.0;
            }
            continue;
        }
        match b {
            Block::Text { level, mark, deep, quote, spans } => {
                let (size, weight, f) = match level { 1 => (24.0, 650.0, font), 2 => (20.0, 650.0, font), 3 => (18.0, 650.0, font), _ => (15.0, 400.0, FALLBACK) };
                if *level > 0 && i > 0 { y += 18.0; }
                let mut dx = (*deep).saturating_sub(1) as f32 * 22.0 + if *deep > 0 { 22.0 } else { 0.0 };
                if *quote { dx += 18.0; }
                match mark.as_str() {
                    "" => {}
                    "•" => p.dot(x + dx - 12.0, y + 10.5, 2.4, ink, 0.7),
                    m => { p.say(m, FALLBACK, 15.0, 600.0, x + dx - 22.0, y, 22.0, false, ink, 0.8); }
                }
                let h = rich(p, ui, spans, f, (size, weight), id, (x + dx, y, w - dx), ink, if *level > 0 { 1.0 } else { 0.92 });
                if *quote { p.fill(area(x + 2.0, y, 3.0, h), 1.5, ink, 0.4); }
                y += h + if *level > 0 { 12.0 } else if *deep > 0 { 7.0 } else { 14.0 };
            }
            Block::Code(t) => {
                if let Ok(l) = p.text.line(t, crate::text::CODE, 13.0 * p.s, 400.0, (w - 32.0) * p.s, true) {
                    let h = l.h / p.s + 24.0;
                    p.fill(area(x, y, w, h), 14.0, ink, 0.09);
                    l.draw(p.d, ((x + 16.0) * p.s).round(), ((y + 12.0) * p.s).round(), ink, 0.95);
                    y += h + 14.0;
                }
            }
            Block::Picture(url) => y += show(p, gpu, pictures, url, (x, y, w), ink) + 14.0,
            Block::Line => { p.fill(area(x, y + 6.0, w, 1.0), 0.5, ink, 0.18); y += 20.0; }
        }
        i += 1;
    }
    y
}

/// The words are not here: say so, and show that they are coming.
fn nothing(p: &Pen, ui: &mut Ui, (x, mut y, w): (f32, f32, f32), ink: Rgb, paper: Rgb) -> f32 {
    match update::fetched() {
        update::Fetch::Busy => {
            // the shape of the lines to come
            for part in [0.94, 0.82, 0.88, 0.46] {
                p.fill(area(x, y + 4.0, w * part, 12.0), 6.0, ink, 0.10);
                y += 25.0;
            }
            y + 12.0
        }
        f => {
            let t = match f { update::Fetch::Failed(e) => format!("{} {}", tr("The notes could not be loaded."), tr(&e)), _ => tr("This version has no notes.").into() };
            y += p.say(&t, FALLBACK, 15.0, 400.0, x, y, w, true, ink, 0.9).1 + 14.0;
            let bw = p.wide("Try again", 14.0, 620.0) + 40.0;
            if ui.button(p, 1990, area(x, y, bw, 40.0), "Try again", 0.0, ink, paper) { update::fetch_notes(); }
            y + 60.0
        }
    }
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
        if self.times != crate::notes::times() { self.renew(); }
        let s = self.win.ui.scale;
        let (dt, time) = (self.win.ui.dt, self.win.time);
        self.wheel.twist = skin.shape.twist;
        self.wheel.picked = Some(((time / 1.9) as usize * 2) % self.wheel.count);
        self.wheel.step(dt, (time * 0.4).sin() * 0.7, (time * 0.4).cos() * 0.7);
        // the wheel belongs to the head of the page and goes away with it, so no text ever runs over it
        let gone = self.scroll.at.x;
        let behind = (gone < 260.0).then(|| Peek { dress, wheel: &self.wheel, radius: 150.0 * s, from_right: 70.0 * s, top: (30.0 - gone) * s });
        let head = behind.is_some();
        let (p, w, h) = self.win.begin_over(gpu, text, dress, behind)?;
        // the ground of the skin stays behind the words, and the wheel fades into it
        let end = if head { 210.0 - gone } else { 0.0 };
        if head { p.wash(area(0.0, -gone, w, 210.0), 0.0, false, &[(0.0, paper, 0.0), (0.42, paper, 0.06), (0.86, paper, 0.62), (1.0, paper, 0.62)]); }
        p.fill(area(0.0, end, w, h - end), 0.0, paper, 0.62);
        // it settles once when it comes up
        let rise = if self.win.ui.still { 0.0 } else { 18.0 * (1.0 - (time / 0.55).min(1.0)).powi(3) };
        let ui = &mut self.win.ui;
        let esc = ui.key(VK_ESCAPE);
        let foot = 78.0;
        let x = 36.0;
        let room = w - x * 2.0;
        let off = ui.scroll(&p, area(0.0, 0.0, w, h - foot), &mut self.scroll);
        let mut y = 44.0 - off + rise;
        let top = -off;
        let mut id = 2000;
        for (i, n) in self.notes.iter().enumerate() {
            let first = i == 0;
            if !first { y += 40.0; }
            // the first title stands beside the wheel
            let wide = if first { (room - 190.0).max(230.0) } else { room };
            // the maker's own words are not translated
            if let Ok(l) = p.text.line(&n.title, &skin.page.font, if first { 36.0 } else { 26.0 } * p.s, 650.0, wide * p.s, true) {
                l.draw(p.d, ((x - 1.0) * p.s).round(), (y * p.s).round(), ink, 1.0);
                y += l.h / p.s + 6.0;
            }
            if !n.date.is_empty() || n.release {
                let small = match (n.release, n.date.is_empty()) { (true, false) => format!("{} {}, {}", tr("Version"), n.id, day(&n.date)), (true, true) => format!("{} {}", tr("Version"), n.id), _ => day(&n.date) };
                y += p.say(&small, FALLBACK, 14.0, 500.0, x, y, room, false, ink, 0.8).1 + 20.0;
            }
            if !n.picture.is_empty() { y += show(&p, gpu, &mut self.pictures, &n.picture, (x, y, room), ink) + 18.0; }
            if n.text.is_empty() { y = nothing(&p, ui, (x, y, wide), ink, paper); }
            let b = self.read.entry(n.id.clone()).or_insert_with(|| blocks(&n.text));
            y = write(&p, ui, gpu, &mut self.pictures, &skin.page.font, b, &mut id, (x, y, room), ink);
            if let Some((name, to)) = &n.button {
                let bw = (p.wide(name, 14.0, 620.0) + 44.0).min(room);
                if ui.button(&p, 5000 + i as u32 * 5, area(x, y + 4.0, bw, 42.0), name, 0.0, ink, paper) { shell::open(to); }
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
                let when = day(&n.date);
                let dw = p.wide(&when, 13.0, 400.0);
                p.say(&when, FALLBACK, 13.0, 400.0, x + room - dw - 26.0, y + 12.0, dw + 4.0, false, ink, 0.84);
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
                    let end = write(&p, ui, gpu, &mut self.pictures, &skin.page.font, b, &mut id, (x + 6.0, from, room - 12.0), ink);
                    p.lift();
                    self.tall.insert(n.id.clone(), end - from + 10.0);
                    y = from + (end - from + 10.0) * t;
                }
            }
        }
        self.scroll.tall = y - top + 28.0;
        ui.end_scroll(&p);
        // what can be done with it: the main key on the right, as in every other window
        let state = update::state();
        let mut done = esc;
        if matches!(state, update::State::Restarting) {
            p.say(update::RESTART_TITLE, FALLBACK, 15.0, 620.0, x, h - 68.0, room, false, ink, 1.0);
            p.say(update::RESTART_NOTE, FALLBACK, 13.5, 400.0, x, h - 46.0, room, false, ink, 0.82);
            let line = area(x, h - 17.0, room, 3.0);
            p.fill(line, 1.5, ink, 0.12);
            ui.activity(&p, line, time);
        } else {
            let main = match &state { update::State::Ready(..) => "Restart Gyre", update::State::Found(_) => "Get it", _ => "Got it" };
            let bw = p.wide(main, 14.0, 620.0) + 48.0;
            if ui.button(&p, 1, area(w - x - bw, h - 60.0, bw, 42.0), main, 1.0, ink, paper) {
                match state { update::State::Ready(..) => app::send(Event::Restart(false)), update::State::Found(_) => update::take(), _ => done = true }
            }
            let bw = p.wide("All versions", 14.0, 620.0) + 40.0;
            if ui.button(&p, 5, area(x, h - 60.0, bw, 42.0), "All versions", 0.0, ink, paper) { shell::open(update::PAGE.trim_end_matches("/latest")); }
        }
        self.win.end(gpu)?;
        self.win.lively = !self.wheel.still || matches!(state, update::State::Restarting) || self.pictures.busy() || update::fetched() == update::Fetch::Busy;
        if done { app::send(Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}
