//! Films and sounds from links: paste, choose, and watch them come in.

use super::Sheet;
use crate::float::Source;
use crate::gpu::Gpu;
use crate::loads::{self, Is, Load};
use crate::pictures::{later, Pictures};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::{app, jobs, shell, store};
use gyre_tools::helper::{self, Helper};
use gyre_tools::load::{self, Look, Want, What, FILMS, SONGS};
use gyre_tools::{link, net, prefs, CancelToken};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const ROW: f32 = 92.0;
const KINDS: [What; 3] = [What::Film, What::Sound, What::Mute];

enum Got {
    Page(Box<Look>),
    /// yt-dlp is not here yet.
    Needs,
    No(String),
}

/// A page that is being read, or was read.
struct Ask {
    url: String,
    stop: CancelToken,
    coming: Option<Receiver<Got>>,
    got: Option<Got>,
}
impl Drop for Ask {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

fn ask(url: &str) -> Ask {
    let (s, r) = channel();
    let (stop, url) = (CancelToken::new(), url.trim().to_string());
    let (st, u) = (stop.clone(), url.clone());
    later(move || {
        let _ = s.send(match load::look(&u, &st) {
            Ok(l) => Got::Page(Box::new(l)),
            Err(e) if e.is::<helper::Missing>() => Got::Needs,
            Err(e) => Got::No(jobs::plain(&e)),
        });
    });
    Ask { url, stop, coming: Some(r), got: None }
}

pub struct Downloads {
    url: Field,
    ask: Option<Ask>,
    /// When the last letter was typed.
    typed: Option<Instant>,
    want: Want,
    cut: bool,
    from: Field,
    to: Field,
    /// Which films of a list to take.
    ticks: Vec<bool>,
    more: bool,
    more_tall: f32,
    scroll: Scroll,
    pictures: Pictures,
    note: Option<(String, Instant)>,
    born: Instant,
    /// The link on the clipboard, and the number of what was copied.
    copied: (u32, Option<String>),
    ready: (bool, bool, Option<Instant>),
    version: (Option<Receiver<String>>, String),
    /// Where the hand went down on a finished one.
    grip: Option<((f32, f32), Vec<PathBuf>)>,
}

fn time(s: f64) -> String {
    let s = s.round() as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// The small picture of a film. It is kept, so the list is there at once next time.
fn thumb(url: &str) -> Option<image::RgbaImage> {
    let kept = store::thumbs_dir().join(format!("{}.jpg", &net::hash(url.as_bytes())[..24]));
    if let Some(i) = std::fs::read(&kept).ok().and_then(|b| image::load_from_memory_with_format(&b, image::ImageFormat::Jpeg).ok()) { return Some(i.to_rgba8()); }
    let b = net::get(url, "", 60_000_000).ok()?;
    let mut r = image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?;
    let mut most = image::Limits::default();
    (most.max_image_width, most.max_image_height) = (Some(24_000), Some(24_000));
    r.limits(most);
    let i = r.decode().ok()?.thumbnail(520, 520).to_rgb8();
    let _ = std::fs::create_dir_all(store::thumbs_dir());
    let _ = i.save_with_format(&kept, image::ImageFormat::Jpeg);
    Some(image::DynamicImage::ImageRgb8(i).to_rgba8())
}

/// The whole list that a film was opened from.
fn list_of(url: &str) -> Option<String> {
    if !url.contains("youtu") || !url.contains("v=") && !url.contains("youtu.be/") { return None; }
    let id: String = url.split("list=").nth(1)?.chars().take_while(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).collect();
    // mixes that a computer makes up have no end
    (id.len() > 10 && !id.starts_with("RD")).then(|| format!("https://www.youtube.com/playlist?list={id}"))
}

/// Choices with a second line, and one marker that slides between them.
fn chips(s: &mut Sheet, id: u32, (x, y, w): (f32, f32, f32), items: &[(String, String)], at: usize) -> (f32, Option<usize>) {
    let n = items.len().max(1);
    let two = items.iter().any(|i| !i.1.is_empty());
    let cw = s.ui.flow(id, ((w - 6.0) / n as f32).min(if two { 124.0 } else { 96.0 }), 260.0, 30.0);
    let h = s.ui.flow(id + 1, if two { 56.0 } else { 38.0 }, 260.0, 30.0);
    s.p.glass(area(x, y, cw * n as f32 + 6.0, h), 19.0, s.ink, s.paper, 1.0);
    let mx = s.ui.flow(id + 2, at as f32, 330.0, 30.0) * cw;
    s.ui.marker(s.p, area(x + 3.0 + mx, y + 3.0, cw, h - 6.0), 16.0, 1.0);
    let mut picked = None;
    for (i, (a, b)) in items.iter().enumerate() {
        let r = area(x + 3.0 + i as f32 * cw, y, cw, h);
        let (over, _, click) = s.ui.touch(id + 10 + i as u32, r);
        s.ui.one_of(id + 10, i == at, false);
        let c = mix(s.ink, s.ui.tone.text, under(i as f32 * cw, cw, mx, cw));
        let o = if over || i == at { 1.0 } else { 0.84 };
        if b.is_empty() || !two {
            s.p.mid(a, 13.5, 600.0, r.mid().0, r.mid().1, c, o);
        } else {
            s.p.mid(a, 14.0, 600.0, r.mid().0, r.mid().1 - 9.0, c, o);
            s.p.mid(b, 12.5, 500.0, r.mid().0, r.mid().1 + 10.0, c, 0.84);
        }
        if click && i != at { picked = Some(i); }
    }
    (h, picked)
}

/// A round button with a small drawing. It is called by what it does, and to what.
pub fn round(s: &mut Sheet, id: u32, (x, y): (f32, f32), (word, what): (&str, &str), draw: impl FnOnce(&Pen, Rgb)) -> bool {
    let r = area(x - 17.0, y - 17.0, 34.0, 34.0);
    let (over, held, click) = s.ui.touch(id, r);
    s.ui.about(word, what);
    let g = s.ui.flow(id + 1, over as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
    let k = s.ui.flow(id + 2, held as i32 as f32, 700.0, 30.0);
    s.p.dot(x, y, 17.0 - k * 1.5, s.ink, 0.08 + 0.10 * g);
    draw(s.p, s.ink);
    click
}

/// The way of a download as a bar. Without a number, a light runs along it.
pub fn way(s: &Sheet, a: Area, at: Option<f32>, clock: f32) {
    s.p.fill(a, a.h / 2.0, s.ink, 0.13);
    match at {
        Some(t) if t > 0.0 => s.ui.filled(s.p, area(a.x, a.y, (a.w * t).max(a.h), a.h)),
        Some(_) => {}
        None => {
            let t = if s.ui.still { 0.36 } else { (clock * 0.62).fract() };
            let (l, r) = ((t * 1.34 - 0.34).max(0.0), (t * 1.34).min(1.0));
            if r > l { s.ui.filled(s.p, area(a.x + a.w * l, a.y, (a.w * (r - l)).max(a.h), a.h)); }
        }
    }
}

impl Downloads {
    pub fn new() -> Downloads {
        Downloads {
            url: Field::new(""), ask: None, typed: None, want: Want::usual(), cut: false, from: Field::new(""), to: Field::new(""), ticks: vec![], more: false, more_tall: 600.0,
            scroll: Scroll::default(), pictures: Pictures::default(), note: None, born: Instant::now(), copied: (0, None), ready: (false, false, None), version: (None, String::new()), grip: None,
        }
    }
    /// Read this page now.
    pub fn open(&mut self, url: &str) {
        self.url.set(url.trim());
        self.start();
    }
    pub fn busy(&self) -> bool {
        self.pictures.busy() || self.ask.as_ref().is_some_and(|a| a.coming.is_some()) || loads::busy()
    }
    fn start(&mut self) {
        self.typed = None;
        self.note = None;
        (self.cut, self.from, self.to) = (false, Field::new(""), Field::new(""));
        self.ticks.clear();
        self.ask = Some(ask(&self.url.text));
    }
    fn say(&mut self, t: &str) {
        self.note = Some((t.into(), Instant::now()));
    }
    fn paste(&mut self) {
        match shell::paste_text().filter(|t| link::is_link(t)) {
            Some(t) => self.open(&t),
            None => self.say("There is no link on the clipboard. Copy one first."),
        }
    }

    /// What this page can give of what the person wants.
    fn fits(&self, l: Option<&Look>) -> Want {
        let mut w = self.want.clone();
        if l.is_some_and(|l| l.list.is_empty() && !l.film) && w.what != What::Sound { (w.what, w.file) = (What::Sound, prefs::get("load.song")); }
        if let Some(z) = l.filter(|_| w.most > 0).and_then(|l| l.sizes.iter().find(|z| z.name <= w.most)) { w.side = z.side; }
        if self.cut { (w.from, w.to) = (self.from.text.trim().into(), self.to.text.trim().into()); }
        w
    }

    fn take(&mut self) {
        let look = match self.ask.as_ref().and_then(|a| a.got.as_ref()) { Some(Got::Page(l)) => Some(&**l), _ => None };
        let want = self.fits(look);
        match look {
            Some(l) if !l.list.is_empty() => {
                let to = loads::folder().join(Some(gyre_tools::mail::clean(&l.title)).filter(|t| !t.is_empty()).unwrap_or_else(|| "Playlist".into()));
                for (i, e) in l.list.iter().enumerate().filter(|(i, _)| self.ticks.get(*i).copied().unwrap_or(true)) {
                    let small = Look { title: e.title.clone(), thumb: e.thumb.clone(), ..Default::default() };
                    loads::add(&e.url, Want { before: format!("{:02} ", i + 1), from: String::new(), to: String::new(), ..want.clone() }, Some(&small), Some(to.clone()));
                }
            }
            Some(l) if !l.picture.is_empty() => { loads::add(&l.picture, Want { what: What::Picture, before: l.title.clone(), ..Default::default() }, Some(l), None); }
            l => { loads::add(&self.url.text, want, l, None); }
        }
        self.url.set("");
        self.ask = None;
        self.note = None;
    }

    fn look(&mut self) {
        if self.ready.2.is_none_or(|t| t.elapsed() > Duration::from_millis(700)) {
            self.ready = (helper::is_ready(Helper::Links), helper::is_ready(Helper::Ffmpeg), Some(Instant::now()));
            if self.ready.0 && self.version.1.is_empty() && self.version.0.is_none() {
                let (s, r) = channel();
                later(move || { let _ = s.send(link::version()); });
                self.version.0 = Some(r);
            }
        }
        if let Some(v) = self.version.0.as_ref().and_then(|r| r.try_recv().ok()) {
            if let [title, note, v] = v.splitn(3, '|').collect::<Vec<_>>()[..] {
                self.version.1 = v.into();
                app::send(app::Event::Tell(title.into(), note.into()));
            } else {
                self.version.1 = v;
            }
            self.version.0 = None;
        }
        let n = unsafe { GetClipboardSequenceNumber() };
        if n != self.copied.0 { self.copied = (n, shell::paste_text().map(|t| t.trim().to_string()).filter(|t| link::is_link(t))); }
        if let Some(a) = &mut self.ask {
            if let Some(g) = a.coming.as_ref().and_then(|r| r.try_recv().ok()) {
                if let Got::Page(l) = &g { self.ticks = vec![true; l.list.len()]; }
                (a.got, a.coming) = (Some(g), None);
            }
            // yt-dlp came in the meantime
            if matches!(a.got, Some(Got::Needs)) && self.ready.0 { *a = ask(&a.url.clone()); }
        }
        if self.typed.is_some_and(|t| t.elapsed() > Duration::from_millis(450)) {
            self.typed = None;
            let t = self.url.text.trim();
            if !link::is_link(t) { self.ask = None; } else if self.ask.as_ref().is_none_or(|a| a.url != t) { self.start(); }
        }
    }

    pub fn paint(&mut self, s: &mut Sheet, gpu: &Gpu, a: Area, me: isize) {
        self.look();
        let (ink, paper) = (s.ink, s.paper);
        let clock = self.born.elapsed().as_secs_f32();
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        if s.ui.focus.is_none() && ctrl && s.ui.key(VIRTUAL_KEY(0x56)) { self.paste(); }

        // ----- the top: what does the work -----
        let tall = s.title("Downloads", a.x - 2.0, a.y, 320.0, 36.0);
        let right = a.x + a.w;
        let coming: Vec<Arc<jobs::Job>> = [Helper::Links, Helper::Ffmpeg].iter().filter_map(|h| jobs::coming(h.id())).collect();
        if !coming.is_empty() {
            let f = coming.iter().map(|j| j.look(|s| s.fraction)).sum::<f32>() / coming.len() as f32;
            let t = s.ui.flow(320_001, f, 60.0, 16.0).clamp(0.0, 1.0);
            s.p.say("Getting yt-dlp and FFmpeg", FALLBACK, 13.5, 500.0, right - 220.0, a.y + 5.0, 180.0, false, ink, 0.9);
            let w = s.p.wide(&format!("{:.0}%", f * 100.0), 13.5, 600.0);
            s.p.say(&format!("{:.0}%", f * 100.0), FALLBACK, 13.5, 600.0, right - w, a.y + 5.0, w + 4.0, false, ink, 1.0);
            way(s, area(right - 220.0, a.y + 32.0, 220.0, 6.0), Some(t), clock);
        } else if !(self.ready.0 && self.ready.1) {
            let l = format!("Get them, {} MB", helper::together(&loads::missing()));
            let w = s.wide(&l);
            if s.button(320_004, area(right - w, a.y + 4.0, w, 40.0), &l, 1.0) { loads::get_modules(); }
            let t = "Needs yt-dlp and FFmpeg, both free";
            let tw = s.p.wide(t, 13.5, 400.0);
            s.p.say(t, FALLBACK, 13.5, 400.0, right - w - tw - 16.0, a.y + 14.5, tw + 4.0, false, ink, 0.86);
        } else {
            let looking = self.version.0.is_some() && !self.version.1.is_empty();
            let l = if looking { "Looking" } else { "Update" };
            let w = s.wide("Looking").max(s.wide("Update"));
            if s.button(320_006, area(right - w, a.y + 4.0, w, 40.0), l, 0.0) && !looking {
                let (send, r) = channel();
                let had = self.version.1.clone();
                later(move || {
                    let _ = send.send(match link::renew_now(&CancelToken::new()) {
                        Ok((true, v)) => format!("yt-dlp {v}|new, it was {had}|{v}"),
                        Ok((false, v)) => format!("yt-dlp {v}|is up to date|{v}"),
                        Err(e) => format!("No update|{}|{had}", jobs::plain(&e)),
                    });
                });
                self.version.0 = Some(r);
            }
            if !self.version.1.is_empty() {
                let t = format!("yt-dlp {}", self.version.1);
                let tw = s.p.wide(&t, 13.5, 400.0);
                s.p.say(&t, FALLBACK, 13.5, 400.0, right - w - tw - 16.0, a.y + 14.5, tw + 4.0, false, ink, 0.86);
            }
        }

        // ----- everything below moves -----
        let top = a.y + tall + 14.0;
        let view = area(a.x - 14.0, top, a.w + 28.0, a.y + a.h - top);
        let off = s.ui.scroll(s.p, view, &mut self.scroll);
        let w = a.w.min(1160.0);
        let x = a.x + (a.w - w) / 2.0;
        let mut y = top + 10.0 - off;
        let start = y;

        // the line for the link
        let is = link::is_link(self.url.text.trim());
        let n = self.ticks.iter().filter(|t| **t).count();
        let (pw, dw) = (92.0, 142.0);
        let line = area(x, y, w - pw - dw - 16.0, 52.0);
        let before = self.url.text.chars().count();
        if s.ui.field(s.p, 320_010, line, &mut self.url, "Paste a link", 16.0, ink, paper) {
            // a whole link at once was pasted, so nobody is still typing
            let pasted = self.url.text.chars().count() > before + 7;
            self.typed = Some(if pasted { Instant::now() - Duration::from_secs(1) } else { Instant::now() });
        }
        let enter = s.ui.focus == Some(320_010) && s.ui.key(VK_RETURN);
        let fresh = self.copied.1.as_ref().is_some_and(|c| c != self.url.text.trim()) && self.ask.is_none();
        let glow = s.ui.flow(320_015, (fresh && !is) as i32 as f32, 200.0, 26.0).clamp(0.0, 1.0);
        if s.button(320_016, area(x + w - pw - dw - 8.0, y, pw, 52.0), "Paste", glow) { self.paste(); }
        let can = is && !(self.ticks.len() > 0 && n == 0);
        let solid = s.ui.flow(320_020, can as i32 as f32, 200.0, 26.0).clamp(0.0, 1.0);
        let l = if self.ticks.is_empty() { "Download".to_string() } else { format!("Download {n}") };
        if (s.button(320_022, area(x + w - dw, y, dw, 52.0), &l, solid) || enter && self.ask.as_ref().is_some_and(|a| a.url == self.url.text.trim())) && can {
            self.take();
        } else if enter && is {
            self.start();
        }
        y += 52.0;

        // something to say
        let old = self.note.as_ref().is_some_and(|n| n.1.elapsed() > Duration::from_secs(9));
        let o = s.ui.flow(320_026, (self.note.is_some() && !old) as i32 as f32, 200.0, 26.0).clamp(0.0, 1.0);
        if let Some((t, _)) = &self.note { s.p.say(t, FALLBACK, 13.5, 500.0, x + 4.0, y + 10.0, w, false, ink, 0.92 * o); }
        y += 16.0 + 20.0 * o;

        // ----- what the page has -----
        let got = self.ask.as_ref().map(|a| (a.url.clone(), a.got.is_some()));
        let mut look: Option<Look> = None;
        let mut again = false;
        let mut whole = None;
        let tall = match self.ask.as_ref().map(|a| &a.got) {
            None => 0.0,
            Some(Some(Got::Page(l))) if !l.list.is_empty() => 142.0 + 42.0 + l.list.len() as f32 * 34.0,
            Some(Some(Got::Page(_))) if self.cut => 142.0 + 54.0,
            Some(Some(Got::Needs | Got::No(_))) => 76.0,
            _ => 142.0,
        };
        let room = s.ui.flow(320_030, tall, 230.0, 29.0).max(0.0);
        if room > 1.0 {
            let b = area(x, y, w, room);
            s.p.glass(b, 20.0, ink, s.paper, 1.0);
            s.p.veil(b, 0.0, 0.0);
            let there = s.ui.flow(320_031, got.as_ref().is_some_and(|g| g.1) as i32 as f32, 160.0, 25.0).clamp(0.0, 1.0);
            let pic = area(x + 15.0, y + 15.0, 199.0, 112.0);
            let tx = pic.x + pic.w + 20.0;
            let tw = x + w - 20.0 - tx;
            match self.ask.as_ref().map(|a| &a.got) {
                Some(Some(Got::Page(l))) => {
                    s.p.fill(pic, 12.0, ink, 0.09);
                    if !l.thumb.is_empty() {
                        let u = l.thumb.clone();
                        let img = self.pictures.get(gpu, &u.clone(), move || thumb(&u));
                        let o = s.ui.flow(320_032, img.is_some() as i32 as f32, 90.0, 19.0).clamp(0.0, 1.0);
                        if let Some((b, _)) = &img { s.p.zoomed(b, pic, 12.0, o, 1.0); }
                    }
                    let high = s.p.text.line(&l.title, FALLBACK, 17.0 * s.p.s, 600.0, tw * s.p.s, true).map_or(22.0, |t| t.h / s.p.s);
                    let th = s.p.name(&l.title, FALLBACK, 17.0, 600.0, tx, y + 16.0, tw, high < 50.0, ink, there).1;
                    let facts: Vec<String> = [l.by.clone(), if !l.list.is_empty() { format!("{} films", l.list.len()) } else if l.live { "Live".into() } else if l.seconds > 0.0 { time(l.seconds) } else if !l.picture.is_empty() { "A picture".into() } else { String::new() }, l.site.clone()].into_iter().filter(|t| !t.is_empty()).collect();
                    s.p.say(&facts.join(", "), FALLBACK, 13.5, 400.0, tx, y + 20.0 + th, tw, false, ink, 0.86 * there);
                    let (mut bx, by) = (tx, y + 91.0);
                    if l.list.is_empty() && l.picture.is_empty() {
                        let bw = s.wide("Play");
                        if s.button(320_040, area(bx, by, bw, 36.0), "Play", 0.0) { app::send(app::Event::Float(Source::Link(self.url.text.trim().into()))); }
                        bx += bw + 8.0;
                        let bw = s.wide("Only a part");
                        let on = s.ui.flow(320_044, self.cut as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
                        if l.seconds > 0.0 && s.button(320_045, area(bx, by, bw, 36.0), "Only a part", on) { self.cut = !self.cut; }
                        bx += bw + 8.0;
                        if let Some(u) = list_of(&self.url.text) {
                            if s.button(320_048, area(bx, by, s.wide("The whole list"), 36.0), "The whole list", 0.0) { whole = Some(u); }
                        }
                    }
                    if !l.list.is_empty() {
                        let all = self.ticks.iter().all(|t| *t);
                        let word = if all { "None" } else { "All" };
                        if s.button(320_050, area(bx, by, s.wide("None"), 36.0), word, 0.0) { self.ticks.iter_mut().for_each(|t| *t = !all); }
                        for (i, e) in l.list.iter().enumerate() {
                            let r = area(x + 10.0, y + 142.0 + 8.0 + i as f32 * 34.0, w - 20.0, 34.0);
                            if !s.ui.sees(view, r) { continue; }
                            let on = self.ticks.get(i).copied().unwrap_or(true);
                            let (over, _, click) = s.ui.touch(322_000 + i as u32 * 3, r);
                            s.ui.is(crate::speak::Kind::Switch(on));
                            let g = s.ui.flow(322_001 + i as u32 * 3, over as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
                            let t = s.ui.flow(322_002 + i as u32 * 3, on as i32 as f32, 420.0, 30.0).clamp(0.0, 1.0);
                            s.p.fill(r, 10.0, ink, 0.07 * g);
                            let c = area(r.x + 10.0, r.y + 7.0, 20.0, 20.0);
                            s.p.ring(area(c.x + 0.75, c.y + 0.75, 18.5, 18.5), 6.0, 1.5, ink, 0.4 * (1.0 - t));
                            s.p.fill(c, 6.5, ink, t);
                            let (cx, cy) = c.mid();
                            s.p.line((cx - 4.5, cy + 0.5), (cx - 1.5, cy + 3.5), 2.0, paper, t);
                            s.p.line((cx - 1.5, cy + 3.5), (cx + 5.0, cy - 3.5), 2.0, paper, t);
                            let long = if e.seconds > 0.0 { time(e.seconds) } else { String::new() };
                            let lw = s.p.wide(&long, 13.5, 400.0);
                            s.p.name(&e.title, FALLBACK, 14.0, 500.0, r.x + 42.0, r.y + 7.5, r.w - 70.0 - lw, false, ink, 0.6 + 0.4 * t);
                            s.p.say(&long, FALLBACK, 13.5, 400.0, r.x + r.w - 14.0 - lw, r.y + 8.0, lw + 4.0, false, ink, 0.6 + 0.26 * t);
                            if click { self.ticks[i] = !on; }
                        }
                    }
                    if self.cut && l.list.is_empty() {
                        let cy = y + 142.0;
                        s.p.say("From", FALLBACK, 14.0, 500.0, tx, cy + 10.0, 60.0, false, ink, 0.9);
                        let hint = time(l.seconds);
                        s.ui.field(s.p, 320_060, area(tx + 48.0, cy, 104.0, 40.0), &mut self.from, "0:00", 14.5, ink, paper);
                        s.p.say("to", FALLBACK, 14.0, 500.0, tx + 166.0, cy + 10.0, 40.0, false, ink, 0.9);
                        s.ui.field(s.p, 320_064, area(tx + 192.0, cy, 104.0, 40.0), &mut self.to, &hint, 14.5, ink, paper);
                    }
                    look = Some((**l).clone());
                }
                Some(Some(Got::No(e))) => {
                    let bw = s.wide("Try again");
                    s.p.say(e, FALLBACK, 14.5, 500.0, x + 22.0, y + 18.0, w - bw - 60.0, true, ink, there);
                    again = s.button(320_070, area(x + w - bw - 18.0, y + 19.0, bw, 38.0), "Try again", 0.0);
                }
                Some(Some(Got::Needs)) => {
                    let l = if coming.is_empty() { format!("Get it, {} MB", helper::together(&loads::missing())) } else { "On its way".into() };
                    let bw = s.wide(&l);
                    s.p.say("yt-dlp reads the pages. It is free, comes once, and then this goes on by itself.", FALLBACK, 14.5, 500.0, x + 22.0, y + 18.0, w - bw - 60.0, true, ink, there);
                    if s.button(320_074, area(x + w - bw - 18.0, y + 19.0, bw, 38.0), &l, coming.is_empty() as i32 as f32) { loads::get_modules(); }
                }
                Some(None) => {
                    // the shape of what is coming
                    let beat = if s.ui.still { 0.5 } else { 0.5 + 0.5 * (clock * 2.4).sin() };
                    s.p.fill(pic, 12.0, ink, 0.06 + 0.04 * beat);
                    s.p.fill(area(tx, y + 22.0, tw * 0.62, 15.0), 7.5, ink, 0.07 + 0.04 * beat);
                    s.p.fill(area(tx, y + 48.0, tw * 0.34, 11.0), 5.5, ink, 0.06 + 0.03 * beat);
                    s.p.say("Reading the page", FALLBACK, 13.5, 500.0, tx, y + 99.0, tw, false, ink, 0.9);
                }
                None => {}
            }
            s.p.lift();
        }
        y += room + 16.0 * (room / 142.0).min(1.0);
        if again { self.start(); }
        if let Some(u) = whole { self.open(&u); }

        // ----- how it should be -----
        let still = look.as_ref().is_some_and(|l| !l.picture.is_empty());
        let want = self.fits(look.as_ref());
        let at = KINDS.iter().position(|k| *k == want.what).unwrap_or(0);
        let mut rx = x;
        if !still {
            let (kw, pick) = s.ui.segments(s.p, 320_100, rx, y, 38.0, &["Video", "Sound", "No sound"], at, ink, paper, None);
            if let Some(i) = pick {
                self.want.what = KINDS[i];
                self.want.file = prefs::get(if KINDS[i] == What::Sound { "load.song" } else { "load.film" });
                prefs::set("load.kind", ["film", "sound", "mute"][i]);
                app::send(app::Event::Changed);
            }
            rx += kw + 12.0;
            let sound = want.what == What::Sound;
            let of: &[(&str, &str)] = if sound { &SONGS } else { &FILMS };
            let names: Vec<&str> = of.iter().map(|f| f.1).collect();
            let at = of.iter().position(|f| f.0 == want.file).unwrap_or(0);
            if let (_, Some(i)) = s.ui.segments(s.p, if sound { 320_140 } else { 320_120 }, rx, y, 38.0, &names, at, ink, paper, None) {
                (self.want.what, self.want.file) = (want.what, of[i].0.into());
                prefs::set(if sound { "load.song" } else { "load.film" }, of[i].0);
                app::send(app::Event::Changed);
            }
        } else {
            s.p.say("This page has no film, but it has this picture.", FALLBACK, 14.0, 500.0, x + 4.0, y + 9.0, w - 120.0, false, ink, 0.9);
        }
        let on = s.ui.flow(320_160, self.more as i32 as f32, 230.0, 29.0).clamp(0.0, 1.0);
        let bw = s.wide("More");
        if s.button(320_161, area(x + w - bw, y, bw, 38.0), "More", on) { self.more = !self.more; }
        y += 50.0;
        if !still {
            let (items, at): (Vec<(String, String)>, usize) = if want.what == What::Sound {
                let sec = look.as_ref().map_or(0.0, |l| l.seconds);
                let about = |kbit: f64| if sec > 0.0 { gyre_tools::size((sec * kbit * 125.0) as u64) } else { String::new() };
                match want.file.as_str() {
                    "wav" => (vec![("Whole quality".into(), about(1536.0))], 0),
                    "flac" | "best" => (vec![("Whole quality".into(), look.as_ref().filter(|l| l.song > 0 && want.file == "best").map(|l| gyre_tools::size(l.song)).unwrap_or_default())], 0),
                    _ => {
                        let now = prefs::get("load.bits");
                        let best = match want.file.as_str() { "mp3" => about(245.0), _ => look.as_ref().filter(|l| l.song > 0).map(|l| gyre_tools::size(l.song)).unwrap_or_default() };
                        let l = [("best", "Best", best), ("320", "320 kbps", about(320.0)), ("192", "192 kbps", about(192.0)), ("128", "128 kbps", about(128.0))];
                        (l.iter().map(|i| (i.1.to_string(), i.2.clone())).collect(), l.iter().position(|i| i.0 == now).unwrap_or(0))
                    }
                }
            } else {
                let sizes: Vec<(u32, u64)> = match &look {
                    Some(l) if l.list.is_empty() => l.sizes.iter().filter(|z| z.name >= 144).take(8).map(|z| (z.name, z.bytes)).collect(),
                    _ => [0, 2160, 1440, 1080, 720, 480, 360].map(|h| (h, 0)).into(),
                };
                let at = if want.most == 0 { 0 } else { sizes.iter().position(|z| z.0 > 0 && z.0 <= want.most).unwrap_or(sizes.len().max(1) - 1) };
                let mute = want.what == What::Mute;
                let song = look.as_ref().map_or(0, |l| l.song);
                let mut v: Vec<(String, String)> = sizes.iter().map(|z| (load::sharp(z.0), if z.1 > 0 { gyre_tools::size(if mute { z.1.saturating_sub(song) } else { z.1 }) } else { String::new() })).collect();
                if v.is_empty() { v.push(("Best".into(), String::new())); }
                (v, at)
            };
            let (h, pick) = chips(s, if want.what == What::Sound { 320_200 } else { 320_240 }, (x, y, w), &items, at);
            if let Some(i) = pick {
                if want.what == What::Sound {
                    prefs::set("load.bits", ["best", "320", "192", "128"][i.min(3)]);
                } else {
                    let h = match &look { Some(l) if l.list.is_empty() => l.sizes.iter().filter(|z| z.name >= 144).nth(i).map_or(0, |z| z.name), _ => [0, 2160, 1440, 1080, 720, 480, 360][i.min(6)] };
                    // the sharpest of this page means the sharpest of every page
                    self.want.most = if i == 0 { 0 } else { h };
                    prefs::set("load.most", &self.want.most.to_string());
                }
                app::send(app::Event::Changed);
            }
            y += h + 14.0;
        }

        // ----- more -----
        if on > 0.01 {
            let b = area(x, y, w, self.more_tall * on);
            s.p.glass(b, 20.0, ink, s.paper, 1.0);
            s.p.veil(b, 0.0, 0.0);
            let cw = (w - 44.0 - 40.0) / 2.0;
            let half = prefs::LOADS.len() / 2;
            let l = s.opts(320_400, (x + 22.0, y + 20.0, cw), &prefs::LOADS[..half]);
            let r = s.opts(321_200, (x + 22.0 + cw + 40.0, y + 20.0, cw), &prefs::LOADS[half..]);
            let to = l.max(r) - y;
            self.more_tall = s.ui.flow(320_170, to, 230.0, 29.0);
            s.p.lift();
            y += self.more_tall * on + 14.0 * on;
        }

        // ----- the queue -----
        let all = loads::all();
        y += 12.0;
        if all.is_empty() {
            let o = if self.ask.is_some() { 0.0 } else { 0.84 };
            let o = s.ui.flow(320_180, o, 160.0, 25.0);
            s.p.mid("Paste the link of a page with a film or a song. YouTube, TikTok, Instagram, SoundCloud and more than a thousand others.", 14.0, 400.0, x + w / 2.0, y + 44.0, ink, o);
            y += 90.0;
        } else {
            let done = all.iter().filter(|l| l.is() == Is::Done).count();
            s.title("Queue", x, y, 300.0, 21.0);
            let mut bx = x + w;
            if done > 0 {
                let bw = s.wide("Clear finished");
                bx -= bw;
                if s.button(320_190, area(bx, y - 5.0, bw, 36.0), "Clear finished", 0.0) { loads::clear_done(); }
                bx -= 8.0;
            }
            let runs = all.iter().any(|l| matches!(l.is(), Is::Runs | Is::Waits));
            let held = all.iter().any(|l| l.is() == Is::Paused);
            if runs && all.len() - done > 1 || !runs && held {
                let word = if runs { "Pause all" } else { "Go on with all" };
                let bw = s.wide(word);
                if s.button(320_194, area(bx - bw, y - 5.0, bw, 36.0), word, 0.0) {
                    for l in &all { if runs { loads::pause(l) } else if l.is() == Is::Paused { loads::again(l) } }
                }
            }
            y += 42.0;
            for (i, l) in all.iter().rev().enumerate() {
                let id = 340_000 + (l.id % 4000) as u32 * 20;
                let ry = s.ui.flow(id, i as f32 * ROW, 260.0, 30.0);
                let r = area(x, y + ry, w, ROW - 8.0);
                if !s.ui.sees(view, r) { continue; }
                self.row(s, gpu, id, r, l, clock);
            }
            y += all.len() as f32 * ROW;
        }
        self.scroll.tall = y + 24.0 - start;
        s.ui.end_scroll(s.p);

        // a finished one can be dragged out, and into the wheel
        if let Some((from, files)) = &self.grip {
            if !s.ui.input.down {
                self.grip = None;
            } else if (from.0 - s.ui.input.at.0).hypot(from.1 - s.ui.input.at.1) > 6.0 {
                app::send(app::Event::DragOut(me, files.clone()));
                self.grip = None;
                s.ui.held = None;
            }
        }
    }

    fn row(&mut self, s: &mut Sheet, gpu: &Gpu, id: u32, r: Area, l: &Arc<Load>, clock: f32) {
        let (ink, st) = (s.ink, l.look(Clone::clone));
        let here = st.is == Is::Done && st.files.first().is_some_and(|f| f.exists());
        let over = r.has(s.ui.input.at) && s.ui.clip.is_none_or(|c| c.has(s.ui.input.at));
        let g = s.ui.flow(id + 1, over as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
        s.ui.card(s.p, r, 16.0, ink, s.paper, g);
        let pic = area(r.x + 12.0, r.y + 12.0, 107.0, r.h - 24.0);
        s.p.fill(pic, 9.0, ink, 0.09);
        if !st.thumb.is_empty() {
            let u = st.thumb.clone();
            let img = self.pictures.get(gpu, &u.clone(), move || thumb(&u));
            let o = s.ui.flow(id + 2, img.is_some() as i32 as f32, 90.0, 19.0).clamp(0.0, 1.0);
            if let Some((b, _)) = &img { s.p.zoomed(b, pic, 9.0, o, 1.0); }
        }
        let tx = pic.x + pic.w + 16.0;
        let my = r.y + r.h / 2.0;
        // ----- the buttons, from the right -----
        let mut bx = r.x + r.w - 32.0;
        if round(s, id + 4, (bx, my), ("Remove", &l.title()), |p, c| p.cross(bx, my, 4.5, c, 1.0)) { loads::remove(l); }
        bx -= 42.0;
        match st.is {
            Is::Runs | Is::Waits => {
                if round(s, id + 7, (bx, my), ("Pause", &l.title()), |p, c| { p.fill(area(bx - 5.0, my - 5.5, 3.4, 11.0), 1.2, c, 1.0); p.fill(area(bx + 1.6, my - 5.5, 3.4, 11.0), 1.2, c, 1.0); }) { loads::pause(l); }
                bx -= 27.0;
            }
            Is::Paused => {
                if round(s, id + 7, (bx, my), ("Go on", &l.title()), |p, c| p.shape_of(&[(bx - 3.6, my - 5.8), (bx + 6.0, my), (bx - 3.6, my + 5.8)], c, 1.0)) { loads::again(l); }
                bx -= 27.0;
            }
            Is::Failed => {
                let bw = s.wide("Try again");
                bx += 17.0 - bw;
                if s.button(id + 7, area(bx, my - 18.0, bw, 36.0), "Try again", 0.0) { loads::again(l); }
                bx -= 10.0;
            }
            Is::Done if here => {
                bx += 17.0;
                for (k, word) in ["Show", "Open"].into_iter().enumerate() {
                    let bw = s.wide(word);
                    bx -= bw;
                    if s.button(id + 7 + k as u32 * 3, area(bx, my - 18.0, bw, 36.0), word, 0.0) {
                        if let Some(f) = st.files.first() { if k == 0 { shell::reveal(f) } else { shell::open(&f.display().to_string()) } }
                    }
                    bx -= 8.0;
                }
            }
            Is::Done => bx += 17.0,
        }
        let tw = bx - tx - 14.0;
        if here && s.ui.input.hit && area(r.x, r.y, bx - r.x, r.h).has(s.ui.input.at) && s.ui.clip.is_none_or(|c| c.has(s.ui.input.at)) { self.grip = Some((s.ui.input.at, st.files.clone())); }

        // ----- the words -----
        let bar = s.ui.flow(id + 14, !matches!(st.is, Is::Done | Is::Failed) as i32 as f32, 200.0, 27.0).clamp(0.0, 1.0);
        let up = 7.0 * bar;
        s.p.name(&l.title(), FALLBACK, 14.5, 600.0, tx, r.y + 21.0 - up, tw, false, ink, 1.0);
        let mut side = vec![];
        if st.is == Is::Runs {
            if st.now.speed > 1000.0 { side.push(format!("{}/s", gyre_tools::size(st.now.speed as u64))); }
            if st.now.left > 0.5 && st.now.left < 360_000.0 { side.push(format!("{} left", time(st.now.left))); }
        }
        let side = side.join(", ");
        let sw = if side.is_empty() { 0.0 } else { s.p.wide(&side, 13.5, 400.0) + 6.0 };
        let mut words = loads::says(l, &st);
        if st.is == Is::Runs && st.now.of > 0 && st.now.at.is_some() && tw > 460.0 { words += &format!(" of {}", gyre_tools::size(st.now.of)); }
        if st.is == Is::Failed {
            s.p.say(&words, FALLBACK, 13.5, 400.0, tx, r.y + 43.0 - up, tw, false, ink, 0.92);
        } else {
            s.p.say(&words, FALLBACK, 13.5, 400.0, tx, r.y + 43.0 - up, tw - sw - 8.0, false, ink, 0.88);
            s.p.say(&side, FALLBACK, 13.5, 400.0, tx + tw - sw, r.y + 43.0 - up, sw + 6.0, false, ink, 0.88);
        }
        if bar > 0.02 {
            let t = s.ui.flow(id + 15, st.at, 70.0, 17.0).clamp(0.0, 1.0);
            let a = area(tx, r.y + r.h - 20.0, tw, 6.0);
            way(s, a, if st.is == Is::Runs && st.now.at.is_none() { None } else { Some(t) }, clock);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_knows_the_list_it_was_opened_from() {
        assert_eq!(list_of("https://www.youtube.com/watch?v=abc&list=PLav47HAVZMjnA3P7y&index=2").as_deref(), Some("https://www.youtube.com/playlist?list=PLav47HAVZMjnA3P7y"));
        assert_eq!((list_of("https://www.youtube.com/watch?v=abc&list=RDabcdefghijkl"), list_of("https://www.youtube.com/watch?v=abc"), list_of("https://a.org/?list=PLav47HAVZMjnA3P7y")), (None, None, None));
        assert_eq!((time(59.6), time(3725.0)), ("1:00".to_string(), "1:02:05".to_string()));
    }
}
