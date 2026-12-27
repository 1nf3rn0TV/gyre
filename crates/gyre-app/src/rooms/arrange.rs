//! The wheels, arranged by the person who uses them: order, what is hidden, slices of their own, and folders to watch.

use super::Sheet;
use crate::app::{send, Event};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::watch::{self, Rule};
use crate::words::tr;
use crate::{jobs, shell};
use gyre_tools::kind::show;
use gyre_tools::menu::{self, Own, Page, Slice, PRESETS};
use std::path::PathBuf;

const ROW: f32 = 46.0;

/// The name of a kind, and a file that stands for it.
fn kind(key: &str) -> (&'static str, &'static str) {
    match key {
        "image" => ("Pictures", "jpg"),
        "gif" => ("GIFs", "gif"),
        "video" => ("Videos", "mp4"),
        "audio" => ("Sounds", "mp3"),
        "midi" => ("MIDI", "mid"),
        "pdf" => ("PDF", "pdf"),
        "doc" => ("Documents", "docx"),
        "slides" => ("Slides", "pptx"),
        "sheet" => ("Tables", "xlsx"),
        "data" => ("Data", "json"),
        "code" => ("Code and text", "js"),
        "subs" => ("Subtitles", "srt"),
        "archive" => ("Archives", "zip"),
        "font" => ("Fonts", "ttf"),
        "map" => ("Maps", "geojson"),
        "folder" => ("Folders", ""),
        _ => ("Other files", "bin"),
    }
}

struct Draft {
    name: Field,
    steps: Field,
    /// Only for the kind that is shown.
    only: bool,
    kinds: String,
    /// The slice that is changed, or a new one.
    of: Option<usize>,
    error: Option<String>,
}

pub struct Arrange {
    kinds: Vec<&'static str>,
    at: usize,
    scroll: Scroll,
    /// What is dragged, where it was gripped, and whether it moved.
    drag: Option<(String, f32, bool)>,
    draft: Option<Draft>,
}

pub enum Act {
    Page(usize),
}

impl Arrange {
    pub fn new() -> Arrange {
        Arrange { kinds: menu::kinds(), at: 0, scroll: Scroll::default(), drag: None, draft: None }
    }

    fn page(n: usize) -> Page {
        [Page::Convert, Page::Tools, Page::Actions, Page::Mine][n.min(3)]
    }
    /// What the wheel in the window shows: the real thing.
    pub fn slices(&self, page: usize) -> Vec<Slice> {
        let k = self.kinds[self.at];
        let f = if k == "folder" { std::env::temp_dir() } else { menu::sample(kind(k).1) };
        menu::wheel(Arrange::page(page), &[f])
    }
    /// Which kind of file is shown.
    pub fn kind(&self) -> usize {
        self.at
    }
    pub fn file(&self) -> String {
        let k = self.kinds[self.at];
        if k == "folder" { "Folder".into() } else { show(kind(k).1) }
    }

    fn keep(c: menu::Changes) {
        menu::change(c);
        send(Event::Changed);
    }

