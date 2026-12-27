//! Sticky notes: small sheets of paper that stay on the desktop, save themselves, and come back when Gyre starts.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::page::{self, Kind, Page, Pos};
use crate::text::{Line, Text, FALLBACK};
use crate::ui::*;
use crate::{app, desk, shell, speak, store};
use anyhow::Result;
use gyre_tools::prefs;
use gyre_wheel::Spring;
use std::path::{Path, PathBuf};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Name, paper.
const PAPERS: [(&str, Rgb); 9] = [
    ("yellow", [1.0, 0.898, 0.525]), ("peach", [1.0, 0.788, 0.647]), ("rose", [1.0, 0.718, 0.765]), ("lilac", [0.851, 0.784, 1.0]), ("sky", [0.718, 0.867, 1.0]),
    ("mint", [0.725, 0.918, 0.780]), ("paper", [0.957, 0.953, 0.937]), ("night", [0.086, 0.09, 0.106]), ("skin", [0.0; 3]),
];
const NAMES: [&str; 9] = ["Yellow", "Peach", "Rose", "Lilac", "Sky", "Mint", "Paper", "Night", "Like the skin"];
const LEAST: (f32, f32) = (210.0, 130.0);
const BAR: f32 = 38.0;

/// Where a note is and how it looks. The words are in its own file.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub file: PathBuf,
    pub at: [i32; 4],
    pub paper: String,
    pub open: bool,
    pub top: bool,
}

fn list() -> PathBuf {
    store::home().join("notes.txt")
}

pub fn dir() -> PathBuf {
    let own = PathBuf::from(prefs::get("note.folder"));
    if own.is_absolute() { own } else { desk::known("documents").unwrap_or_else(store::home).join("Gyre notes") }
}

