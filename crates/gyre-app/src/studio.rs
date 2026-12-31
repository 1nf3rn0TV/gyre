//! The studio: try skins on a live wheel, change them, share them, and Gyre's own settings.
//!
//! Drawn from scratch every frame. Each control reads the pointer and draws itself in one go, and anything it
//! wants changed waits in `todo` until the frame is done.

use crate::gpu::{Behind, Frame, Gpu};
use crate::look::{draw, Dressed, Look};
use crate::overlay::{no_motion, screen_at};
use crate::rooms::{arrange, devices, downloads, modules, settings as tune, welcome, workshop, Sheet};
use crate::store::{self, Settings};
use crate::surface::Surface;
use crate::text::{Text, FALLBACK};
use crate::ui::{self, *};
use crate::words::tr;
use crate::{app, compile, shell, speak};
use anyhow::Result;
use gyre_skin::{Kind, Skin, SkinError, Value};
use gyre_tools::helper::Helper;
use gyre_tools::menu::Slice;
use gyre_tools::policy;
use gyre_wheel::{Phase, Spring, Wheel};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::ID3D11ShaderResourceView;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

mod changer;

/// The column of controls: where it starts and how wide it is.
const X: f32 = 40.0;
const COL: f32 = 372.0;
const SIDE: f32 = X + COL + 40.0;
const SMALLEST: (f32, f32) = (1040.0, 680.0);
const KINDS: [&str; 4] = ["Convert", "Tools", "Actions", "Your own"];
pub const TABS: [&str; 8] = ["Skins", "Wheel", "Tools", "Workshop", "Downloads", "Devices", "Modules", "Settings"];
/// The pages there are, without those the company does not want.
fn tabs() -> Vec<usize> {
    (0..TABS.len()).filter(|t| !match *t { WORKSHOP => policy::off("workshop"), DOWNLOADS => policy::off("downloads"), DEVICES => policy::off("devices"), _ => false }).collect()
}
const SKINS: usize = 0;
const WHEEL: usize = 1;
const TOOLS: usize = 2;
const WORKSHOP: usize = 3;
const DOWNLOADS: usize = 4;
const DEVICES: usize = 5;
const MODULES: usize = 6;

/// A page other windows can point to.
#[derive(Debug, Clone, PartialEq)]
pub enum Room {
    Tools,
    Workshop,
    /// With this link in it.
    Downloads(String),
    Devices,
    Module(Helper),
    Settings(&'static str),
}

fn wide(text: &Text, t: &str, s: f32) -> f32 {
    text.line(t, FALLBACK, 13.5 * s, 600.0, 4000.0, false).map_or(0.0, |l| l.w / s)
}

// ---------- skins on the shelf ----------

struct Item {
    skin: Skin,
    built_in: bool,
    ready: Option<Dressed>,
    /// The compiler has it, or had it.
    asked: bool,
    broken: Option<String>,
    files: Option<SystemTime>,
}

struct Made {
    id: String,
    skin: Skin,
    /// This one came from the clipboard and is not kept yet.
    pasted: bool,
    code: std::result::Result<Vec<u8>, SkinError>,
}

/// A few compilers at work. One skin always goes to the same one, so an older version never arrives after a newer one.
struct Ask(Vec<Sender<(String, Skin, bool)>>);
impl Ask {
    fn send(&self, what: (String, Skin, bool)) {
        let n = what.0.bytes().fold(0usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize)) % self.0.len();
        let _ = self.0[n].send(what);
    }
}

fn compiler() -> (Ask, Receiver<Made>) {
    let (answer, answers) = channel();
    let ask = (0..3).map(|_| {
        let (ask, asked) = channel::<(String, Skin, bool)>();
        let answer = answer.clone();
        std::thread::spawn(move || {
            while let Ok((id, skin, pasted)) = asked.recv() {
                let code = compile::code(&skin);
                if answer.send(Made { id, skin, pasted, code }).is_err() {
                    break;
                }
            }
        });
        ask
    });
    (Ask(ask.collect()), answers)
}

fn changed_at(id: &str) -> Option<SystemTime> {
    let d = store::skins_dir().join(id);
    ["skin.toml", "wheel.glsl"].iter().filter_map(|f| d.join(f).metadata().ok()?.modified().ok()).max()
}

/// More than this and the wheel would stutter. In milliseconds for a million pixels.
const TOO_HEAVY: f32 = 14.0;

fn dress(gpu: &Gpu, skin: &Skin, code: &[u8], check: bool) -> std::result::Result<Dressed, String> {
    let ps = gpu.program(code).map_err(|e| e.to_string())?;
    if check {
        let ms = gpu.cost(skin, &ps).map_err(|e| e.to_string())?;
        if ms > TOO_HEAVY {
            return Err(format!("it is too heavy to draw smoothly ({ms:.0} ms a frame). Use fewer loops and fewer noise calls."));
        }
    }
    Ok(Dressed { skin: skin.clone(), ps })
}

// ---------- the window ----------

enum Todo {
    Tab(usize),
    Show(usize),
    /// The next skin, or the one before.
    Step(i32),
    /// The page with all skins.
    All(bool),
    Wear,
    Prompt,
    Fix(String),
    Paste,
    Share,
    Reset,
    Set(String, Value, bool),
    Expand(Option<String>),
    Wheel(usize),
    Desktop(bool),
    Pause(bool),
    Welcome(bool),
    /// Keep this skin from the workshop.
    Take(Box<workshop::Got>),
    /// Show the skin with this name.
    Find(String),
    /// Put a skin of the row in the Recycle Bin.
    Remove(usize),
    /// Take the one that went there last out again.
    Back,
}

struct Note {
    text: String,
    fix: Option<String>,
    /// It speaks of a skin that can come back.
    back: bool,
    born: Instant,
}

/// A skin removed from the shelf, with what this person had changed in it.
struct Gone {
    id: String,
    bundled: bool,
    changes: Option<toml::Value>,
    worn: bool,
}

pub struct Studio {
    pub hwnd: HWND,
    pub surface: Surface,
    pub ui: Ui,
    time: f32,
    todo: Vec<Todo>,

    tab: usize,
    shelf: Vec<Item>,
    at: usize,
    ask: Ask,
    made: Receiver<Made>,
    /// The skin that was shown before, while the new one opens over it.
    before: Option<Dressed>,
    shown: Option<String>,
    reveal: f32,
    looked: Instant,
    note: Option<Note>,
    gone: Option<Gone>,
    /// The skin the wheel wears as soon as it can be drawn.
    wear_next: Option<String>,

    kind: usize,
    wheel: Wheel,
    /// What the wheel offers, and when that was looked up.
    slices: Vec<Slice>,
    asked: Option<(usize, usize, bool, Instant)>,
    demo: f32,
    alone: f32,
    changer: changer::Changer,

    open: Option<String>,
    /// Scroll until the control that was just opened can be seen.
    follow: f32,
    knobs: Picker,
    /// The skin and the setting they belong to.
    knobs_of: Option<(usize, String)>,
    scroll: Spring,
    scroll_to: f32,
    tall: f32,
    fonts: Vec<String>,
    font_scroll: Spring,
    font_to: f32,

    desktop: bool,
    picture: Option<ID3D11ShaderResourceView>,
    welcome: Option<welcome::Welcome>,
    arrange: arrange::Arrange,
    modules: modules::Modules,
    page: tune::Page,
    workshop: workshop::Workshop,
    tools: crate::rooms::tools::Tools,
    downloads: downloads::Downloads,
    devices: devices::Devices,
    /// Skins from the workshop that are being compiled, by the hash of their text.
    taking: HashMap<String, workshop::Got>,
    colour_of_frame: Option<Rgb>,
}

/// Things on the example wheels: what a photo gets.
fn examples(kind: usize) -> Vec<Slice> {
    let l = ["JPG,PNG,WebP,AVIF,PDF,GIF,ICO,TIFF", "Compress,Resize,Rotate,Mirror,Crop,Frame,Read text", "Copy path,Copy,Copy to,Move to,Zip,Terminal"][kind.min(2)];
    l.split(',').map(|s| Slice { label: s.into(), says: if kind == 0 { format!("to {s}") } else { s.into() }, ..Default::default() }).collect()
}

/// The person's own wallpaper, only used inside this window.
fn wallpaper(gpu: &Gpu, w: u32, h: u32) -> Option<ID3D11ShaderResourceView> {
    let mut b = [0u16; 520];
    unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, b.len() as u32, Some(b.as_mut_ptr() as _), Default::default()).ok()? };
    let path = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?]);
    let img = image::ImageReader::open(PathBuf::from(path)).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let img = img.resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgba8();
    let bgra: Vec<u8> = img.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    gpu.picture(&bgra, w, h).ok()
}

/// The time from one picture of the big window to the next.
fn pace(front: bool, over: bool, away: Duration) -> Duration {
    let used = (front && away < Duration::from_secs(60)) || (over && away < Duration::from_secs(3));
    if used { Duration::ZERO } else { Duration::from_millis(250) }
}

