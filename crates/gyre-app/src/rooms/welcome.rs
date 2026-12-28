//! The first minutes with Gyre: how it opens, a look, modules, and a few switches.

use super::Sheet;
use crate::app::{send, Event};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::words::tr;
use crate::{jobs, options, shell, speak};
use gyre_tools::helper::{self, Helper};
use std::collections::HashSet;

pub struct Welcome {
    pub step: usize,
    /// How many there are. After the setup only the first ones, because it asked the rest.
    steps: usize,
    picks: Picks,
    scroll: Scroll,
    in_menu: bool,
    at_start: bool,
}

pub enum Act {
    None,
    /// Everything is chosen.
    Done,
}

/// The list of modules to tick, with the settings of each.
pub struct Picks {
    picked: HashSet<&'static str>,
    /// The module whose settings are unfolded, and how tall they are.
    open: Option<usize>,
    tall: f32,
}

impl Picks {
    pub fn new() -> Picks {
        Picks { picked: Helper::offered().into_iter().filter(|h| h.usual() && !helper::is_ready(*h)).map(Helper::id).collect(), open: None, tall: 0.0 }
    }
    pub fn chosen(&self) -> Vec<Helper> {
        Helper::offered().into_iter().filter(|h| self.picked.contains(h.id()) && !helper::is_ready(*h)).collect()
    }
    /// What they take together, in MB.
    pub fn size(&self) -> u32 {
        helper::together(&self.chosen())
    }

