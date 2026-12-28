//! Many pictures in one, laid out by hand.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::marks::hex;
use crate::pictures::{fit, later};
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, desk, jobs};
use anyhow::Result;
use gyre_tools::menu::Slice;
use gyre_tools::paint::{self, Board};
use gyre_tools::recipe::{Recipe, Step};
use image::DynamicImage;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const HOWS: [(&str, &str); 5] = [("Filled", "tiles"), ("Whole", "grid"), ("In a row", "side"), ("In a column", "stack"), ("Contact sheet", "sheet")];
const SHAPES: [(&str, f32); 6] = [("1:1", 1.0), ("4:5", 0.8), ("9:16", 9.0 / 16.0), ("16:9", 16.0 / 9.0), ("3:2", 1.5), ("2:3", 2.0 / 3.0)];
const CELL: f32 = 72.0;

struct One {
    /// Stays the same when the order changes.
    id: u32,
    file: PathBuf,
    small: Option<Arc<DynamicImage>>,
    picture: Option<(ID2D1Bitmap1, (f32, f32))>,
    failed: bool,
}

type Coming = Receiver<(u32, Option<DynamicImage>)>;

pub struct Collage {
    win: Win,
    slice: Slice,
    rest: Recipe,
    all: Vec<One>,
    next: u32,
    coming: Vec<Coming>,
    board: Board,
    how: usize,
    shape: usize,
    clear: bool,
    back: Picker,
    shown: Option<(ID2D1Bitmap1, (f32, f32))>,
    work: Option<Receiver<Option<Ready>>>,
    drawn: Option<(Vec<u32>, Board)>,
    drag: Option<(u32, f32, bool)>,
    slide: Scroll,
    side: Scroll,
    copy: crate::clip::CopyKey,
}

impl Collage {
    pub fn new(gpu: &Gpu, files: Vec<PathBuf>, slice: &Slice, rest: Recipe) -> Result<Collage> {
        let win = Win::new(gpu, "Collage", (1060.0, 740.0), (820.0, 540.0), None, WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0))?;
        let mut c = Collage { win, slice: slice.clone(), rest, all: vec![], next: 0, coming: vec![], board: Board { how: "tiles".into(), gap: 8.0, wide: 1100.0, ..Board::default() }, how: 0, shape: 0, clear: false, back: Picker::on([1.0; 3]), shown: None, work: None, drawn: None, drag: None, slide: Scroll::default(), side: Scroll::default(), copy: Default::default() };
        c.add(files);
        Ok(c)
    }

    fn add(&mut self, files: Vec<PathBuf>) {
        for f in files.into_iter().filter(|f| gyre_tools::kind::kind_of(f) == gyre_tools::kind::Kind::Image) {
            let id = self.next;
            self.next += 1;
            let (s, r) = channel();
            let from = f.clone();
            later(move || {
                let never = gyre_tools::CancelToken::new();
                let img = gyre_tools::run::open_picture(&from, gyre_tools::Cx { say: &|_| {}, cancel: &never }).ok();
                let _ = s.send((id, img.map(|i| if i.width().max(i.height()) > 720 { i.thumbnail(720, 720) } else { i })));
            });
            self.coming.push(r);
            self.all.push(One { id, file: f, small: None, picture: None, failed: false });
        }
    }

    fn board(&self) -> Board {
        Board { how: HOWS[self.how].1.into(), shape: matches!(self.how, 0 | 1).then_some(SHAPES[self.shape].1), back: if self.clear { "clear".into() } else { hex(from_hsv(self.back.hsv)) }, ..self.board.clone() }
    }
}