impl Studio {
    /// `hello` is for someone who opens Gyre for the first time.
    pub fn new(gpu: &Gpu, text: &Text, settings: &Settings, worn: &Dressed, hello: bool, size: Option<(f32, f32)>) -> Result<Studio> {
        let (screen, scale) = screen_at(crate::overlay::cursor());
        let (sw, sh) = ((screen.right - screen.left) as f32, (screen.bottom - screen.top) as f32);
        let (w, h) = size.unwrap_or(((1240.0 * scale).min(sw * 0.94), (800.0 * scale).min(sh * 0.94)));
        let (x, y) = (screen.left as f32 + (sw - w) / 2.0, screen.top as f32 + (sh - h) / 2.0);
        let hwnd = ui::window("Gyre", WS_OVERLAPPEDWINDOW, Default::default(), area(x, y, w, h), SMALLEST)?;
        let (ask, made) = compiler();
        let entries = store::all_skins();
        let workshop = workshop::Workshop::new(entries.iter().filter(|entry| entry.built_in).map(|entry| &entry.skin));
        let mut shelf: Vec<Item> = entries.into_iter()
            .filter(|entry| settings.shows(entry))
            .map(|e| {
                let mut skin = e.skin;
                settings.dress(&mut skin);
                Item { files: changed_at(&skin.id), skin, built_in: e.built_in, ready: None, asked: false, broken: None }
            })
            .collect();
        let at = shelf.iter().position(|i| i.skin.id == worn.skin.id).unwrap_or(0);
        shelf[at].ready = Some(worn.clone());
        let still = no_motion();
        let slices = examples(0);
        let mut wheel = Wheel::new(slices.len(), worn.skin.shape.twist);
        wheel.still = still;
        let mut r = RECT::default();
        unsafe { GetClientRect(hwnd, &mut r)? };
        let symbols = ["symbol", "webdings", "wingdings", "mdl2", "icons", "emoji", "marlett", "outlook", "extra"];
        Ok(Studio {
            hwnd,
            surface: Surface::new(gpu, hwnd, r.right.max(8) as u32, r.bottom.max(8) as u32)?,
            ui: Ui::new(scale),
            time: 0.0,
            todo: vec![],
            tab: SKINS,
            tools: Default::default(),
            changer: changer::Changer::new(at),
            shelf,
            at,
            ask,
            made,
            before: None,
            shown: Some(worn.skin.id.clone()),
            reveal: 1.0,
            looked: Instant::now(),
            note: None,
            gone: None,
            wear_next: None,
            kind: 0,
            wheel,
            slices,
            asked: None,
            demo: 0.0,
            alone: 0.0,
            open: None,
            follow: 0.0,
            knobs: Picker::on([0.0; 3]),
            knobs_of: None,
            scroll: Spring::default(),
            scroll_to: 0.0,
            tall: 0.0,
            fonts: text.families.iter().filter(|f| !f.starts_with('@') && !symbols.iter().any(|s| f.to_lowercase().contains(s))).cloned().collect(),
            font_scroll: Spring::default(),
            font_to: 0.0,
            desktop: false,
            picture: None,
            welcome: hello.then(welcome::Welcome::new),
            arrange: arrange::Arrange::new(),
            modules: modules::Modules::new(),
            page: tune::Page::new(),
            workshop,
            downloads: downloads::Downloads::new(),
            devices: devices::Devices::new(),
            taking: HashMap::new(),
            colour_of_frame: None,
        })
    }

    /// The welcome after the setup, which asked the rest already.
    pub fn tour(&mut self) {
        self.welcome = Some(welcome::Welcome::tour());
    }

