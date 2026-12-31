//! Skins made by other people, free to take. The list, the pictures and the skins are files on Gyre's website, made
//! from the folder `workshop` of the source. Everything in it was looked at before it got there.

use super::Sheet;
use crate::gpu::Gpu;
use crate::pictures::{later, Pictures};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::{shell, store};
use anyhow::{bail, Context, Result};
use gyre_skin::Skin;
use gyre_tools::menu::Shared;
use gyre_tools::net;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SITE: &str = "https://gyre.rip/workshop";
const FORM: &str = "https://github.com/1nf3rn0TV/gyre/issues/new?template=skin.yml";
const SLICE: &str = "https://github.com/1nf3rn0TV/gyre/issues/new?template=slice.yml";
/// GitHub refuses addresses that are longer than about this.
const LONGEST: usize = 7000;
const GAP: f32 = 24.0;
/// How wide the pictures are for their height.
const SHAPE: f32 = 1.6;

/// One skin somebody published.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub author: String,
    pub about: String,
    pub added: String,
    /// SHA-256 of the skin's text.
    pub hash: String,
}

/// A skin that arrived and was checked against the list.
pub struct Got {
    pub skin: Skin,
    pub from: store::From,
    /// The skin on this PC it is a newer version of.
    pub instead: Option<String>,
}

pub enum Act {
    Take(Box<Got>),
    /// Show the skin with this name on the page for skins.
    Show(String),
}

enum List {
    Coming(Receiver<Result<Vec<Offer>>>),
    Here(Arc<[Offer]>),
    Failed(String),
}

pub struct Workshop {
    list: Option<List>,
    asked: Instant,
    find: Field,
    scroll: Scroll,
    pictures: Pictures,
    /// Skins on their way.
    coming: HashMap<String, Receiver<Result<Got>>>,
    failed: HashMap<String, String>,
    /// What this PC has from here. Looking it up 120 times a second would be a waste.
    mine: HashMap<String, store::Taken>,
    /// Original text of the bundled skins available on this PC, by ID and SHA-256.
    bundled: HashMap<String, String>,
    looked: Option<Instant>,
    /// Asked for by a link on the website.
    want: Option<String>,
    note: Option<(String, Instant)>,
    /// Which of your own skins to publish.
    choosing: bool,
    own: Vec<Skin>,
}

fn local(path: &str) -> Option<PathBuf> {
    let d = cfg!(debug_assertions).then(|| std::env::var_os("GYRE_WORKSHOP")).flatten()?;
    Some(PathBuf::from(d).join(path))
}

/// A file of the workshop, no larger than `most`.
fn file(path: &str, most: u64) -> Result<Vec<u8>> {
    match local(path) {
        Some(p) => std::fs::read(&p).with_context(|| format!("There is no {}", p.display())),
        None => net::get(&format!("{SITE}/{path}"), "", most),
    }
}

/// `{"skins": [{"id", "name", "author", "about", "added", "hash"}]}`. Entries that make no sense are left out.
fn read(text: &[u8]) -> Result<Vec<Offer>> {
    let v: Value = serde_json::from_slice(text).context("The list of skins could not be read")?;
    let all = v.get("skins").and_then(Value::as_array).context("There is no list of skins")?;
    Ok(all.iter().filter_map(|o| {
        let t = |k: &str| o.get(k).and_then(Value::as_str).map(String::from);
        Some(Offer { id: t("id")?, name: t("name")?, author: t("author")?, about: t("about").unwrap_or_default(), added: t("added").unwrap_or_default(), hash: t("hash")?.to_lowercase() })
    }).filter(|o| is_id(&o.id) && o.hash.len() == 64 && o.hash.bytes().all(|b| b.is_ascii_hexdigit())).collect())
}

/// A plain name that cannot point anywhere else.
pub fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The list from the web, or the one from last time when there is no connection.
fn look() -> Result<Vec<Offer>> {
    let kept = store::workshop_dir().join("index.json");
    match file("index.json", 4 << 20).and_then(|b| Ok((read(&b)?, b))) {
        Ok((list, bytes)) => {
            if local("").is_none() {
                let _ = store::write(&kept, &String::from_utf8_lossy(&bytes));
            }
            Ok(list)
        }
        Err(e) => std::fs::read(&kept).ok().and_then(|b| read(&b).ok()).ok_or(e),
    }
}

