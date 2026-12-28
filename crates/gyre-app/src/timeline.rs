//! Cutting films, GIFs and sounds by hand: keep one part, take parts out, or bleep over words.

use crate::float::reel;
use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::media::Film;
use crate::pictures::{fit, later, Pictures};
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, jobs};
use anyhow::{Context, Result};
use gyre_tools::av::{self, Probe};
use gyre_tools::kind::{kind_of, Kind};
use gyre_tools::menu::Slice;
use gyre_tools::recipe::Recipe;
use gyre_tools::run::step_of;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const HIGH: f32 = 60.0;
const LEAST: f64 = 0.04;

type Picture = (ID2D1Bitmap1, (f32, f32));

enum Source {
    Film(Box<Film>),
    /// Pictures with the time each one starts at.
    Reel(Vec<(ID2D1Bitmap1, (f32, f32), f64)>),
    /// Windows can not play it: single pictures, or nothing for a sound.
    Still { now: Option<Picture>, coming: Option<Receiver<Option<image::RgbaImage>>>, of: f64 },
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Keep,
    Cut,
    Bleep,
}

#[derive(Clone, Copy, PartialEq)]
enum Grab {
    Scrub,
    /// One end of a part.
    End(usize, bool),
    New(f64),
}

pub struct Timeline {
    win: Win,
    file: PathBuf,
    slice: Slice,
    rest: Recipe,
    kind: Kind,
    source: Source,
    about: Option<Receiver<Result<Probe, String>>>,
    probe: Option<Probe>,
    reel: Option<Receiver<Result<crate::float::Reel, String>>>,
    waves: Option<Receiver<Vec<f32>>>,
    wave: Vec<f32>,
    ways: Vec<Way>,
    way: usize,
    parts: Vec<(f64, f64)>,
    picked: Option<usize>,
    at: f64,
    playing: bool,
    /// The player needs a moment after a jump before its clock is right.
    hold: f32,
    long: f64,
    /// The part of the time that is seen.
    view: (f64, f64),
    grab: Option<Grab>,
    small: Pictures,
    error: Option<String>,
    copy: crate::clip::CopyKey,
    /// How far the red line still is from where it belongs, after a jump.
    lag: f64,
    /// Where the film has to go next. It gets one place at a time, or it would never arrive while the hand moves.
    want: Option<f64>,
    /// The part of the time that will be seen, when the zoom has come to rest.
    aim: (f64, f64),
}

/// 75.5 as 1:15.50.
pub fn clock(t: f64) -> String {
    let c = (t * 100.0).round().max(0.0) as u64;
    let (h, m, s, c) = (c / 360_000, c / 6000 % 60, c / 100 % 60, c % 100);
    if h > 0 { format!("{h}:{m:02}:{s:02}.{c:02}") } else { format!("{m}:{s:02}.{c:02}") }
}

/// Parts in their order, with those that touch made one.
fn tidy(v: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut v: Vec<_> = v.iter().map(|p| (p.0.min(p.1), p.0.max(p.1))).filter(|p| p.1 - p.0 >= LEAST).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = vec![];
    for p in v {
        match out.last_mut() {
            Some(l) if p.0 <= l.1 => l.1 = l.1.max(p.1),
            _ => out.push(p),
        }
    }
    out
}

