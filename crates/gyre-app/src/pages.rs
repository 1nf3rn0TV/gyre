//! The pages of a PDF on a table: move, turn, take out.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::pictures::{fit, Pictures};
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, jobs};
use anyhow::{Context, Result};
use gyre_tools::menu::Slice;
use gyre_tools::pdf::Book;
use gyre_tools::recipe::Recipe;
use gyre_tools::run::step_of;
use std::path::PathBuf;
use std::sync::Arc;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 148.0;
const H: f32 = 196.0;
const GAP: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Leaf {
    /// Its place in the file, from 0. Copies have an id of their own.
    page: usize,
    id: u32,
    turn: u8,
}

pub struct Pages {
    win: Win,
    file: PathBuf,
    slice: Slice,
    rest: Recipe,
    book: Arc<Book>,
    leaves: Vec<Leaf>,
    next: u32,
    past: Vec<Vec<Leaf>>,
    picked: Vec<u32>,
    last: Option<usize>,
    small: Pictures,
    scroll: Scroll,
    /// What is dragged, from where, and whether it has moved.
    drag: Option<(u32, (f32, f32), bool)>,
    /// The leaf that goes when the button is let go without a drag.
    into: Option<usize>,
}

/// 1,2,3,7 as "1-3,7".
fn list(v: &[usize]) -> String {
    let mut out: Vec<(usize, usize)> = vec![];
    for p in v {
        match out.last_mut() {
            Some(l) if l.1 + 1 == *p => l.1 = *p,
            _ => out.push((*p, *p)),
        }
    }
    out.iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(",")
}

/// The steps that make this order out of a file with `n` pages.
fn steps(leaves: &[Leaf], n: usize) -> Recipe {
    let order: Vec<usize> = leaves.iter().map(|l| l.page + 1).collect();
    let mut v = vec![];
    if order != (1..=n).collect::<Vec<_>>() { v.push(step_of("pages", &["order", &list(&order)])); }
    for (turn, name) in [(1, "right"), (2, "half"), (3, "left")] {
        let which: Vec<usize> = leaves.iter().enumerate().filter(|l| l.1.turn == turn).map(|l| l.0 + 1).collect();
        if !which.is_empty() { v.push(step_of("rotate", &[name, &list(&which)])); }
    }
    Recipe(v)
}

impl Pages {
    pub fn new(gpu: &Gpu, files: Vec<PathBuf>, slice: &Slice, rest: Recipe) -> Result<Pages> {
        let file = files.into_iter().next().context("There are no files")?;
        let book = Arc::new(Book::open(&file, "")?);
        let leaves: Vec<Leaf> = (0..book.count()).map(|i| Leaf { page: i, id: i as u32, turn: 0 }).collect();
        let win = Win::new(gpu, &format!("Pages of {}", jobs::title(std::slice::from_ref(&file))), (1040.0, 740.0), (720.0, 480.0), None, WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0))?;
        Ok(Pages { win, file, slice: slice.clone(), rest, book, next: leaves.len() as u32, leaves, past: vec![], picked: vec![], last: None, small: Pictures::default(), scroll: Scroll::default(), drag: None, into: None })
    }

    fn remember(&mut self) {
        self.past.push(self.leaves.clone());
    }
}