fn read(t: &str) -> Vec<Place> {
    t.lines().filter_map(|l| {
        let mut p = l.splitn(8, '\t');
        let mut n = || p.next()?.parse::<i32>().ok();
        let at = [n()?, n()?, n()?, n()?];
        let paper = p.next()?.to_string();
        Some(Place { at, paper, open: p.next()? == "open", top: p.next()? == "top", file: p.next()?.into() })
    }).collect()
}
fn show(v: &[Place]) -> String {
    v.iter().map(|p| format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", p.at[0], p.at[1], p.at[2], p.at[3], p.paper, if p.open { "open" } else { "away" }, if p.top { "top" } else { "low" }, p.file.display())).collect()
}

/// Every note that Gyre knows, the open ones too. Notes whose file is gone are forgotten.
pub fn places() -> Vec<Place> {
    let mut v = read(&std::fs::read_to_string(list()).unwrap_or_default());
    v.retain(|p| p.file.is_file());
    v
}

/// All notes, the ones that were changed last first: those in the folder that Gyre has not seen yet as well.
pub fn all() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = places().into_iter().map(|p| p.file).collect();
    v.extend(std::fs::read_dir(dir()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"))));
    v.sort();
    v.dedup();
    v.sort_by_cached_key(|f| std::cmp::Reverse(f.metadata().and_then(|m| m.modified()).ok()));
    v
}

fn remember(p: &Place) {
    let mut v = places();
    v.retain(|x| x.file != p.file);
    v.push(p.clone());
    let n = v.len().saturating_sub(300);
    if let Err(e) = store::write(&list(), &show(&v[n..])) { app::log(&format!("The list of notes: {e}")); }
}

/// The left button is held on the edge of the note, or on its bar.
struct Grab {
    /// -1, 0 or 1 for each direction. Both 0 moves it.
    side: (i32, i32),
    from: (i32, i32),
    was: RECT,
}

pub struct Sticky {
    win: Win,
    file: Option<PathBuf>,
    page: Page,
    paper: usize,
    top: bool,
    closed: bool,
    /// Seconds since something changed that is not saved yet.
    edited: f32,
    moved: f32,
    caret: [Spring; 3],
    calm: f32,
    scroll: Scroll,
    grab: Option<Grab>,
    /// When and where the last click was, for a double click.
    click: (Option<Instant>, Pos),
    colours: bool,
    wrong: Option<String>,
}

impl Sticky {
    pub fn new(gpu: &Gpu, file: Option<PathBuf>) -> Result<Sticky> {
        let known = file.as_ref().and_then(|f| places().into_iter().find(|p| &p.file == f));
        let near = crate::overlay::cursor();
        let win = Win::new(gpu, "Sticky note", (300.0, 260.0), LEAST, Some(near), WS_POPUP, WS_EX_TOOLWINDOW)?;
        let page = match &file { Some(f) => Page::read(&gyre_tools::text::read(f)?), None => Page::read("") };
        let paper = known.as_ref().map_or_else(|| prefs::get("note.paper"), |k| k.paper.clone());
        let mut s = Sticky { win, file, page, paper: PAPERS.iter().position(|p| p.0 == paper).unwrap_or(0), top: known.as_ref().map_or(prefs::get("note.top") != "no", |k| k.top), closed: false, edited: -1.0, moved: -1.0, caret: Default::default(), calm: 0.0, scroll: Scroll::default(), grab: None, click: (None, (0, 0)), colours: false, wrong: None };
        if let Some(k) = known {
            // a screen that was there last time may be gone
            let (r, _) = crate::overlay::screen_at((k.at[0] + k.at[2] / 2, k.at[1] + 20));
            let (w, h) = (k.at[2].clamp(120, r.right - r.left), k.at[3].clamp(80, r.bottom - r.top));
            unsafe { SetWindowPos(s.win.hwnd, None, k.at[0].clamp(r.left - w / 2, r.right - 60), k.at[1].clamp(r.top, r.bottom - 60), w, h, SWP_NOZORDER | SWP_NOACTIVATE)? };
        }
        s.pin();
        s.win.ui.focus = Some(1);
        if s.file.is_some() { s.moved = 0.0; }
        Ok(s)
    }

    fn pin(&self) {
        let _ = unsafe { SetWindowPos(self.win.hwnd, Some(if self.top { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    fn save(&mut self) {
        if self.edited >= 0.0 {
            self.edited = -1.0;
            let r = (|| -> Result<()> {
                let text = self.page.write();
                let f = match &self.file {
                    Some(f) => f.clone(),
                    None if self.page.empty() => return Ok(()),
                    None => {
                        let d = dir();
                        std::fs::create_dir_all(&d)?;
                        let name = gyre_tools::names::clean(&self.page.title());
                        gyre_tools::free_name(&d, if name.is_empty() { "Note" } else { &name }, "md")
                    }
                };
                store::write(&f, &text)?;
                self.file = Some(f);
                Ok(())
            })();
            self.wrong = r.err().map(|e| format!("Not saved: {e}"));
            self.moved = 0.0;
        }
        if self.moved >= 0.0 {
            self.moved = -1.0;
            let mut r = RECT::default();
            if let (Some(f), Ok(())) = (&self.file, unsafe { GetWindowRect(self.win.hwnd, &mut r) }) {
                remember(&Place { file: f.clone(), at: [r.left, r.top, r.right - r.left, r.bottom - r.top], paper: PAPERS[self.paper].0.into(), open: !self.closed, top: self.top });
            }
        }
    }

    /// Answer the keyboard. True when the words changed.
    fn hear(&mut self, lines: &[Row]) -> bool {
        let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let (ctrl, shift, alt) = (down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU));
        let i = &mut self.win.ui.input;
        let (keys, chars) = (std::mem::take(&mut i.keys), std::mem::take(&mut i.chars));
        let p = &mut self.page;
        let mut changed = false;
        for k in &keys {
            let mut go = None;
            let mut did = true;
            match VIRTUAL_KEY(*k) {
                VK_LEFT | VK_RIGHT => {
                    let right = (VIRTUAL_KEY(*k) == VK_RIGHT) != lines.get(p.at.0).is_some_and(|l| l.right);
                    let (a, b) = p.picked();
                    go = Some(if ctrl { p.word(p.at, right) } else if a != b && !shift { if right { b } else { a } } else if right { p.right(p.at) } else { p.left(p.at) });
                }
                VK_UP | VK_DOWN => go = Some(near(lines, p, VIRTUAL_KEY(*k) == VK_DOWN)),
                VK_HOME => go = Some(if ctrl { (0, 0) } else { edge(lines, p, false) }),
                VK_END => go = Some(if ctrl { (p.all.len() - 1, p.all[p.all.len() - 1].text.len()) } else { edge(lines, p, true) }),
                VK_BACK | VK_DELETE => p.erase(VIRTUAL_KEY(*k) == VK_DELETE, ctrl),
                VK_RETURN => p.enter(),
                VIRTUAL_KEY(c) if ctrl && !alt => match c as u8 {
                    b'A' => { p.all(); did = false }
                    b'C' | b'X' => {
                        let t = p.copied();
                        did = c as u8 == b'X' && !t.is_empty();
                        if !t.is_empty() { let _ = shell::copy_text(&t); }
                        if did { p.erase(true, false); }
                    }
                    b'V' => if let Some(t) = shell::paste_text() { p.type_in(&t) },
                    b'Z' => p.undo(shift),
                    b'Y' => p.undo(true),
                    b'B' => p.paint(page::BOLD),
                    b'I' => p.paint(page::SLANT),
                    b'U' => p.paint(page::UNDER),
                    b'S' if shift => p.paint(page::STRIKE),
                    b'H' => p.paint(page::MARKED),
                    b'L' => p.set_kind(Kind::Todo),
                    _ => did = false,
                },
                _ => did = false,
            }
            if let Some(g) = go { p.put_at(g, shift); did = false; }
            changed |= did;
            self.calm = 0.0;
        }
        if !chars.is_empty() && (!ctrl || alt) {
            for c in chars.chars() { p.type_in(&c.to_string()); }
            changed = true;
            self.calm = 0.0;
        }
        changed
    }
}

/// One paragraph, measured.
struct Row {
    line: Line,
    x: f32,
    y: f32,
    h: f32,
    right: bool,
}

/// Letters count 1 in the page and up to 2 for Windows.
fn wide(t: &[char], n: usize) -> u32 {
    t[..n.min(t.len())].iter().map(|c| c.len_utf16() as u32).sum()
}
fn narrow(t: &[char], mut w: u32) -> usize {
    t.iter().take_while(|c| { let has = w >= c.len_utf16() as u32; if has { w -= c.len_utf16() as u32; } has && !(w == 0 && c.len_utf16() == 0) }).count()
}

fn caret(rows: &[Row], p: &Page) -> (f32, f32, f32) {
    let r = &rows[p.at.0.min(rows.len() - 1)];
    let (x, y, h) = r.line.caret(wide(&p.all[p.at.0].text, p.at.1));
    (r.x + x, r.y + y, h)
}
fn spot(rows: &[Row], p: &Page, x: f32, y: f32) -> Pos {
    let i = rows.iter().rposition(|r| y >= r.y).unwrap_or(0);
    let r = &rows[i];
    (i, narrow(&p.all[i].text, r.line.letter(x - r.x, (y - r.y).clamp(0.0, r.line.h - 1.0))))
}
/// One row up or down from the caret.
fn near(rows: &[Row], p: &Page, down: bool) -> Pos {
    let (x, y, h) = caret(rows, p);
    let r = &rows[p.at.0];
    let to = y + if down { h * 1.5 } else { -h * 0.5 };
    if down && to >= r.y + r.line.h {
        let Some(n) = rows.get(p.at.0 + 1) else { return (p.at.0, p.all[p.at.0].text.len()) };
        return spot(rows, p, x, n.y + 2.0);
    }
    if !down && to < r.y {
        let Some(n) = p.at.0.checked_sub(1).map(|i| &rows[i]) else { return (0, 0) };
        return spot(rows, p, x, n.y + n.line.h - 2.0);
    }
    spot(rows, p, x, to)
}
fn edge(rows: &[Row], p: &Page, end: bool) -> Pos {
    let (_, y, h) = caret(rows, p);
    let right = rows[p.at.0].right;
    spot(rows, p, if end != right { 1e5 } else { -1e5 }, y + h / 2.0)
}

impl Drop for Sticky {
    fn drop(&mut self) {
        self.save();
    }
}

impl Panel for Sticky {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = if PAPERS[self.paper].0 == "skin" { colours(page) } else {
            let c = PAPERS[self.paper].1;
            (if c[0] > 0.5 { [0.10, 0.09, 0.08] } else { [0.95; 3] }, c)
        };
        let (p, w, h) = self.win.begin_on(gpu, text, dress, ink, paper, 0.0)?;
        let (s, dt) = (p.s, self.win.ui.dt);
        let whole = area(0.0, 0.0, w, h);
        p.fill(whole, 13.0, paper, 1.0);
        p.ring(area(0.5, 0.5, w - 1.0, h - 1.0), 13.0, 1.0, ink, 0.14);
        // a window that is not on the screen is having its picture taken
        let front = unsafe { GetForegroundWindow() } == self.win.hwnd || !self.win.visible();
        let ui = &mut self.win.ui;
        let here = whole.has(ui.input.at) || self.grab.is_some();
        let tools = ui.flow(900, (here || front || self.colours || ui.ring.is_some()) as i32 as f32, 240.0, 30.0).clamp(0.0, 1.0);

        // the edges make it larger, the bar at the top moves it
        let (mx, my) = ui.input.at;
        let side = if !here { (0, 0) } else { (if mx < 6.0 { -1 } else if mx > w - 7.0 { 1 } else { 0 }, if my < 5.0 { -1 } else if my > h - 7.0 { 1 } else { 0 }) };
        let on_edge = side != (0, 0) && ui.held.is_none();
        if on_edge || self.grab.as_ref().is_some_and(|g| g.side != (0, 0)) {
            let d = self.grab.as_ref().map_or(side, |g| g.side);
            ui.cursor = Some(if d.0 == 0 { IDC_SIZENS } else if d.1 == 0 { IDC_SIZEWE } else if d.0 == d.1 { IDC_SIZENWSE } else { IDC_SIZENESW });
        }

        // ---------- the bar ----------
        let mut close = false;
        let mut again = false;
        let mut edited = false;
        let mut spots: Vec<Area> = vec![];
        let icon = |ui: &mut Ui, spots: &mut Vec<Area>, id: u32, name: &str, x: f32, y: f32| -> (bool, f32) {
            let a = area(x, y, 28.0, 28.0);
            spots.push(a);
            let (over, held, click) = ui.sign(id, a, name);
            let g = ui.flow(id + 1, over as i32 as f32, 300.0, 30.0);
            p.fill(a, 8.0, ink, (0.10 * g + 0.06 * held as i32 as f32) * tools);
            (click, tools * (0.72 + 0.28 * g))
        };
        let (new, o) = icon(ui, &mut spots, 910, "New note", 6.0, 5.0);
        p.line((14.5, 19.0), (25.5, 19.0), 1.7, ink, o);
        p.line((20.0, 13.5), (20.0, 24.5), 1.7, ink, o);
        let (away, o) = icon(ui, &mut spots, 914, "Close", w - 34.0, 5.0);
        p.cross(w - 20.0, 19.0, 4.6, ink, o);
        let (pin, o) = icon(ui, &mut spots, 918, "Keep on top", w - 64.0, 5.0);
        ui.is(speak::Kind::Switch(self.top));
        // a pin: solid while the note stays on top
        let px = w - 50.0;
        if self.top { p.fill(area(px - 4.0, 12.5, 8.0, 7.5), 2.0, ink, o); } else { p.ring(area(px - 3.4, 13.0, 6.8, 7.0), 1.6, 1.4, ink, o); }
        p.line((px - 6.0, 20.5), (px + 6.0, 20.5), 1.6, ink, o);
        p.line((px, 21.0), (px, 26.0), 1.5, ink, o);
        if new { again = true; }
        close |= away;

        // ---------- the words ----------
        let size = prefs::num("note.size") as f32;
        let foot = 42.0;
        let view = area(0.0, BAR, w, (h - BAR - 6.0 - (foot - 6.0) * tools).max(20.0));
        let off = ui.scroll(&p, view, &mut self.scroll);
        let mut y = BAR + 2.0 - off;
        let top = y;
        ui.told.push(speak::Told::new(1, speak::Kind::Type { text: String::new(), at: 0, mark: 0, hide: false, lines: true, hint: String::new() }, view, None));
        ui.called("The note");
        if speak::on() {
            if let Some(t) = ui.written(1) { self.page.all(); self.page.type_in(&t); edited = true; }
            let of = |q: (usize, usize)| self.page.all[..q.0].iter().map(|a| a.text.len() + 1).sum::<usize>() + q.1;
            let all = self.page.all.iter().map(|a| a.text.iter().collect::<String>()).collect::<Vec<_>>().join("\n");
            ui.is(speak::Kind::Type { text: all, at: of(self.page.at), mark: of(self.page.mark), hide: false, lines: true, hint: String::new() });
        }
        let mut rows: Vec<Row> = vec![];
        let mut ticked = None;
        for (i, a) in self.page.all.iter().enumerate() {
            let words: String = a.text.iter().collect();
            let right = page::from_right(&a.text);
            let indent = if matches!(a.kind, Kind::Plain | Kind::Title) { 0.0 } else { size * 1.75 };
            let big = if a.kind == Kind::Title { size * 1.36 } else { size };
            let mut looks: Vec<(u32, u8)> = vec![];
            for (c, l) in a.text.iter().zip(&a.look) {
                let l = if a.kind == Kind::Done { l | page::STRIKE } else { *l };
                match looks.last_mut() { Some(x) if x.1 == l => x.0 += c.len_utf16() as u32, _ => looks.push((c.len_utf16() as u32, l)) }
            }
            let room = (w - 32.0 - indent).max(30.0);
            let line = p.text.styled(&words, big * s, if a.kind == Kind::Title { 700.0 } else { 500.0 }, room * s, &looks, right)?;
            let x = 16.0 + if right { 0.0 } else { indent };
            let tall = line.h / s;
            let row = Row { x: x * s, y: y * s, h: tall, right, line };
            // a line that is drawn under words is their marker
            let mut at = 0;
            for (n, l) in &looks {
                if l & page::MARKED != 0 { for r in row.line.places(at, *n) { p.fill(area(x + r[0] / s - 1.0, y + r[1] / s + 1.0, r[2] / s + 2.0, r[3] / s - 2.0), 4.0, if ink[0] < 0.5 { [1.0, 0.72, 0.1] } else { [0.95, 0.65, 0.1] }, if ink[0] < 0.5 { 0.55 } else { 0.42 }); } }
                at += n;
            }
            let (from, to) = self.page.picked();
            if from != to && (from.0..=to.0).contains(&i) && ui.focus == Some(1) {
                let (f, t) = (if i == from.0 { from.1 } else { 0 }, if i == to.0 { to.1 } else { a.text.len() });
                let (f, t) = (wide(&a.text, f), wide(&a.text, t));
                let found = row.line.places(f, t - f);
                if found.is_empty() { p.fill(area(x, y, 6.0, tall), 3.0, ink, 0.18); }
                for r in found { p.fill(area(x + r[0] / s, y + r[1] / s, r[2] / s, r[3] / s), 3.0, ink, 0.18); }
            }
            let mx = if right { w - 16.0 - indent + size * 0.45 } else { 16.0 + size * 0.1 };
            let my = y + size * 0.68;
            match a.kind {
                Kind::Dot => p.dot(mx + size * 0.5, my, size * 0.17, ink, 0.85),
                Kind::Todo | Kind::Done => {
                    let b = area(mx, my - size * 0.56, size * 1.12, size * 1.12);
                    spots.push(b);
                    let (over, _, click) = ui.touch(2000 + i as u32 * 4, b.grow(3.0));
                    ui.is(speak::Kind::Switch(a.kind == Kind::Done));
                    ui.named(&a.text.iter().collect::<String>());
                    let t = ui.flow(2001 + i as u32 * 4, (a.kind == Kind::Done) as i32 as f32, 320.0, 24.0).clamp(0.0, 1.1);
                    p.ring(b, 5.0, 1.6, ink, 0.55 + 0.3 * over as i32 as f32);
                    p.fill(b.grow(-(1.0 - t.min(1.0)) * b.w / 2.0), 5.0, ink, t.min(1.0));
                    let (cx, cy, k) = (b.x + b.w * 0.44, b.y + b.h * 0.68, b.w * t);
                    p.line((cx - 0.20 * k, cy - 0.18 * k), (cx, cy), 1.9, paper, t);
                    p.line((cx, cy), (cx + 0.32 * k, cy - 0.38 * k), 1.9, paper, t);
                    if click { ticked = Some(i); }
                }
                _ => {}
            }
            row.line.draw(p.d, row.x.round(), row.y.round(), ink, if a.kind == Kind::Done { 0.62 } else { 1.0 });
            y += row.h + if a.kind == Kind::Title { 5.0 } else { 3.0 };
            rows.push(row);
        }
        if self.page.all.len() == 1 && self.page.all[0].text.is_empty() && self.page.kind() == Kind::Plain {
            p.say("Write something", FALLBACK, size, 400.0, 16.0, top, w - 32.0, false, ink, 0.55);
        }
        let tall = y - top + 12.0;
        let pen_at = caret(&rows, &self.page);
        if ui.focus == Some(1) {
            let still = ui.still || self.caret[2].x == 0.0;
            // while it scrolls the caret stays with its letter
            for (c, to) in self.caret.iter_mut().zip([pen_at.0 / s, pen_at.1 / s + off, pen_at.2 / s]) {
                if still { *c = Spring::at(to) } else { for _ in 0..4 { c.step(to, 900.0, 58.0, dt / 4.0); } }
            }
            let blink = if self.calm < 0.5 { 1.0 } else { 0.5 + 0.5 * ((self.calm - 0.5) * 5.4).cos() };
            p.fill(area(self.caret[0].x - 0.9, self.caret[1].x - off + 1.0, 1.8, self.caret[2].x - 2.0), 1.0, ink, blink * front as i32 as f32);
        }
        self.scroll.tall = tall;
        ui.end_scroll(&p);

        // ---------- the tools at the bottom ----------
        let by = h - foot + 6.0;
        let mut act: Option<u32> = None;
        if tools > 0.02 {
            let t = ui.flow(930, self.colours as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
            let dot = area(w - 66.0, by, 28.0, 28.0);
            spots.push(dot);
            let (over, _, click) = ui.sign(931, dot, "Colour of the note");
            ui.is(speak::Kind::Fold(self.colours));
            let r = 8.0 + ui.flow(932, over as i32 as f32, 320.0, 24.0);
            p.dot(dot.x + 14.0, by + 14.0, r + 1.4, ink, 0.55 * tools);
            p.dot(dot.x + 14.0, by + 14.0, r, paper, tools);
            if click { self.colours = !self.colours; }
            let (gone, o) = icon(ui, &mut spots, 934, "Delete this note", w - 34.0, by);
            // a bin
            let (bx, o) = (w - 20.0, o * (1.0 - t));
            p.line((bx - 6.0, by + 9.5), (bx + 6.0, by + 9.5), 1.5, ink, o);
            p.line((bx - 2.0, by + 7.0), (bx + 2.0, by + 7.0), 1.5, ink, o);
            p.ring(area(bx - 4.4, by + 9.5, 8.8, 11.0), 2.0, 1.5, ink, o);
            if gone && !self.colours { act = Some(99); }
            if self.colours {
                let step = ((w - 82.0) / PAPERS.len() as f32).min(28.0);
                for (i, (_, c)) in PAPERS.iter().enumerate() {
                    let c = if i == PAPERS.len() - 1 { page.paper } else { *c };
                    let a = area(10.0 + i as f32 * step, by, step, 28.0);
                    spots.push(a);
                    let (over, _, click) = ui.touch(940 + i as u32 * 2, a);
                    ui.one_of(940, i == self.paper, false);
                    ui.called(NAMES[i]);
                    let r = (step * 0.36).min(9.0) * (0.4 + 0.6 * t) + ui.flow(941 + i as u32 * 2, over as i32 as f32, 320.0, 24.0) * 1.2;
                    p.dot(a.x + step / 2.0, by + 14.0, r + 1.3, ink, if i == self.paper { 0.9 } else { 0.28 } * t);
                    p.dot(a.x + step / 2.0, by + 14.0, r, c, t);
                    if click { act = Some(50 + i as u32); }
                }
            } else {
                let looks = self.page.now();
                let kind = self.page.kind();
                let step = ((w - 76.0) / 8.0).min(29.0);
                for (i, (name, on)) in [("B", looks & page::BOLD != 0), ("I", looks & page::SLANT != 0), ("U", looks & page::UNDER != 0), ("S", looks & page::STRIKE != 0), ("A", looks & page::MARKED != 0), ("H", kind == Kind::Title), ("", kind == Kind::Dot), ("", matches!(kind, Kind::Todo | Kind::Done))].into_iter().enumerate() {
                    let a = area(7.0 + i as f32 * step, by, step - 1.0, 28.0);
                    spots.push(a);
                    let id = 970 + i as u32 * 4;
                    let (over, _, click) = ui.touch(id, a);
                    ui.is(speak::Kind::Switch(on));
                    ui.called(["Bold", "Italic", "Underlined", "Struck through", "Marked", "Title", "List", "To do list"][i]);
                    let g = ui.flow(id + 1, if on { 1.0 } else { over as i32 as f32 * 0.55 }, 300.0, 30.0);
                    p.fill(a, 8.0, ink, 0.16 * g * tools);
                    let (cx, cy, o) = (a.x + a.w / 2.0, by + 14.0, tools * (0.75 + 0.25 * g.min(1.0)));
                    if !name.is_empty() {
                        if i == 4 { p.fill(area(cx - 7.0, cy - 7.5, 14.0, 15.0), 4.0, [1.0, 0.72, 0.1], 0.6 * o); }
                        let look = [page::BOLD, page::SLANT, page::UNDER, page::STRIKE, 0, page::BOLD][i];
                        if let Ok(l) = p.text.styled(name, 14.0 * s, 600.0, 60.0 * s, &[(1, look)], false) { l.middle(p.d, cx * s, cy * s, 1.0, ink, o); }
                    } else {
                        for k in [-4.0, 4.0] {
                            if i == 6 { p.dot(cx - 6.0, cy + k, 1.6, ink, o); } else { p.ring(area(cx - 9.0, cy + k - 2.8, 5.6, 5.6), 1.6, 1.2, ink, o); }
                            p.line((cx - 1.0, cy + k), (cx + 7.0, cy + k), 1.6, ink, o);
                        }
                    }
                    if click { act = Some(i as u32); }
                }
            }
        }
        if let Some(e) = &self.wrong {
            let th = p.text.line(e, FALLBACK, 13.0 * s, 600.0, (w - 40.0) * s, true).map_or(18.0, |l| l.h / s);
            p.fill(area(10.0, h - th - 60.0, w - 20.0, th + 14.0), 10.0, ink, 0.92);
            p.say(e, FALLBACK, 13.0, 600.0, 20.0, h - th - 53.0, w - 40.0, true, paper, 1.0);
        }

        // ---------- the pointer in the words ----------
        let ui = &mut self.win.ui;
        let on_words = view.has((mx, my)) && !on_edge && !spots.iter().any(|a| a.has((mx, my)));
        if on_words && self.grab.is_none() { ui.cursor = Some(IDC_IBEAM); }
        if ui.input.hit {
            if on_edge || (my < BAR && ui.held.is_none()) {
                let mut r = RECT::default();
                unsafe { GetWindowRect(self.win.hwnd, &mut r)? };
                self.grab = Some(Grab { side, from: crate::overlay::cursor(), was: r });
            } else if on_words {
                (ui.held, ui.focus) = (Some(1), Some(1));
                let at = spot(&rows, &self.page, mx * s, my * s);
                let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                if self.click.0.is_some_and(|t| t.elapsed().as_millis() < 420) && self.click.1 == at {
                    let (a, b) = self.page.word_around(at);
                    (self.page.mark, self.page.at) = (a, b);
                    ui.held = Some(3);
                } else {
                    self.page.put_at(at, shift);
                }
                self.click = (Some(Instant::now()), at);
                self.calm = 0.0;
            }
        } else if ui.held == Some(1) && ui.input.down {
            let at = spot(&rows, &self.page, mx * s, my * s);
            if at != self.page.at { self.page.put_at(at, true); }
            // past the edge the page follows
            if my < view.y { self.scroll.to -= 300.0 * dt; } else if my > view.y + view.h { self.scroll.to += 300.0 * dt; }
            self.calm = 0.0;
        }
        if ui.input.up { self.grab = None; if ui.held == Some(3) { ui.held = None; } }
        if let Some(g) = &self.grab {
            let c = crate::overlay::cursor();
            let (dx, dy) = (c.0 - g.from.0, c.1 - g.from.1);
            let mut r = g.was;
            let least = ((LEAST.0 * s) as i32, (LEAST.1 * s) as i32);
            match g.side {
                (0, 0) => { r.left += dx; r.right += dx; r.top += dy; r.bottom += dy; }
                (a, b) => {
                    if a < 0 { r.left = (r.left + dx).min(r.right - least.0) } else if a > 0 { r.right = (r.right + dx).max(r.left + least.0) }
                    if b < 0 { r.top = (r.top + dy).min(r.bottom - least.1) } else if b > 0 { r.bottom = (r.bottom + dy).max(r.top + least.1) }
                }
            }
            let _ = unsafe { SetWindowPos(self.win.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
            self.moved = 0.0;
        }

        // ---------- what was asked ----------
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        if ui.key(VK_ESCAPE) { if self.colours { self.colours = false } else { close = true } }
        if ctrl && ui.input.turn != 0.0 {
            let n = (size + ui.input.turn.signum()).clamp(11.0, 30.0);
            prefs::set("note.size", &format!("{n}"));
            app::send(app::Event::Changed);
        }
        if ctrl && ui.input.keys.contains(&(b'N' as u16)) { again = true; }
        if ctrl && ui.input.keys.contains(&(b'W' as u16)) { close = true; }
        let was = (self.page.at, self.page.mark);
        if ui.focus == Some(1) { edited |= self.hear(&rows); }
        if let Some(i) = ticked { self.page.tick(i); edited = true; }
        let mut gone = false;
        match act {
            Some(99) => gone = true,
            Some(i @ 50..) => {
                self.paper = i as usize - 50;
                self.colours = false;
                prefs::set("note.paper", PAPERS[self.paper].0);
                app::send(app::Event::Changed);
                self.moved = 0.0;
            }
            Some(i) => {
                match i { 0 => self.page.paint(page::BOLD), 1 => self.page.paint(page::SLANT), 2 => self.page.paint(page::UNDER), 3 => self.page.paint(page::STRIKE), 4 => self.page.paint(page::MARKED), 5 => self.page.set_kind(Kind::Title), 6 => self.page.set_kind(Kind::Dot), _ => self.page.set_kind(Kind::Todo) }
                self.win.ui.focus = Some(1);
                edited = true;
            }
            None => {}
        }
        if pin {
            self.top = !self.top;
            self.pin();
            prefs::set("note.top", if self.top { "yes" } else { "no" });
            app::send(app::Event::Changed);
            self.moved = 0.0;
        }
        self.calm += dt;
        if edited { self.edited = 0.0; self.calm = 0.0; self.wrong = None; }
        // keep the caret in sight
        if edited || was != (self.page.at, self.page.mark) {
            let (cy, ch) = (pen_at.1 / s + off - top - off, pen_at.2 / s);
            if cy < self.scroll.to { self.scroll.to = cy; }
            if cy + ch * 2.4 > self.scroll.to + view.h { self.scroll.to = cy + ch * 2.4 - view.h; }
        }
        for t in [&mut self.edited, &mut self.moved] { if *t >= 0.0 { *t += dt; } }
        self.win.end(gpu)?;
        if self.edited > 0.7 || (self.moved > 0.7 && self.edited < 0.0) { self.save(); }
        self.win.lively = self.edited >= 0.0 || self.moved >= 0.0 || self.grab.is_some();
        if again { app::send(app::Event::Note(None)); }
        if gone {
            self.save();
            if let Some(f) = self.file.take() { desk::recycle(&[f])?; }
            app::send(app::Event::Closed(self.win.hwnd.0 as isize));
        } else if close {
            (self.closed, self.moved) = (true, 0.0);
            self.save();
            app::send(app::Event::Closed(self.win.hwnd.0 as isize));
        }
        Ok(())
    }

    fn note(&self) -> Option<&Path> {
        self.file()
    }

    fn files(&mut self, files: Vec<PathBuf>) {
        // files that are dropped on a note are written down as their names
        self.page.type_in(&files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join("\n"));
        self.edited = 0.0;
        self.win.lively = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_read_as_written() {
        let v = vec![Place { file: r"C:\My notes\a b.md".into(), at: [-1900, 20, 300, 260], paper: "sky".into(), open: true, top: false }, Place { file: "x.md".into(), at: [0; 4], paper: "night".into(), open: false, top: true }];
        assert_eq!(read(&show(&v)), v);
        assert_eq!(read("nonsense\n1\t2\n"), vec![]);
    }

    #[test]
    fn letters_and_units_agree() {
        let t: Vec<char> = "a😀b".chars().collect();
        assert_eq!((wide(&t, 2), wide(&t, 3)), (3, 4));
        for i in 0..=3 { assert_eq!(narrow(&t, wide(&t, i)), i); }
        assert_eq!(narrow(&t, 2), 1, "inside an emoji");
    }
}
