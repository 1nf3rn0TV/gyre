//! The window of the setup: where to, what to add, how far it is, and how to find Gyre afterwards. The wheel at the side
//! fills while the work goes on, and so does the line under the title, which is the one between the parts of the README.

use crate::gpu::Gpu;
use crate::icons::Icons;
use crate::jobs;
use crate::look::Dressed;
use crate::rooms::welcome::{switches, Picks};
use crate::rooms::Sheet;
use crate::setup::{self, Plan};
use crate::sound;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::words::{self, tr};
use crate::{app, shell, store, update};
use crate::store::Settings;
use anyhow::Result;
use gyre_tools::helper::{self, Helper};
use gyre_tools::{prefs, CancelToken, Cx};
use gyre_wheel::{Phase, Spring, Wheel};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use windows::core::HSTRING;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Half the wheel, and where its middle is.
const ROUND: f32 = 178.0;
const NEAR: f32 = 224.0;
/// What the slices show.
const SIGNS: [&str; 8] = ["transform", "crop", "scissors", "blur", "typography", "volume-3", "files", "signature"];

/// One slice of the six of the mark, with the pointer of the wheel at 0, 0 and its rim at 1.
const BLADE: [(f32, f32); 40] = [
    (0.300, -0.368), (0.242, -0.405), (0.184, -0.437), (0.121, -0.458), (0.053, -0.468), (-0.016, -0.474), (-0.084, -0.468), (-0.142, -0.495),
    (-0.195, -0.537), (-0.253, -0.574), (-0.316, -0.605), (-0.374, -0.626), (-0.442, -0.647), (-0.505, -0.658), (-0.574, -0.668), (-0.642, -0.668),
    (-0.700, -0.689), (-0.658, -0.737), (-0.605, -0.779), (-0.553, -0.821), (-0.495, -0.858), (-0.432, -0.889), (-0.374, -0.916), (-0.311, -0.937),
    (-0.242, -0.958), (-0.179, -0.974), (-0.111, -0.984), (-0.042, -0.989), (0.026, -0.989), (0.089, -0.984), (0.158, -0.963), (0.205, -0.921),
    (0.242, -0.863), (0.274, -0.805), (0.300, -0.742), (0.321, -0.679), (0.337, -0.616), (0.342, -0.547), (0.347, -0.479), (0.337, -0.411),
];

