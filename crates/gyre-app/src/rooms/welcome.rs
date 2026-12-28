//! The first minutes with Gyre: how it opens, a look, modules, and a few switches.

use super::Sheet;
use crate::app::{send, Event};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::words::tr;
use crate::setup::Plan;
use crate::{jobs, options, shell, speak};
use gyre_tools::helper::{self, Helper};
use std::collections::HashSet;

pub struct Welcome {
    pub step: usize,
    picked: HashSet<&'static str>,
    scroll: Scroll,
    in_menu: bool,
    at_start: bool,
    /// The module whose settings are unfolded, and how tall they are.
    open: Option<usize>,
    tall: f32,
    /// This is the setup: nothing is on this PC yet.
    plan: Option<Plan>,
    pub failed: Option<String>,
}

pub enum Act {
    None,
    /// Everything is chosen.
    Done,
    /// The setup can go ahead.
    Install(Plan),
}

const STEPS: usize = 4;

impl Welcome {
    /// The setup asks the same things, and where to put Gyre.
    pub fn setup() -> Welcome {
        Welcome { plan: Some(Plan::new()), ..Welcome::new() }
    }
    pub fn new() -> Welcome {
        let picked = Helper::offered().into_iter().filter(|h| h.usual() && !helper::is_ready(*h)).map(Helper::id).collect();
        Welcome { step: 0, picked, scroll: Scroll::default(), in_menu: shell::in_menu(), at_start: shell::at_start(), open: None, tall: 0.0, plan: None, failed: None }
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
                let mut ry = y + 4.0 - off;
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
                    // a drawn box with a drawn tick
                    let b = area(r.x + 14.0, r.y + r.h / 2.0 - 11.0, 22.0, 22.0);
                    s.p.ring(b, 7.0, 1.8, s.ink, 0.6 * (1.0 - t));
                    s.ui.marker(s.p, b, 7.0, t);
                    let (cx, cy) = b.mid();
                    let mid = (cx - 1.2, cy + 3.8);
                    let (p1, p2) = ((t * 2.0).min(1.0), (t * 2.0 - 1.0).max(0.0));
                    s.p.line((cx - 5.0, cy), (cx - 5.0 + (mid.0 - cx + 5.0) * p1, cy + (mid.1 - cy) * p1), 2.0, s.ui.tone.text, p1);
                    if p2 > 0.0 { s.p.line(mid, (mid.0 + 6.4 * p2, mid.1 - 7.6 * p2), 2.0, s.ui.tone.text, 1.0); }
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
                self.scroll.tall = ry - (y + 4.0 - off) + 10.0;
                s.ui.end_scroll(s.p);
                let mb = self.size();
                // the setup fetches them once Gyre is on this PC
                if mb > 0 && self.plan.is_none() { next = format!("Get {} MB", mb); }
                else if mb > 0 { next = format!("Next, {} MB", mb); }
            }
            _ => {
                y += s.title("Last things", x - 2.0, y, w, 38.0) + 18.0;
                let mut look = area(x - 14.0, y, w + 28.0, foot - y - 14.0);
                if self.failed.is_some() { look.h -= 50.0; }
                let off = s.ui.scroll(s.p, look, &mut self.scroll);
                let top = y - off;
                y = top;
                if let Some(p) = &mut self.plan {
                    if crate::setup::fleeting() {
                        y += s.body("This copy was opened from inside a zip and is soon gone. Here Gyre gets a place of its own.", x, y, w) + 16.0;
                    }
                    y += s.p.say("Folder", FALLBACK, 15.0, 600.0, x, y, w, false, s.ink, 1.0).1 + 8.0;
                    let bw = s.wide("Choose");
                    s.p.glass(area(x, y, w - bw - 8.0, 40.0), 12.0, s.ink, s.paper, 1.0);
                    s.p.say(&p.to.display().to_string(), FALLBACK, 13.5, 500.0, x + 18.0, y + 10.5, w - bw - 44.0, false, s.ink, 1.0);
                    if s.button(452_200, area(x + w - bw, y, bw, 40.0), "Choose", 0.0) {
                        if let Ok(Some(d)) = shell::pick_folder("Choose") {
                            // a folder of its own, so that nothing else is in it when it goes
                            p.to = if d.ends_with("Gyre") { d } else { d.join("Gyre") };
                        }
                    }
                    y += 60.0;
                    let (h, hit) = s.switch(452_210, (x, y, w), "Icon on the desktop", "Gyre is always in the Start menu", p.desktop);
                    if hit { p.desktop = !p.desktop; }
                    y += h;
                    let (h, hit) = s.switch(452_220, (x, y, w), "In every console", "Type gyre in a terminal, in any folder", p.typed);
                    if hit { p.typed = !p.typed; }
                    y += h;
                }
                let (start, menu) = self.plan.as_ref().map_or((self.at_start, self.in_menu), |p| (p.at_start, p.in_menu));
                let (h, hit) = s.switch(452_000, (x, y, w), "Start with Windows", "Gyre waits in the tray until you need it", start);
                if hit {
                    match &mut self.plan {
                        Some(p) => p.at_start = !start,
                        None => { let _ = shell::set_at_start(!start); self.at_start = shell::at_start(); }
                    }
                }
                y += h;
                let (h, hit) = s.switch(452_010, (x, y, w), "Right click menu", if crate::package::is() { "Open in Gyre, when you right click a file or folder" } else { "Convert, Tools and Actions when you right click a file" }, menu);
                if hit {
                    match &mut self.plan {
                        Some(p) => p.in_menu = !menu,
                        None => { let _ = shell::set_menu(!menu); self.in_menu = shell::in_menu(); }
                    }
                }
                y += h;
                for (i, o) in options::GENERAL.iter().chain(options::OPENING).filter(|o| matches!(o.key, "app.updates" | "app.sounds" | "wheel.shake") && options::shown(o.key)).enumerate() {
                    y += s.opt(452_400 + i as u32 * 60, (x, y, w), o);
                }
                self.scroll.tall = y - top + 10.0;
                s.ui.end_scroll(s.p);
                if let Some(e) = &self.failed {
                    s.p.say(e, FALLBACK, 13.5, 600.0, x, foot - 50.0, w, true, s.ink, 1.0);
                }
                next = if self.plan.is_some() { if crate::setup::installed().is_some() { "Update Gyre" } else { "Install" } } else { "Start" }.into();
            }
        }
        // dots, back and next
        let nw = s.wide(&next).max(130.0);
        if s.button(453_000, area(x + w - nw, foot, nw, 46.0), &next, 1.0) {
            if self.step == 2 && self.plan.is_none() { self.fetch(); }
            if self.step + 1 == STEPS {
                act = match self.plan.clone() {
                    Some(p) => Act::Install(Plan { modules: self.chosen(), ..p }),
                    None => Act::Done,
                }
            } else { self.step += 1; self.scroll = Scroll::default(); }
        }
        if self.step > 0 && s.button(453_010, area(x, foot, s.wide("Back"), 46.0), "Back", 0.0) { self.step -= 1; }
        let bx = x + w - nw - 24.0 - STEPS as f32 * 16.0;
        for i in 0..STEPS { s.p.dot(bx + i as f32 * 16.0, foot + 23.0, 3.0, s.ink, 0.35); }
        let at = s.ui.flow(453_020, self.step as f32 * 16.0, 260.0, 28.0);
        s.p.dot(bx + at, foot + 23.0, 4.5, s.ink, 1.0);
        act
    }

    fn chosen(&self) -> Vec<Helper> {
        Helper::offered().into_iter().filter(|h| self.picked.contains(h.id()) && !helper::is_ready(*h)).collect()
    }
    fn size(&self) -> u32 {
        helper::together(&self.chosen())
    }
    fn fetch(&mut self) {
        for h in self.chosen() {
            send(Event::Watch(jobs::fetch(h, None)));
        }
        self.picked.clear();
    }
}
