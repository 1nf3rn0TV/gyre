//! Which file comes first, asked before they are joined.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::pictures::{fit, Pictures};
use crate::table::{Table, Tile};
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::app;
use anyhow::Result;
use gyre_tools::menu::Slice;
use gyre_tools::recipe::Recipe;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use windows::core::HSTRING;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::StrCmpLogicalW;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 168.0;
const H: f32 = 176.0;

#[derive(Clone, PartialEq)]
struct One {
    id: u32,
    file: PathBuf,
}
impl Tile for One {
    fn id(&self) -> u32 {
        self.id
    }
}

pub struct Order {
    win: Win,
    slice: Slice,
    rest: Recipe,
    table: Table<One>,
    small: Pictures,
}

/// The way Explorer sorts: 2 comes before 10.
fn by_name(a: &Path, b: &Path) -> Ordering {
    let n = |p: &Path| HSTRING::from(p.file_name().unwrap_or_default());
    unsafe { StrCmpLogicalW(&n(a), &n(b)) }.cmp(&0)
}

fn by_date(a: &Path, b: &Path) -> Ordering {
    let t = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    t(a).cmp(&t(b)).then_with(|| by_name(a, b))
}

impl Order {
    pub fn new(gpu: &Gpu, mut files: Vec<PathBuf>, slice: &Slice, rest: Recipe) -> Result<Order> {
        // Explorer puts the file that was grabbed first, which nobody means
        files.sort_by(|a, b| by_name(a, b));
        let win = Win::new(gpu, "Order", (1040.0, 680.0), (760.0, 440.0), None, WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0))?;
        let tiles = files.into_iter().enumerate().map(|(i, file)| One { id: i as u32, file }).collect();
        Ok(Order { win, slice: slice.clone(), rest, table: Table::new(tiles), small: Pictures::default() })
    }

    fn sort(&mut self, f: fn(&Path, &Path) -> Ordering) {
        let before = self.table.tiles.clone();
        self.table.tiles.sort_by(|a, b| f(&a.file, &b.file));
        let now = std::mem::replace(&mut self.table.tiles, before.clone());
        if now != before { self.table.remember(); self.table.tiles = now; }
    }
}

impl Panel for Order {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, dress)?;
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let ui = &mut self.win.ui;
        let small = &mut self.small;
        self.table.paint(&p, ui, area(8.0, 8.0, w - 16.0, h - 84.0), (W, H), ink, paper, &mut |_, l, i, a| {
            if let Some((b, size)) = small.file(gpu, &l.file, 280) {
                p.image(&b, fit(area(a.x + 12.0, a.y + 12.0, W - 24.0, H - 62.0), size), 6.0, 1.0);
            }
            let n = (i + 1).to_string();
            let nw = p.wide(&n, 14.0, 700.0);
            p.say(&n, FALLBACK, 14.0, 700.0, a.x + 13.0, a.y + H - 38.0, nw + 4.0, false, ink, 1.0);
            p.name(&l.file.file_name().unwrap_or_default().to_string_lossy(), FALLBACK, 13.0, 500.0, a.x + 21.0 + nw, a.y + H - 37.0, W - 34.0 - nw, false, ink, 0.86);
        });

        let y = h - 58.0;
        let (mut x, mut act) = (20.0, 0);
        let some = !self.table.picked.is_empty();
        for (i, (name, on)) in [("By name", true), ("By date", true), ("Turn around", true), ("Take out", some && self.table.picked.len() < self.table.tiles.len()), ("Undo", self.table.can_undo())].into_iter().enumerate() {
            let (id, bw) = (10 + i as u32 * 10, p.wide(name, 13.5, 600.0) + 32.0);
            let t = ui.flow(id + 5, on as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
            if t > 0.05 && ui.button(&p, id, area(x, y, bw, 40.0), name, 0.0, mix(paper, ink, t), paper) && on { act = i + 1; }
            x += bw + 8.0;
        }
        let mut go = ui.button(&p, 81, area(w - 140.0, y, 120.0, 40.0), "Join", 1.0, ink, paper);
        let mut close = ui.button(&p, 83, area(w - 256.0, y, 108.0, 40.0), "Cancel", 0.0, ink, paper);
        for k in ui.input.keys.clone() {
            match VIRTUAL_KEY(k) {
                VK_DELETE | VK_BACK if some => act = 4,
                VK_Z if ctrl => act = 5,
                VK_A if ctrl => self.table.all(),
                VK_RETURN => go = true,
                VK_ESCAPE => if some { self.table.picked.clear() } else { close = true },
                _ => {}
            }
        }
        self.win.end(gpu)?;
        match act {
            1 => self.sort(by_name),
            2 => self.sort(by_date),
            3 => { self.table.remember(); self.table.tiles.reverse(); }
            4 if self.table.picked.len() < self.table.tiles.len() => { self.table.remember(); self.table.take_out(); }
            5 => self.table.undo(),
            _ => {}
        }
        self.win.lively = self.small.busy() || self.table.busy();
        if go {
            app::send(app::Event::Do(Slice { recipe: self.rest.to_string(), ..self.slice.clone() }, self.table.tiles.iter().map(|t| t.file.clone()).collect()));
            close = true;
        }
        if close { app::send(app::Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_comes_before_ten() {
        let mut v: Vec<PathBuf> = ["scan 10.pdf", "Scan 2.pdf", "a.pdf"].iter().map(PathBuf::from).collect();
        v.sort_by(|a, b| by_name(a, b));
        assert_eq!(v, ["a.pdf", "Scan 2.pdf", "scan 10.pdf"].map(PathBuf::from));
    }
}
