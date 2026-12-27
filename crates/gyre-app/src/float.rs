//! A file that stays on top of everything: a picture, a film, a GIF, a note, or a film from a link.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::media::Film;
use crate::pictures::later;
use crate::remote::Remote;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, jobs, shell, speak, store};
use anyhow::{Context, Result};
use gyre_tools::helper::{Helper, Missing};
use gyre_tools::kind::{ext_of, kind_of, Kind};
use gyre_tools::link::{self, Found};
use gyre_tools::subs::Cue;
use gyre_tools::{prefs, CancelToken};
use image::RgbaImage;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList, TBPF_NORMAL, TBPF_PAUSED};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Pictures with the seconds each one stays.
pub type Reel = Vec<(RgbaImage, f32)>;

#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    File(PathBuf),
    Link(String),
}

impl Source {
    /// A shortcut to a page stands for the page.
    pub fn of(f: PathBuf) -> Source {
        if ext_of(&f) == "url" {
            if let Some(l) = gyre_tools::text::read(&f).ok().and_then(|t| link::shortcut(&t)) { return Source::Link(l); }
        }
        Source::File(f)
    }
    fn text(&self) -> String {
        match self { Source::File(f) => f.display().to_string(), Source::Link(l) => l.clone() }
    }
    fn read(t: &str) -> Option<Source> {
        if link::is_link(t) { return Some(Source::Link(t.into())); }
        Some(PathBuf::from(t)).filter(|p| p.exists()).map(Source::File)
    }
}

enum Shows {
    Coming(Receiver<Result<Reel, String>>),
    Reel(Vec<(ID2D1Bitmap1, f32)>, f32),
    Film(Box<Film>),
    /// The field is the note itself.
    Note(Box<Field>),
    /// Asking what a page plays.
    Asking,
    /// A module is needed first, and maybe on its way.
    Needs(Option<Arc<jobs::Job>>),
    /// A file that can not be shown: its icon and name.
    Icon(Receiver<Option<RgbaImage>>, Option<ID2D1Bitmap1>),
    Broken(String),
}

/// What the person set for this window.
#[derive(Clone, PartialEq, Debug)]
pub struct Set {
    speed: f32,
    loud: f32,
    again: bool,
    /// 0 is none.
    sub: usize,
    track: usize,
    sharp: u32,
    solid: f32,
    keep: bool,
    bar: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Next,
    Back,
    Show,
    Open,
    Load,
    Copy,
    Close,
}

/// Shared by the window and its menu.
struct Shared {
    set: Set,
    film: bool,
    link: bool,
    subs: Vec<String>,
    tracks: Vec<String>,
    act: Option<Act>,
    /// The window is gone, or its menu.
    gone: bool,
    menu: bool,
}

enum Words {
    File(PathBuf),
    Web(String, String),
}

pub struct Float {
    win: Win,
    source: Source,
    title: String,
    shows: Shows,
    /// Its natural size in pixels, once that is known.
    size: Option<(f32, f32)>,
    /// The size of the window in its own units.
    view: (f32, f32),
    shared: Rc<RefCell<Shared>>,
    was: Set,
    said: f32,
    hint: String,
    /// Play or pause, shown large for a moment.
    sign: f32,
    /// The note changed and has to be written.
    edited: f32,
    moved: f32,
    closed: bool,
    /// Where the film goes on, once it is ready.
    from: Option<(f64, bool)>,
    words: Vec<(String, Words)>,
    cues: Vec<Cue>,
    reading: Option<Receiver<Vec<Cue>>>,
    /// Asking the page, or asking again for a sharper film.
    better: Option<Receiver<Result<Found, anyhow::Error>>>,
    next: Option<Box<Film>>,
    stop: CancelToken,
    tracks: Vec<(u32, String)>,
    remote: Option<Remote>,
    task: Option<ITaskbarList3>,
    /// It was on the screen, so it may come back.
    seen: bool,
    /// Only a look during a drag.
    peek: bool,
    /// How far ahead a sharper film has to load to meet the other one.
    lead: f64,
    ticked: i64,
    grab: Option<((i32, i32), (i32, i32), RECT)>,
    click: Option<(Instant, (i32, i32))>,
    before: Option<RECT>,
}

const NOTE: (f32, f32) = (320.0, 260.0);
const SOUND: (f32, f32) = (320.0, 96.0);
const ICON: (f32, f32) = (132.0, 146.0);
const PAGE: (f32, f32) = (360.0, 203.0);

/// The frames of a GIF or a moving WebP, the first page of a PDF, or the picture.
pub fn reel(f: &Path) -> Result<Reel> {
    use image::AnimationDecoder;
    let ext = ext_of(f);
    let frames = |f: image::Frames| -> Reel {
        f.take(600).flatten().map(|f| { let (a, b) = f.delay().numer_denom_ms(); (f.into_buffer(), (a as f32 / b.max(1) as f32 / 1000.0).max(0.02)) }).collect()
    };
    let open = || Ok::<_, anyhow::Error>(std::io::BufReader::new(std::fs::File::open(f)?));
    let moving = match ext.as_str() {
        "gif" => frames(image::codecs::gif::GifDecoder::new(open()?)?.into_frames()),
        "webp" => { let d = image::codecs::webp::WebPDecoder::new(open()?)?; if d.has_animation() { frames(d.into_frames()) } else { vec![] } }
        "png" | "apng" => { let d = image::codecs::png::PngDecoder::new(open()?)?; if d.is_apng()? { frames(d.apng()?.into_frames()) } else { vec![] } }
        _ => vec![],
    };
    if !moving.is_empty() {
        return Ok(moving);
    }
    let never = CancelToken::new();
    let cx = gyre_tools::Cx { say: &|_| {}, cancel: &never };
    let img = if kind_of(f) == Kind::Pdf {
        let mut first = None;
        let r = gyre_tools::pdf::draw(f, "", 160.0, cx, &mut |_, _, i| { first = Some(i); anyhow::bail!("one is enough") });
        if first.is_none() { r?; }
        first.context("This PDF has no pages")?
    } else {
        gyre_tools::run::open_picture(f, cx)?
    };
    let img = if img.width().max(img.height()) > 4096 { img.resize(4096, 4096, image::imageops::FilterType::Triangle) } else { img };
    Ok(vec![(img.to_rgba8(), 1.0)])
}

fn words_of(f: &Path) -> bool {
    matches!(kind_of(f), Kind::Code | Kind::Subs) || matches!(ext_of(f).as_str(), "txt" | "md" | "log" | "json")
}
/// Files that follow each other in a folder.
fn shown(f: &Path) -> bool {
    matches!(kind_of(f), Kind::Image | Kind::Gif | Kind::Video | Kind::Audio | Kind::Pdf)
}

/// Subtitles that lie next to a film: the same name, with or without a language.
fn beside(film: &Path) -> Vec<(String, Words)> {
    let (Some(dir), Some(stem)) = (film.parent(), film.file_stem().map(|s| s.to_string_lossy().to_lowercase())) else { return vec![] };
    let mut v: Vec<(String, Words)> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| matches!(ext_of(p).as_str(), "srt" | "vtt" | "ass" | "ssa" | "sub" | "sbv" | "lrc")).filter_map(|p| {
        let name = p.file_stem()?.to_string_lossy().to_string();
        let rest = name.to_lowercase().strip_prefix(&stem)?.to_string();
        if !rest.is_empty() && !rest.starts_with(['.', '_', '-', ' ']) { return None; }
        let tail = rest.trim_matches(['.', '_', '-', ' ']).to_string();
        Some((if tail.is_empty() { ext_of(&p).to_uppercase() } else { tail }, Words::File(p)))
    }).collect();
    v.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then(a.0.cmp(&b.0)));
    v
}

// ---------- windows that come back ----------

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    at: [i32; 4],
    time: f64,
    set: Set,
    source: String,
}

