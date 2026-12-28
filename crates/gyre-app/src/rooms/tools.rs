//! Every tool with a window of its own. Pick one and then a file, or drop a file on it.

use super::Sheet;
use crate::app::{send, Event};
use crate::desk;
use crate::icons::Icons;
use crate::text::FALLBACK;
use crate::ui::*;
use crate::words::tr;
use anyhow::Result;
use gyre_tools::kind::{self, Kind};
use gyre_tools::menu::Slice;
use std::path::{Path, PathBuf};

struct Tool { name: &'static str, about: &'static str, icon: &'static str, recipe: &'static str }
const fn tool(name: &'static str, about: &'static str, icon: &'static str, recipe: &'static str) -> Tool { Tool { name, about, icon, recipe } }

/// The kinds of files, the title of the file picker, and the tools.
const ROWS: [(&str, &[Kind], &str, &[Tool]); 5] = [
    ("Pictures", &[Kind::Image], "Pick a picture", &[
        tool("Erase", "Take the background away, or any part", "eraser", "edit erase"),
        tool("Crop", "Cut, turn and straighten", "crop", "edit crop"),
        tool("Resize", "To any size in pixels", "resize", "edit size"),
        tool("Hide", "Blur what you paint over", "blur", "edit hide"),
        tool("Meme", "Large words at the top and bottom", "mood-smile", "edit meme"),
        tool("Draw", "Arrows, shapes, words and pictures", "brush", "edit draw"),
        tool("Frame", "Room, a shadow and a background", "polaroid", "edit frame"),
        tool("Adjust", "Light, colour and sharpness", "adjustments", "edit adjust"),
    ]),
    ("Films", &[Kind::Video, Kind::Gif], "Pick a film", &[
        tool("Trim", "Keep only the part you want", "scissors", "edit trim"),
        tool("Cut out", "Take a part out of the middle", "cut", "edit cut"),
        tool("Crop", "Cut, turn and straighten", "crop", "edit crop"),
        tool("Resize", "To any size in pixels", "resize", "edit size"),
        tool("Hide", "Blur what you paint over", "blur", "edit hide"),
        tool("Meme", "Large words at the top and bottom", "mood-smile", "edit meme"),
        tool("Draw", "Arrows, shapes, words and pictures", "brush", "edit draw"),
        tool("Adjust", "Light, colour and sharpness", "adjustments", "edit adjust"),
    ]),
    ("Sound", &[Kind::Audio], "Pick a sound", &[
        tool("Trim", "Keep only the part you want", "scissors", "edit trim"),
        tool("Cut out", "Take a part out of the middle", "cut", "edit cut"),
        tool("Bleep", "A tone over words nobody should hear", "volume-3", "edit bleep"),
        tool("Edit info", "Title, artist and cover", "tag", "edit info"),
    ]),
    ("PDF", &[Kind::Pdf], "Pick a PDF", &[
        tool("Pages", "Sort, turn and remove them", "files", "edit pages"),
        tool("Sign", "Put your signature on it", "signature", "edit sign"),
        tool("Write", "Words anywhere on a page", "typography", "edit text"),
        tool("Black out", "Take private words out for good", "eye-off", "edit redact"),
    ]),
    ("Files", &[], "Pick files", &[
        tool("Convert", "Every format it can become", "transform", "formats"),
        tool("Rename", "Many at once, with numbers or dates", "forms", "rename"),
        tool("Info", "Everything about a file", "info-circle", "facts"),
        tool("Collage", "Several pictures on one sheet", "layout-collage", "edit collage"),
    ]),
];
const TALL: f32 = 68.0;
const GAP: f32 = 10.0;
/// Room for the names of the rows.
const LEFT: f32 = 128.0;

#[derive(Default)]
pub struct Tools {
    list: Scroll,
    icons: Icons,
    /// Where each tool was drawn last.
    places: Vec<(Area, usize, usize)>,
}

fn kinds(row: usize, t: &Tool) -> &'static [Kind] {
    // a collage stands among the tools for any file because it takes many
    if t.recipe == "edit collage" { &[Kind::Image] } else { ROWS[row].1 }
}

/// What the file picker shows.
fn exts(kinds: &[Kind]) -> Vec<&'static str> {
    kind::known().filter(|e| kinds.contains(&kind::kind_of_ext(e))).collect()
}

fn fits(kinds: &[Kind], f: &Path) -> bool {
    kinds.is_empty() || kinds.contains(&kind::kind_of(f))
}

impl Tools {
    /// Open the window of this tool with these files.
    fn open(row: usize, i: usize, files: Vec<PathBuf>) {
        let t = &ROWS[row].3[i];
        if files.is_empty() { return; }
        send(Event::Do(Slice { label: t.name.into(), says: t.name.to_lowercase(), recipe: t.recipe.into(), subs: vec![] }, files));
    }

    fn pick(row: usize, i: usize) -> Result<()> {
        let t = &ROWS[row].3[i];
        Self::open(row, i, desk::pick_files(&tr(ROWS[row].2), &exts(kinds(row, t)), true)?);
        Ok(())
    }