impl Timeline {
    pub fn new(gpu: &Gpu, files: Vec<PathBuf>, what: &str, slice: &Slice, rest: Recipe) -> Result<Timeline> {
        let file = files.into_iter().next().context("There are no files")?;
        let kind = kind_of(&file);
        let size = if kind == Kind::Audio { (980.0, 400.0) } else { (980.0, 700.0) };
        let win = Win::new(gpu, &format!("Cut {}", jobs::title(std::slice::from_ref(&file))), size, (800.0, if kind == Kind::Audio { 340.0 } else { 520.0 }), None, WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0))?;
        let mut reel_in = None;
        let source = if kind == Kind::Gif {
            let (s, r) = channel();
            let f = file.clone();
            later(move || { let _ = s.send(reel(&f).map_err(|e| jobs::plain(&e))); });
            reel_in = Some(r);
            Source::Reel(vec![])
        } else {
            Film::open(gpu, &file).map_or(Source::Still { now: None, coming: None, of: -1.0 }, |f| Source::Film(Box::new(f)))
        };
        let (s, r) = channel();
        let f = file.clone();
        later(move || { let _ = s.send(av::probe(&f).map_err(|e| jobs::plain(&e))); });
        let ways = if kind == Kind::Gif { vec![Way::Keep, Way::Cut] } else { vec![Way::Keep, Way::Cut, Way::Bleep] };
        let way = match what { "cut" => 1, "bleep" => 2, _ => 0 };
        Ok(Timeline { win, file, slice: slice.clone(), rest, kind, source, about: Some(r), probe: None, reel: reel_in, waves: None, wave: vec![], ways, way, parts: vec![], picked: None, at: 0.0, playing: false, hold: 0.0, long: 0.0, view: (0.0, 1.0), grab: None, small: Pictures::default(), error: None, copy: Default::default(), lag: 0.0, want: None, aim: (0.0, 1.0) })
    }

    fn way(&self) -> Way {
        self.ways[self.way.min(self.ways.len() - 1)]
    }

    /// Go to this moment. The red line glides there.
    fn seek(&mut self, t: f64) {
        let from = self.at;
        self.follow(t);
        self.lag += from - self.at;
    }
    /// The same for the hand: the line is exactly under it.
    fn follow(&mut self, t: f64) {
        self.at = t.clamp(0.0, self.long);
        self.hold = 0.12;
        self.want = Some(self.at);
    }
    /// Hand the newest place to the film as soon as it has arrived at the last one.
    fn steer(&mut self) {
        match &mut self.source {
            Source::Film(f) => if f.ready() && f.settled() { if let Some(t) = self.want.take() { f.seek(t); } },
            _ => self.want = None,
        }
    }
    fn play(&mut self, on: bool) {
        if on {
            let (a, b) = if self.way() == Way::Keep { self.parts.first().copied().unwrap_or((0.0, self.long)) } else { (0.0, self.long) };
            if self.at < a || self.at >= b - 0.05 { self.seek(a); }
        }
        self.playing = on && !matches!(self.source, Source::Still { .. });
        if let Source::Film(f) = &mut self.source { f.play(self.playing); }
    }

    /// The picture for this moment.
    fn picture(&mut self, gpu: &Gpu) -> Option<Picture> {
        match &mut self.source {
            Source::Film(f) => f.frame(gpu).zip(f.size()),
            Source::Reel(v) => v.iter().rfind(|r| r.2 <= self.at + 1e-6).or(v.first()).map(|r| (r.0.clone(), r.1)),
            Source::Still { now, coming, of } => {
                if let Some(i) = coming.as_ref().and_then(|r| r.try_recv().ok()) {
                    *coming = None;
                    if let Some(i) = i { *now = bitmap(&gpu.d2d, &i).ok().map(|b| (b, (i.width() as f32, i.height() as f32))); }
                }
                if self.kind == Kind::Video && coming.is_none() && (*of - self.at).abs() > 0.01 {
                    let (s, r) = channel();
                    let (f, t) = (self.file.clone(), self.at);
                    *of = t;
                    later(move || { let _ = s.send(av::small_at(&f, t, 720).ok().map(|i| i.to_rgba8())); });
                    *coming = Some(r);
                }
                now.clone()
            }
        }
    }

    /// The steps, or nothing while nothing changes.
    fn steps(&self) -> Option<Recipe> {
        let v = tidy(&self.parts);
        let list = |v: &[(f64, f64)]| v.iter().map(|p| format!("{:.3}-{:.3}", p.0, p.1)).collect::<Vec<_>>();
        let args = |verb: &str| { let l = list(&v); Some(Recipe(vec![step_of(verb, &l.iter().map(String::as_str).collect::<Vec<_>>())])) };
        match self.way() {
            Way::Keep => v.first().filter(|p| p.0 > 0.001 || p.1 < self.long - 0.001).map(|p| Recipe(vec![step_of("trim", &[&format!("{:.3}", p.0), &format!("{:.3}", p.1)])])),
            Way::Cut if !v.is_empty() && v.iter().map(|p| p.1 - p.0).sum::<f64>() < self.long - 0.05 => args("cut"),
            Way::Bleep if !v.is_empty() => args("bleep"),
            _ => None,
        }
    }
}

