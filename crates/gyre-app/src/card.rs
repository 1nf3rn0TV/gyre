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
/// How long it takes to come in and to go, in seconds.
const IN: f32 = 0.55;
const OUT: f32 = 0.30;

/// Quick at first, with a long soft end.
fn settle(u: f32) -> f32 {
    1.0 - (1.0 - u.clamp(0.0, 1.0)).powi(4)
}
/// Slow at first, then away.
fn go(u: f32) -> f32 {
    u.clamp(0.0, 1.0).powi(3)
}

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
    /// Its place, counted from the bottom. It glides there.
    pub row: usize,
    high: Spring,
    /// The part of its screen that windows may use.
    area: RECT,
    wheel: Wheel,
    /// Since when it comes in. Nothing before its first picture is on the screen.
    came: Option<Instant>,
    /// Since when it goes, and how far outside it was then.
    left: Option<(Instant, f32)>,
    /// The key on it.
    keys: crate::ui::Ui,
    place: (i32, i32),
    scale: f32,
    time: f32,
    last: Instant,
    /// Seconds since the work ended, not counting while the pointer is on the card.
    ended: f32,
    /// How fast that time goes, from 0 to 1: it slows down softly when the pointer comes.
    pace: f32,
    /// The line at the bottom: how much there is of it, and whether it shows.
    line: (Spring, Spring),
    leaving: bool,
    /// How wide the button is. Some languages need more room.
    key: f32,
    pub gone: bool,
}

pub fn size(scale: f32) -> (i32, i32) {
    (((W + PAD * 2.0) * scale) as i32, ((H + PAD * 2.0) * scale) as i32)
}

/// Where the window of the card in this row is.
fn place(area: RECT, scale: f32, row: f32) -> (i32, i32) {
    let (w, h) = size(scale);
    let step = (h - (PAD * scale) as i32) as f32;
    (area.right - w - (6.0 * scale) as i32, area.bottom - (step * (row + 1.0)).round() as i32 - (6.0 * scale) as i32)
}

/// How many cards are under this one: those that came before it, on the same screen, and are not on their way out.
pub fn row(all: &[Card], i: usize) -> usize {
    all[..i].iter().filter(|c| !c.leaves() && c.beside(&all[i])).count()
}