    /// Gives where it ends.
    pub fn rows(&mut self, s: &mut Sheet, (x, mut ry, w): (f32, f32, f32)) -> f32 {
        let all = Helper::offered();
        for (i, h) in all.iter().enumerate() {
            let ready = helper::is_ready(*h);
            let on = ready || self.picked.contains(h.id());
            let says = s.p.text.line(&tr(h.info().does), FALLBACK, 13.0 * s.p.s, 400.0, (w - 100.0) * s.p.s, true).map_or(18.0, |l| l.h / s.p.s);
            let r = area(x - 6.0, ry, w + 12.0, 42.0 + says);
            let id = 451_000 + i as u32 * 10;
            let more = !h.info().opts.is_empty();
            // the arrow lies on top of the row, so it is asked first
            let fold = area(r.x + r.w - 46.0, r.y + r.h - 40.0, 34.0, 34.0);
            let (fo, _, fc) = if more { s.ui.touch(id + 5, fold) } else { (false, false, false) };
            if more {
                s.ui.is(speak::Kind::Fold(self.open == Some(i)));
                s.ui.about("Settings", &tr(h.title()));
            }
            let (over, _, click) = s.ui.touch(id, r);
            s.ui.is(speak::Kind::Switch(on));
            let click = click && !fo;
            let t2 = s.ui.flow(id + 3, (self.open == Some(i)) as i32 as f32, 220.0, 27.0).clamp(0.0, 1.0);
            let g = s.ui.flow(id + 1, over as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            let t = s.ui.flow(id + 2, on as i32 as f32, 320.0, 28.0).clamp(0.0, 1.0);
            let whole = area(r.x, r.y, r.w, r.h + self.tall * t2);
            s.ui.card(s.p, whole, 14.0, s.ink, s.paper, g);
            s.p.fill(whole, 14.0, s.ink, 0.04 * t);
            s.ui.tick(s.p, area(r.x + 14.0, r.y + r.h / 2.0 - 11.0, 22.0, 22.0), t, s.ink);
            s.p.say(h.title(), FALLBACK, 14.5, 600.0, r.x + 50.0, r.y + 8.0, w - 130.0, false, s.ink, 1.0);
            s.p.say(h.info().does, FALLBACK, 13.0, 400.0, r.x + 50.0, r.y + 30.0, w - 100.0, true, s.ink, 0.84);
            let size = if ready { "Installed".to_string() } else { format!("{} MB", h.left()) };
            let sw = s.p.wide(&size, 13.0, 500.0);
            s.p.say(&size, FALLBACK, 13.0, 500.0, r.x + r.w - sw - 14.0, r.y + 9.0, sw + 4.0, false, s.ink, 0.9);
            if click && !ready && !self.picked.remove(h.id()) { self.picked.insert(h.id()); }
            ry += r.h;
            if more {
                let g = s.ui.flow(id + 4, fo as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
                let (cx, cy) = fold.mid();
                let k = 1.0 - 2.0 * t2;
                s.p.dot(cx, cy, 15.0, s.ink, 0.12 * g);
                s.p.line((cx - 5.0, cy - 2.6 * k), (cx, cy + 2.6 * k), 1.8, s.ink, 0.95);
                s.p.line((cx, cy + 2.6 * k), (cx + 5.0, cy - 2.6 * k), 1.8, s.ink, 0.95);
                if fc { self.open = if self.open == Some(i) { None } else { Some(i) }; }
            }
            if t2 > 0.01 {
                s.p.dim(area(x - 6.0, ry, w + 12.0, self.tall * t2), t2);
                let end = s.opts(456_000 + i as u32 * 400, (x + 14.0, ry + 8.0, w - 40.0), h.info().opts);
                s.p.lift();
                if self.open == Some(i) { self.tall = end - ry; }
                ry += self.tall * t2;
            }
            ry += 6.0;
        }
        ry
    }
}

impl Welcome {
    pub fn new() -> Welcome {
        Welcome { step: 0, steps: 4, picks: Picks::new(), scroll: Scroll::default(), in_menu: shell::in_menu(), at_start: shell::at_start() }
    }
    /// How it opens, and a look.
    pub fn tour() -> Welcome {
        Welcome { steps: 2, ..Welcome::new() }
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
                    s.ui.cap(s.p, area(x, y, kw, 33.0), key, s.ink, s.paper);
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
                y += s.body("Gyre is small. Larger tools are fetched only when you want them. The arrow shows the settings of each. You can add, change or remove them at any time.", x, y, w) + 14.0;
                let view = area(x - 14.0, y, w + 28.0, foot - y - 14.0);
                let off = s.ui.scroll(s.p, view, &mut self.scroll);
                let ry = self.picks.rows(s, (x, y + 4.0 - off, w));
                self.scroll.tall = ry - (y + 4.0 - off) + 10.0;
                s.ui.end_scroll(s.p);
                let mb = self.picks.size();
                if mb > 0 { next = format!("Get {} MB", mb); }
            }
            _ => {
                y += s.title("Last things", x - 2.0, y, w, 38.0) + 18.0;
                let view = area(x - 14.0, y, w + 28.0, foot - y - 14.0);
                let off = s.ui.scroll(s.p, view, &mut self.scroll);
                let top = y - off;
                y = top;
                let (h, hit) = s.switch(452_000, (x, y, w), "Start with Windows", "Gyre waits in the tray until you need it", self.at_start);
                if hit { let _ = shell::set_at_start(!self.at_start); self.at_start = shell::at_start(); }
                y += h;
                let (h, hit) = s.switch(452_010, (x, y, w), "Right click menu", if crate::package::is() { "Open in Gyre, when you right click a file or folder" } else { "Convert, Tools and Actions when you right click a file" }, self.in_menu);
                if hit { let _ = shell::set_menu(!self.in_menu); self.in_menu = shell::in_menu(); }
                y += h;
                y += switches(s, (x, y, w));
                self.scroll.tall = y - top + 10.0;
                s.ui.end_scroll(s.p);
            }
        }
        if self.step + 1 == self.steps { next = "Start".into(); }
        // dots, back and next
        let nw = s.wide(&next).max(130.0);
        if s.button(453_000, area(x + w - nw, foot, nw, 46.0), &next, 1.0) {
            if self.step == 2 { self.fetch(); }
            if self.step + 1 == self.steps { act = Act::Done; } else { self.step += 1; self.scroll = Scroll::default(); }
        }
        if self.step > 0 && s.button(453_010, area(x, foot, s.wide("Back"), 46.0), "Back", 0.0) { self.step -= 1; }
        let bx = x + w - nw - 24.0 - self.steps as f32 * 16.0;
        for i in 0..self.steps { s.p.dot(bx + i as f32 * 16.0, foot + 23.0, 3.0, s.ink, 0.35); }
        let at = s.ui.flow(453_020, self.step as f32 * 16.0, 260.0, 28.0);
        s.p.dot(bx + at, foot + 23.0, 4.5, s.ink, 1.0);
        act
    }

    fn fetch(&mut self) {
        for h in self.picks.chosen() {
            send(Event::Watch(jobs::fetch(h, None)));
        }
        self.picks.picked.clear();
    }
}

/// The settings that are worth a look on the first day. Gives the height.
pub fn switches(s: &mut Sheet, (x, y, w): (f32, f32, f32)) -> f32 {
    let mut end = y;
    for (i, o) in options::GENERAL.iter().chain(options::OPENING).filter(|o| matches!(o.key, "app.updates" | "app.sounds" | "wheel.shake") && options::shown(o.key)).enumerate() {
        end += s.opt(452_400 + i as u32 * 60, (x, end, w), o);
    }
    end - y
}
