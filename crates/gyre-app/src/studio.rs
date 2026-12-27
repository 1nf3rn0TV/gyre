//! The studio: try skins on a live wheel, change them, share them, and Gyre's own settings.
//!
//! Drawn from scratch every frame. Each control reads the pointer and draws itself in one go, and anything it
//! wants changed waits in `todo` until the frame is done.

use crate::gpu::{Behind, Frame, Gpu};
use crate::look::{draw, Dressed, Look};
use crate::overlay::{no_motion, screen_at};
use crate::store::{self, Settings};
use crate::surface::Surface;
use crate::text::{rgba, Text, FALLBACK};
use crate::{app, compile, shell};
use anyhow::Result;
use gyre_skin::{Kind, Skin, SkinError, Value};
use gyre_wheel::{Phase, Spring, Wheel};
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Instant, SystemTime};
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D11::ID3D11ShaderResourceView;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2};

const CLASS: PCWSTR = w!("GyreStudio");
/// The column of controls: where it starts and how wide it is.
const X: f32 = 40.0;
const COL: f32 = 372.0;
const SIDE: f32 = X + COL + 40.0;
const THUMB: f32 = 84.0;
const SMALLEST: (f32, f32) = (1040.0, 680.0);

type Rgb = [f32; 3];
#[derive(Clone, Copy, Default, Debug)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Area {
    fn has(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h
    }
}
fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
    Area { x, y, w, h }
}

// ---------- what the window hears ----------

pub enum Heard {
    Move(i32, i32),
    Down,
    Up,
    Turn(f32),
    Key(u16),
    Char(char),
    Out,
}

#[derive(Default)]
struct Input {
    at: (f32, f32),
    down: bool,
    hit: bool,
    up: bool,
    turn: f32,
    keys: Vec<u16>,
    chars: String,
}

// ---------- drawing ----------

/// Draws in the window's own units; `s` turns them into pixels.
struct Pen<'a> {
    d: &'a ID2D1DeviceContext,
    text: &'a Text,
    s: f32,
}

impl Pen<'_> {
    fn rect(&self, a: Area) -> D2D_RECT_F {
        let s = self.s;
        D2D_RECT_F { left: a.x * s, top: a.y * s, right: (a.x + a.w) * s, bottom: (a.y + a.h) * s }
    }
    fn shape(&self, a: Area, r: f32) -> D2D1_ROUNDED_RECT {
        let r = r.min(a.h / 2.0).min(a.w / 2.0) * self.s;
        D2D1_ROUNDED_RECT { rect: self.rect(a), radiusX: r, radiusY: r }
    }
    fn fill(&self, a: Area, r: f32, c: Rgb, o: f32) {
        unsafe {
            if let Ok(b) = self.d.CreateSolidColorBrush(&rgba(c, o), None) {
                self.d.FillRoundedRectangle(&self.shape(a, r), &b);
            }
        }
    }
    fn ring(&self, a: Area, r: f32, width: f32, c: Rgb, o: f32) {
        unsafe {
            if let Ok(b) = self.d.CreateSolidColorBrush(&rgba(c, o), None) {
                self.d.DrawRoundedRectangle(&self.shape(a, r), &b, width * self.s, None);
            }
        }
    }
    fn dot(&self, x: f32, y: f32, r: f32, c: Rgb, o: f32) {
        self.fill(area(x - r, y - r, r * 2.0, r * 2.0), r, c, o);
    }
    fn blend(&self, a: Area, across: bool, stops: &[(f32, Rgb, f32)]) -> Option<ID2D1LinearGradientBrush> {
        let list: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(p, c, o)| D2D1_GRADIENT_STOP { position: *p, color: rgba(*c, *o) }).collect();
        let r = self.rect(a);
        let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { X: r.left, Y: r.top },
            endPoint: if across { Vector2 { X: r.right, Y: r.top } } else { Vector2 { X: r.left, Y: r.bottom } },
        };
        unsafe {
            let t: ID2D1RenderTarget = self.d.cast().ok()?;
            let g = t.CreateGradientStopCollection(&list, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            t.CreateLinearGradientBrush(&ends, None, &g).ok()
        }
    }
    fn wash(&self, a: Area, r: f32, across: bool, stops: &[(f32, Rgb, f32)]) {
        if let Some(b) = self.blend(a, across, stops) {
            unsafe { self.d.FillRoundedRectangle(&self.shape(a, r), &b) };
        }
    }
    /// Everything drawn until `lift` fades out at the top and bottom of this area.
    fn veil(&self, a: Area, top: f32, bottom: f32) {
        let k = [0.0; 3];
        let stops = [(0.0, k, if top > 0.0 { 0.0 } else { 1.0 }), ((top.max(0.001) / a.h).min(0.5), k, 1.0), (1.0 - (bottom.max(0.001) / a.h).min(0.5), k, 1.0), (1.0, k, if bottom > 0.0 { 0.0 } else { 1.0 })];
        let brush = self.blend(a, false, &stops).and_then(|b| b.cast::<ID2D1Brush>().ok());
        let mut p = D2D1_LAYER_PARAMETERS1 {
            contentBounds: self.rect(a),
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(brush),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe {
            self.d.PushLayer(&p, None);
            ManuallyDrop::drop(&mut p.opacityBrush);
        }
    }
    fn lift(&self) {
        unsafe { self.d.PopLayer() };
    }
    #[allow(clippy::too_many_arguments)]
    fn say(&self, t: &str, font: &str, size: f32, weight: f32, x: f32, y: f32, width: f32, wrap: bool, c: Rgb, o: f32) -> (f32, f32) {
        let s = self.s;
        match self.text.line(t, font, size * s, weight, width * s, wrap) {
            Ok(l) => {
                l.draw(self.d, (x * s).round(), (y * s).round(), c, o);
                (l.w / s, l.h / s)
            }
            Err(_) => (0.0, 0.0),
        }
    }
    fn wide(&self, t: &str, size: f32, weight: f32) -> f32 {
        self.text.line(t, FALLBACK, size * self.s, weight, 4000.0, false).map_or(0.0, |l| l.w / self.s)
    }
    fn mid(&self, t: &str, size: f32, weight: f32, x: f32, y: f32, c: Rgb, o: f32) {
        if let Ok(l) = self.text.line(t, FALLBACK, size * self.s, weight, 4000.0, false) {
            l.middle(self.d, x * self.s, y * self.s, 1.0, c, o);
        }
    }
}