impl Card {
    /// `row` counts cards from the bottom.
    pub fn new(gpu: &Gpu, hwnd: HWND, about: About, row: usize) -> Result<Card> {
        let (area, scale) = screen_at(cursor());
        let (w, h) = size(scale);
        let place = place(area, scale, row as f32);
        let surface = Surface::new(gpu, hwnd, w as u32, h as u32)?;
        // tests put nothing on the screen
        let show = if cfg!(test) { SWP_NOACTIVATE } else { SWP_NOACTIVATE | SWP_SHOWWINDOW };
        unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), place.0, place.1, w, h, show)? };
        let mut wheel = Wheel::new(6, 0.0);
        wheel.still = no_motion();
        Ok(Card { hwnd, surface, about, row, high: Spring::at(row as f32), area, wheel, came: None, left: None, keys: crate::ui::Ui::new(scale), place, scale, time: 0.0, last: Instant::now(), ended: 0.0, pace: 0.0, line: Default::default(), key: 78.0, leaving: false, gone: false })
    }

    /// Be in this row without gliding there.
    pub fn stand(&mut self, row: usize) {
        (self.row, self.high) = (row, Spring::at(row as f32));
        self.settle_down(0.0);
    }
    /// Those above can have its place: it is on its way out.
    pub fn leaves(&self) -> bool {
        self.left.is_some_and(|(t, _)| t.elapsed().as_secs_f32() > OUT * 0.55)
    }
    /// On the same screen, so they stand on each other.
    pub fn beside(&self, o: &Card) -> bool {
        self.area == o.area
    }
    /// It says this already. Then it stays a while longer, and there is no second one.
    pub fn repeats(&mut self, title: &str, note: &str) -> bool {
        let same = !self.leaving && matches!(&self.about, About::Say(a, b) if a == title && b == note);
        if same { self.ended = 0.0; }
        same
    }

    /// 0 is at its place, 1 is outside.
    fn out(&self) -> f32 {
        let since = |t: Instant| t.elapsed().as_secs_f32();
        match (self.came, self.left) {
            (_, Some((t, from))) => from + (1.0 - from) * go(since(t) / OUT),
            (Some(_), None) if self.wheel.still => 0.0,
            (Some(t), None) => 1.0 - settle(since(t) / IN),
            _ => 1.0,
        }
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
                update::State::Restarting => Face { title: update::RESTART_TITLE.into(), note: update::RESTART_NOTE.into(), button: "", ended: false, fraction: 0.0, waits: true },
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

    fn restarting(&self) -> bool {
        matches!(self.about, About::Update) && matches!(update::state(), update::State::Restarting)
    }

    pub fn click(&mut self) {
        if self.restarting() { return; }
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
        if self.restarting() { return; }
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
        matches!(self.about, About::Update) && !self.leaving
    }
    /// Nothing is lost when this card goes: the next start shows it again.
    pub fn can_go(&self) -> bool {
        matches!(self.about, About::Update | About::Message(_))
    }

    /// Pressed with the right button: go away. Work goes on.
    pub fn dismiss(&mut self) {
        if self.restarting() { return; }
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
        // making the first picture takes a moment, and that is no part of the way in
        let dt = if self.came.is_some() { self.last.elapsed().as_secs_f32().min(0.05) } else { 0.0 };
        self.last = Instant::now();
        self.time += dt * dress.skin.number("speed");
        if let About::Work(job) = &self.about {
            match job.look(|s| s.end.clone()) {
                // the module is here: now the work
                Some(Ok(_)) if job.then.is_some() => {
                    if let Some(t) = &job.then {
                        self.about = About::Work(jobs::again(t, &t.password));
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
        let runs = face.ended && !face.waits && !self.over(whole);
        self.pace += (runs as i32 as f32 - self.pace) * (1.0 - (-dt * 9.0).exp());
        self.ended += dt * self.pace;
        if self.ended > STAYS {
            self.leaving = true;
        }
        self.settle_down(dt);
        // the line at the bottom: how far the work is, and then how long the card stays. It looks ahead as far as it is behind
        let (all, ahead) = if face.ended { (1.0 - self.ended / STAYS, self.pace / STAYS) } else { (face.fraction, 0.0) };
        for _ in 0..4 {
            self.line.0.step(all - ahead * 20.0 / 100.0, 100.0, 20.0, dt / 4.0);
            self.line.1.step(!(face.ended && face.waits) as i32 as f32, 120.0, 22.0, dt / 4.0);
        }
        if self.came.is_none() { self.line = (Spring::at(all), Spring::at(!(face.ended && face.waits) as i32 as f32)); }
        if self.leaving && self.left.is_none() {
            let from = self.out();
            self.left = Some((Instant::now(), from));
            let far = self.surface.size.0 as f32;
            if !self.wheel.still { self.surface.slide((from * far, far), (1.0 - from * 0.6, 0.0), OUT, go)?; }
        }
        if self.left.is_some_and(|(t, _)| self.wheel.still || t.elapsed().as_secs_f32() > OUT) {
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
        self.key = if face.button.is_empty() {
            0.0
        } else {
            (text.line(&tr(face.button), crate::text::FALLBACK, 14.0 * s, 620.0, W * s, false)?.w / s + 30.0).clamp(78.0, W * 0.5)
        };
        let b = self.button();
        let hover = self.over(b);
        let c = self.surface.canvas(gpu)?;
        gpu.clear(c, [0.0; 4]);
        let round = |r: D2D_RECT_F, k: f32| D2D1_ROUNDED_RECT { rect: r, radiusX: k, radiusY: k };
        unsafe {
            gpu.d2d.SetTarget(&c.bitmap);
            gpu.d2d.BeginDraw();
            let body = D2D_RECT_F { left: PAD * s, top: PAD * s, right: (PAD + W) * s, bottom: (PAD + H) * s };
            for i in 0..5 {
                let g = (i as f32 * 2.0 + 1.0) * s;
                let shade = gpu.d2d.CreateSolidColorBrush(&rgba([0.0; 3], 0.05), None)?;
                let r = D2D_RECT_F { left: body.left - g, top: body.top - g * 0.6, right: body.right + g, bottom: body.bottom + g };
                gpu.d2d.FillRoundedRectangle(&round(r, 22.0 * s + g), &shade);
            }
            gpu.d2d.FillRoundedRectangle(&round(body, 22.0 * s), &gpu.d2d.CreateSolidColorBrush(&rgba(paper, 1.0), None)?);
            crate::ui::pen(gpu, text, s).rim(crate::ui::area(PAD, PAD, W, H), 22.0, 1.0, ink, 0.26, 0.10);
            gpu.d2d.EndDraw(None, None)?;
            gpu.d2d.SetTarget(None);
        }
        let half = 33.0 * s;
        let at = ((PAD + H / 2.0) * s, (PAD + H / 2.0) * s);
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
            t.draw(&gpu.d2d, x, top, ink, 1.0);
            n.draw(&gpu.d2d, x, top + t.h + 2.0 * s, ink, 0.78);
            let p = crate::ui::pen(gpu, text, s);
            self.keys.tone = crate::ui::Tone::of(skin);
            let (all, seen) = (self.line.0.x.clamp(0.0, 1.0), self.line.1.x.clamp(0.0, 1.0));
            if seen > 0.01 {
                let (x, y, w) = (PAD + 20.0, PAD + H - 8.5, W - 40.0);
                p.veil(crate::ui::area(x, y, w, 3.0 * seen), 0.0, 0.0);
                p.fill(crate::ui::area(x, y, w, 3.0), 1.5, ink, 0.12);
                if face.button.is_empty() {
                    self.keys.activity(&p, crate::ui::area(x, y, w, 3.0), self.came.map_or(0.0, |t| t.elapsed().as_secs_f32()));
                } else if all > 0.002 {
                    self.keys.filled(&p, crate::ui::area(x, y, w * all, 3.0));
                }
                p.lift();
            }
            // the key, the same as in every window
            self.keys.scale = s;
            self.keys.dt = dt;
            self.keys.input.at = if hover { ((b.left + b.right) / 2.0 / s, b.top / s) } else { (-1.0, -1.0) };
            let a = crate::ui::area(b.left / s, b.top / s, (b.right - b.left) / s, (b.bottom - b.top) / s);
            self.keys.told.clear();
            if !face.button.is_empty() { self.keys.button(&p, 1, a, face.button, face.ended as i32 as f32, ink, paper); }
            gpu.d2d.EndDraw(None, None)?;
            gpu.d2d.SetTarget(None);
            if crate::speak::on() {
                // read out when it comes and when it is done, and not at every percent
                let title = if own { face.title.clone() } else { tr(&face.title).to_string() };
                crate::speak::card(self.hwnd, &format!("{title}, {}", tr(&face.note)), face.ended, &tr(face.button), a, s);
            }
        }
        if self.came.is_some() { return self.surface.present(); }
        // everything slow is behind it now, so it comes in without a halt
        if !self.wheel.still { self.surface.slide((self.surface.size.0 as f32, 0.0), (0.0, 1.0), IN, settle)?; }
        self.surface.present()?;
        (self.came, self.last) = (Some(Instant::now()), Instant::now());
        Ok(())
    }

    /// Glide to the row it belongs to, when one below it went away.
    fn settle_down(&mut self, dt: f32) {
        let to = self.row as f32;
        if self.wheel.still { self.high = Spring::at(to); } else { for _ in 0..4 { self.high.step(to, 210.0, 27.0, dt / 4.0); } }
        if (self.high.x - to).abs() < 0.002 && self.high.v.abs() < 0.01 { self.high = Spring::at(to); }
        let at = place(self.area, self.scale, self.high.x);
        if at == self.place { return; }
        self.place = at;
        let _ = unsafe { SetWindowPos(self.hwnd, None, at.0, at.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Cards stand on each other. When one goes, those above it glide down, and it is outside before they are there.
    /// `GYRE_LOOK=<folder>` keeps pictures of them.
    #[test]
    fn cards_drop_down_when_one_goes() {
        let gpu = Gpu::new().unwrap();
        let text = Text::new().unwrap();
        let dress = crate::shot::test_dress(&gpu).unwrap();
        let card = |t: &str| Card::new(&gpu, crate::app::floating_for_tests(), About::Say(t.into(), "is up to date".into()), 0).unwrap();
        let mut all = vec![card("One"), card("Two"), card("Three")];
        for i in 0..3 { let r = row(&all, i); all[i].stand(r); }
        // The first present can take longer than the whole entrance on a software GPU.
        // Start measuring after all three surfaces have actually presented a frame.
        for c in &mut all {
            c.wheel.still = false;
            c.frame(&gpu, &text, &dress).unwrap();
        }
        let run = |all: &mut Vec<Card>, secs: f32| {
            let t = Instant::now();
            let mut tops = vec![];
            while t.elapsed().as_secs_f32() < secs || tops.len() < 60 {
                for i in 0..all.len() {
                    all[i].ended = 0.0;
                    all[i].row = row(all, i);
                    all[i].frame(&gpu, &text, &dress).unwrap();
                }
                all.retain(|c| !c.gone);
                tops.push(all.last().unwrap().place.1);
                std::thread::sleep(Duration::from_millis(6));
            }
            tops
        };
        let top = |c: &Card| { let mut r = RECT::default(); unsafe { GetWindowRect(c.hwnd, &mut r).unwrap() }; r.top };
        run(&mut all, 0.7);
        let before: Vec<i32> = all.iter().map(top).collect();
        assert!(before[0] > before[1] && before[1] > before[2]);
        assert!(all.iter().all(|c| c.out() < 0.001), "they are not all in");
        if let Ok(d) = std::env::var("GYRE_LOOK") {
            let (px, w, h) = gpu.read(&all[0].surface.texture().unwrap()).unwrap();
            let img = image::RgbaImage::from_fn(w, h, |x, y| { let p = &px[((y * w + x) * 4) as usize..][..4]; let on = |v: u8| (v as f32 + 200.0 * (1.0 - p[3] as f32 / 255.0)).min(255.0) as u8; image::Rgba([on(p[2]), on(p[1]), on(p[0]), 255]) });
            img.save(std::path::Path::new(&d).join("card.png")).unwrap();
        }
        // time stands still for the test, so only the first one goes
        for c in &mut all { c.ended = 0.0; }
        all[0].dismiss();
        let way = run(&mut all, 0.9);
        assert_eq!(all.len(), 2);
        assert_eq!(all.iter().map(top).collect::<Vec<_>>(), before[..2], "they did not drop");
        assert!(way.windows(2).all(|w| w[1] >= w[0] - 1), "it went up on the way down");
        let biggest = way.windows(2).map(|w| w[1] - w[0]).max().unwrap();
        assert!(biggest < (before[0] - before[1]) / 3, "it jumped {biggest} pixels");
        // the same words again make no second card, and other words do
        assert!(all[0].repeats("Two", "is up to date") && !all[0].repeats("Two", "is new"));
        for c in all { let h = c.hwnd; drop(c); unsafe { DestroyWindow(h).unwrap() }; }
    }

    #[test]
    fn it_comes_fast_and_ends_softly() {
        assert_eq!((settle(0.0), settle(1.0), go(0.0), go(1.0)), (0.0, 1.0, 0.0, 1.0));
        assert!(settle(0.25) > 0.6 && settle(0.9) > 0.999 && go(0.5) < 0.2);
    }
}
