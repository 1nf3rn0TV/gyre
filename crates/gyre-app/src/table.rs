//! Things laid out on a table, to pick, to drag somewhere else and to take out: the pages of a PDF, or files that wait to be joined.

use crate::ui::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const GAP: f32 = 14.0;

pub trait Tile: Clone + PartialEq {
    fn id(&self) -> u32;
}

pub struct Table<T> {
    pub tiles: Vec<T>,
    past: Vec<Vec<T>>,
    pub picked: Vec<u32>,
    last: Option<usize>,
    scroll: Scroll,
    /// What is dragged, from where, and whether it has moved.
    drag: Option<(u32, (f32, f32), bool)>,
    /// The place it goes to when it is let go.
    into: Option<usize>,
}

impl<T: Tile> Table<T> {
    pub fn new(tiles: Vec<T>) -> Table<T> {
        Table { tiles, past: vec![], picked: vec![], last: None, scroll: Scroll::default(), drag: None, into: None }
    }
    pub fn remember(&mut self) {
        self.past.push(self.tiles.clone());
    }
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn undo(&mut self) {
        if let Some(v) = self.past.pop() { self.tiles = v; }
    }
    pub fn all(&mut self) {
        self.picked = self.tiles.iter().map(Tile::id).collect();
    }
    pub fn take_out(&mut self) {
        self.tiles.retain(|l| !self.picked.contains(&l.id()));
        self.picked.clear();
        self.last = None;
    }
    pub fn busy(&self) -> bool {
        self.drag.is_some()
    }

    /// Draw it and see to what the mouse does. `draw` paints what is on a tile.
    pub fn paint(&mut self, p: &Pen, ui: &mut Ui, view: Area, (tw, th): (f32, f32), ink: Rgb, paper: Rgb, draw: &mut dyn FnMut(&mut Ui, &T, usize, Area)) {
        let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        let cols = (((view.w - 8.0) / (tw + GAP)) as usize).max(1);
        let left = view.x + (view.w - cols as f32 * (tw + GAP) + GAP) / 2.0;
        self.scroll.tall = self.tiles.len().div_ceil(cols) as f32 * (th + GAP) + 20.0;
        let mut s = self.scroll.clone();
        // near the edge a drag moves the table
        if self.drag.is_some_and(|d| d.2) {
            let y = ui.input.at.1;
            if y < view.y + 40.0 { s.to -= ui.dt * 700.0 } else if y > view.y + view.h - 40.0 { s.to += ui.dt * 700.0 }
        }
        let off = ui.scroll(p, view, &mut s);
        self.scroll = s;
        let place = |i: usize| (left + (i % cols) as f32 * (tw + GAP), view.y + 12.0 + (i / cols) as f32 * (th + GAP));
        let (mut clicked, mut carry) = (None, None);
        let carried = self.drag.filter(|d| d.2).map(|_| self.picked.clone()).unwrap_or_default();
        let n = self.tiles.len();
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|i| carried.contains(&self.tiles[*i].id()));
        let mut nth = 0;
        for i in order {
            let l = &self.tiles[i];
            let id = l.id();
            let held = carried.contains(&id);
            let to = place(i);
            let (gx, gy) = (ui.flow(100_000 + id * 8, to.0, 240.0, 30.0), ui.flow(100_001 + id * 8, to.1, 240.0, 30.0));
            let lift = ui.flow(100_002 + id * 8, held as i32 as f32, 300.0, 28.0).clamp(0.0, 1.0);
            let mut a = area(gx, gy - off, tw, th);
            if held {
                let k = nth.min(4) as f32 * 7.0;
                nth += 1;
                let m = ui.input.at;
                a = area(a.x + (m.0 - tw / 2.0 + k - a.x) * lift, a.y + (m.1 - th / 2.0 + k - a.y) * lift, tw, th);
            }
            if !ui.sees(view, a) { continue; }
            let (over, mine, click) = ui.touch(100_003 + id * 8, a);
            let on = self.picked.contains(&id);
            ui.is(crate::speak::Kind::Switch(on));
            ui.tile(100_000);
            let by = ui.carried(100_003 + id * 8, cols as i32);
            if by != 0 { carry = Some((i, (i as i32 + by).clamp(0, n as i32 - 1) as usize)); }
            let t = ui.flow(100_004 + id * 8, on as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            let g = ui.flow(100_005 + id * 8, over as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            p.fill(a, 14.0, if held { mix(paper, ink, 0.16) } else { ink }, if held { 1.0 } else { 0.05 + 0.05 * g + 0.12 * t });
            if t > 0.01 { p.ring(area(a.x + 1.0, a.y + 1.0, a.w - 2.0, a.h - 2.0), 13.0, 2.0, ink, t); }
            draw(ui, l, i, a);
            if mine && ui.input.hit { self.drag = Some((id, ui.input.at, false)); }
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
                let col = ((mx / (tw + GAP)).max(0.0) + 0.5) as usize;
                self.into = Some(((my / (th + GAP)).max(0.0) as usize * cols + col.min(cols)).min(n));
            }
        }
        let mut dropped = None;
        if let (Some(_), Some(i)) = (self.drag.filter(|d| d.2), self.into) {
            let (c, r) = if i % cols == 0 && i > 0 && ui.input.at.0 > left + tw { (cols, i / cols - 1) } else { (i % cols, i / cols) };
            let x = ui.flow(5, left + c as f32 * (tw + GAP) - GAP / 2.0, 500.0, 40.0);
            let y = ui.flow(6, view.y + 12.0 + r as f32 * (th + GAP), 500.0, 40.0);
            p.fill(area(x - 2.0, y - off, 4.0, th), 2.0, ink, 1.0);
            if !ui.input.down { dropped = Some(i); }
        }
        if !ui.input.down { self.drag = None; }
        ui.end_scroll(p);

        if let Some((i, to)) = carry.filter(|c| c.0 != c.1) {
            self.remember();
            let l = self.tiles.remove(i);
            self.tiles.insert(to, l);
        }
        if let Some(i) = clicked {
            let id = self.tiles[i].id();
            match self.last.filter(|_| shift) {
                Some(from) => for l in &self.tiles[from.min(i)..=from.max(i).min(n - 1)] { if !self.picked.contains(&l.id()) { self.picked.push(l.id()); } },
                None if self.picked.contains(&id) => self.picked.retain(|p| *p != id),
                None => self.picked.push(id),
            }
            self.last = Some(i);
        }
        if let Some(i) = dropped {
            let before = self.tiles.clone();
            let (mine, mut others): (Vec<T>, Vec<T>) = self.tiles.iter().cloned().partition(|l| self.picked.contains(&l.id()));
            let at = self.tiles[..i.min(n)].iter().filter(|l| !self.picked.contains(&l.id())).count();
            others.splice(at..at, mine);
            if others != before { self.remember(); self.tiles = others; }
            self.into = None;
        }
        self.picked.retain(|p| self.tiles.iter().any(|l| l.id() == *p));
    }
}
