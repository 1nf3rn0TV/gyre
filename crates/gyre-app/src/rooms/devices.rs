//! Devices: who is linked, linking with a code, and what goes back and forth.

use super::downloads::{round, way as bar};
use super::Sheet;
use crate::devices::{self as mates, Device, Devices as Engine, Is, Parcel, Way};
use crate::give::{self, What};
use crate::gpu::Gpu;
use crate::pictures::Pictures;
use crate::text::FALLBACK;
use crate::ui::*;
use crate::{app, desk, jobs, shell};
use gyre_devices::{Card, Found, Invite};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const TALL: f32 = 128.0;
const GAP: f32 = 12.0;
const ROW: f32 = 76.0;

/// Typing the code of another device.
#[derive(Default)]
enum Link {
    #[default]
    Nothing,
    Looking(Receiver<Result<Found, String>>),
    /// The other device was found. Is it the right one?
    Found(Box<Found>),
    Linking(Receiver<Result<Card, String>>),
    Linked(String),
    No(String),
}

pub struct Devices {
    name: Field,
    engine: Option<Result<Arc<Engine>, String>>,
    adding: bool,
    mine: bool,
    invite: Option<Arc<Invite>>,
    code: Field,
    link: Link,
    copied: Option<Instant>,
    scroll: Scroll,
    pictures: Pictures,
    born: Instant,
    /// The device that somebody may want to take out, or writes to.
    leave: Option<String>,
    write: Option<(String, Field)>,
    /// Where each one was drawn, for files that are dropped on it.
    places: Vec<(Area, String)>,
    grip: Option<((f32, f32), Vec<PathBuf>)>,
}

/// Numbers for a row that stay the same while the list changes.
fn number(id: &str) -> u32 {
    id.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) % 3000
}

/// The eight letters of a code, large and with room between them.
fn letters(s: &Sheet, code: &str, x: f32, y: f32, o: f32) -> f32 {
    let mut cx = x;
    for c in code.chars() {
        if c == '-' {
            s.p.fill(area(cx + 3.0, y + 23.0, 10.0, 2.5), 1.2, s.ink, 0.6 * o);
            cx += 16.0;
            continue;
        }
        let r = area(cx, y, 35.0, 48.0);
        s.p.fill(r, 10.0, s.ink, 0.09 * o);
        s.p.mid(&c.to_string(), 23.0, 600.0, r.mid().0, r.mid().1, s.ink, o);
        cx += 39.0;
    }
    cx - x
}

impl Devices {
    pub fn new() -> Devices {
        Devices {
            name: Field::new(""), engine: None, adding: false, mine: true, invite: None, code: Field::new(""), link: Link::Nothing, copied: None, scroll: Scroll::default(), pictures: Pictures::default(),
            born: Instant::now(), leave: None, write: None, places: vec![], grip: None,
        }
    }
    pub fn busy(&self) -> bool {
        self.pictures.busy() || self.invite.is_some() || matches!(self.link, Link::Looking(_) | Link::Linking(_)) || mates::busy()
    }
    /// Files were let go over the window. Gives them back when no device was there.
    pub fn dropped(&mut self, at: (f32, f32), files: Vec<PathBuf>) -> Option<Vec<PathBuf>> {
        match self.places.iter().find(|p| p.0.has(at)) {
            Some((_, id)) => { give::go(id, What::Files(files), false); None }
            None => Some(files),
        }
    }
    /// Nobody looks any more, so nobody needs the code.
    pub fn away(&mut self) {
        if self.invite.take().is_some() { if let Some(Ok(e)) = &self.engine { e.uninvite(); } }
    }

    fn show_code(&mut self, e: &Arc<Engine>) {
        match e.invite(self.mine) {
            Ok(i) => self.invite = Some(i),
            Err(x) => self.link = Link::No(jobs::plain(&x)),
        }
    }
    fn find(&mut self, e: &Arc<Engine>) {
        let (s, r) = channel();
        let (e, code) = (e.clone(), self.code.text.clone());
        std::thread::spawn(move || { let _ = s.send(e.find(&code).map_err(|e| jobs::plain(&e))); app::wake(); });
        self.link = Link::Looking(r);
    }