fn wide(text: &Text, t: &str, s: f32) -> f32 {
    text.line(t, FALLBACK, 13.5 * s, 600.0, 4000.0, false).map_or(0.0, |l| l.w / s)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

pub fn to_hsv(c: Rgb) -> [f32; 3] {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = hi - lo;
    let h = if d < 1e-5 {
        0.0
    } else if hi == c[0] {
        ((c[1] - c[2]) / d).rem_euclid(6.0)
    } else if hi == c[1] {
        (c[2] - c[0]) / d + 2.0
    } else {
        (c[0] - c[1]) / d + 4.0
    };
    [h / 6.0, if hi < 1e-5 { 0.0 } else { d / hi }, hi]
}

pub fn from_hsv([h, s, v]: [f32; 3]) -> Rgb {
    let f = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [f(5.0), f(3.0), f(1.0)]
}

// ---------- skins on the shelf ----------

struct Item {
    skin: Skin,
    built_in: bool,
    ready: Option<Dressed>,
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

fn compiler() -> (Sender<(String, Skin, bool)>, Receiver<Made>) {
    let (ask, asked) = channel::<(String, Skin, bool)>();
    let (answer, answers) = channel();
    std::thread::spawn(move || {
        while let Ok((id, skin, pasted)) = asked.recv() {
            let code = compile::code(&skin);
            if answer.send(Made { id, skin, pasted, code }).is_err() {
                break;
            }
        }
    });
    (ask, answers)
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
    Menu(bool),
    Start(bool),
    Pause(bool),
    GetFfmpeg,
}

/// The knobs of the colour picker on their way to the chosen colour.
struct Knobs {
    at: [Spring; 3],
    /// 0 after a click, 1 a moment into a drag.
    grip: f32,
    /// The skin and the setting they belong to.
    of: Option<(usize, String)>,
}

impl Knobs {
    fn on(hsv: [f32; 3], of: Option<(usize, String)>) -> Knobs {
        Knobs { at: hsv.map(Spring::at), grip: 0.0, of }
    }
    fn hsv(&self) -> [f32; 3] {
        [self.at[0].x.clamp(0.0, 0.9999), self.at[1].x.clamp(0.0, 1.0), self.at[2].x.clamp(0.0, 1.0)]
    }
}

struct Note {
    text: String,
    fix: Option<String>,
    born: Instant,
}

pub struct Studio {
    pub hwnd: HWND,
    pub surface: Surface,
    pub scale: f32,
    input: Input,
    held: Option<u32>,
    hand: bool,
    clip: Option<Area>,
    springs: HashMap<u32, Spring>,
    dt: f32,
    last: Instant,
    time: f32,
    still: bool,
    todo: Vec<Todo>,

    tab: usize,
    shelf: Vec<Item>,
    at: usize,
    ask: Sender<(String, Skin, bool)>,
    made: Receiver<Made>,
    /// The skin that was shown before, while the new one opens over it.
    before: Option<Dressed>,
    shown: Option<String>,
    reveal: f32,
    looked: Instant,
    note: Option<Note>,

    kind: usize,
    wheel: Wheel,
    labels: Vec<Vec<String>>,
    demo: f32,
    alone: f32,
    minis: Vec<Wheel>,

    open: Option<String>,
    /// Scroll until the control that was just opened can be seen.
    follow: f32,
    hsv: [f32; 3],
    knobs: Knobs,
    typed: String,
    scroll: Spring,
    scroll_to: f32,
    tall: f32,
    fonts: Vec<String>,
    font_scroll: Spring,
    font_to: f32,
    row_scroll: Spring,
    row_to: f32,

    desktop: bool,
    picture: Option<ID3D11ShaderResourceView>,
    in_menu: bool,
    at_start: bool,
    ffmpeg: bool,
    colour_of_frame: Option<Rgb>,
}

unsafe extern "system" fn studio_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let hear = |e| app::send(app::Event::Studio(e));
    let xy = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    match m {
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            hear(Heard::Move(xy.0, xy.1));
        }
        0x02A3 => hear(Heard::Out), // WM_MOUSELEAVE
        WM_LBUTTONDOWN => {
            SetCapture(h);
            hear(Heard::Move(xy.0, xy.1));
            hear(Heard::Down);
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            hear(Heard::Up);
        }
        WM_MOUSEWHEEL => hear(Heard::Turn((wp.0 >> 16) as i16 as f32 / 120.0)),
        WM_KEYDOWN => hear(Heard::Key(wp.0 as u16)),
        WM_CHAR => {
            if let Some(c) = char::from_u32(wp.0 as u32).filter(|c| !c.is_control()) {
                hear(Heard::Char(c));
            }
        }
        WM_CLOSE => app::send(app::Event::StudioClosed),
        WM_ERASEBKGND => return LRESULT(1),
        WM_GETMINMAXINFO => {
            let s = windows::Win32::UI::HiDpi::GetDpiForWindow(h).max(96) as f32 / 96.0;
            let i = &mut *(lp.0 as *mut MINMAXINFO);
            i.ptMinTrackSize = POINT { x: (SMALLEST.0 * s) as i32, y: (SMALLEST.1 * s) as i32 };
        }
        WM_DPICHANGED => {
            let r = &*(lp.0 as *const RECT);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        // Windows runs its own loop while a window is moved or resized. The timer keeps the wheel alive in it.
        WM_ENTERSIZEMOVE => {
            SetTimer(Some(h), 1, 8, None);
        }
        WM_EXITSIZEMOVE => {
            let _ = KillTimer(Some(h), 1);
        }
        WM_TIMER | WM_SIZE => app::while_moving(),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

/// Things on the example wheels: what a photo gets.
fn examples() -> Vec<Vec<String>> {
    let l = |s: &str| s.split(',').map(String::from).collect();
    vec![l("JPG,PNG,WebP,AVIF,PDF,GIF,ICO,TIFF"), l("Compress,Half size,Rotate,Mirror,Square,Strip info,Read text"), l("Copy path,Copy,Copy to,Move to,Zip,Terminal")]
}

fn says(kind: usize, label: &str) -> String {
    if kind == 0 { format!("to {label}") } else { label.to_string() }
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

impl Studio {
    /// `hello` shows the settings page first, with the keys, for someone who opens Gyre for the first time.
    pub fn new(gpu: &Gpu, text: &Text, settings: &Settings, worn: &Dressed, hello: bool, size: Option<(f32, f32)>) -> Result<Studio> {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let _ = app::class(CLASS, Some(studio_proc));
        });
        let (screen, scale) = screen_at(crate::overlay::cursor());
        let (sw, sh) = ((screen.right - screen.left) as f32, (screen.bottom - screen.top) as f32);
        let (w, h) = size.unwrap_or(((1240.0 * scale).min(sw * 0.94), (800.0 * scale).min(sh * 0.94)));
        let (x, y) = (screen.left as f32 + (sw - w) / 2.0, screen.top as f32 + (sh - h) / 2.0);
        let hwnd = unsafe {
            CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, CLASS, w!("Gyre"), WS_OVERLAPPEDWINDOW, x as i32, y as i32, w as i32, h as i32, None, None, Some(GetModuleHandleW(None)?.into()), None)?
        };
        // the studio sets the pointer itself
        unsafe { SetClassLongPtrW(hwnd, GCLP_HCURSOR, 0) };
        let (ask, made) = compiler();
        let mut shelf: Vec<Item> = store::all_skins()
            .into_iter()
            .map(|e| {
                let mut skin = e.skin;
                settings.dress(&mut skin);
                Item { files: changed_at(&skin.id), skin, built_in: e.built_in, ready: None, broken: None }
            })
            .collect();
        let at = shelf.iter().position(|i| i.skin.id == worn.skin.id).unwrap_or(0);
        shelf[at].ready = Some(worn.clone());
        for i in shelf.iter().filter(|i| i.ready.is_none()) {
            let _ = ask.send((i.skin.id.clone(), i.skin.clone(), false));
        }
        let still = no_motion();
        let labels = examples();
        let mut wheel = Wheel::new(labels[0].len(), worn.skin.shape.twist);
        wheel.still = still;
        let mut r = RECT::default();
        unsafe { GetClientRect(hwnd, &mut r)? };
        let symbols = ["symbol", "webdings", "wingdings", "mdl2", "icons", "emoji", "marlett", "outlook", "extra"];
        Ok(Studio {
            hwnd,
            surface: Surface::new(gpu, hwnd, r.right.max(8) as u32, r.bottom.max(8) as u32)?,
            scale,
            input: Input { at: (-1.0, -1.0), ..Default::default() },
            held: None,
            hand: false,
            clip: None,
            springs: HashMap::new(),
            dt: 0.0,
            last: Instant::now(),
            time: 0.0,
            still,
            todo: vec![],
            tab: hello as usize,
            minis: shelf.iter().map(|i| mini(&i.skin)).collect(),
            shelf,
            at,
            ask,
            made,
            before: None,
            shown: Some(worn.skin.id.clone()),
            reveal: 1.0,
            looked: Instant::now(),
            note: None,
            kind: 0,
            wheel,
            labels,
            demo: 0.0,
            alone: 0.0,
            open: None,
            follow: 0.0,
            hsv: [0.0; 3],
            knobs: Knobs::on([0.0; 3], None),
            typed: String::new(),
            scroll: Spring::default(),
            scroll_to: 0.0,
            tall: 0.0,
            fonts: text.families.iter().filter(|f| !f.starts_with('@') && !symbols.iter().any(|s| f.to_lowercase().contains(s))).cloned().collect(),
            font_scroll: Spring::default(),
            font_to: 0.0,
            row_scroll: Spring::default(),
            row_to: 0.0,
            desktop: false,
            picture: None,
            in_menu: shell::in_menu(),
            at_start: shell::at_start(),
            ffmpeg: gyre_engines::tools::find(gyre_engines::tools::Tool::Ffmpeg).is_some(),
            colour_of_frame: None,
        })
    }

    pub fn appear(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() }
    }

    pub fn hear(&mut self, h: Heard) {
        match h {
            Heard::Move(x, y) => self.input.at = (x as f32 / self.scale, y as f32 / self.scale),
            Heard::Down => (self.input.down, self.input.hit) = (true, true),
            Heard::Up => (self.input.down, self.input.up) = (false, true),
            Heard::Turn(t) => self.input.turn += t,
            Heard::Key(k) => self.input.keys.push(k),
            Heard::Char(c) => self.input.chars.push(c),
            Heard::Out => {
                if !self.input.down {
                    self.input.at = (-1.0, -1.0);
                }
            }
        }
    }

    // ----- small helpers for controls -----

    fn flow(&mut self, id: u32, to: f32, k: f32, d: f32) -> f32 {
        let (dt, still) = (self.dt, self.still);
        let s = self.springs.entry(id).or_insert_with(|| Spring::at(to));
        if still {
            *s = Spring::at(to);
        } else {
            for _ in 0..4 {
                s.step(to, k, d, dt / 4.0);
            }
        }
        s.x
    }

    /// Hover, held, clicked.
    fn touch(&mut self, id: u32, a: Area) -> (bool, bool, bool) {
        let p = self.input.at;
        let inside = a.has(p) && self.clip.is_none_or(|c| c.has(p));
        if inside && self.input.hit && self.held.is_none() {
            self.held = Some(id);
        }
        let mine = self.held == Some(id);
        let over = inside && (self.held.is_none() || mine);
        if over || mine {
            self.hand = true;
        }
        (over, mine, mine && inside && self.input.up)
    }

    fn button(&mut self, p: &Pen, id: u32, a: Area, label: &str, solid: f32, ink: Rgb, paper: Rgb) -> bool {
        let (over, held, click) = self.touch(id, a);
        let press = self.flow(id, if held { 1.0 } else { 0.0 }, 700.0, 30.0);
        let glow = self.flow(id + 500, over as i32 as f32, 260.0, 30.0);
        let k = press * 1.6;
        let b = area(a.x + k, a.y + k * 0.5, a.w - k * 2.0, a.h - k);
        p.fill(b, a.h, ink, 0.10 + 0.07 * glow + (0.90 - 0.13 * glow) * solid);
        p.mid(label, if a.h > 44.0 { 15.5 } else { 13.5 }, 600.0, b.x + b.w / 2.0, b.y + b.h / 2.0, mix(ink, paper, solid), 1.0);
        click
    }

    /// A row of choices with one marker that slides between them.
    #[allow(clippy::too_many_arguments)]
    fn segments(&mut self, p: &Pen, id: u32, x: f32, y: f32, h: f32, names: &[&str], at: usize, ink: Rgb, paper: Rgb, stretch: Option<f32>) -> (f32, Option<usize>) {
        let mut widths: Vec<f32> = names.iter().map(|n| p.wide(n, 13.5, 600.0) + 28.0).collect();
        if let Some(full) = stretch {
            let spare = (full - 6.0 - widths.iter().sum::<f32>()).max(0.0) / names.len() as f32;
            widths.iter_mut().for_each(|w| *w += spare);
        }
        let total: f32 = widths.iter().sum();
        p.fill(area(x, y, total + 6.0, h), h, ink, 0.10);
        let left: f32 = widths[..at].iter().sum();
        let mx = self.flow(id, left, 330.0, 30.0);
        let mw = self.flow(id + 1, widths[at], 330.0, 30.0);
        p.fill(area(x + 3.0 + mx, y + 3.0, mw, h - 6.0), h, ink, 1.0);
        let (mut cx, mut picked) = (x + 3.0, None);
        for (i, n) in names.iter().enumerate() {
            let (over, _, click) = self.touch(id + 10 + i as u32, area(cx, y, widths[i], h));
            // text turns to the other colour as the marker passes under it
            let under = 1.0 - ((cx - x - 3.0 - mx).abs() / widths[i].max(1.0)).clamp(0.0, 1.0);
            p.mid(n, 13.5, 600.0, cx + widths[i] / 2.0, y + h / 2.0, mix(ink, paper, (under * 1.6 - 0.3).clamp(0.0, 1.0)), if over || i == at { 1.0 } else { 0.82 });
            if click && i != at {
                picked = Some(i);
            }
            cx += widths[i];
        }
        (total + 6.0, picked)
    }

    fn switch(&mut self, p: &Pen, id: u32, row: Area, on: bool, ink: Rgb, paper: Rgb) -> bool {
        let (over, held, click) = self.touch(id, row);
        let t = self.flow(id, on as i32 as f32, 420.0, 30.0);
        let g = self.flow(id + 1, over as i32 as f32, 260.0, 30.0);
        let squash = self.flow(id + 2, held as i32 as f32, 500.0, 30.0) * 4.0;
        let a = area(row.x + row.w - 48.0, row.y + (row.h - 28.0) / 2.0, 48.0, 28.0);
        p.fill(a, 14.0, ink, 0.16 + 0.07 * g + 0.77 * t.clamp(0.0, 1.0));
        let (w, x) = (20.0 + squash, a.x + 4.0 + (20.0 - squash) * t);
        p.fill(area(x, a.y + 4.0, w, 20.0), 10.0, mix(ink, paper, t.clamp(0.0, 1.0)), 1.0);
        click
    }

    fn body(&mut self, p: &Pen, t: &str, x: f32, y: f32, w: f32, ink: Rgb) -> f32 {
        p.say(t, FALLBACK, 14.5, 400.0, x, y, w, true, ink, 0.86).1
    }

    // ----- one setting of a skin. Returns how tall it is -----

    fn setting(&mut self, p: &Pen, n: u32, v: &gyre_skin::Var, y: f32, ink: Rgb, paper: Rgb) -> f32 {
        let id = 2000 + n * 40;
        let label = |h: f32| p.say(&v.label, FALLBACK, 14.5, 500.0, X, y + (h - 20.0) / 2.0, COL * 0.62, false, ink, 0.96);
        match (&v.kind, &v.value) {
            (Kind::Number { min, max, step }, Value::Number(now)) => {
                label(26.0);
                let digits = if *step >= 1.0 { 0 } else if *step >= 0.1 { 1 } else { 2 };
                let shown = format!("{now:.digits$}");
                p.say(&shown, FALLBACK, 14.5, 500.0, X + COL - p.wide(&shown, 14.5, 500.0) - 1.0, y + 3.0, 90.0, false, ink, 0.96);
                let (over, held, _) = self.touch(id, area(X - 8.0, y + 24.0, COL + 16.0, 24.0));
                let g = self.flow(id + 1, (over || held) as i32 as f32, 320.0, 24.0);
                let end = (now - min) / (max - min).max(1e-6);
                let t = self.flow(id + 2, end, if held { 1500.0 } else { 420.0 }, if held { 74.0 } else { 36.0 }).clamp(0.0, 1.0);
                let (ty, x) = (y + 36.0, X + 8.0 + t * (COL - 16.0));
                p.fill(area(X, ty - 2.0, COL, 4.0), 2.0, ink, 0.20);
                p.fill(area(X, ty - 2.0, x - X, 4.0), 2.0, ink, 0.92);
                p.dot(x, ty, 7.5 + 2.0 * g, ink, 1.0);
                if held {
                    let want = min + ((self.input.at.0 - X - 8.0) / (COL - 16.0)).clamp(0.0, 1.0) * (max - min);
                    let want = if *step > 0.0 { min + ((want - min) / step).round() * step } else { want };
                    let want = want.clamp(*min, *max);
                    if want != *now || self.input.up {
                        self.todo.push(Todo::Set(v.name.clone(), Value::Number(want), self.input.up));
                    }
                }
                56.0
            }
            (Kind::Toggle, Value::Toggle(on)) => {
                label(40.0);
                if self.switch(p, id, area(X, y, COL, 40.0), *on, ink, paper) {
                    self.todo.push(Todo::Set(v.name.clone(), Value::Toggle(!on), true));
                }
                46.0
            }
            (Kind::Choice(list), Value::Choice(at)) => {
                label(26.0);
                let names: Vec<&str> = list.iter().map(String::as_str).collect();
                if let (_, Some(i)) = self.segments(p, id, X, y + 28.0, 36.0, &names, *at, ink, paper, Some(COL)) {
                    self.todo.push(Todo::Set(v.name.clone(), Value::Choice(i), true));
                }
                76.0
            }
            (Kind::Color, Value::Color(c)) => {
                label(40.0);
                let open = self.open.as_deref() == Some(&v.name);
                let (over, _, click) = self.touch(id, area(X, y, COL, 40.0));
                let g = self.flow(id + 1, over as i32 as f32, 320.0, 24.0);
                let seen = self.passing().filter(|(name, _)| *name == v.name).map_or(*c, |(_, c)| c);
                let hex = gyre_skin::hex(seen);
                let shown = if open && !self.typed.is_empty() { format!("#{}", self.typed) } else { hex };
                p.say(&shown, "Cascadia Mono, Consolas", 13.0, 400.0, X + COL - 62.0 - 62.0, y + 11.0, 70.0, false, ink, 0.86);
                let a = area(X + COL - 48.0 - g, y + 6.0 - g * 0.5, 48.0 + g * 2.0, 28.0 + g);
                p.fill(a, 14.0, seen, 1.0);
                p.ring(a, 14.0, 1.2, ink, 0.38 + 0.3 * g);
                if click {
                    self.hsv = to_hsv(*c);
                    self.typed.clear();
                    self.todo.push(Todo::Expand((!open).then(|| v.name.clone())));
                }
                let t = self.flow(id + 3, open as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
                if t > 0.01 {
                    self.picker(p, id, y + 48.0, t, open, &v.name, ink);
                }
                46.0 + 196.0 * t
            }
            (Kind::Font, Value::Font(list)) => {
                label(40.0);
                let open = self.open.as_deref() == Some(&v.name);
                let name = p.text.family(list).to_string();
                let (over, _, click) = self.touch(id, area(X, y, COL, 40.0));
                let l = p.text.line(&name, &name, 15.0 * p.s, 500.0, 200.0 * p.s, false).map_or(0.0, |l| l.w / p.s);
                let g = self.flow(id + 1, over as i32 as f32, 320.0, 24.0);
                p.fill(area(X + COL - l - 28.0, y + 4.0, l + 28.0, 32.0), 16.0, ink, 0.10 + 0.08 * g);
                p.say(&name, &name, 15.0, 500.0, X + COL - l - 14.0, y + 10.0, 200.0, false, ink, 1.0);
                if click {
                    let row = self.fonts.iter().position(|f| *f == name).unwrap_or(0);
                    self.font_to = (row as f32 * 34.0 - 80.0).max(0.0);
                    self.font_scroll = Spring::at(self.font_to);
                    self.todo.push(Todo::Expand((!open).then(|| v.name.clone())));
                }
                let t = self.flow(id + 3, open as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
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
        let Some((at, name)) = open.or_else(|| self.knobs.of.clone()) else { return };
        let Some(c) = color(self, at, &name) else { return };
        // changed somewhere else, such as by Reset
        if from_hsv(self.hsv).iter().zip(&c).any(|(a, b)| (a - b).abs() > 0.004) {
            self.hsv = to_hsv(c);
        }
        let of = Some((at, name));
        let near = self.knobs.at.iter().zip(&self.hsv).all(|(s, to)| (s.x - to).abs() < 0.001 && s.v.abs() < 0.02);
        if self.still || self.knobs.of != of || near {
            self.knobs = Knobs { grip: self.knobs.grip, ..Knobs::on(self.hsv, of) };
            return;
        }
        let w = 18.0 + 77.0 * self.knobs.grip * self.knobs.grip;
        let steps = (self.dt / 0.002).ceil().max(1.0);
        for _ in 0..steps as usize {
            for (s, to) in self.knobs.at.iter_mut().zip(self.hsv) {
                s.step(to, w * w, 2.0 * w, self.dt / steps);
            }
        }
    }

    /// The setting whose colour is still gliding, and the colour it shows meanwhile.
    fn passing(&self) -> Option<(String, Rgb)> {
        let (at, name) = self.knobs.of.as_ref()?;
        let moving = self.knobs.at.iter().zip(&self.hsv).any(|(s, to)| s.x != *to);
        (*at == self.at && moving).then(|| (name.clone(), from_hsv(self.knobs.hsv())))
    }

    #[allow(clippy::too_many_arguments)]
    fn picker(&mut self, p: &Pen, id: u32, y: f32, t: f32, open: bool, name: &str, ink: Rgb) {
        let (sq, hue) = (area(X, y, COL, 146.0 * t), area(X, y + 158.0 * t, COL, 18.0 * t));
        let seen = self.knobs.hsv();
        let full = from_hsv([seen[0], 1.0, 1.0]);
        p.fill(sq, 14.0, full, t);
        p.wash(sq, 14.0, true, &[(0.0, [1.0; 3], t), (1.0, [1.0; 3], 0.0)]);
        p.wash(sq, 14.0, false, &[(0.0, [0.0; 3], 0.0), (1.0, [0.0; 3], t)]);
        let rainbow: Vec<(f32, Rgb, f32)> = (0..7).map(|i| (i as f32 / 6.0, from_hsv([i as f32 / 6.0, 1.0, 1.0]), t)).collect();
        p.wash(hue, 9.0, true, &rainbow);
        if !open {
            return;
        }
        let (_, in_sq, _) = self.touch(id + 4, sq);
        let (_, in_hue, _) = self.touch(id + 5, hue);
        let (mx, my) = self.input.at;
        if in_sq {
            self.hsv[1] = ((mx - sq.x) / sq.w).clamp(0.0, 1.0);
            self.hsv[2] = 1.0 - ((my - sq.y) / sq.h).clamp(0.0, 1.0);
        }
        if in_hue {
            self.hsv[0] = ((mx - hue.x) / hue.w).clamp(0.0, 0.9999);
        }
        self.knobs.grip = if in_sq || in_hue { (self.knobs.grip + self.dt / 0.22).min(1.0) } else { 0.0 };
        let mut done = None;
        if in_sq || in_hue {
            self.typed.clear();
            done = Some(from_hsv(self.hsv));
        }
        // a colour can also be typed or pasted
        if self.input.keys.contains(&VK_BACK.0) {
            self.typed.pop();
        }
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        if ctrl && self.input.keys.contains(&(b'V' as u16)) {
            if let Some(c) = shell::paste_text().and_then(|t| gyre_skin::parse_hex(t.trim())) {
                self.hsv = to_hsv(c);
                self.typed.clear();
                done = Some(c);
            }
        } else {
            for c in self.input.chars.clone().chars().filter(char::is_ascii_hexdigit) {
                if self.typed.len() >= 6 {
                    self.typed.clear();
                }
                self.typed.push(c.to_ascii_lowercase());
                if self.typed.len() == 6 {
                    if let Some(c) = gyre_skin::parse_hex(&format!("#{}", self.typed)) {
                        self.hsv = to_hsv(c);
                        done = Some(c);
                    }
                }
            }
        }
        if let Some(c) = done {
            self.todo.push(Todo::Set(name.into(), Value::Color(c), !self.input.down));
        }
        let (x, y) = (sq.x + seen[1] * sq.w, sq.y + (1.0 - seen[2]) * sq.h);
        // the square starts flat while it opens, so there may be no room for the marker yet: clamp would panic then
        let (x, y) = (x.clamp(sq.x + 9.0, sq.x + sq.w - 9.0), y.min(sq.y + sq.h - 9.0).max(sq.y + 9.0 * t));
        let _ = ink;
        p.dot(x, y, 10.0 * t, [0.05; 3], 0.35 * t);
        p.dot(x, y, 9.0 * t, [1.0; 3], t);
        p.dot(x, y, 6.5 * t, from_hsv(seen), t);
        let hx = (hue.x + seen[0] * hue.w).clamp(hue.x + 9.0, hue.x + hue.w - 9.0);
        p.dot(hx, hue.y + hue.h / 2.0, 12.0 * t, [0.05; 3], 0.30 * t);
        p.dot(hx, hue.y + hue.h / 2.0, 11.0 * t, [1.0; 3], t);
        p.dot(hx, hue.y + hue.h / 2.0, 7.5 * t, full, t);
    }

    fn font_list(&mut self, p: &Pen, a: Area, var: &str, now: &str, open: bool, ink: Rgb) {
        const ROW: f32 = 34.0;
        p.fill(a, 14.0, ink, 0.08);
        if a.h < 60.0 {
            return;
        }
        let most = (self.fonts.len() as f32 * ROW + 12.0 - a.h).max(0.0);
        if open && a.has(self.input.at) && self.input.turn != 0.0 {
            self.font_to -= self.input.turn * ROW * 3.0;
            self.input.turn = 0.0;
        }
        self.font_to = self.font_to.clamp(0.0, most);
        glide(&mut self.font_scroll, self.font_to, self.dt, self.still);
        let at = self.font_scroll.x;
        let old = self.clip;
        self.clip = Some(a);
        p.veil(a, 14.0, 14.0);
        let first = (at / ROW) as usize;
        for i in first..(first + (a.h / ROW) as usize + 2).min(self.fonts.len()) {
            let name = self.fonts[i].clone();
            let r = area(a.x + 6.0, a.y + 6.0 + i as f32 * ROW - at, a.w - 12.0, ROW);
            let (over, _, click) = self.touch(100_000 + i as u32, r);
            let mine = name == now;
            if mine || over {
                p.fill(r, 10.0, ink, if mine { 0.20 } else { 0.10 });
            }
            p.say(&name, &name, 15.0, 400.0, r.x + 12.0, r.y + 7.0, r.w - 24.0, false, ink, 1.0);
            if click {
                self.todo.push(Todo::Set(var.into(), Value::Font(name), true));
            }
        }
        p.lift();
        self.clip = old;
    }

    // ----- a whole frame -----

    pub fn frame(&mut self, gpu: &Gpu, text: &Text, settings: &mut Settings, worn: &mut Dressed) -> Result<()> {
        self.dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let mut r = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut r)?;
            self.scale = windows::Win32::UI::HiDpi::GetDpiForWindow(self.hwnd).max(96) as f32 / 96.0;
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
        unsafe { SetCursor(LoadCursorW(None, if self.hand { IDC_HAND } else { IDC_ARROW }).ok()) };
        self.heard();
        Ok(())
    }

    /// Everything the person did has been answered.
    fn heard(&mut self) {
        if self.input.up {
            self.held = None;
        }
        let i = &mut self.input;
        (i.hit, i.up, i.turn) = (false, false, 0.0);
        i.keys.clear();
        i.chars.clear();
    }

    /// Wait until every skin can be drawn.
    pub fn wait(&mut self, gpu: &Gpu, settings: &Settings) {
        let t0 = Instant::now();
        while self.shelf.iter().any(|i| i.ready.is_none() && i.broken.is_none()) && t0.elapsed().as_secs() < 40 {
            self.collect(gpu, settings);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// One frame of a preview, a fixed time after the last one.
    pub fn film(&mut self, gpu: &Gpu, text: &Text, settings: &mut Settings, worn: &mut Dressed, dt: f32) -> Result<Vec<u8>> {
        self.tick(gpu, text, settings, worn, dt)?;
        Ok(gpu.read(&self.surface.texture()?)?.0)
    }

    fn tick(&mut self, gpu: &Gpu, text: &Text, settings: &mut Settings, worn: &mut Dressed, dt: f32) -> Result<()> {
        self.dt = dt;
        self.paint(gpu, text, settings, worn)?;
        self.act(gpu, settings, worn);
        self.heard();
        Ok(())
    }

    /// Skins that finished compiling.
    fn collect(&mut self, gpu: &Gpu, settings: &Settings) {
        while let Ok(m) = self.made.try_recv() {
            let own = self.shelf.iter().position(|i| i.skin.id == m.id);
            let check = m.pasted || own.is_some_and(|i| !self.shelf[i].built_in);
            let made = match m.code {
                Ok(code) => dress(gpu, &m.skin, &code, check).map_err(SkinError::Format),
                Err(e) => Err(e),
            };
            match (made, m.pasted) {
                (Ok(mut d), true) => match store::add_skin(&mut d.skin) {
                    Ok(_) => {
                        let name = d.skin.name.clone();
                        self.minis.push(mini(&d.skin));
                        self.shelf.push(Item { files: changed_at(&d.skin.id), skin: d.skin.clone(), built_in: false, ready: Some(d), broken: None });
                        self.tell(format!("{name} is ready. Change it here, or press Use this skin."), None);
                        self.todo.push(Todo::Show(self.shelf.len() - 1));
                    }
                    Err(e) => self.tell(format!("Could not save the skin: {e}"), None),
                },
                (Err(e), true) => self.tell(format!("That skin does not work yet: {e}"), Some(gyre_skin::fix_prompt(&e, &m.skin.to_text()))),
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
            Ok(s) => {
                let _ = self.ask.send((id, s, false));
            }
            Err(e) => self.tell(format!("{name} does not work: {e}"), None),
        }
    }

    fn tell(&mut self, text: String, fix: Option<String>) {
        self.note = Some(Note { text, fix, born: Instant::now() });
    }

    fn paint(&mut self, gpu: &Gpu, text: &Text, settings: &Settings, worn: &Dressed) -> Result<()> {
        let s = self.scale;
        let (w, h) = (self.surface.size.0 as f32 / s, self.surface.size.1 as f32 / s);
        self.hand = false;
        self.clip = None;

        // ----- which skin is on the page -----
        self.chase();
        let mut now = self.shelf[self.at].ready.clone().or_else(|| self.before.clone()).unwrap_or_else(|| worn.clone());
        if let Some((name, c)) = self.passing().filter(|_| now.skin.id == self.shelf[self.at].skin.id) {
            now.skin.set(&name, Value::Color(c));
        }
        if self.shown.as_deref() != Some(&now.skin.id) {
            self.shown = Some(now.skin.id.clone());
            self.wheel.twist = now.skin.shape.twist;
            self.reveal = if self.still { 1.0 } else { 0.0 };
        }
        self.reveal = (self.reveal + self.dt / 0.9).min(1.0);
        let grown = 1.0 - (1.0 - self.reveal).powi(3);
        let old = self.before.clone().filter(|_| self.reveal < 1.0);
        let from = old.as_ref().map_or(&now.skin.page, |o| &o.skin.page);
        let shade = (grown * 1.5).min(1.0);
        let (ink, paper) = (mix(from.ink, now.skin.page.ink, shade), mix(from.paper, now.skin.page.paper, shade));
        self.frame_colour(paper, ink);

        // ----- the wheel -----
        let mid = (SIDE + (w - SIDE) / 2.0 - 10.0, 76.0 + (h - 76.0 - 156.0) / 2.0);
        let room = ((h - 76.0 - 156.0) / 2.0).min((w - SIDE) / 2.0 - 20.0) / 1.06;
        let radius = now.skin.number("size") * (room / 300.0).min(1.0);
        let over = (self.input.at.0 - mid.0, mid.1 - self.input.at.1);
        let near = over.0.hypot(over.1) < radius * 1.35 && self.held.is_none_or(|h| h == 1);
        // left alone, the wheel shows itself off: a slow pointer walks around it
        self.alone = if near || self.still { 0.0 } else { self.alone + self.dt };
        let walk = self.alone * 0.55;
        let (mx, my) = match near {
            true => (over.0 / radius, over.1 / radius),
            false if self.alone > 1.2 => (walk.sin() * 0.72, walk.cos() * 0.72),
            false => (0.0, 0.0),
        };
        if near && over.0.hypot(over.1) < radius * 1.05 {
            let (_, _, click) = self.touch(1, area(mid.0 - radius, mid.1 - radius, radius * 2.0, radius * 2.0));
            if click && self.wheel.phase == Phase::Open && self.wheel.picked.is_some() {
                self.wheel.begin(Phase::Working);
                self.demo = 0.0;
            }
        }
        self.time += self.dt * now.skin.number("speed");
        match self.wheel.phase {
            Phase::Working => {
                self.demo += self.dt / 1.4;
                self.wheel.goal = self.demo.min(1.0);
                if self.demo > 1.12 {
                    self.wheel.begin(Phase::Done);
                }
            }
            Phase::Done if self.wheel.age() > 1.0 => {
                let (open, still) = (self.wheel.open, self.wheel.still);
                self.wheel = Wheel::new(self.labels[self.kind].len(), now.skin.shape.twist);
                (self.wheel.open, self.wheel.still) = (open, still);
            }
            _ => {}
        }
        self.wheel.step(self.dt, mx, my);
        let pick = self.wheel.picked.and_then(|i| self.labels[self.kind].get(i)).map(|l| says(self.kind, l));
        let centre = match self.wheel.phase {
            Phase::Working => ("IMG_2041".to_string(), format!("{:.0}%", self.wheel.progress.x.clamp(0.0, 1.0) * 100.0)),
            Phase::Done => ("Done".to_string(), "example".to_string()),
            _ => ("IMG_2041".to_string(), pick.unwrap_or_else(|| crate::jobs::KINDS[self.kind].to_string())),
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
        let far = (w.hypot(h) / radius) * 1.05 + 0.5;
        let picture = self.picture.clone();
        let labels = self.labels[self.kind].clone();
        // the row of skins
        let count = self.shelf.len() as f32;
        let gap = 20.0;
        let row_w = count * THUMB + (count - 1.0) * gap;
        let row = area(SIDE - 10.0, h - 150.0, w - SIDE, 140.0);
        let most = (row_w - row.w + 40.0).max(0.0);
        if row.has(self.input.at) && self.input.turn != 0.0 {
            self.row_to -= self.input.turn * 160.0;
            self.input.turn = 0.0;
        }
        self.row_to = self.row_to.clamp(0.0, most);
        glide(&mut self.row_scroll, self.row_to, self.dt, self.still);
        let row_x = if most > 0.0 { row.x + 20.0 - self.row_scroll.x } else { mid.0 - row_w / 2.0 };
        let thumb = |i: usize| area(row_x + i as f32 * (THUMB + gap), h - 136.0, THUMB, THUMB);
        let mut minis = std::mem::take(&mut self.minis);
        for (i, m) in minis.iter_mut().enumerate() {
            let a = thumb(i);
            let (hover, _, click) = self.touch(200 + i as u32, area(a.x - gap / 2.0, a.y - 6.0, a.w + gap, a.h + 34.0));
            if click {
                self.todo.push(Todo::Show(i));
            }
            m.still = self.still;
            let r = THUMB * 0.39;
            let q = ((self.input.at.0 - a.x - THUMB / 2.0) / r, (a.y + THUMB / 2.0 - self.input.at.1) / r);
            if hover { m.step(self.dt, q.0, q.1) } else { m.step(self.dt, 6.0, 6.0) }
        }

        let c = self.surface.canvas(gpu)?;
        gpu.clear(c, [paper[0], paper[1], paper[2], 1.0]);
        let look = |d: &Dressed, behind: Behind, only: Option<RECT>| {
            draw(gpu, text, c, &Look {
                dress: d,
                wheel: &self.wheel,
                labels: &labels,
                ring: &[],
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
            if self.desktop {
                let f = Frame::new(&d.skin, &self.wheel, at, c.size, radius * s, self.time + 14.0, Behind::Ground { reveal });
                gpu.draw(c, &d.ps, &f, None, Some(RECT { right: split, ..whole }));
                look(d, Behind::Picture { reveal }, Some(RECT { left: split, ..whole }))?;
            } else {
                look(d, Behind::Ground { reveal }, None)?;
            }
        }
        let kinds_w: f32 = 6.0 + crate::jobs::KINDS.iter().map(|k| wide(text, k, s) + 28.0).sum::<f32>();
        let views_w = 62.0 + wide(text, "Page", s) + wide(text, "Desktop", s);
        if self.desktop {
            // controls on top of the wallpaper get a plate, so they can be read on any picture
            let target = c.bitmap.clone();
            unsafe {
                gpu.d2d.SetTarget(&target);
                gpu.d2d.BeginDraw();
                let p = Pen { d: &gpu.d2d, text, s };
                let x = (row_x - 18.0).max(row.x + 4.0);
                p.fill(area(x, h - 152.0, (row_w + 36.0).min(w - x - 14.0), 140.0), 26.0, paper, 0.84);
                p.fill(area(SIDE + 5.0, 27.0, kinds_w + 10.0, 46.0), 23.0, paper, 0.84);
                p.fill(area(w - 37.0 - views_w, 27.0, views_w + 10.0, 46.0), 23.0, paper, 0.84);
                let end = gpu.d2d.EndDraw(None, None);
                gpu.d2d.SetTarget(None);
                end?;
            }
        }
        for (i, (item, m)) in self.shelf.iter().zip(&minis).enumerate() {
            let a = thumb(i);
            if let Some(d) = item.ready.as_ref().map(|d| if i == self.at { &now } else { d }) {
                let half = THUMB / 2.0 * s;
                let f = Frame::new(&d.skin, m, ((a.x + THUMB / 2.0) * s, (a.y + THUMB / 2.0) * s), c.size, half * 0.78, self.time + 5.0, Behind::Thumb { half });
                gpu.draw(c, &d.ps, &f, None, Some(RECT { left: split - (10.0 * s) as i32, ..whole }));
            }
        }
        self.minis = minis;

        // ----- everything written -----
        let target = c.bitmap.clone();
        unsafe {
            gpu.d2d.SetTarget(&target);
            gpu.d2d.BeginDraw();
        }
        let p = Pen { d: &gpu.d2d, text, s };
        let ring = thumb(self.at);
        let rx = self.flow(20, ring.x + if most > 0.0 { self.row_scroll.x } else { 0.0 }, 300.0, 27.0) - if most > 0.0 { self.row_scroll.x } else { 0.0 };
        p.ring(area(rx - 5.0, ring.y - 5.0, THUMB + 10.0, THUMB + 10.0), 25.0, 2.5, ink, 1.0);
        for i in 0..self.shelf.len() {
            let a = thumb(i);
            if self.shelf[i].ready.is_none() {
                p.fill(a, 20.0, ink, 0.10);
                let word = if self.shelf[i].broken.is_some() { "Broken" } else { "Loading" };
                p.mid(word, 12.5, 500.0, a.x + THUMB / 2.0, a.y + THUMB / 2.0, ink, 0.86);
            }
            let name = self.shelf[i].skin.name.clone();
            let l = text.line(&name, FALLBACK, 12.5 * s, 500.0, (THUMB + gap - 4.0) * s, false)?;
            l.middle(&gpu.d2d, (a.x + THUMB / 2.0) * s, (a.y + THUMB + 20.0) * s, 1.0, ink, if i == self.at { 1.0 } else { 0.84 });
        }
        if let (_, Some(i)) = self.segments(&p, 40, SIDE + 10.0, 32.0, 36.0, &crate::jobs::KINDS, self.kind, ink, paper, None) {
            self.todo.push(Todo::Wheel(i));
        }
        if let (_, Some(i)) = self.segments(&p, 60, w - 32.0 - views_w, 32.0, 36.0, &["Page", "Desktop"], self.desktop as usize, ink, paper, None) {
            self.todo.push(Todo::Desktop(i == 1));
        }
        if let (_, Some(i)) = self.segments(&p, 80, X, 32.0, 36.0, &["Skins", "Settings"], self.tab, ink, paper, None) {
            self.todo.push(Todo::Tab(i));
        }
        if self.tab == 0 {
            self.skin_page(&p, h, settings, worn, &now, ink, paper);
        } else {
            self.settings_page(&p, h, settings, &now, ink, paper);
        }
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
        let skin = item.skin.clone();
        let mut y = 92.0;
        y += p.say(&skin.name, &now.skin.page.font, 36.0, 600.0, X - 2.0, y, COL, true, ink, 1.0).1 + 8.0;
        let about = if item.built_in { skin.about.clone() } else { format!("{} Made by {}.", skin.about, skin.author) };
        y += self.body(p, about.trim(), X, y, COL, ink) + 14.0;

        // ----- buttons at the bottom -----
        let is_worn = worn.skin.id == skin.id;
        let main = area(X, h - 84.0, COL, 48.0);
        let solid = self.flow(30, if is_worn { 0.0 } else { 1.0 }, 200.0, 26.0).clamp(0.0, 1.0);
        if self.button(p, 100, main, if is_worn { "In use" } else { "Use this skin" }, solid, ink, paper) && !is_worn {
            self.todo.push(Todo::Wear);
        }
        let names = ["Copy AI prompt", "Paste skin", "Copy skin"];
        let widths: Vec<f32> = names.iter().map(|n| p.wide(n, 13.5, 600.0)).collect();
        let pad = (COL - 16.0 - widths.iter().sum::<f32>()) / 3.0;
        let mut bx = X;
        for (i, n) in names.iter().enumerate() {
            let a = area(bx, h - 134.0, widths[i] + pad, 38.0);
            if self.button(p, 101 + i as u32, a, n, 0.0, ink, paper) {
                self.todo.push([Todo::Prompt, Todo::Paste, Todo::Share].into_iter().nth(i).expect("three buttons"));
            }
            bx += widths[i] + pad + 8.0;
        }
        let mut floor = h - 146.0;
        if self.note.as_ref().is_some_and(|n| n.fix.is_none() && n.born.elapsed().as_secs() > 12) {
            self.note = None;
        }
        let shown = self.note.as_ref().map(|n| (n.text.clone(), n.fix.clone()));
        let tall = shown.as_ref().map_or(0.0, |(t, fix)| {
            let l = p.text.line(t, FALLBACK, 13.5 * p.s, 400.0, (COL - 32.0) * p.s, true).map_or(0.0, |l| l.h / p.s);
            l.min(150.0) + 28.0 + if fix.is_some() { 46.0 } else { 0.0 }
        });
        let grown = self.flow(31, tall, 240.0, 28.0).max(0.0);
        if let Some((t, fix)) = shown.filter(|_| grown > 20.0) {
            let a = area(X, floor - grown, COL, grown);
            p.fill(a, 16.0, ink, 0.12);
            p.veil(area(X, a.y, COL, a.h), 0.0, 0.0);
            p.say(&t, FALLBACK, 13.5, 400.0, X + 16.0, a.y + 13.0, COL - 32.0, true, ink, 1.0);
            p.lift();
            if let Some(f) = fix.filter(|_| grown > tall - 6.0) {
                let b = area(X + 12.0, a.y + grown - 48.0, 146.0, 36.0);
                if self.button(p, 110, b, "Copy fix prompt", 1.0, ink, paper) {
                    self.todo.push(Todo::Fix(f));
                }
            }
        }
        floor -= grown + if grown > 1.0 { 10.0 } else { 0.0 };

        // ----- the skin's own settings -----
        let view = area(X - 14.0, y, COL + 28.0, (floor - y).max(40.0));
        if view.has(self.input.at) && self.input.turn != 0.0 && !self.over_fonts(view) {
            self.scroll_to -= self.input.turn * 90.0;
            self.input.turn = 0.0;
        }
        self.scroll_to = self.scroll_to.clamp(0.0, (self.tall - view.h).max(0.0));
        glide(&mut self.scroll, self.scroll_to, self.dt, self.still);
        let off = self.scroll.x;
        self.clip = Some(view);
        p.veil(view, off.clamp(0.0, 18.0), (self.tall - view.h - off).clamp(0.0, 26.0));
        let mut cy = y + 6.0 - off;
        for (n, v) in skin.vars.iter().enumerate() {
            let tall = self.setting(p, n as u32, v, cy, ink, paper);
            if self.follow > 0.0 && self.open.as_deref() == Some(&v.name) {
                self.follow -= self.dt;
                let (first, last) = (cy + off - y - 6.0, cy + off - y + tall);
                self.scroll_to = self.scroll_to.max(last - view.h + 12.0).min(first);
            }
            cy += tall;
        }
        if settings.changes.contains_key(&skin.id) || !skin.changes().is_empty() {
            let a = area(X, cy + 8.0, p.wide("Reset changes", 13.5, 600.0) + 32.0, 36.0);
            if self.button(p, 120, a, "Reset changes", 0.0, ink, paper) {
                self.todo.push(Todo::Reset);
            }
            cy += 50.0;
        }
        self.tall = cy + off - y + 10.0;
        p.lift();
        self.clip = None;
    }

    /// Is the pointer on the open font list? Then the wheel scrolls that.
    fn over_fonts(&self, view: Area) -> bool {
        let skin = &self.shelf[self.at].skin;
        let mut y = view.y + 6.0 - self.scroll.x;
        for v in &skin.vars {
            let open = self.open.as_deref() == Some(&v.name);
            match v.kind {
                Kind::Font if open => return area(X, y + 48.0, COL, 216.0).has(self.input.at),
                Kind::Number { .. } => y += 56.0,
                Kind::Choice(_) => y += 76.0,
                Kind::Color if open => y += 242.0,
                _ => y += 46.0,
            }
        }
        false
    }

    fn settings_page(&mut self, p: &Pen, h: f32, settings: &Settings, now: &Dressed, ink: Rgb, paper: Rgb) {
        let mut y = 92.0;
        y += p.say("Settings", &now.skin.page.font, 36.0, 600.0, X - 2.0, y, COL, true, ink, 1.0).1 + 16.0;
        let rows = [
            ("Right click menu", "Adds Open in Gyre when you right click a file.", self.in_menu),
            ("Start with Windows", "Gyre waits in the tray until you need it.", self.at_start),
            ("Pause", "No wheel until you turn this off.", settings.paused),
        ];
        for (i, (name, about, on)) in rows.into_iter().enumerate() {
            p.say(name, FALLBACK, 15.5, 600.0, X, y + 4.0, COL - 70.0, false, ink, 1.0);
            p.say(about, FALLBACK, 13.5, 400.0, X, y + 26.0, COL - 64.0, false, ink, 0.86);
            if self.switch(p, 300 + i as u32 * 10, area(X, y, COL, 50.0), on, ink, paper) {
                self.todo.push([Todo::Menu(!on), Todo::Start(!on), Todo::Pause(!on)].into_iter().nth(i).expect("three rows"));
            }
            y += 62.0;
        }
        y += 18.0;
        y += p.say("Open the wheel", &now.skin.page.font, 21.0, 600.0, X, y, COL, true, ink, 1.0).1 + 6.0;
        y += self.body(p, "Drag a file, keep holding the mouse button, then press a key. Drop the file on what you want.", X, y, COL, ink) + 14.0;
        for (key, what) in [("Shift", "Convert to another format"), ("Ctrl", "Tools for this kind of file"), ("Alt", "Copy, move, zip and more"), ("Scroll", "Go to the next wheel"), ("Esc", "Close it")] {
            let kw = 68.0;
            p.fill(area(X, y, kw, 30.0), 10.0, ink, 0.14);
            p.mid(key, 13.5, 600.0, X + kw / 2.0, y + 15.0, ink, 1.0);
            p.say(what, FALLBACK, 14.5, 400.0, X + kw + 14.0, y + 5.0, COL - kw - 14.0, false, ink, 0.92);
            y += 36.0;
        }
        if !self.ffmpeg && y + 90.0 < h {
            y += 14.0;
            y += self.body(p, "Video and sound tools need FFmpeg, a free program that is not on this PC yet.", X, y, COL, ink) + 10.0;
            if self.button(p, 340, area(X, y, 130.0, 38.0), "Get FFmpeg", 0.0, ink, paper) {
                self.todo.push(Todo::GetFfmpeg);
            }
        }
    }

    /// The window's own bar follows the skin.
    fn frame_colour(&mut self, paper: Rgb, ink: Rgb) {
        if self.colour_of_frame.is_some_and(|c| c.iter().zip(&paper).all(|(a, b)| (a - b).abs() < 0.004)) {
            return;
        }
        self.colour_of_frame = Some(paper);
        let rgb = |c: Rgb| u32::from_le_bytes([(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 0]);
        let dark = (paper.iter().sum::<f32>() < 1.5) as i32;
        let put = |what, v: *const u32| unsafe {
            let _ = DwmSetWindowAttribute(self.hwnd, what, v as _, 4);
        };
        put(DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const i32 as _);
        put(DWMWA_CAPTION_COLOR, &rgb(paper));
        put(DWMWA_TEXT_COLOR, &rgb(ink));
        put(DWMWA_BORDER_COLOR, &rgb(mix(paper, ink, 0.16)));
    }

    fn show(&mut self, i: usize) {
        if i == self.at || i >= self.shelf.len() {
            return;
        }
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
        self.springs.retain(|k, _| !(2000..100_000).contains(k));
    }

    fn act(&mut self, _gpu: &Gpu, settings: &mut Settings, worn: &mut Dressed) {
        for k in std::mem::take(&mut self.input.keys) {
            match VIRTUAL_KEY(k) {
                VK_LEFT if self.at > 0 => self.todo.push(Todo::Show(self.at - 1)),
                VK_RIGHT => self.todo.push(Todo::Show(self.at + 1)),
                VK_ESCAPE if self.open.is_some() => self.open = None,
                VK_ESCAPE => app::send(app::Event::StudioClosed),
                VK_RETURN if self.tab == 0 => self.todo.push(Todo::Wear),
                _ => {}
            }
        }
        let mut save = false;
        for t in std::mem::take(&mut self.todo) {
            let fail = |r: Result<()>, s: &mut Studio| {
                if let Err(e) = r {
                    s.tab = 0;
                    s.tell(e.to_string(), None);
                }
            };
            match t {
                Todo::Tab(i) => self.tab = i,
                Todo::Show(i) => self.show(i),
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
                        let _ = self.ask.send((String::new(), s, true));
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
                Todo::Wheel(k) => {
                    self.kind = k;
                    let n = self.labels[k].len();
                    if self.wheel.phase == Phase::Open {
                        self.wheel.switch(n);
                    } else {
                        let still = self.wheel.still;
                        self.wheel = Wheel::new(n, self.wheel.twist);
                        self.wheel.still = still;
                    }
                }
                Todo::Desktop(on) => self.desktop = on,
                Todo::Menu(on) => {
                    fail(shell::set_menu(on), self);
                    self.in_menu = shell::in_menu();
                }
                Todo::Start(on) => {
                    fail(shell::set_at_start(on), self);
                    self.at_start = shell::at_start();
                }
                Todo::Pause(on) => {
                    settings.paused = on;
                    save = true;
                    app::send(app::Event::Paused);
                }
                Todo::GetFfmpeg => shell::open("https://ffmpeg.org/download.html"),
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
        self.wait(gpu, settings);
        self.tab = pose.tab;
        self.desktop = pose.desktop;
        if let Some(i) = self.shelf.iter().position(|i| i.skin.id == pose.skin) {
            self.show(i);
        }
        self.open = pose.open.clone();
        self.follow = 1.0;
        if let Some(Value::Color(c)) = pose.open.as_ref().and_then(|o| self.shelf[self.at].skin.var(o)).map(|v| v.value.clone()) {
            self.hsv = to_hsv(c);
        }
        if let Some(n) = &pose.note {
            self.tell(n.clone(), pose.fix.then(String::new));
        }
        self.still = !pose.moving;
        self.wheel.still = self.still;
        self.scroll_to = pose.scroll;
        self.input.at = pose.pointer;
        self.time = 6.0;
        for i in 0..pose.frames.max(3) {
            self.dt = 1.0 / 60.0;
            self.paint(gpu, text, settings, worn)?;
            if i == 0 && !pose.press {
                self.todo.clear();
            }
            self.act(gpu, settings, worn);
        }
        let tex = self.surface.texture()?;
        Ok(gpu.read(&tex)?.0)
    }
}

pub struct Pose {
    pub skin: String,
    pub tab: usize,
    pub desktop: bool,
    pub open: Option<String>,
    pub note: Option<String>,
    pub fix: bool,
    pub pointer: (f32, f32),
    pub scroll: f32,
    pub moving: bool,
    pub press: bool,
    pub frames: usize,
}

fn mini(skin: &Skin) -> Wheel {
    let mut w = Wheel::new(6, skin.shape.twist);
    w.open = Spring::at(1.0);
    w
}

fn glide(s: &mut Spring, to: f32, dt: f32, still: bool) {
    if still {
        *s = Spring::at(to);
    } else {
        for _ in 0..4 {
            s.step(to, 230.0, 30.0, dt / 4.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_the_picker() {
        for c in [[1.0, 0.086, 0.149], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.2, 0.7, 0.4], [0.3, 0.1, 0.9], [0.9, 0.8, 0.1]] {
            let back = from_hsv(to_hsv(c));
            assert!(c.iter().zip(&back).all(|(a, b)| (a - b).abs() < 1e-4), "{c:?} became {back:?}");
        }
    }

    struct Hand {
        gpu: Gpu,
        text: Text,
        settings: Settings,
        worn: Dressed,
        s: Studio,
    }
    impl Hand {
        fn frames(&mut self, n: usize) {
            for _ in 0..n {
                self.s.frame(&self.gpu, &self.text, &mut self.settings, &mut self.worn).unwrap();
            }
        }
        fn go(&mut self, x: f32, y: f32) {
            let k = self.s.scale;
            self.s.hear(Heard::Move((x * k) as i32, (y * k) as i32));
        }
        fn click(&mut self, x: f32, y: f32) {
            self.go(x, y);
            self.s.hear(Heard::Down);
            self.frames(2);
            self.s.hear(Heard::Up);
            self.frames(2);
        }
        fn height(&self) -> f32 {
            self.s.surface.size.1 as f32 / self.s.scale
        }

        fn new() -> Hand {
            // a ready drawn shader for each skin stands in for the compiler, which is the app itself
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
            Hand { gpu, text, settings, worn, s }
        }
    }

    fn home() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("gyre-studio-{}", std::process::id()))
    }

    /// Every control opens and closes with its animation, on a fast screen where the first steps are tiny.
    #[test]
    fn controls_open_and_close_with_motion() {
        let mut h = Hand::new();
        h.s.still = false;
        for i in 0..h.s.shelf.len() {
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
        h.s.still = false;
        let run = |h: &mut Hand, n: usize| {
            for _ in 0..n {
                h.s.tick(&h.gpu, &h.text, &mut h.settings, &mut h.worn, 1.0 / 120.0).unwrap();
            }
        };
        run(&mut h, 2);
        let top = (120..400).step_by(2).map(|y| y as f32).find(|y| {
            h.go(X + 20.0, *y);
            run(&mut h, 1);
            h.s.hand
        });
        let name = h.s.shelf[0].skin.vars[0].name.clone();
        h.s.open = Some(name.clone());
        run(&mut h, 90);
        let y = top.expect("a first row") + 48.0 + 158.0 + 9.0;
        let saved = |h: &Hand| to_hsv(h.s.shelf[0].skin.color(&name))[0];
        let from = h.s.knobs.at[0].x;

        h.go(X + COL * 0.4, y);
        h.s.hear(Heard::Down);
        run(&mut h, 1);
        h.s.hear(Heard::Up);
        run(&mut h, 1);
        assert!((saved(&h) - 0.4).abs() < 0.01, "saved at once, as {}", saved(&h));
        // the pointer stands on a whole pixel, so the colour is a hair off 0.4
        let to = h.s.hsv[0];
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
        h.s.hear(Heard::Down);
        run(&mut h, 40);
        let mut behind = 0.0f32;
        for i in 0..60 {
            let at = 0.2 + 0.6 * i as f32 / 60.0;
            h.go(X + COL * at, y);
            run(&mut h, 1);
            behind = behind.max((h.s.knobs.at[0].x - at).abs() * COL);
        }
        assert!(behind < 14.0, "{behind} pixels behind the pointer");
        h.s.hear(Heard::Up);
        run(&mut h, 60);
        assert!((h.s.knobs.at[0].x - saved(&h)).abs() < 0.002);

        // Reset brings the knob home as well
        h.s.todo.push(Todo::Reset);
        run(&mut h, 1);
        run(&mut h, 80);
        assert!((h.s.knobs.at[0].x - from).abs() < 0.01);
        assert!(h.s.passing().is_none());

        // with animations off in Windows the knob is there at once
        h.s.still = true;
        h.go(X + COL * 0.7, y);
        h.s.hear(Heard::Down);
        run(&mut h, 2);
        assert!((h.s.knobs.at[0].x - 0.7).abs() < 0.01 && h.s.passing().is_none());
    }

    /// The whole studio, clicked through like a person would, without touching the real pointer.
    #[test]
    fn a_person_can_change_and_use_skins() {
        let mut h = Hand::new();
        // not what this PC is set to: Windows Server has its animations off
        h.s.still = false;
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
            h.s.hand
        });
        let y = top.expect("a first row") + above + 36.0;
        h.go(X + 100.0, y);
        h.s.hear(Heard::Down);
        h.frames(1);
        h.go(X + 900.0, y);
        h.frames(2);
        h.s.hear(Heard::Up);
        h.frames(2);
        assert_eq!(h.worn.skin.number("glow"), 2.0, "the wheel in use follows the slider at once");
        assert_eq!(Settings::load().changes["spiral-glass"]["glow"].as_float(), Some(2.0), "and it is saved");

        // pick the next skin with the keyboard, then use it with the big button
        h.s.hear(Heard::Key(VK_RIGHT.0));
        h.frames(2);
        assert_eq!(h.s.at, 1);
        assert_eq!(h.worn.skin.id, skins[0].id, "looking is not using");
        h.click(X + COL / 2.0, bottom - 60.0);
        assert_eq!(h.worn.skin.id, skins[1].id);
        assert_eq!(Settings::load().skin, skins[1].id);

        // the settings tab and the pause switch
        h.click(X + 100.0, 50.0);
        assert_eq!(h.s.tab, 1);
        std::fs::remove_dir_all(home()).unwrap();
    }

    fn gpu_code() -> Vec<u8> {
        crate::gpu::compile("float4 main(float4 p : SV_Position) : SV_Target { return float4(0.2, 0.0, 0.0, 1.0); }", "main", "ps_5_0").unwrap()
    }
}