impl Panel for Collage {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }
    fn files(&mut self, files: Vec<PathBuf>) {
        self.add(files);
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        for i in (0..self.coming.len()).rev() {
            if let Ok((id, img)) = self.coming[i].try_recv() {
                self.coming.remove(i);
                if let Some(o) = self.all.iter_mut().find(|o| o.id == id) {
                    o.failed = img.is_none();
                    if let Some(img) = img {
                        let t = img.thumbnail(180, 180).to_rgba8();
                        o.picture = bitmap(&gpu.d2d, &t).ok().map(|b| (b, (t.width() as f32, t.height() as f32)));
                        o.small = Some(Arc::new(img));
                    }
                }
            }
        }
        if let Some(r) = self.work.as_ref().and_then(|r| r.try_recv().ok()) {
            self.work = None;
            self.shown = r.and_then(|i| Some((i.bitmap(&gpu.d2d).ok()?, (i.size.0 as f32, i.size.1 as f32))));
        }
        let want = (self.all.iter().filter(|o| o.small.is_some()).map(|o| o.id).collect::<Vec<_>>(), self.board());
        if self.work.is_none() && !want.0.is_empty() && self.drawn.as_ref() != Some(&want) {
            let (s, r) = channel();
            let imgs: Vec<_> = self.all.iter().filter_map(|o| o.small.clone()).collect();
            let names: Vec<String> = self.all.iter().filter(|o| o.small.is_some()).map(|o| jobs::title(std::slice::from_ref(&o.file))).collect();
            let b = want.1.clone();
            later(move || {
                let imgs: Vec<DynamicImage> = imgs.iter().map(|i| (**i).clone()).collect();
                let _ = s.send(paint::together(&imgs, &names, &b).ok().map(|i| if i.width().max(i.height()) > 2000 { i.thumbnail(2000, 2000) } else { i }.to_rgba8()).map(|i| Ready::from(&i)));
            });
            self.work = Some(r);
            self.drawn = Some(want);
        }

        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, dress)?;
        let right = 292.0;
        let list = area(16.0, h - CELL - 24.0, w - right - 32.0, CELL + 12.0);
        let view = area(16.0, 14.0, w - right - 32.0, list.y - 26.0);
        p.glass(view, 18.0, ink, paper, 1.0);
        match &self.shown {
            Some((b, size)) => p.image(b, fit(view.grow(-18.0), *size), 0.0, 1.0),
            None => { let m = view.mid(); p.mid(if self.all.is_empty() { "Drop pictures here" } else { "Opening" }, 15.0, 500.0, m.0, m.1, ink, 0.86) }
        }

        // the order, from left to right
        let ui = &mut self.win.ui;
        let step = CELL + 10.0;
        self.slide.tall = self.all.len() as f32 * step + step;
        if list.has(ui.input.at) && ui.input.turn != 0.0 { self.slide.to -= notch(std::mem::take(&mut ui.input.turn), list.w); }
        self.slide.to = self.slide.to.clamp(0.0, (self.slide.tall - list.w).max(0.0));
        glide(&mut self.slide.at, self.slide.to, ui.dt, ui.still);
        let off = self.slide.at.x;
        p.veil_across(area(list.x, list.y - 6.0, list.w, list.h + 12.0));
        ui.clip = Some(list);
        let (mut remove, mut swap) = (None, None);
        let mut draw = |ui: &mut Ui, i: usize, o: &One, drag: &mut Option<(u32, f32, bool)>| {
            let held = drag.filter(|d| d.0 == o.id && d.2);
            let gx = ui.flow(10_000 + o.id * 4, i as f32 * step, 260.0, 30.0);
            let lift = ui.flow(10_001 + o.id * 4, held.is_some() as i32 as f32, 300.0, 28.0);
            let x = held.map_or(list.x - off + gx, |d| ui.input.at.0 - d.1);
            let a = area(x, list.y + 6.0 - lift * 4.0, CELL, CELL);
            let cross = area(a.x + CELL - 24.0, a.y + 2.0, 22.0, 22.0);
            let called = o.file.file_name().unwrap_or_default().to_string_lossy();
            let out = ui.off(10_002 + o.id * 4, cross, "Remove", &called);
            let (over, mine, _) = ui.touch(10_003 + o.id * 4, a);
            ui.tile(10_000);
            ui.named(&called);
            let by = ui.carried(10_003 + o.id * 4, 0);
            if by != 0 { swap = Some((i, (i as i32 + by).clamp(0, self.all.len() as i32 - 1) as usize)); }
            let g = ui.flow(50_000 + o.id * 4, (over || cross.has(ui.input.at)) as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            p.fill(a, 12.0, ink, 0.09 + 0.06 * g);
            match &o.picture {
                Some((b, s)) => p.image(b, fit(a.grow(-5.0), *s), 6.0, 1.0),
                None => { let m = a.mid(); p.mid(if o.failed { "Broken" } else { "..." }, 12.0, 500.0, m.0, m.1, ink, 0.8) }
            }
            if g > 0.02 {
                p.dot(cross.x + 11.0, cross.y + 11.0, 10.0, [0.0; 3], 0.66 * g);
                p.cross(cross.x + 11.0, cross.y + 11.0, 3.6, [1.0; 3], g);
            }
            if out { remove = Some(i); }
            if mine && ui.input.hit { *drag = Some((o.id, ui.input.at.0 - a.x, false)); }
            if let Some(d) = drag.as_mut().filter(|d| d.0 == o.id) {
                if !d.2 && (ui.input.at.0 - d.1 - a.x).abs() > 4.0 { d.2 = true; }
                if d.2 {
                    let to = (((ui.input.at.0 - d.1 - list.x + off) / step).round().max(0.0) as usize).min(self.all.len() - 1);
                    if to != i { swap = Some((i, to)); }
                }
            }
        };
        let held = self.drag.map(|d| d.0);
        for (i, o) in self.all.iter().enumerate().filter(|o| Some(o.1.id) != held) { draw(ui, i, o, &mut self.drag); }
        for (i, o) in self.all.iter().enumerate().filter(|o| Some(o.1.id) == held) { draw(ui, i, o, &mut self.drag); }
        let plus = area(list.x - off + ui.flow(9_999, self.all.len() as f32 * step, 260.0, 30.0), list.y + 6.0, CELL, CELL);
        let add = ui.button(&p, 9_000, plus.grow(-12.0), "", 0.0, ink, paper);
        ui.called("Add pictures");
        let m = plus.mid();
        p.line((m.0 - 7.0, m.1), (m.0 + 7.0, m.1), 1.8, ink, 1.0);
        p.line((m.0, m.1 - 7.0), (m.0, m.1 + 7.0), 1.8, ink, 1.0);
        ui.clip = None;
        p.lift();
        if !ui.input.down { self.drag = None; }

        // settings
        let (x, sw) = (w - right + 4.0, right - 26.0);
        p.say("Collage", &page.font, 24.0, 600.0, x, 16.0, sw, false, ink, 1.0);
        let v = area(x - 10.0, 56.0, sw + 20.0, h - 56.0 - 150.0);
        let mut s = self.side.clone();
        let mut y = 62.0 - ui.scroll(&p, v, &mut s);
        let top = y;
        let (ch, i) = ui.choice(&p, 100, (x, y, sw), &HOWS.map(|h| h.0), self.how, ink, paper);
        if let Some(i) = i { self.how = i; }
        y += ch + 16.0;
        if matches!(self.how, 0 | 1) {
            y += p.say("Shape", FALLBACK, 13.5, 600.0, x, y, sw, false, ink, 0.92).1 + 6.0;
            let (ch, i) = ui.choice(&p, 120, (x, y, sw), &SHAPES.map(|h| h.0), self.shape, ink, paper);
            if let Some(i) = i { self.shape = i; }
            y += ch + 16.0;
        }
        if self.how != 4 {
            let b = &mut self.board;
            ui.slide(&p, 140, (x, y, sw), "Room between them", &format!("{:.0}", b.gap), &mut b.gap, (0.0, 60.0, 1.0), ink);
            y += 58.0;
            ui.slide(&p, 144, (x, y, sw), "Round corners", &format!("{:.0}", b.round), &mut b.round, (0.0, 120.0, 1.0), ink);
            y += 62.0;
        }
        p.say("Clear background", FALLBACK, 14.0, 600.0, x, y + 8.0, sw - 60.0, false, ink, 0.92);
        if ui.switch(&p, 150, area(x, y, sw, 36.0), self.clear, ink, paper) { self.clear = !self.clear; }
        y += 50.0;
        if !self.clear {
            y += p.say("Background", FALLBACK, 13.5, 600.0, x, y, sw, false, ink, 0.92).1 + 8.0;
            let (dt, still) = (ui.dt, ui.still);
            self.back.chase(from_hsv(self.back.hsv), dt, still);
            self.back.draw(ui, &p, 160, area(x, y, sw, 170.0), 1.0, true);
            y += 186.0;
        }
        s.tall = y - top + 10.0;
        self.side = s;
        ui.end_scroll(&p);
        let ready = self.all.len() > 1;
        let solid = ui.flow(80, if ready { 1.0 } else { 0.25 }, 260.0, 30.0).clamp(0.0, 1.0);
        let save = (ui.button(&p, 81, area(x, h - 144.0, sw, 40.0), "Save", solid, ink, paper) || ui.key(VK_RETURN)) && ready;
        let keys = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 && ui.key(VK_C) && !self.copy.lively();
        let copy = (self.copy.draw(&p, ui, 87, area(x, h - 98.0, sw, 40.0), ready, ink, paper) || keys) && ready;
        let close = ui.button(&p, 83, area(x, h - 52.0, sw, 38.0), "Cancel", 0.0, ink, paper) || ui.key(VK_ESCAPE);
        let moving = self.back.moving();
        self.win.end(gpu)?;
        if let Some(i) = remove { self.all.remove(i); self.drag = None; }
        if let Some((a, b)) = swap { let o = self.all.remove(a); self.all.insert(b, o); }
        if add { if let Ok(f) = desk::pick_files("Add pictures", &["png", "jpg", "jpeg", "webp", "avif", "heic", "bmp", "gif", "tif", "svg"], true) { self.add(f); } }
        if self.all.is_empty() { self.shown = None; }
        self.win.lively = self.copy.lively() || !self.coming.is_empty() || self.work.is_some() || moving;
        if save || copy {
            let b = self.board();
            let mut args = vec![b.how.clone(), format!("gap={:.0}", b.gap), format!("round={:.0}", b.round), format!("back={}", b.back)];
            args.extend(b.shape.map(|s| format!("shape={s:.4}:1")));
            let mut r = Recipe(vec![Step { verb: "together".into(), args }]);
            let files = self.all.iter().map(|o| o.file.clone()).collect();
            if copy { self.copy.start(r, &self.rest, &self.slice, "Put together", files); return Ok(()); }
            r.0.extend(self.rest.0.clone());
            app::send(app::Event::Do(Slice { recipe: r.to_string(), says: "Put together".into(), ..self.slice.clone() }, files));
        }
        if save || close { app::send(app::Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}
