//! A small card in the corner for work that takes a while: what is being made, how far it is, and a button.

use crate::gpu::{Behind, Frame, Gpu};
use crate::jobs::{self, Job, Why};
use crate::look::Dressed;
use crate::overlay::{cursor, no_motion, screen_at};
use crate::shell;
use crate::surface::Surface;
use crate::text::{rgba, Text};
use crate::words::tr;
use crate::notes::Note;
use crate::{app, desk, update};
use anyhow::Result;
use gyre_wheel::{Spring, Wheel};
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 372.0;
const H: f32 = 92.0;
/// Clear space around the card inside its window.
const PAD: f32 = 10.0;
const STAYS: f32 = 6.0;

/// What a card is about.
pub enum About {
    Work(Arc<Job>),
    /// A few words, for a moment.
    Say(String, String),
    /// The new version, from "it is here" to "it is ready".
    Update,
    /// The maker of Gyre has something to say.
    Message(Box<Note>),
}

/// What it says now.
struct Face {
    title: String,
    note: String,
    button: &'static str,
    /// Nothing more will happen by itself.
    ended: bool,
    fraction: f32,
    /// Stays until it is answered.
    waits: bool,
}

pub struct Card {
    pub hwnd: HWND,
    pub surface: Surface,
    about: About,
    /// Its place, counted from the bottom.
    pub row: usize,
    wheel: Wheel,
    slide: Spring,
    /// The key on it.
    keys: crate::ui::Ui,
    place: (i32, i32),
    scale: f32,
    time: f32,
    last: Instant,
    /// Seconds since the work ended, not counting while the pointer is on the card.
    ended: f32,
    leaving: bool,
    /// How wide the button is. Some languages need more room.
    key: f32,
    pub gone: bool,
}

pub fn size(scale: f32) -> (i32, i32) {
    (((W + PAD * 2.0) * scale) as i32, ((H + PAD * 2.0) * scale) as i32)
}

