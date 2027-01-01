//! The pages of the big window next to the one for skins.

pub mod agents;
pub mod arrange;
pub mod devices;
pub mod downloads;
pub mod modules;
pub mod settings;
pub mod tools;
pub mod welcome;
pub mod workshop;

use crate::app::{send, Event};
use crate::{keys, options, shell};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::words::tr;
use gyre_tools::prefs::{self, How, Opt};

thread_local! {
    /// Lines that are being written.
    static TYPED: std::cell::RefCell<std::collections::HashMap<&'static str, Field>> = std::cell::RefCell::default();
    /// The setting that waits for a key.
    static CATCH: std::cell::RefCell<Option<(&'static str, keys::Catch)>> = const { std::cell::RefCell::new(None) };
}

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
        if gyre_tools::policy::locked(o.key) {
            let shown = match &o.how {
                How::Switch => if now == "yes" { "On" } else { "Off" }.to_string(),
                How::Pick(of) => of.iter().find(|v| v.0 == now).map_or(now.clone(), |v| tr(v.1).into_owned()),
                How::Slide { unit, .. } => format!("{now} {unit}"),
                How::Key(_) => keys::show(keys::read(&now)),
                _ => now.clone(),
            };
            // a switch stands at the far right, its word does too
            let at = if let How::Switch = o.how { x + w - self.p.wide(&shown, 14.0, 600.0) - 18.0 } else if w > 620.0 { x + w - (w * 0.46).min(380.0) } else { x + w * 0.6 };
            self.p.say(&shown, FALLBACK, 14.0, 600.0, at + 16.0, y + 2.0, x + w - at - 16.0, false, self.ink, 0.78);
            return self.words((x, y, at - x - 36.0), o.name, "Set by your company") + 24.0;
        }
        let keep = |v: &str, done: bool| {
            prefs::set(o.key, v);
            if done {
                options::one_each(o.key, v);
                if o.key.starts_with("app.sound") || o.key == "app.loud" { crate::sound::sample(); }
                send(Event::Changed);
            }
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
        let says = if (o.key == "key.hotkey" && options::TAKEN.load(std::sync::atomic::Ordering::Relaxed)) || (o.key == "key.clipboard" && options::CLIP_TAKEN.load(std::sync::atomic::Ordering::Relaxed)) { "Another app has this one already. Choose other keys" } else { o.says };
        let tall = self.words((x, y, if side { w - cw - 36.0 } else { w }), o.name, says);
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
                self.p.glass(area(cx, cy, cw - bw - 8.0, 36.0), 11.0, self.ink, self.paper, 1.0);
                let has = !now.is_empty();
                self.p.say(if has { &now } else { "Not chosen" }, FALLBACK, 13.5, 500.0, cx + 16.0, cy + 8.5, cw - bw - if has { 68.0 } else { 36.0 }, false, self.ink, if has { 1.0 } else { 0.78 });
                if has {
                    let c = area(cx + cw - bw - 42.0, cy, 34.0, 36.0);
                    self.p.cross(c.x + 17.0, c.y + 18.0, 4.5, self.ink, 0.9);
                    if self.ui.off(id + 1, c, "Remove", &now) { keep("", true); }
                }
                if self.button(id + 4, area(cx + cw - bw, cy, bw, 36.0), "Choose", 0.0) {
                    if let Ok(Some(d)) = shell::pick_folder("Choose") { keep(&d.display().to_string(), true); }
                }
                36.0
            }
            How::Text(hint) => {
                let me = id + 1;
                let mut f = TYPED.with(|t| t.borrow_mut().remove(o.key)).unwrap_or_default();
                if self.ui.focus != Some(me) && f.text != now { f = Field::new(&now); }
                let had = self.ui.focus == Some(me);
                if self.ui.field(self.p, me, area(cx, cy, cw, 42.0), &mut f, hint, 14.5, self.ink, self.paper) { prefs::set(o.key, f.text.trim()); }
                if had && (self.ui.focus != Some(me) || self.ui.key(windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN)) {
                    self.ui.focus = None;
                    keep(f.text.trim(), true);
                }
                TYPED.with(|t| t.borrow_mut().insert(o.key, f));
                42.0
            }
            How::Key(anywhere) => {
                let mine = CATCH.with(|c| c.borrow().as_ref().is_some_and(|c| c.0 == o.key));
                let has = now != "none" && !mine;
                let a = area(cx, cy, cw - if has { 42.0 } else { 0.0 }, 38.0);
                let (over, held, click) = self.ui.touch(id, a);
                // every key is meant for the setting while it waits for one
                self.ui.raw |= mine || click;
                let g = self.ui.flow(id + 1, over as i32 as f32, 260.0, 30.0);
                let on = self.ui.flow(id + 2, mine as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
                let k = self.ui.flow(id + 3, held as i32 as f32, 700.0, 30.0) * 1.5;
                self.p.fill(area(a.x + k, a.y + k / 2.0, a.w - k * 2.0, a.h - k), 19.0, self.ink, 0.10 + 0.06 * g + 0.84 * on);
                let words = if mine { if *anywhere { "Press the keys" } else { "Press a key" }.to_string() } else { keys::show(keys::read(&now)) };
                self.ui.named(&format!("{}, {}", tr(o.name), tr(&words)));
                self.p.mid(&words, 14.0, 600.0, a.x + a.w / 2.0, a.y + a.h / 2.0, mix(self.ink, self.paper, on), if has || mine { 1.0 } else { 0.84 });
                if mine {
                    let pressed = self.ui.all_keys();
                    let got = CATCH.with(|c| c.borrow_mut().as_mut().and_then(|c| c.1.look(&pressed, keys::held(), *anywhere)));
                    let end = match got {
                        Some(k) if k == keys::read("key27") => true,
                        Some(k) => { keep(&keys::write(k), true); true }
                        // a click anywhere else means never mind
                        None => pressed.contains(&27) || (self.ui.input.hit && !over),
                    };
                    if end { CATCH.with(|c| *c.borrow_mut() = None); }
                } else if click {
                    CATCH.with(|c| *c.borrow_mut() = Some((o.key, keys::Catch::default())));
                }
                if has {
                    let c = area(a.x + a.w + 6.0, cy, 36.0, 38.0);
                    let over = self.ui.touch(id + 4, c);
                    self.ui.about("Remove", &keys::show(keys::read(&now)));
                    self.p.cross(c.x + 18.0, c.y + 19.0, 4.5, self.ink, if over.0 { 1.0 } else { 0.8 });
                    if over.2 { keep("none", true); }
                }
                38.0
            }
            How::Switch => 0.0,
        };
        if side { tall.max(h) + 24.0 } else { tall + 8.0 + h + 24.0 }
    }

    /// Several settings under each other. Gives where they end.
    pub fn opts(&mut self, id: u32, (x, y, w): (f32, f32, f32), of: &'static [Opt]) -> f32 {
        let mut y = y;
        for (i, o) in of.iter().enumerate() {
            if !options::shown(o.key) { continue; }
            y += self.opt(id + i as u32 * 60, (x, y, w), o);
        }
        y
    }
}