    pub fn paint(&mut self, s: &mut Sheet, gpu: &Gpu, a: Area, me: isize) {
        let (ink, paper) = (s.ink, s.paper);
        let clock = self.born.elapsed().as_secs_f32();
        let tall = s.title("Devices", a.x - 2.0, a.y, 320.0, 36.0);
        let engine = self.engine.get_or_insert_with(|| mates::engine().map_err(|e| jobs::plain(&e))).clone();
        let e = match engine {
            Ok(e) => e,
            Err(t) => { s.p.say(&t, FALLBACK, 15.0, 500.0, a.x, a.y + tall + 24.0, a.w, true, ink, 0.92); return; }
        };
        let (card, list, parcels) = (e.me(), mates::all(&e), e.parcels());
        if self.name.text.is_empty() && s.ui.focus != Some(360_001) { self.name = Field::new(&card.name); }
        let right = a.x + a.w;
        let bw = s.wide("Link a device");
        let open = self.adding || list.is_empty();
        if !list.is_empty() {
            let on = s.ui.flow(360_004, !self.adding as i32 as f32, 230.0, 29.0).clamp(0.0, 1.0);
            if s.button(360_005, area(right - bw, a.y + 4.0, bw, 40.0), "Link a device", on) {
                self.adding = !self.adding;
                if !self.adding { self.away(); self.link = Link::Nothing; }
            }
        }
        let sw = s.wide("Settings");
        let sx = right - sw - if list.is_empty() { 0.0 } else { bw + 8.0 };
        if s.button(360_008, area(sx, a.y + 4.0, sw, 40.0), "Settings", 0.0) { app::send(app::Event::Room(crate::studio::Room::Settings("Devices"))); }

        let top = a.y + tall + 14.0;
        let view = area(a.x - 14.0, top, a.w + 28.0, a.y + a.h - top);
        let off = s.ui.scroll(s.p, view, &mut self.scroll);
        let w = a.w.min(1160.0);
        let x = a.x + (a.w - w) / 2.0;
        let mut y = top + 10.0 - off;
        let start = y;

        // ----- this PC -----
        let r = area(x, y, w, 92.0);
        s.p.fill(r, 20.0, ink, 0.08);
        mates::face(s.p, (&card.kind, Way::Unknown), area(x + 16.0, y + 16.0, 60.0, 60.0), ink, paper, 0.0);
        let kinds: Vec<&str> = mates::KINDS.iter().map(|k| k.1).collect();
        let at = mates::KINDS.iter().position(|k| k.0 == card.kind).unwrap_or(0);
        let kw = 330.0;
        if let (_, Some(i)) = s.ui.segments(s.p, 360_020, x + w - kw - 18.0, y + 27.0, 38.0, &kinds, at, ink, paper, Some(kw)) { e.call(&card.name, mates::KINDS[i].0); }
        let had = s.ui.focus == Some(360_001);
        s.ui.field(s.p, 360_001, area(x + 92.0, y + 14.0, 300.0, 40.0), &mut self.name, "The name of this PC", 15.5, ink, paper);
        if had && (s.ui.focus != Some(360_001) || s.ui.key(VK_RETURN)) {
            s.ui.focus = None;
            e.call(&self.name.text, &card.kind);
            self.name = Field::new(&e.me().name);
        }
        s.p.say("The others see this PC with this name", FALLBACK, 13.0, 400.0, x + 95.0, y + 60.0, 330.0, false, ink, 0.86);
        y += 92.0 + GAP;

        // ----- a new one -----
        const ADD: f32 = 232.0;
        let on = s.ui.flow(360_050, open as i32 as f32, 210.0, 28.0).clamp(0.0, 1.0);
        if on > 0.01 {
            let b = area(x, y, w, ADD * on);
            s.p.fill(b, 20.0, ink, 0.08);
            s.p.veil(b, 0.0, 0.0);
            self.adding_panel(s, &e, area(x, y, w, ADD), clock);
            s.p.lift();
            y += (ADD + GAP) * on;
        }

        // ----- the others -----
        y += 8.0;
        self.places.clear();
        let cw = (w - GAP) / 2.0;
        for (word, group) in [("My devices", true), ("Friends", false)] {
            let of: Vec<&Device> = list.iter().filter(|d| d.mine == group).collect();
            if of.is_empty() { continue; }
            y += s.title(word, x, y, 300.0, 21.0) + 14.0;
            for (i, d) in of.iter().enumerate() {
                let id = 362_000 + number(&d.id) * 24;
                let (tx, ty) = ((i % 2) as f32 * (cw + GAP), (i / 2) as f32 * (TALL + GAP));
                let r = area(x + s.ui.flow(id, tx, 260.0, 30.0), y + s.ui.flow(id + 1, ty, 260.0, 30.0), cw, TALL);
                self.places.push((r, d.id.clone()));
                self.device(s, &e, id, r, d);
            }
            y += of.len().div_ceil(2) as f32 * (TALL + GAP) + 10.0;
        }

        // ----- back and forth -----
        if !parcels.is_empty() {
            s.title("Sent and received", x, y + 4.0, 400.0, 21.0);
            if parcels.iter().any(|p| p.is().over()) {
                let bw = s.wide("Clear finished");
                if s.button(360_080, area(x + w - bw, y - 1.0, bw, 36.0), "Clear finished", 0.0) { e.clear(); }
            }
            y += 46.0;
            for (i, p) in parcels.iter().rev().enumerate() {
                let id = 440_000 + number(&p.id) * 24;
                let ry = s.ui.flow(id, i as f32 * ROW, 260.0, 30.0);
                let r = area(x, y + ry, w, ROW - 8.0);
                if r.y > view.y + view.h || r.y + r.h < view.y { continue; }
                self.row(s, gpu, &e, id, r, p, clock);
            }
            y += parcels.len() as f32 * ROW;
        } else if !list.is_empty() {
            s.p.mid("Drop files on a device, or drag them anywhere, press Alt and choose Devices.", 14.0, 400.0, x + w / 2.0, y + 30.0, ink, 0.86);
            y += 60.0;
        } else {
            y += 26.0;
            for t in ["Files go straight from one PC to the other, as large as you like and as fast as the line allows.", "There is no account, and nobody in between can read them."] {
                s.p.mid(t, 15.0, 400.0, x + w / 2.0, y, ink, 0.9);
                y += 26.0;
            }
        }
        self.scroll.tall = y + 24.0 - start;
        s.ui.end_scroll(s.p);

        if let Some((from, files)) = &self.grip {
            if !s.ui.input.down {
                self.grip = None;
            } else if (from.0 - s.ui.input.at.0).hypot(from.1 - s.ui.input.at.1) > 6.0 {
                app::send(app::Event::DragOut(me, files.clone()));
                self.grip = None;
                s.ui.held = None;
            }
        }
    }