impl Panel for Timeline {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        if let Some(r) = self.about.as_ref().and_then(|r| r.try_recv().ok()) {
            self.about = None;
            match r {
                Ok(p) => {
                    self.long = p.seconds.max(0.0);
                    (self.view, self.aim) = ((0.0, self.long), (0.0, self.long));
                    if self.way() == Way::Keep { self.parts = vec![(0.0, self.long)]; }
                    if p.sound.is_none() {
                        self.ways.retain(|w| *w != Way::Bleep);
                        self.way = self.way.min(self.ways.len() - 1);
                    } else {
                        let (s, r) = channel();
                        let (f, n) = (self.file.clone(), (self.long * 60.0).clamp(1500.0, 60_000.0) as usize);
                        later(move || { let _ = s.send(av::peaks(&f, n).unwrap_or_default()); });
                        self.waves = Some(r);
                    }
                    self.probe = Some(p);
                }
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(v) = self.waves.as_ref().and_then(|r| r.try_recv().ok()) { (self.wave, self.waves) = (v, None); }
        if let Some(r) = self.reel.as_ref().and_then(|r| r.try_recv().ok()) {
            self.reel = None;
            match r {
                Ok(v) => {
                    let mut t = 0.0;
                    self.source = Source::Reel(v.iter().filter_map(|(i, s)| { let start = t; t += *s as f64; Some((bitmap(&gpu.d2d, i).ok()?, (i.width() as f32, i.height() as f32), start)) }).collect());
                }
                Err(e) => self.error = Some(e),
            }
        }
        if matches!(&self.source, Source::Film(f) if f.failed()) {
            self.source = Source::Still { now: None, coming: None, of: -1.0 };
            self.playing = false;
        }

        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        self.steer();
        let shown = self.picture(gpu);
        let (p, w, h) = self.win.begin(gpu, text, dress)?;
        let dt = self.win.ui.dt;
        // the clock
        self.hold = (self.hold - dt).max(0.0);
        if self.playing {
            match &self.source {
                Source::Film(f) if self.hold <= 0.0 && self.want.is_none() && f.settled() => {
                    // the clock of the player goes in small steps. The line runs on by itself and lets the clock correct it
                    let (now, on) = (f.time(), self.at + if f.playing() && !f.waits() { dt as f64 * f.pace() } else { 0.0 });
                    self.at = if (now - on).abs() > 0.25 || self.win.ui.still { now } else { on + (now - on) * (1.0 - (-dt as f64 * 7.0).exp()) }.min(self.long);
                    if !f.playing() && self.at >= self.long - 0.1 { self.playing = false; }
                }
                Source::Reel(_) => { self.at += dt as f64; if self.at >= self.long { self.at = 0.0; } }
                _ => {}
            }
            let tidy = tidy(&self.parts);
            match self.way() {
                Way::Keep => if let Some((a, b)) = tidy.first().copied() { if self.at >= b - 0.01 && self.hold <= 0.0 { self.seek(a); } }
                Way::Cut => if let Some((_, b)) = tidy.iter().find(|r| self.at >= r.0 && self.at < r.1 - 0.02).copied() { if b >= self.long - 0.05 { self.play(false); } else { self.seek(b); } }
                Way::Bleep => {}
            }
        }
        self.lag = if self.win.ui.still || self.lag.abs() < 1e-4 { 0.0 } else { self.lag * (-dt as f64 * 20.0).exp() };
        for (v, to) in [(&mut self.view.0, self.aim.0), (&mut self.view.1, self.aim.1)] {
            *v = if self.win.ui.still || (*v - to).abs() < self.long * 1e-5 { to } else { to + (*v - to) * (-dt as f64 * 21.0).exp() };
        }
        if let Source::Film(f) = &self.source {
            f.mute(self.way() == Way::Bleep && self.parts.iter().any(|r| self.at >= r.0 && self.at < r.1));
        }

        let sound = self.kind == Kind::Audio;
        let x = 20.0;
        let foot = 66.0;
        let wave_high = if sound { (h - foot - 146.0).max(60.0) } else if self.wave.is_empty() && self.waves.is_none() { 0.0 } else { 40.0 };
        let strip = area(x, h - foot - 18.0 - wave_high - if sound { 0.0 } else { HIGH }, w - x * 2.0, wave_high + if sound { 0.0 } else { HIGH });
        let bar_y = strip.y - 26.0 - 48.0;
        // the film
        if !sound {
            let view = area(x, 16.0, w - x * 2.0, bar_y - 26.0);
            p.glass(view, 18.0, ink, paper, 1.0);
            match (&shown, &self.error) {
                (Some((b, size)), _) => p.image(b, fit(view, *size), 0.0, 1.0),
                (_, e) => { let m = view.mid(); p.mid(e.as_deref().unwrap_or("Opening"), 15.0, 500.0, m.0, m.1, ink, 0.86) }
            }
        } else {
            let t = self.error.clone().unwrap_or_else(|| jobs::title(std::slice::from_ref(&self.file)));
            p.say(&t, &page.font, 22.0, 600.0, x, 12.0, w - x * 2.0, false, ink, 1.0);
        }

        // play, the time and what was chosen
        let bar_y = if sound { 52.0 } else { bar_y };
        let play = area(x, bar_y, 40.0, 40.0);
        let still = matches!(self.source, Source::Still { .. });
        let mut toggle = false;
        if !still {
            toggle = self.win.ui.button(&p, 1, play, "", 1.0, ink, paper);
            self.win.ui.called(if self.playing { "Pause" } else { "Play" });
            let on = self.win.ui.tone.text;
            if self.playing {
                p.fill(area(play.x + 13.5, play.y + 11.0, 4.5, 14.0), 1.5, on, 1.0);
                p.fill(area(play.x + 22.0, play.y + 11.0, 4.5, 14.0), 1.5, on, 1.0);
            } else {
                p.triangle(play.x + 15.0, play.y + 10.5, 13.0, 15.0, on, 1.0);
            }
        }
        let tx = x + if still { 0.0 } else { 54.0 };
        p.say(&clock(self.at), FALLBACK, 17.0, 600.0, tx, bar_y + 1.0, 200.0, false, ink, 1.0);
        let v = tidy(&self.parts);
        let total: f64 = v.iter().map(|p| p.1 - p.0).sum();
        let note = match self.way() {
            Way::Keep => format!("{} of {} stays", clock(total), clock(self.long)),
            Way::Cut if v.is_empty() => "Drag over the parts to take out".into(),
            Way::Cut => format!("{} of {} stays", clock(self.long - total), clock(self.long)),
            Way::Bleep if v.is_empty() => "Drag over the words to bleep".into(),
            Way::Bleep => format!("{} is bleeped", clock(total)),
        };
        if self.long > 0.0 { p.say(&note, FALLBACK, 13.5, 400.0, tx, bar_y + 23.0, 360.0, false, ink, 0.86); }
        let mut rx = w - x;
        let mut put = |ui: &mut Ui, id: u32, name: &str| { let bw = p.wide(name, 13.5, 600.0) + 32.0; rx -= bw; let hit = ui.button(&p, id, area(rx, bar_y + 2.0, bw, 36.0), name, 0.0, ink, paper); rx -= 8.0; hit };
        let (at, long) = (self.at, self.long);
        if self.way() == Way::Keep {
            if put(&mut self.win.ui, 4, "End here") { self.set(false, at); }
            if put(&mut self.win.ui, 6, "Start here") { self.set(true, at); }
        } else {
            if self.picked.is_some() && put(&mut self.win.ui, 8, "Remove") { if let Some(i) = self.picked.take() { self.parts.remove(i); } }
            if put(&mut self.win.ui, 10, "Add here") && long > 0.0 { self.parts.push((at.min(long - 0.2).max(0.0), (at + (long * 0.05).clamp(0.3, 2.0)).min(long))); self.picked = Some(self.parts.len() - 1); }
        }

        // the time, from left to right
        let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let (v0, v1) = self.view;
        let k = strip.w as f64 / (v1 - v0).max(1e-3);
        let to_x = |t: f64| strip.x + ((t - v0) * k) as f32;
        let whole = area(strip.x, strip.y - 22.0, strip.w, strip.h + 22.0);
        let ui = &mut self.win.ui;
        let over = whole.grow(6.0).has(ui.input.at);
        let mt = (v0 + (ui.input.at.0 - strip.x) as f64 / k).clamp(0.0, self.long);
        if over && ui.input.turn != 0.0 && self.long > 0.0 {
            let turn = std::mem::take(&mut ui.input.turn) as f64;
            let (v0, v1) = self.aim;
            let (span, f) = (v1 - v0, ((ui.input.at.0 - strip.x) / strip.w) as f64);
            // what is under the pointer stays under it
            let (a, s) = if shift { (v0 - turn * span * 0.15, span) } else { let s = (span * 0.8f64.powf(turn)).clamp(0.4f64.min(self.long), self.long); (v0 + f * (span - s), s) };
            let a = a.clamp(0.0, self.long - s);
            self.aim = (a, a + s);
        }
        // the hand comes first, so that everything is drawn where it is now
        let keep = self.ways[self.way] == Way::Keep;
        let mut near = None;
        for (i, q) in self.parts.iter().enumerate() {
            for (end, e) in [(true, to_x(q.0)), (false, to_x(q.1))] {
                if e >= strip.x - 3.0 && e <= strip.x + strip.w + 3.0 && (ui.input.at.0 - e).abs() < 11.0 && strip.grow(6.0).has(ui.input.at) { near = Some((i, end)); }
            }
        }
        if near.is_some() || matches!(self.grab, Some(Grab::End(..))) { ui.cursor = Some(IDC_SIZEWE); } else if over { ui.hand = true; }
        let (mut to, mut fresh) = (None, false);
        if ui.input.hit && over && ui.held.is_none() && self.long > 0.0 {
            ui.held = Some(900);
            self.grab = Some(match near {
                Some((i, e)) => { self.picked = Some(i); Grab::End(i, e) }
                None => {
                    self.picked = self.parts.iter().position(|q| mt >= q.0 && mt <= q.1).filter(|_| !keep);
                    if keep || self.picked.is_some() || ui.input.at.1 < strip.y { Grab::Scrub } else { Grab::New(mt) }
                }
            });
            to = Some(mt);
            fresh = true;
        }
        if ui.input.down {
            match self.grab {
                Some(Grab::Scrub) => to = Some(mt),
                Some(Grab::End(i, start)) => if let Some(q) = self.parts.get_mut(i) {
                    if start { q.0 = mt.min(q.1 - LEAST).max(0.0); } else { q.1 = mt.max(q.0 + LEAST); }
                    to = Some(if start { q.0 } else { q.1 });
                },
                Some(Grab::New(from)) => if (mt - from).abs() * k > 5.0 {
                    self.parts.push((from.min(mt), from.max(mt)));
                    self.picked = Some(self.parts.len() - 1);
                    self.grab = Some(Grab::End(self.parts.len() - 1, mt < from));
                },
                None => {}
            }
        } else {
            self.grab = None;
        }
        if ui.input.other && over && !keep { if let Some(i) = self.parts.iter().position(|q| mt >= q.0 && mt <= q.1) { self.parts.remove(i); self.picked = None; } }

        if let Some(t) = to {
            if self.playing && self.grab.is_some() { self.play(false); }
            // the first touch glides there, after that the line is under the hand
            if fresh { self.seek(t) } else { self.follow(t) }
        }
        let mut to = None;
        let ui = &mut self.win.ui;
        // seconds above it
        let step = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0, 3600.0].into_iter().find(|s| s * k > 74.0).unwrap_or(7200.0);
        if self.long > 0.0 {
            p.veil_across(area(strip.x, strip.y - 24.0, strip.w, 24.0));
            let mut t = (v0 / step).floor() * step;
            while t < v1 {
                let c = clock(t);
                let c = if step >= 1.0 { c.rsplit_once('.').map_or(c.as_str(), |c| c.0) } else { &c };
                p.say(c, FALLBACK, 12.0, 500.0, to_x(t) + 5.0, strip.y - 20.0, 80.0, false, ink, 0.76);
                p.line((to_x(t) + 0.5, strip.y - 14.0), (to_x(t) + 0.5, strip.y), 1.0, ink, 0.3);
                t += step;
            }
            p.lift();
        }
        p.fill(strip, 10.0, ink, 0.08);
        p.veil_across(strip);
        if !sound && self.long > 0.0 {
            // small pictures at round times, so they stay when the view moves
            let shape = self.probe.as_ref().filter(|p| p.height > 0).map_or(1.6, |p| p.width as f32 / p.height as f32).clamp(0.4, 3.0);
            let wide = (HIGH * shape) as f64;
            let mut step = 0.0625f64;
            while step * k < wide { step *= 2.0; }
            let mut t = (v0 / step).floor() * step;
            while t < v1.min(self.long) {
                let cw = (step * k) as f32;
                let pic = match &self.source {
                    Source::Reel(v) => v.iter().rfind(|r| r.2 <= t + step / 2.0).map(|r| (r.0.clone(), r.1)),
                    _ => { let f = self.file.clone(); let at = (t + step / 2.0).min(self.long - 0.05).max(0.0); self.small.get(gpu, &format!("{at:.3}"), move || av::small_at(&f, at, 120).ok().map(|i| i.to_rgba8())) }
                };
                if let Some((b, s)) = pic {
                    let z = (cw / s.0).max(HIGH / s.1);
                    p.image(&b, area(to_x(t) + (cw - s.0 * z) / 2.0, strip.y + (HIGH - s.1 * z) / 2.0, s.0 * z, s.1 * z), 0.0, 1.0);
                }
                t += step;
            }
            if wave_high > 0.0 { p.fill(area(strip.x, strip.y + HIGH, strip.w, wave_high), 0.0, mix(paper, ink, 0.08), 1.0); }
        }
        if !self.wave.is_empty() {
            let mid = strip.y + strip.h - wave_high / 2.0;
            let n = self.wave.len() as f64;
            let mut px = 0.0f32;
            while px < strip.w {
                let (a, b) = ((v0 + px as f64 / k) / self.long * n, (v0 + (px + 3.0) as f64 / k) / self.long * n);
                let a = (a as usize).min(self.wave.len() - 1);
                let top = self.wave[a..(b.ceil() as usize).clamp(a + 1, self.wave.len())].iter().copied().fold(0.0, f32::max);
                let r = (top.sqrt() * (wave_high / 2.0 - 4.0)).max(1.0);
                p.fill(area(strip.x + px, mid - r, 2.0, r * 2.0), 1.0, ink, 0.72);
                px += 3.0;
            }
        }
        // what goes is darker, what is bleeped is marked
        let shade = |a: f64, b: f64, c: Rgb, o: f32| { let (l, r) = (to_x(a).max(strip.x), to_x(b).min(strip.x + strip.w)); if r > l { p.fill(area(l, strip.y, r - l, strip.h), 0.0, c, o); } };
        let red = [0.93, 0.20, 0.24];
        match self.ways[self.way] {
            Way::Keep => if let Some(q) = self.parts.first() { shade(0.0, q.0, paper, 0.74); shade(q.1, self.long, paper, 0.74); }
            Way::Cut => self.parts.iter().for_each(|q| { shade(q.0.min(q.1), q.0.max(q.1), paper, 0.70); shade(q.0.min(q.1), q.0.max(q.1), red, 0.30); }),
            Way::Bleep => self.parts.iter().for_each(|q| shade(q.0.min(q.1), q.0.max(q.1), red, 0.52)),
        }
        p.lift();
        for (i, q) in self.parts.iter().enumerate() {
            let (l, r) = (to_x(q.0), to_x(q.1));
            let on = keep || self.picked == Some(i);
            if on { p.veil_across(area(strip.x - 1.5, strip.y - 3.0, strip.w + 3.0, strip.h + 6.0)); p.ring(area(l, strip.y, r - l, strip.h), 6.0, 2.5, ink, 1.0); p.lift(); }
            for e in [l, r] {
                if e < strip.x - 3.0 || e > strip.x + strip.w + 3.0 { continue; }
                p.fill(area(e - 5.0, strip.y - 3.0, 10.0, strip.h + 6.0), 5.0, ink, 1.0);
                p.fill(area(e - 1.0, strip.y + strip.h / 2.0 - 9.0, 2.0, 18.0), 1.0, paper, 0.9);
            }
        }
        // where it plays
        if self.long > 0.0 {
            let hx = to_x(self.at + self.lag);
            if hx >= strip.x - 1.0 && hx <= strip.x + strip.w + 1.0 {
                p.fill(area(hx - 1.2, strip.y - 14.0, 2.4, strip.h + 18.0), 1.2, red, 1.0);
                p.dot(hx, strip.y - 14.0, 6.0, red, 1.0);
            }
        }
        // what to do, and done
        let names: Vec<&str> = self.ways.iter().map(|w| match w { Way::Keep => "Keep a part", Way::Cut => "Take parts out", Way::Bleep => "Bleep" }).collect();
        let (seg, new) = ui.segments(&p, 20, x, h - 54.0, 38.0, &names, self.way, ink, paper, None);
        if let Some(i) = new {
            self.way = i;
            self.picked = None;
            self.parts = if self.ways[i] == Way::Keep { vec![(0.0, self.long)] } else if self.ways.iter().any(|w| *w == Way::Keep) && self.parts == [(0.0, self.long)] { vec![] } else { self.parts.clone() };
        }
        let ready = self.steps();
        let ui = &mut self.win.ui;
        let solid = ui.flow(80, if ready.is_some() { 1.0 } else { 0.25 }, 260.0, 30.0).clamp(0.0, 1.0);
        let mut save = ui.button(&p, 81, area(w - x - 120.0, h - 54.0, 120.0, 38.0), "Save", solid, ink, paper);
        let there = self.long > 0.0;
        let mut copy = self.copy.draw(&p, ui, 87, area(w - x - 236.0, h - 54.0, 108.0, 38.0), there, ink, paper);
        let mut close = ui.button(&p, 83, area(w - x - 352.0, h - 54.0, 108.0, 38.0), "Cancel", 0.0, ink, paper);
        if w - x - 352.0 - x - seg > 260.0 { p.mid("Turn the mouse wheel to zoom", 13.0, 400.0, (x + seg + w - x - 352.0) / 2.0, h - 35.0, ink, 0.76); }