    pub fn appear(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    /// Show a page other than the one for skins.
    pub fn go(&mut self, to: Room) {
        self.welcome = None;
        let what = match &to { Room::Workshop => "workshop", Room::Downloads(_) => "downloads", Room::Devices => "devices", _ => "" };
        if policy::off(what) { return self.tell(policy::WORDS.into(), None); }
        match to {
            Room::Tools => self.tab = TOOLS,
            Room::Workshop => self.tab = WORKSHOP,
            Room::Downloads(url) => {
                self.tab = DOWNLOADS;
                if !url.is_empty() { self.downloads.open(&url); }
            }
            Room::Devices => self.tab = DEVICES,
            Room::Module(h) => {
                self.tab = MODULES;
                self.modules.show(h);
            }
            Room::Settings(n) => {
                self.tab = TABS.len() - 1;
                self.page.show(n);
            }
        }
    }

    /// Files that were dropped on one of the devices are on their way. Gives back what belongs elsewhere.
    pub fn dropped(&mut self, at: (f32, f32), files: Vec<std::path::PathBuf>) -> Option<Vec<std::path::PathBuf>> {
        if self.tab == TOOLS && self.welcome.is_none() {
            return self.tools.dropped(at, files).unwrap_or_else(|why| { self.tell(why, None); None });
        }
        if self.tab != DEVICES || self.welcome.is_some() { return Some(files); }
        self.devices.dropped(at, files)
    }
    pub fn shows_devices(&self) -> bool {
        self.tab == DEVICES && self.visible()
    }

    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() }
    }

    // ----- one setting of a skin. Returns how tall it is -----

    fn setting(&mut self, p: &Pen, n: u32, v: &gyre_skin::Var, y: f32, ink: Rgb, paper: Rgb) -> f32 {
        let id = 2000 + n * 40;
        let name = &v.name;
        let label = |h: f32| p.say(&v.label, FALLBACK, 14.5, 500.0, X, y + (h - 20.0) / 2.0, COL * 0.62, false, ink, 0.96);
        match (&v.kind, &v.value) {
            (Kind::Number { min, max, step }, Value::Number(now)) => {
                label(26.0);
                let digits = if *step >= 1.0 { 0 } else if *step >= 0.1 { 1 } else { 2 };
                let shown = format!("{now:.digits$}");
                p.say(&shown, FALLBACK, 14.5, 500.0, X + COL - p.wide(&shown, 14.5, 500.0) - 1.0, y + 3.0, 90.0, false, ink, 0.96);
                let (over, held, _) = self.ui.touch(id, area(X - 8.0, y + 24.0, COL + 16.0, 24.0));
                self.ui.is(speak::Kind::Slide { now: *now, min: *min, max: *max, step: *step });
                if let Some(v) = self.ui.moved(id, *now, *min, *max, *step) { self.todo.push(Todo::Set(name.clone(), Value::Number(v), true)); }
                let g = self.ui.flow(id + 1, (over || held) as i32 as f32, 320.0, 24.0);
                let end = (now - min) / (max - min).max(1e-6);
                let t = self.ui.flow(id + 2, end, if held { 1500.0 } else { 420.0 }, if held { 74.0 } else { 36.0 }).clamp(0.0, 1.0);
                let (ty, x) = (y + 36.0, X + 8.0 + t * (COL - 16.0));
                p.fill(area(X, ty - 2.5, COL, 5.0), 2.5, ink, 0.18);
                self.ui.filled(p, area(X, ty - 2.5, x - X, 5.0));
                p.dot(x, ty + 1.0, 8.0 + 2.0 * g, [0.0; 3], 0.30);
                p.dot(x, ty, 8.0 + 2.0 * g, ink, 1.0);
                if held {
                    let want = min + ((self.ui.input.at.0 - X - 8.0) / (COL - 16.0)).clamp(0.0, 1.0) * (max - min);
                    let want = if *step > 0.0 { min + ((want - min) / step).round() * step } else { want };
                    let want = want.clamp(*min, *max);
                    if want != *now || self.ui.input.up {
                        self.todo.push(Todo::Set(v.name.clone(), Value::Number(want), self.ui.input.up));
                    }
                }
                56.0
            }
            (Kind::Toggle, Value::Toggle(on)) => {
                label(40.0);
                if self.ui.switch(p, id, area(X, y, COL, 40.0), *on, ink, paper) {
                    self.todo.push(Todo::Set(v.name.clone(), Value::Toggle(!on), true));
                }
                46.0
            }
            (Kind::Choice(list), Value::Choice(at)) => {
                label(26.0);
                let names: Vec<&str> = list.iter().map(String::as_str).collect();
                if let (_, Some(i)) = self.ui.segments(p, id, X, y + 28.0, 36.0, &names, *at, ink, paper, Some(COL)) {
                    self.todo.push(Todo::Set(v.name.clone(), Value::Choice(i), true));
                }
                76.0
            }
            (Kind::Color, Value::Color(c)) => {
                label(40.0);
                let open = self.open.as_deref() == Some(&v.name);
                let (over, _, click) = self.ui.touch(id, area(X, y, COL, 40.0));
                self.ui.is(speak::Kind::Fold(open));
                self.ui.called(&v.label);
                let g = self.ui.flow(id + 1, over as i32 as f32, 320.0, 24.0);
                let seen = self.passing().filter(|(name, _)| *name == v.name).map_or(*c, |(_, c)| c);
                let hex = gyre_skin::hex(seen);
                let shown = if open && !self.knobs.typed.is_empty() { format!("#{}", self.knobs.typed) } else { hex };
                p.say(&shown, crate::text::CODE, 13.0, 400.0, X + COL - 62.0 - 62.0, y + 11.0, 70.0, false, ink, 0.86);
                let a = area(X + COL - 48.0 - g, y + 6.0 - g * 0.5, 48.0 + g * 2.0, 28.0 + g);
                p.fill(a, 14.0, seen, 1.0);
                p.ring(a, 14.0, 1.2, ink, 0.38 + 0.3 * g);
                if click {
                    self.knobs.aim(*c);
                    self.todo.push(Todo::Expand((!open).then(|| v.name.clone())));
                }
                let t = self.ui.flow(id + 3, open as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
                if t > 0.01 {
                    if let Some(c) = self.knobs.draw(&mut self.ui, p, id + 4, area(X, y + 48.0, COL, 176.0), t, open) {
                        self.todo.push(Todo::Set(v.name.clone(), Value::Color(c), !self.ui.input.down));
                    }
                }
                46.0 + 196.0 * t
            }
            (Kind::Font, Value::Font(list)) => {
                label(40.0);
                let open = self.open.as_deref() == Some(&v.name);
                let name = p.text.family(list).0.to_string();
                let (over, _, click) = self.ui.touch(id, area(X, y, COL, 40.0));
                self.ui.is(speak::Kind::Fold(open));
                self.ui.called(&v.label);
                let l = p.text.line(&name, &name, 15.0 * p.s, 500.0, 200.0 * p.s, false).map_or(0.0, |l| l.w / p.s);
                let g = self.ui.flow(id + 1, over as i32 as f32, 320.0, 24.0);
                p.fill(area(X + COL - l - 28.0, y + 4.0, l + 28.0, 32.0), 16.0, ink, 0.10 + 0.08 * g);
                p.say(&name, &name, 15.0, 500.0, X + COL - l - 14.0, y + 10.0, 200.0, false, ink, 1.0);
                if click {
                    let row = self.fonts.iter().position(|f| *f == name).unwrap_or(0);
                    self.font_to = (row as f32 * 34.0 - 80.0).max(0.0);
                    self.font_scroll = Spring::at(self.font_to);
                    self.todo.push(Todo::Expand((!open).then(|| v.name.clone())));
                }
                let t = self.ui.flow(id + 3, open as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
                if t > 0.01 {
                    self.font_list(p, area(X, y + 48.0, COL, 216.0 * t), &v.name, &name, open, ink);
                }
                46.0 + 228.0 * t
            }
            _ => 0.0,
        }
    }

    /// Moves the picker's knobs towards the chosen colour. After a click they glide there; in a drag they soon hold on to
    /// the pointer. The setting itself has the new colour at once, only what is shown takes this moment.
    fn chase(&mut self) {
        let color = |s: &Studio, at: usize, name: &str| match s.shelf.get(at)?.skin.var(name)?.value {
            Value::Color(c) => Some(c),
            _ => None,
        };
        let open = self.open.clone().map(|o| (self.at, o)).filter(|(at, o)| color(self, *at, o).is_some());
        if open.is_none() {
            self.knobs.grip = 0.0;
        }
        let Some((at, name)) = open.or_else(|| self.knobs_of.clone()) else { return };
        let Some(c) = color(self, at, &name) else { return };
        let of = Some((at, name));
        self.knobs.chase(c, self.ui.dt, self.ui.still || self.knobs_of != of);
        self.knobs_of = of;
    }

    /// The setting whose colour is still gliding, and the colour it shows meanwhile.
    fn passing(&self) -> Option<(String, Rgb)> {
        let (at, name) = self.knobs_of.as_ref()?;
        (*at == self.at && self.knobs.moving()).then(|| (name.clone(), self.knobs.seen()))
    }

    fn font_list(&mut self, p: &Pen, a: Area, var: &str, now: &str, open: bool, ink: Rgb) {
        const ROW: f32 = 34.0;
        p.fill(a, 14.0, ink, 0.08);
        if a.h < 60.0 {
            return;
        }
        let most = (self.fonts.len() as f32 * ROW + 12.0 - a.h).max(0.0);
        if open && a.has(self.ui.input.at) && self.ui.input.turn != 0.0 {
            self.font_to -= notch(std::mem::take(&mut self.ui.input.turn), a.h);
        }
        // with the arrow keys the list follows the font in use
        if self.ui.ring.is_some_and(|r| (100_000..110_000).contains(&r)) {
            let y = self.fonts.iter().position(|f| f == now).unwrap_or(0) as f32 * ROW;
            self.font_to = self.font_to.min(y - ROW).max(y + ROW * 2.0 + 12.0 - a.h);
        }
        self.font_to = self.font_to.clamp(0.0, most);
        glide(&mut self.font_scroll, self.font_to, self.ui.dt, self.ui.still);
        let at = self.font_scroll.x;
        let old = self.ui.clip;
        self.ui.clip = Some(a);
        p.veil(a, 14.0, 14.0);
        let first = (at / ROW) as usize;
        for i in first..(first + (a.h / ROW) as usize + 2).min(self.fonts.len()) {
            let name = self.fonts[i].clone();
            let r = area(a.x + 6.0, a.y + 6.0 + i as f32 * ROW - at, a.w - 12.0, ROW);
            let (over, _, click) = self.ui.touch(100_000 + i as u32, r);
            let mine = name == now;
            self.ui.one_of(100_000, mine, false);
            if mine || over {
                p.fill(r, 10.0, ink, if mine { 0.20 } else { 0.10 });
            }
            p.say(&name, &name, 15.0, 400.0, r.x + 12.0, r.y + 7.0, r.w - 24.0, false, ink, 1.0);
            if click {
                self.todo.push(Todo::Set(var.into(), Value::Font(name), true));
            }
        }
        p.lift();
        self.ui.clip = old;
    }

    // ----- a whole frame -----

    /// How long until the next picture. Every one costs power, so this window is only smooth while somebody has it
    /// in front or the mouse on it. Behind other windows, or when nobody is there, it only keeps up to date.
    pub fn rests(&self) -> Duration {
        let (front, over) = unsafe {
            let mut at = POINT::default();
            (GetForegroundWindow() == self.hwnd, GetCursorPos(&mut at).is_ok() && WindowFromPoint(at) == self.hwnd)
        };
        pace(front, over, crate::desk::away()).saturating_sub(self.ui.last.elapsed())
    }

    pub fn frame(&mut self, gpu: &Gpu, text: &Text, settings: &mut Settings, worn: &mut Dressed) -> Result<()> {
        self.ui.dt = self.ui.last.elapsed().as_secs_f32().min(0.05);
        self.ui.last = Instant::now();
        let mut r = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut r)?;
            self.ui.scale = crate::ui::scale_of(self.hwnd);
        }
        if (r.right as u32, r.bottom as u32) != self.surface.size && r.right > 0 && r.bottom > 0 {
            self.surface.resize(gpu, r.right as u32, r.bottom as u32)?;
            self.picture = None;
        }
        self.collect(gpu, settings);
        self.watch();
        self.paint(gpu, text, settings, worn)?;
        self.surface.present()?;
        self.act(gpu, settings, worn);
        self.ui.point();
        self.ui.heard();
        Ok(())
    }

    /// Wait until every skin that is seen can be drawn.
    pub fn wait(&mut self, gpu: &Gpu, settings: &Settings) {
        let t0 = Instant::now();
        self.want(self.at);
        while self.shelf.iter().any(|i| i.asked && i.ready.is_none() && i.broken.is_none()) && t0.elapsed().as_secs() < 40 {
            self.collect(gpu, settings);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// One frame of a preview, a fixed time after the last one.
    pub fn film(&mut self, gpu: &Gpu, text: &Text, settings: &mut Settings, worn: &mut Dressed, dt: f32) -> Result<Vec<u8>> {
        self.tick(gpu, text, settings, worn, dt)?;
        self.wait(gpu, settings);
        Ok(gpu.read(&self.surface.texture()?)?.0)
    }

    fn tick(&mut self, gpu: &Gpu, text: &Text, settings: &mut Settings, worn: &mut Dressed, dt: f32) -> Result<()> {
        self.ui.dt = dt;
        self.paint(gpu, text, settings, worn)?;
        self.act(gpu, settings, worn);
        self.ui.heard();
        Ok(())
    }

    /// Skins that finished compiling.
    fn collect(&mut self, gpu: &Gpu, settings: &Settings) {
        let t0 = Instant::now();
        // many can be done at once, and the window has to stay smooth
        while let Some(m) = (t0.elapsed().as_millis() < 5).then(|| self.made.try_recv().ok()).flatten() {
            let own = self.shelf.iter().position(|i| i.skin.id == m.id);
            let check = m.pasted || own.is_some_and(|i| !self.shelf[i].built_in);
            let made = match m.code {
                Ok(code) => dress(gpu, &m.skin, &code, check).map_err(SkinError::Format),
                Err(e) => Err(e),
            };
            match (made, m.pasted) {
                (Ok(mut d), true) => match self.keep(&mut d.skin) {
                    Ok(Some(i)) => {
                        settings.dress(&mut d.skin);
                        self.shelf[i].files = changed_at(&d.skin.id);
                        self.shelf[i].skin = d.skin.clone();
                        self.tell(format!("{} is the newest version now.", d.skin.name), None);
                        self.shelf[i].ready = Some(d);
                        self.shelf[i].broken = None;
                        self.todo.push(Todo::Show(i));
                    }
                    Ok(None) => {
                        let name = d.skin.name.clone();
                        self.shelf.push(Item { files: changed_at(&d.skin.id), skin: d.skin.clone(), built_in: false, ready: Some(d), asked: true, broken: None });
                        self.tell(format!("{name} is ready. Change it here, or press Use this skin."), None);
                        self.todo.push(Todo::Show(self.shelf.len() - 1));
                    }
                    Err(e) => self.tell(format!("Could not save the skin: {e}"), None),
                },
                (Err(e), true) => {
                    self.taking.remove(&gyre_tools::net::hash(m.skin.to_text().as_bytes()));
                    self.tell(format!("That skin does not work yet: {e}"), Some(gyre_skin::fix_prompt(&e, &m.skin.to_text())));
                }
                (Ok(mut d), false) => {
                    if let Some(i) = own {
                        settings.dress(&mut d.skin);
                        self.shelf[i].skin = d.skin.clone();
                        self.shelf[i].ready = Some(d);
                        self.shelf[i].broken = None;
                    }
                }
                (Err(e), false) => {
                    if let Some(i) = own {
                        if i == self.at {
                            self.tell(format!("{} does not work: {e}", m.skin.name), Some(gyre_skin::fix_prompt(&e, &m.skin.to_text())));
                        }
                        self.shelf[i].broken = Some(e.to_string());
                    }
                }
            }
        }
    }

    /// Write down a skin that works. Gives its place when it is a newer version of one that is here.
    fn keep(&mut self, skin: &mut Skin) -> anyhow::Result<Option<usize>> {
        let got = self.taking.remove(&gyre_tools::net::hash(skin.to_text().as_bytes()));
        let old = got.as_ref().and_then(|g| g.instead.clone()).and_then(|id| self.shelf.iter().position(|i| i.skin.id == id && !i.built_in));
        match old {
            Some(i) => store::renew_skin(skin, &self.shelf[i].skin.id.clone())?,
            None => { store::add_skin(skin)?; }
        }
        if let Some(g) = got {
            store::came_from(&skin.id, &g.from)?;
            self.workshop.stale();
        }
        Ok(old)
    }

    /// Fetch this one from the workshop, asked for by a link on the website.
    pub fn take(&mut self, id: String) {
        self.welcome = None;
        self.tab = WORKSHOP;
        self.workshop.want(id);
    }

    pub fn skins(&self) -> usize { self.shelf.len() }
    pub fn page(&self) -> usize { self.tab }
    pub fn turn_to(&mut self, page: usize) { self.tab = page; }

    /// Skins in the skins folder reload when their files change, so they can be made in any editor.
    fn watch(&mut self) {
        if self.looked.elapsed().as_millis() < 400 {
            return;
        }
        self.looked = Instant::now();
        let i = &mut self.shelf[self.at];
        if i.built_in {
            return;
        }
        let now = changed_at(&i.skin.id);
        if now.is_none() || now == i.files {
            return;
        }
        i.files = now;
        let (id, name) = (i.skin.id.clone(), i.skin.name.clone());
        match store::read_skin(&store::skins_dir().join(&id)) {
            Ok(s) => self.ask.send((id, s, false)),
            Err(e) => self.tell(format!("{name} does not work: {e}"), None),
        }
    }

    fn tell(&mut self, text: String, fix: Option<String>) {
        self.note = Some(Note { text, fix, back: false, born: Instant::now() });
    }

    fn paint(&mut self, gpu: &Gpu, text: &Text, settings: &Settings, worn: &Dressed) -> Result<()> {
        let s = self.ui.scale;
        let (w, h) = (self.surface.size.0 as f32 / s, self.surface.size.1 as f32 / s);
        self.ui.start(self.hwnd);

        // ----- which skin is on the page -----
        self.chase();
        let mut now = self.shelf[self.at].ready.clone().or_else(|| self.before.clone()).unwrap_or_else(|| worn.clone());
        if let Some((name, c)) = self.passing().filter(|_| now.skin.id == self.shelf[self.at].skin.id) {
            now.skin.set(&name, Value::Color(c));
        }
        if self.shown.as_deref() != Some(&now.skin.id) {
            self.shown = Some(now.skin.id.clone());
            self.wheel.twist = now.skin.shape.twist;
            self.reveal = if self.ui.still { 1.0 } else { 0.0 };
        }
        self.reveal = (self.reveal + self.ui.dt / 0.9).min(1.0);
        let grown = 1.0 - (1.0 - self.reveal).powi(3);
        let old = self.before.clone().filter(|_| self.reveal < 1.0);
        let from = old.as_ref().map_or(&now.skin.page, |o| &o.skin.page);
        let shade = (grown * 1.5).min(1.0);
        let (ink, paper) = (mix(from.ink, now.skin.page.ink, shade), mix(from.paper, now.skin.page.paper, shade));
        ui::bar(self.hwnd, &mut self.colour_of_frame, paper, ink);
        self.ui.tone = ui::Tone::of(&now.skin);
        self.ui.inks = (ink, paper);

        // ----- the wheel -----
        speak::part(3);
        let step = self.welcome.as_ref().map(|w| w.step);
        // a page as wide as the window has no room for it
        let wide_page = step.is_none() && self.tab >= TOOLS;
        let shelf = step.map_or(self.tab == SKINS, |s| s == 1);
        self.changer.all &= shelf;
        let grid = self.changer.all;
        // the page for skins has a simple wheel, the others the real one with its outer ring
        let live = !shelf;
        let out = self.ui.flow(24, (wide_page || grid) as i32 as f32, 90.0, 19.0);
        let low = self.ui.flow(25, 1.0 - (shelf && !grid) as i32 as f32, 120.0, 22.0);
        let under = changer::UNDER - (changer::UNDER - 36.0) * low;
        let room = ((h - 76.0 - under) / 2.0).min((w - SIDE) / 2.0 - 20.0);
        let full = now.skin.number("size") * (room / 1.06 / 300.0).min(1.0);
        let radius = self.ui.flow(26, if live && !wide_page { full.min(room / 1.66) } else { full }, 120.0, 22.0).max(20.0);
        let mid = (SIDE + (w - SIDE) / 2.0 - 10.0 + out * ((w - SIDE) / 2.0 + radius * 1.3), 76.0 + (h - 76.0 - under) / 2.0);
        self.offer(live, now.skin.shape.twist);
        let over = (self.ui.input.at.0 - mid.0, mid.1 - self.ui.input.at.1);
        let near = !wide_page && !grid && over.0.hypot(over.1) < radius * if live { 1.72 } else { 1.35 } && self.ui.held.is_none_or(|h| h == 1) && self.ui.input.at.0 > SIDE - 20.0;
        // left alone, the wheel shows itself off: a slow pointer walks around it
        self.alone = if near || self.ui.still || wide_page || grid { 0.0 } else { self.alone + self.ui.dt };
        let walk = self.alone * if live { 0.36 } else { 0.55 };
        let (mx, my) = match near {
            true => (over.0 / radius, over.1 / radius),
            false if self.alone > 1.2 => (walk.sin() * 0.72, walk.cos() * 0.72),
            false => (0.0, 0.0),
        };
        let reach = if self.wheel.fan.of.is_some() { 1.66 } else { 1.05 };
        if near && over.0.hypot(over.1) < radius * reach {
            let (_, _, click) = self.ui.touch(1, area(mid.0 - radius * reach, mid.1 - radius * reach, radius * reach * 2.0, radius * reach * 2.0));
            // it only shows how the wheel looks, so the keyboard passes it by
            self.ui.told.pop();
            if click && self.wheel.phase == Phase::Open && self.wheel.picked.is_some() {
                self.wheel.begin(Phase::Working);
                self.demo = 0.0;
            }
        }
        self.time += self.ui.dt * now.skin.number("speed");
        match self.wheel.phase {
            Phase::Working => {
                self.demo += self.ui.dt / 1.4;
                self.wheel.goal = self.demo.min(1.0);
                if self.demo > 1.12 {
                    self.wheel.begin(Phase::Done);
                }
            }
            Phase::Done if self.wheel.age() > 1.0 => {
                let (open, still) = (self.wheel.open, self.wheel.still);
                self.wheel = Wheel::new(self.slices.len().max(1), now.skin.shape.twist);
                (self.wheel.open, self.wheel.still) = (open, still);
                self.wheel.offer(self.slices.iter().map(|s| s.subs.len()));
            }
            _ => {}
        }
        self.wheel.step(self.ui.dt, mx, my);
        let ring_of = self.wheel.fan.of.and_then(|i| self.slices.get(i));
        let pick = self.wheel.picked.and_then(|i| self.slices.get(i)).map(|s| match self.wheel.fan.picked.and_then(|n| s.subs.get(n)) { Some(n) => &n.says, None => &s.says }).map(|t| tr(t).into_owned()).filter(|t| !t.is_empty());
        let ring: Vec<String> = ring_of.map(|s| s.subs.iter().map(|s| tr(&s.label).into_owned()).collect()).unwrap_or_default();
        let name = if live { tr(&self.arrange.file()).into_owned() } else { "IMG_2041".to_string() };
        let centre = match self.wheel.phase {
            Phase::Working => (name, format!("{:.0}%", self.wheel.progress.x.clamp(0.0, 1.0) * 100.0)),
            Phase::Done => (tr("Done").into_owned(), tr("example").into_owned()),
            _ => (name, pick.unwrap_or_else(|| tr(KINDS[self.kind]).into_owned())),
        };
        if self.desktop && self.picture.is_none() {
            self.picture = wallpaper(gpu, self.surface.size.0, self.surface.size.1);
            if self.picture.is_none() {
                self.desktop = false;
            }
        }
        let split = (SIDE * s).round() as i32;
        let whole = RECT { left: 0, top: 0, right: self.surface.size.0 as i32, bottom: self.surface.size.1 as i32 };
        let at = (mid.0 * s, mid.1 * s);
        let far = (mid.0.max(w).hypot(h) / radius) * 1.05 + 0.5;
        let picture = self.picture.clone();
        let labels: Vec<String> = self.slices.iter().map(|s| tr(&s.label).into_owned()).collect();
        let seen = self.change(w, h, (room / 1.06).min(300.0), low, shelf);

        let c = &self.surface.canvas(gpu)?.clone();
        gpu.clear(c, [paper[0], paper[1], paper[2], 1.0]);
        let look = |d: &Dressed, behind: Behind, only: Option<RECT>| {
            draw(gpu, text, c, &Look {
                dress: d,
                wheel: &self.wheel,
                labels: &labels,
                ring: &ring,
                opens: (&[], &[]),
                page: None,
                centre: (&centre.0, &centre.1),
                at,
                radius: radius * s,
                time: self.time + 14.0,
                behind,
                picture: picture.as_ref(),
                only,
            })
        };
        for (d, reveal) in old.iter().map(|o| (o, far * 2.0)).chain([(&now, 0.02 + grown * far)]) {
            if self.desktop && shelf {
                let f = Frame::new(&d.skin, &self.wheel, at, c.size, radius * s, self.time + 14.0, Behind::Ground { reveal });
                gpu.draw(c, &d.ps, &f, None, Some(RECT { right: split, ..whole }));
                look(d, Behind::Picture { reveal }, Some(RECT { left: split, ..whole }))?;
            } else {
                look(d, Behind::Ground { reveal }, None)?;
            }
        }
        // the page for skins knows no slices of your own
        let kinds = &KINDS[..if self.tab == WHEEL && step.is_none() { 4 } else { 3 }];
        let kinds_w: f32 = 6.0 + kinds.iter().map(|k| wide(text, &tr(k), s) + 28.0).sum::<f32>();
        let views_w = 62.0 + wide(text, &tr("Page"), s) + wide(text, &tr("Desktop"), s);
        // beside the tabs, or under them where the window is narrow
        let tabs_w: f32 = 6.0 + tabs().iter().map(|k| wide(text, &tr(TABS[*k]), s) + 28.0).sum::<f32>();
        let beside = X + tabs_w + 18.0;
        let fits = beside + kinds_w + 18.0 < w - 32.0 - if shelf { views_w } else { 0.0 };
        let (kinds_x, kinds_y) = if fits { ((SIDE + 10.0).max(beside), 32.0) } else { (SIDE + 10.0, 80.0) };
        if self.desktop && shelf {
            // controls on top of the wallpaper get a plate, so they can be read on any picture
            let target = c.bitmap.clone();
            unsafe {
                gpu.d2d.SetTarget(&target);
                gpu.d2d.BeginDraw();
                let p = Pen { d: &gpu.d2d, text, s };
                self.back(&p, &seen, w, h, paper);
                p.fill(area(X - 5.0, 27.0, tabs_w + 10.0, 46.0), 23.0, paper, 0.84);
                p.fill(area(kinds_x - 5.0, kinds_y - 5.0 - (kinds_y + 48.0) * out, kinds_w + 10.0, 46.0), 23.0, paper, 0.84);
                p.fill(area(w - 37.0 - views_w, 27.0 - 78.0 * out, views_w + 10.0, 46.0), 23.0, paper, 0.84);
                let end = gpu.d2d.EndDraw(None, None);
                gpu.d2d.SetTarget(None);
                end?;
            }
        }
        self.draw_small(gpu, c, &seen, &now);

        // ----- everything written -----
        let target = c.bitmap.clone();
        unsafe {
            gpu.d2d.SetTarget(&target);
            gpu.d2d.BeginDraw();
        }
        let p = Pen { d: &gpu.d2d, text, s };
        self.write_small(&p, &seen, w, h, ink, paper);
        speak::part(2);
        if out < 0.98 {
            let up = kinds_y - (kinds_y + 38.0) * out;
            if let (_, Some(i)) = self.ui.segments(&p, 40, kinds_x, up, 36.0, kinds, self.kind.min(kinds.len() - 1), ink, paper, None) {
                self.todo.push(Todo::Wheel(i));
            }
            let up = 32.0 - 70.0 * out.max(low);
            if let (_, Some(i)) = self.ui.segments(&p, 60, w - 32.0 - views_w, up, 36.0, &["Page", "Desktop"], self.desktop as usize, ink, paper, None) {
                self.todo.push(Todo::Desktop(i == 1));
            }
        }
        speak::part(0);
        if step.is_none() {
            self.ui.quiet = true;
            let tabs = tabs();
            let names: Vec<&str> = tabs.iter().map(|t| TABS[*t]).collect();
            if let (_, Some(i)) = self.ui.segments(&p, 80, X, 32.0, 36.0, &names, tabs.iter().position(|t| *t == self.tab).unwrap_or(0), ink, paper, None) {
                self.todo.push(Todo::Tab(tabs[i]));
            }
        }
        speak::part(1);
        // a page comes in softly from the side it stands on
        let place = step.map_or(self.tab as f32, |s| 10.0 + s as f32);
        let from = self.ui.flow(28, place, 200.0, 27.0) - place;
        let shown = (1.0 - from.abs() * 1.8).clamp(0.0, 1.0);
        let slide = (from * -46.0).clamp(-46.0, 46.0);
        p.dim(area(0.0, if step.is_some() { 0.0 } else { 72.0 }, w, h), shown);
        let sheet = |ui| Sheet { p: &p, ui, font: &now.skin.page.font, ink, paper };
        let side = area(X + slide, 92.0, COL, h - 92.0 - 32.0);
        let full = area(X + slide, 92.0, w - X * 2.0, h - 92.0 - 18.0);
        let mut wrong = None;
        match (&mut self.welcome, self.tab) {
            (Some(hi), _) => {
                match hi.paint(&mut sheet(&mut self.ui), area(X + slide, 44.0, COL, h - 44.0 - 32.0)) {
                    welcome::Act::Done => self.todo.push(Todo::Welcome(false)),
                    welcome::Act::None => {}
                }
            }
            (_, WHEEL) => {
                if let Some(arrange::Act::Page(i)) = self.arrange.paint(&mut sheet(&mut self.ui), side, self.kind) {
                    self.todo.push(Todo::Wheel(i));
                }
            }
            (_, TOOLS) => {
                if let Some(why) = self.tools.paint(&mut sheet(&mut self.ui), full) { wrong = Some(why); }
            }
            (_, WORKSHOP) => {
                for a in self.workshop.paint(&mut sheet(&mut self.ui), gpu, full, &settings.hidden_skins) {
                    self.todo.push(match a { workshop::Act::Take(g) => Todo::Take(g), workshop::Act::Show(id) => Todo::Find(id) });
                }
            }
            (_, DOWNLOADS) => self.downloads.paint(&mut sheet(&mut self.ui), gpu, full, self.hwnd.0 as isize),
            (_, DEVICES) => self.devices.paint(&mut sheet(&mut self.ui), gpu, full, self.hwnd.0 as isize),
            (_, MODULES) => self.modules.paint(&mut sheet(&mut self.ui), full),
            (_, SKINS) => self.skin_page(&p, h, settings, worn, &now, ink, paper),
            _ => {
                for a in self.page.paint(&mut sheet(&mut self.ui), full, settings.paused) {
                    self.todo.push(match a { tune::Act::Pause(on) => Todo::Pause(on), tune::Act::Welcome => Todo::Welcome(true) });
                }
            }
        }
        p.lift();
        if let Some(why) = wrong { self.tell(why, None); }
        self.ui.finish(self.hwnd, &gpu.d2d);
        unsafe {
            let end = gpu.d2d.EndDraw(None, None);
            gpu.d2d.SetTarget(None);
            end?;
        }
        if self.reveal >= 1.0 {
            self.before = Some(now);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn skin_page(&mut self, p: &Pen, h: f32, settings: &Settings, worn: &Dressed, now: &Dressed, ink: Rgb, paper: Rgb) {
        let item = &self.shelf[self.at];
        let (skin, item_built_in) = (item.skin.clone(), item.built_in);
        let mut y = 92.0;
        y += p.name(&skin.name, &now.skin.page.font, 36.0, 600.0, X - 2.0, y, COL, true, ink, 1.0).1 + 8.0;
        let about = if item.built_in { skin.about.clone() } else { format!("{} Made by {}.", skin.about, skin.author) };
        y += self.ui.body(p, about.trim(), X, y, COL, ink) + 14.0;

        // ----- buttons at the bottom -----
        let is_worn = worn.skin.id == skin.id;
        let main = area(X, h - 84.0, COL, 48.0);
        let solid = self.ui.flow(30, if is_worn { 0.0 } else { 1.0 }, 200.0, 26.0).clamp(0.0, 1.0);
        if self.ui.button(p, 100, main, if is_worn { "In use" } else { "Use this skin" }, solid, ink, paper) && !is_worn {
            self.todo.push(Todo::Wear);
        }
        let names = ["Copy AI prompt", "Paste skin", "Copy skin"];
        let widths: Vec<f32> = names.iter().map(|n| p.wide(n, 13.5, 600.0)).collect();
        let pad = (COL - 16.0 - widths.iter().sum::<f32>()) / 3.0;
        let mut bx = X;
        for (i, n) in names.iter().enumerate() {
            let a = area(bx, h - 134.0, widths[i] + pad, 38.0);
            if self.ui.button(p, 101 + i as u32, a, n, 0.0, ink, paper) {
                self.todo.push([Todo::Prompt, Todo::Paste, Todo::Share].into_iter().nth(i).expect("three buttons"));
            }
            bx += widths[i] + pad + 8.0;
        }
        let mut floor = h - 146.0;
        if self.note.as_ref().is_some_and(|n| n.fix.is_none() && n.born.elapsed().as_secs() > if n.back { 25 } else { 12 }) {
            self.note = None;
        }
        let shown = self.note.as_ref().map(|n| (n.text.clone(), n.fix.clone(), n.back));
        let tall = shown.as_ref().map_or(0.0, |(t, fix, back)| {
            let l = p.text.line(t, FALLBACK, 13.5 * p.s, 400.0, (COL - 32.0) * p.s, true).map_or(0.0, |l| l.h / p.s);
            l.min(150.0) + 28.0 + if fix.is_some() || *back { 46.0 } else { 0.0 }
        });
        let grown = self.ui.flow(31, tall, 240.0, 28.0).max(0.0);
        if let Some((t, fix, back)) = shown.filter(|_| grown > 20.0) {
            let a = area(X, floor - grown, COL, grown);
            p.fill(a, 16.0, ink, 0.12);
            p.veil(area(X, a.y, COL, a.h), 0.0, 0.0);
            speak::aloud(|| p.say(&t, FALLBACK, 13.5, 400.0, X + 16.0, a.y + 13.0, COL - 32.0, true, ink, 1.0));
            p.lift();
            if let Some(f) = fix.filter(|_| grown > tall - 6.0) {
                let b = area(X + 12.0, a.y + grown - 48.0, (p.wide("Copy fix prompt", 14.0, 620.0) + 34.0).min(COL - 24.0), 36.0);
                if self.ui.button(p, 110, b, "Copy fix prompt", 1.0, ink, paper) {
                    self.todo.push(Todo::Fix(f));
                }
            }
            if back && grown > tall - 6.0 {
                let b = area(X + 12.0, a.y + grown - 48.0, p.wide("Put it back", 13.5, 600.0) + 34.0, 36.0);
                if self.ui.button(p, 111, b, "Put it back", 1.0, ink, paper) {
                    self.todo.push(Todo::Back);
                }
            }
        }
        floor -= grown + if grown > 1.0 { 10.0 } else { 0.0 };

        // ----- the skin's own settings -----
        let view = area(X - 14.0, y, COL + 28.0, (floor - y).max(40.0));
        if view.has(self.ui.input.at) && self.ui.input.turn != 0.0 && !self.over_fonts(view) {
            self.scroll_to -= notch(std::mem::take(&mut self.ui.input.turn), view.h);
        }
        self.scroll_to += self.ui.sought(view, self.scroll_to - self.scroll.x);
        self.scroll_to = self.scroll_to.clamp(0.0, (self.tall - view.h).max(0.0));
        glide(&mut self.scroll, self.scroll_to, self.ui.dt, self.ui.still);
        let off = self.scroll.x;
        self.ui.clip = Some(view);
        p.veil(view, off.clamp(0.0, 18.0), (self.tall - view.h - off).clamp(0.0, 26.0));
        let mut cy = y + 6.0 - off;
        for (n, v) in skin.vars.iter().enumerate() {
            let tall = self.setting(p, n as u32, v, cy, ink, paper);
            if self.follow > 0.0 && self.open.as_deref() == Some(&v.name) {
                self.follow -= self.ui.dt;
                let (first, last) = (cy + off - y - 6.0, cy + off - y + tall);
                self.scroll_to = self.scroll_to.max(last - view.h + 12.0).min(first);
            }
            cy += tall;
        }
        if settings.changes.contains_key(&skin.id) || !skin.changes().is_empty() {
            let a = area(X, cy + 8.0, p.wide("Reset changes", 13.5, 600.0) + 32.0, 36.0);
            if self.ui.button(p, 120, a, "Reset changes", 0.0, ink, paper) {
                self.todo.push(Todo::Reset);
            }
            cy += 50.0;
        }
        if skin.id != "spiral-glass" {
            let word = if item_built_in { "Hide this skin" } else { "Remove this skin" };
            let a = area(X, cy + 8.0, p.wide(word, 13.5, 600.0) + 32.0, 36.0);
            if self.ui.button(p, 124, a, word, 0.0, ink, paper) {
                self.todo.push(Todo::Remove(self.at));
            }
            cy += 50.0;
        }
        self.tall = cy + off - y + 10.0;
        p.lift();
        self.ui.clip = None;
    }

    /// Is the pointer on the open font list? Then the wheel scrolls that.
    fn over_fonts(&self, view: Area) -> bool {
        let skin = &self.shelf[self.at].skin;
        let mut y = view.y + 6.0 - self.scroll.x;
        for v in &skin.vars {
            let open = self.open.as_deref() == Some(&v.name);
            match v.kind {
                Kind::Font if open => return area(X, y + 48.0, COL, 216.0).has(self.ui.input.at),
                Kind::Number { .. } => y += 56.0,
                Kind::Choice(_) => y += 76.0,
                Kind::Color if open => y += 242.0,
                _ => y += 46.0,
            }
        }
        false
    }

    /// Find out what the wheel offers now.
    fn offer(&mut self, live: bool, twist: f32) {
        let key = (self.kind, self.arrange.kind(), live);
        if self.asked.is_some_and(|a| (a.0, a.1, a.2) == key && (!live || a.3.elapsed().as_millis() < 250)) {
            return;
        }
        let new = self.asked.is_some_and(|a| (a.0, a.1, a.2) != key);
        self.asked = Some((key.0, key.1, key.2, Instant::now()));
        let now = if live { self.arrange.slices(self.kind) } else { examples(self.kind) };
        if (now == self.slices || now.is_empty() && self.slices.iter().all(|s| s.label.is_empty())) && !new {
            return;
        }
        // an empty wheel still looks like one
        self.slices = if now.is_empty() { vec![Slice::default(); 6] } else { now };
        let n = self.slices.len().max(1);
        if self.wheel.phase != Phase::Open {
            let still = self.wheel.still;
            self.wheel = Wheel::new(n, twist);
            self.wheel.still = still;
        } else if new || n != self.wheel.count {
            self.wheel.switch(n);
        }
        self.wheel.offer(self.slices.iter().map(|s| s.subs.len()));
    }

    fn show(&mut self, i: usize) {
        if i >= self.shelf.len() {
            return;
        }
        self.changer.turn_to(i, self.shelf.len());
        if i == self.at {
            return;
        }
        self.want(i);
        if let Some(b) = &self.shelf[i].broken {
            let text = format!("{} does not work: {b}", self.shelf[i].skin.name);
            self.tell(text, None);
        }
        if let Some(d) = &self.shelf[self.at].ready {
            self.before = Some(d.clone());
        }
        self.at = i;
        self.open = None;
        (self.scroll, self.scroll_to) = (Spring::default(), 0.0);
        self.ui.springs.retain(|k, _| !(2000..100_000).contains(k));
    }

    fn act(&mut self, _gpu: &Gpu, settings: &mut Settings, worn: &mut Dressed) {
        for k in std::mem::take(&mut self.ui.input.keys) {
            match VIRTUAL_KEY(k) {
                _ if self.ui.focus.is_some() => {}
                VK_LEFT if self.tab == SKINS => self.todo.push(Todo::Step(-1)),
                VK_RIGHT if self.tab == SKINS => self.todo.push(Todo::Step(1)),
                VK_ESCAPE if self.open.is_some() => self.open = None,
                VK_ESCAPE => app::send(app::Event::Closed(self.hwnd.0 as isize)),
                VK_RETURN if self.tab == SKINS && self.welcome.is_none() => self.todo.push(Todo::Wear),
                VK_DELETE if self.tab == SKINS && self.welcome.is_none() && self.shelf[self.at].skin.id != "spiral-glass" => self.todo.push(Todo::Remove(self.at)),
                _ => {}
            }
        }
        let mut save = false;
        if let Some(d) = self.wear_next.as_ref().and_then(|id| self.shelf.iter().find(|i| i.skin.id == *id)).and_then(|i| i.ready.clone()) {
            settings.skin = d.skin.id.clone();
            *worn = d;
            self.wear_next = None;
            save = true;
        }
        for t in std::mem::take(&mut self.todo) {
            let fail = |r: Result<()>, s: &mut Studio| {
                if let Err(e) = r {
                    s.tab = 0;
                    s.tell(e.to_string(), None);
                }
            };
            match t {
                Todo::Tab(i) => {
                    self.tab = i;
                    self.kind = self.kind.min(2);
                    self.ui.focus = None;
                }
                Todo::Welcome(on) => {
                    self.welcome = on.then(welcome::Welcome::new);
                    self.tab = SKINS;
                }
                Todo::Take(g) => {
                    self.tab = SKINS;
                    self.tell(format!("Checking {}.", g.skin.name), None);
                    self.ask.send((String::new(), g.skin.clone(), true));
                    self.taking.insert(gyre_tools::net::hash(g.skin.to_text().as_bytes()), *g);
                }
                Todo::Find(id) => {
                    self.tab = SKINS;
                    if let Some(i) = self.shelf.iter().position(|i| i.skin.id == id) {
                        self.show(i);
                    } else if settings.hidden_skins.contains(&id) {
                        if let Some(mut skin) = gyre_skin::shipped(&id) {
                            settings.hidden_skins.remove(&id);
                            settings.dress(&mut skin);
                            self.shelf.push(Item { files: None, skin, built_in: true, ready: None, asked: false, broken: None });
                            self.show(self.shelf.len() - 1);
                            save = true;
                        }
                    }
                }
                Todo::Remove(i) => {
                    let Some(item) = self.shelf.get(i).filter(|item| item.skin.id != "spiral-glass") else { continue };
                    let (id, name, bundled) = (item.skin.id.clone(), item.skin.name.clone(), item.built_in);
                    let removed = if bundled {
                        settings.hidden_skins.insert(id.clone());
                        Ok(())
                    } else {
                        crate::desk::recycle(&[store::skins_dir().join(&id)])
                    };
                    match removed {
                        Ok(()) => {
                            if i == self.at { self.show(i.saturating_sub(1)); }
                            self.shelf.remove(i);
                            if self.at > i { self.at -= 1; }
                            self.changer.sorted(self.at);
                            self.gone = Some(Gone { bundled, changes: if bundled { None } else { settings.changes.remove(&id) }, worn: worn.skin.id == id, id: id.clone() });
                            // the wheel wears what is shown now, not something that is gone
                            if worn.skin.id == id {
                                if let Some(d) = self.shelf[self.at].ready.clone().or_else(|| self.shelf[0].ready.clone()) {
                                    settings.skin = d.skin.id.clone();
                                    *worn = d;
                                }
                            }
                            self.workshop.stale();
                            self.tell(if bundled { format!("{name} is hidden.") } else { format!("{name} is in the Recycle Bin.") }, None);
                            if let Some(n) = &mut self.note { n.back = true; }
                            save = true;
                        }
                        Err(e) => self.tell(format!("Could not remove {name}: {e}"), None),
                    }
                }
                Todo::Back => {
                    let Some(g) = self.gone.take() else { continue };
                    let dir = store::skins_dir().join(&g.id);
                    let restored = if g.bundled {
                        gyre_skin::shipped(&g.id).ok_or_else(|| anyhow::anyhow!("Skin is unavailable"))
                    } else {
                        crate::desk::restore(&dir).and_then(|()| store::read_skin(&dir))
                    };
                    match restored {
                        Ok(mut skin) => {
                            settings.hidden_skins.remove(&g.id);
                            if let Some(c) = g.changes { settings.changes.insert(g.id.clone(), c); }
                            settings.dress(&mut skin);
                            self.ask.send((g.id.clone(), skin.clone(), false));
                            self.shelf.push(Item { files: changed_at(&g.id), skin, built_in: g.bundled, ready: None, asked: true, broken: None });
                            self.show(self.shelf.len() - 1);
                            self.wear_next = g.worn.then_some(g.id);
                            self.workshop.stale();
                            self.note = None;
                            save = true;
                        }
                        Err(e) => self.tell(format!("It could not come back: {e}"), None),
                    }
                }
                Todo::Show(i) => self.show(i),
                Todo::Step(by) => self.step(by),
                Todo::All(on) => self.changer.open(on, &mut self.ui),
                Todo::Wear => {
                    if let Some(d) = &self.shelf[self.at].ready {
                        *worn = d.clone();
                        settings.skin = d.skin.id.clone();
                        save = true;
                    }
                }
                Todo::Prompt => {
                    let r = shell::copy_text(&gyre_skin::skin_prompt(Some(&self.shelf[self.at].skin)));
                    if r.is_ok() {
                        self.tell("Prompt copied. Paste it into any AI chat and write your idea at the end. Copy its answer, then press Paste skin.".into(), None);
                    }
                    fail(r, self);
                }
                Todo::Fix(f) => {
                    let r = shell::copy_text(&f);
                    if r.is_ok() {
                        self.tell("Fix prompt copied. Send it to the same AI chat, copy the new answer, then press Paste skin.".into(), None);
                    }
                    fail(r, self);
                }
                Todo::Paste => match Skin::from_text(&shell::paste_text().unwrap_or_default()) {
                    Ok(s) => {
                        self.tell(format!("Checking {}.", s.name), None);
                        self.ask.send((String::new(), s, true));
                    }
                    Err(e) => {
                        let text = shell::paste_text().unwrap_or_default();
                        // no fix prompt for a clipboard that never held a skin
                        let fix = text.contains(gyre_skin::SPLIT).then(|| gyre_skin::fix_prompt(&e, &text));
                        self.tell(e.to_string(), fix);
                    }
                },
                Todo::Share => {
                    let r = shell::copy_text(&self.shelf[self.at].skin.to_shared_text());
                    if r.is_ok() {
                        self.tell("Skin copied with your changes in it. Anyone can add it with Paste skin.".into(), None);
                    }
                    fail(r, self);
                }
                Todo::Reset => {
                    let i = &mut self.shelf[self.at];
                    let list: Vec<(String, Value)> = i.skin.vars.iter().map(|v| (v.name.clone(), v.default.clone())).collect();
                    for (n, v) in list {
                        i.skin.set(&n, v);
                    }
                    self.spread(settings, worn);
                    save = true;
                }
                Todo::Set(name, v, keep) => {
                    self.shelf[self.at].skin.set(&name, v);
                    self.spread(settings, worn);
                    save |= keep;
                }
                Todo::Expand(o) => {
                    self.follow = 0.6;
                    self.open = o;
                }
                Todo::Wheel(k) => self.kind = k,
                Todo::Desktop(on) => self.desktop = on,
                Todo::Pause(on) => {
                    settings.paused = on;
                    save = true;
                    app::send(app::Event::Paused);
                }
            }
        }
        if save {
            if let Err(e) = settings.save() {
                self.tell(format!("Could not save your settings: {e}"), None);
            }
        }
    }

    /// A changed setting shows everywhere this skin is drawn, the real wheel included.
    fn spread(&mut self, settings: &mut Settings, worn: &mut Dressed) {
        let i = &mut self.shelf[self.at];
        if let Some(d) = &mut i.ready {
            d.skin = i.skin.clone();
        }
        settings.remember(&i.skin);
        if worn.skin.id == i.skin.id {
            worn.skin = i.skin.clone();
        }
    }

    /// For test pictures: put the studio in a state without a person clicking.
    pub fn pose(&mut self, gpu: &Gpu, text: &Text, settings: &mut Settings, worn: &mut Dressed, pose: &Pose) -> Result<Vec<u8>> {
        self.tab = pose.tab;
        self.kind = pose.kind;
        self.welcome = pose.welcome.map(|s| { let mut w = if pose.tour { welcome::Welcome::tour() } else { welcome::Welcome::new() }; w.step = s; w });
        if let Some(h) = pose.group.as_deref().and_then(Helper::by_id) {
            self.modules.show(h);
        } else if let Some(u) = pose.group.as_deref().filter(|g| gyre_tools::link::is_link(g)) {
            self.downloads.open(u);
        } else if let Some(g) = &pose.group {
            self.page.show(g);
        }
        self.desktop = pose.desktop;
        if let Some(i) = self.shelf.iter().position(|i| i.skin.id == pose.skin) {
            self.show(i);
        }
        self.open = pose.open.clone();
        self.follow = 1.0;
        if let Some(Value::Color(c)) = pose.open.as_ref().and_then(|o| self.shelf[self.at].skin.var(o)).map(|v| v.value.clone()) {
            self.knobs.aim(c);
        }
        if let Some(n) = &pose.note {
            self.tell(n.clone(), pose.fix.then(String::new));
        }
        self.ui.still = !pose.moving;
        self.wheel.still = self.ui.still;
        self.scroll_to = pose.scroll;
        self.ui.input.at = pose.pointer;
        self.time = 6.0;
        let mut took: Vec<(f32, usize)> = vec![];
        for i in 0..pose.frames.max(3) {
            for h in pose.hands.iter().filter(|h| h.0 == i) {
                self.ui.hear(h.1);
            }
            self.ui.dt = 1.0 / 60.0;
            let t = Instant::now();
            self.paint(gpu, text, settings, worn)?;
            took.push((t.elapsed().as_secs_f32() * 1000.0, i));
            if i == 0 && !pose.press {
                self.todo.clear();
            }
            self.act(gpu, settings, worn);
            self.ui.heard();
            self.wait(gpu, settings);
            // files and compilers need real time
            if self.workshop.busy() || self.downloads.busy() || self.devices.busy() || !self.taking.is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
        }
        if pose.count {
            // the first ones make everything there is
            let mut t = took.split_off(took.len().min(8));
            t.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("{} pictures, {:.2} ms in the middle, {:.2} ms for the slowest of twenty, the slowest {:?}", t.len(), t[t.len() / 2].0, t[t.len() * 19 / 20].0, t.iter().rev().take(3).map(|t| format!("{:.1} ms at {}", t.0, t.1)).collect::<Vec<_>>());
        }
        let tex = self.surface.texture()?;
        Ok(gpu.read(&tex)?.0)
    }
}

pub struct Pose {
    pub skin: String,
    pub tab: usize,
    pub kind: usize,
    pub welcome: Option<usize>,
    pub tour: bool,
    /// A module, or a group of settings.
    pub group: Option<String>,
    pub desktop: bool,
    pub open: Option<String>,
    pub note: Option<String>,
    pub fix: bool,
    pub pointer: (f32, f32),
    pub scroll: f32,
    pub moving: bool,
    pub press: bool,
    pub frames: usize,
    /// Say how long the pictures took.
    pub count: bool,
    /// What the hand does, and at which frame.
    pub hands: Vec<(usize, Heard)>,
}

fn mini(skin: &Skin) -> Wheel {
    let mut w = Wheel::new(6, skin.shape.twist);
    w.open = Spring::at(1.0);
    w
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn the_big_window_is_smooth_only_while_somebody_uses_it() {
        let s = Duration::from_secs;
        assert!(pace(true, false, s(5)).is_zero(), "in front");
        assert!(pace(false, true, s(1)).is_zero(), "the mouse moves over it");
        for (front, over, away) in [(false, false, s(0)), (true, true, s(90)), (false, true, s(10))] {
            assert_eq!(pace(front, over, away).as_millis(), 250);
        }
    }

    #[test]
    fn colours_survive_the_picker() {
        for c in [[1.0, 0.086, 0.149], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.2, 0.7, 0.4], [0.3, 0.1, 0.9], [0.9, 0.8, 0.1]] {
            let back = from_hsv(to_hsv(c));
            assert!(c.iter().zip(&back).all(|(a, b)| (a - b).abs() < 1e-4), "{c:?} became {back:?}");
        }
    }

    // These interactions save settings and delete skins in the same process-wide test home.
    static STUDIO_HOME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    struct Hand {
        gpu: Gpu,
        text: Text,
        settings: Settings,
        worn: Dressed,
        s: Studio,
        _home: std::sync::MutexGuard<'static, ()>,
    }
    impl Hand {
        fn frames(&mut self, n: usize) {
            for _ in 0..n {
                self.s.frame(&self.gpu, &self.text, &mut self.settings, &mut self.worn).unwrap();
            }
        }
        /// Draw until so many seconds have passed for what moves. A slow machine draws few pictures, and each one moves
        /// things by a twentieth of a second at most, so a clock on the wall would be too early there.
        fn pass(&mut self, seconds: f32) {
            let mut t = 0.0;
            while t < seconds {
                self.frames(1);
                t += self.s.ui.dt;
            }
        }
        fn go(&mut self, x: f32, y: f32) {
            let k = self.s.ui.scale;
            self.s.ui.hear(Heard::Move((x * k) as i32, (y * k) as i32));
        }
        fn click(&mut self, x: f32, y: f32) {
            self.go(x, y);
            self.s.ui.hear(Heard::Down);
            self.frames(2);
            self.s.ui.hear(Heard::Up);
            self.frames(2);
        }
        fn height(&self) -> f32 {
            self.s.surface.size.1 as f32 / self.s.ui.scale
        }

        fn new() -> Hand {
            // a ready drawn shader for each skin stands in for the compiler, which is the app itself
            let _home = STUDIO_HOME.lock().unwrap_or_else(|e| e.into_inner());
            std::env::set_var("GYRE_HOME", home());
            let gpu = Gpu::new().unwrap();
            let text = Text::new().unwrap();
            let code = gpu_code();
            let dressed = |s: &Skin| Dressed { skin: s.clone(), ps: gpu.program(&code).unwrap() };
            let skins = gyre_skin::built_in();
            let (settings, worn) = (Settings { skin: skins[0].id.clone(), ..Default::default() }, dressed(&skins[0]));
            let mut s = Studio::new(&gpu, &text, &settings, &worn, false, Some((1240.0, 800.0))).unwrap();
            for i in s.shelf.iter_mut() {
                i.ready = Some(dressed(&i.skin));
            }
            // compiler answers from here on would be for the test program, which is not the app
            s.made = channel().1;
            Hand { gpu, text, settings, worn, s, _home }
        }
    }

    fn home() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("gyre-studio-{}", std::process::id()))
    }

    /// Every control opens and closes with its animation, on a fast screen where the first steps are tiny.
    #[test]
    fn controls_open_and_close_with_motion() {
        let mut h = Hand::new();
        h.s.ui.still = false;
        // all of Gyre's own, and some of the others: they have the same kinds of settings
        for i in (0..5).chain((5..h.s.shelf.len()).step_by(9)) {
            h.s.show(i);
            for v in h.s.shelf[i].skin.vars.clone() {
                for open in [Some(v.name.clone()), None] {
                    h.s.open = open;
                    for _ in 0..12 {
                        h.s.tick(&h.gpu, &h.text, &mut h.settings, &mut h.worn, 1.0 / 240.0).unwrap();
                    }
                }
            }
        }
    }

    /// A click far away in the picker is saved at once, while its knob and the wheel glide there. A drag stays on the pointer.
    #[test]
    fn the_pickers_knobs_glide() {
        let mut h = Hand::new();
        // not what this PC is set to: Windows Server has its animations off
        h.s.ui.still = false;
        let run = |h: &mut Hand, n: usize| {
            for _ in 0..n {
                h.s.tick(&h.gpu, &h.text, &mut h.settings, &mut h.worn, 1.0 / 120.0).unwrap();
            }
        };
        run(&mut h, 2);
        let top = (120..400).step_by(2).map(|y| y as f32).find(|y| {
            h.go(X + 20.0, *y);
            run(&mut h, 1);
            h.s.ui.hand
        });
        let name = h.s.shelf[0].skin.vars[0].name.clone();
        h.s.open = Some(name.clone());
        run(&mut h, 90);
        let y = top.expect("a first row") + 48.0 + 158.0 + 9.0;
        let saved = |h: &Hand| to_hsv(h.s.shelf[0].skin.color(&name))[0];
        let from = h.s.knobs.at[0].x;

        h.go(X + COL * 0.4, y);
        h.s.ui.hear(Heard::Down);
        run(&mut h, 1);
        h.s.ui.hear(Heard::Up);
        run(&mut h, 1);
        assert!((saved(&h) - 0.4).abs() < 0.01, "saved at once, as {}", saved(&h));
        // the pointer stands on a whole pixel, so the colour is a hair off 0.4
        let to = h.s.knobs.hsv[0];
        let (mut last, mut longest) = (from, 0.0f32);
        let far = (to - from).abs();
        for _ in 0..70 {
            run(&mut h, 1);
            let x = h.s.knobs.at[0].x;
            longest = longest.max((x - last).abs());
            assert!((x - to).abs() <= (last - to).abs() + 1e-4, "it never turns back: {last} then {x}, on the way to {to}");
            last = x;
        }
        assert!(longest < far * 0.12, "a jump of {longest} on a way of {far}");
        assert!((last - to).abs() < 0.002 && h.s.passing().is_none(), "and it arrives, at {last}");

        // hold, then drag across the bar in half a second
        h.go(X + COL * 0.2, y);
        h.s.ui.hear(Heard::Down);
        run(&mut h, 40);
        let mut behind = 0.0f32;
        for i in 0..60 {
            let at = 0.2 + 0.6 * i as f32 / 60.0;
            h.go(X + COL * at, y);
            run(&mut h, 1);
            behind = behind.max((h.s.knobs.at[0].x - at).abs() * COL);
        }
        assert!(behind < 14.0, "{behind} pixels behind the pointer");
        h.s.ui.hear(Heard::Up);
        run(&mut h, 60);
        assert!((h.s.knobs.at[0].x - saved(&h)).abs() < 0.002);

        // Reset brings the knob home as well
        h.s.todo.push(Todo::Reset);
        run(&mut h, 1);
        run(&mut h, 80);
        assert!((h.s.knobs.at[0].x - from).abs() < 0.01);
        assert!(h.s.passing().is_none());

        // with animations off in Windows the knob is there at once
        h.s.ui.still = true;
        h.go(X + COL * 0.7, y);
        h.s.ui.hear(Heard::Down);
        run(&mut h, 2);
        assert!((h.s.knobs.at[0].x - 0.7).abs() < 0.01 && h.s.passing().is_none());
    }

    /// The whole studio, clicked through like a person would, without touching the real pointer.
    #[test]
    fn a_person_can_change_and_use_skins() {
        let mut h = Hand::new();
        // not what this PC is set to: Windows Server has its animations off
        h.s.ui.still = false;
        let skins = gyre_skin::built_in();
        h.frames(2);
        let bottom = h.height();

        // drag the first slider, Glow, all the way to the right
        let glow = h.s.shelf[0].skin.vars.iter().position(|v| v.name == "glow").unwrap();
        let above: f32 = h.s.shelf[0].skin.vars[..glow].iter().map(|v| if matches!(v.kind, Kind::Number { .. }) { 56.0 } else { 46.0 }).sum();
        let top = (120..400).step_by(2).map(|y| y as f32).find(|y| {
            // the settings start where the first colour row reacts
            h.go(X + 20.0, *y);
            h.s.frame(&h.gpu, &h.text, &mut h.settings, &mut h.worn).unwrap();
            h.s.ui.hand
        });
        let y = top.expect("a first row") + above + 36.0;
        h.go(X + 100.0, y);
        h.s.ui.hear(Heard::Down);
        h.frames(1);
        h.go(X + 900.0, y);
        h.frames(2);
        h.s.ui.hear(Heard::Up);
        h.frames(2);
        assert_eq!(h.worn.skin.number("glow"), 2.0, "the wheel in use follows the slider at once");
        assert_eq!(Settings::load().changes["spiral-glass"]["glow"].as_float(), Some(2.0), "and it is saved");

        // pick the next skin with the keyboard, then use it with the big button
        h.s.ui.hear(Heard::Key(VK_RIGHT.0));
        h.frames(2);
        assert_eq!(h.s.at, 1);
        assert_eq!(h.worn.skin.id, skins[0].id, "looking is not using");
        h.click(X + COL / 2.0, bottom - 60.0);
        assert_eq!(h.worn.skin.id, skins[1].id);
        assert_eq!(Settings::load().skin, skins[1].id);

        // hide a slice of the first wheel, and the live wheel follows
        let menu = crate::explorer::MENU_TEST.lock().unwrap();
        h.click(X + 100.0, 50.0);
        assert_eq!(h.s.tab, WHEEL);
        h.frames(2);
        let before = h.s.slices.clone();
        // (the list also names the kind the file already is, which the wheel leaves out)
        let gone = (240..640).step_by(4).find_map(|y| {
            h.click(X + COL - 20.0, y as f32);
            gyre_tools::menu::changes().hidden.iter().filter_map(|h| h.rsplit('/').next()).find(|l| before.iter().any(|s| s.label == **l)).map(String::from)
        }).expect("a switch was found");
        std::thread::sleep(std::time::Duration::from_millis(300));
        h.frames(2);
        assert!(!h.s.slices.iter().any(|s| s.label == gone) && h.s.slices.len() < before.len(), "{gone} is hidden");
        gyre_tools::menu::change(Default::default());
        drop(menu);

        // every other page draws, and can be left again
        let mut x = X + 3.0;
        let ends: Vec<f32> = TABS.iter().map(|t| { x += wide(&h.text, &tr(t), 1.0) + 28.0; x - 24.0 }).collect();
        for tab in [TOOLS, WORKSHOP, DOWNLOADS, DEVICES, MODULES, 7, SKINS] {
            let x = ends[tab];
            h.click(x, 50.0);
            assert_eq!(h.s.tab, tab, "at {x}, held {:?}, scale {}", h.s.ui.held, h.s.ui.scale);
            h.frames(4);
        }

        // a skin someone added is worn, goes with the key on its corner, and comes back as it was
        let mut own = skins[1].clone();
        own.name = format!("Oops {}", std::process::id());
        let dir = store::add_skin(&mut own).unwrap();
        let ready = Dressed { skin: own.clone(), ps: h.gpu.program(&gpu_code()).unwrap() };
        h.s.shelf.push(Item { files: None, skin: own.clone(), built_in: false, ready: Some(ready.clone()), asked: true, broken: None });
        let last = h.s.shelf.len() - 1;
        h.s.show(last);
        h.s.todo.push(Todo::Wear);
        h.settings.changes.insert(own.id.clone(), toml::Table::from_iter([("glow".to_string(), toml::Value::Float(0.5))]).into());
        h.frames(2);
        assert_eq!(h.worn.skin.id, own.id);
        // it stands in the middle of the strip, with one of Gyre's own beside it
        let w = h.s.surface.size.0 as f32 / h.s.ui.scale;
        let corner = |d: f32| (SIDE + (w - SIDE) / 2.0 - 10.0 + changer::place(d) + changer::size(d) / 2.0 - 5.0, bottom - changer::STRIP - changer::size(d) / 2.0 + 5.0);
        h.pass(0.9);
        let (x, y) = corner(-1.0);
        h.click(x, y);
        assert_eq!(h.s.shelf.len(), last + 1, "the ones that came with Gyre stay");
        assert_eq!(h.s.at, last - 1, "it is only shown");
        h.s.show(last);
        h.pass(0.9);
        let (x, y) = corner(0.0);
        h.click(x, y);
        assert!(h.s.shelf.len() == last && !dir.exists(), "it is gone: {:?}", h.s.note.as_ref().map(|n| &n.text));
        assert!(h.worn.skin.id != own.id && h.settings.skin == h.worn.skin.id && !h.settings.changes.contains_key(&own.id));
        h.s.todo.push(Todo::Back);
        h.frames(2);
        assert!(dir.join("skin.toml").is_file() && h.s.shelf[last].skin.id == own.id && h.s.at == last, "{:?}", h.s.note.as_ref().map(|n| &n.text));
        assert_eq!(h.settings.changes[&own.id]["glow"].as_float(), Some(0.5));
        h.s.shelf[last].ready = Some(ready);
        h.frames(2);
        assert_eq!(h.worn.skin.id, own.id, "and it is worn again");
        std::fs::remove_dir_all(home()).unwrap();
    }

    /// The arrows beside the wheel, the arrow keys and the page with all skins.
    #[test]
    fn skins_can_be_leafed_through_and_searched() {
        let mut h = Hand::new();
        h.s.ui.still = false;
        let n = h.s.shelf.len();
        let run = |h: &mut Hand, n: usize| for _ in 0..n { h.s.tick(&h.gpu, &h.text, &mut h.settings, &mut h.worn, 1.0 / 60.0).unwrap(); };
        let key = |h: &mut Hand, k: VIRTUAL_KEY| { h.s.ui.hear(Heard::Key(k.0)); run(h, 1) };
        run(&mut h, 30);
        let (w, tall) = (h.s.surface.size.0 as f32 / h.s.ui.scale, h.height());
        let y = 76.0 + (tall - 76.0 - changer::UNDER) / 2.0;
        let x = |h: &mut Hand, from: f32, by: f32| {
            let mut x = from;
            // walk over from the wheel until the hand shows
            loop { x += by; h.go(x, y); run(h, 1); if h.s.ui.held.is_none() && h.s.ui.hand { return x + by * 4.0; } assert!(x > SIDE && x < w, "no arrow found"); }
        };
        let mid = SIDE + (w - SIDE) / 2.0 - 10.0;
        let (left, right) = (x(&mut h, mid - 215.0, -4.0), x(&mut h, mid + 215.0, 4.0));

        // a click is one step, and before the first comes the last
        let click = |h: &mut Hand, x: f32| { h.go(x, y); h.s.ui.hear(Heard::Down); run(h, 3); h.s.ui.hear(Heard::Up); run(h, 40) };
        // (the last one has a larger wheel, and the arrows still stand where they stood)
        click(&mut h, left);
        assert_eq!(h.s.at, n - 1);
        click(&mut h, right);
        click(&mut h, right);
        assert_eq!(h.s.at, 1);

        // held down it goes on, faster than the page follows, and the page has caught up at the end
        h.go(right, y);
        h.s.ui.hear(Heard::Down);
        run(&mut h, 90);
        h.s.ui.hear(Heard::Up);
        run(&mut h, 1);
        let to = h.s.changer.aim;
        assert!((7..14).contains(&to), "a second and a half is {to} steps");
        run(&mut h, 30);
        assert_eq!((h.s.at, h.s.changer.aim), (to, to));

        // two quick keys, then calm
        key(&mut h, VK_LEFT);
        key(&mut h, VK_LEFT);
        run(&mut h, 30);
        assert_eq!(h.s.at, to - 2);

        // the page with all of them: search, take the first with Enter
        h.s.todo.push(Todo::All(true));
        run(&mut h, 60);
        for c in "glass".chars() { h.s.ui.hear(Heard::Char(c)); }
        run(&mut h, 60);
        assert!(h.s.changer.all && h.s.at == to - 2);
        key(&mut h, VK_RETURN);
        run(&mut h, 60);
        assert!(!h.s.changer.all && h.s.shelf[h.s.at].skin.name == "Spiral glass", "{}", h.s.shelf[h.s.at].skin.name);
        // Escape only closes this page, and the arrow keys walk in it
        h.s.todo.push(Todo::All(true));
        run(&mut h, 60);
        key(&mut h, VK_DOWN);
        run(&mut h, 30);
        assert!(h.s.at >= 2 && h.s.at < 12, "one row down is {}", h.s.at);
        key(&mut h, VK_ESCAPE);
        run(&mut h, 60);
        assert!(!h.s.changer.all && h.s.ui.focus.is_none());
    }

    pub fn gpu_code() -> Vec<u8> {
        crate::gpu::compile("float4 main(float4 p : SV_Position) : SV_Target { return float4(0.2, 0.0, 0.0, 1.0); }", "main", "ps_5_0").unwrap()
    }
}