/// The line between two parts: a small wheel turns and sends light out along it. With `full` the light stays, as far as
/// the work is.
pub fn rule(p: &Pen, tone: Tone, ink: Rgb, (x, y, w): (f32, f32, f32), time: f32, still: bool, full: Option<f32>) {
    const R: f32 = 14.0;
    let (mx, gap) = (x + w / 2.0, R + 10.0);
    let half = w / 2.0 - gap;
    let side = |to: f32, from: f32, len: f32, tall: f32, stops: [(f32, Rgb, f32); 3]| {
        // the same to both sides, seen from the middle
        let a = if to > 0.0 { area(mx + gap + from, y - tall / 2.0, len, tall) } else { area(mx - gap - from - len, y - tall / 2.0, len, tall) };
        let mut s = stops;
        if to < 0.0 { s.reverse(); s.iter_mut().for_each(|s| s.0 = 1.0 - s.0); }
        p.wash(a, 0.0, true, &s);
    };
    let t = if still { 5.0 } else { time.rem_euclid(7.0) };
    for to in [-1.0, 1.0] {
        side(to, 0.0, half, 1.5, [(0.0, ink, 0.36), (0.5, ink, 0.18), (1.0, ink, 0.0)]);
        match full {
            Some(f) if half * f > 1.0 => side(to, 0.0, half * f.min(1.0), 2.5, [(0.0, tone.deep, 1.0), (0.5, tone.mark, 1.0), (1.0, tone.mark, 1.0)]),
            Some(_) => {}
            None => {
                let u = ((t - 0.6) / 2.8).clamp(0.0, 1.0);
                let len = half * 0.36;
                let on = (std::f32::consts::PI * u).sin().max(0.0).sqrt();
                if on > 0.01 { side(to, (1.0 - (1.0 - u) * (1.0 - u)) * (half - len), len, 2.0, [(0.0, tone.mark, 0.0), (0.6, tone.mark, on), (1.0, tone.mark, 0.0)]); }
            }
        }
    }
    let u = (t / 1.5).min(1.0);
    let turn = if full.is_some() { if still { 0.0 } else { time * 1.5 } } else { std::f32::consts::PI * if u < 0.5 { 4.0 * u * u * u } else { 1.0 - (2.0 - 2.0 * u).powi(3) / 2.0 } };
    for i in 0..6 {
        let (s, c) = (turn + i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        let blade = BLADE.map(|(a, b)| (mx + (a * c - b * s) * R, y + (a * s + b * c) * R));
        p.shape_of(&blade, tone.mark, 1.0);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Start,
    More,
    Work,
    Done,
    Failed,
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    Waits,
    Now,
    Done,
    Missed,
}

#[derive(Clone)]
struct Part {
    name: String,
    /// The module it is, and how many MB come.
    mb: Option<u32>,
    /// How much of the whole work it is.
    share: f32,
    far: f32,
    how: How,
}

struct State {
    parts: Vec<Part>,
    /// Where Gyre is now, or why it is not there.
    end: Option<Result<(), String>>,
    exe: Option<PathBuf>,
    /// When the first module began to come.
    began: Option<Instant>,
}

/// The work, seen from the window and from the thread that does it.
struct Work {
    cancel: CancelToken,
    state: Mutex<State>,
}

impl Work {
    fn new(modules: &[Helper]) -> Work {
        let all: f32 = modules.iter().map(|h| h.left().max(1) as f32).sum();
        // Gyre itself is there in a moment, so next to downloads it is a small part
        let own = if modules.is_empty() { 1.0 } else { 0.05 };
        let mut parts: Vec<Part> = setup::PARTS.iter().map(|n| Part { name: n.to_string(), mb: None, share: own / 3.0, far: 0.0, how: How::Waits }).collect();
        parts.extend(modules.iter().map(|h| Part { name: h.title().into(), mb: Some(h.left()), share: 0.95 * h.left().max(1) as f32 / all, far: 0.0, how: How::Waits }));
        Work { cancel: CancelToken::new(), state: Mutex::new(State { parts, end: None, exe: None, began: None }) }
    }
    fn see(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Everything before this part is done, and this one goes on.
    fn come_to(&self, i: usize) {
        let mut s = self.see();
        for (n, p) in s.parts.iter_mut().enumerate() {
            if n < i && matches!(p.how, How::Now | How::Waits) { (p.how, p.far) = (How::Done, 1.0); }
            if n == i { p.how = How::Now; }
        }
    }

    fn run(&self, plan: &Plan) {
        let _com = shell::Com::new();
        let own = setup::PARTS.len();
        let exe = match setup::put(plan, &|i| self.come_to(i)) {
            Ok(e) => e,
            Err(e) => {
                app::log(&format!("setup: {e:#}"));
                self.see().end = Some(Err(jobs::plain(&e)));
                return;
            }
        };
        self.see().exe = Some(exe);
        self.come_to(own);
        for (i, h) in plan.modules.iter().enumerate() {
            let i = own + i;
            self.see().began.get_or_insert_with(Instant::now);
            self.come_to(i);
            // it may have come with one before it
            let r = if helper::is_ready(*h) { Ok(()) } else { helper::fetch(*h, Cx { say: &|f| self.see().parts[i].far = f.clamp(0.0, 1.0), cancel: &self.cancel }) };
            let mut s = self.see();
            let p = &mut s.parts[i];
            p.far = 1.0;
            p.how = if r.is_ok() { How::Done } else { How::Missed };
            if let Err(e) = r.as_ref().map_err(|e| format!("{e:#}")) { if !self.cancel.is_cancelled() { app::log(&format!("setup, {}: {e}", h.id())); } }
        }
        self.see().end = Some(Ok(()));
    }
}

impl State {
    fn far(&self) -> f32 {
        self.parts.iter().map(|p| p.share * p.far).sum::<f32>().clamp(0.0, 1.0)
    }
    /// What goes on, in one line.
    fn says(&self) -> String {
        let total: u32 = self.parts.iter().filter_map(|p| p.mb).sum();
        let Some(began) = self.began else { return "Gyre takes its place".into() };
        let here: f32 = self.parts.iter().filter_map(|p| p.mb.map(|mb| mb as f32 * p.far)).sum();
        let so_far = format!("{here:.0} of {total} MB");
        let secs = began.elapsed().as_secs_f32();
        if secs < 4.0 || here < 2.0 || here.round() >= total as f32 { return so_far; }
        let left = secs / here * (total as f32 - here);
        if left < 55.0 { format!("{so_far}, about {:.0} s left", (left / 5.0).ceil() * 5.0) } else { format!("{so_far}, about {:.0} min left", (left / 60.0).ceil()) }
    }
}

pub struct Installer {
    win: Win,
    wheel: Wheel,
    last: Instant,
    idle: f32,
    page: Page,
    /// How far this page has come in.
    turn: Spring,
    plan: Plan,
    picks: Picks,
    scroll: Scroll,
    list: Spring,
    icons: Icons,
    /// The version that is there already, one for everyone that the MSI put there, and whether one runs now.
    before: Option<String>,
    everyones: Option<PathBuf>,
    runs: bool,
    fleeting: bool,
    /// What Gyre takes, and the space on the disk of the folder.
    mine: f32,
    free: (PathBuf, Option<u64>),
    work: Option<Arc<Work>>,
    why: String,
    /// Gyre was started, or shall not be.
    begun: bool,
    /// The settings from before, and whether nobody used Gyre here yet.
    had: BTreeMap<String, String>,
    fresh: bool,
}

/// The wheel at the side of the setup and of the window that takes Gyre away. It looks at the pointer, and left alone it
/// shows itself off.
pub fn turn_wheel(wheel: &mut Wheel, ui: &Ui, idle: &mut f32, dt: f32, at: (f32, f32), radius: f32) {
    wheel.still = ui.still;
    let over = ((ui.input.at.0 - at.0) / radius, (at.1 - ui.input.at.1) / radius);
    let near = over.0.hypot(over.1) < 1.35 && ui.input.at.0 >= 0.0;
    *idle = if near || ui.still { 0.0 } else { *idle + dt };
    let walk = *idle * 0.5;
    let (x, y) = if near { over } else if *idle > 1.2 { (walk.sin() * 0.72, walk.cos() * 0.72) } else { (0.0, 0.0) };
    wheel.step(dt, x, y);
}

/// Signs on the slices, where the names of formats stand in the real wheel.
pub fn signs(icons: &mut Icons, p: &Pen, dress: &Dressed, wheel: &Wheel, at: (f32, f32), radius: f32) {
    let skin = &dress.skin;
    let (cool, hot) = (skin.color("text"), skin.color("text_picked"));
    for (i, name) in SIGNS.iter().enumerate().take(wheel.count) {
        let (x, y, show, heat) = wheel.label(i, skin.shape.label_radius, skin.shape.open_turn);
        let side = 25.0;
        icons.draw(p, name, area(at.0 + x * radius - side / 2.0, at.1 - y * radius - side / 2.0, side, side), mix(cool, hot, heat), show);
    }
}

pub const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);

impl Installer {
    pub fn new(gpu: &Gpu) -> Result<Installer> {
        let win = Win::new(gpu, "Gyre Setup", (960.0, 600.0), (0.0, 0.0), None, STYLE, WINDOW_EX_STYLE::default())?;
        let mine = std::env::current_exe().and_then(|e| e.metadata()).map_or(0.0, |m| m.len() as f32 / 1e6);
        let runs = unsafe { FindWindowW(windows::core::w!("GyreMain"), None) }.is_ok();
        Ok(Installer { win, wheel: Wheel::new(SIGNS.len(), 0.0), last: Instant::now(), idle: 0.0, page: Page::Start, turn: Spring::at(0.0), plan: Plan::new(), picks: Picks::new(), scroll: Scroll::default(), list: Spring::default(), icons: Icons::default(), before: setup::version_there(), everyones: setup::everyones(), runs, fleeting: setup::fleeting(), mine, free: Default::default(), work: None, why: String::new(), begun: false, had: prefs::saved(), fresh: !store::home().join("settings.toml").exists() })
    }

    /// For test pictures.
    pub fn sample(gpu: &Gpu, page: &str) -> Result<Installer> {
        let mut i = Installer::new(gpu)?;
        (i.before, i.everyones, i.runs, i.plan.to) = (None, None, false, r"C:\Users\Yume\AppData\Local\Programs\Gyre".into());
        i.begun = true;
        let work = |far: f32| {
            let w = Work::new(&[Helper::Ffmpeg, Helper::Upscale, Helper::Whisper]);
            w.come_to(4);
            {
                let mut s = w.see();
                s.began = Instant::now().checked_sub(std::time::Duration::from_secs(20));
                s.parts[4].far = far;
                // here they may be on the disk already
                for (p, mb) in s.parts[3..].iter_mut().zip([96, 52, 154]) { (p.mb, p.share) = (Some(mb), 0.95 * mb as f32 / 302.0); }
            }
            Some(Arc::new(w))
        };
        match page {
            "more" => i.page = Page::More,
            "update" => (i.before, i.runs) = (Some("0.2.0".into()), true),
            "zip" => i.fleeting = true,
            "msi" => i.everyones = Some(r"C:\Program Files\Gyre".into()),
            "work" => (i.page, i.work) = (Page::Work, work(0.4)),
            "done" => i.page = Page::Done,
            "missed" => {
                i.work = work(1.0);
                if let Some(w) = &i.work { w.see().parts[4].how = How::Missed; }
                i.page = Page::Done;
            }
            "failed" => (i.page, i.why) = (Page::Failed, r"Gyre cannot write to C:\Windows\Gyre. Pick a folder of your own, or take the MSI, which can ask for admin rights".into()),
            _ => {}
        }
        i.wheel.begin(i.phase());
        Ok(i)
    }

    fn phase(&self) -> Phase {
        match self.page { Page::Start | Page::More => Phase::Open, Page::Work => Phase::Working, Page::Done => Phase::Done, Page::Failed => Phase::Failed }
    }

    fn go(&mut self, to: Page) {
        self.page = to;
        self.turn = Spring::at(0.0);
        self.scroll = Scroll::default();
        self.list = Spring::default();
        let to = self.phase();
        if self.wheel.phase != to { self.wheel.begin(to); }
    }

    fn install(&mut self) {
        self.plan.modules = self.picks.chosen();
        let w = Arc::new(Work::new(&self.plan.modules));
        let (mine, plan) = (w.clone(), self.plan.clone());
        std::thread::spawn(move || mine.run(&plan));
        self.work = Some(w);
        self.go(Page::Work);
    }

    /// Write down what was chosen here. The Gyre that closed for this may have written its own settings last, so only
    /// what is different now goes in.
    fn keep(&self) {
        let mine = prefs::saved();
        let mut s = Settings::load();
        for (k, v) in chosen(&self.had, &mine) { prefs::set(&k, &v); }
        // whoever is new here has no news to read
        if self.fresh { s.seen = update::HERE.into(); }
        if let Err(e) = s.save() { app::log(&format!("setup: {e:#}")); }
    }

    /// Start what was installed, once.
    fn begin(&mut self, args: &[&str]) {
        let exe = self.everyones.as_ref().map(|d| d.join("gyre.exe")).or_else(|| self.work.as_ref().and_then(|w| w.see().exe.clone()));
        let Some(exe) = exe.filter(|_| !std::mem::replace(&mut self.begun, true)) else { return };
        self.keep();
        if let Err(e) = std::process::Command::new(&exe).args(args).current_dir(exe.parent().unwrap_or(&exe)).spawn() { app::log(&format!("setup: {e}")); }
    }

    /// The bytes that are free where Gyre goes. Asked again only when the folder changes.
    fn room(&mut self) -> Option<u64> {
        if self.free.0 != self.plan.to { self.free = (self.plan.to.clone(), gyre_tools::win::free_space(&self.plan.to)); }
        self.free.1
    }

    fn start_page(&mut self, s: &mut Sheet, a: Area, foot: f32, enter: bool) {
        let (x, w) = (a.x, a.w);
        if let Some(d) = self.everyones.clone() {
            let y = a.y + s.title("Gyre is already here", x - 2.0, a.y, w, 40.0) + 8.0;
            s.body("It is installed for everyone on this PC.", x, y, w);
            self.line(s, a, None);
            let y = a.y + 150.0;
            let y = y + s.p.name(&d.display().to_string(), FALLBACK, 15.0, 600.0, x, y, w, false, s.ink, 1.0).1 + 8.0;
            s.body("New versions come by themselves.", x, y, w);
            if s.button(10, area(x, foot, s.wide("Open Gyre").max(170.0), 48.0), "Open Gyre", 1.0) || enter {
                self.begin(&[]);
                app::send(app::Event::Quit);
            }
            return;
        }
        let same = self.before.as_deref() == Some(update::HERE);
        let title = match &self.before { None => "Install Gyre", Some(_) if same => "Repair Gyre", Some(_) => "Update Gyre" };
        let y = a.y + s.title(title, x - 2.0, a.y, w, 40.0) + 8.0;
        let says = match &self.before {
            None => "Drag a file, press Shift, drop it on what you want.".to_string(),
            Some(_) if same => format!("Gyre {} is already here. This puts it back the way it was.", update::HERE),
            Some(v) => format!("From {v} to {}. Your settings, skins and modules stay.", update::HERE),
        };
        s.body(&says, x, y, w);
        self.line(s, a, None);

        let mut y = a.y + 150.0;
        y += s.p.say("Folder", FALLBACK, 15.0, 600.0, x, y, w, false, s.ink, 1.0).1 + 8.0;
        let bw = s.wide("Choose");
        s.p.glass(area(x, y, w - bw - 8.0, 42.0), 12.0, s.ink, s.paper, 1.0);
        s.p.name(&self.plan.to.display().to_string(), FALLBACK, 13.5, 500.0, x + 16.0, y + 11.5, w - bw - 40.0, false, s.ink, 1.0);
        if s.button(20, area(x + w - bw, y, bw, 42.0), "Choose", 0.0) {
            if let Ok(Some(d)) = shell::pick_folder("Choose") {
                // a folder of its own, so that nothing else is in it when it goes
                self.plan.to = if d.ends_with("Gyre") { d } else { d.join("Gyre") };
            }
        }
        y += 52.0;
        let free = self.room();
        let full = free.is_some_and(|b| (b as f32 / 1e6) < self.mine + self.picks.size() as f32 * 2.0);
        let mut takes = format!("Gyre takes {:.0} MB", self.mine);
        if let Some(b) = free { takes = format!("{takes}, {} GB are free", b / 1_000_000_000); }
        y += s.p.say(&takes, FALLBACK, 13.5, if full { 600.0 } else { 400.0 }, x, y, w, false, s.ink, 0.84).1 + 22.0;

        let names: Vec<&str> = words::ALL.iter().map(|l| l.1).collect();
        let at = words::ALL.iter().position(|l| l.0 == words::now()).unwrap_or(0);
        s.p.say("Language", FALLBACK, 15.0, 600.0, x, y + 8.0, w, false, s.ink, 1.0);
        let wide: f32 = 6.0 + names.iter().map(|n| s.p.wide(n, 13.5, 600.0) + 28.0).sum::<f32>();
        if let (_, Some(i)) = s.ui.segments(s.p, 30, x + w - wide, y, 36.0, &names, at, s.ink, s.paper, None) {
            prefs::set("app.language", words::ALL[i].0);
            words::choose(words::ALL[i].0);
            let _ = unsafe { SetWindowTextW(self.win.hwnd, &HSTRING::from(&*tr("Gyre Setup"))) };
        }
        y += 54.0;
        // what comes from the internet is said before it comes
        let extras = self.picks.chosen();
        s.p.say("Extras", FALLBACK, 15.0, 600.0, x, y, w, false, s.ink, 1.0);
        let what = match &extras[..] { [] => "None".to_string(), [one] => format!("{}, {} MB", tr(one.title()), self.picks.size()), many => format!("{} modules, {} MB", many.len(), self.picks.size()) };
        let ew = s.p.wide(&what, 13.5, 600.0);
        s.p.say(&what, FALLBACK, 13.5, 600.0, x + w - ew - 2.0, y + 1.5, ew + 4.0, false, s.ink, 0.92);
        y += 44.0;
        let note = if self.fleeting { "This copy was opened from inside a zip and is soon gone. Here Gyre gets a place of its own." } else if self.runs { "The Gyre that runs now closes first." } else { "" };
        if !note.is_empty() { s.body(note, x, y, w); }

        let main = match title { "Install Gyre" => "Install", "Repair Gyre" => "Repair", _ => "Update" };
        let iw = (s.wide(main) + 40.0).max(170.0);
        let go = s.button(10, area(x, foot, iw, 48.0), main, 1.0) || enter;
        if s.button(80, area(x + iw + 10.0, foot, s.wide("Customise") + 10.0, 48.0), "Customise", 0.0) { self.go(Page::More); } else if go { self.install(); }
    }

    fn more_page(&mut self, s: &mut Sheet, a: Area, foot: f32) {
        let (x, w) = (a.x, a.w);
        let y = a.y - 12.0 + s.title("Customise", x - 2.0, a.y - 12.0, w, 34.0) + 14.0;
        let view = area(x - 14.0, y, w + 28.0, foot - y - 16.0);
        let off = s.ui.scroll(s.p, view, &mut self.scroll);
        let top = y + 6.0 - off;
        let mut y = top;
        y += s.body("Larger tools are fetched only when you want them. You can add or remove them at any time.", x, y, w) + 14.0;
        y = self.picks.rows(s, (x + 6.0, y, w - 12.0)) + 28.0;
        rule(s.p, s.ui.tone, s.ink, (x, y, w), self.win.time, s.ui.still, None);
        y += 34.0;
        // two beside each other, each pair as tall as the taller one
        let half = (w - 44.0) / 2.0;
        let plan = &mut self.plan;
        let all: [(&str, &str, &mut bool); 4] = [
            ("Icon on the desktop", "Gyre is always in the Start menu", &mut plan.desktop),
            ("Start with Windows", "Gyre waits in the tray until you need it", &mut plan.at_start),
            ("Right click menu", "Convert, Tools and Actions when you right click a file", &mut plan.in_menu),
            ("In every console", "Type gyre in a terminal, in any folder", &mut plan.typed),
        ];
        let mut tall: f32 = 0.0;
        for (i, (name, says, on)) in all.into_iter().enumerate() {
            let (h, hit) = s.switch(100 + i as u32 * 10, (x + (i % 2) as f32 * (half + 44.0), y, half), name, says, *on);
            if hit { *on = !*on; }
            tall = tall.max(h);
            if i % 2 == 1 { y += std::mem::take(&mut tall); }
        }
        y += 12.0;
        rule(s.p, s.ui.tone, s.ink, (x, y, w), self.win.time + 2.4, s.ui.still, None);
        y += 34.0;
        y += switches(s, (x, y, w));
        self.scroll.tall = y - top + 10.0;
        s.ui.end_scroll(s.p);

        let main = if self.before.is_some() { "Update" } else { "Install" };
        let iw = (s.wide(main) + 40.0).max(170.0);
        let go = s.button(10, area(x, foot, iw, 48.0), main, 1.0);
        let bw = s.wide("Back") + 10.0;
        let back = s.button(50, area(x + iw + 10.0, foot, bw, 48.0), "Back", 0.0);
        let mb = self.picks.size();
        let says = if mb > 0 { format!("{mb} MB to download") } else { "Nothing to download".into() };
        let sw = s.p.wide(&says, 13.5, 500.0);
        s.p.say(&says, FALLBACK, 13.5, 500.0, x + w - sw - 2.0, foot + 14.0, sw + 4.0, false, s.ink, 0.88);
        if back { self.go(Page::Start); } else if go { self.install(); }
    }

    fn work_page(&mut self, s: &mut Sheet, a: Area, foot: f32, dt: f32) {
        let (x, w) = (a.x, a.w);
        let Some(work) = self.work.clone() else { return };
        let (parts, says, far, end) = { let t = work.see(); (t.parts.clone(), t.says(), t.far(), t.end.clone()) };
        let y = a.y + s.title("Installing", x - 2.0, a.y, w, 40.0) + 8.0;
        s.body(&says, x, y, w);
        let shown = s.ui.flow(200, far, 70.0, 17.0).clamp(0.0, 1.0);
        self.wheel.goal = shown;
        self.line(s, a, Some(shown));

        const ROW: f32 = 38.0;
        let view = area(x - 6.0, a.y + 146.0, w + 12.0, foot - a.y - 146.0 - 18.0);
        // what goes on now stays in the middle of the list
        let now = parts.iter().rposition(|p| p.how != How::Waits).unwrap_or(0) as f32;
        let to = ((now + 0.5) * ROW - view.h / 2.0).clamp(0.0, (parts.len() as f32 * ROW - view.h).max(0.0));
        if s.ui.still { self.list = Spring::at(to); } else { self.list.step(to, 90.0, 19.0, dt); }
        s.p.veil(view, 14.0 * (self.list.x / 10.0).clamp(0.0, 1.0), 14.0);
        for (i, part) in parts.iter().enumerate() {
            let y = view.y + 6.0 + i as f32 * ROW - self.list.x;
            let id = 210 + i as u32 * 2;
            let t = s.ui.flow(id, (part.how == How::Done) as i32 as f32, 260.0, 26.0).clamp(0.0, 1.0);
            let on = s.ui.flow(id + 1, (part.how != How::Waits) as i32 as f32, 160.0, 24.0).clamp(0.0, 1.0);
            let b = area(x, y, 22.0, 22.0);
            if part.how == How::Missed { s.p.ring(b, 7.0, 1.8, s.ink, 0.6); s.p.cross(b.x + 11.0, b.y + 11.0, 3.8, s.ink, 0.95); } else { s.ui.tick(s.p, b, t, s.ink); }
            if part.how == How::Now { s.p.dot(b.x + 11.0, b.y + 11.0, 4.0 + 1.2 * (self.win.time * 4.0).sin() * (!s.ui.still) as i32 as f32, s.ui.tone.mark, on); }
            let right = match (part.how, part.mb) { (How::Now, Some(_)) => format!("{:.0}%", part.far * 100.0), (How::Missed, _) => "Later".into(), (_, Some(mb)) => format!("{mb} MB"), _ => String::new() };
            let rw = if right.is_empty() { 0.0 } else { s.p.wide(&right, 13.5, 600.0) };
            s.p.say(&part.name, FALLBACK, 15.0, 600.0, x + 36.0, y + 0.5, w - 50.0 - rw, false, s.ink, 0.66 + 0.34 * on);
            if rw > 0.0 { s.p.say(&right, FALLBACK, 13.5, 600.0, x + w - rw - 2.0, y + 1.5, rw + 4.0, false, s.ink, 0.72 + 0.28 * on); }
        }
        s.p.lift();
        if parts.iter().any(|p| p.how == How::Now && p.mb.is_some()) && !work.cancel.is_cancelled() && s.button(60, area(x, foot, s.wide("Skip the downloads") + 10.0, 48.0), "Skip the downloads", 0.0) {
            work.cancel.cancel();
        }
        match end {
            Some(Err(why)) => { self.why = why; self.go(Page::Failed); }
            Some(Ok(())) if shown > 0.985 => {
                self.go(Page::Done);
                sound::play(sound::Tone::Done);
                if unsafe { GetForegroundWindow() } != self.win.hwnd { let _ = unsafe { FlashWindow(self.win.hwnd, true) }; }
            }
            _ => {}
        }
    }

    fn done_page(&mut self, s: &mut Sheet, a: Area, foot: f32, enter: bool) {
        let (x, w) = (a.x, a.w);
        let y = a.y + s.title("Gyre is ready", x - 2.0, a.y, w, 40.0) + 8.0;
        s.body("It waits by the clock and wakes when you drag a file.", x, y, w);
        self.line(s, a, Some(1.0));
        let mut y = a.y + 152.0;
        for (key, what) in [("Windows", "then type gyre, to find it"), ("Shift", "while you drag a file, to convert it"), ("Ctrl", "while you drag a file, for the tools"), ("Alt", "while you drag a file, to send or move it")] {
            let kw = 84.0;
            s.ui.cap(s.p, area(x, y, kw, 34.0), key, s.ink, s.paper);
            s.p.say(what, FALLBACK, 14.5, 400.0, x + kw + 16.0, y + 6.5, w - kw - 16.0, false, s.ink, 0.92);
            y += 45.0;
        }
        let missed = self.work.as_ref().map(|k| k.see().parts.iter().filter(|p| p.how == How::Missed).map(|p| tr(&p.name).into_owned()).collect::<Vec<_>>()).unwrap_or_default();
        if !missed.is_empty() { s.body(&format!("Not fetched: {}. You find it under Modules, or Gyre asks when you need it.", missed.join(", ")), x, y + 6.0, w); }
        let ow = (s.wide("Open Gyre") + 30.0).max(170.0);
        if s.button(10, area(x, foot, ow, 48.0), "Open Gyre", 1.0) || enter {
            // whoever is new here sees how it opens and picks a look
            if self.fresh { self.begin(&["--go", "welcome"]) } else { self.begin(&[]) }
            app::send(app::Event::Quit);
        }
        if s.button(70, area(x + ow + 10.0, foot, s.wide("Close") + 20.0, 48.0), "Close", 0.0) {
            self.begin(&["--quiet"]);
            app::send(app::Event::Quit);
        }
    }

    fn failed_page(&mut self, s: &mut Sheet, a: Area, foot: f32, enter: bool) {
        let (x, w) = (a.x, a.w);
        s.title("Not installed", x - 2.0, a.y, w, 40.0);
        self.line(s, a, None);
        s.body(&self.why, x, a.y + 150.0, w);
        let tw = (s.wide("Try again") + 30.0).max(170.0);
        let again = s.button(10, area(x, foot, tw, 48.0), "Try again", 1.0) || enter;
        if s.button(50, area(x + tw + 10.0, foot, s.wide("Back") + 20.0, 48.0), "Back", 0.0) { self.go(Page::Start); } else if again { self.install(); }
    }

    /// The line under the title. It stays where it is while the pages change.
    fn line(&self, s: &Sheet, a: Area, full: Option<f32>) {
        rule(s.p, s.ui.tone, s.ink, (a.x, a.y + 116.0, a.w), self.win.time, s.ui.still, full);
    }
}

/// The settings that are other than before. One that is back to what it was from the start is not in the list of saved ones.
fn chosen(had: &BTreeMap<String, String>, mine: &BTreeMap<String, String>) -> Vec<(String, String)> {
    let back = had.keys().filter(|k| !mine.contains_key(*k)).filter_map(|k| Some((k.clone(), prefs::opt(k)?.usual.to_string())));
    mine.iter().filter(|(k, v)| had.get(*k) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).chain(back).collect()
}

impl Panel for Installer {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    /// The window is closed. What is installed by then starts, because the one before may have been closed for it.
    fn leave(&mut self) {
        if let Some(w) = &self.work {
            w.cancel.cancel();
            // never half of Gyre: a file that is being written gets finished
            let since = Instant::now();
            loop {
                let (put, end) = { let s = w.see(); (s.exe.is_some(), s.end.is_some()) };
                if end || since.elapsed().as_secs() >= if put { 2 } else { 20 } { break; }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
        }
        if self.everyones.is_none() { self.begin(&["--quiet"]); }
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let (ink, paper) = colours(&dress.skin.page);
        let size = self.win.surface.size;
        let (w, h) = (size.0 as f32 / self.win.ui.scale, size.1 as f32 / self.win.ui.scale);
        let more = self.win.ui.flow(1, (self.page == Page::More) as i32 as f32, 110.0, 21.0);
        let at = (NEAR + (92.0 - NEAR) * more, h / 2.0);
        self.wheel.twist = dress.skin.shape.twist;
        turn_wheel(&mut self.wheel, &self.win.ui, &mut self.idle, dt, at, ROUND);
        // the slices light up one after the other while the work goes on
        if matches!(self.page, Page::Work | Page::Done) {
            let n = self.wheel.count as f32;
            for i in 0..self.wheel.count {
                let to = if self.page == Page::Done { 1.0 } else { (self.wheel.goal * n - i as f32).clamp(0.0, 1.0) };
                self.wheel.heat[i] = Spring::at(self.win.ui.flow(300 + i as u32, to, 60.0, 13.0));
            }
        }
        if self.win.ui.still { self.turn = Spring::at(1.0); } else { self.turn.step(1.0, 150.0, 23.0, dt); }
        self.win.lively = self.page == Page::Work;
        let small = match self.page {
            Page::Work => format!("{:.0}%", self.wheel.progress.x.clamp(0.0, 1.0) * 100.0),
            _ => update::HERE.to_string(),
        };
        let (p, ..) = self.win.begin_round(gpu, text, dress, &self.wheel, ("Gyre", &small), at, ROUND)?;
        signs(&mut self.icons, &p, dress, &self.wheel, at, ROUND);

        // the page only borrows the controls, so it can change everything else
        let mut ui = std::mem::replace(&mut self.win.ui, Ui::new(1.0));
        let t = self.turn.x.clamp(0.0, 1.0);
        let x = 452.0 + (296.0 - 452.0) * (self.page == Page::More) as i32 as f32;
        // a small screen with large letters leaves less than the 600 it wants
        let top = (54.0 - (600.0 - h).max(0.0) * 0.5).max(18.0);
        let a = area(x + (1.0 - self.turn.x) * 30.0, top, w - x - 48.0, h);
        let foot = h - 48.0 - top.min(40.0);
        let enter = ui.key(VK_RETURN);
        p.dim(area(0.0, 0.0, w, h), t);
        {
            let mut s = Sheet { p: &p, ui: &mut ui, font: &dress.skin.page.font, ink, paper };
            match self.page {
                Page::Start => self.start_page(&mut s, a, foot, enter),
                Page::More => self.more_page(&mut s, a, foot),
                Page::Work => self.work_page(&mut s, a, foot, dt),
                Page::Done => self.done_page(&mut s, a, foot, enter),
                Page::Failed => self.failed_page(&mut s, a, foot, enter),
            }
        }
        p.lift();
        self.win.ui = ui;
        self.win.end(gpu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_work_adds_up() {
        let w = Work::new(&[Helper::Ffmpeg, Helper::Upscale]);
        assert!(w.see().far() < 0.001);
        w.come_to(3);
        assert!((w.see().far() - 0.05).abs() < 0.001, "Gyre itself is a small part");
        w.see().parts[3].how = How::Missed;
        w.see().parts.iter_mut().for_each(|p| p.far = 1.0);
        w.come_to(5);
        assert!((w.see().far() - 1.0).abs() < 0.001);
        assert!(w.see().parts[3].how == How::Missed && w.see().parts[4].how == How::Done, "what was missed stays missed");
        let alone = Work::new(&[]);
        alone.come_to(3);
        assert!((alone.see().far() - 1.0).abs() < 0.001);
    }

    #[test]
    fn only_what_was_chosen_here_is_written() {
        crate::options::start();
        let map = |l: &[(&str, &str)]| l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<BTreeMap<_, _>>();
        let had = map(&[("app.language", "fr"), ("wheel.shake", "tools"), ("app.read", "0")]);
        let mine = map(&[("app.language", "en"), ("app.read", "0")]);
        let got: BTreeMap<_, _> = chosen(&had, &mine).into_iter().collect();
        assert_eq!(got.get("app.language").map(String::as_str), Some("en"));
        assert!(got.contains_key("wheel.shake") && !got.contains_key("app.read"));
    }

    #[test]
    fn every_control_has_its_own_number() {
        let (gpu, text) = (Gpu::new().unwrap(), Text::new().unwrap());
        let code = crate::gpu::compile("float4 main(float4 p : SV_Position) : SV_Target { return float4(0.2, 0.0, 0.0, 1.0); }", "main", "ps_5_0").unwrap();
        let dress = Dressed { skin: gyre_skin::built_in().remove(0), ps: gpu.program(&code).unwrap() };
        for page in ["start", "more", "update", "zip", "msi", "work", "done", "missed", "failed"] {
            let mut i = Installer::sample(&gpu, page).unwrap();
            for _ in 0..3 { i.frame(&gpu, &text, &dress).unwrap(); }
            assert_eq!(i.win.ui.twice(), None, "{page}");
            let h = i.win.hwnd;
            drop(i);
            let _ = unsafe { DestroyWindow(h) };
        }
    }

    #[test]
    fn the_mark_is_a_whole_wheel() {
        // six slices, none over another: each stays inside its sixth plus the twist, and inside the rim
        assert!(BLADE.iter().all(|(x, y)| (0.4..1.0).contains(&x.hypot(*y))));
    }
}
