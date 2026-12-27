//! Every format a file can become, with a field to search in.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, jobs};
use anyhow::Result;
use gyre_tools::kind::{ext_of, kind_of, native, show};
use gyre_tools::menu::{common, Slice};
use gyre_tools::rare;
use std::path::PathBuf;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Formats {
    win: Win,
    files: Vec<PathBuf>,
    title: String,
    /// Heading and formats under it.
    list: Vec<(&'static str, Vec<&'static str>)>,
    find: Field,
    scroll: Scroll,
}

impl Formats {
    pub fn new(gpu: &Gpu, files: Vec<PathBuf>) -> Result<Formats> {
        let mut win = Win::new(gpu, "Convert to", (620.0, 640.0), (440.0, 360.0), None, WS_OVERLAPPEDWINDOW, WS_EX_TOPMOST)?;
        win.ui.focus = Some(10);
        let (mut own, mut rest) = (vec![], vec![]);
        for t in common(&files) {
            // what works at once comes first
            if files.iter().all(|f| native(kind_of(f), &ext_of(f), t) || rare::ready(&ext_of(f), t)) { own.push(t) } else { rest.push(t) }
        }
        let title = jobs::title(&files);
        Ok(Formats { win, files, title, list: vec![("Ready to use", own), ("With a free module", rest)], find: Field::default(), scroll: Scroll::default() })
    }
}

impl Panel for Formats {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, ink, paper)?;
        let ui = &mut self.win.ui;
        let (enter, esc) = (ui.key(VK_RETURN), ui.key(VK_ESCAPE));
        let x = 28.0;
        let mut y = 20.0;
        y += p.say("Convert to", &page.font, 26.0, 600.0, x, y, w - x * 2.0, false, ink, 1.0).1 + 1.0;
        y += p.say(&self.title, FALLBACK, 13.5, 400.0, x, y, w - x * 2.0, false, ink, 0.86).1 + 14.0;
        if ui.field(&p, 10, area(x, y, w - x * 2.0, 44.0), &mut self.find, "Search, such as HEIC or book", 15.0, ink, paper) {
            self.scroll.to = 0.0;
        }
        y += 58.0;
        let want = self.find.text.trim().to_lowercase();
        let family = |t: &str| rare::of(t).map_or("", |f| f.family);
        let fits = |t: &&str| want.is_empty() || t.contains(want.trim_start_matches('.')) || show(t).to_lowercase().contains(&want) || (want.len() > 2 && family(t).contains(&want)) || (want == "book" && family(t) == "ebook");
        let view = area(x - 8.0, y, w - x * 2.0 + 16.0, h - y - 12.0);
        let off = ui.scroll(&p, view, &mut self.scroll);
        let top = y - off;
        let mut cy = top + 4.0;
        let (mut picked, mut first, mut id) = (None, None, 1000);
        for (head, all) in &self.list {
            let some: Vec<&str> = all.iter().copied().filter(|t| fits(t)).collect();
            if some.is_empty() {
                continue;
            }
            cy += p.say(head, FALLBACK, 13.5, 600.0, x, cy, w - x * 2.0, false, ink, 0.80).1 + 9.0;
            let mut cx = x;
            for t in some {
                first = first.or(Some(t));
                let label = show(t);
                let bw = (p.wide(&label, 13.5, 600.0) + 30.0).max(64.0);
                if cx + bw > w - x {
                    (cx, cy) = (x, cy + 44.0);
                }
                let lit = !want.is_empty() && first == Some(t);
                let solid = ui.flow(id + 50_000, lit as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
                if ui.button(&p, id, area(cx, cy, bw, 36.0), &label, solid, ink, paper) {
                    picked = Some(t);
                }
                cx += bw + 8.0;
                id += 1;
            }
            cy += 60.0;
        }
        if first.is_none() {
            p.say("Nothing with this name. These files can not become that.", FALLBACK, 14.5, 400.0, x, cy + 6.0, w - x * 2.0, true, ink, 0.86);
        }
        self.scroll.tall = cy - top;
        ui.end_scroll(&p);
        self.win.end(gpu)?;
        if enter && !want.is_empty() {
            picked = picked.or(first);
        }
        if let Some(t) = picked {
            app::send(app::Event::Do(Slice { label: show(t), says: format!("to {}", show(t)), recipe: format!("to {t}"), subs: vec![] }, self.files.clone()));
        }
        if picked.is_some() || esc {
            app::send(app::Event::Closed(self.win.hwnd.0 as isize));
        }
        Ok(())
    }
}