    pub fn paint(&mut self, s: &mut Sheet, a: Area, page: usize) -> Option<Act> {
        if self.draft.is_some() {
            self.form(s, a);
            return None;
        }
        let mut act = None;
        let (ink, paper) = (s.ink, s.paper);
        let mut y = a.y;
        let what = ["Convert", "Tools", "Actions", "Your own"][page.min(3)];
        y += s.title(what, a.x - 2.0, y, a.w, 32.0) + 6.0;
        let says = ["What a file can become.", "What can be done with a file.", "The same for every file.", "Slices you made yourself. Give this wheel a key in Settings, or scroll to it."][page.min(3)];
        y += s.body(says, a.x, y, a.w) + 14.0;
        // which files
        if page != 2 {
            let names: Vec<&str> = self.kinds.iter().map(|k| kind(k).0).collect();
            let (h, i) = s.ui.choice(s.p, 400_000, (a.x, y, a.w), &names, self.at, ink, paper);
            if let Some(i) = i { (self.at, self.scroll) = (i, Scroll::default()); }
            y += h + 14.0;
        }
        let k = if page == 2 { "any" } else { self.kinds[self.at] };
        let foot = 58.0;
        let view = area(a.x - 14.0, y, a.w + 28.0, (a.y + a.h - y - foot).max(60.0));
        let c = menu::changes();
        if page == 3 {
            let off = s.ui.scroll(s.p, view, &mut self.scroll);
            let mut ry = y + 6.0 - off;
            for (i, o) in c.own.iter().enumerate() {
                let r = area(a.x - 6.0, ry, a.w + 12.0, 58.0);
                let id = 420_000 + i as u32 * 10;
                let x = area(r.x + r.w - 42.0, r.y + 12.0, 34.0, 34.0);
                let out = s.ui.touch(id, x).2;
                let (over, _, click) = s.ui.touch(id + 1, r);
                let g = s.ui.flow(id + 2, over as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
                s.ui.card(s.p, r, 14.0, ink, paper, g);
                s.p.say(&o.label, FALLBACK, 14.5, 600.0, r.x + 14.0, r.y + 8.0, r.w - 70.0, false, ink, 1.0);
                s.p.say(&o.recipe, FALLBACK, 13.0, 400.0, r.x + 14.0, r.y + 29.0, r.w - 70.0, false, ink, 0.84);
                s.p.cross(x.x + 17.0, x.y + 17.0, 4.5, ink, 0.9);
                if out {
                    let mut c = c.clone();
                    c.own.remove(i);
                    Arrange::keep(c);
                } else if click {
                    self.draft = Some(Draft { name: Field::new(&o.label), steps: Field::new(&o.recipe), only: !o.kinds.is_empty(), kinds: o.kinds.clone(), of: Some(i), error: None });
                }
                ry += 64.0;
            }
            if c.own.is_empty() { s.body("Nothing here yet. A slice of your own does several steps at once, such as: smaller, then WebP, then copied.", a.x, ry, a.w); }
            self.scroll.tall = c.own.len() as f32 * 64.0 + 16.0;
            s.ui.end_scroll(s.p);
        } else {
            self.list(s, view, (a.x, y, a.w), k, page, c.clone());
        }
        let fy = a.y + a.h - 44.0;
        let bw = s.wide("Make a slice");
        if s.button(400_600, area(a.x, fy, bw, 40.0), "Make a slice", 1.0) {
            self.draft = Some(Draft { name: Field::default(), steps: Field::default(), only: false, kinds: self.kinds[self.at].into(), of: None, error: None });
            if page != 3 { act = Some(Act::Page(3)); }
        }
        let at = format!("{k} {}", what.to_lowercase());
        let changed = page < 3 && (c.order.contains_key(&at) || c.hidden.iter().any(|h| h.starts_with(&format!("{at}/"))));
        if changed && s.button(400_610, area(a.x + bw + 8.0, fy, s.wide("As it was"), 40.0), "As it was", 0.0) {
            let mut c = c;
            c.order.remove(&at);
            c.hidden.retain(|h| !h.starts_with(&format!("{at}/")));
            Arrange::keep(c);
        }
        act
    }

    /// Rows to drag into another order, with a switch to hide them.
    fn list(&mut self, s: &mut Sheet, view: Area, (x, y, w): (f32, f32, f32), k: &str, page: usize, c: menu::Changes) {
        let ink = s.ink;
        let at = format!("{k} {}", ["convert", "tools", "actions"][page]);
        let mut all: Vec<String> = menu::labels(k, Arrange::page(page)).into_iter().map(String::from).collect();
        if let Some(o) = c.order.get(&at) { all.sort_by_key(|l| o.iter().position(|x| x == l).unwrap_or(usize::MAX)); }
        let off = s.ui.scroll(s.p, view, &mut self.scroll);
        let top = y + 6.0 - off;
        let (mut swap, mut hide) = (None, None);
        // rows keep their id by name, so they glide when the order changes
        let id_of = |l: &str| 430_000 + menu::labels(k, Arrange::page(page)).iter().position(|x| *x == l).unwrap_or(0) as u32 * 10 + page as u32 * 1000 + k.bytes().map(u32::from).sum::<u32>() * 4000;
        let held = self.drag.as_ref().map(|d| d.0.clone());
        let order = (0..all.len()).filter(|i| Some(&all[*i]) != held.as_ref()).chain((0..all.len()).filter(|i| Some(&all[*i]) == held.as_ref()));
        for i in order {
            let l = &all[i];
            let id = id_of(l);
            let mine = self.drag.as_ref().filter(|d| d.0 == *l && d.2);
            let gy = s.ui.flow(id, i as f32 * ROW, 260.0, 30.0);
            let lift = s.ui.flow(id + 1, mine.is_some() as i32 as f32, 300.0, 28.0).clamp(0.0, 1.0);
            let ry = mine.map_or(top + gy, |d| s.ui.input.at.1 - d.1);
            let r = area(x - 6.0, ry, w + 12.0, ROW - 6.0);
            let on = !c.hidden.contains(&format!("{at}/{l}"));
            let sw = area(r.x + r.w - 62.0, r.y, 56.0, r.h);
            let (over, grip, _) = s.ui.touch(id + 2, area(r.x, r.y, r.w - 66.0, r.h));
            let g = s.ui.flow(id + 3, over as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            s.ui.card(s.p, r, 13.0, ink, s.paper, g);
            s.p.fill(r, 13.0, ink, 0.02 + 0.10 * lift);
            if s.ui.switch(s.p, id + 5, sw, on, ink, s.paper) { hide = Some((l.clone(), on)); }
            for n in 0..6 { s.p.dot(r.x + 16.0 + (n % 2) as f32 * 6.0, r.y + r.h / 2.0 - 6.0 + (n / 2) as f32 * 6.0, 1.5, ink, 0.45 + 0.4 * g); }
            s.p.say(&tr(l), FALLBACK, 14.5, 600.0, r.x + 38.0, r.y + 10.0, r.w - 120.0, false, ink, if on { 1.0 } else { 0.76 });
            if grip && s.ui.input.hit { self.drag = Some((l.clone(), s.ui.input.at.1 - r.y, false)); }
            if let Some(d) = self.drag.as_mut().filter(|d| d.0 == *l) {
                if !d.2 && (s.ui.input.at.1 - d.1 - r.y).abs() > 4.0 { d.2 = true; }
                if d.2 {
                    let to = (((s.ui.input.at.1 - d.1 - top) / ROW).round().max(0.0) as usize).min(all.len() - 1);
                    if to != i { swap = Some((i, to)); }
                }
            }
        }
        self.scroll.tall = all.len() as f32 * ROW + 20.0;
        s.ui.end_scroll(s.p);
        if self.drag.as_ref().is_some_and(|d| d.2) {
            let m = s.ui.input.at.1;
            if m < view.y + 30.0 { self.scroll.to -= s.ui.dt * 400.0 } else if m > view.y + view.h - 30.0 { self.scroll.to += s.ui.dt * 400.0 }
        }
        if !s.ui.input.down { self.drag = None; }
        let mut c = c;
        if let Some((a, b)) = swap {
            let l = all.remove(a);
            all.insert(b, l);
            c.order.insert(at.clone(), all);
            Arrange::keep(c);
        } else if let Some((l, on)) = hide {
            let key = format!("{at}/{l}");
            if on { c.hidden.insert(key); } else { c.hidden.remove(&key); }
            Arrange::keep(c);
        }
    }

    fn form(&mut self, s: &mut Sheet, a: Area) {
        let Some(d) = &mut self.draft else { return };
        let mut y = a.y;
        y += s.title(if d.of.is_some() { "Your slice" } else { "A slice of your own" }, a.x - 2.0, y, a.w, 32.0) + 14.0;
        s.p.say("Name", FALLBACK, 13.5, 600.0, a.x, y, a.w, false, s.ink, 0.92);
        s.ui.field(s.p, 440_000, area(a.x, y + 24.0, a.w, 42.0), &mut d.name, "Shown on the wheel", 14.5, s.ink, s.paper);
        y += 80.0;
        s.p.say("Steps, with a line between them", FALLBACK, 13.5, 600.0, a.x, y, a.w, false, s.ink, 0.92);
        let typed = s.ui.field(s.p, 440_010, area(a.x, y + 24.0, a.w, 42.0), &mut d.steps, "resize 1920 max | to webp", 14.5, s.ink, s.paper);
        if typed { d.error = None; }
        y += 78.0;
        let found = menu::check(&d.steps.text);
        let word = match (&d.error, &found) {
            (Some(e), _) => e.clone(),
            (_, Err(e)) if !d.steps.text.trim().is_empty() => e.to_string(),
            _ => "Every word is explained in the guide.".into(),
        };
        y += s.body(&word, a.x, y, a.w - 90.0).max(36.0) + 4.0;
        if s.button(440_020, area(a.x + a.w - 78.0, y - 42.0, 78.0, 34.0), "Guide", 0.0) { shell::open("https://1nf3rn0tv.github.io/gyre/docs/recipes/"); }
        let name = d.kinds.split(' ').map(|k| tr(kind(k).0).to_lowercase()).collect::<Vec<_>>().join(", ");
        let (h, hit) = s.switch(440_030, (a.x, y, a.w), &format!("Only for {name}"), "", d.only);
        if hit { d.only = !d.only; }
        y += h + 4.0;
        // ready-made ones to start from
        y += s.title("Ready-made", a.x, y, a.w, 19.0) + 8.0;
        let foot = a.y + a.h - 44.0;
        let view = area(a.x - 14.0, y, a.w + 28.0, foot - y - 12.0);
        let off = s.ui.scroll(s.p, view, &mut self.scroll);
        for (i, (label, says, steps, kinds)) in PRESETS.iter().enumerate() {
            let r = area(a.x - 6.0, y + i as f32 * 54.0 - off + 4.0, a.w + 12.0, 48.0);
            let (over, _, click) = s.ui.touch(440_100 + i as u32 * 2, r);
            let g = s.ui.flow(440_101 + i as u32 * 2, over as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            s.ui.card(s.p, r, 13.0, s.ink, s.paper, g);
            s.p.say(label, FALLBACK, 14.0, 600.0, r.x + 14.0, r.y + 5.0, r.w - 28.0, false, s.ink, 1.0);
            s.p.say(says, FALLBACK, 13.0, 400.0, r.x + 14.0, r.y + 25.0, r.w - 28.0, false, s.ink, 0.84);
            if click {
                d.name = Field::new(&tr(label));
                d.steps = Field::new(steps);
                (d.only, d.kinds, d.error) = (true, kinds.to_string(), None);
            }
        }
        self.scroll.tall = PRESETS.len() as f32 * 54.0 + 14.0;
        s.ui.end_scroll(s.p);
        let ok = found.is_ok() && !d.name.text.trim().is_empty();
        let solid = s.ui.flow(440_090, if ok { 1.0 } else { 0.25 }, 260.0, 30.0).clamp(0.0, 1.0);
        let save = s.button(440_050, area(a.x, foot, 150.0, 40.0), "Save", solid);
        let close = s.button(440_055, area(a.x + 158.0, foot, 110.0, 40.0), "Cancel", 0.0) || s.ui.key(windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE);
        if save {
            if d.name.text.trim().is_empty() {
                d.error = Some("Give it a name first".into());
            } else if let Err(e) = found {
                d.error = Some(e.to_string());
            } else {
                let mut c = menu::changes();
                let o = Own { label: d.name.text.trim().into(), recipe: d.steps.text.trim().into(), kinds: if d.only { d.kinds.clone() } else { String::new() } };
                match d.of.filter(|i| *i < c.own.len()) { Some(i) => c.own[i] = o, None => c.own.push(o) }
                Arrange::keep(c);
                self.draft = None;
                self.scroll = Scroll::default();
            }
        }
        if close { self.draft = None; self.scroll = Scroll::default(); }
    }
}

/// The page with folders to watch.
#[derive(Default)]
pub struct Watched {
    draft: Option<(Option<PathBuf>, usize, Field)>,
}

impl Watched {
    /// What a new folder can do by itself: name, steps, kinds.
    fn ready() -> Vec<(String, String, String)> {
        let own = menu::changes().own.into_iter().map(|o| (o.label, o.recipe, o.kinds));
        let to = ["jpg", "png", "webp", "mp4", "mp3", "pdf"].into_iter().map(|t| (format!("Turn into {}", show(t)), format!("to {t}"), String::new()));
        own.chain(to).chain([("Clean photo info".into(), "strip".into(), "image".into())]).chain(PRESETS.iter().map(|p| (p.0.into(), p.2.into(), p.3.into()))).collect()
    }

    pub fn paint(&mut self, s: &mut Sheet, id: u32, (x, y, w): (f32, f32, f32)) -> f32 {
        let mut y = y;
        y += s.body("A file that arrives in one of these folders is worked on by itself. The result goes into a folder named Gyre inside it, and your file stays as it is.", x, y, w) + 18.0;
        let mut rules = watch::rules();
        let mut changed = false;
        let mut gone = None;
        for (i, r) in rules.iter_mut().enumerate() {
            let row = area(x - 6.0, y, w + 12.0, 60.0);
            s.p.glass(row, 14.0, s.ink, s.paper, 1.0);
            s.p.say(&r.folder.display().to_string(), FALLBACK, 14.5, 600.0, row.x + 16.0, y + 9.0, w - 160.0, false, s.ink, 1.0);
            s.p.say(&tr(&r.name), FALLBACK, 13.5, 400.0, row.x + 16.0, y + 31.0, w - 160.0, false, s.ink, 0.84);
            let c = area(row.x + row.w - 46.0, y + 13.0, 34.0, 34.0);
            s.p.cross(c.x + 17.0, c.y + 17.0, 4.5, s.ink, 0.9);
            let k = id + 200 + i as u32 * 10;
            if s.ui.touch(k, c).2 { gone = Some(i); }
            if s.ui.switch(s.p, k + 2, area(row.x + row.w - 112.0, y + 10.0, 56.0, 40.0), r.on, s.ink, s.paper) { r.on = !r.on; changed = true; }
            y += 68.0;
        }
        if let Some(i) = gone { rules.remove(i); changed = true; }
        match &mut self.draft {
            None => {
                y += 4.0;
                if s.button(id, area(x, y, s.wide("Watch a folder"), 42.0), "Watch a folder", 1.0) { self.draft = Some((None, 0, Field::default())); }
                y += 60.0;
            }
            Some((folder, at, steps)) => {
                y += 10.0;
                y += s.title("A folder to watch", x, y, w, 21.0) + 12.0;
                let bw = s.wide("Choose the folder");
                if s.button(id + 5, area(x, y, bw, 38.0), "Choose the folder", folder.is_none() as i32 as f32) {
                    if let Ok(Some(d)) = shell::pick_folder("Watch this") { *folder = Some(d); }
                }
                if let Some(d) = folder { s.p.say(&d.display().to_string(), FALLBACK, 14.0, 500.0, x + bw + 14.0, y + 9.0, w - bw - 20.0, false, s.ink, 1.0); }
                y += 54.0;
                let all = Watched::ready();
                let mut names: Vec<&str> = all.iter().map(|a| a.0.as_str()).collect();
                names.push("My own steps");
                let (h, i) = s.ui.choice(s.p, id + 20, (x, y, w.min(460.0)), &names, *at, s.ink, s.paper);
                if let Some(i) = i { *at = i; }
                y += h + 14.0;
                let own = *at == all.len();
                if own {
                    s.ui.field(s.p, id + 10, area(x, y, w.min(460.0), 42.0), steps, "resize 1920 max | to webp", 14.5, s.ink, s.paper);
                    y += 56.0;
                }
                let steps_ok = !own || menu::check(&steps.text).is_ok();
                let ok = folder.is_some() && steps_ok;
                let solid = s.ui.flow(id + 16, if ok { 1.0 } else { 0.25 }, 260.0, 30.0).clamp(0.0, 1.0);
                let add = s.button(id + 11, area(x, y, 120.0, 40.0), "Watch", solid) && ok;
                let close = s.button(id + 14, area(x + 128.0, y, 110.0, 40.0), "Cancel", 0.0);
                y += 58.0;
                if add {
                    let (name, recipe, kinds) = if own { (steps.text.clone(), steps.text.clone(), String::new()) } else { all[*at].clone() };
                    rules.push(Rule { folder: folder.clone().unwrap_or_default(), name, recipe, kinds, on: true });
                    changed = true;
                }
                if add || close { self.draft = None; }
            }
        }
        if changed {
            watch::set(rules);
            send(Event::Changed);
        }
        let _ = jobs::title;
        y
    }
}
