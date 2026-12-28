//! Everything that can be set, by group.

use super::Sheet;
use crate::app::{send, Event};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::{desk, options, shell, store};
use gyre_tools::prefs;

/// What only the window around this page can do.
pub enum Act {
    Pause(bool),
    Welcome,
}

pub struct Page {
    at: usize,
    scroll: Scroll,
    in_menu: bool,
    at_start: bool,
    classic: bool,
    /// Whether `gyre` can be typed in every console.
    typed: bool,
    note: Option<String>,
    /// The settings from before they were restored.
    had: Option<std::collections::BTreeMap<String, String>>,
    /// The files of the sticky notes, read when the page opens.
    notes: Option<Vec<std::path::PathBuf>>,
    watch: super::arrange::Watched,
    agents: super::agents::Agents,
}

const GROUPS: [&str; 12] = ["General", "Opening the wheel", "Saving", "Pictures, PDF, tables", "Video and sound", "Devices", "Watched folders", "Sticky notes", "Floating windows", "AI agents", "Backup", "About"];

impl Page {
    pub fn new() -> Page {
        Page { at: 0, scroll: Scroll::default(), in_menu: shell::in_menu(), at_start: shell::at_start(), classic: desk::classic_menu(), note: None, typed: crate::cli::everywhere(), notes: None, watch: Default::default(), agents: Default::default(), had: None }
    }
    pub fn show(&mut self, name: &str) {
        self.at = GROUPS.iter().position(|g| *g == name).unwrap_or(0);
    }