    /// On the left a code to show, on the right one to type.
    fn adding_panel(&mut self, s: &mut Sheet, e: &Arc<Engine>, a: Area, clock: f32) {
        let (ink, paper) = (s.ink, s.paper);
        let half = a.w / 2.0;
        let (lx, rx, rw) = (a.x + 24.0, a.x + half + 24.0, half - 48.0);
        s.p.fill(area(a.x + half, a.y + 24.0, 1.0, a.h - 48.0), 0.5, ink, 0.14);
        // ----- show one -----
        let done = self.invite.as_ref().and_then(|i| i.said());
        if let Some(Ok(c)) = &done { self.link = Link::Linked(c.name.clone()); self.invite = None; }
        s.p.say("On this PC", FALLBACK, 17.0, 600.0, lx, a.y + 20.0, rw, false, ink, 1.0);
        let shown = self.invite.clone();
        if let (_, Some(i)) = s.ui.segments(s.p, 360_100, lx, a.y + 52.0, 36.0, &["My own device", "A friend's"], !self.mine as usize, ink, paper, None) {
            self.mine = i == 0;
            // the code says which of the two it is
            if shown.is_some() { self.show_code(e); }
        }
        let says = if self.mine { "Your own devices send without asking, and each one knows all the others." } else { "A friend sees only this PC, and you are asked every time." };
        let t = s.ui.flow(360_110, shown.is_some() as i32 as f32, 210.0, 28.0).clamp(0.0, 1.0);
        match (&shown, &done) {
            (Some(i), None) => {
                let cw = letters(s, &i.code, lx, a.y + 106.0, t);
                let copied = self.copied.is_some_and(|c| c.elapsed().as_secs_f32() < 1.6);
                let word = if copied { "Copied" } else { "Copy" };
                let bw = s.wide("Copied");
                if s.button(360_112, area(lx + cw + 6.0, a.y + 111.0, bw, 38.0), word, 0.0) { let _ = shell::copy_text(&i.code); self.copied = Some(Instant::now()); }
                let left = i.left().as_secs();
                s.p.say(&format!("Type it on the other device. It works once, for {}:{:02}", left / 60, left % 60), FALLBACK, 13.5, 400.0, lx, a.y + 170.0, rw, true, ink, 0.9 * t);
            }
            (Some(_), Some(Err(t))) => {
                s.p.say(t, FALLBACK, 14.0, 500.0, lx, a.y + 104.0, rw, true, ink, 0.95);
                if s.button(360_116, area(lx, a.y + 160.0, s.wide("New code"), 42.0), "New code", 1.0) { self.show_code(e); }
            }
            _ => {
                s.p.say(says, FALLBACK, 13.5, 400.0, lx, a.y + 104.0, rw, true, ink, 0.9);
                if s.button(360_120, area(lx, a.y + 160.0, s.wide("Show a code"), 42.0), "Show a code", 1.0) { self.show_code(e); }
            }
        }

        // ----- or type one -----
        let next = match &self.link {
            Link::Looking(r) => r.try_recv().ok().map(|r| match r { Ok(f) => Link::Found(Box::new(f)), Err(t) => Link::No(t) }),
            Link::Linking(r) => r.try_recv().ok().map(|r| match r { Ok(c) => Link::Linked(c.name), Err(t) => Link::No(t) }),
            _ => None,
        };
        if let Some(n) = next {
            if matches!(n, Link::Linked(_)) { self.code = Field::new(""); self.adding = false; }
            self.link = n;
        }
        let found = matches!(self.link, Link::Found(_) | Link::Linking(_));
        if !found {
            s.p.say("On the other device", FALLBACK, 17.0, 600.0, rx, a.y + 20.0, rw, false, ink, 1.0);
            s.p.say("Open Gyre there and go to Devices. If it shows a code, type it here.", FALLBACK, 13.5, 400.0, rx, a.y + 52.0, rw, true, ink, 0.9);
            let looking = matches!(self.link, Link::Looking(_));
            let full = self.code.text.chars().filter(|c| c.is_ascii_alphanumeric()).count() == 8;
            let bw = s.wide("Find it");
            if s.ui.field(s.p, 360_130, area(rx, a.y + 104.0, 220.0, 46.0), &mut self.code, "K7QF-3MXD", 17.0, ink, paper) && matches!(self.link, Link::No(_) | Link::Linked(_)) { self.link = Link::Nothing; }
            let go = s.ui.flow(360_134, (full && !looking) as i32 as f32, 200.0, 26.0).clamp(0.0, 1.0);
            let enter = s.ui.focus == Some(360_130) && s.ui.key(VK_RETURN);
            if (s.button(360_135, area(rx + 228.0, a.y + 104.0, bw, 46.0), "Find it", go) || enter) && full && !looking { self.find(e); }
            match &self.link {
                Link::Looking(_) => {
                    s.p.say("Looking for it", FALLBACK, 13.5, 500.0, rx, a.y + 166.0, rw, false, ink, 0.92);
                    bar(s, area(rx, a.y + 192.0, 220.0, 5.0), None, clock);
                }
                Link::No(t) => { s.p.say(t, FALLBACK, 13.5, 500.0, rx, a.y + 166.0, rw, true, ink, 0.95); }
                Link::Linked(n) => { s.p.say(&format!("Linked with {n}"), FALLBACK, 13.5, 600.0, rx, a.y + 166.0, rw, true, ink, 1.0); }
                _ => {}
            }
            return;
        }
        // ----- is it this one? -----
        let mut say = None;
        if let Link::Found(f) = &self.link {
            mates::face(s.p, (&f.card.kind, Way::Unknown), area(rx, a.y + 24.0, 60.0, 60.0), ink, paper, 1.0);
            s.p.say(&f.card.name, FALLBACK, 19.0, 600.0, rx + 76.0, a.y + 28.0, rw - 76.0, false, ink, 1.0);
            s.p.say(if f.mine { "Your own device" } else { "A friend's device" }, FALLBACK, 13.5, 400.0, rx + 76.0, a.y + 56.0, rw - 76.0, false, ink, 0.88);
            s.p.say(if f.mine { "It can send files here without asking, and sees your other devices." } else { "It sees this PC, and you are asked before it sends anything." }, FALLBACK, 13.5, 400.0, rx, a.y + 104.0, rw, true, ink, 0.92);
            if s.button(360_140, area(rx, a.y + 160.0, s.wide("Link"), 42.0), "Link", 1.0) { say = Some(true); }
            if s.button(360_144, area(rx + s.wide("Link") + 8.0, a.y + 160.0, s.wide("Not this one"), 42.0), "Not this one", 0.0) { say = Some(false); }
        } else {
            s.p.say("Linking", FALLBACK, 17.0, 600.0, rx, a.y + 28.0, rw, false, ink, 1.0);
            bar(s, area(rx, a.y + 62.0, 220.0, 5.0), None, clock);
        }
        match (say, std::mem::take(&mut self.link)) {
            (Some(true), Link::Found(f)) => {
                let (send, r) = channel();
                let e = e.clone();
                std::thread::spawn(move || { let _ = send.send(e.yes(*f).map_err(|e| jobs::plain(&e))); app::wake(); });
                self.link = Link::Linking(r);
            }
            (Some(false), _) => {}
            (_, l) => self.link = l,
        }
    }

