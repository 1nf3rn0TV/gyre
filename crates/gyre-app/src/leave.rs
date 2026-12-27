//! The window that asks before Gyre is taken off this PC.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, setup, store};
use anyhow::Result;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Leave {
    win: Win,
    keep: bool,
    /// What the modules take, in bytes.
    modules: u64,
    done: Option<Result<(), String>>,
}

impl Leave {
    pub fn new(gpu: &Gpu) -> Result<Leave> {
        let win = Win::new(gpu, "Remove Gyre", (520.0, 330.0), (420.0, 300.0), None, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU, WINDOW_EX_STYLE::default())?;
        Ok(Leave { win, keep: true, modules: setup::weight(&store::modules_dir()), done: None })
    }
}

impl Panel for Leave {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, ink, paper)?;
        let ui = &mut self.win.ui;
        let (x, room) = (32.0, w - 64.0);
        let mut close = ui.key(VK_ESCAPE);
        let title = match &self.done { None => "Remove Gyre?", Some(Ok(())) => "Gyre is gone", Some(Err(_)) => "Not removed" };
        let mut y = 28.0 + p.say(title, &page.font, 30.0, 600.0, x - 1.0, 28.0, room, true, ink, 1.0).1 + 12.0;
        let says = match &self.done {
            None if self.modules > 50_000_000 => format!("The app, its entry in the right click menu and {:.1} GB of modules go. Files you made with Gyre stay where they are.", self.modules as f64 / 1e9),
            None => "The app and its entry in the right click menu go. Files you made with Gyre stay where they are.".into(),
            Some(Ok(())) => "Thank you for trying it.".into(),
            Some(Err(e)) => e.clone(),
        };
        y += p.say(&says, FALLBACK, 14.5, 400.0, x, y, room, true, ink, 0.88).1 + 20.0;
        let foot = h - 70.0;
        if self.done.is_none() {
            p.say("Keep my settings and skins", FALLBACK, 15.0, 600.0, x, y + 6.0, room - 70.0, false, ink, 1.0);
            if ui.switch(&p, 10, area(x, y, room, 34.0), self.keep, ink, paper) { self.keep = !self.keep; }
            if ui.button(&p, 20, area(x, foot, 150.0, 44.0), "Remove", 1.0, ink, paper) {
                self.done = Some(setup::leave(self.keep).map_err(|e| e.to_string()));
            }
            close |= ui.button(&p, 25, area(x + 160.0, foot, 130.0, 44.0), "Keep Gyre", 0.0, ink, paper);
        } else {
            close |= ui.button(&p, 30, area(x, foot, 130.0, 44.0), "Close", 1.0, ink, paper);
        }
        self.win.end(gpu)?;
        if close { app::send(app::Event::Quit); }
        Ok(())
    }
}