fn fetch(o: &Offer, instead: Option<String>) -> Result<Got> {
    let bytes = file(&format!("{}/skin.txt", o.id), 1 << 20)?;
    let text = String::from_utf8(bytes)?.replace("\r\n", "\n");
    if net::hash(text.as_bytes()) != o.hash {
        bail!("{} did not arrive whole. Try again in a few minutes", o.name);
    }
    let skin = Skin::from_text(&text)?;
    Ok(Got { from: store::From { id: o.id.clone(), hash: o.hash.clone(), kept: net::hash(skin.to_text().as_bytes()) }, skin, instead })
}

fn picture(o: &Offer) -> Option<image::RgbaImage> {
    let kept = store::workshop_dir().join(format!("{}-{}.jpg", o.id, &o.hash[..12]));
    let bytes = match std::fs::read(&kept) {
        Ok(b) if local("").is_none() => b,
        _ => {
            let b = file(&format!("{}/preview.jpg", o.id), 4 << 20).ok()?;
            if local("").is_none() {
                std::fs::create_dir_all(store::workshop_dir()).ok()?;
                let _ = std::fs::write(&kept, &b);
            }
            b
        }
    };
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes));
    r.set_format(image::ImageFormat::Jpeg);
    let mut most = image::Limits::default();
    (most.max_image_width, most.max_image_height) = (Some(4000), Some(4000));
    r.limits(most);
    let i = r.decode().ok()?;
    // no larger than it is ever shown
    Some(if i.width() > 960 { i.resize(960, 960, image::imageops::FilterType::Triangle) } else { i }.to_rgba8())
}

/// Slices somebody shared, or the ones from last time when there is no connection. Each one is checked again here.
pub fn slices() -> Vec<Shared> {
    let kept = store::workshop_dir().join("slices.json");
    let bytes = match file("slices.json", 1 << 20) {
        Ok(b) => {
            if local("").is_none() { let _ = store::write(&kept, &String::from_utf8_lossy(&b)); }
            b
        }
        Err(_) => std::fs::read(&kept).unwrap_or_default(),
    };
    serde_json::from_slice::<Value>(&bytes).ok().and_then(|v| Some(v["slices"].as_array()?.iter().filter_map(Shared::read).collect())).unwrap_or_default()
}

/// The form for a slice of your own, filled in.
pub fn share_slice(name: &str, recipe: &str, kinds: &str) {
    shell::open(&format!("{SLICE}&title={}&name={}&steps={}&kinds={}", escaped(&format!("Slice: {name}")), escaped(name), escaped(recipe), escaped(kinds)));
}

