//! A small window for what a tool still has to know: some words, a password, a size, a colour.

use crate::gpu::Gpu;
use crate::jobs::{self, Job};
use crate::look::Dressed;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, desk};
use anyhow::Result;
use gyre_tools::menu::Slice;
use gyre_tools::recipe::{self, Recipe};
use std::path::PathBuf;
use std::sync::Arc;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 460.0;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Password,
    Size,
    Number,
    Colour,
    /// No answer to write, only yes or no.
    Sure,
}

enum Then {
    Run(Slice, Vec<PathBuf>),
    Unlock(Arc<Job>),
}

pub struct Ask {
    win: Win,
    recipe: Recipe,
    then: Then,
    title: String,
    about: String,
    kind: Kind,
    prompt: String,
    field: Field,
    colour: Picker,
    picked: Rgb,
    show: bool,
    wrong: Option<String>,
    shake: f32,
}

/// `?text:Prompt:key` to its three parts.
fn parts(ask: &str) -> (&str, &str) {
    let mut p = ask[1..].splitn(3, ':');
    let kind = p.next().unwrap_or_default();
    (kind, p.next().unwrap_or(match kind { "password" => "Password", "size" => "Largest size, such as 8 MB", "colour" => "Colour", "number" => "How many", _ => "What to write" }))
}

/// Files are asked for with Windows' own window. True when the question was answered.
pub fn file(ask: &str, recipe: &mut Recipe) -> Result<bool> {
    let Some(rest) = ask.strip_prefix("?file") else { return Ok(false) };
    let (exts, title) = rest.trim_start_matches(':').split_once(':').unwrap_or((rest, "Pick a file"));
    let Some(f) = desk::pick_files(&crate::words::tr(title), &exts.split(' ').collect::<Vec<_>>(), false)?.into_iter().next() else { return Ok(false) };
    recipe.answer(ask, &f.display().to_string());
    Ok(true)
}

impl Ask {
    pub fn new(gpu: &Gpu, recipe: Recipe, slice: &Slice, files: Vec<PathBuf>) -> Result<Ask> {
        let about = jobs::title(&files);
        let mut a = Ask::make(gpu, recipe, slice.label.clone(), about, Then::Run(slice.clone(), files))?;
        a.next();
        Ok(a)
    }

    pub fn password(gpu: &Gpu, job: Arc<Job>) -> Result<Ask> {
        let mut a = Ask::make(gpu, Recipe::default(), "This file has a password".into(), job.title.clone(), Then::Unlock(job.clone()))?;
        (a.kind, a.prompt, a.field.hide) = (Kind::Password, "Password".into(), true);
        if !job.password.is_empty() {
            a.wrong = Some("That was not it. Try again".into());
        }
        Ok(a)
    }

    fn make(gpu: &Gpu, recipe: Recipe, title: String, about: String, then: Then) -> Result<Ask> {
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        let mut win = Win::new(gpu, "Gyre", (W, 250.0), (0.0, 0.0), Some(crate::overlay::cursor()), style, WS_EX_TOPMOST)?;
        win.ui.focus = Some(10);
        Ok(Ask { win, recipe, then, title, about, kind: Kind::Text, prompt: String::new(), field: Field::default(), colour: Picker::on([1.0; 3]), picked: [1.0; 3], show: false, wrong: None, shake: 0.0 })
    }

    /// Go to the next question. False when there is none left.
    fn next(&mut self) -> bool {
        let Some(ask) = self.recipe.asks().into_iter().next() else { return false };
        let (kind, prompt) = parts(&ask);
        self.kind = match kind { "password" => Kind::Password, "size" => Kind::Size, "number" => Kind::Number, "colour" => Kind::Colour, "sure" => Kind::Sure, _ => Kind::Text };
        self.prompt = prompt.into();
        self.field = Field::default();
        self.field.hide = self.kind == Kind::Password;
        self.win.ui.focus = (!matches!(self.kind, Kind::Colour | Kind::Sure)).then_some(10);
        (self.wrong, self.show) = (None, false);
        true
    }

    fn go(&mut self) {
        let t = self.field.text.trim().to_string();
        let ok = match self.kind {
            Kind::Colour | Kind::Sure => true,
            Kind::Size => recipe::number(&t).is_some_and(|n| n >= 1000.0),
            Kind::Number => recipe::number(&t).is_some() || t.strip_prefix('-').is_some_and(|t| recipe::number(t).is_some()),
            _ => !t.is_empty(),
        };
        if !ok {
            self.wrong = Some(match self.kind { Kind::Size => "Write a size such as 8 MB", Kind::Number => "Write a number such as 1.5", Kind::Password => "Write the password first", _ => "Write something first" }.into());
            self.shake = 1.0;
            return;
        }
        let answer = match self.kind { Kind::Colour => gyre_skin::hex(self.picked), Kind::Password => self.field.text.clone(), Kind::Sure => "yes".into(), Kind::Size => t.replace(' ', ""), _ => t };
        if let Some(a) = self.recipe.asks().into_iter().next() {
            self.recipe.answer(&a, &answer);
        }
        loop {
            match self.recipe.asks().into_iter().next() {
                Some(a) if a.starts_with("?file") => if !matches!(file(&a, &mut self.recipe), Ok(true)) { break },
                Some(_) => {
                    self.next();
                    return;
                }
                None => {
                    match &self.then {
                        Then::Run(s, f) => app::send(app::Event::Do(Slice { recipe: self.recipe.to_string(), ..s.clone() }, f.clone())),
                        Then::Unlock(j) => app::send(app::Event::Unlock(j.clone(), answer)),
                    }
                    break;
                }
            }
        }
        app::send(app::Event::Closed(self.win.hwnd.0 as isize));
    }
}

