//! The pages of a PDF on a table: move, turn, take out.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::pictures::{fit, Pictures};
use crate::table::{Table, Tile};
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

#[derive(Clone, Copy, PartialEq, Debug)]
struct Leaf {
    /// Its place in the file, from 0. Copies have an id of their own.
    page: usize,
    id: u32,
    turn: u8,
}
impl Tile for Leaf {
    fn id(&self) -> u32 {
        self.id
    }
}

pub struct Pages {
    win: Win,
    file: PathBuf,
    slice: Slice,
    rest: Recipe,
    book: Arc<Book>,
    table: Table<Leaf>,
    next: u32,
    small: Pictures,
    copy: crate::clip::CopyKey,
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
        Ok(Pages { win, file, slice: slice.clone(), rest, book, next: leaves.len() as u32, table: Table::new(leaves), small: Pictures::default(), copy: Default::default() })
    }
}

impl Panel for Pages {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, dress)?;
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let ui = &mut self.win.ui;
        let (book, small, n) = (self.book.clone(), &mut self.small, self.book.count());
        self.table.paint(&p, ui, area(8.0, 8.0, w - 16.0, h - 84.0), (W, H), ink, paper, &mut |ui, l, _, a| {
            let inside = area(a.x + 12.0, a.y + 12.0, W - 24.0, H - 46.0);
            let (book, k) = (book.clone(), l.page);
            if let Some((b, size)) = small.get(gpu, &format!("{k}"), move || book.small(k, 260).ok().map(|i| i.to_rgba8())) {
                turned(&p, &b, inside, size, ui.flow(100_006 + l.id * 8, l.turn as f32, 220.0, 26.0));
            }
            p.mid(&(l.page + 1).to_string(), 13.5, 600.0, a.x + W / 2.0, a.y + H - 17.0, ink, 0.92);
        });

        let y = h - 58.0;
        let some = !self.table.picked.is_empty();
        let mut x = 20.0;
        let mut act = 0;
        // in a narrow window the keys give way a little, so nothing lies on top of Cancel
        let names = ["Turn left", "Turn right", "Duplicate", "Take out", "Undo"];
        let k = ((w - 372.0 - 20.0 - 8.0 * 5.0) / names.iter().map(|n| p.wide(n, 13.5, 600.0) + 32.0).sum::<f32>()).min(1.0);
        let mut put = |ui: &mut Ui, id: u32, name: &str, on: bool| {
            let bw = (p.wide(name, 13.5, 600.0) + 32.0) * k;
            let t = ui.flow(id + 5, on as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
            let hit = t > 0.05 && ui.button(&p, id, area(x, y, bw, 40.0), name, 0.0, mix(paper, ink, t), paper);
            x += bw + 8.0;
            hit && on
        };
        if put(ui, 10, "Turn left", some) { act = 1; }
        if put(ui, 20, "Turn right", some) { act = 2; }
        if put(ui, 30, "Duplicate", some) { act = 3; }
        if put(ui, 40, "Take out", some) { act = 4; }
        if put(ui, 50, "Undo", self.table.can_undo()) { act = 5; }
        let done = steps(&self.table.tiles, n);
        let ready = !done.0.is_empty() && !self.table.tiles.is_empty();
        let solid = ui.flow(80, if ready { 1.0 } else { 0.25 }, 260.0, 30.0).clamp(0.0, 1.0);
        let mut save = ui.button(&p, 81, area(w - 140.0, y, 120.0, 40.0), "Save", solid, ink, paper);
        let mut copy = self.copy.draw(&p, ui, 87, area(w - 256.0, y, 108.0, 40.0), !self.table.tiles.is_empty(), ink, paper);
        let mut close = ui.button(&p, 83, area(w - 372.0, y, 108.0, 40.0), "Cancel", 0.0, ink, paper);
        let note = if some { format!("{} picked", self.table.picked.len()) } else { "Click to pick, drag to move".into() };
        if x + 24.0 + p.wide(&note, 13.0, 500.0) < w - 386.0 { p.say(&note, FALLBACK, 13.0, 500.0, x + 8.0, y + 11.0, 260.0, false, ink, 0.8); }
        for k in ui.input.keys.clone() {
            match VIRTUAL_KEY(k) {
                VK_DELETE | VK_BACK => act = 4,
                VK_Z if ctrl => act = 5,
                VK_A if ctrl => self.table.all(),
                VK_D if ctrl => act = 3,
                VK_LEFT if ctrl => act = 1,
                VK_RIGHT if ctrl => act = 2,
                VK_C if ctrl => copy = !self.copy.lively() && !self.table.tiles.is_empty(),
                VK_RETURN => save = true,
                VK_ESCAPE => if some { self.table.picked.clear() } else { close = true },
                _ => {}
            }
        }
        self.win.end(gpu)?;
        if act == 5 {
            self.table.undo();
        } else if act > 0 && !self.table.picked.is_empty() {
            self.table.remember();
            let picked = self.table.picked.clone();
            match act {
                1 | 2 => for l in self.table.tiles.iter_mut().filter(|l| picked.contains(&l.id)) { l.turn = (l.turn + if act == 2 { 1 } else { 3 }) % 4; },
                3 => {
                    let mut out = vec![];
                    for l in &self.table.tiles {
                        out.push(*l);
                        if picked.contains(&l.id) { out.push(Leaf { id: self.next, ..*l }); self.next += 1; }
                    }
                    self.table.tiles = out;
                }
                _ => self.table.take_out(),
            }
        }
        self.win.lively = self.copy.lively() || self.small.busy() || self.table.busy();
        if copy { self.copy.start(done.clone(), &self.rest, &self.slice, "Pages changed", vec![self.file.clone()]); }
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
