//! The pages of the big window next to the one for skins.

pub mod arrange;
pub mod modules;
pub mod settings;
pub mod welcome;
pub mod workshop;

use crate::app::{send, Event};
use crate::shell;
use crate::text::FALLBACK;
use crate::ui::*;
use gyre_tools::prefs::{self, How, Opt};

/// What a page draws on, and how it looks now.
pub struct Sheet<'a, 'b> {
    pub p: &'a Pen<'b>,
    pub ui: &'a mut Ui,
    pub font: &'a str,
    pub ink: Rgb,
    pub paper: Rgb,
}

impl Sheet<'_, '_> {
    pub fn title(&mut self, t: &str, x: f32, y: f32, w: f32, size: f32) -> f32 {
        self.p.say(t, self.font, size, 600.0, x, y, w, true, self.ink, 1.0).1
    }
    pub fn body(&mut self, t: &str, x: f32, y: f32, w: f32) -> f32 {
        self.ui.body(self.p, t, x, y, w, self.ink)
    }
    pub fn button(&mut self, id: u32, a: Area, label: &str, solid: f32) -> bool {
        self.ui.button(self.p, id, a, label, solid, self.ink, self.paper)
    }
    pub fn wide(&self, label: &str) -> f32 {
        self.p.wide(label, 13.5, 600.0) + 34.0
    }

    /// A name, a line about it, and a switch. Gives the height, and whether it was pressed.
    pub fn switch(&mut self, id: u32, (x, y, w): (f32, f32, f32), name: &str, says: &str, on: bool) -> (f32, bool) {
        let h = self.words((x, y, w - 74.0), name, says).max(34.0);
        (h + 22.0, self.ui.switch(self.p, id, area(x, y - 2.0, w, h + 6.0), on, self.ink, self.paper))
    }

    fn words(&mut self, (x, y, w): (f32, f32, f32), name: &str, says: &str) -> f32 {
        let mut h = self.p.say(name, FALLBACK, 15.0, 600.0, x, y, w, false, self.ink, 1.0).1;
        if !says.is_empty() {
            h += 3.0 + self.p.say(says, FALLBACK, 13.5, 400.0, x, y + h + 3.0, w, true, self.ink, 0.84).1;
        }
        h
    }

    /// One setting out of the table. What is changed is kept at once. Gives the height.
    pub fn opt(&mut self, id: u32, (x, y, w): (f32, f32, f32), o: &'static Opt) -> f32 {
        let now = prefs::get(o.key);
        let keep = |v: &str, done: bool| {
            prefs::set(o.key, v);
            if done { send(Event::Changed); }
        };
        if let How::Switch = o.how {
            let on = now == "yes";
            let (h, hit) = self.switch(id, (x, y, w), o.name, o.says, on);
            if hit { keep(if on { "no" } else { "yes" }, true); }
            return h;
        }
        // the control stands on the right when there is room for it
        let side = w > 620.0;
        let cw = if side { (w * 0.46).min(380.0) } else { w };
        let tall = self.words((x, y, if side { w - cw - 36.0 } else { w }), o.name, o.says);
        let (cx, cy) = if side { (x + w - cw, y) } else { (x, y + tall + 8.0) };
        let h = match &o.how {
            How::Pick(of) => {
                // CUDA means nothing to other cards
                let of: Vec<_> = of.iter().filter(|v| v.0 != "cuda" || gyre_tools::win::nvidia()).collect();
                let names: Vec<&str> = of.iter().map(|v| v.1).collect();
                let (h, i) = self.ui.choice(self.p, id, (cx, cy, cw), &names, of.iter().position(|v| v.0 == now).unwrap_or(0), self.ink, self.paper);
                if let Some(i) = i { keep(of[i].0, true); }
                h
            }
            How::Slide { min, max, step, unit } => {
                let v = now.parse::<f32>().unwrap_or(*min);
                let shown = if step.fract() == 0.0 { format!("{v:.0}") } else { format!("{v:.1}") };
                let shown = match *unit { "" => shown, "x" => format!("{shown}x"), u => format!("{shown} {u}") };
                self.p.say(&shown, FALLBACK, 13.5, 600.0, cx + cw - 58.0, cy + 8.0, 62.0, false, self.ink, 0.92);
                if let Some((n, done)) = self.ui.slider(self.p, id, area(cx, cy + 5.0, cw - 74.0, 26.0), v, *min, *max, *step, self.ink) {
                    keep(&if step.fract() == 0.0 { format!("{n:.0}") } else { format!("{n:.1}") }, done);
                }
                36.0
            }
            How::Folder => {
                let bw = self.wide("Choose");
                self.p.fill(area(cx, cy, cw - bw - 8.0, 36.0), 18.0, self.ink, 0.08);
                let has = !now.is_empty();
                self.p.say(if has { &now } else { "Not chosen" }, FALLBACK, 13.5, 500.0, cx + 16.0, cy + 8.5, cw - bw - if has { 68.0 } else { 36.0 }, false, self.ink, if has { 1.0 } else { 0.78 });
                if has {
                    let c = area(cx + cw - bw - 42.0, cy, 34.0, 36.0);
                    self.p.cross(c.x + 17.0, c.y + 18.0, 4.5, self.ink, 0.9);
                    if self.ui.touch(id + 1, c).2 { keep("", true); }
                }
                if self.button(id + 4, area(cx + cw - bw, cy, bw, 36.0), "Choose", 0.0) {
                    if let Ok(Some(d)) = shell::pick_folder("Choose") { keep(&d.display().to_string(), true); }
                }
                36.0
            }
            How::Switch => 0.0,
        };
        if side { tall.max(h) + 24.0 } else { tall + 8.0 + h + 24.0 }
    }

    /// Several settings under each other. Gives where they end.
    pub fn opts(&mut self, id: u32, (x, y, w): (f32, f32, f32), of: &'static [Opt]) -> f32 {
        let mut y = y;
        for (i, o) in of.iter().enumerate() {
            if o.key == "save.folder" && prefs::get("save.where") != "folder" { continue; }
            y += self.opt(id + i as u32 * 60, (x, y, w), o);
        }
        y
    }
}
