//! A small window that keeps files at hand, and a list of what was made with an Undo for each.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::pictures::{fit, Pictures};
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, jobs, shell, store};
use anyhow::Result;
use std::path::PathBuf;
use std::time::SystemTime;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const ROW: f32 = 58.0;

pub struct Shelf {
    win: Win,
    files: Vec<PathBuf>,
    picked: Vec<PathBuf>,
    recent: bool,
    pictures: Pictures,
    scroll: Scroll,
    /// Where the button went down, and on which files.
    grip: Option<((f32, f32), Vec<PathBuf>)>,
    note: Option<(String, f32)>,
    checked: f32,
}

fn list() -> PathBuf {
    store::home().join("shelf.txt")
}

impl Shelf {
    pub fn new(gpu: &Gpu, recent: bool) -> Result<Shelf> {
        let at = {
            let (r, s) = crate::overlay::screen_at(crate::overlay::cursor());
            (r.right - (200.0 * s) as i32, r.bottom - (290.0 * s) as i32)
        };
        let win = Win::new(gpu, "Shelf", (360.0, 500.0), (300.0, 280.0), Some(at), WS_OVERLAPPEDWINDOW & !WS_MAXIMIZEBOX, WS_EX_TOPMOST)?;
        let files = std::fs::read_to_string(list()).unwrap_or_default().lines().map(PathBuf::from).filter(|f| f.exists()).collect();
        Ok(Shelf { win, files, picked: vec![], recent, pictures: Pictures::default(), scroll: Scroll::default(), grip: None, note: None, checked: 0.0 })
    }

    pub fn add(&mut self, files: Vec<PathBuf>) {
        for f in files {
            if !self.files.contains(&f) {
                self.files.push(f);
            }
        }
        self.recent = false;
        self.scroll.to = f32::MAX;
        self.keep();
        self.win.stir();
    }

    fn keep(&self) {
        let t = self.files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join("\n");
        let _ = store::write(&list(), &t);
    }
}

/// How long ago, in words.
fn ago(t: SystemTime) -> String {
    match t.elapsed().map_or(0, |d| d.as_secs()) {
        0..=59 => "just now".into(),
        s @ 60..=3599 => format!("{} min ago", s / 60),
        s => format!("{} h ago", s / 3600),
    }
}