fn list() -> PathBuf {
    store::home().join("floats.txt")
}
fn read_list(t: &str) -> Vec<Saved> {
    t.lines().filter_map(|l| {
        let mut p = l.splitn(12, '\t');
        let mut n = || p.next()?.parse::<f64>().ok();
        let at = [n()? as i32, n()? as i32, n()? as i32, n()? as i32];
        let (time, speed, loud, solid, sharp) = (n()?, n()? as f32, n()? as f32, n()? as f32, n()? as u32);
        let flags = p.next()?.to_string();
        let source = p.next()?.to_string();
        Some(Saved { at, time, set: Set { speed, loud, again: flags.contains('r'), sub: flags.contains('s') as usize, track: 0, sharp, solid, keep: flags.contains('k'), bar: flags.contains('b') }, source })
    }).collect()
}
fn show_list(v: &[Saved]) -> String {
    v.iter().map(|s| {
        let flags: String = [(s.set.again, 'r'), (s.set.sub > 0, 's'), (s.set.keep, 'k'), (s.set.bar, 'b')].iter().filter(|f| f.0).map(|f| f.1).chain(['.']).collect();
        format!("{}\t{}\t{}\t{}\t{:.2}\t{}\t{}\t{}\t{}\t{flags}\t{}\n", s.at[0], s.at[1], s.at[2], s.at[3], s.time, s.set.speed, s.set.loud, s.set.solid, s.set.sharp, s.source)
    }).collect()
}
pub fn saved() -> Vec<Saved> {
    read_list(&std::fs::read_to_string(list()).unwrap_or_default())
}

impl Float {
    pub fn new(gpu: &Gpu, source: Source, at: Option<(i32, i32)>) -> Result<Float> {
        Float::make(gpu, source, at, None)
    }

    /// A look at a file during a drag. It leaves nothing behind.
    pub fn peek(gpu: &Gpu, file: PathBuf, at: (i32, i32)) -> Result<Float> {
        let mut f = Float::make(gpu, Source::File(file), Some(at), None)?;
        f.peek = true;
        Ok(f)
    }

    /// One that was open last time. Films wait where they were.
    pub fn again(gpu: &Gpu, s: &Saved) -> Option<Float> {
        let source = Source::read(&s.source)?;
        let mut f = Float::make(gpu, source, None, Some(s)).ok()?;
        let (r, _) = crate::overlay::screen_at((s.at[0] + s.at[2] / 2, s.at[1] + s.at[3] / 2));
        let (w, h) = (s.at[2].clamp(60, r.right - r.left), s.at[3].clamp(24, r.bottom - r.top));
        unsafe { SetWindowPos(f.win.hwnd, None, s.at[0].clamp(r.left - w / 2, r.right - 60), s.at[1].clamp(r.top - h / 2, r.bottom - 40), w, h, SWP_NOZORDER | SWP_NOACTIVATE).ok()? };
        let k = f.win.ui.scale;
        f.view = (w as f32 / k, h as f32 / k);
        Some(f)
    }

    fn make(gpu: &Gpu, source: Source, at: Option<(i32, i32)>, saved: Option<&Saved>) -> Result<Float> {
        let set = saved.map_or_else(|| Set { speed: 1.0, loud: prefs::num("float.loud") as f32 / 100.0, again: true, sub: 0, track: 0, sharp: prefs::num("link.sharp") as u32, solid: 1.0, keep: true, bar: prefs::on("float.bar") }, |s| s.set.clone());
        let win = Win::new(gpu, "Gyre", NOTE, (0.0, 0.0), at, WS_POPUP, WS_EX_TOPMOST | if set.bar { WS_EX_APPWINDOW } else { WS_EX_TOOLWINDOW })?;
        let shared = Rc::new(RefCell::new(Shared { set: set.clone(), film: false, link: false, subs: vec![], tracks: vec![], act: None, gone: false, menu: false }));
        let mut f = Float { win, source, title: String::new(), shows: Shows::Asking, size: None, view: NOTE, shared, was: set, said: 9.0, hint: String::new(), sign: 9.0, edited: -1.0, moved: -1.0, closed: false, from: saved.map(|s| (s.time, false)), words: vec![], cues: vec![], reading: None, better: None, next: None, stop: CancelToken::new(), tracks: vec![], remote: None, task: None, seen: false, peek: false, lead: 1.0, ticked: -1, grab: None, click: None, before: None };
        f.load(gpu, saved.is_some())?;
        Ok(f)
    }

    /// Show what `source` says. A window that has a place keeps it.
    fn load(&mut self, gpu: &Gpu, placed: bool) -> Result<()> {
        self.keep();
        self.stop.cancel();
        self.stop = CancelToken::new();
        (self.size, self.words, self.cues, self.reading, self.better, self.next, self.tracks, self.remote) = (None, vec![], vec![], None, None, None, vec![], None);
        let source = self.source.clone();
        self.shows = match &source {
            Source::Link(l) => {
                self.title = l.split("://").nth(1).unwrap_or(l).split('/').next().unwrap_or(l).trim_start_matches("www.").into();
                if !placed { self.view = PAGE; self.win.fit(PAGE.0, PAGE.1); }
                self.ask(l.clone());
                Shows::Asking
            }
            Source::File(file) => {
                self.title = jobs::title(std::slice::from_ref(file));
                let (s, r) = channel();
                let f = file.clone();
                match kind_of(file) {
                    Kind::Video => {
                        self.words = beside(file);
                        self.film(Film::open(gpu, file)?)
                    }
                    Kind::Audio => {
                        self.words = beside(file);
                        self.fixed(SOUND, placed);
                        self.film(Film::open(gpu, file)?)
                    }
                    Kind::Image | Kind::Gif | Kind::Pdf => {
                        later(move || { let _ = s.send(reel(&f).map_err(|e| jobs::plain(&e))); });
                        Shows::Coming(r)
                    }
                    _ if words_of(file) => {
                        self.fixed(NOTE, placed);
                        let mut f = Field::new(&gyre_tools::text::read(file)?.replace("\r\n", "\n"));
                        f.lines = true;
                        Shows::Note(Box::new(f))
                    }
                    _ => {
                        self.fixed(ICON, placed);
                        let (s, r) = channel();
                        later(move || { let _ = s.send(crate::pictures::thumb(&f, 256)); });
                        Shows::Icon(r, None)
                    }
                }
            }
        };
        if !self.words.is_empty() { self.shared.borrow_mut().set.sub = 1; self.was.sub = 0; } else { self.shared.borrow_mut().set.sub = 0; }
        self.facts();
        let _ = unsafe { SetWindowTextW(self.win.hwnd, &windows::core::HSTRING::from(&*self.title)) };
        self.moved = 0.0;
        Ok(())
    }

    /// Tell the menu what there is to choose from.
    fn facts(&self) {
        let mut s = self.shared.borrow_mut();
        s.film = matches!(self.shows, Shows::Film(_));
        s.link = matches!(self.source, Source::Link(_));
        s.subs = self.words.iter().map(|w| w.0.clone()).collect();
        s.tracks = self.tracks.iter().map(|t| t.1.clone()).collect();
    }

    fn fixed(&mut self, size: (f32, f32), placed: bool) {
        let s = self.win.ui.scale;
        self.size = Some((size.0 * s, size.1 * s));
        if !placed { self.view = size; self.win.fit(size.0, size.1); }
    }

    /// Give a new film what the person set.
    fn film(&mut self, mut f: Film) -> Shows {
        let s = self.shared.borrow().set.clone();
        f.endless(s.again);
        f.loud(s.loud as f64);
        if s.speed != 1.0 { f.speed(s.speed as f64); }
        f.play(self.from.is_none_or(|p| p.1));
        self.remote = Remote::new(self.win.hwnd, &self.title).ok();
        self.ticked = -1;
        Shows::Film(Box::new(f))
    }

    fn ask(&mut self, l: String) {
        let (sharp, stop, (s, r)) = (self.shared.borrow().set.sharp, self.stop.clone(), channel());
        std::thread::spawn(move || { let _ = s.send(link::find(&l, sharp, &stop)); app::wake(); });
        self.better = Some(r);
    }

    /// Whether the picture fills its window, so everything else lies on it.
    fn glass(&self) -> bool {
        matches!(self.shows, Shows::Reel(..)) || matches!(self.shows, Shows::Film(_)) && !self.sounds()
    }
    fn sounds(&self) -> bool {
        matches!(&self.source, Source::File(f) if kind_of(f) == Kind::Audio)
    }

