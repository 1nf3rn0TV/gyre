//! The wheels, arranged by the person who uses them: order, what is hidden, slices of their own, and folders to watch.

use super::Sheet;
use crate::app::{send, wake, Event};
use crate::pictures::later;
use crate::text::FALLBACK;
use crate::ui::*;
use crate::watch::{self, Rule, Then};
use crate::words::tr;
use crate::shell;
use gyre_tools::kind::show;
use gyre_tools::menu::{self, Own, Page, Shared, Slice, PRESETS};
use gyre_tools::policy;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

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
    /// Slices from other people, and the thread that fetches them.
    shared: Vec<Shared>,
    coming: Option<Receiver<Vec<Shared>>>,
}

pub enum Act {
    Page(usize),
}

impl Arrange {
    pub fn new() -> Arrange {
        Arrange { kinds: menu::kinds(), at: 0, scroll: Scroll::default(), drag: None, draft: None, shared: vec![], coming: None }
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
                let out = s.ui.off(id, x, "Remove", &o.label);
                let (over, _, click) = s.ui.touch(id + 1, r);
                let g = s.ui.flow(id + 2, over as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
                s.ui.card(s.p, r, 14.0, ink, paper, g);
                s.p.name(&o.label, FALLBACK, 14.5, 600.0, r.x + 14.0, r.y + 8.0, r.w - 70.0, false, ink, 1.0);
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
            s.ui.tile(430_000);
            let by = s.ui.carried(id + 2, 1);
            if by != 0 { swap = Some((i, (i as i32 + by).clamp(0, all.len() as i32 - 1) as usize)); }
            let g = s.ui.flow(id + 3, over as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            s.ui.card(s.p, r, 13.0, ink, s.paper, g);
            s.p.fill(r, 13.0, ink, 0.02 + 0.10 * lift);
            if s.ui.switch(s.p, id + 5, sw, on, ink, s.paper) { hide = Some((l.clone(), on)); }
            s.ui.called(l);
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
        if self.coming.is_none() && !policy::off("workshop") {
            let (tx, rx) = channel();
            later(move || { let _ = tx.send(super::workshop::slices()); wake(); });
            self.coming = Some(rx);
        }
        if let Some(l) = self.coming.as_ref().and_then(|r| r.try_recv().ok()) { self.shared = l; }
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
        let all: Vec<(String, String, &str, &str)> = PRESETS.iter().map(|p| (tr(p.0).into_owned(), tr(p.1).into_owned(), p.2, p.3))
            .chain(self.shared.iter().map(|o| (o.label.clone(), if o.by.is_empty() { o.says.clone() } else { format!("{}, {} {}", o.says, tr("by"), o.by) }, o.recipe.as_str(), o.kinds.as_str()))).collect();
        for (i, (label, says, steps, kinds)) in all.iter().enumerate() {
            let r = area(a.x - 6.0, y + i as f32 * 54.0 - off + 4.0, a.w + 12.0, 48.0);
            let (over, _, click) = s.ui.touch(440_100 + i as u32 * 2, r);
            let g = s.ui.flow(440_101 + i as u32 * 2, over as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            s.ui.card(s.p, r, 13.0, s.ink, s.paper, g);
            s.p.say(label, FALLBACK, 14.0, 600.0, r.x + 14.0, r.y + 5.0, r.w - 28.0, false, s.ink, 1.0);
            s.p.say(says, FALLBACK, 13.0, 400.0, r.x + 14.0, r.y + 25.0, r.w - 28.0, false, s.ink, 0.84);
            if click {
                d.name = Field::new(label);
                d.steps = Field::new(steps);
                (d.only, d.kinds, d.error) = (true, kinds.to_string(), None);
            }
        }
        self.scroll.tall = all.len() as f32 * 54.0 + 14.0;
        s.ui.end_scroll(s.p);
        let ok = found.is_ok() && !d.name.text.trim().is_empty();
        let solid = s.ui.flow(440_090, if ok { 1.0 } else { 0.25 }, 260.0, 30.0).clamp(0.0, 1.0);
        let save = s.button(440_050, area(a.x, foot, 150.0, 40.0), "Save", solid);
        let close = s.button(440_055, area(a.x + 158.0, foot, 110.0, 40.0), "Cancel", 0.0) || s.ui.key(windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE);
        // for everyone: only what has a name, works, and is not from the list already
        let new = !PRESETS.iter().any(|p| p.2 == d.steps.text.trim()) && !self.shared.iter().any(|o| o.recipe == d.steps.text.trim());
        if ok && new && !policy::off("workshop") && s.button(440_060, area(a.x + a.w - 96.0, foot, 96.0, 40.0), "Share", 0.0) {
            match Shared::new(&d.name.text, "x", &d.steps.text, &d.kinds, "") {
                Ok(o) => super::workshop::share_slice(&o.label, &o.recipe, &o.kinds),
                Err(e) => d.error = Some(e.to_string()),
            }
        }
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
    draft: Option<Watch>,
}

/// A rule on its way.
#[derive(Default)]
struct Watch {
    rule: Rule,
    /// Which of the ready-made things, and steps of their own.
    at: usize,
    steps: Field,
    only: Field,
    called: Field,
    /// The rule that is changed, or a new one.
    of: Option<Rule>,
    error: Option<String>,
}

impl Watched {
    /// What a new folder can do by itself: name, steps, kinds.
    fn ready() -> Vec<(String, String, String)> {
        let own = menu::changes().own.into_iter().filter(|o| watch::steps(&o.recipe).is_ok()).map(|o| (o.label, o.recipe, o.kinds));
        let to = ["jpg", "png", "webp", "mp4", "mp3", "pdf"].into_iter().map(|t| (format!("Turn into {}", show(t)), format!("to {t}"), String::new()));
        own.chain(to).chain([("Clean photo info".into(), "strip".into(), "image".into())]).chain(PRESETS.iter().map(|p| (p.0.into(), p.2.into(), p.3.into()))).collect()
    }

    fn change(r: &Rule) -> Watch {
        let all = Watched::ready();
        let at = all.iter().position(|a| a.1 == r.recipe && a.2 == r.kinds).unwrap_or(all.len());
        Watch { at, steps: Field::new(&r.recipe), only: Field::new(&r.only), called: Field::new(&r.called), of: Some(r.clone()), rule: r.clone(), error: None }
    }

    pub fn paint(&mut self, s: &mut Sheet, id: u32, (x, y, w): (f32, f32, f32)) -> f32 {
        if self.draft.is_some() { return self.form(s, id + 1000, (x, y, w)); }
        let mut y = y;
        y += s.body("A file that arrives in one of these folders is worked on by itself.", x, y, w) + 18.0;
        let mut rules = watch::rules();
        let (mut changed, mut gone) = (false, None);
        for (i, r) in rules.iter_mut().enumerate() {
            let k = id + 200 + i as u32 * 10;
            let t = watch::tally(r);
            let there = r.folder.is_dir();
            let told = !there || t.done > 0 || !t.failed.is_empty();
            let row = area(x - 6.0, y, w + 12.0, if !t.failed.is_empty() { 94.0 } else if told { 84.0 } else { 62.0 });
            let cross = area(row.x + row.w - 46.0, y + 14.0, 34.0, 34.0);
            let on = area(row.x + row.w - 112.0, y + 11.0, 56.0, 40.0);
            let retry = area(row.x + row.w - 16.0 - s.wide("Try again"), y + 53.0, s.wide("Try again"), 30.0);
            let (over, _, click) = s.ui.touch(k + 4, row);
            let g = s.ui.flow(k + 5, over as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
            s.ui.card(s.p, row, 14.0, s.ink, s.paper, g);
            let name = r.folder.file_name().unwrap_or(r.folder.as_os_str()).to_string_lossy().into_owned();
            let wide = s.p.wide(&name, 15.0, 600.0).min(w * 0.45);
            s.p.name(&name, FALLBACK, 15.0, 600.0, row.x + 16.0, y + 9.0, wide + 4.0, false, s.ink, 1.0);
            s.p.name(&r.folder.parent().map_or(String::new(), |p| p.display().to_string()), FALLBACK, 13.0, 400.0, row.x + 28.0 + wide, y + 11.0, w - wide - 160.0, false, s.ink, 0.72);
            s.p.say(&says(r), FALLBACK, 13.5, 400.0, row.x + 16.0, y + 33.0, w - 150.0, false, s.ink, 0.84);
            if told {
                let line = match (there, t.failed.first()) {
                    (false, _) => tr("This folder is not there right now").into(),
                    (_, None) => count(t.done, "file done", "files done"),
                    (_, Some((f, why))) if t.failed.len() == 1 => format!("{}. {}: {}", count(t.done, "file done", "files done"), f.file_name().unwrap_or_default().to_string_lossy(), tr(why)),
                    (_, Some((_, why))) => format!("{}, {}. {}", count(t.done, "file done", "files done"), count(t.failed.len(), "did not work", "did not work"), tr(why)),
                };
                s.p.say(&line, FALLBACK, 13.0, 500.0, row.x + 16.0, y + 57.0, w - 32.0 - if t.failed.is_empty() { 0.0 } else { retry.w + 14.0 }, false, s.ink, 0.92);
            }
            let mut other = false;
            if !t.failed.is_empty() && there {
                other |= retry.has(s.ui.input.at);
                if s.button(k + 6, retry, "Try again", 0.0) { watch::again(r); }
            }
            s.p.cross(cross.x + 17.0, cross.y + 17.0, 4.5, s.ink, 0.9);
            if s.ui.off(k, cross, "Remove", &name) { gone = Some(i); }
            if s.ui.switch(s.p, k + 2, on, r.on, s.ink, s.paper) { r.on = !r.on; changed = true; }
            s.ui.named(&name);
            other |= cross.has(s.ui.input.at) || on.has(s.ui.input.at);
            if click && !other { self.draft = Some(Watched::change(r)); }
            y += row.h + 8.0;
        }
        if let Some(i) = gone { rules.remove(i); changed = true; }
        if changed {
            watch::set(rules);
            send(Event::Changed);
        }
        y += 4.0;
        if s.button(id, area(x, y, s.wide("Watch a folder"), 42.0), "Watch a folder", 1.0) { self.draft = Some(Watch::default()); }
        y + 60.0
    }

    fn form(&mut self, s: &mut Sheet, id: u32, (x, y, w): (f32, f32, f32)) -> f32 {
        let Some(d) = &mut self.draft else { return y };
        let mut y = y;
        let half = w.min(560.0);
        let label = |s: &mut Sheet, t: &str, y: &mut f32| { s.p.say(t, FALLBACK, 13.5, 600.0, x, *y, w, false, s.ink, 0.92); *y += 25.0; };
        let hint = |s: &mut Sheet, t: &str, y: &mut f32| *y += s.p.say(t, FALLBACK, 13.0, 400.0, x, *y, w, false, s.ink, 0.8).1 + 18.0;
        label(s, "Folder", &mut y);
        let bw = s.wide("Choose");
        if s.button(id, area(x, y, bw, 38.0), "Choose", d.rule.folder.as_os_str().is_empty() as i32 as f32) {
            if let Ok(Some(f)) = shell::pick_folder("Watch this") { (d.rule.folder, d.error) = (f, None); }
        }
        let shown = if d.rule.folder.as_os_str().is_empty() { tr("None yet").to_string() } else { d.rule.folder.display().to_string() };
        s.p.say(&shown, FALLBACK, 14.0, 500.0, x + bw + 14.0, y + 9.0, w - bw - 20.0, false, s.ink, 0.95);
        y += 58.0;
        label(s, "What happens to a new file", &mut y);
        let all = Watched::ready();
        let mut names: Vec<&str> = all.iter().map(|a| a.0.as_str()).collect();
        names.push("My own steps");
        let (h, i) = s.ui.choice(s.p, id + 20, (x, y, half), &names, d.at.min(all.len()), s.ink, s.paper);
        if let Some(i) = i { (d.at, d.error) = (i, None); }
        y += h + 14.0;
        let own = d.at >= all.len();
        if own {
            if s.ui.field(s.p, id + 2, area(x, y, half, 42.0), &mut d.steps, "resize 1920 max | to webp", 14.5, s.ink, s.paper) { d.error = None; }
            y += 50.0;
            if let (Err(e), false) = (watch::steps(&d.steps.text), d.steps.text.trim().is_empty()) { hint(s, &e.to_string(), &mut y); } else { y += 6.0; }
        }
        y += 4.0;
        label(s, "And the original", &mut y);
        let then = Then::ALL.map(|t| t.2);
        let (h, i) = s.ui.choice(s.p, id + 100, (x, y, half), &then, d.rule.then as usize, s.ink, s.paper);
        if let Some(i) = i { d.rule.then = Then::ALL[i].0; }
        y += h + 10.0;
        hint(s, match d.rule.then { Then::Keep => "Only files that arrive from now on are taken.", Then::Move => "Files that are in the folder already are worked on too.", Then::Replace => "The original goes to the recycle bin." }, &mut y);
        if d.rule.then != Then::Replace {
            label(s, "Where results go", &mut y);
            let bw = s.wide("Choose");
            if s.button(id + 4, area(x, y, bw, 38.0), "Choose", 0.0) {
                if let Ok(Some(f)) = shell::pick_folder("Save here") { d.rule.out = f; }
            }
            let own = !d.rule.out.as_os_str().is_empty();
            let shown = if own { d.rule.out.display().to_string() } else { tr("A folder named Gyre inside it").to_string() };
            s.p.say(&shown, FALLBACK, 14.0, 500.0, x + bw + 14.0, y + 9.0, w - bw - 70.0, false, s.ink, 0.95);
            if own {
                let c = area(x + bw + 22.0 + s.p.wide(&shown, 14.0, 500.0).min(w - bw - 70.0), y + 4.0, 30.0, 30.0);
                s.p.cross(c.x + 15.0, c.y + 15.0, 4.5, s.ink, 0.9);
                if s.ui.off(id + 6, c, "Remove", &shown) { d.rule.out = PathBuf::new(); }
            }
            y += 58.0;
        }
        label(s, "Names of results", &mut y);
        s.ui.field(s.p, id + 8, area(x, y, half, 42.0), &mut d.called, "{name}", 14.5, s.ink, s.paper);
        y += 50.0;
        hint(s, "{name} is the name of the file. {date}, {time} and {n} work too. Empty means what the settings say.", &mut y);
        label(s, "Only these files", &mut y);
        s.ui.field(s.p, id + 10, area(x, y, half, 42.0), &mut d.only, "heic, scan_*", 14.5, s.ink, s.paper);
        y += 50.0;
        hint(s, "Endings or parts of a name, with commas. Empty means every file that fits.", &mut y);
        let (h, hit) = s.switch(id + 12, (x, y, half), "Folders inside it too", "", d.rule.deep);
        if hit { d.rule.deep = !d.rule.deep; }
        y += h + 10.0;
        let ok = !d.rule.folder.as_os_str().is_empty() && (!own || watch::steps(&d.steps.text).is_ok());
        let solid = s.ui.flow(id + 16, if ok { 1.0 } else { 0.25 }, 260.0, 30.0).clamp(0.0, 1.0);
        let name = if d.of.is_some() { "Save" } else { "Watch it" };
        let bw = s.wide(name).max(110.0);
        let save = s.button(id + 14, area(x, y, bw, 42.0), name, solid);
        let close = s.button(id + 17, area(x + bw + 8.0, y, s.wide("Cancel"), 42.0), "Cancel", 0.0) || s.ui.key(windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE);
        y += 52.0;
        if save {
            if !ok {
                d.error = Some(if d.rule.folder.as_os_str().is_empty() { "Choose a folder first".into() } else { watch::steps(&d.steps.text).err().map_or(String::new(), |e| e.to_string()) });
            } else {
                let (name, recipe, kinds) = if own { let t = d.steps.text.trim().to_string(); (t.clone(), t, d.of.as_ref().map(|o| o.kinds.clone()).unwrap_or_default()) } else { all[d.at].clone() };
                let r = Rule { name, recipe, kinds, on: true, only: d.only.text.trim().into(), called: d.called.text.trim().into(), ..d.rule.clone() };
                let mut rules = watch::rules();
                match rules.iter().position(|o| Some(o) == d.of.as_ref()) { Some(i) => rules[i] = r, None => rules.push(r) }
                watch::set(rules);
                send(Event::Changed);
                self.draft = None;
                return y;
            }
        }
        if let Some(e) = &d.error { y += s.body(e, x, y, w) + 8.0; }
        if close { self.draft = None; }
        y + 10.0
    }
}

/// `1 file done`, `12 files done`.
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", tr(if n == 1 { one } else { many }))
}

/// What a rule does, in a line.
fn says(r: &Rule) -> String {
    let mut t = tr(&r.name).to_string();
    if !r.only.is_empty() { t += &format!(", {} {}", tr("only"), r.only); }
    if r.deep { t += &format!(", {}", tr("with the folders inside it")); }
    match r.then { Then::Keep => {} Then::Move => t += &format!(", {}", tr("then the original moves to Originals")), Then::Replace => t += &format!(", {}", tr("in place of the original")) }
    t
}
