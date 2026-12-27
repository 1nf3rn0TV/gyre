//! The words inside a file, in a form: title, artist, cover, the day a photo was taken.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::pictures::{fit, Pictures};
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, desk, jobs};
use anyhow::Result;
use gyre_tools::menu::Slice;
use gyre_tools::recipe::{Recipe, Step};
use gyre_tools::tags;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Row {
    key: &'static str,
    name: &'static str,
    field: Field,
    was: String,
    /// The files do not agree.
    mixed: bool,
}

pub struct Tagger {
    win: Win,
    slice: Slice,
    rest: Recipe,
    files: Vec<PathBuf>,
    rows: Vec<Row>,
    coming: Option<Receiver<Result<Vec<Row>, String>>>,
    wrong: Option<String>,
    /// A new cover, or none at all.
    cover: Option<Option<PathBuf>>,
    covers: bool,
    pictures: Pictures,
    scroll: Scroll,
}

/// One form for all files: only lines every one of them has.
fn form(files: &[PathBuf]) -> Result<Vec<Row>> {
    let mut out: Vec<Row> = Vec::new();
    for (i, f) in files.iter().take(200).enumerate() {
        let lines = tags::read(f, "")?;
        if i == 0 {
            out = lines.into_iter().map(|l| Row { key: l.key, name: l.name, field: Field::new(&l.value), was: l.value, mixed: false }).collect();
            continue;
        }
        out.retain(|r| lines.iter().any(|l| l.key == r.key));
        for r in &mut out {
            if lines.iter().any(|l| l.key == r.key && l.value != r.was) { (r.mixed, r.was, r.field) = (true, String::new(), Field::default()); }
        }
    }
    Ok(out)
}

impl Tagger {
    pub fn new(gpu: &Gpu, files: Vec<PathBuf>, slice: &Slice, rest: Recipe) -> Result<Tagger> {
        let covers = files.iter().all(|f| tags::covers(f));
        let win = Win::new(gpu, "Info", (620.0, if covers { 640.0 } else { 470.0 }), (460.0, 420.0), None, WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0))?;
        let (s, r) = channel();
        let list = files.clone();
        std::thread::spawn(move || {
            let _com = crate::shell::Com::new();
            let _ = s.send(form(&list).map_err(|e| jobs::plain(&e)));
            app::wake();
        });
        Ok(Tagger { win, slice: slice.clone(), rest, files, rows: vec![], coming: Some(r), wrong: None, cover: None, covers, pictures: Pictures::default(), scroll: Scroll::default() })
    }

    fn step(&self) -> Option<Step> {
        let mut args: Vec<String> = self.rows.iter().filter(|r| r.field.text.trim() != r.was.trim()).map(|r| format!("{}={}", r.key, r.field.text.trim())).collect();
        if let Some(c) = &self.cover { args.push(format!("cover={}", c.as_ref().map_or("none".into(), |c| c.display().to_string()))); }
        (!args.is_empty()).then(|| Step { verb: "info".into(), args })
    }
}