    /// The first size: a third of the screen at most, and never larger than it is. After that, as large as the one before.
    fn start(&mut self, size: (f32, f32), placed: bool) {
        let old = self.size.replace(size);
        let s = self.win.ui.scale;
        if placed || old.is_some() { return; }
        let (r, _) = crate::overlay::screen_at(self.middle());
        let most = ((r.right - r.left) as f32 * 0.36 / s, (r.bottom - r.top) as f32 * 0.5 / s);
        let k = (most.0 / (size.0 / s)).min(most.1 / (size.1 / s)).min(1.0) / s;
        self.look((size.0 * k, size.1 * k));
    }
    /// Change the size of the window around its middle.
    fn look(&mut self, v: (f32, f32)) {
        self.view = (v.0.max(48.0), v.1.max(24.0));
        self.win.fit(self.view.0.round(), self.view.1.round());
        self.moved = 0.0;
    }
    fn middle(&self) -> (i32, i32) {
        let r = self.place();
        ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
    }
    fn place(&self) -> RECT {
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(self.win.hwnd, &mut r) };
        r
    }
    fn say(&mut self, t: String) {
        (self.hint, self.said) = (t, 0.0);
    }

    /// Write the note.
    fn keep(&mut self) {
        if let (Shows::Note(f), Source::File(file)) = (&self.shows, &self.source) {
            let t = f.text.replace('\n', "\r\n");
            if self.edited >= 0.0 && std::fs::write(file, t).is_err() {
                self.say("This file can not be written".into());
            }
        }
        self.edited = -1.0;
    }

    /// Write down where it is, so it can come back.
    fn remember(&mut self) {
        self.moved = -1.0;
        if !self.seen || self.peek { return; }
        let text = self.source.text();
        let mut v = saved();
        v.retain(|s| s.source != text);
        if !self.closed {
            let r = self.place();
            let time = if let Shows::Film(f) = &self.shows { f.time() } else { self.from.map_or(0.0, |f| f.0) };
            v.push(Saved { at: [r.left, r.top, r.right - r.left, r.bottom - r.top], time, set: self.shared.borrow().set.clone(), source: text });
        }
        let n = v.len().saturating_sub(40);
        if let Err(e) = store::write(&list(), &show_list(&v[n..])) { app::log(&format!("The list of windows: {e}")); }
    }

    /// The file after or before this one in its folder.
    fn beside_it(&self, forth: bool) -> Option<PathBuf> {
        let Source::File(now) = &self.source else { return None };
        let mut all: Vec<PathBuf> = std::fs::read_dir(now.parent()?).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_file() && shown(p)).collect();
        all.sort_by_cached_key(|p| gyre_tools::natural(&p.file_name().unwrap_or_default().to_string_lossy().to_lowercase()));
        let at = all.iter().position(|p| p == now)?;
        let to = if forth { (at + 1) % all.len() } else { (at + all.len() - 1) % all.len() };
        (to != at).then(|| all.swap_remove(to))
    }

    fn step(&mut self, gpu: &Gpu, forth: bool) {
        match self.beside_it(forth) {
            Some(f) => {
                (self.source, self.from) = (Source::File(f), None);
                if let Err(e) = self.load(gpu, false) { self.shows = Shows::Broken(jobs::plain(&e)); }
                self.say(self.title.clone());
            }
            None => self.say("There is nothing else in this folder".into()),
        }
    }

    fn read_words(&mut self, at: usize) {
        self.cues.clear();
        let Some((_, w)) = at.checked_sub(1).and_then(|i| self.words.get(i)) else { return };
        let (s, r) = channel();
        match w {
            Words::File(p) => {
                let p = p.clone();
                later(move || { let _ = s.send(gyre_tools::text::read(&p).map(|t| gyre_tools::subs::read(&t, &ext_of(&p))).unwrap_or_default()); });
            }
            Words::Web(u, e) => {
                let (u, e) = (u.clone(), e.clone());
                later(move || { let _ = s.send(gyre_tools::net::get(&u, "", 8_000_000).map(|b| gyre_tools::subs::read(&String::from_utf8_lossy(&b), &e)).unwrap_or_default()); });
            }
        }
        self.reading = Some(r);
    }

    /// Take over what the menu or a key changed.
    fn follow(&mut self) {
        let now = self.shared.borrow().set.clone();
        if now == self.was { return; }
        let old = std::mem::replace(&mut self.was, now.clone());
        if let Shows::Film(f) = &mut self.shows {
            if now.speed != old.speed { f.speed(now.speed as f64); }
            if now.loud != old.loud { f.loud(now.loud as f64); f.mute(false); }
            if now.again != old.again { f.endless(now.again); }
            if now.track != old.track { f.track(&self.tracks, now.track); }
        }
        if now.loud != old.loud { prefs::set("float.loud", &format!("{:.0}", now.loud * 100.0)); }
        if now.sub != old.sub { self.read_words(now.sub); }
        if now.sharp != old.sharp {
            if let Source::Link(l) = &self.source {
                self.stop.cancel();
                self.stop = CancelToken::new();
                self.ask(l.clone());
                self.say(format!("{}p", now.sharp));
            }
        }
        if now.keep && !old.keep {
            if let Some(s) = self.size { self.look((self.view.0, self.view.0 * s.1 / s.0)); }
        }
        if now.bar != old.bar {
            // the taskbar only looks at this when a window appears
            let h = self.win.hwnd;
            unsafe {
                let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) & !((WS_EX_APPWINDOW.0 | WS_EX_TOOLWINDOW.0) as isize);
                let _ = ShowWindow(h, SW_HIDE);
                SetWindowLongPtrW(h, GWL_EXSTYLE, ex | if now.bar { WS_EX_APPWINDOW.0 } else { WS_EX_TOOLWINDOW.0 } as isize);
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            }
            self.ticked = -1;
        }
        self.moved = 0.0;
    }

    /// How far the film is, on its button in the taskbar.
    fn taskbar(&mut self) {
        if self.peek || !self.win.visible() { return; }
        self.seen = true;
        let Shows::Film(f) = &self.shows else { return };
        let now = (f.time() * 2.0) as i64 * 2 + f.playing() as i64;
        if now == self.ticked { return; }
        self.ticked = now;
        if let Some(r) = &self.remote { r.playing(f.playing()); }
        if !self.was.bar || f.long() <= 0.0 { return; }
        if self.task.is_none() {
            self.task = unsafe { CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER) }.ok().filter(|t| unsafe { t.HrInit() }.is_ok());
        }
        if let Some(t) = &self.task {
            unsafe {
                let _ = t.SetProgressState(self.win.hwnd, if f.playing() { TBPF_NORMAL } else { TBPF_PAUSED });
                let _ = t.SetProgressValue(self.win.hwnd, (f.time() * 1000.0) as u64, (f.long() * 1000.0) as u64);
            }
        }
    }

    /// What threads have found out since the last frame.
    fn listen(&mut self, gpu: &Gpu) -> Result<()> {
        let placed = self.from.is_some();
        if let Shows::Coming(r) = &self.shows {
            match r.try_recv() {
                Ok(Ok(reel)) => {
                    let first = reel.first().map(|r| (r.0.width() as f32, r.0.height() as f32)).unwrap_or(NOTE);
                    self.shows = Shows::Reel(reel.iter().filter_map(|(i, s)| Some((bitmap(&gpu.d2d, i).ok()?, *s))).collect(), 0.0);
                    self.start(first, placed);
                    if !placed && self.said > 5.0 { self.say("Turn the wheel for its size. A right click shows the rest".into()); }
                    self.from = None;
                }
                Ok(Err(e)) => self.shows = Shows::Broken(e),
                Err(_) => {}
            }
        }
        if let Shows::Icon(r, b) = &mut self.shows {
            if let Ok(Some(i)) = r.try_recv() { *b = bitmap(&gpu.d2d, &i).ok(); }
        }
        if let Some(c) = self.reading.as_ref().and_then(|r| r.try_recv().ok()) {
            (self.cues, self.reading) = (c, None);
            if self.cues.is_empty() { self.say("These subtitles can not be read".into()); }
        }
        match self.better.as_ref().and_then(|r| r.try_recv().ok()) {
            Some(Ok(f)) => {
                self.better = None;
                if let Shows::Film(_) = &self.shows {
                    let mut new = Film::from(gpu, &f.video, f.sound.as_deref())?;
                    new.mute(true);
                    new.speed(self.was.speed as f64);
                    self.lead = 1.0;
                    self.next = Some(Box::new(new));
                    self.titles(&f);
                } else {
                    self.found(gpu, f)?;
                }
            }
            Some(Err(e)) => {
                self.better = None;
                if e.is::<Missing>() { self.shows = Shows::Needs(None) } else if !matches!(self.shows, Shows::Film(_)) { self.shows = Shows::Broken(jobs::plain(&e)) }
            }
            None => {}
        }
        // the other film takes over once it has caught up
        if let (Some(new), Shows::Film(old)) = (&mut self.next, &mut self.shows) {
            if new.failed() { self.next = None; } else if new.ready() && new.frame(gpu).is_some() && new.settled() {
                let off = new.time() - old.time();
                if !old.playing() || (-0.05..0.05).contains(&off) {
                    if off.abs() > 0.5 { new.seek(old.time()); } else {
                        new.mute(old.muted());
                        new.loud(self.was.loud as f64);
                        new.endless(self.was.again);
                        new.play(old.playing());
                        if let Some(n) = self.next.take() { self.shows = Shows::Film(n); }
                        self.tracks.clear();
                    }
                } else if !(0.0..12.0).contains(&off) {
                    // too late: load a little ahead and let the other one come
                    new.play(false);
                    new.seek(old.time() + self.lead * old.pace());
                    self.lead = (self.lead * 1.7).min(9.0);
                } else {
                    new.play(false);
                }
            }
        }
        if let Shows::Film(f) = &mut self.shows {
            if f.failed() {
                self.shows = Shows::Broken(if matches!(self.source, Source::Link(_)) { "This page does not let other players in" } else { "Windows can not play this file. Convert it to MP4 first" }.into());
            } else if f.ready() {
                if let Some((t, _)) = self.from.filter(|_| f.long() > 0.0) { f.seek(t); }
                if self.tracks.is_empty() {
                    let (all, at) = f.tracks();
                    if !all.is_empty() {
                        self.tracks = all;
                        (self.was.track, self.shared.borrow_mut().set.track) = (at, at);
                    }
                }
                match f.size() {
                    Some(s) if self.size.is_none() => self.start(s, placed),
                    // a link that is only sound
                    None if self.size.is_none() && !self.sounds() => self.fixed(SOUND, placed),
                    _ => {}
                }
                if f_long(&self.shows) { self.from = None; }
                self.facts();
            }
        }
        if let Shows::Needs(Some(job)) = &self.shows {
            match job.look(|s| s.end.clone()) {
                Some(Ok(_)) => if let Source::Link(l) = &self.source { let l = l.clone(); self.shows = Shows::Asking; self.ask(l); },
                Some(Err(e)) => self.shows = Shows::Broken(e.words()),
                None => {}
            }
        }
        Ok(())
    }

    fn titles(&mut self, f: &Found) {
        if !f.title.is_empty() { self.title = f.title.clone(); }
        if self.words.is_empty() { self.words = f.subs.iter().map(|s| (s.0.clone(), Words::Web(s.1.clone(), s.2.clone()))).collect(); }
        if let Some(r) = &self.remote { let _ = r.name(&self.title); }
        let _ = unsafe { SetWindowTextW(self.win.hwnd, &windows::core::HSTRING::from(&*self.title)) };
        self.facts();
    }
    fn found(&mut self, gpu: &Gpu, f: Found) -> Result<()> {
        self.titles(&f);
        let film = Film::from(gpu, &f.video, f.sound.as_deref())?;
        self.shows = self.film(film);
        self.facts();
        Ok(())
    }
}

