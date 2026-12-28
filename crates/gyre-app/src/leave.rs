//! The window that asks before Gyre is taken off this PC. It looks like the one that put it there.

use crate::gpu::Gpu;
use crate::icons::Icons;
use crate::installer::{rule, signs, turn_wheel, STYLE};
use crate::look::Dressed;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, setup, shell, store, update};
use anyhow::Result;
use gyre_wheel::{Phase, Wheel};
use std::thread::JoinHandle;
use std::time::Instant;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const ROUND: f32 = 134.0;

pub struct Leave {
    win: Win,
    wheel: Wheel,
    last: Instant,
    idle: f32,
    icons: Icons,
    keep: bool,
    /// What the modules take, in bytes.
    modules: u64,
    work: Option<JoinHandle<Result<(), String>>>,
    done: Option<Result<(), String>>,
}

impl Leave {
    pub fn new(gpu: &Gpu) -> Result<Leave> {
        let win = Win::new(gpu, "Remove Gyre", (800.0, 440.0), (0.0, 0.0), None, STYLE, WINDOW_EX_STYLE::default())?;
        Ok(Leave { win, wheel: Wheel::new(8, 0.0), last: Instant::now(), idle: 0.0, icons: Icons::default(), keep: true, modules: setup::weight(&store::modules_dir()), work: None, done: None })
    }
    /// For test pictures.
    pub fn sample(gpu: &Gpu, page: &str) -> Result<Leave> {
        let mut l = Leave::new(gpu)?;
        l.modules = 412_000_000;
        l.done = match page { "gone" => Some(Ok(())), "failed" => Some(Err("Gyre is still running. Quit it from its icon next to the clock, then try again".into())), _ => None };
        if page == "gone" { l.wheel.begin(Phase::Closing); }
        Ok(l)
    }
}

impl Panel for Leave {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    /// The window is closed. What has begun is finished first.
    fn leave(&mut self) {
        if let Some(w) = self.work.take() { let _ = w.join(); }
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let at = (174.0, self.win.surface.size.1 as f32 / self.win.ui.scale / 2.0);
        self.wheel.twist = dress.skin.shape.twist;
        turn_wheel(&mut self.wheel, &self.win.ui, &mut self.idle, dt, at, ROUND);
        if self.work.as_ref().is_some_and(|w| w.is_finished()) {
            let r = self.work.take().and_then(|w| w.join().ok()).unwrap_or_else(|| Err("Something went wrong".into()));
            // once Gyre is gone, its wheel is too
            self.wheel.begin(if r.is_ok() { Phase::Closing } else { Phase::Failed });
            self.done = Some(r);
        }
        self.win.lively = self.work.is_some();
        let (p, w, h) = self.win.begin_round(gpu, text, dress, &self.wheel, ("Gyre", update::HERE), at, ROUND)?;
        signs(&mut self.icons, &p, dress, &self.wheel, at, ROUND);
        let ui = &mut self.win.ui;
        let (x, top) = (354.0, 44.0);
        let room = w - x - 44.0;
        let mut close = ui.key(VK_ESCAPE);
        let title = match &self.done { None if self.work.is_some() => "Removing", None => "Remove Gyre?", Some(Ok(())) => "Gyre is gone", Some(Err(_)) => "Not removed" };
        let y = top + p.say(title, &page.font, 32.0, 600.0, x - 1.0, top, room, true, ink, 1.0).1 + 24.0;
        rule(&p, ui.tone, ink, (x, y, room), self.win.time, ui.still, None);
        let mut y = y + 32.0;
        let says = match &self.done {
            None if self.modules > 50_000_000 => format!("The app, its entry in the right click menu and {:.1} GB of modules go. Files you made with Gyre stay where they are.", self.modules as f64 / 1e9),
            None => "The app and its entry in the right click menu go. Files you made with Gyre stay where they are.".into(),
            Some(Ok(())) => "Thank you for trying it.".into(),
            Some(Err(e)) => e.clone(),
        };
        y += p.say(&says, FALLBACK, 14.5, 400.0, x, y, room, true, ink, 0.88).1 + 20.0;
        let foot = h - 80.0;
        let wide = |t: &str| (p.wide(t, 15.5, 620.0) + 40.0).max(130.0);
        if self.work.is_some() {
            close = false;
        } else if self.done.is_none() {
            p.say("Keep my settings and skins", FALLBACK, 15.0, 600.0, x, y + 6.0, room - 70.0, false, ink, 1.0);
            if ui.switch(&p, 10, area(x, y, room, 34.0), self.keep, ink, paper) { self.keep = !self.keep; }
            let rw = wide("Remove");
            if ui.button(&p, 20, area(x, foot, rw, 46.0), "Remove", 1.0, ink, paper) {
                let keep = self.keep;
                self.work = Some(std::thread::spawn(move || {
                    let _com = shell::Com::new();
                    setup::leave(keep).map_err(|e| e.to_string())
                }));
            }
            close |= ui.button(&p, 25, area(x + rw + 10.0, foot, wide("Keep Gyre"), 46.0), "Keep Gyre", 0.0, ink, paper);
        } else {
            close |= ui.button(&p, 30, area(x, foot, wide("Close"), 46.0), "Close", 1.0, ink, paper);
        }
        self.win.end(gpu)?;
        if close { app::send(app::Event::Quit); }
        Ok(())
    }
}
