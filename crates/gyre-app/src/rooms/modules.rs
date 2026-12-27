//! Programs and models Gyre can fetch: what they do, how large they are, and their settings.

use super::Sheet;
use crate::app::{send, Event};
use crate::jobs::{self, Job};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::shell;
use gyre_tools::frames;
use gyre_tools::helper::{self, Helper, Model};
use gyre_tools::prefs;
use std::sync::Arc;
use std::time::{Duration, Instant};

const LIST: f32 = 300.0;
const ROW: f32 = 58.0;

pub struct Modules {
    at: usize,
    list: Scroll,
    page: Scroll,
    note: Option<String>,
    /// What is there. Looking it up on the disk 120 times a second would be a waste.
    here: Vec<(Helper, State)>,
    own: Vec<String>,
    looked: Option<Instant>,
}

#[derive(Clone, PartialEq)]
struct State {
    ready: bool,
    fetched: bool,
    models: Vec<bool>,
    left: u32,
}

/// The work that brings this module, while it goes on.
fn coming(h: Helper, m: Option<&Model>) -> Option<Arc<Job>> {
    jobs::coming(&m.map_or(h.id().to_string(), |m| format!("{}/{}", h.id(), m.id)))
}

/// How far a download is, as a bar with a cross.
fn progress(s: &mut Sheet, id: u32, a: Area, job: &Job) {
    let f = job.look(|s| s.fraction);
    let t = s.ui.flow(id, f, 60.0, 16.0).clamp(0.0, 1.0);
    s.p.glass(a, 12.0, s.ink, s.paper, 1.0);
    s.p.veil_across(area(a.x, a.y, a.w * t, a.h));
    s.ui.marker(s.p, a, 12.0, 1.0);
    s.p.lift();
    s.p.say(&format!("{:.0}%", f * 100.0), FALLBACK, 13.5, 600.0, a.x + 16.0, a.y + a.h / 2.0 - 9.5, 60.0, false, s.ink, 1.0);
    let c = area(a.x + a.w - a.h - 2.0, a.y, a.h, a.h);
    let g = s.ui.flow(id + 1, c.has(s.ui.input.at) as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
    s.p.cross(c.x + c.w / 2.0, c.y + c.h / 2.0, 4.5, s.ink, 0.8 + 0.2 * g);
    if s.ui.sign(id + 2, c, "Stop").2 {
        job.cancel.cancel();
    }
}

impl Modules {
    pub fn new() -> Modules {
        Modules { at: 0, list: Scroll::default(), page: Scroll::default(), note: None, here: vec![], own: vec![], looked: None }
    }
    pub fn show(&mut self, h: Helper) {
        self.look();
        self.at = self.here.iter().position(|x| x.0 == h).unwrap_or(0);
        self.page = Scroll::default();
    }

    fn look(&mut self) {
        if self.looked.is_some_and(|t| t.elapsed() < Duration::from_millis(700)) {
            return;
        }
        self.looked = Some(Instant::now());
        self.here = Helper::offered().into_iter().map(|h| (h, State { ready: helper::is_ready(h), fetched: helper::fetched(h), models: h.info().models.iter().map(|m| helper::has_model(h, m)).collect(), left: h.left() })).collect();
        self.own = frames::own_models();
    }

    pub fn paint(&mut self, s: &mut Sheet, a: Area) {
        self.look();
        let ink = s.ink;
        // ----- the list -----
        let view = area(a.x - 10.0, a.y, LIST + 10.0, a.h);
        let off = s.ui.scroll(s.p, view, &mut self.list);
        let top = a.y + 6.0 - off;
        let my = s.ui.flow(200_000, self.at as f32 * ROW, 330.0, 30.0);
        s.ui.beam(s.p, area(a.x - 4.0, top + my, LIST, ROW - 6.0), 14.0, ink);
        let mut go = None;
        for (i, (h, state)) in self.here.iter().enumerate() {
            let r = area(a.x - 4.0, top + i as f32 * ROW, LIST, ROW - 6.0);
            if s.ui.touch(200_010 + i as u32, r).2 && i != self.at { go = Some(i); }
            s.ui.one_of(200_010, i == self.at, false);
            s.p.say(h.title(), FALLBACK, 14.5, 600.0, r.x + 16.0, r.y + 7.0, LIST - 60.0, false, ink, 1.0);
            let job = coming(*h, None);
            let word = match &job {
                Some(j) => format!("{:.0}%", j.look(|s| s.fraction) * 100.0),
                None if state.ready && !state.fetched => "Already on this PC".into(),
                None if state.ready => "Installed".into(),
                None => format!("{} MB", state.left),
            };
            s.p.say(&word, FALLBACK, 13.0, 400.0, r.x + 16.0, r.y + 28.0, LIST - 60.0, false, ink, 0.84);
            let t = s.ui.flow(200_100 + i as u32, state.ready as i32 as f32, 240.0, 28.0).clamp(0.0, 1.0);
            let (cx, cy) = (r.x + LIST - 26.0, r.y + r.h / 2.0);
            if t > 0.01 {
                // a tick that says it is there
                s.p.line((cx - 5.0, cy + 0.5), (cx - 1.5, cy + 4.0), 2.0, ink, t);
                s.p.line((cx - 1.5, cy + 4.0), (cx + 5.5, cy - 4.0), 2.0, ink, t);
            }
        }
        self.list.tall = self.here.len() as f32 * ROW + 12.0;
        s.ui.end_scroll(s.p);
        if let Some(i) = go {
            self.at = i;
            self.page = Scroll::default();
            self.note = None;
        }

        // ----- one of them -----
        let Some((h, state)) = self.here.get(self.at.min(self.here.len().saturating_sub(1))).cloned() else { return };
        let i = h.info();
        let (x, w) = (a.x + LIST + 44.0, (a.w - LIST - 44.0).min(860.0));
        let view = area(x - 14.0, a.y, w + 28.0, a.h);
        let off = s.ui.scroll(s.p, view, &mut self.page);
        let base = 210_000 + self.at as u32 * 4_000;
        let mut y = a.y + 4.0 - off;
        let start = y;
        y += s.title(h.title(), x, y, w, 32.0) + 4.0;
        y += s.body(i.does, x, y, w) + 16.0;
        let mut look = false;
        let main = area(x, y, 210.0, 42.0);
        if let Some(j) = coming(h, None) {
            progress(s, base, main, &j);
        } else if !state.ready {
            if s.button(base + 10, main, &format!("Install, {} MB", state.left), 1.0) {
                self.note = None;
                jobs::fetch(h, None);
                look = true;
            }
        } else if state.fetched {
            if s.button(base + 11, main, "Remove", 0.0) {
                if let Err(e) = helper::remove(h) { self.note = Some(jobs::plain(&e)); }
                look = true;
            }
        } else {
            s.p.glass(main, 12.0, ink, s.paper, 1.0);
            s.p.mid("Already on this PC", 13.5, 600.0, main.x + main.w / 2.0, main.y + main.h / 2.0, ink, 0.86);
        }
        let bw = s.wide("Website");
        if s.button(base + 12, area(x + 218.0, y, bw, 42.0), "Website", 0.0) { shell::open(i.home); }
        s.p.say(&format!("{}, {} licence", i.name, i.licence), FALLBACK, 13.5, 400.0, x + 236.0 + bw, y + 11.0, w - 240.0 - bw, false, ink, 0.84);
        y += 56.0;
        if let Some(t) = &self.note { y += s.p.say(t, FALLBACK, 13.5, 500.0, x, y, w, true, ink, 1.0).1 + 12.0; }
        if h.cuda() && !state.ready {
            y += s.body("For NVIDIA cards. Your card does the work, which is many times faster. Everything works without it too.", x, y, w) + 14.0;
        }

        // ----- what it has learned -----
        if !i.models.is_empty() {
            y += 8.0;
            y += s.title("Models", x, y, w, 21.0) + 8.0;
            let now = prefs::get(&h.key());
            let used = i.models.iter().position(|m| m.id == now).or(if now.starts_with("own:") { self.own.iter().position(|o| now[4..] == **o).map(|p| p + i.models.len()) } else { Some(0) }).unwrap_or(0);
            let all = i.models.len() + if h == Helper::Upscale { self.own.len() } else { 0 };
            let my = s.ui.flow(base + 20, used as f32 * 62.0, 330.0, 30.0);
            s.p.fill(area(x - 10.0, y + my, w + 20.0, 56.0), 14.0, ink, 0.13);
            for n in 0..all {
                let r = area(x - 10.0, y + n as f32 * 62.0, w + 20.0, 56.0);
                let id = base + 100 + n as u32 * 10;
                let mut hit = false;
                if let Some(m) = i.models.get(n) {
                    let there = state.models.get(n).copied().unwrap_or(false);
                    let bw = 116.0;
                    let b = area(r.x + r.w - bw - 12.0, r.y + 10.0, bw, 36.0);
                    if let Some(j) = coming(h, Some(m)) {
                        progress(s, id, b, &j);
                    } else if !there {
                        if s.button(id + 3, b, &format!("Get, {} MB", m.mb), 0.0) { jobs::fetch_model(h, m); look = true; }
                    } else if state.fetched && s.button(id + 4, b, "Remove", 0.0) {
                        if let Err(e) = helper::remove_model(h, m) { self.note = Some(e.to_string()); }
                        look = true;
                    }
                    s.p.say(m.name, FALLBACK, 14.5, 600.0, r.x + 16.0, r.y + 7.0, r.w - bw - 60.0, false, ink, 1.0);
                    s.p.say(m.says, FALLBACK, 13.5, 400.0, r.x + 16.0, r.y + 28.0, r.w - bw - 50.0, false, ink, 0.84);
                    if s.ui.touch(id + 5, area(r.x, r.y, r.w - bw - 20.0, r.h)).2 {
                        prefs::set(&h.key(), m.id);
                        hit = true;
                    }
                    s.ui.one_of(base + 105, n == used, false);
                } else if let Some(o) = self.own.get(n - i.models.len()) {
                    s.p.say(o, FALLBACK, 14.5, 600.0, r.x + 16.0, r.y + 7.0, r.w - 40.0, false, ink, 1.0);
                    s.p.say("From your own folder", FALLBACK, 13.5, 400.0, r.x + 16.0, r.y + 28.0, r.w - 40.0, false, ink, 0.84);
                    if s.ui.touch(id + 5, r).2 {
                        prefs::set(&h.key(), &format!("own:{o}"));
                        hit = true;
                    }
                    s.ui.one_of(base + 105, n == used, false);
                }
                if hit { send(Event::Changed); }
            }
            y += all as f32 * 62.0 + 4.0;
            y += s.p.say("The marked one is in use.", FALLBACK, 13.5, 400.0, x, y, w, false, ink, 0.80).1 + 16.0;
        }
        if h == Helper::Upscale && prefs::get("upscale.folder").is_empty() {
            if let Some(d) = frames::upscayl_models() {
                y += s.body("Upscayl is on this PC. Its models can be used here as well.", x, y, w - 200.0) + 8.0;
                let bw = s.wide("Use the models of Upscayl");
                if s.button(base + 30, area(x, y, bw, 36.0), "Use the models of Upscayl", 0.0) {
                    prefs::set("upscale.folder", &d.display().to_string());
                    send(Event::Changed);
                    look = true;
                }
                y += 54.0;
            }
        }
        if !i.opts.is_empty() {
            y += 8.0;
            y += s.title("Settings", x, y, w, 21.0) + 14.0;
            y = s.opts(base + 1000, (x, y, w), i.opts);
        }
        if state.fetched && s.button(base + 31, area(x, y, s.wide("Open its folder"), 36.0), "Open its folder", 0.0) {
            shell::open(&helper::folder(h).display().to_string());
        }
        self.page.tall = y + 50.0 - start;
        s.ui.end_scroll(s.p);
        if look { self.looked = None; }
    }
}