fn f_long(s: &Shows) -> bool {
    matches!(s, Shows::Film(f) if f.ready())
}

/// 1:05 or 1:02:03
fn clock(t: f64) -> String {
    let t = t.max(0.0) as u64;
    if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) }
}

impl Drop for Float {
    fn drop(&mut self) {
        self.stop.cancel();
        self.keep();
        self.remember();
        self.shared.borrow_mut().gone = true;
    }
}

impl Panel for Float {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        self.listen(gpu)?;
        self.follow();
        self.taskbar();
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (glass, sounds) = (self.glass(), self.sounds() || matches!(self.shows, Shows::Film(_)) && !self.glass());
        let solid = self.was.solid;
        let (p, w, h) = self.win.begin_on(gpu, text, dress, ink, paper, 0.0)?;
        let ui = &mut self.win.ui;
        let whole = area(0.0, 0.0, w, h);
        let r = 14.0;
        let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let (ctrl, shift) = (down(VK_CONTROL), down(VK_SHIFT));
        let typing = ui.focus.is_some();
        let mut act = self.shared.borrow_mut().act.take();
        if ui.key(VK_ESCAPE) { if self.before.is_some() { act = None; self.click = Some((Instant::now(), (i32::MIN, 0))); } else { act = Some(Act::Close); } }
        let menu = ui.input.other && !typing;
        let here = whole.has(ui.input.at) || self.grab.is_some() || ui.ring.is_some();
        let over = ui.flow(1, here as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
        let mut busy = false;
        let mut set = self.was.clone();
        let mut hint: Option<String> = None;
        let mut sign = false;
        let cover = |size: (f32, f32)| { let k = (w / size.0).max(h / size.1); area((w - size.0 * k) / 2.0, (h - size.1 * k) / 2.0, size.0 * k, size.1 * k) };

        // the edges make it larger
        let (mx, my) = ui.input.at;
        let side = if !here || self.size.is_none() { (0, 0) } else { (if mx < 6.0 { -1 } else if mx > w - 7.0 { 1 } else { 0 }, if my < 6.0 { -1 } else if my > h - 7.0 { 1 } else { 0 }) };
        let on_edge = side != (0, 0) && ui.held.is_none();
        if on_edge || self.grab.is_some() {
            let d = self.grab.as_ref().map_or(side, |g| g.0);
            ui.cursor = Some(if d.0 == 0 { IDC_SIZENS } else if d.1 == 0 { IDC_SIZEWE } else if d.0 == d.1 { IDC_SIZENWSE } else { IDC_SIZENESW });
        }
        if ui.input.hit && on_edge { self.grab = Some((side, crate::overlay::cursor(), { let mut r = RECT::default(); unsafe { GetWindowRect(self.win.hwnd, &mut r)? }; r })); }
        if ui.input.up { self.grab = None; }

        match &mut self.shows {
            Shows::Coming(_) | Shows::Asking => {
                p.fill(whole, r, paper, 0.97);
                p.ring(area(0.5, 0.5, w - 1.0, h - 1.0), r, 1.0, ink, 0.14);
                let page = matches!(self.source, Source::Link(_));
                p.mid(if page { &self.title } else { "Opening" }, 14.0, 600.0, w / 2.0, h / 2.0 - if page { 12.0 } else { 0.0 }, ink, 0.95);
                if page {
                    // a light that glides from side to side
                    let t = 0.5 - 0.5 * (self.win.time * 2.1).cos();
                    let (bw, x) = (110.0, w / 2.0 - 55.0);
                    p.fill(area(x, h / 2.0 + 10.0, bw, 3.0), 1.5, ink, 0.16);
                    p.fill(area(x + t * (bw - 34.0), h / 2.0 + 10.0, 34.0, 3.0), 1.5, ink, 0.95);
                }
                busy = true;
            }
            Shows::Needs(job) => {
                p.fill(whole, r, paper, 0.97);
                p.ring(area(0.5, 0.5, w - 1.0, h - 1.0), r, 1.0, ink, 0.14);
                let i = Helper::Links.info();
                p.say("Films from links", &page.font, 19.0, 600.0, 20.0, 22.0, w - 60.0, false, ink, 1.0);
                p.say(&format!("This needs {}, free, {} MB", i.name, Helper::Links.left()), FALLBACK, 14.0, 500.0, 20.0, 54.0, w - 40.0, true, ink, 0.9);
                if let Some(j) = job {
                    let f = j.look(|s| s.fraction);
                    let f = ui.flow(40, f, 120.0, 22.0).clamp(0.0, 1.0);
                    p.fill(area(20.0, h - 38.0, w - 40.0, 5.0), 2.5, ink, 0.16);
                    ui.filled(&p, area(20.0, h - 38.0, (w - 40.0) * f, 5.0));
                    busy = true;
                } else if ui.button(&p, 41, area(20.0, h - 62.0, 104.0, 42.0), "Get it", 1.0, ink, paper) {
                    *job = Some(jobs::fetch(Helper::Links, None));
                }
            }
            Shows::Icon(_, b) => {
                let o = ui.flow(50, here as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
                p.fill(whole, r, paper, 0.55 + 0.40 * o);
                p.ring(area(0.5, 0.5, w - 1.0, h - 1.0), r, 1.0, ink, 0.10 + 0.08 * o);
                let side = (h - 62.0).min(w - 40.0).max(16.0);
                if let Some(b) = b {
                    let s = unsafe { b.GetSize() };
                    p.image(b, crate::pictures::fit(area((w - side) / 2.0, 18.0, side, side), (s.width, s.height)), 0.0, solid);
                }
                let tw = p.wide(&self.title, 13.0, 600.0).min(w - 20.0);
                p.name(&self.title, FALLBACK, 13.0, 600.0, (w - tw) / 2.0, h - 32.0, w - 20.0, false, ink, solid);
                busy = b.is_none();
            }
            Shows::Reel(all, at) => {
                let long: f32 = all.iter().map(|a| a.1).sum();
                *at = (*at + ui.dt * set.speed) % long.max(0.02);
                let mut left = *at;
                let now = all.iter().find(|a| { left -= a.1; left < 0.0 }).or(all.last());
                if let Some((b, _)) = now {
                    let s = unsafe { b.GetSize() };
                    p.placed(b, whole, r, cover((s.width, s.height)), solid);
                }
                busy = all.len() > 1;
            }
            Shows::Film(f) => {
                let mut bars = over;
                if sounds {
                    p.fill(whole, r, paper, 0.97 * solid);
                    p.ring(area(0.5, 0.5, w - 1.0, h - 1.0), r, 1.0, ink, 0.12);
                    p.name(&self.title, &page.font, 17.0, 600.0, 18.0, 16.0, w - 60.0, false, ink, 1.0);
                    bars = 1.0;
                } else if let Some(b) = f.frame(gpu) {
                    p.placed(&b, whole, r, cover(f.size().unwrap_or((16.0, 9.0))), solid);
                } else {
                    p.fill(whole, r, paper, 0.97);
                    p.mid("Opening", 14.0, 500.0, w / 2.0, h / 2.0, ink, 0.86);
                }
                if sounds { f.frame(gpu); }
                busy = f.playing() || !f.ready() || self.next.is_some() || self.better.is_some();
                let c = if glass { [1.0; 3] } else { ink };
                let long = f.long();
                // the words that are said right now
                if set.sub > 0 {
                    let t = f.time();
                    let now: Vec<&str> = self.cues.iter().filter(|c| c.from <= t && t < c.to).map(|c| c.text.as_str()).collect();
                    if !now.is_empty() && glass {
                        let size = (w * 0.042).clamp(12.0, 34.0);
                        if let Ok(l) = p.text.line(&now.join("\n"), FALLBACK, size * p.s, 600.0, w * 0.88 * p.s, true) {
                            let l = l.centred();
                            let (tw, th) = (l.w / p.s, l.h / p.s);
                            let y = h - th - 14.0 - 40.0 * bars.max(0.0) - h * 0.02;
                            p.fill(area((w - tw) / 2.0 - 10.0, y - 4.0, tw + 20.0, th + 8.0), 9.0, [0.0; 3], 0.62);
                            l.draw(p.d, ((w - tw) / 2.0 * p.s).round(), (y * p.s).round(), [1.0; 3], 1.0);
                        }
                    }
                }
                let mut toggle = ui.key(VK_MEDIA_PLAY_PAUSE) || !typing && ui.key(VK_SPACE);
                if ui.key(VK_MEDIA_STOP) && f.playing() { toggle = true; }
                if bars > 0.01 {
                    if glass { p.wash(area(0.0, h - 76.0, w, 76.0), 0.0, false, &[(0.0, [0.0; 3], 0.0), (1.0, [0.0; 3], 0.70 * bars)]); }
                    let y = h - 32.0;
                    let on = f.playing();
                    if ui.sign(10, area(8.0, y - 14.0, 36.0, 36.0), if on { "Pause" } else { "Play" }).2 { toggle = true; }
                    if on {
                        p.fill(area(19.0, y - 3.0, 4.0, 14.0), 1.5, c, bars);
                        p.fill(area(27.0, y - 3.0, 4.0, 14.0), 1.5, c, bars);
                    } else {
                        p.triangle(20.0, y - 4.0, 13.0, 16.0, c, bars);
                    }
                    // the speaker: a click turns it off, the wheel makes it louder
                    let spk = area(w - 44.0, y - 14.0, 36.0, 36.0);
                    let mute = f.muted() || set.loud <= 0.0;
                    if ui.sign(11, spk, "Sound").2 { f.mute(!f.muted()); if set.loud <= 0.0 { set.loud = 0.6; } }
                    ui.is(speak::Kind::Switch(!mute));
                    if spk.has(ui.input.at) && ui.input.turn != 0.0 {
                        set.loud = ((set.loud + ui.input.turn * 0.05) * 20.0).round().clamp(0.0, 20.0) / 20.0;
                        ui.input.turn = 0.0;
                        hint = Some(format!("Sound {:.0}%", set.loud * 100.0));
                    }
                    let (sx, sy) = (w - 32.0, y + 4.0);
                    p.shape_of(&[(sx - 5.0, sy - 3.0), (sx - 1.5, sy - 3.0), (sx + 3.0, sy - 7.0), (sx + 3.0, sy + 7.0), (sx - 1.5, sy + 3.0), (sx - 5.0, sy + 3.0)], c, bars);
                    if mute { p.line((sx + 6.5, sy - 3.0), (sx + 12.5, sy + 3.0), 1.7, c, bars); p.line((sx + 6.5, sy + 3.0), (sx + 12.5, sy - 3.0), 1.7, c, bars); } else {
                        for (i, d) in [(0.0f32, 6.5f32), (0.34, 10.0), (0.67, 13.5)] { if set.loud > i { p.line((sx + d, sy - 2.0 - d * 0.25), (sx + d, sy + 2.0 + d * 0.25), 1.7, c, bars); } }
                    }
                    let room = w > 250.0;
                    let times = if long <= 0.0 { crate::words::tr("Live").into_owned() } else { format!("{} / {}", clock(f.time()), clock(long)) };
                    let tw = if room { p.wide(&times, 12.0, 600.0) + 12.0 } else { 0.0 };
                    if room { p.say(&times, FALLBACK, 12.0, 600.0, w - 50.0 - tw + 6.0, y - 4.0, tw + 8.0, false, c, bars); }
                    let bar = area(54.0, y - 8.0, (w - 54.0 - 56.0 - tw).max(20.0), 24.0);
                    if long > 0.0 {
                        let (_, held, _) = ui.sign(12, bar, "Position in seconds");
                        ui.is(speak::Kind::Slide { now: f.time() as f32, min: 0.0, max: long as f32, step: 1.0 });
                        if let Some(t) = ui.moved(12, f.time() as f32, 0.0, long as f32, 1.0) { f.seek(t as f64); }
                        if held { let t = ((ui.input.at.0 - bar.x) / bar.w).clamp(0.0, 1.0) as f64 * long; if (t - f.time()).abs() > 0.05 { f.seek(t); } }
                        let t = (f.time() / long).clamp(0.0, 1.0) as f32;
                        p.fill(area(bar.x, y + 2.0, bar.w, 4.0), 2.0, c, 0.3 * bars);
                        p.fill(area(bar.x, y + 2.0, bar.w * t, 4.0), 2.0, c, bars);
                        p.dot(bar.x + bar.w * t, y + 4.0, 6.0, c, bars);
                    } else { p.fill(area(bar.x, y + 2.0, bar.w, 4.0), 2.0, c, 0.3 * bars); }
                }
                // waiting for the network
                let wait = ui.flow(60, f.waits() as i32 as f32, 60.0, 16.0).clamp(0.0, 1.0);
                if wait > 0.02 && glass {
                    let t = 0.5 - 0.5 * (self.win.time * 2.1).cos();
                    p.fill(area(w / 2.0 - 45.0, h / 2.0 - 1.5, 90.0, 3.0), 1.5, [1.0; 3], 0.35 * wait);
                    p.fill(area(w / 2.0 - 45.0 + t * 60.0, h / 2.0 - 1.5, 30.0, 3.0), 1.5, [1.0; 3], wait);
                }
                if toggle {
                    let on = f.playing();
                    if !on && f.ended() { f.seek(0.0); }
                    f.play(!on);
                    self.ticked = -1;
                    sign = true;
                }
                if !typing {
                    for (k, by) in [(VK_LEFT, -5.0), (VK_RIGHT, 5.0)] {
                        if ui.key(k) && long > 0.0 { f.seek(f.time() + if shift { by * 6.0 } else { by }); hint = Some(clock(f.time())); }
                    }
                    for (k, by) in [(VK_UP, 0.05), (VK_DOWN, -0.05)] {
                        if ui.key(k) { set.loud = ((set.loud + by) * 20.0).round().clamp(0.0, 20.0) / 20.0; hint = Some(format!("Sound {:.0}%", set.loud * 100.0)); }
                    }
                    for (k, by) in [(VK_OEM_PERIOD, 0.25), (VK_OEM_COMMA, -0.25)] {
                        if ui.key(k) { set.speed = ((set.speed + by) * 4.0).round().clamp(1.0, 12.0) / 4.0; hint = Some(format!("{}x", set.speed)); }
                    }
                    if ui.key(VK_M) { f.mute(!f.muted()); hint = Some(if f.muted() { "Muted" } else { "Sound" }.into()); }
                }
            }
            Shows::Note(f) => {
                p.fill(whole, r, paper, 0.97 * solid);
                p.ring(area(0.5, 0.5, w - 1.0, h - 1.0), r, 1.0, ink, 0.16);
                p.name(&self.title, &page.font, 14.0, 600.0, 18.0, 13.0, w - 64.0, false, ink, 0.9);
                if ui.field(&p, 20, area(8.0, 40.0, w - 16.0, h - 48.0), f, "Write something", 15.0, ink, paper) {
                    self.edited = 0.0;
                }
                if self.edited >= 0.0 { self.edited += ui.dt; }
                busy = self.edited >= 0.0;
            }
            Shows::Broken(e) => {
                p.fill(whole, r, paper, 0.97);
                p.ring(area(0.5, 0.5, w - 1.0, h - 1.0), r, 1.0, ink, 0.14);
                p.say(e, FALLBACK, 14.5, 500.0, 20.0, 22.0, w - 64.0, true, ink, 1.0);
            }
        }
        if !typing {
            if ui.key(VK_NEXT) || ui.key(VK_MEDIA_NEXT_TRACK) { act = Some(Act::Next); }
            if ui.key(VK_PRIOR) || ui.key(VK_MEDIA_PREV_TRACK) { act = Some(Act::Back); }
        }
        // the cross is there while the pointer is on it
        let x = area(w - 40.0, 8.0, 32.0, 32.0);
        let round = glass || matches!(self.shows, Shows::Icon(..));
        if glass { p.dot(x.x + 16.0, x.y + 16.0, 15.0, [0.0; 3], 0.55 * over); }
        let _ = round;
        p.cross(x.x + 16.0, x.y + 16.0, 5.0, if glass { [1.0; 3] } else { ink }, over);
        if ui.sign(2, x, "Close").2 { act = Some(Act::Close); }
        // play or pause, large for a moment
        self.sign += ui.dt;
        if sign && glass { self.sign = 0.0; }
        let o = ((0.7 - self.sign) / 0.45).clamp(0.0, 1.0);
        if o > 0.0 && glass {
            let (cx, cy, k) = (w / 2.0, h / 2.0, (h * 0.13).clamp(20.0, 52.0) * (1.0 + 0.25 * (1.0 - o)));
            p.dot(cx, cy, k, [0.0; 3], 0.6 * o);
            if matches!(&self.shows, Shows::Film(f) if f.playing()) { p.triangle(cx - k * 0.28, cy - k * 0.42, k * 0.72, k * 0.84, [1.0; 3], o); } else {
                for d in [-0.36, 0.10] { p.fill(area(cx + d * k, cy - k * 0.38, k * 0.26, k * 0.76), 2.0, [1.0; 3], o); }
            }
        }
        self.said += ui.dt;
        if let Some(t) = hint { (self.hint, self.said) = (t, 0.0); }
        let o = ((2.6 - self.said) / 0.4).clamp(0.0, 1.0);
        if o > 0.0 && w > 90.0 {
            let room = (w - 100.0).max(60.0);
            let tw = p.wide(&self.hint, 13.0, 600.0).min(room);
            let l = p.text.line(&crate::words::tr(&self.hint), FALLBACK, 13.0 * p.s, 600.0, room * p.s, true);
            let th = l.as_ref().map_or(18.0, |l| l.h / p.s);
            let a = area(12.0, 12.0, tw + 26.0, th + 14.0);
            p.fill(a, 15.0, [0.0; 3], 0.72 * o);
            if let Ok(l) = l { l.draw(p.d, (a.x + 13.0) * p.s, (a.y + 7.0) * p.s, [1.0; 3], o); }
        }
        let turn = std::mem::take(&mut ui.input.turn);
        if ctrl && !typing && ui.input.keys.contains(&(b'C' as u16)) { act = Some(Act::Copy); }
        // everywhere else it is held to move it
        let move_it = ui.input.hit && ui.held.is_none() && self.grab.is_none() && !(matches!(self.shows, Shows::Note(_)) && ui.input.at.1 > 40.0);
        if move_it { ui.input.down = false; }
        self.win.end(gpu)?;

        if let Some((side, from, was)) = self.grab {
            let c = crate::overlay::cursor();
            let k = self.win.ui.scale;
            let (dx, dy) = ((c.0 - from.0) * side.0, (c.1 - from.1) * side.1);
            let (w0, h0) = ((was.right - was.left) as f32, (was.bottom - was.top) as f32);
            let (mut nw, mut nh) = ((w0 + dx as f32).max(48.0 * k), (h0 + dy as f32).max(24.0 * k));
            let free = !glass || set.keep == shift;
            if !free {
                let z = if side.0 == 0 { nh / h0 } else if side.1 == 0 { nw / w0 } else { (nw / w0).max(nh / h0) };
                (nw, nh) = (w0 * z, h0 * z);
            } else if glass { set.keep = false; }
            let (x, y) = (if side.0 < 0 { was.right - nw as i32 } else { was.left }, if side.1 < 0 { was.bottom - nh as i32 } else { was.top });
            self.view = (nw / k, nh / k);
            let _ = unsafe { SetWindowPos(self.win.hwnd, None, x, y, nw as i32, nh as i32, SWP_NOZORDER | SWP_NOACTIVATE) };
            self.moved = 0.0;
        }
        if turn != 0.0 {
            if ctrl {
                set.solid = (set.solid + turn * 0.08).clamp(0.15, 1.0);
                self.say(format!("{:.0}% solid", set.solid * 100.0));
            } else if let Some(s) = self.size.filter(|_| !matches!(self.shows, Shows::Needs(_) | Shows::Broken(_))) {
                let (v, k) = (self.view, 1.1f32.powf(turn));
                let k = k.clamp(48.0 / v.0.min(v.1 * 2.0), 6000.0 / v.0.max(v.1));
                self.look((v.0 * k, v.1 * k));
                if glass { self.say(format!("{:.0}%", self.view.0 * self.win.ui.scale / s.0 * 100.0)); }
            }
        }
        if set != self.was { self.shared.borrow_mut().set = set; }
        if menu {
            app::send(app::Event::Menu(self.win.hwnd.0 as isize));
        }
        match act {
            Some(Act::Close) => self.closed = true,
            Some(Act::Next) => self.step(gpu, true),
            Some(Act::Back) => self.step(gpu, false),
            Some(Act::Show) => if let Source::File(f) = &self.source { shell::reveal(f) },
            Some(Act::Open) => shell::open(&self.source.text()),
            Some(Act::Load) => app::send(app::Event::Go(format!("load {}", self.source.text()))),
            Some(Act::Copy) => {
                match &self.source { Source::File(f) => shell::copy_files(std::slice::from_ref(f))?, Source::Link(l) => shell::copy_text(l)? }
                self.say("Copied".into());
            }
            None => {}
        }
        if self.edited > 0.8 { self.keep(); }
        if self.moved >= 0.0 { self.moved += self.win.ui.dt; }
        // the time of a film is written now and then
        if self.moved < 0.0 && matches!(&self.shows, Shows::Film(f) if f.playing()) && self.win.time % 15.0 < self.win.ui.dt { self.moved = 0.0; }
        if self.moved > 0.8 { self.remember(); }
        if move_it {
            let now = crate::overlay::cursor();
            let twice = self.click.take().is_some_and(|(t, at)| t.elapsed().as_millis() < 420 && (at.0 - now.0).abs() < 5 && (at.1 - now.1).abs() < 5);
            if twice {
                match (&self.shows, &self.source) {
                    (Shows::Icon(..), Source::File(f)) => shell::open(&f.display().to_string()),
                    _ => self.large(),
                }
            } else if let (true, Source::File(f)) = (ctrl, &self.source) {
                app::send(app::Event::DragOut(self.win.hwnd.0 as isize, vec![f.clone()]));
            } else {
                self.click = Some((Instant::now(), now));
                self.moved = 0.0;
                // Windows moves the window itself, with its snapping and all
                unsafe {
                    let _ = ReleaseCapture();
                    let _ = PostMessageW(Some(self.win.hwnd), WM_SYSCOMMAND, WPARAM(0xF012), LPARAM(0));
                }
            }
        } else if self.click.is_some_and(|c| c.1 .0 == i32::MIN) {
            self.click = None;
            self.large();
        }
        self.win.lively = busy || self.said < 3.0 || self.sign < 1.0 || self.moved >= 0.0 || self.grab.is_some() || self.reading.is_some();
        if self.closed {
            self.remember();
            app::send(app::Event::Closed(self.win.hwnd.0 as isize));
        }
        Ok(())
    }

    fn menu(&mut self, gpu: &Gpu) -> Result<Option<Box<dyn Panel>>> {
        if std::mem::replace(&mut self.shared.borrow_mut().menu, true) { return Ok(None); }
        Ok(Some(Box::new(Menu::new(gpu, self.shared.clone())?)))
    }

    fn leave(&mut self) {
        self.closed = true;
    }

    fn files(&mut self, files: Vec<PathBuf>) {
        for f in files {
            if matches!(self.shows, Shows::Film(_)) && kind_of(&f) == Kind::Subs {
                self.words.push((jobs::title(std::slice::from_ref(&f)), Words::File(f)));
                self.shared.borrow_mut().set.sub = self.words.len();
                self.facts();
            } else {
                app::send(app::Event::Float(Source::of(f)));
            }
        }
    }
}

impl Float {
    /// As large as the screen, and back.
    fn large(&mut self) {
        if !self.glass() { return; }
        let now = self.place();
        let k = self.win.ui.scale;
        let to = match self.before.take() {
            Some(r) => r,
            None => {
                let (Some(size), (r, _)) = (self.size, crate::overlay::screen_at(self.middle())) else { return };
                self.before = Some(now);
                let (sw, sh) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
                let z = (sw / size.0).min(sh / size.1);
                let (w, h) = (size.0 * z, size.1 * z);
                let (x, y) = (r.left as f32 + (sw - w) / 2.0, r.top as f32 + (sh - h) / 2.0);
                RECT { left: x as i32, top: y as i32, right: (x + w) as i32, bottom: (y + h) as i32 }
            }
        };
        self.view = ((to.right - to.left) as f32 / k, (to.bottom - to.top) as f32 / k);
        let _ = unsafe { SetWindowPos(self.win.hwnd, None, to.left, to.top, to.right - to.left, to.bottom - to.top, SWP_NOZORDER) };
        self.moved = 0.0;
    }
}

// ---------- its menu ----------

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Speed,
    Loud,
    Solid,
    Again,
    Keep,
    Bar,
    Sub,
    Track,
    Sharp,
    Do(&'static str, Act),
    Gap,
}

impl Row {
    fn tall(self) -> f32 {
        match self { Row::Speed | Row::Loud | Row::Solid => 50.0, Row::Gap => 11.0, _ => 36.0 }
    }
}

pub struct Menu {
    win: Win,
    shared: Rc<RefCell<Shared>>,
    rows: Vec<Row>,
    /// It was in front once, so it may close when it no longer is.
    front: bool,
}

const WIDE: f32 = 262.0;

impl Menu {
    fn new(gpu: &Gpu, shared: Rc<RefCell<Shared>>) -> Result<Menu> {
        let mut rows = vec![];
        {
            let s = shared.borrow();
            if s.film { rows.extend([Row::Speed, Row::Loud]); }
            rows.extend([Row::Solid, Row::Gap]);
            if !s.subs.is_empty() { rows.push(Row::Sub); }
            if s.tracks.len() > 1 { rows.push(Row::Track); }
            if s.link { rows.push(Row::Sharp); }
            if s.film { rows.push(Row::Again); }
            rows.extend([Row::Keep, Row::Bar, Row::Gap]);
            if !s.link { rows.extend([Row::Do("Next in the folder", Act::Next), Row::Do("The one before", Act::Back), Row::Do("Show in its folder", Act::Show)]); }
            if s.link { rows.push(Row::Do("Download", Act::Load)); }
            rows.extend([Row::Do(if s.link { "Open the page" } else { "Open" }, Act::Open), Row::Do("Copy", Act::Copy), Row::Do("Close", Act::Close)]);
        }
        let h: f32 = rows.iter().map(|r| r.tall()).sum::<f32>() + 16.0;
        let c = crate::overlay::cursor();
        let (_, k) = crate::overlay::screen_at(c);
        let near = (c.0 + (WIDE * k / 2.0) as i32 + 2, c.1 + (h * k / 2.0) as i32 + 2);
        let win = Win::new(gpu, "Gyre", (WIDE, h), (0.0, 0.0), Some(near), WS_POPUP, WS_EX_TOPMOST | WS_EX_TOOLWINDOW)?;
        Ok(Menu { win, shared, rows, front: false })
    }
    /// The menu of a window with everything, for a picture of it.
    pub fn sample(gpu: &Gpu) -> Result<Menu> {
        let set = Set { speed: 1.25, loud: 0.7, again: true, sub: 1, track: 0, sharp: 1080, solid: 1.0, keep: true, bar: false };
        Menu::new(gpu, Rc::new(RefCell::new(Shared { set, film: true, link: false, subs: vec!["English".into()], tracks: vec!["English".into(), "French".into()], act: None, gone: false, menu: true })))
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        self.shared.borrow_mut().menu = false;
    }
}

impl Panel for Menu {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }
    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let (ink, paper) = colours(&dress.skin.page);
        let (p, w, h) = self.win.begin_on(gpu, text, dress, ink, paper, 0.0)?;
        p.fill(area(0.0, 0.0, w, h), 16.0, paper, 0.98);
        p.ring(area(0.5, 0.5, w - 1.0, h - 1.0), 16.0, 1.0, ink, 0.16);
        let ui = &mut self.win.ui;
        let mut s = self.shared.borrow_mut();
        let mut close = s.gone || ui.key(VK_ESCAPE) || ui.input.other;
        // one light that glides to the row under the pointer
        let mut y = 8.0;
        let mut lit = None;
        for r in &self.rows {
            if area(0.0, y, w, r.tall()).has(ui.input.at) && *r != Row::Gap { lit = Some((y, r.tall())); }
            y += r.tall();
        }
        let o = ui.flow(1, lit.is_some() as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
        if let Some((y, t)) = lit {
            if o < 0.05 { ui.springs.insert(2, gyre_wheel::Spring::at(y)); ui.springs.insert(3, gyre_wheel::Spring::at(t)); }
            let (y, t) = (ui.flow(2, y, 420.0, 36.0), ui.flow(3, t, 420.0, 36.0));
            p.fill(area(6.0, y, w - 12.0, t), 11.0, ink, 0.10 * o);
        }
        let mut y = 8.0;
        for (i, r) in self.rows.iter().enumerate() {
            let id = 10 + i as u32 * 10;
            let a = area(6.0, y, w - 12.0, r.tall());
            let cycle = |ui: &mut Ui, name: &str, now: &str| -> bool {
                let vw = p.wide(now, 13.5, 600.0).min(120.0);
                p.say(name, FALLBACK, 13.5, 600.0, 18.0, y + 9.0, w - 60.0 - vw, false, ink, 0.96);
                p.say(now, FALLBACK, 13.5, 600.0, w - 32.0 - vw, y + 9.0, 122.0, false, ink, 0.80);
                p.line((w - 24.0, y + 14.0), (w - 20.0, y + 18.0), 1.6, ink, 0.8);
                p.line((w - 20.0, y + 18.0), (w - 24.0, y + 22.0), 1.6, ink, 0.8);
                ui.touch(id, a).2
            };
            let line = (18.0, y + 7.0, w - 36.0);
            match *r {
                Row::Speed => { let shown = format!("{}x", s.set.speed); ui.slide(&p, id, line, "Speed", &shown, &mut s.set.speed, (0.25, 3.0, 0.25), ink); }
                Row::Loud => { let shown = format!("{:.0}%", s.set.loud * 100.0); ui.slide(&p, id, line, "Sound", &shown, &mut s.set.loud, (0.0, 1.0, 0.05), ink); }
                Row::Solid => { let shown = format!("{:.0}%", s.set.solid * 100.0); ui.slide(&p, id, line, "Solid", &shown, &mut s.set.solid, (0.15, 1.0, 0.05), ink); }
                Row::Again | Row::Keep | Row::Bar => {
                    let (name, on) = match r { Row::Again => ("Play again and again", &mut s.set.again), Row::Keep => ("Keep its shape", &mut s.set.keep), _ => ("Show in the taskbar", &mut s.set.bar) };
                    p.say(name, FALLBACK, 13.5, 600.0, 18.0, y + 9.0, w - 90.0, false, ink, 0.96);
                    if ui.switch(&p, id, area(6.0, y, w - 22.0, 36.0), *on, ink, paper) { *on = !*on; }
                }
                Row::Sub => {
                    let now = s.set.sub.checked_sub(1).and_then(|i| s.subs.get(i).cloned()).unwrap_or("Off".into());
                    if cycle(ui, "Subtitles", &now) { s.set.sub = (s.set.sub + 1) % (s.subs.len() + 1); }
                }
                Row::Track => {
                    let now = s.tracks.get(s.set.track).cloned().unwrap_or_default();
                    if cycle(ui, "Sound track", &now) { s.set.track = (s.set.track + 1) % s.tracks.len(); }
                }
                Row::Sharp => {
                    let now = format!("{}p", s.set.sharp);
                    if cycle(ui, "Sharpness", &now) {
                        let at = link::SHARP.iter().position(|v| *v == s.set.sharp).unwrap_or(0);
                        s.set.sharp = link::SHARP[(at + 1) % link::SHARP.len()];
                    }
                }
                Row::Do(name, act) => {
                    p.say(name, FALLBACK, 13.5, 600.0, 18.0, y + 9.0, w - 36.0, false, ink, 0.96);
                    if ui.touch(id, a).2 { (s.act, close) = (Some(act), true); }
                }
                Row::Gap => p.line((18.0, y + 5.5), (w - 18.0, y + 5.5), 1.0, ink, 0.14),
            }
            y += r.tall();
        }
        drop(s);
        self.win.end(gpu)?;
        let front = unsafe { GetForegroundWindow() } == self.win.hwnd;
        close |= self.front && !front;
        self.front |= front;
        self.win.lively = true;
        if close { app::send(app::Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_come_back_as_they_were() {
        let set = Set { speed: 1.5, loud: 0.4, again: false, sub: 1, track: 0, sharp: 720, solid: 0.8, keep: true, bar: false };
        let v = vec![Saved { at: [-5, 10, 640, 360], time: 12.5, set: set.clone(), source: r"C:\My films\a b.mp4".into() }, Saved { at: [1, 2, 3, 4], time: 0.0, set: Set { sub: 0, again: true, ..set }, source: "https://a.org/watch?v=1".into() }];
        assert_eq!(read_list(&show_list(&v)), v);
        assert_eq!(read_list("nonsense\n1\t2"), vec![]);
        assert_eq!((clock(65.4), clock(3723.0)), ("1:05".into(), "1:02:03".into()));
    }

    #[test]
    fn subtitles_next_to_a_film_are_found() {
        let d = std::env::temp_dir().join(format!("gyre-subs-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in ["Film.mp4", "Film.srt", "film.en.vtt", "Filmmaker.srt", "Other.srt", "Film.txt"] { std::fs::write(d.join(n), "x").unwrap(); }
        assert_eq!(beside(&d.join("Film.mp4")).into_iter().map(|w| w.0).collect::<Vec<_>>(), ["en", "SRT"]);
        std::fs::write(d.join("p.url"), "[InternetShortcut]\r\nURL=https://a.org/1\r\n").unwrap();
        assert_eq!(Source::of(d.join("p.url")), Source::Link("https://a.org/1".into()));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// `GYRE_LINK=https://… cargo test -p gyre-app plays_a_link -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn plays_a_link() {
        let _com = shell::Com::new();
        let gpu = Gpu::new().unwrap();
        let text = Text::new().unwrap();
        let dress = Dressed { skin: gyre_skin::built_in().remove(0), ps: gpu.program(&crate::studio::tests::gpu_code()).unwrap() };
        let mut f = Float::new(&gpu, Source::Link(std::env::var("GYRE_LINK").unwrap()), None).unwrap();
        f.shared.borrow_mut().set.loud = 0.0;
        let start = Instant::now();
        let long = std::env::var("GYRE_FOR").ok().and_then(|v| v.parse().ok()).unwrap_or(40.0);
        let (mut last, mut said, mut worst, mut before) = (String::new(), 0, 0.0f64, None);
        while start.elapsed().as_secs_f32() < long {
            f.frame(&gpu, &text, &dress).unwrap();
            let t = start.elapsed().as_secs_f32();
            let now = match &f.shows {
                Shows::Film(m) => format!("film {:?} apart {}", m.size(), m.apart().is_some()),
                Shows::Asking => "asking".into(),
                Shows::Broken(e) => format!("broken: {e}"),
                Shows::Needs(_) => "needs".into(),
                _ => "else".into(),
            };
            if now != last {
                let at = if let Shows::Film(m) = &f.shows { m.time() } else { 0.0 };
                println!("{t:5.1} s  {now}  at {at:.2}, before {before:.2?}  {:?}", f.title);
                last = now;
                worst = 0.0;
                said = t as i32 + 3;
            }
            if let Shows::Film(m) = &f.shows {
                before = Some(m.time());
                if let Some(a) = m.apart().filter(|_| t as i32 >= said) { worst = worst.max(a.abs()); }
                if t as i32 >= said + 5 { println!("{t:5.1} s  at {:.2}, waits {}, worst drift {worst:.3}", m.time(), m.waits()); said = t as i32; worst = 0.0; }
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        assert!(matches!(f.shows, Shows::Film(_)));
    }
}
