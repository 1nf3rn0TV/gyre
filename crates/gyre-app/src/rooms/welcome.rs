//! The first minutes with Gyre: how it opens, a look, modules, and a few switches.

use super::Sheet;
use crate::app::{send, Event};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::words::tr;
use crate::{jobs, options, shell};
use gyre_tools::helper::{self, Helper};
use std::collections::HashSet;

pub struct Welcome {
    pub step: usize,
    picked: HashSet<&'static str>,
    scroll: Scroll,
    in_menu: bool,
    at_start: bool,
}

pub enum Act {
    None,
    /// Everything is chosen.
    Done,
}

const STEPS: usize = 4;

impl Welcome {
    /// `chosen` comes from the setup, which asked for the modules already.
    pub fn new() -> Welcome {
        let picked = Helper::offered().into_iter().filter(|h| h.usual() && !helper::is_ready(*h)).map(Helper::id).collect();
        Welcome { step: 0, picked, scroll: Scroll::default(), in_menu: shell::in_menu(), at_start: shell::at_start() }
    }

    pub fn paint(&mut self, s: &mut Sheet, a: Area) -> Act {
        let mut act = Act::None;
        let (x, w) = (a.x, a.w);
        let foot = a.y + a.h - 48.0;
        let mut y = a.y;
        let mut next = "Next".to_string();
        match self.step {
            0 => {
                y += s.title("Welcome to Gyre", x - 2.0, y, w, 38.0) + 10.0;
                y += s.body("Drag any file. Keep holding the mouse button and press a key: a wheel opens around the pointer. Drop the file on what you want.", x, y, w) + 22.0;
                for (key, what) in [("Shift", "Convert to another format"), ("Ctrl", "Tools for this kind of file"), ("Alt", "Copy, move, zip, send and more"), ("Scroll", "Go to the next wheel"), ("Esc", "Close it")] {
                    let kw = 74.0;
                    s.p.fill(area(x, y, kw, 32.0), 10.0, s.ink, 0.14);
                    s.p.mid(key, 13.5, 600.0, x + kw / 2.0, y + 16.0, s.ink, 1.0);
                    s.p.say(what, FALLBACK, 14.5, 400.0, x + kw + 14.0, y + 6.0, w - kw - 14.0, false, s.ink, 0.92);
                    y += 40.0;
                }
                y += 14.0;
                s.body("A slice with a small arrow has more choices behind it: move on to the outside. Try it on the wheel here.", x, y, w);
            }
            1 => {
                y += s.title("Pick a look", x - 2.0, y, w, 38.0) + 10.0;
                y += s.body("Click a skin below the wheel. You can change its colours, font and size later, take new ones from the Workshop, or make your own.", x, y, w) + 20.0;
                let all = options::GENERAL;
                if let Some(o) = all.iter().find(|o| o.key == "app.language") { s.opt(450_100, (x, y, w), o); }
            }
            2 => {
                y += s.title("Choose what to add", x - 2.0, y, w, 38.0) + 10.0;
                y += s.body("Gyre is small. Larger tools are fetched only when you want them. Each has its own settings, and you can add or remove them at any time.", x, y, w) + 14.0;
                let view = area(x - 14.0, y, w + 28.0, foot - y - 14.0);
                let off = s.ui.scroll(s.p, view, &mut self.scroll);
                let mut ry = y + 4.0 - off;
                let all = Helper::offered();
                for (i, h) in all.iter().enumerate() {
                    let ready = helper::is_ready(*h);
                    let on = ready || self.picked.contains(h.id());
                    let says = s.p.text.line(&tr(h.info().does), FALLBACK, 13.0 * s.p.s, 400.0, (w - 58.0) * s.p.s, true).map_or(18.0, |l| l.h / s.p.s);
                    let r = area(x - 6.0, ry, w + 12.0, 42.0 + says);
                    let id = 451_000 + i as u32 * 10;
                    let (over, _, click) = s.ui.touch(id, r);
                    let g = s.ui.flow(id + 1, over as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
                    let t = s.ui.flow(id + 2, on as i32 as f32, 320.0, 28.0).clamp(0.0, 1.0);
                    s.p.fill(r, 14.0, s.ink, 0.05 + 0.05 * g + 0.05 * t);
                    // a drawn box with a drawn tick
                    let b = area(r.x + 14.0, r.y + r.h / 2.0 - 11.0, 22.0, 22.0);
                    s.p.ring(b, 7.0, 1.8, s.ink, 0.6 + 0.4 * t);
                    s.p.fill(b, 7.0, s.ink, t);
                    let (cx, cy) = b.mid();
                    let mid = (cx - 1.2, cy + 3.8);
                    let (p1, p2) = ((t * 2.0).min(1.0), (t * 2.0 - 1.0).max(0.0));
                    s.p.line((cx - 5.0, cy), (cx - 5.0 + (mid.0 - cx + 5.0) * p1, cy + (mid.1 - cy) * p1), 2.0, s.paper, p1);
                    if p2 > 0.0 { s.p.line(mid, (mid.0 + 6.4 * p2, mid.1 - 7.6 * p2), 2.0, s.paper, 1.0); }
                    s.p.say(h.title(), FALLBACK, 14.5, 600.0, r.x + 50.0, r.y + 8.0, w - 130.0, false, s.ink, 1.0);
                    s.p.say(h.info().does, FALLBACK, 13.0, 400.0, r.x + 50.0, r.y + 30.0, w - 58.0, true, s.ink, 0.84);
                    let size = if ready { "Installed".to_string() } else { format!("{} MB", h.left()) };
                    let sw = s.p.wide(&size, 13.0, 500.0);
                    s.p.say(&size, FALLBACK, 13.0, 500.0, r.x + r.w - sw - 14.0, r.y + 9.0, sw + 4.0, false, s.ink, 0.9);
                    if click && !ready && !self.picked.remove(h.id()) { self.picked.insert(h.id()); }
                    ry += r.h + 6.0;
                }
                self.scroll.tall = ry - (y + 4.0 - off) + 10.0;
                s.ui.end_scroll(s.p);
                let mb = self.size();
                if mb > 0 { next = format!("Get {} MB", mb); }
            }
            _ => {
                y += s.title("Last things", x - 2.0, y, w, 38.0) + 18.0;
                let (h, hit) = s.switch(452_000, (x, y, w), "Start with Windows", "Gyre waits in the tray until you need it", self.at_start);
                if hit { let _ = shell::set_at_start(!self.at_start); self.at_start = shell::at_start(); }
                y += h;
                let (h, hit) = s.switch(452_010, (x, y, w), "Right click menu", "Adds Open in Gyre when you right click a file", self.in_menu);
                if hit { let _ = shell::set_menu(!self.in_menu); self.in_menu = shell::in_menu(); }
                y += h;
                for (i, o) in options::GENERAL.iter().chain(options::OPENING).filter(|o| matches!(o.key, "app.updates" | "app.sounds" | "wheel.shake")).enumerate() {
                    y += s.opt(452_100 + i as u32 * 60, (x, y, w), o);
                }
                next = "Start".into();
            }
        }
        // dots, back and next
        let nw = s.wide(&next).max(130.0);
        if s.button(453_000, area(x + w - nw, foot, nw, 46.0), &next, 1.0) {
            if self.step == 2 { self.fetch(); }
            if self.step + 1 == STEPS { act = Act::Done } else { self.step += 1; self.scroll = Scroll::default(); }
        }
        if self.step > 0 && s.button(453_010, area(x, foot, s.wide("Back"), 46.0), "Back", 0.0) { self.step -= 1; }
        let bx = x + w - nw - 24.0 - STEPS as f32 * 16.0;
        for i in 0..STEPS { s.p.dot(bx + i as f32 * 16.0, foot + 23.0, 3.0, s.ink, 0.35); }
        let at = s.ui.flow(453_020, self.step as f32 * 16.0, 260.0, 28.0);
        s.p.dot(bx + at, foot + 23.0, 4.5, s.ink, 1.0);
        act
    }

    fn size(&self) -> u32 {
        let v: Vec<Helper> = Helper::offered().into_iter().filter(|h| self.picked.contains(h.id())).collect();
        helper::together(&v)
    }
    fn fetch(&mut self) {
        for h in Helper::offered().into_iter().filter(|h| self.picked.contains(h.id()) && !helper::is_ready(*h)) {
            send(Event::Watch(jobs::fetch(h, None)));
        }
        self.picked.clear();
    }
}