    pub fn paint(&mut self, s: &mut Sheet, a: Area, paused: bool) -> Vec<Act> {
        let mut acts = vec![];
        let list = 236.0;
        if let Some(i) = s.ui.column(s.p, 300_000, (a.x - 4.0, a.y + 4.0, list), &GROUPS, self.at, s.ink) {
            self.at = i;
            self.scroll = Scroll::default();
            self.note = None;
            self.notes = None;
        }
        let (x, w) = (a.x + list + 48.0, (a.w - list - 48.0).min(820.0));
        let view = area(x - 14.0, a.y, w + 28.0, a.h);
        let off = s.ui.scroll(s.p, view, &mut self.scroll);
        let mut y = a.y + 4.0 - off;
        let start = y;
        y += s.title(GROUPS[self.at], x, y, w, 32.0) + 20.0;
        let id = 301_000 + self.at as u32 * 2_000;
        let fail = |r: anyhow::Result<()>, note: &mut Option<String>| *note = r.err().map(|e| e.to_string());
        match self.at {
            0 => {
                let (h, hit) = s.switch(id, (x, y, w), "Start with Windows", "Gyre waits in the tray until you need it", self.at_start);
                if hit { fail(shell::set_at_start(!self.at_start), &mut self.note); self.at_start = shell::at_start(); }
                y += h;
                let (h, hit) = s.switch(id + 10, (x, y, w), "Right click menu", if crate::package::is() { "Open in Gyre, when you right click a file or folder" } else { "Gyre in the menus of files, folders and the desktop, in Send to and in Open with" }, self.in_menu);
                if hit { fail(shell::set_menu(!self.in_menu), &mut self.note); self.in_menu = shell::in_menu(); }
                y += h;
                if desk::windows_11() && !crate::package::is() {
                    let (h, hit) = s.switch(id + 20, (x, y, w), "The full right click menu", "Windows 11 shows the long menu right away, without Show more options. Explorer restarts once", self.classic);
                    if hit { fail(desk::set_classic_menu(!self.classic), &mut self.note); self.classic = desk::classic_menu(); }
                    y += h;
                }
                // a package has its name in every console by itself
                if !crate::package::is() {
                    let (h, hit) = s.switch(id + 40, (x, y, w), "In every console", "Type gyre in a terminal, in any folder. See what it can do with: gyre help", self.typed);
                    if hit { fail(crate::cli::set_everywhere(!self.typed), &mut self.note); self.typed = crate::cli::everywhere(); }
                    y += h;
                }
                let (h, hit) = s.switch(id + 30, (x, y, w), "Pause", "No wheel until you turn this off", paused);
                if hit { acts.push(Act::Pause(!paused)); }
                y += h;
                y = s.opts(id + 100, (x, y, w), options::GENERAL);
            }
            1 => {
                y += s.body("Drag a file, keep holding the mouse button, then press a key. Drop the file on what you want.", x, y, w) + 16.0;
                for (key, what) in [("Scroll", "Go to the next wheel"), ("1 to 9", "Pick a slice without moving"), ("Enter", "Do it"), ("Space", "Look at the file first"), ("Esc", "Close the wheel")] {
                    let kw = 74.0;
                    s.p.fill(area(x, y, kw, 30.0), 10.0, s.ink, 0.14);
                    s.p.mid(key, 13.5, 600.0, x + kw / 2.0, y + 15.0, s.ink, 1.0);
                    s.p.say(what, FALLBACK, 14.5, 400.0, x + kw + 14.0, y + 5.0, w - kw - 14.0, false, s.ink, 0.92);
                    y += 36.0;
                }
                y += 18.0;
                y = s.opts(id + 100, (x, y, w), options::OPENING);
            }
            2 => y = s.opts(id + 100, (x, y, w), options::SAVING),
            3 => {
                y = s.opts(id + 100, (x, y, w), prefs::PICTURES);
                y = s.opts(id + 600, (x, y, w), prefs::TABLES);
            }
            4 => y = s.opts(id + 100, (x, y, w), prefs::VIDEO),
            5 => y = s.opts(id + 100, (x, y, w), prefs::DEVICES),
            6 => y = self.watch.paint(s, id, (x, y, w)),
            7 => {
                y += s.body("Small sheets that stay on the desktop. Make one here, from the icon by the clock, or by right click on the desktop.", x, y, w) + 16.0;
                let bw = s.wide("New note");
                if s.button(id, area(x, y, bw, 42.0), "New note", 1.0) { send(Event::Note(None)); }
                if s.button(id + 5, area(x + bw + 8.0, y, s.wide("Open the folder"), 42.0), "Open the folder", 0.0) {
                    let d = crate::sticky::dir();
                    let _ = std::fs::create_dir_all(&d);
                    shell::open(&d.display().to_string());
                }
                y += 62.0;
                y = s.opts(id + 100, (x, y, w), options::NOTES) + 10.0;
                let all = self.notes.get_or_insert_with(crate::sticky::all);
                if !all.is_empty() {
                    y += s.title("Your notes", x, y, w, 21.0) + 10.0;
                    for (i, f) in all.iter().take(60).enumerate() {
                        let a = area(x - 12.0, y, w + 24.0, 38.0);
                        let (over, _, click) = s.ui.touch(id + 400 + i as u32 * 2, a);
                        let g = s.ui.flow(id + 401 + i as u32 * 2, over as i32 as f32, 300.0, 30.0);
                        s.p.fill(a, 11.0, s.ink, 0.10 * g);
                        s.p.name(&f.file_stem().unwrap_or_default().to_string_lossy(), FALLBACK, 14.5, 500.0, x, y + 9.0, w, false, s.ink, 0.96);
                        if click { send(Event::Note(Some(f.clone()))); }
                        y += 38.0;
                    }
                }
            }
            8 => {
                y += s.body("Pictures, films, PDFs, songs and links that stay on top of everything. A right click on the window shows all it can do.", x, y, w) + 16.0;
                let bw = s.wide("Float what I copied");
                if s.button(id, area(x, y, bw, 42.0), "Float what I copied", 1.0) { send(Event::Go("float".into())); }
                y += 62.0;
                y = s.opts(id + 100, (x, y, w), options::FLOATS) + 6.0;
                y = s.opts(id + 300, (x, y, w), prefs::LINKS);
            }
            9 => y = self.agents.paint(s, id, (x, y, w)),
            10 => {
                y += s.body("Your skins, wheels and settings in one file. Bring them to another PC, or keep them safe.", x, y, w) + 16.0;
                let bw = s.wide("Save to a file");
                if s.button(id, area(x, y, bw, 42.0), "Save to a file", 1.0) {
                    if let Ok(Some(f)) = desk::save_as("Gyre settings.gyre-backup", "gyre-backup") {
                        self.note = Some(match store::export(&f) { Ok(()) => "Saved".into(), Err(e) => format!("Not saved: {e}") });
                    }
                }
                if s.button(id + 5, area(x + bw + 8.0, y, s.wide("Read from a file"), 42.0), "Read from a file", 0.0) {
                    if let Some(f) = desk::pick_files("Read settings", &["gyre-backup"], false).ok().and_then(|v| v.into_iter().next()) {
                        self.note = Some(match store::import(&f) { Ok(n) => { send(Event::Reload); format!("Everything is back, with {n} skins") }, Err(e) => format!("That file could not be read: {e}") });
                    }
                }
                y += 58.0;
                y += 10.0;
                y += s.title("Start over", x, y, w, 21.0) + 6.0;
                y += s.body("Every setting goes back to the way it came. Your skins, slices, notes, devices and watched folders stay as they are.", x, y, w) + 14.0;
                let bw = s.wide("Restore defaults");
                if s.button(id + 10, area(x, y, bw, 42.0), "Restore defaults", 0.0) {
                    let had = prefs::saved();
                    self.note = Some(if had.is_empty() { "All settings are the way they came".into() } else { "Done. All settings are the way they came".into() });
                    if !had.is_empty() { self.had = Some(had); }
                    prefs::load(Default::default());
                    send(Event::Changed);
                }
                if self.had.is_some() && s.button(id + 15, area(x + bw + 8.0, y, s.wide("Take it back"), 42.0), "Take it back", 1.0) {
                    if let Some(had) = self.had.take() { prefs::load(had); }
                    self.note = Some("Your settings are back".into());
                    send(Event::Changed);
                }
                y += 58.0;
            }
            _ => {
                y += s.body(&format!("Version {}. Free and open source, under the Apache 2.0 licence.", env!("CARGO_PKG_VERSION")), x, y, w) + 16.0;
                let mut bx = x;
                for (i, (name, solid)) in [("Look for updates", 1.0), ("What's new", 0.0), ("Show the welcome again", 0.0)].into_iter().enumerate() {
                    let bw = s.wide(name);
                    if s.button(id + i as u32 * 5, area(bx, y, bw, 42.0), name, solid) {
                        match i { 0 => send(Event::LookForUpdate), 1 => send(Event::News), _ => acts.push(Act::Welcome) }
                    }
                    bx += bw + 8.0;
                }
                y += 56.0;
                if let Some(t) = crate::update::words() {
                    y += s.p.say(&t, FALLBACK, 14.0, 600.0, x, y, w, true, s.ink, 1.0).1 + 8.0;
                }
                y += 14.0;
                y += s.title("Something wrong?", x, y, w, 21.0) + 6.0;
                y += s.body("A report opens as a form on GitHub, with your versions filled in. Nothing is sent until you press the button there.", x, y, w) + 14.0;
                let mut bx = x;
                for (i, (name, solid)) in [("Report a problem", 1.0), ("Suggest something", 0.0), ("Open the log", 0.0)].into_iter().enumerate() {
                    let bw = s.wide(name);
                    if s.button(id + 90 + i as u32 * 5, area(bx, y, bw, 42.0), name, solid) {
                        match i {
                            0 => shell::open(&crate::app::report()),
                            1 => shell::open("https://github.com/1nf3rn0TV/gyre/issues/new?template=idea.yml"),
                            _ => { let p = store::home().join("problems.txt"); if p.is_file() { shell::open(&p.display().to_string()) } else { self.note = Some("Nothing has gone wrong yet, so there is no log".into()) } }
                        }
                    }
                    bx += bw + 8.0;
                }
                y += 66.0;
                y += s.title("Links", x, y, w, 21.0) + 10.0;
                for (i, (name, to)) in [("Website", ""), ("Help", "docs/"), ("Everyone whose work is in Gyre", "docs/credits/"), ("Privacy", "docs/privacy/")].into_iter().enumerate() {
                    if s.button(id + 40 + i as u32 * 5, area(x, y, 280.0, 38.0), name, 0.0) { shell::open(&format!("https://gyre.rip/{to}")); }
                    y += 46.0;
                }
                if s.button(id + 70, area(x, y, 280.0, 38.0), "Source code", 0.0) { shell::open("https://github.com/1nf3rn0TV/gyre"); }
                y += 46.0;
                if s.button(id + 75, area(x, y, 280.0, 38.0), "Folder with your skins and settings", 0.0) { shell::open(&store::home().display().to_string()); }
                y += 46.0;
            }
        }
        if let Some(t) = &self.note {
            y += 6.0;
            y += s.p.say(t, FALLBACK, 14.0, 600.0, x, y, w, true, s.ink, 1.0).1 + 12.0;
        }
        self.scroll.tall = y + 30.0 - start;
        s.ui.end_scroll(s.p);
        acts
    }
}
