//! New names for many files, seen before anything changes.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, jobs, sound};
use anyhow::Result;
use gyre_tools::names::{self, Case, Plan};
use gyre_tools::recipe::Step;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::SystemTime;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CASES: [&str; 4] = ["As it is", "small", "LARGE", "Each Word"];
const PARTS: [(&str, &str); 6] = [("Name", "{name}"), ("Number", "{n}"), ("Date", "{date}"), ("Time", "{time}"), ("Year", "{year}"), ("Folder", "{folder}")];

/// What `rename "{date} {name}" small` asks for.
pub fn read(s: &Step) -> Option<Plan> {
    let pattern = s.args.first()?.clone();
    let case = if s.has("small") { Case::Small } else if s.has("large") { Case::Large } else if s.has("title") { Case::Title } else { Case::Keep };
    Some(Plan { pattern, from: 1, case, ..Default::default() })
}

/// Rename now, in a way that can be undone.
pub fn go(files: &[PathBuf], new: &[String]) -> Result<jobs::Finished> {
    let moved = names::apply(files, new)?;
    let note = if let [(_, b)] = &moved[..] { b.file_name().unwrap_or_default().to_string_lossy().into_owned() } else { format!("{} files", moved.len()) };
    let now = moved.iter().map(|m| m.1.clone()).collect();
    jobs::remember(jobs::Past { label: format!("{}, renamed", jobs::title(files)), made: vec![], binned: vec![], moved, when: SystemTime::now(), undone: false });
    Ok(jobs::Finished { title: "Renamed".into(), note, files: now })
}

pub struct Rename {
    win: Win,
    files: Vec<PathBuf>,
    name: Field,
    find: Field,
    with: Field,
    from: Field,
    case: usize,
    /// The plan that is worked on or shown, and the names it gives.
    asked: Option<Plan>,
    coming: Option<Receiver<Vec<String>>>,
    new: Vec<String>,
    scroll: Scroll,
    wrong: Option<String>,
}

impl Rename {
    pub fn new(gpu: &Gpu, files: Vec<PathBuf>) -> Result<Rename> {
        let mut win = Win::new(gpu, "Rename", (680.0, 700.0), (560.0, 520.0), None, WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0))?;
        win.ui.focus = Some(10);
        let mut name = Field::new(if files.len() > 1 { "{name} {n}" } else { "{name}" });
        name.all();
        Ok(Rename { win, files, name, find: Field::default(), with: Field::default(), from: Field::new("1"), case: 0, asked: None, coming: None, new: vec![], scroll: Scroll::default(), wrong: None })
    }

    fn plan(&self) -> Plan {
        Plan { pattern: self.name.text.clone(), find: self.find.text.clone(), with: self.with.text.clone(), from: self.from.text.trim().parse().unwrap_or(1), case: [Case::Keep, Case::Small, Case::Large, Case::Title][self.case] }
    }
}