impl Panel for Ask {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, _) = self.win.begin(gpu, text, ink, paper)?;
        let ui = &mut self.win.ui;
        let (enter, esc) = (ui.key(VK_RETURN), ui.key(VK_ESCAPE));
        let mut go = enter;
        let x = 28.0;
        let mut y = 22.0;
        y += p.say(&self.title, &page.font, 25.0, 600.0, x, y, w - x * 2.0, true, ink, 1.0).1 + 2.0;
        y += p.say(&self.about, FALLBACK, 13.5, 400.0, x, y, w - x * 2.0, false, ink, 0.86).1 + 18.0;
        self.shake = (self.shake - ui.dt * 2.6).max(0.0);
        let off = if ui.still { 0.0 } else { (self.shake * 26.0).sin() * 7.0 * self.shake };
        if self.kind == Kind::Sure {
            y += p.say(&self.prompt, FALLBACK, 14.5, 400.0, x, y, w - x * 2.0, true, ink, 0.95).1 + 8.0;
        } else if self.kind == Kind::Colour {
            self.colour.chase(self.picked, ui.dt, ui.still);
            p.say(&self.prompt, FALLBACK, 13.5, 500.0, x, y, w - 140.0, false, ink, 0.92);
            let hex = if self.colour.typed.is_empty() { gyre_skin::hex(self.picked) } else { format!("#{}", self.colour.typed) };
            p.say(&hex, "Cascadia Mono, Consolas", 13.0, 400.0, w - x - 118.0, y + 1.0, 70.0, false, ink, 0.86);
            p.fill(area(w - x - 40.0, y - 3.0, 40.0, 24.0), 12.0, self.colour.seen(), 1.0);
            p.ring(area(w - x - 40.0, y - 3.0, 40.0, 24.0), 12.0, 1.2, ink, 0.38);
            y += 32.0;
            if let Some(c) = self.colour.draw(ui, &p, 20, area(x, y, w - x * 2.0, 176.0), 1.0, true) {
                self.picked = c;
            }
            y += 192.0;
        } else {
            p.say(&self.prompt, FALLBACK, 13.5, 500.0, x, y, w - x * 2.0, false, ink, 0.92);
            y += 26.0;
            let eye = if self.kind == Kind::Password { 74.0 } else { 0.0 };
            if ui.field(&p, 10, area(x + off, y, w - x * 2.0 - eye, 46.0), &mut self.field, "", 16.0, ink, paper) {
                self.wrong = None;
            }
            if eye > 0.0 && ui.button(&p, 30, area(w - x - eye + 8.0, y + 4.0, eye - 8.0, 38.0), if self.show { "Hide" } else { "Show" }, 0.0, ink, paper) {
                self.show = !self.show;
                self.field.hide = !self.show;
            }
            y += 56.0;
            if self.kind == Kind::Size {
                let mut bx = x;
                for (i, n) in ["8 MB", "10 MB", "25 MB", "50 MB", "100 MB"].iter().enumerate() {
                    let bw = p.wide(n, 13.5, 600.0) + 28.0;
                    if ui.button(&p, 40 + i as u32, area(bx, y, bw, 32.0), n, 0.0, ink, paper) {
                        self.field.set(n);
                        go = true;
                    }
                    bx += bw + 8.0;
                }
                y += 42.0;
            }
        }
        let told = ui.flow(50, self.wrong.is_some() as i32 as f32, 260.0, 28.0).clamp(0.0, 1.0);
        if let Some(t) = &self.wrong {
            p.say(t, FALLBACK, 13.5, 500.0, x, y, w - x * 2.0, false, ink, told);
        }
        y += 26.0 * told + 10.0;
        // a yes to something that can not be undone says what it does
        let (word, cancel) = (if self.kind == Kind::Sure { self.title.as_str() } else { "Go on" }, "Cancel");
        let (bw, cw) = (p.wide(word, 13.5, 600.0) + 48.0, p.wide(cancel, 13.5, 600.0) + 36.0);
        go |= ui.button(&p, 1, area(w - x - bw, y, bw, 40.0), word, 1.0, ink, paper);
        let stop = ui.button(&p, 3, area(w - x - bw - 10.0 - cw, y, cw, 40.0), cancel, 0.0, ink, paper) || esc;
        y += 40.0 + 24.0;
        self.win.end(gpu)?;
        self.win.fit(W, y);
        if stop {
            app::send(app::Event::Closed(self.win.hwnd.0 as isize));
        } else if go {
            self.go();
            self.win.stir();
        }
        Ok(())
    }
}