impl Panel for Tagger {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }
    fn files(&mut self, files: Vec<PathBuf>) {
        if let Some(f) = files.into_iter().find(|f| self.covers && gyre_tools::kind::kind_of(f) == gyre_tools::kind::Kind::Image) { self.cover = Some(Some(f)); }
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        if let Some(r) = self.coming.as_ref().and_then(|r| r.try_recv().ok()) {
            self.coming = None;
            match r { Ok(v) => { self.rows = v; self.win.ui.focus = Some(100); if let Some(r) = self.rows.first_mut() { r.field.all(); } } Err(e) => self.wrong = Some(e) }
        }
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, ink, paper)?;
        let ui = &mut self.win.ui;
        let (enter, esc) = (ui.key(VK_RETURN), ui.key(VK_ESCAPE));
        let (x, foot) = (28.0, 76.0);
        let view = area(0.0, 0.0, w, h - foot);
        let off = ui.scroll(&p, view, &mut self.scroll);
        let mut y = 22.0 - off;
        let top = y;
        let name = jobs::title(&self.files);
        y += p.say(&name, &page.font, 24.0, 600.0, x, y, w - x * 2.0, false, ink, 1.0).1 + 16.0;
        let mut pick = false;
        if self.covers {
            let side = 132.0;
            let a = area(x, y, side, side);
            p.fill(a, 12.0, ink, 0.08);
            let seen: Option<&Path> = match &self.cover { None => self.files.first().map(PathBuf::as_path), Some(c) => c.as_deref() };
            match seen.and_then(|f| self.pictures.file(gpu, f, 300)) {
                Some((b, size)) => p.image(&b, fit(a, size), 12.0, 1.0),
                None => p.mid("No cover", 13.5, 500.0, a.x + side / 2.0, a.y + side / 2.0, ink, 0.86),
            }
            let bx = x + side + 16.0;
            pick = ui.button(&p, 20, area(bx, y + 8.0, p.wide("Pick a cover", 13.5, 600.0) + 34.0, 36.0), "Pick a cover", 0.0, ink, paper);
            if !matches!(self.cover, Some(None)) && ui.button(&p, 24, area(bx, y + 52.0, p.wide("No cover", 13.5, 600.0) + 34.0, 36.0), "No cover", 0.0, ink, paper) { self.cover = Some(None); }
            p.say("You can also drop a picture here", FALLBACK, 13.0, 400.0, bx, y + 102.0, w - bx - x, false, ink, 0.84);
            y += side + 22.0;
        }
        if self.coming.is_some() { p.say("Reading the file", FALLBACK, 14.0, 400.0, x, y, w - x * 2.0, false, ink, 0.86); }
        let wide = self.rows.iter().map(|r| p.wide(r.name, 14.0, 500.0)).fold(60.0, f32::max) + 18.0;
        for (i, r) in self.rows.iter_mut().enumerate() {
            p.say(r.name, FALLBACK, 14.0, 500.0, x, y + 12.0, wide, false, ink, 0.92);
            ui.field(&p, 100 + i as u32, area(x + wide, y, w - x * 2.0 - wide, 42.0), &mut r.field, if r.mixed { "Not the same in every file" } else if r.key == "taken" { "2026-12-27 18:30" } else { "" }, 15.0, ink, paper);
            y += 52.0;
        }
        self.scroll.tall = y - top + 16.0;
        ui.end_scroll(&p);
        let (a, b, c) = ("Save", "Save a copy", "Cancel");
        let ws = [a, b, c].map(|t| p.wide(t, 14.0, 600.0) + 40.0);
        let mut bx = w - x - ws[0];
        let save = ui.button(&p, 1, area(bx, h - 58.0, ws[0], 40.0), a, 1.0, ink, paper) || enter;
        bx -= ws[1] + 10.0;
        let copy = ui.button(&p, 5, area(bx, h - 58.0, ws[1], 40.0), b, 0.0, ink, paper);
        bx -= ws[2] + 10.0;
        let stop = ui.button(&p, 9, area(bx, h - 58.0, ws[2], 40.0), c, 0.0, ink, paper) || esc;
        if let Some(t) = &self.wrong { p.say(t, FALLBACK, 13.5, 500.0, x, h - 48.0, bx - x - 12.0, false, ink, 0.95); }
        self.win.end(gpu)?;
        self.win.lively = self.coming.is_some() || self.pictures.busy();
        if pick {
            if let Some(f) = desk::pick_files("Pick a cover", &["jpg", "jpeg", "png", "webp"], false)?.into_iter().next() { self.cover = Some(Some(f)); }
            self.win.stir();
        }
        if stop {
            app::send(app::Event::Closed(self.win.hwnd.0 as isize));
        } else if save || copy {
            match self.step() {
                Some(s) => {
                    let mut r = Recipe(vec![s]);
                    r.0.extend(self.rest.0.clone());
                    app::send(app::Event::Watch(jobs::start_over(r, &self.slice.says, self.files.clone(), save)));
                    app::send(app::Event::Closed(self.win.hwnd.0 as isize));
                }
                None => { self.wrong = Some("Nothing was changed".into()); self.win.stir(); }
            }
        }
        Ok(())
    }
}