        let frame = 1.0 / self.probe.as_ref().map_or(25.0, |p| if sound || p.fps < 1.0 { 20.0 } else { p.fps });
        for key in ui.input.keys.clone() {
            match VIRTUAL_KEY(key) {
                VK_SPACE => toggle = true,
                VK_LEFT => to = Some(self.at - if ctrl { 1.0 } else { frame }),
                VK_RIGHT => to = Some(self.at + if ctrl { 1.0 } else { frame }),
                VK_HOME => to = Some(0.0),
                VK_END => to = Some(self.long),
                VK_I if keep => self.set(true, at),
                VK_O if keep => self.set(false, at),
                VK_DELETE | VK_BACK if !keep => if let Some(i) = self.picked.take() { self.parts.remove(i); },
                VK_C if ctrl => copy = there && !self.copy.lively(),
                VK_RETURN => save = true,
                VK_ESCAPE => close = true,
                _ => {}
            }
        }
        if let Some(t) = to { self.seek(t); }
        if toggle { self.play(!self.playing); }
        self.win.end(gpu)?;
        self.win.lively = self.copy.lively() || self.playing || self.about.is_some() || self.reel.is_some() || self.waves.is_some() || self.small.busy() || self.hold > 0.0 || self.want.is_some() || self.lag != 0.0 || self.view != self.aim || matches!(&self.source, Source::Film(f) if !f.settled()) || matches!(&self.source, Source::Film(f) if !f.ready()) || matches!(&self.source, Source::Still { coming: Some(_), .. });
        if copy { self.copy.start(ready.clone().unwrap_or_default(), &self.rest, &self.slice, "Cut", vec![self.file.clone()]); }
        if let (true, Some(mut r)) = (save, ready) {
            r.0.extend(self.rest.0.clone());
            app::send(app::Event::Do(Slice { recipe: r.to_string(), says: "Cut".into(), ..self.slice.clone() }, vec![self.file.clone()]));
            close = true;
        }
        if close { app::send(app::Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}

impl Timeline {
    /// Move the start or the end of what stays.
    fn set(&mut self, start: bool, t: f64) {
        let long = self.long;
        if let Some(q) = self.parts.first_mut() {
            if start { *q = (t.min(long - LEAST), if t >= q.1 - LEAST { long } else { q.1 }); } else { *q = (if t <= q.0 + LEAST { 0.0 } else { q.0 }, t.max(LEAST)); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The red line and the end of a part are under the hand in the very picture that hears of it.
    #[test]
    fn everything_is_under_the_hand() {
        use crate::ui::Heard;
        let gpu = Gpu::new().unwrap();
        let text = Text::new().unwrap();
        let dress = crate::shot::dress(&gpu, gyre_skin::built_in().remove(0)).unwrap();
        let mut t = Timeline::new(&gpu, vec!["nothing.wav".into()], "trim", &Slice::default(), Recipe::default()).unwrap();
        (t.about, t.long, t.view, t.aim, t.parts) = (None, 10.0, (0.0, 10.0), (0.0, 10.0), vec![(0.0, 10.0)]);
        let k = t.win.ui.scale;
        t.frame(&gpu, &text, &dress).unwrap();
        let (w, h) = (t.win.surface.size.0 as f32 / k, t.win.surface.size.1 as f32 / k);
        // the place of a moment, and the way back
        let x = |s: f32| ((20.0 + s / 10.0 * (w - 40.0)) * k).round() as i32;
        let of = |x: i32| ((x as f32 / k - 20.0) / (w - 40.0) * 10.0) as f64;
        let y = ((h - 66.0 - 18.0 - 20.0) * k) as i32;
        t.win.hear(Heard::Move(x(5.0), y));
        t.win.hear(Heard::Down);
        t.frame(&gpu, &text, &dress).unwrap();
        assert!((t.at - of(x(5.0))).abs() < 0.02, "{}", t.at);
        for s in [5.4, 6.1, 7.7, 7.9, 3.0] {
            let lag = t.lag.abs();
            t.win.hear(Heard::Move(x(s), y));
            t.frame(&gpu, &text, &dress).unwrap();
            assert!((t.at - of(x(s))).abs() < 0.02, "the line is at {} and the hand at {s}", t.at);
            assert!(t.lag.abs() <= lag, "only the first touch glides");
        }
        t.win.hear(Heard::Up);
        t.frame(&gpu, &text, &dress).unwrap();
        // the end of the part, taken by its handle
        t.win.hear(Heard::Move(x(10.0), y));
        t.win.hear(Heard::Down);
        t.frame(&gpu, &text, &dress).unwrap();
        t.win.hear(Heard::Move(x(8.0), y));
        t.frame(&gpu, &text, &dress).unwrap();
        assert!((t.parts[0].1 - of(x(8.0))).abs() < 0.02, "{:?}", t.parts);
        t.win.hear(Heard::Up);
        // one turn of the wheel: the zoom begins at once, ends where it should, and what is under the pointer stays there
        t.win.hear(Heard::Move(x(4.0), y));
        t.frame(&gpu, &text, &dress).unwrap();
        t.win.hear(Heard::Turn(1.0));
        t.frame(&gpu, &text, &dress).unwrap();
        for _ in 0..90 {
            std::thread::sleep(std::time::Duration::from_millis(7));
            t.frame(&gpu, &text, &dress).unwrap();
            let (a, b) = t.view;
            assert!((a + (b - a) * of(x(4.0)) / 10.0 - of(x(4.0))).abs() < 0.03, "{:?}", t.view);
        }
        assert!((t.view.1 - t.view.0 - 8.0).abs() < 0.01, "{:?}", t.view);
    }

    #[test]
    fn times_read_well_and_parts_join() {
        assert_eq!((clock(75.5), clock(3725.049), clock(0.0)), ("1:15.50".into(), "1:02:05.05".into(), "0:00.00".into()));
        assert_eq!(tidy(&[(5.0, 6.0), (2.0, 1.0), (5.5, 8.0), (3.0, 3.01)]), vec![(1.0, 2.0), (5.0, 8.0)]);
    }
}