/// For an address: everything but letters and digits as %XX.
pub fn escaped(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The form on GitHub, filled in as far as an address can carry it. The skin is on the clipboard as well.
fn publish(s: &Skin) -> Result<bool> {
    if s.author.trim().is_empty() || s.about.trim().is_empty() {
        bail!("Write who made {} and what it looks like first: author and about, at the top of its skin.toml", s.name);
    }
    let text = s.to_shared_text();
    shell::copy_text(&text)?;
    let mut url = format!("{FORM}&title={}", escaped(&format!("Skin: {}", s.name)));
    let all = format!("{url}&skin={}", escaped(&text));
    let whole = all.len() < LONGEST;
    if whole { url = all; }
    shell::open(&url);
    Ok(whole)
}

impl Workshop {
    pub fn new<'a>(included: impl Iterator<Item = &'a Skin>) -> Workshop {
        let bundled = included.map(|s| (s.id.clone(), net::hash(s.to_text().as_bytes()))).collect();
        Workshop { bundled, list: None, asked: Instant::now(), find: Field::new(""), scroll: Scroll::default(), pictures: Pictures::default(), coming: HashMap::new(), failed: HashMap::new(), mine: HashMap::new(), looked: None, want: None, note: None, choosing: false, own: vec![] }
    }

    /// Prefer the person's existing copy. A matching bundled skin needs no download.
    /// Keep bundled entries out of `mine` so updates can never overwrite the originals.
    fn open_id<'a>(&'a self, o: &'a Offer) -> Option<&'a str> {
        if let Some(t) = self.mine.get(&o.id) {
            return (t.hash == o.hash).then_some(t.here.as_str());
        }
        (self.bundled.get(&o.id) == Some(&o.hash)).then_some(o.id.as_str())
    }

    /// Take this one as soon as the list is there.
    pub fn want(&mut self, id: String) {
        self.want = Some(id);
        // the skin may be newer than the list
        if !matches!(self.list, Some(List::Coming(_))) { self.list = None; }
    }
    pub fn busy(&self) -> bool {
        matches!(self.list, Some(List::Coming(_))) || !self.coming.is_empty() || self.pictures.busy()
    }
    /// The skins on this PC changed.
    pub fn stale(&mut self) {
        self.looked = None;
    }

    fn start(&mut self) {
        let (s, r) = channel();
        later(move || { let _ = s.send(look()); });
        self.asked = Instant::now();
        self.list = Some(List::Coming(r));
    }

    fn take(&mut self, o: &Offer) {
        self.failed.remove(&o.id);
        // a skin that was changed by hand is kept, and the new version stands next to it
        let instead = self.mine.get(&o.id).filter(|t| !t.changed).map(|t| t.here.clone());
        let (s, r) = channel();
        let of = o.clone();
        later(move || { let _ = s.send(fetch(&of, instead)); });
        self.coming.insert(o.id.clone(), r);
    }

    pub fn paint(&mut self, s: &mut Sheet, gpu: &Gpu, a: Area, hidden: &BTreeSet<String>) -> Vec<Act> {
        let mut out = vec![];
        let ink = s.ink;
        if self.list.is_none() || matches!(self.list, Some(List::Here(_))) && self.asked.elapsed() > Duration::from_secs(1800) {
            self.start();
        }
        if let Some(List::Coming(r)) = &self.list {
            if let Ok(l) = r.try_recv() {
                self.list = Some(match l {
                    Ok(l) => List::Here(l.into()),
                    Err(e) => List::Failed(crate::jobs::plain(&e)),
                });
            }
        }
        if self.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.looked = Some(Instant::now());
            self.mine = store::taken();
        }
        let mut done = vec![];
        for (id, r) in &self.coming {
            if let Ok(g) = r.try_recv() { done.push((id.clone(), g)); }
        }
        for (id, g) in done {
            self.coming.remove(&id);
            match g {
                Ok(g) => out.push(Act::Take(Box::new(g))),
                Err(e) => { self.failed.insert(id, crate::jobs::plain(&e)); }
            }
        }

        // ----- the top -----
        let tall = s.title("Workshop", a.x - 2.0, a.y, 300.0, 36.0);
        let right = a.x + a.w;
        let bw = s.wide("Publish a skin");
        if s.button(300_000, area(right - bw, a.y + 4.0, bw, 40.0), "Publish a skin", if self.choosing { 1.0 } else { 0.0 }) {
            self.choosing = !self.choosing;
            self.note = None;
            self.own = store::all_skins().into_iter().filter(|e| !e.built_in).map(|e| e.skin).filter(|k| !self.mine.values().any(|t| t.here == k.id && !t.changed)).collect();
        }
        let fw = 240.0f32.min(right - bw - 12.0 - a.x - 250.0);
        if fw > 120.0 {
            s.ui.field(s.p, 300_004, area(right - bw - 12.0 - fw, a.y + 4.0, fw, 40.0), &mut self.find, "Search", 14.0, ink, s.paper);
        }
        let mut y = a.y + tall + 4.0;
        y += s.body("Skins from the community. Each one is free, and yours to change.", a.x, y, (a.w - bw - fw - 60.0).max(300.0)) + 14.0;

        // ----- publishing -----
        let shown = s.ui.flow(300_008, self.choosing as i32 as f32, 220.0, 27.0).clamp(0.0, 1.0);
        if shown > 0.01 {
            let text = match &self.note {
                Some((t, _)) => t.clone(),
                None if self.own.is_empty() => "You have no skin of your own yet. Open Skins and press Copy AI prompt, or change the files of a skin you took.".into(),
                None => "Pick one. Gyre copies it and opens a form on GitHub. Once it was looked at, everyone finds it here.".into(),
            };
            let l = s.p.text.line(&crate::words::tr(&text), FALLBACK, 14.0 * s.p.s, 400.0, (a.w - 44.0) * s.p.s, true).map_or(20.0, |l| l.h / s.p.s);
            let names: Vec<(usize, f32)> = self.own.iter().enumerate().map(|(i, k)| (i, s.wide(&k.name))).collect();
            let (mut x, mut rows) = (0.0, if names.is_empty() { 0.0 } else { 1.0 });
            let places: Vec<(f32, f32)> = names.iter().map(|(_, w)| {
                if x + w > a.w - 44.0 && x > 0.0 { (x, rows) = (0.0, rows + 1.0); }
                let at = (x, rows - 1.0);
                x += w + 8.0;
                at
            }).collect();
            let h = 32.0 + l + if rows > 0.0 { 12.0 + rows * 44.0 - 8.0 } else { 0.0 };
            let b = area(a.x, y, a.w, h * shown);
            s.p.glass(b, 18.0, ink, s.paper, 1.0);
            s.p.veil(b, 0.0, 0.0);
            s.p.say(&text, FALLBACK, 14.0, 400.0, a.x + 22.0, y + 16.0, a.w - 44.0, true, ink, shown);
            for ((i, w), (x, row)) in names.iter().zip(places) {
                if s.button(300_010 + *i as u32 * 3, area(a.x + 22.0 + x, y + 16.0 + l + 12.0 + row * 44.0, *w, 36.0), &self.own[*i].name, 0.0) && self.choosing {
                    self.note = Some((match publish(&self.own[*i]) {
                        Ok(true) => "The form is open in your browser, with the skin in it. Check it and press Create.".into(),
                        Ok(false) => "The form is open in your browser. The skin is copied: paste it into the box and press Create.".into(),
                        Err(e) => crate::jobs::plain(&e),
                    }, Instant::now()));
                }
            }
            s.p.lift();
            y += (h + 16.0) * shown;
        }

        // ----- the skins -----
        let view = area(a.x - 14.0, y, a.w + 28.0, a.y + a.h - y);
        let across = ((a.w + GAP) / (330.0 + GAP)).floor().clamp(1.0, 4.0);
        let cw = (a.w - GAP * (across - 1.0)) / across;
        let ph = cw / SHAPE;
        let ch = ph + 112.0;
        let place = |i: usize, off: f32| (a.x + (i as f32 % across) * (cw + GAP), y + 8.0 + (i as f32 / across).floor() * (ch + 10.0) - off);
        let list = match &self.list {
            Some(List::Here(l)) => l.clone(),
            Some(List::Failed(e)) => {
                let e = e.clone();
                let h = s.p.say(&e, FALLBACK, 15.0, 500.0, a.x, y + 12.0, 560.0, true, ink, 1.0).1;
                let w = s.wide("Try again");
                if s.button(300_006, area(a.x, y + 26.0 + h, w, 40.0), "Try again", 1.0) { self.list = None; }
                return out;
            }
            _ => {
                // the shape of what is coming
                let beat = if s.ui.still { 0.5 } else { 0.5 + 0.5 * (self.asked.elapsed().as_secs_f32() * 2.4).sin() };
                for i in 0..(across as usize * 2) {
                    let (x, cy) = place(i, 0.0);
                    s.p.fill(area(x, cy, cw, ph), 20.0, ink, 0.05 + 0.03 * beat);
                    s.p.fill(area(x + 4.0, cy + ph + 18.0, cw * 0.42, 14.0), 7.0, ink, 0.06 + 0.03 * beat);
                    s.p.fill(area(x + 4.0, cy + ph + 42.0, cw * 0.66, 11.0), 5.5, ink, 0.05 + 0.02 * beat);
                }
                return out;
            }
        };
        if let Some(w) = self.want.take() {
            match list.iter().find(|o| o.id == w) {
                Some(o) => match self.open_id(o) {
                    Some(id) => out.push(Act::Show(id.to_owned())),
                    None => self.take(o),
                },
                None => (self.choosing, self.note) = (true, Some(("That skin is not in the workshop any more.".into(), Instant::now()))),
            }
        }
        let words = self.find.text.to_lowercase();
        let seen: Vec<&Offer> = list.iter().filter(|o| words.split_whitespace().all(|w| format!("{} {} {}", o.name, o.author, o.about).to_lowercase().contains(w))).collect();
        let off = s.ui.scroll(s.p, view, &mut self.scroll);
        if seen.is_empty() {
            let t = if list.is_empty() { "The first skins are on their way." } else { "No skin fits that." };
            s.p.say(t, FALLBACK, 15.0, 500.0, a.x, y + 14.0, a.w, false, ink, 0.9);
        }
        for (i, o) in seen.iter().enumerate() {
            let (x, cy) = place(i, off);
            if !s.ui.sees(view, area(view.x, cy, view.w, ch)) {
                // the pictures of the next rows are there before the rows are
                if cy > view.y && cy < view.y + view.h * 2.0 { let of = (*o).clone(); self.pictures.ask(&format!("{} {}", o.id, o.hash), move || picture(&of)); }
                continue;
            }
            let id = 301_000 + list.iter().position(|l| l.id == o.id).unwrap_or(0) as u32 * 10;
            let pic = area(x, cy, cw, ph);
            let (hover, _, click) = s.ui.touch(id, pic);
            // the button under it does the same
            s.ui.told.pop();
            let z = s.ui.flow(id + 1, hover as i32 as f32, 90.0, 19.0).clamp(0.0, 1.0);
            s.p.fill(pic, 20.0, ink, 0.07);
            let of = (*o).clone();
            let got = self.pictures.get(gpu, &format!("{} {}", o.id, o.hash), move || picture(&of));
            let there = s.ui.flow(id + 2, got.is_some() as i32 as f32, 60.0, 16.0).clamp(0.0, 1.0);
            if let Some((b, _)) = &got {
                s.p.zoomed(b, pic, 20.0, there, 1.0 + 0.045 * z);
            }
            s.p.ring(area(pic.x + 0.75, pic.y + 0.75, pic.w - 1.5, pic.h - 1.5), 19.5, 1.5, ink, 0.12 + 0.5 * z);

            let open = self.open_id(o);
            let word = if self.coming.contains_key(&o.id) { "Coming" }
                else if open.is_some_and(|id| hidden.contains(id)) { "Restore" }
                else if open.is_some() { "Installed" }
                else if self.failed.contains_key(&o.id) { "Try again" }
                else if self.mine.contains_key(&o.id) { "Update" }
                else { "Get" };
            let bw = s.wide(word).max(76.0);
            let ty = cy + ph + 13.0;
            s.p.say(&o.name, FALLBACK, 16.0, 600.0, x + 4.0, ty, cw - bw - 18.0, false, ink, 1.0);
            s.p.say(&format!("Made by {}", o.author), FALLBACK, 13.0, 400.0, x + 4.0, ty + 22.0, cw - bw - 18.0, false, ink, 0.84);
            let solid = s.ui.flow(id + 3, (word != "Installed" && word != "Coming") as i32 as f32, 200.0, 26.0).clamp(0.0, 1.0);
            let pressed = s.button(id + 4, area(x + cw - bw, ty, bw, 36.0), word, solid);
            s.ui.about(word, &o.name);
            let says = self.failed.get(&o.id).unwrap_or(&o.about);
            s.p.say(says, FALLBACK, 13.5, 400.0, x + 4.0, ty + 46.0, cw - 8.0, true, ink, 0.9);
            if pressed || click {
                match (word, open) {
                    ("Installed" | "Restore", Some(id)) => out.push(Act::Show(id.to_owned())),
                    ("Coming", _) => {}
                    _ => self.take(o),
                }
            }
        }
        let rows = (seen.len() as f32 / across).ceil();
        self.scroll.tall = rows * (ch + 10.0) + 16.0;
        s.ui.end_scroll(s.p);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_leaves_out_what_makes_no_sense() {
        let h = "a".repeat(64);
        let t = format!(r#"{{"skins": [{{"id": "vinyl", "name": "Vinyl", "author": "Yume", "about": "A record.", "added": "2026-12-27", "hash": "{h}"}},
            {{"id": "../evil", "name": "x", "author": "y", "hash": "{h}"}}, {{"id": "short", "name": "x", "author": "y", "hash": "abc"}}, {{"id": "noname", "hash": "{h}"}}]}}"#);
        let l = read(t.as_bytes()).unwrap();
        assert_eq!(l.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["vinyl"]);
        assert!(read(b"[]").is_err() && read(b"<html>").is_err());
        for bad in ["", "a/b", "A", "a b", "..", "a.txt"] { assert!(!is_id(bad), "{bad}"); }
    }

    #[test]
    fn bundled_skins_open_without_a_duplicate_and_keep_personal_copies() {
        let s = gyre_skin::shipped("lunar-phase-medallion").unwrap();
        let mut shop = Workshop::new(std::iter::once(&s));
        let hash = net::hash(s.to_text().as_bytes());
        let index = serde_json::json!({"skins":[{"id":s.id,"name":s.name,"author":s.author,"hash":hash}]});
        let mut o = read(index.to_string().as_bytes()).unwrap().pop().unwrap();
        assert_eq!(shop.open_id(&o), Some(s.id.as_str()));
        o.hash = "0".repeat(64);
        assert_eq!(shop.open_id(&o), None, "a different version must still be downloadable");
        o.hash = hash.clone();
        shop.mine.insert(s.id.clone(), store::Taken { here: "my-copy".into(), hash, changed: true });
        assert_eq!(shop.open_id(&o), Some("my-copy"));
    }

    #[test]
    fn addresses_carry_a_skin_unharmed() {
        assert_eq!(escaped("a = \"é\"\n&"), "a%20%3D%20%22%C3%A9%22%0A%26");
    }
}
