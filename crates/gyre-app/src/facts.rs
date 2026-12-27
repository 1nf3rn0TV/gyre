//! Everything a file says about itself.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::pictures::{fit, Pictures};
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, jobs, shell};
use anyhow::Result;
use gyre_tools::run;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const SHOWN: usize = 40;

type Rows = Vec<(String, String)>;

struct One {
    file: PathBuf,
    rows: Option<Result<Rows, String>>,
    coming: Option<Receiver<Result<Rows, String>>>,
}

pub struct Facts {
    win: Win,
    all: Vec<One>,
    pictures: Pictures,
    scroll: Scroll,
    /// The row that was copied, and how long ago.
    copied: Option<(u32, f32)>,
}

impl Facts {
    pub fn new(gpu: &Gpu, files: Vec<PathBuf>) -> Result<Facts> {
        let win = Win::new(gpu, "File info", (540.0, 620.0), (400.0, 320.0), None, WS_OVERLAPPEDWINDOW, WS_EX_TOPMOST)?;
        let all = files
            .into_iter()
            .take(SHOWN)
            .map(|file| {
                let (s, r) = channel();
                let f = file.clone();
                crate::pictures::later(move || {
                    let never = gyre_tools::CancelToken::new();
                    let _ = s.send(run::facts(&f, "", gyre_tools::Cx { say: &|_| {}, cancel: &never }).map_err(|e| jobs::plain(&e)));
                });
                One { file, rows: None, coming: Some(r) }
            })
            .collect();
        Ok(Facts { win, all, pictures: Pictures::default(), scroll: Scroll::default(), copied: None })
    }
}

impl Panel for Facts {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        for o in &mut self.all {
            if let Some(r) = o.coming.as_ref().and_then(|r| r.try_recv().ok()) {
                (o.rows, o.coming) = (Some(r), None);
            }
        }
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, ink, paper)?;
        let ui = &mut self.win.ui;
        let esc = ui.key(VK_ESCAPE);
        let x = 28.0;
        let foot = 74.0;
        let view = area(0.0, 0.0, w, h - foot);
        let off = ui.scroll(&p, view, &mut self.scroll);
        let mut y = 24.0 - off;
        let top = y;
        let (mut id, mut copy) = (1000, None);
        for o in &self.all {
            let mut tx = x;
            if let Some((b, size)) = self.pictures.file(gpu, &o.file, 256) {
                let a = area(x, y, 84.0, 84.0);
                p.image(&b, fit(a, size), 10.0, 1.0);
                tx += 100.0;
            }
            let name = o.file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let nh = p.say(&name, &page.font, 21.0, 600.0, tx, y + 6.0, w - tx - x, true, ink, 1.0).1;
            let dir = o.file.parent().map(|d| d.display().to_string()).unwrap_or_default();
            let dh = p.say(&dir, FALLBACK, 13.0, 400.0, tx, y + 10.0 + nh, w - tx - x, true, ink, 0.84).1;
            y += (nh + dh + 22.0).max(if tx > x { 100.0 } else { 0.0 });
            match &o.rows {
                None => y += p.say("Reading the file", FALLBACK, 14.0, 400.0, x, y, w - x * 2.0, false, ink, 0.84).1 + 8.0,
                Some(Err(e)) => y += p.say(e, FALLBACK, 14.0, 400.0, x, y, w - x * 2.0, true, ink, 0.92).1 + 8.0,
                Some(Ok(rows)) => {
                    let wide = rows.iter().map(|r| p.wide(&r.0, 14.0, 500.0)).fold(70.0, f32::max).min(w * 0.36);
                    for (k, v) in rows.iter().filter(|r| r.0 != "Name") {
                        id += 2;
                        let vx = x + wide + 18.0;
                        let vh = p.text.line(v, FALLBACK, 14.0 * p.s, 400.0, (w - vx - x) * p.s, true).map_or(18.0, |l| l.h / p.s);
                        let a = area(x - 10.0, y, w - x * 2.0 + 20.0, vh + 11.0);
                        let (over, _, click) = ui.touch(id, a);
                        let g = ui.flow(id, over as i32 as f32, 300.0, 30.0);
                        p.fill(a, 9.0, ink, 0.08 * g);
                        p.say(k, FALLBACK, 14.0, 500.0, x, y + 5.0, wide, false, ink, 0.84);
                        // file names and numbers stay as they are written
                        let said = self.copied.filter(|c| c.0 == id).map_or(0.0, |c| (1.4 - c.1).clamp(0.0, 0.25) * 4.0);
                        if let Ok(l) = p.text.line(v, FALLBACK, 14.0 * p.s, 400.0, (w - vx - x) * p.s, true) {
                            l.draw(p.d, (vx * p.s).round(), ((y + 5.0) * p.s).round(), ink, 1.0 - said);
                        }
                        if said > 0.0 {
                            p.say("Copied", FALLBACK, 14.0, 600.0, vx, y + 5.0, w - vx - x, false, ink, said);
                        }
                        if click {
                            copy = Some((id, v.clone()));
                        }
                        y += vh + 11.0;
                    }
                }
            }
            y += 26.0;
        }
        self.scroll.tall = y - top + 10.0;
        ui.end_scroll(&p);
        if let Some(c) = &mut self.copied {
            c.1 += ui.dt;
        }
        let bw = p.wide("Copy everything", 13.5, 600.0) + 40.0;
        if ui.button(&p, 1, area(w - x - bw, h - 58.0, bw, 38.0), "Copy everything", 1.0, ink, paper) {
            let t = self.all.iter().filter_map(|o| Some(run::show(o.rows.as_ref()?.as_ref().ok()?))).collect::<Vec<_>>().join("\r\n\r\n");
            copy = Some((1, t));
        }
        let hint = if self.copied.is_some_and(|c| c.1 < 1.4) { "Copied" } else { "Click a line to copy it" };
        p.say(hint, FALLBACK, 13.5, 400.0, x, h - 48.0, w - x * 2.0 - bw, false, ink, 0.84);
        self.win.end(gpu)?;
        if let Some((id, t)) = copy {
            shell::copy_text(&t)?;
            self.copied = Some((id, 0.0));
        }
        self.win.lively = self.pictures.busy() || self.all.iter().any(|o| o.coming.is_some()) || self.copied.is_some_and(|c| c.1 < 1.5);
        if esc {
            app::send(app::Event::Closed(self.win.hwnd.0 as isize));
        }
        Ok(())
    }
}