impl Panel for Rename {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }
    fn files(&mut self, files: Vec<PathBuf>) {
        for f in files { if !self.files.contains(&f) { self.files.push(f); } }
        self.asked = None;
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        if let Some(n) = self.coming.as_ref().and_then(|r| r.try_recv().ok()) { (self.new, self.coming) = (n, None); }
        let want = self.plan();
        if self.coming.is_none() && self.asked.as_ref() != Some(&want) {
            let (s, r) = channel();
            let (f, p) = (self.files.clone(), want.clone());
            std::thread::spawn(move || { let _ = s.send(names::plan(&f, &p)); app::wake(); });
            (self.asked, self.coming, self.wrong) = (Some(want), Some(r), None);
        }
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, dress)?;
        let ui = &mut self.win.ui;
        let (enter, esc) = (ui.key(VK_RETURN), ui.key(VK_ESCAPE));
        let (x, room) = (28.0, w - 56.0);
        let title = if self.files.len() == 1 { "New name".to_string() } else { format!("Rename {} files", self.files.len()) };
        let mut y = 22.0 + p.say(&title, &page.font, 26.0, 600.0, x, 22.0, room, false, ink, 1.0).1 + 14.0;
        ui.field(&p, 10, area(x, y, room, 46.0), &mut self.name, "{name}", 16.0, ink, paper);
        ui.called("New name");
        y += 56.0;
        let mut bx = x;
        for (i, (label, part)) in PARTS.iter().enumerate() {
            let bw = p.wide(label, 13.5, 600.0) + 26.0;
            if ui.button(&p, 20 + i as u32 * 4, area(bx, y, bw, 32.0), label, 0.0, ink, paper) {
                self.name.insert(part);
                ui.focus = Some(10);
            }
            bx += bw + 7.0;
        }
        y += 50.0;
        let half = (room - 12.0) / 2.0;
        p.say("Look for", FALLBACK, 13.5, 500.0, x, y, half, false, ink, 0.9);
        p.say("Write instead", FALLBACK, 13.5, 500.0, x + half + 12.0, y, half, false, ink, 0.9);
        y += 24.0;
        ui.field(&p, 50, area(x, y, half, 42.0), &mut self.find, "", 15.0, ink, paper);
        ui.field(&p, 51, area(x + half + 12.0, y, half, 42.0), &mut self.with, "", 15.0, ink, paper);
        y += 58.0;
        let (cw, picked) = ui.segments(&p, 60, x, y, 38.0, &CASES, self.case, ink, paper, None);
        if let Some(i) = picked { self.case = i; }
        if self.files.len() > 1 {
            let nw = 78.0;
            let lw = p.wide("First number", 13.5, 500.0);
            if x + cw + 24.0 + lw + 10.0 + nw < w - x {
                p.say("First number", FALLBACK, 13.5, 500.0, w - x - nw - 10.0 - lw, y + 10.0, lw + 6.0, false, ink, 0.9);
                ui.field(&p, 52, area(w - x - nw, y - 1.0, nw, 40.0), &mut self.from, "1", 15.0, ink, paper);
            }
        }
        y += 54.0;
        // what it will look like
        let foot = 76.0;
        let view = area(0.0, y, w, h - foot - y);
        let off = ui.scroll(&p, view, &mut self.scroll);
        let row = 30.0;
        let first = (off / row).floor().max(0.0) as usize;
        let mut same = 0;
        for (i, f) in self.files.iter().enumerate() {
            let old = f.file_name().unwrap_or_default().to_string_lossy();
            let new = self.new.get(i).map_or("", String::as_str);
            if new == old { same += 1; }
            if i < first || i as f32 * row > off + view.h { continue; }
            let ry = y + 8.0 + i as f32 * row - off;
            p.name(&old, FALLBACK, 14.0, 400.0, x, ry, half - 12.0, false, ink, if new == old { 0.9 } else { 0.72 });
            let g = ui.flow(100_000 + i as u32, (new != old && !new.is_empty()) as i32 as f32, 240.0, 26.0).clamp(0.0, 1.0);
            if new.is_empty() && !self.new.is_empty() {
                p.say("This name can not be used", FALLBACK, 14.0, 600.0, x + half + 12.0, ry, half, false, ink, 0.95);
            } else if g > 0.01 {
                p.name(new, FALLBACK, 14.0, 600.0, x + half + 12.0 + 8.0 * (1.0 - g), ry, half, false, ink, g);
            }
        }
        self.scroll.tall = self.files.len() as f32 * row + 20.0;
        ui.end_scroll(&p);
        let can = self.coming.is_none() && same < self.files.len() && !self.new.is_empty() && self.new.iter().all(|n| !n.is_empty());
        let (bw, cw) = (p.wide("Rename", 14.0, 600.0) + 52.0, p.wide("Cancel", 14.0, 600.0) + 38.0);
        let go = ui.button(&p, 1, area(w - x - bw, h - 58.0, bw, 40.0), "Rename", 1.0, ink, paper) || enter;
        let stop = ui.button(&p, 5, area(w - x - bw - 10.0 - cw, h - 58.0, cw, 40.0), "Cancel", 0.0, ink, paper) || esc;
        let hint = self.wrong.clone().unwrap_or_else(|| "You can undo it later".into());
        p.say(&hint, FALLBACK, 13.5, 400.0, x, h - 48.0, room - bw - cw - 24.0, false, ink, 0.86);
        self.win.end(gpu)?;
        self.win.lively = self.coming.is_some();
        if stop {
            app::send(app::Event::Closed(self.win.hwnd.0 as isize));
        } else if go && can {
            match self::go(&self.files, &self.new) {
                Ok(d) => {
                    sound::play(sound::Tone::Done);
                    app::send(app::Event::Tell(d.title, d.note));
                    app::send(app::Event::Closed(self.win.hwnd.0 as isize));
                }
                Err(e) => self.wrong = Some(jobs::plain(&e)),
            }
            self.win.stir();
        }
        Ok(())
    }
}