    fn device(&mut self, s: &mut Sheet, e: &Arc<Engine>, id: u32, r: Area, d: &Device) {
        let (ink, paper) = (s.ink, s.paper);
        let over = r.has(s.ui.input.at) && s.ui.clip.is_none_or(|c| c.has(s.ui.input.at));
        let g = s.ui.flow(id + 2, over as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
        s.p.fill(r, 20.0, ink, 0.07 + 0.03 * g);
        let there = s.ui.flow(id + 3, mates::here(d.way) as i32 as f32, 200.0, 26.0).clamp(0.0, 1.0);
        mates::face(s.p, (&d.kind, d.way), area(r.x + 14.0, r.y + 14.0, 52.0, 52.0), ink, paper, there);
        let (tx, tw) = (r.x + 82.0, r.w - 82.0 - 52.0);
        s.p.say(&d.name, FALLBACK, 16.0, 600.0, tx, r.y + 17.0, tw, false, ink, 1.0);
        s.p.say(mates::way(d.way), FALLBACK, 13.5, 400.0, tx, r.y + 41.0, tw, false, ink, 0.88);
        let (cx, cy) = (r.x + r.w - 29.0, r.y + 31.0);
        let asks = self.leave.as_deref() == Some(&d.id);
        if round(s, id + 4, (cx, cy), |p, c| p.cross(cx, cy, 4.5, c, 1.0)) { self.leave = if asks { None } else { Some(d.id.clone()) }; self.write = None; }
        let by = r.y + TALL - 50.0;
        // three faces of the lower half slide over each other
        let writes = self.write.as_ref().is_some_and(|w| w.0 == d.id);
        let at = s.ui.flow(id + 7, if asks { 2.0 } else if writes { 1.0 } else { 0.0 }, 240.0, 29.0);
        s.p.veil(area(r.x, by - 4.0, r.w, 44.0), 0.0, 0.0);
        let slide = |n: f32| ((n - at) * 30.0, (1.0 - (n - at).abs() * 1.6).clamp(0.0, 1.0));
        let x = r.x + 14.0;
        let (dy, o) = slide(0.0);
        if o > 0.01 && !asks && !writes {
            let bw = s.wide("Send files");
            if s.button(id + 8, area(x, by + dy, bw, 38.0), "Send files", 1.0) {
                if let Ok(f) = desk::pick_files(&format!("Send to {}", d.name), &[], true) { if !f.is_empty() { give::go(&d.id, What::Files(f), false); } }
            }
            if s.button(id + 11, area(x + bw + 8.0, by + dy, s.wide("Send text"), 38.0), "Send text", 0.0) {
                let had = shell::paste_text().filter(|t| t.len() < 4000 && !t.contains('\n')).unwrap_or_default();
                let mut f = Field::new(&had);
                f.all();
                self.write = Some((d.id.clone(), f));
                s.ui.focus = Some(id + 14);
            }
        }
        let (dy, o) = slide(1.0);
        if writes && o > 0.01 {
            let bw = s.wide("Send");
            let mut end = false;
            if let Some((_, f)) = &mut self.write {
                s.ui.field(s.p, id + 14, area(x, by + dy, r.w - 28.0 - bw - 8.0, 38.0), f, "Words or a link", 14.5, ink, paper);
                let has = !f.text.trim().is_empty();
                let on = s.ui.flow(id + 15, has as i32 as f32, 200.0, 26.0).clamp(0.0, 1.0);
                if (s.button(id + 16, area(r.x + r.w - 14.0 - bw, by + dy, bw, 38.0), "Send", on) || s.ui.focus == Some(id + 14) && s.ui.key(VK_RETURN)) && has {
                    give::go(&d.id, What::Words(f.text.trim().into()), false);
                    end = true;
                }
                end |= s.ui.key(VK_ESCAPE);
            }
            if end { self.write = None; s.ui.focus = None; }
        }
        let (dy, o) = slide(2.0);
        if asks && o > 0.01 {
            let bw = s.wide("Unlink");
            if s.button(id + 19, area(x, by + dy, bw, 38.0), "Unlink", 1.0) { e.drop_device(&d.id); self.leave = None; }
            let kw = s.wide("Keep");
            if s.button(id + 21, area(x + bw + 8.0, by + dy, kw, 38.0), "Keep", 0.0) { self.leave = None; }
            let t = if d.mine { "All your devices forget it" } else { "You can link again later" };
            s.p.say(t, FALLBACK, 13.0, 400.0, x + bw + kw + 24.0, by + dy + 10.0, r.w - bw - kw - 50.0, false, ink, 0.88);
        }
        s.p.lift();
    }

    fn row(&mut self, s: &mut Sheet, gpu: &Gpu, e: &Arc<Engine>, id: u32, r: Area, p: &Arc<Parcel>, clock: f32) {
        let (ink, is, files) = (s.ink, p.is(), p.files());
        let here = is == Is::Done && files.first().is_some_and(|f| f.exists());
        let over = r.has(s.ui.input.at) && s.ui.clip.is_none_or(|c| c.has(s.ui.input.at));
        let g = s.ui.flow(id + 1, over as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
        s.p.fill(r, 16.0, ink, 0.07 + 0.03 * g);
        // the picture, or an arrow that says which way it went
        let pic = area(r.x + 10.0, r.y + 10.0, 62.0, r.h - 20.0);
        s.p.fill(pic, 10.0, ink, 0.09);
        let img = if p.small.is_empty() { None } else { let b = p.small.clone(); self.pictures.get(gpu, &p.id, move || give::seen(&b)) };
        match img {
            Some((b, _)) => s.p.zoomed(&b, pic, 10.0, 1.0, 1.0),
            None => {
                let ((mx, my), d) = (pic.mid(), if p.out { -1.0 } else { 1.0 });
                s.p.line((mx, my - 7.0 * d), (mx, my + 7.0 * d), 1.8, ink, 0.9);
                s.p.line((mx, my + 7.0 * d), (mx - 5.0, my + 2.0 * d), 1.8, ink, 0.9);
                s.p.line((mx, my + 7.0 * d), (mx + 5.0, my + 2.0 * d), 1.8, ink, 0.9);
            }
        }
        let (tx, my) = (pic.x + pic.w + 16.0, r.y + r.h / 2.0);
        let mut bx = r.x + r.w - 30.0;
        if round(s, id + 2, (bx, my), |p, c| p.cross(bx, my, 4.5, c, 1.0)) { e.remove(p); }
        bx -= 42.0;
        let word = |s: &mut Sheet, bx: &mut f32, k: u32, t: &str, solid: f32| -> bool {
            let bw = s.wide(t);
            *bx -= bw;
            let hit = s.button(id + k, area(*bx, my - 18.0, bw, 36.0), t, solid);
            *bx -= 8.0;
            hit
        };
        match is {
            Is::Runs | Is::Waits | Is::Asks if p.out => {
                if round(s, id + 5, (bx, my), |p, c| { p.fill(area(bx - 5.0, my - 5.5, 3.4, 11.0), 1.2, c, 1.0); p.fill(area(bx + 1.6, my - 5.5, 3.4, 11.0), 1.2, c, 1.0); }) { e.pause(p); }
                bx -= 27.0;
            }
            Is::Paused => {
                if round(s, id + 5, (bx, my), |p, c| p.shape_of(&[(bx - 3.6, my - 5.8), (bx + 6.0, my), (bx - 3.6, my + 5.8)], c, 1.0)) { e.again(p); }
                bx -= 27.0;
            }
            Is::Asks => {
                bx += 17.0;
                if word(s, &mut bx, 8, "No", 0.0) { e.answer(p, false); }
                if word(s, &mut bx, 11, "Take it", 1.0) { e.answer(p, true); }
            }
            Is::Failed | Is::Refused | Is::Stopped if p.out => { bx += 17.0; if word(s, &mut bx, 8, "Try again", 0.0) { e.again(p); } }
            Is::Done if !p.text.is_empty() => {
                bx += 17.0;
                if word(s, &mut bx, 8, "Copy", 0.0) { let _ = shell::copy_text(&p.text); }
                if gyre_tools::link::is_link(&p.text) && word(s, &mut bx, 11, "Open", 0.0) { shell::open(p.text.trim()); }
            }
            Is::Done if here => {
                bx += 17.0;
                if word(s, &mut bx, 8, "Show", 0.0) { if let Some(f) = files.first() { shell::reveal(f); } }
                // a program of somebody else is never one click away
                if files.len() == 1 && p.mine && word(s, &mut bx, 11, "Open", 0.0) { shell::open(&files[0].display().to_string()); }
            }
            _ => bx += 17.0,
        }
        let tw = bx - tx - 14.0;
        if here && s.ui.input.hit && area(r.x, r.y, bx - r.x, r.h).has(s.ui.input.at) && s.ui.clip.is_none_or(|c| c.has(s.ui.input.at)) { self.grip = Some((s.ui.input.at, files)); }
        let line = s.ui.flow(id + 14, matches!(is, Is::Runs | Is::Paused | Is::Waits) as i32 as f32, 200.0, 27.0).clamp(0.0, 1.0);
        let up = 6.0 * line;
        s.p.say(&mates::title(p), FALLBACK, 14.5, 600.0, tx, r.y + 14.0 - up, tw, false, ink, 1.0);
        let (words, side) = mates::says(p);
        let sw = if side.is_empty() { 0.0 } else { s.p.wide(&side, 13.5, 400.0) + 6.0 };
        s.p.say(&words, FALLBACK, 13.5, 400.0, tx, r.y + 36.0 - up, tw - sw - 8.0, false, ink, 0.88);
        s.p.say(&side, FALLBACK, 13.5, 400.0, tx + tw - sw, r.y + 36.0 - up, sw + 6.0, false, ink, 0.88);
        if line > 0.02 {
            let t = s.ui.flow(id + 15, p.at(), 70.0, 17.0).clamp(0.0, 1.0);
            bar(s, area(tx, r.y + r.h - 15.0, tw, 5.0), Some(t), clock);
        }
    }
}