impl Panel for Shelf {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }
    fn files(&mut self, files: Vec<PathBuf>) {
        self.add(files);
    }
    fn shelf(&mut self) -> Option<&mut Shelf> {
        Some(self)
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, dress)?;
        let ui = &mut self.win.ui;
        let esc = ui.key(VK_ESCAPE);
        self.checked += ui.dt;
        if self.checked > 1.0 {
            self.checked = 0.0;
            let n = self.files.len();
            self.files.retain(|f| f.exists());
            if n != self.files.len() {
                self.picked.retain(|f| f.exists());
                let t = self.files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join("\n");
                let _ = store::write(&list(), &t);
            }
        }
        let x = 18.0;
        if let Some(i) = ui.segments(&p, 40, x, 14.0, 36.0, &["Shelf", "Recent"], self.recent as usize, ink, paper, Some(w - x * 2.0)).1 {
            self.recent = i == 1;
            self.scroll = Scroll::default();
        }
        let foot = if self.recent || self.files.is_empty() { 14.0 } else { 66.0 };
        let view = area(6.0, 60.0, w - 12.0, h - 60.0 - foot);
        let off = ui.scroll(&p, view, &mut self.scroll);
        let mut y = 64.0 - off;
        let top = y;
        let (mut remove, mut undo, mut wheel, mut show) = (None, None, None, None);
        if self.recent {
            let past = jobs::past();
            for (i, e) in &past {
                let id = 2000 + *i as u32 * 10;
                let made: Vec<PathBuf> = e.made.iter().chain(e.moved.iter().map(|m| &m.1)).filter(|f| f.exists()).cloned().collect();
                let a = area(x - 8.0, y, w - x * 2.0 + 16.0, ROW);
                let bw = p.wide("Undo", 13.5, 600.0) + 28.0;
                let (over, _, click) = ui.touch(id, area(a.x, a.y, a.w - bw - 12.0, a.h));
                let g = ui.flow(id, over as i32 as f32, 300.0, 30.0);
                p.fill(a, 14.0, ink, 0.08 * g);
                let mut tx = x;
                if let Some((b, size)) = made.first().and_then(|f| self.pictures.file(gpu, f, 96)) {
                    p.image(&b, fit(area(x, y + 8.0, 42.0, 42.0), size), 6.0, 1.0);
                }
                tx += 54.0;
                p.say(&e.label, FALLBACK, 14.0, 600.0, tx, y + 10.0, w - tx - bw - 26.0, false, ink, if e.undone { 0.6 } else { 1.0 });
                p.say(&ago(e.when), FALLBACK, 13.0, 400.0, tx, y + 31.0, w - tx - bw - 26.0, false, ink, 0.84);
                if e.undone {
                    p.mid("Undone", 13.5, 500.0, a.x + a.w - 8.0 - bw / 2.0, y + ROW / 2.0, ink, 0.75);
                } else if ui.button(&p, id + 1, area(a.x + a.w - bw - 8.0, y + 12.0, bw, 34.0), "Undo", 0.0, ink, paper) {
                    undo = Some(*i);
                }
                if ui.input.hit && over && !made.is_empty() {
                    self.grip = Some((ui.input.at, made.clone()));
                }
                if click {
                    show = made.first().cloned();
                }
                y += ROW + 4.0;
            }
            if past.is_empty() {
                p.say("Everything Gyre makes shows up here, with an Undo.", FALLBACK, 14.5, 400.0, x, y + 6.0, w - x * 2.0, true, ink, 0.86);
            }
        } else {
            for (i, f) in self.files.iter().enumerate() {
                let id = 100_000 + i as u32 * 10;
                let a = area(x - 8.0, y, w - x * 2.0 + 16.0, ROW);
                let cross = area(a.x + a.w - 40.0, y + 13.0, 32.0, 32.0);
                let name = f.file_name().unwrap_or(f.as_os_str()).to_string_lossy();
                let out = ui.off(id + 1, cross, "Remove", &name);
                let (over, _, click) = ui.touch(id, a);
                let on = self.picked.contains(f);
                ui.is(crate::speak::Kind::Switch(on));
                let g = ui.flow(id, (over || [ui.held, ui.ring].contains(&Some(id + 1)) || cross.has(ui.input.at)) as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
                let t = ui.flow(id + 2, on as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
                p.fill(a, 14.0, ink, 0.07 * g + 0.13 * t);
                if let Some((b, size)) = self.pictures.file(gpu, f, 96) {
                    p.image(&b, fit(area(x, y + 8.0, 42.0, 42.0), size), 6.0, 1.0);
                }
                let tx = x + 54.0;
                p.name(&name, FALLBACK, 14.0, 600.0, tx, y + 10.0, w - tx - 58.0, false, ink, 1.0);
                let about = if f.is_dir() { "Folder".into() } else { gyre_tools::size(f.metadata().map_or(0, |m| m.len())) };
                p.say(&about, FALLBACK, 13.0, 400.0, tx, y + 31.0, w - tx - 58.0, false, ink, 0.84);
                p.cross(cross.x + 16.0, cross.y + 16.0, 5.0, ink, g);
                if ui.input.hit && over {
                    self.grip = Some((ui.input.at, if on { self.picked.clone() } else { vec![f.clone()] }));
                }
                if over && ui.input.other {
                    wheel = Some(if on { self.picked.clone() } else { vec![f.clone()] });
                }
                if out {
                    remove = Some(f.clone());
                } else if click {
                    if on { self.picked.retain(|p| p != f) } else { self.picked.push(f.clone()) }
                }
                y += ROW + 4.0;
            }
            if self.files.is_empty() {
                p.say("Drop files here and take them out again anywhere, one by one or all together.", FALLBACK, 14.5, 400.0, x, y + 6.0, w - x * 2.0, true, ink, 0.86);
            }
        }
        self.scroll.tall = y - top + 10.0;
        ui.end_scroll(&p);
        let mut clear = false;
        if !self.recent && !self.files.is_empty() {
            let some = if self.picked.is_empty() { self.files.clone() } else { self.picked.clone() };
            let label = if self.picked.is_empty() { "Open the wheel for all".to_string() } else { format!("Open the wheel for {}", some.len()) };
            let cw = p.wide("Clear all", 13.5, 600.0) + 32.0;
            let b = area(x, h - 54.0, w - x * 2.0 - cw - 8.0, 40.0);
            if ui.button(&p, 1, b, &label, 1.0, ink, paper) {
                wheel = Some(some.clone());
            }
            if b.has(ui.input.at) && ui.input.hit {
                self.grip = Some((ui.input.at, some));
            }
            clear = ui.button(&p, 3, area(w - x - cw, h - 54.0, cw, 40.0), "Clear all", 0.0, ink, paper);
        }
        if let Some((t, age)) = &mut self.note {
            *age += ui.dt;
            let o = (3.4 - *age).clamp(0.0, 0.3) / 0.3;
            let nh = p.text.line(t, FALLBACK, 13.5 * p.s, 500.0, (w - 60.0) * p.s, true).map_or(18.0, |l| l.h / p.s);
            let a = area(x, h - foot - nh - 30.0, w - x * 2.0, nh + 22.0);
            p.fill(a, 14.0, ink, 0.94 * o);
            p.say(t, FALLBACK, 13.5, 500.0, x + 14.0, a.y + 11.0, w - 60.0, true, paper, o);
        }
        // a few pixels tell a drag from a click
        let far = self.grip.as_ref().is_some_and(|g| (g.0 .0 - ui.input.at.0).hypot(g.0 .1 - ui.input.at.1) > 6.0);
        let mut drag = None;
        if far && ui.input.down {
            drag = self.grip.take().map(|g| g.1);
            ui.held = None;
        } else if !ui.input.down {
            self.grip = None;
        }
        self.win.end(gpu)?;
        let me = self.win.hwnd.0 as isize;
        if let Some(f) = drag {
            app::send(app::Event::DragOut(me, f));
        }
        if let Some(f) = remove {
            self.files.retain(|x| *x != f);
            self.picked.retain(|x| *x != f);
            self.keep();
        }
        if clear {
            self.files.clear();
            self.picked.clear();
            self.keep();
        }
        if let Some(i) = undo {
            self.note = Some((jobs::undo(i).map_or_else(|e| jobs::plain(&e), |t| format!("Undone: {t}")), 0.0));
        }
        if let Some(f) = show {
            shell::reveal(&f);
        }
        if let Some(f) = wheel {
            app::send(app::Event::Wheel(f));
        }
        self.note = self.note.take().filter(|n| n.1 < 3.4);
        self.win.lively = self.pictures.busy() || self.note.is_some();
        if esc {
            app::send(app::Event::Closed(me));
        }
        Ok(())
    }
}