impl Card {
    /// `row` counts cards from the bottom.
    pub fn new(gpu: &Gpu, hwnd: HWND, about: About, row: usize) -> Result<Card> {
        let (area, scale) = screen_at(cursor());
        let (w, h) = size(scale);
        let place = (area.right - w - (6.0 * scale) as i32, area.bottom - (h - (PAD * scale) as i32) * (row as i32 + 1) - (6.0 * scale) as i32);
        let surface = Surface::new(gpu, hwnd, w as u32, h as u32)?;
        unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), place.0, place.1, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW)? };
        let mut wheel = Wheel::new(6, 0.0);
        wheel.still = no_motion();
        let slide = if wheel.still { Spring::at(1.0) } else { Spring::default() };
        Ok(Card { hwnd, surface, about, row, wheel, slide, keys: crate::ui::Ui::new(scale), place, scale, time: 0.0, last: Instant::now(), ended: 0.0, key: 78.0, leaving: false, gone: false })
    }

    fn button(&self) -> D2D_RECT_F {
        let s = self.scale;
        let (r, y) = ((PAD + W - 14.0) * s, (PAD + H / 2.0) * s);
        D2D_RECT_F { left: r - self.key * s, top: y - 19.0 * s, right: r, bottom: y + 19.0 * s }
    }

    fn over(&self, r: D2D_RECT_F) -> bool {
        let p = cursor();
        let (x, y) = ((p.0 - self.place.0) as f32, (p.1 - self.place.1) as f32);
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }

    fn face(&self) -> Face {
        let end = |title: String, note: String, button| Face { title, note, button, ended: true, fraction: 1.0, waits: false };
        match &self.about {
            About::Say(a, b) => end(a.clone(), b.clone(), "Close"),
            About::Message(n) => Face { waits: true, ..end(n.title.clone(), n.start(), "Read") },
            About::Update => match update::state() {
                update::State::Ready(v, _) => Face { waits: true, ..end(format!("Gyre {v}"), "is ready".into(), "Restart") },
                update::State::Getting(v, f) => Face { title: format!("Gyre {v}"), note: format!("{}, {:.0}%", tr("getting it"), f * 100.0), button: "Hide", ended: false, fraction: f, waits: true },
                update::State::Found(v) => Face { waits: true, ..end(format!("Gyre {v}"), "is here".into(), "Get it") },
                update::State::Failed(e) => end("No update".into(), e, "Close"),
                _ => end("Gyre".into(), "is up to date".into(), "Close"),
            },
            About::Work(job) => match job.look(|s| (s.fraction, s.waiting, s.end.clone())) {
                (f, _, None) if job.look(|s| s.now.is_some()) => {
                    let (title, note) = job.look(|s| s.now.clone()).unwrap_or_default();
                    Face { title, note, button: "Cancel", ended: false, fraction: f, waits: true }
                }
                (_, true, None) => Face { title: job.title.clone(), note: format!("{}, waits for its turn", job.says), button: "Cancel", ended: false, fraction: 0.0, waits: true },
                (f, _, None) => Face { title: job.title.clone(), note: format!("{}, {:.0}%", tr(&job.says), f * 100.0), button: "Cancel", ended: false, fraction: f, waits: true },
                (_, _, Some(Ok(d))) => end(job.look(|s| s.now.as_ref().map_or(job.title.clone(), |n| n.0.clone())), format!("{}, {}", tr(&d.title), tr(&d.note)), if d.files.is_empty() { "Close" } else { "Show" }),
                (_, _, Some(Err(Why::Missing(h)))) => {
                    let mb: u32 = h.iter().map(|h| h.left()).sum();
                    let name = h.first().map_or("a module", |h| h.info().name);
                    Face { waits: true, ..end(format!("This needs {name}"), format!("free, {mb} MB"), "Get it") }
                }
                (_, _, Some(Err(e))) => end("Not done".into(), e.words(), "Close"),
            },
        }
    }

    pub fn click(&mut self) {
        if !self.over(self.button()) {
            // beside the button: what is new in it, or simply go away
            match &self.about {
                About::Update => app::send(app::Event::News),
                About::Message(n) => { app::send(app::Event::Read(n.clone())); self.leaving = true; }
                About::Work(job) if job.look(|s| s.end.is_none()) => {}
                _ => self.leaving = true,
            }
            return;
        }
        self.activate();
    }

    fn activate(&mut self) {
        // the key goes down at once and comes back up by itself
        self.keys.springs.insert(1, Spring::at(1.0));
        match &self.about {
            About::Work(job) => match job.look(|s| s.end.clone()) {
                None => job.cancel.cancel(),
                Some(Err(Why::Missing(h))) => {
                    // the same card shows the download, and then the work itself
                    if let Some(h) = h.first() {
                        self.about = About::Work(jobs::fetch(*h, Some(job.clone())));
                        self.ended = 0.0;
                    }
                }
                Some(end) => {
                    if let Some(f) = end.ok().and_then(|e| e.files.first().cloned()) {
                        shell::reveal(&f);
                    }
                    self.leaving = true;
                }
            },
            About::Say(..) => self.leaving = true,
            About::Message(n) => {
                app::send(app::Event::Read(n.clone()));
                self.leaving = true;
            }
            About::Update => match update::state() {
                update::State::Ready(..) => app::send(app::Event::Restart(false)),
                update::State::Found(_) => update::take(),
                _ => self.leaving = true,
            },
        }
    }

    pub fn is_update(&self) -> bool {
        matches!(self.about, About::Update)
    }
    /// Nothing is lost when this card goes: the next start shows it again.
    pub fn can_go(&self) -> bool {
        matches!(self.about, About::Update | About::Message(_))
    }

    /// Pressed with the right button: go away. Work goes on.
    pub fn dismiss(&mut self) {
        if let About::Message(n) = &self.about { crate::notes::was_read(&n.id); }
        self.leaving = true;
    }

    /// Dragged by its picture: the results come along.
    pub fn results(&self) -> Vec<std::path::PathBuf> {
        match &self.about {
            About::Work(j) => j.look(|s| s.end.as_ref().and_then(|e| e.as_ref().ok()).map(|e| e.files.clone())).unwrap_or_default(),
            _ => vec![],
        }
    }

    pub fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        self.time += dt * dress.skin.number("speed");
        if let About::Work(job) = &self.about {
            match job.look(|s| s.end.clone()) {
                // the module is here: now the work
                Some(Ok(_)) if job.then.is_some() => {
                    if let Some(t) = &job.then {
                        self.about = About::Work(jobs::start_then(t.recipe.clone(), &t.says, t.files.clone(), &t.password, t.after.clone()));
                        self.ended = 0.0;
                    }
                }
                Some(Err(Why::Locked)) if !self.leaving => {
                    app::send(app::Event::Locked(job.clone()));
                    self.leaving = true;
                }
                Some(Err(Why::Cancelled)) => self.leaving = true,
                _ => {}
            }
        }
        for (id, ask) in crate::speak::asked(self.hwnd) {
            if id == 1 && ask == crate::speak::Ask::Click { self.activate(); }
        }
        let face = self.face();
        let s = self.scale;
        let whole = D2D_RECT_F { left: 0.0, top: 0.0, right: self.surface.size.0 as f32, bottom: self.surface.size.1 as f32 };
        if face.ended && !face.waits && !self.over(whole) {
            self.ended += dt;
        }
        if self.ended > STAYS {
            self.leaving = true;
        }
        for _ in 0..4 {
            self.slide.step(if self.leaving { 0.0 } else { 1.0 }, 170.0, 24.0, dt / 4.0);
        }
        if self.wheel.still {
            self.slide = Spring::at(if self.leaving { 0.0 } else { 1.0 });
        }
        if self.leaving && self.slide.x < 0.02 {
            self.gone = true;
        }
        // the small wheel looks around while it works, and lights up fully when it is done
        self.wheel.twist = dress.skin.shape.twist;
        self.wheel.goal = face.fraction;
        self.wheel.begin(if face.ended { gyre_wheel::Phase::Done } else { gyre_wheel::Phase::Working });
        self.wheel.picked = if face.ended { None } else { Some((self.time / 0.7) as usize % self.wheel.count) };
        self.wheel.step(dt, (self.time * 1.5).sin() * 0.75, (self.time * 1.5).cos() * 0.75);

        let skin = &dress.skin;
        let (ink, paper) = if desk::high_contrast() { desk::system_colours() } else { (skin.page.ink, skin.page.paper) };
        self.key = (text.line(&tr(face.button), crate::text::FALLBACK, 14.0 * s, 620.0, W * s, false)?.w / s + 30.0).clamp(78.0, W * 0.5);
        let b = self.button();
        let hover = self.over(b);
        let c = self.surface.canvas(gpu)?;
        gpu.clear(c, [0.0; 4]);
        let shift = (1.0 - self.slide.x) * (W + PAD * 2.0) * s;
        let show = self.slide.x.clamp(0.0, 1.0);
        let round = |r: D2D_RECT_F, k: f32| D2D1_ROUNDED_RECT { rect: r, radiusX: k, radiusY: k };
        unsafe {
            gpu.d2d.SetTarget(&c.bitmap);
            gpu.d2d.BeginDraw();
            let body = D2D_RECT_F { left: PAD * s + shift, top: PAD * s, right: (PAD + W) * s + shift, bottom: (PAD + H) * s };
            for i in 0..5 {
                let g = (i as f32 * 2.0 + 1.0) * s;
                let shade = gpu.d2d.CreateSolidColorBrush(&rgba([0.0; 3], 0.05 * show), None)?;
                let r = D2D_RECT_F { left: body.left - g, top: body.top - g * 0.6, right: body.right + g, bottom: body.bottom + g };
                gpu.d2d.FillRoundedRectangle(&round(r, 22.0 * s + g), &shade);
            }
            gpu.d2d.FillRoundedRectangle(&round(body, 22.0 * s), &gpu.d2d.CreateSolidColorBrush(&rgba(paper, 1.0), None)?);
            crate::ui::pen(gpu, text, s).rim(crate::ui::area(PAD + shift / s, PAD, W, H), 22.0, 1.0, ink, 0.26 * show, 0.10 * show);
            gpu.d2d.EndDraw(None, None)?;
            gpu.d2d.SetTarget(None);
        }
        let half = 33.0 * s;
        let at = ((PAD + H / 2.0) * s + shift, (PAD + H / 2.0) * s);
        let f = Frame::new(skin, &self.wheel, at, c.size, half * 0.74, self.time + 9.0, Behind::Thumb { half, gone: 0.0 });
        gpu.draw(c, &dress.ps, &f, None, None);

        unsafe {
            gpu.d2d.SetTarget(&c.bitmap);
            gpu.d2d.BeginDraw();
            let x = (PAD + H + 4.0) * s;
            let room = b.left - x - 12.0 * s;
            let font = &skin.page.font;
            let own = match &self.about { About::Message(_) => true, About::Work(j) => face.title == j.title && !j.files.is_empty(), _ => false };
            let t = text.line(&if own { face.title.clone() } else { tr(&face.title).to_string() }, font, 15.5 * s, 600.0, room, false)?;
            let n = text.line(&tr(&face.note), crate::text::FALLBACK, 13.5 * s, 400.0, room, false)?;
            let top = (PAD + H / 2.0) * s - (t.h + n.h + 2.0 * s) / 2.0;
            t.draw(&gpu.d2d, x + shift, top, ink, 1.0);
            n.draw(&gpu.d2d, x + shift, top + t.h + 2.0 * s, ink, 0.78);
            // the key, the same as in every window
            let p = crate::ui::pen(gpu, text, s);
            self.keys.scale = s;
            self.keys.tone = crate::ui::Tone::of(skin);
            self.keys.dt = dt;
            self.keys.input.at = if hover { ((b.left + b.right) / 2.0 / s, b.top / s) } else { (-1.0, -1.0) };
            let a = crate::ui::area((b.left + shift) / s, b.top / s, (b.right - b.left) / s, (b.bottom - b.top) / s);
            self.keys.told.clear();
            self.keys.button(&p, 1, a, face.button, face.ended as i32 as f32, ink, paper);
            gpu.d2d.EndDraw(None, None)?;
            gpu.d2d.SetTarget(None);
            if crate::speak::on() {
                // read out when it comes and when it is done, and not at every percent
                let title = if own { face.title.clone() } else { tr(&face.title).to_string() };
                crate::speak::card(self.hwnd, &format!("{title}, {}", tr(&face.note)), face.ended, &tr(face.button), a, s);
            }
        }
        self.surface.present()
    }
}