    /// Files that were dropped on a tool open there. Gives back what belongs to the wheel, and says when a tool is for others.
    pub fn dropped(&mut self, at: (f32, f32), files: Vec<PathBuf>) -> std::result::Result<Option<Vec<PathBuf>>, String> {
        let Some((_, row, i)) = self.places.iter().find(|p| p.0.has(at)) else { return Ok(Some(files)) };
        let (row, i) = (*row, *i);
        let k = kinds(row, &ROWS[row].3[i]);
        if !files.iter().all(|f| fits(k, f)) { return Err("That tool is for other files".into()); }
        Self::open(row, i, files);
        Ok(None)
    }

    pub fn paint(&mut self, s: &mut Sheet, a: Area) -> Option<String> {
        let (ink, paper) = (s.ink, s.paper);
        let mut wrong = None;
        s.p.say("Pick a tool, then your files. You can also drop files on it.", FALLBACK, 15.0, 400.0, a.x, a.y, a.w, false, ink, 0.86);
        let view = area(a.x - 6.0, a.y + 32.0, a.w + 12.0, a.h - 32.0);
        let off = s.ui.scroll(s.p, view, &mut self.list);
        let wide = a.w - LEFT;
        let across = ((wide + GAP) / (238.0 + GAP)).floor().clamp(2.0, 4.0) as usize;
        let w = (wide - GAP * (across - 1) as f32) / across as f32;
        let mut y = view.y + 8.0 - off;
        self.places.clear();
        for (row, (name, _, _, tools)) in ROWS.iter().enumerate() {
            s.p.say(name, s.font, 17.0, 600.0, a.x, y + 23.0, LEFT - 12.0, false, ink, 1.0);
            for (i, t) in tools.iter().enumerate() {
                let r = area(a.x + LEFT + (i % across) as f32 * (w + GAP), y + (i / across) as f32 * (TALL + GAP), w, TALL);
                let id = 210_000 + (row * 40 + i * 4) as u32;
                let (over, held, click) = s.ui.touch(id, r);
                let (name, about) = (tr(t.name), tr(t.about));
                s.ui.named(&format!("{}, {name}. {about}", tr(ROWS[row].0)));
                let g = s.ui.flow(id + 1, over as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
                let down = s.ui.flow(id + 2, held as i32 as f32, 1100.0, 48.0).clamp(0.0, 1.1) * 2.0;
                let r2 = area(r.x, r.y + down, r.w, r.h);
                s.ui.card(s.p, r2, 16.0, ink, paper, g);
                s.p.rim(r2, 16.0, 1.0, ink, 0.22 * g, 0.10 * g);
                let b = area(r2.x + 14.0, r2.y + (TALL - 42.0) / 2.0, 42.0, 42.0);
                s.p.fill(b, 12.0, ink, 0.07 * (1.0 - g));
                // the icon stands on the accent while the pointer is there
                s.ui.marker(s.p, b, 12.0, g);
                let c = if g > 0.5 { s.ui.tone.text } else { ink };
                self.icons.draw(s.p, t.icon, b.grow(-10.0), c, 1.0);
                let x = b.x + b.w + 13.0;
                let room = r2.x + r2.w - x - 10.0;
                let tall = s.p.name(&about, FALLBACK, 12.5, 400.0, 0.0, 0.0, room, true, ink, 0.0).1.min(34.0);
                let top = r2.y + (TALL - 20.0 - tall) / 2.0;
                s.p.name(&name, FALLBACK, 15.0, 620.0, x, top, room, false, ink, 1.0);
                s.p.name(&about, FALLBACK, 12.5, 400.0, x, top + 20.0, room, true, ink, 0.80 + 0.12 * g);
                self.places.push((r, row, i));
                if click { if let Err(e) = Self::pick(row, i) { wrong = Some(crate::jobs::plain(&e)); } }
            }
            y += tools.len().div_ceil(across) as f32 * (TALL + GAP) + 12.0;
        }
        self.list.tall = y + off - view.y;
        s.ui.end_scroll(s.p);
        // what is above and below the page cannot be dropped on
        self.places.retain(|p| p.0.y + p.0.h > view.y && p.0.y < view.y + view.h);
        wrong
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_opens_a_window_and_has_files() {
        for (row, (_, _, _, tools)) in ROWS.iter().enumerate() {
            for t in *tools {
                assert!(crate::finder::opens(t.recipe), "{}", t.recipe);
                assert!(gyre_tools::recipe::Recipe::parse(t.recipe).is_ok(), "{}", t.recipe);
                let k = kinds(row, t);
                assert_eq!(exts(k).is_empty(), k.is_empty());
            }
        }
        assert!(exts(&[Kind::Image]).contains(&"jpg") && exts(&[Kind::Video, Kind::Gif]).contains(&"mp4") && !exts(&[Kind::Pdf]).contains(&"jpg"));
        assert!(fits(&[], Path::new("a.zip")) && fits(&[Kind::Image], Path::new("a.png")) && !fits(&[Kind::Image], Path::new("a.zip")));
    }

    /// A PDF dropped on a tool for pictures says so and starts nothing. Beside the tools it goes to the wheel.
    #[test]
    fn a_drop_knows_its_tool() {
        let mut t = Tools { places: vec![(area(0.0, 0.0, 100.0, 50.0), 0, 1)], ..Default::default() };
        assert!(t.dropped((10.0, 10.0), vec!["a.pdf".into()]).is_err());
        assert_eq!(t.dropped((10.0, 90.0), vec!["a.pdf".into()]), Ok(Some(vec!["a.pdf".into()])));
    }
}