impl Panel for Pages {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, ink, paper)?;
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        let ui = &mut self.win.ui;
        let view = area(8.0, 8.0, w - 16.0, h - 84.0);
        let cols = (((view.w - 8.0) / (W + GAP)) as usize).max(1);
        let left = view.x + (view.w - cols as f32 * (W + GAP) + GAP) / 2.0;
        self.scroll.tall = self.leaves.len().div_ceil(cols) as f32 * (H + GAP) + 20.0;
        let mut s = self.scroll.clone();
        // near the edge a drag moves the table
        if self.drag.is_some_and(|d| d.2) {
            let y = ui.input.at.1;
            if y < view.y + 40.0 { s.to -= ui.dt * 700.0 } else if y > view.y + view.h - 40.0 { s.to += ui.dt * 700.0 }
        }
        let off = ui.scroll(&p, view, &mut s);
        self.scroll = s;
        let place = |i: usize| (left + (i % cols) as f32 * (W + GAP), view.y + 12.0 + (i / cols) as f32 * (H + GAP));
        let mut clicked = None;
        let carried = self.drag.filter(|d| d.2).map(|_| self.picked.clone()).unwrap_or_default();
        let n = self.leaves.len();
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|i| carried.contains(&self.leaves[*i].id));
        let mut nth = 0;
        for i in order {
            let l = self.leaves[i];
            let held = carried.contains(&l.id);
            let to = place(i);
            let (gx, gy) = (ui.flow(100_000 + l.id * 8, to.0, 240.0, 30.0), ui.flow(100_001 + l.id * 8, to.1, 240.0, 30.0));
            let lift = ui.flow(100_002 + l.id * 8, held as i32 as f32, 300.0, 28.0).clamp(0.0, 1.0);
            let mut a = area(gx, gy - off, W, H);
            if held {
                let k = nth.min(4) as f32 * 7.0;
                nth += 1;
                let m = ui.input.at;
                a = area(a.x + (m.0 - W / 2.0 + k - a.x) * lift, a.y + (m.1 - H / 2.0 + k - a.y) * lift, W, H);
            }
            if a.y > view.y + view.h || a.y + a.h < view.y { continue; }
            let (over, mine, click) = ui.touch(100_003 + l.id * 8, a);
            let on = self.picked.contains(&l.id);
            let t = ui.flow(100_004 + l.id * 8, on as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            let g = ui.flow(100_005 + l.id * 8, over as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            p.fill(a, 14.0, if held { mix(paper, ink, 0.16) } else { ink }, if held { 1.0 } else { 0.05 + 0.05 * g + 0.12 * t });
            if t > 0.01 { p.ring(area(a.x + 1.0, a.y + 1.0, a.w - 2.0, a.h - 2.0), 13.0, 2.0, ink, t); }
            let inside = area(a.x + 12.0, a.y + 12.0, W - 24.0, H - 46.0);
            let (book, k) = (self.book.clone(), l.page);
            if let Some((b, size)) = self.small.get(gpu, &format!("{k}"), move || book.small(k, 260).ok().map(|i| i.to_rgba8())) {
                turned(&p, &b, inside, size, ui.flow(100_006 + l.id * 8, l.turn as f32, 220.0, 26.0));
            }
            p.mid(&(l.page + 1).to_string(), 13.5, 600.0, a.x + W / 2.0, a.y + H - 17.0, ink, 0.92);
            if mine && ui.input.hit { self.drag = Some((l.id, ui.input.at, false)); }
            if click && self.drag.is_none_or(|d| !d.2) { clicked = Some(i); }
        }
        // where they would go
        if let Some(d) = &mut self.drag {
            if !d.2 && (ui.input.at.0 - d.1 .0).hypot(ui.input.at.1 - d.1 .1) > 6.0 {
                d.2 = true;
                if !self.picked.contains(&d.0) { self.picked = vec![d.0]; }
            }
            if d.2 {
                let (mx, my) = (ui.input.at.0 - left, ui.input.at.1 - view.y - 12.0 + off);
                let col = ((mx / (W + GAP)).max(0.0) + 0.5) as usize;
                self.into = Some(((my / (H + GAP)).max(0.0) as usize * cols + col.min(cols)).min(n));
            }
        }
        let mut dropped = None;
        if let (Some(d), Some(i)) = (self.drag.filter(|d| d.2), self.into) {
            let (c, r) = if i % cols == 0 && i > 0 && ui.input.at.0 > left + W { (cols, i / cols - 1) } else { (i % cols, i / cols) };
            let x = ui.flow(5, left + c as f32 * (W + GAP) - GAP / 2.0, 500.0, 40.0);
            let y = ui.flow(6, view.y + 12.0 + r as f32 * (H + GAP), 500.0, 40.0);
            p.fill(area(x - 2.0, y - off, 4.0, H), 2.0, ink, 1.0);
            if !ui.input.down { dropped = Some((i, d.0)); }
        }
        if !ui.input.down { self.drag = None; }
        ui.end_scroll(&p);

        let y = h - 58.0;
        let some = !self.picked.is_empty();
        let mut x = 20.0;
        let mut act = 0;
        let mut put = |ui: &mut Ui, id: u32, name: &str, on: bool| {
            let bw = p.wide(name, 13.5, 600.0) + 32.0;
            let t = ui.flow(id + 5, on as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
            let hit = t > 0.05 && ui.button(&p, id, area(x, y, bw, 40.0), name, 0.0, mix(paper, ink, t), paper);
            x += bw + 8.0;
            hit && on
        };
        if put(ui, 10, "Turn left", some) { act = 1; }
        if put(ui, 20, "Turn right", some) { act = 2; }
        if put(ui, 30, "Copy", some) { act = 3; }
        if put(ui, 40, "Take out", some) { act = 4; }
        if put(ui, 50, "Undo", !self.past.is_empty()) { act = 5; }
        let done = steps(&self.leaves, self.book.count());
        let ready = !done.0.is_empty() && !self.leaves.is_empty();
        let solid = ui.flow(80, if ready { 1.0 } else { 0.25 }, 260.0, 30.0).clamp(0.0, 1.0);
        let mut save = ui.button(&p, 81, area(w - 140.0, y, 120.0, 40.0), "Save", solid, ink, paper);
        let mut close = ui.button(&p, 83, area(w - 256.0, y, 108.0, 40.0), "Cancel", 0.0, ink, paper);
        let note = if some { format!("{} picked", self.picked.len()) } else { "Click to pick, drag to move".into() };
        if x + 24.0 + p.wide(&note, 13.0, 500.0) < w - 270.0 { p.say(&note, FALLBACK, 13.0, 500.0, x + 8.0, y + 11.0, 260.0, false, ink, 0.8); }
        for k in ui.input.keys.clone() {
            match VIRTUAL_KEY(k) {
                VK_DELETE | VK_BACK => act = 4,
                VK_Z if ctrl => act = 5,
                VK_A if ctrl => self.picked = self.leaves.iter().map(|l| l.id).collect(),
                VK_D if ctrl => act = 3,
                VK_LEFT if ctrl => act = 1,
                VK_RIGHT if ctrl => act = 2,
                VK_RETURN => save = true,
                VK_ESCAPE => if some { self.picked.clear() } else { close = true },
                _ => {}
            }
        }
        self.win.end(gpu)?;
        if let Some(i) = clicked {
            let id = self.leaves[i].id;
            match self.last.filter(|_| shift) {
                Some(from) => for l in &self.leaves[from.min(i)..=from.max(i).min(n - 1)] { if !self.picked.contains(&l.id) { self.picked.push(l.id); } },
                None if self.picked.contains(&id) => self.picked.retain(|p| *p != id),
                None => self.picked.push(id),
            }
            self.last = Some(i);
        }
        if let Some((i, _)) = dropped {
            let before = self.leaves.clone();
            let (mine, mut others): (Vec<Leaf>, Vec<Leaf>) = self.leaves.iter().partition(|l| self.picked.contains(&l.id));
            let at = self.leaves[..i.min(n)].iter().filter(|l| !self.picked.contains(&l.id)).count();
            others.splice(at..at, mine);
            if others != before { self.remember(); self.leaves = others; }
            self.into = None;
        }
        if act == 5 {
            if let Some(v) = self.past.pop() { self.leaves = v; }
        } else if act > 0 && !self.picked.is_empty() {
            self.remember();
            match act {
                1 | 2 => for l in self.leaves.iter_mut().filter(|l| self.picked.contains(&l.id)) { l.turn = (l.turn + if act == 2 { 1 } else { 3 }) % 4; },
                3 => {
                    let mut out = vec![];
                    for l in &self.leaves {
                        out.push(*l);
                        if self.picked.contains(&l.id) { out.push(Leaf { id: self.next, ..*l }); self.next += 1; }
                    }
                    self.leaves = out;
                }
                _ => { self.leaves.retain(|l| !self.picked.contains(&l.id)); self.picked.clear(); self.last = None; }
            }
        }
        self.picked.retain(|p| self.leaves.iter().any(|l| l.id == *p));
        self.win.lively = self.small.busy() || self.drag.is_some();
        if save && ready {
            let mut r = done;
            r.0.extend(self.rest.0.clone());
            app::send(app::Event::Do(Slice { recipe: r.to_string(), says: "Pages changed".into(), ..self.slice.clone() }, vec![self.file.clone()]));
            close = true;
        }
        if close { app::send(app::Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}

/// A page that turns around its middle.
fn turned(p: &Pen, b: &windows::Win32::Graphics::Direct2D::ID2D1Bitmap1, inside: Area, size: (f32, f32), turn: f32) {
    use windows_numerics::{Matrix3x2, Vector2};
    let side = (turn * std::f32::consts::FRAC_PI_2).sin().abs();
    // it shrinks a little on the way, so it always fits
    let up = fit(inside, size);
    let lying = fit(inside, (size.1, size.0));
    let k = 1.0 + (lying.h / up.w - 1.0) * side;
    let m = inside.mid();
    let a = area(m.0 - up.w * k / 2.0, m.1 - up.h * k / 2.0, up.w * k, up.h * k);
    unsafe {
        p.d.SetTransform(&Matrix3x2::rotation_around(turn * 90.0, Vector2 { X: m.0 * p.s, Y: m.1 * p.s }));
        p.fill(a.grow(1.0), 2.0, [0.0; 3], 0.25);
        p.image(b, a, 2.0, 1.0);
        p.d.SetTransform(&Matrix3x2::identity());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_becomes_steps() {
        let leaf = |page, turn| Leaf { page, id: page as u32, turn };
        assert_eq!(list(&[1, 2, 3, 7, 6]), "1-3,7,6");
        assert!(steps(&[leaf(0, 0), leaf(1, 0)], 2).0.is_empty());
        assert_eq!(steps(&[leaf(2, 0), leaf(0, 1), leaf(1, 1)], 3).to_string(), "pages order 3,1-2 | rotate right 2-3");
        assert_eq!(steps(&[leaf(0, 3)], 2).to_string(), "pages order 1 | rotate left 1");
    }
}
