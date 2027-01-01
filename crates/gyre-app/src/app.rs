//! The running app: one hidden window for messages, the wheel, the cards, the studio and other windows, all on one thread.

use crate::card::{self, About, Card};
use crate::compile;
use crate::drop_target as drops;
use crate::gpu::Gpu;
use crate::jobs::{self, Job, Why};
use crate::look::Dressed;
use crate::overlay::{Later, On, Overlay};
use crate::store::{self, Settings};
use crate::studio::{Room, Studio};
use crate::text::Text;
use crate::ui::{Heard, Panel};
use crate::collage::Collage;
use crate::editor::Editor;
use crate::pages::Pages;
use crate::timeline::Timeline;
use crate::facts::Facts;
use crate::float::{Float, Source};
use crate::formats::Formats;
use crate::give::{self, Give};
use crate::phone::Phone;
use crate::rename::{self, Rename};
use crate::tagger::Tagger;
use crate::news::{News, Of};
use crate::notes::{self, Note};
use crate::setup;
use crate::shelf::Shelf;
use crate::sticky::Sticky;
use crate::codes::{self, Codes};
use crate::{ask, desk, explorer, hook, keys, options, shell, update};
use anyhow::{Context, Result};
use gyre_skin::Skin;
use gyre_tools::menu::{self, Slice};
use gyre_tools::{prefs, safe};
use gyre_tools::recipe::{Recipe, Step};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::*;

const MAIN: PCWSTR = w!("GyreMain");
/// The setup and the removal are no Gyre anyone could hand files to.
const ALONE: PCWSTR = w!("GyreAlone");
const WHEEL: PCWSTR = w!("GyreWheel");
const CARD: PCWSTR = w!("GyreCard");
/// Marks messages from a second Gyre: its files, or "show yourself".
const HELLO: usize = 0x67_79_72_65;
/// What a message starts with that is more than files. No path begins like this.
const DO: &str = "\u{1}do ";
const GO: &str = "\u{1}go ";
/// Explorer starts Gyre once per file. Files that arrive this close together belong together.
const TOGETHER: Duration = Duration::from_millis(180);
const RESTART_TIMER: usize = 8;
const FADE_MS: u32 = 320;

pub enum Event {
    /// Words for this device, its number and its name.
    Write(String, String),
    /// Which wheel, and whether the file was shaken instead of a key pressed.
    Key(usize),
    Typed(u16, u32),
    Hotkey(bool),
    Esc,
    Press((i32, i32)),
    Turn(isize),
    Up,
    Enter,
    Drop((i32, i32)),
    Leave,
    Files(Vec<PathBuf>),
    Show,
    /// Fetch this skin from the workshop.
    Skin(String),
    TrayMenu,
    CardClick(isize),
    /// Something happened in this window.
    Heard(isize, Heard),
    Closed(isize),
    Dropped(isize, Vec<PathBuf>),
    /// The person starts to drag files out of this window.
    DragOut(isize, Vec<PathBuf>),
    /// Do this with these files.
    Do(Slice, Vec<PathBuf>),
    /// The same again, with the password.
    Unlock(Arc<Job>, String),
    /// Work that belongs in a card in the corner.
    Watch(Arc<Job>),
    /// Work stopped at a file with a password.
    Locked(Arc<Job>),
    /// Say something short in the corner.
    Tell(String, String),
    /// Open the wheel for these files, without a drag.
    Wheel(Vec<PathBuf>),
    Float(Source),
    /// Something came from another device, or a parcel ended.
    Parcel(Arc<crate::devices::Parcel>, bool),
    /// Words from the phone.
    Words(String),
    /// Another device signed in with the same mail and waits for a yes.
    Joins(gyre_devices::Card),
    /// Open the menu of this window.
    Menu(isize),
    /// Settings were changed.
    Changed,
    /// Settings came from a file: read everything again.
    Reload,
    /// Open the big window at this page.
    Room(Room),
    /// Files from the right click menu, and what to do with them.
    Outside(String, Vec<PathBuf>),
    /// `copied`, `float`, `play` and a link, `load` and maybe a link, `downloads`, `note`, `qr`, `shelf` or `gyre`, from the menu of the desktop.
    Go(String),
    /// Open this sticky note, or a new one.
    Note(Option<PathBuf>),
    /// What the QR codes on the screen say.
    Codes(Vec<String>),
    /// Ask now whether there is a newer version.
    LookForUpdate,
    /// Show what is new in this version.
    News,
    /// The new version was found, or is ready.
    Update,
    /// Go over to the new version. True when nobody asked: then only while Gyre has nothing to do.
    Restart(bool),
    /// The replacement is running and waiting for our windows to close.
    FinishRestart,
    /// A message from the maker, as a card.
    Message(Box<Note>),
    /// The same in a window.
    Read(Box<Note>),
    /// A card was pressed with the right button.
    CardAway(isize),
    /// Results are pulled out of a card.
    CardPull(isize),
    Quit,
    Paused,
}

thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    /// The app, for the moments when Windows runs a loop of its own. Null while the app is already busy.
    static APP: Cell<*mut App> = const { Cell::new(std::ptr::null_mut()) };
}

/// From the thread of the windows only.
pub fn send(e: Event) {
    EVENTS.with(|q| q.borrow_mut().push_back(e));
}

static HOME: AtomicIsize = AtomicIsize::new(0);
static MAIL: std::sync::Mutex<Vec<Event>> = std::sync::Mutex::new(Vec::new());

/// From any thread.
pub fn hand(e: Event) {
    MAIL.lock().unwrap_or_else(|e| e.into_inner()).push(e);
    wake();
}

/// From any thread: something changed, look again.
pub fn wake() {
    let _ = unsafe { PostMessageW(Some(HWND(HOME.load(Relaxed) as _)), WM_NULL, WPARAM(0), LPARAM(0)) };
}

/// Windows runs a loop of its own while a window is moved or a file is dragged out. Keep everything alive in it.
/// `first` is drawn at once, so it never shows stretched.
pub fn while_moving(first: Option<HWND>) {
    let app = APP.with(|a| a.replace(std::ptr::null_mut()));
    if !app.is_null() {
        // SAFETY: the pointer is only here between two uses of the app in `run`, on this same thread
        unsafe { (*app).beat(first) };
        APP.with(|a| a.set(app));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Which {
    Wheel,
    Card(isize),
    Studio,
    Panel(isize),
}

pub struct App {
    pub gpu: Gpu,
    pub text: Text,
    pub settings: Settings,
    pub dress: Dressed,
    main: HWND,
    overlay: Overlay,
    cards: Vec<Card>,
    studio: Option<Studio>,
    panels: Vec<Box<dyn Panel>>,
    waiting: Vec<PathBuf>,
    waited: Option<Instant>,
    /// What the files that are waiting are for. Empty opens the wheel.
    what: String,
    alone: bool,
    /// The window that shows the file while it is dragged.
    peek: Option<isize>,
}

unsafe extern "system" fn main_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = (wp.0 as i32, lp.0 as i32);
    match m {
        hook::WM_APP_TYPED => send(Event::Typed(wp.0 as u16, lp.0 as u32)),
        WM_HOTKEY => send(Event::Hotkey(wp.0 == 2)),
        WM_TIMER if wp.0 == RESTART_TIMER => {
            let _ = KillTimer(Some(h), RESTART_TIMER);
            let _ = DestroyWindow(h);
        }
        WM_TIMER => while_moving(None),
        hook::WM_APP_WHEEL_KEY => send(Event::Key(wp.0)),
        hook::WM_APP_DRAG_END => send(Event::Up),
        hook::WM_APP_ESC => send(Event::Esc),
        hook::WM_APP_PRESS => send(Event::Press(at)),
        hook::WM_APP_TURN => send(Event::Turn(lp.0)),
        drops::WM_APP_ENTER => send(Event::Enter),
        drops::WM_APP_DROP => send(Event::Drop(at)),
        drops::WM_APP_LEAVE => send(Event::Leave),
        shell::WM_TRAY => match lp.0 as u32 & 0xFFFF {
            WM_CONTEXTMENU => send(Event::TrayMenu),
            0x400 | 0x401 => send(Event::Show), // clicked, or picked with the keyboard
            _ => {}
        },
        WM_COPYDATA => {
            let d = &*(lp.0 as *const COPYDATASTRUCT);
            if d.dwData == HELLO && !d.lpData.is_null() {
                let b = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize);
                let text = String::from_utf8_lossy(b);
                if let Some(id) = linked(&text) {
                    send(Event::Skin(id));
                    return LRESULT(1);
                }
                if let Some((recipe, rest)) = text.strip_prefix(DO).and_then(|t| t.split_once('\n')) {
                    send(Event::Outside(recipe.into(), rest.lines().map(PathBuf::from).filter(|p| p.exists()).collect()));
                    return LRESULT(1);
                }
                if let Some(t) = text.strip_prefix(GO) {
                    send(Event::Go(t.trim().into()));
                    return LRESULT(1);
                }
                let files: Vec<PathBuf> = text.lines().map(PathBuf::from).filter(|p| p.exists()).collect();
                send(if files.is_empty() { Event::Show } else { Event::Files(files) });
            }
            return LRESULT(1);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ if m == taskbar_made() => shell::tray(h, false),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

thread_local! {
    /// Where the button went down on a card.
    static DOWN: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

/// Explorer says this when it restarts. Tray icons have to be added again.
fn taskbar_made() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

unsafe extern "system" fn quiet_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(r) = crate::speak::hear(h, m, wp, lp) { return r; }
    match m {
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => {
            DOWN.set(Some(crate::overlay::cursor()));
            LRESULT(0)
        }
        WM_MOUSEMOVE if wp.0 & 1 != 0 => {
            let at = crate::overlay::cursor();
            if DOWN.get().is_some_and(|d| (d.0 - at.0).abs() + (d.1 - at.1).abs() > 10) {
                DOWN.set(None);
                send(Event::CardPull(h.0 as isize));
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if DOWN.take().is_some() {
                send(Event::CardClick(h.0 as isize));
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            send(Event::CardAway(h.0 as isize));
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

pub fn class(name: PCWSTR, proc: WNDPROC) -> Result<()> {
    unsafe {
        let c = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: proc,
            hInstance: GetModuleHandleW(None)?.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: shell::icon(false),
            hIconSm: shell::icon(true),
            lpszClassName: name,
            ..Default::default()
        };
        if RegisterClassExW(&c) == 0 {
            return Err(windows::core::Error::from_thread().into());
        }
    }
    Ok(())
}

fn floating(name: PCWSTR) -> Result<HWND> {
    let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
    let h = unsafe { CreateWindowExW(ex, name, w!("Gyre"), WS_POPUP, 0, 0, 8, 8, None, None, Some(GetModuleHandleW(None)?.into()), None)? };
    crate::speak::join(h);
    Ok(h)
}

#[cfg(test)]
pub fn floating_for_tests() -> HWND {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| class(CARD, Some(quiet_proc)).unwrap());
    floating(CARD).unwrap()
}

/// If Gyre is already running, hand it the files and say so.
pub fn hand_over(files: &[PathBuf]) -> bool {
    say_to_it(&(files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join("\n") + "\n"))
}

fn say_to_it(text: &str) -> bool {
    unsafe {
        let Ok(h) = FindWindowW(MAIN, None) else { return false };
        let d = COPYDATASTRUCT { dwData: HELLO, cbData: text.len() as u32, lpData: text.as_ptr() as _ };
        // let the running Gyre come to the front
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 3000, None).0 != 0
    }
}

/// A word for the Gyre on the screen, when there is one.
pub fn tell_running(what: &str) -> bool {
    say_to_it(&format!("{GO}{what}"))
}

/// The chosen skin, or the default when it does not work.
pub fn wear(gpu: &Gpu, settings: &mut Settings) -> Result<Dressed> {
    let all = store::all_skins();
    let make = |s: &Skin| -> Result<Dressed> {
        let mut skin = s.clone();
        settings.dress(&mut skin);
        let ps = gpu.program(&compile::code(&skin)?)?;
        Ok(Dressed { skin, ps })
    };
    let wanted = all.iter().find(|e| e.skin.id == settings.skin && settings.shows(e)).map(|e| make(&e.skin));
    match wanted {
        Some(Ok(d)) => Ok(d),
        _ => {
            let d = make(&all[0].skin)?;
            settings.skin = d.skin.id.clone();
            Ok(d)
        }
    }
}

impl App {
    /// `alone` is the setup or the removal: only a window, nothing that stays.
    fn new(alone: bool) -> Result<App> {
        let gpu = Gpu::new()?;
        let mut settings = Settings::load();
        let dress = wear(&gpu, &mut settings)?;
        let name = if alone { ALONE } else { MAIN };
        class(name, Some(main_proc))?;
        class(WHEEL, Some(quiet_proc))?;
        class(CARD, Some(quiet_proc))?;
        let main = unsafe { CreateWindowExW(Default::default(), name, w!("Gyre"), WS_POPUP, 0, 0, 0, 0, None, None, Some(GetModuleHandleW(None)?.into()), None)? };
        HOME.store(main.0 as isize, Relaxed);
        let overlay = Overlay::new(&gpu, floating(WHEEL)?)?;
        if alone {
            return Ok(App { gpu, text: Text::new()?, settings, dress, main, overlay, cards: vec![], studio: None, panels: vec![], waiting: vec![], waited: None, what: String::new(), alone, peek: None });
        }
        drops::register(main.0 as usize, overlay.hwnd.0 as usize).map_err(anyhow::Error::msg)?;
        hook::install(main.0 as usize);
        shell::tray(main, settings.paused);
        shell::follow_exe();
        crate::watch::start();
        update::start();
        std::thread::spawn(|| {
            gyre_tools::sweep();
            let _ = std::fs::remove_dir_all(store::edits_dir());
            jobs::tidy_copies(&store::copies_dir(), std::time::Duration::from_secs(3600));
            crate::clouds::look();
            loop {
                crate::clouds::tidy();
                std::thread::sleep(std::time::Duration::from_secs(1800));
            }
        });
        let app = App { gpu, text: Text::new()?, settings, dress, main, overlay, cards: vec![], studio: None, panels: vec![], waiting: vec![], waited: None, what: String::new(), alone, peek: None };
        app.apply();
        Ok(app)
    }

    /// Settings that Windows has to know about.
    fn apply(&self) {
        options::apply();
        crate::devices::follow();
        explorer::follow();
        let k = keys::read(&prefs::get("key.hotkey"));
        let free = keys::claim(self.main, 1, k);
        options::TAKEN.store(!free, Relaxed);
        options::CLIP_TAKEN.store(!keys::claim(self.main, 2, keys::read(&prefs::get("key.clipboard"))), Relaxed);
        if !free { log(&format!("{} belongs to another app", keys::show(k))); }
    }

    fn handle(&mut self, e: Event) -> Result<()> {
        match e {
            Event::Key(k) if !self.settings.paused => self.overlay.key(&self.gpu, &self.dress, k)?,
            Event::Key(_) => {}
            Event::Typed(k, scan) => {
                if let Some((s, f)) = self.overlay.typed(k, scan) {
                    if self.overlay.dragging() { self.look_at(f)?; } else { self.act(&s, f)?; }
                }
            }
            Event::Hotkey(clip) if self.overlay.on == On::Hidden => self.hotkey(clip)?,
            Event::Hotkey(_) => self.overlay.escape(),
            Event::Esc => self.overlay.escape(),
            Event::Press(p) => {
                if let Some((s, f)) = self.overlay.press(p) {
                    self.act(&s, f)?;
                }
            }
            Event::Turn(by) => self.overlay.turn(by),
            Event::Up => self.overlay.released(),
            Event::Enter => {
                let d = drops::now();
                self.overlay.entered(&self.gpu, &self.dress, d.paths, if d.promised { Later::Dropped } else { Later::Nothing });
            }
            Event::Drop(p) => {
                if let Some((s, f)) = self.overlay.choose(p) {
                    self.act(&s, f)?;
                }
            }
            Event::Leave => self.overlay.left(),
            Event::Files(f) => self.wait_for(String::new(), f)?,
            Event::Outside(r, f) => self.wait_for(r, f)?,
            Event::Go(w) if gyre_tools::policy::stops(w.split(' ').next().unwrap_or_default()) => self.tell("Not done", gyre_tools::policy::WORDS)?,
            Event::Go(w) => match w.as_str() {
                "copied" => self.hotkey(true)?,
                "float" => self.float_copied()?,
                w if w.starts_with("play ") => {
                    let w = &w[5..];
                    self.float(if gyre_tools::link::is_link(w) { Source::Link(w.into()) } else { Source::of(w.into()) }, crate::overlay::cursor())?;
                }
                "load" => self.load_copied()?,
                "send" => self.send_copied()?,
                "devices" => send(Event::Room(Room::Devices)),
                "tools" => send(Event::Room(Room::Tools)),
                "workshop" => send(Event::Room(Room::Workshop)),
                w if w.starts_with("module ") => { if let Some(h) = gyre_tools::helper::Helper::by_id(&w[7..]) { send(Event::Room(Room::Module(h))) } }
                "phone" => { let p = Phone::new(&self.gpu, vec![])?; self.open(p)?; }
                w if w.starts_with("tell ") => self.tell_device(&w[5..])?,
                "downloads" => send(Event::Room(Room::Downloads(String::new()))),
                w if w.starts_with("load ") => send(Event::Room(Room::Downloads(w[5..].into()))),
                "qr" => codes::look(),
                "shelf" => self.shelf(vec![])?,
                "note" => self.note(None)?,
                "news" => send(Event::News),
                // an agent has changed something
                "reread" => {
                    let skin = self.settings.skin.clone();
                    self.settings = Settings::load();
                    let other = self.settings.skin != skin;
                    if other { self.dress = wear(&self.gpu, &mut self.settings)?; }
                    self.apply();
                    shell::tray(self.main, self.settings.paused);
                    // the shelf with the skins is read once, so the window starts anew on the page it was on
                    if let Some(s) = self.studio.take_if(|s| other || s.skins() != store::all_skins().iter().filter(|e| self.settings.shows(e)).count()) {
                        let at = s.page();
                        unsafe { DestroyWindow(s.hwnd)? };
                        self.studio()?;
                        if let Some(s) = &mut self.studio { s.turn_to(at); }
                    }
                }
                // after the setup
                "welcome" => {
                    self.studio()?;
                    if let Some(s) = &mut self.studio { s.tour(); }
                }
                _ => self.studio()?,
            },
            Event::Note(f) => self.note(f)?,
            Event::Codes(v) if v.is_empty() => self.tell("No QR code found", "The whole code has to be on the screen")?,
            Event::Codes(v) => {
                let p = Codes::new(&self.gpu, v)?;
                self.open(p)?;
            }
            Event::Wheel(f) => self.overlay.open_for(&self.gpu, &self.dress, f, Later::Nothing)?,
            Event::Show => self.studio()?,
            Event::Skin(id) => {
                self.studio()?;
                if let Some(s) = &mut self.studio { s.take(id); }
            }
            Event::TrayMenu => match shell::tray_menu(self.main, self.settings.paused) {
                Some(shell::Pick::Open) => self.studio()?,
                Some(shell::Pick::Tools) => send(Event::Room(Room::Tools)),
                Some(shell::Pick::Pause) => {
                    self.settings.paused = !self.settings.paused;
                    self.settings.save()?;
                    shell::tray(self.main, self.settings.paused);
                }
                Some(shell::Pick::Menu) => shell::set_menu(!shell::in_menu())?,
                Some(shell::Pick::Start) => shell::set_at_start(!shell::at_start())?,
                Some(shell::Pick::Skins) => {
                    let d = store::skins_dir();
                    std::fs::create_dir_all(&d)?;
                    shell::open(&d.display().to_string());
                }
                Some(shell::Pick::Shelf) => self.shelf(vec![])?,
                Some(shell::Pick::Note) => send(Event::Go("note".into())),
                Some(shell::Pick::Codes) => codes::look(),
                Some(shell::Pick::Float) => self.float_copied()?,
                Some(shell::Pick::Load) => self.load_copied()?,
                Some(shell::Pick::Send) => self.send_copied()?,
                Some(shell::Pick::Phone) => send(Event::Go("phone".into())),
                Some(shell::Pick::Undo) => match jobs::undo_last() {
                    Ok(what) => self.tell("Undone", &what)?,
                    Err(e) => self.tell("Nothing changed", &jobs::plain(&e))?,
                },
                Some(shell::Pick::Quit) => send(Event::Quit),
                None => {}
            },
            Event::Heard(h, e) => {
                if let Some(s) = self.studio.as_mut().filter(|s| s.hwnd.0 as isize == h) {
                    s.ui.hear(e);
                } else if let Some(p) = self.panel(h) {
                    p.win().hear(e);
                }
            }
            Event::Closed(h) => {
                if self.studio.as_ref().is_some_and(|s| s.hwnd.0 as isize == h) {
                    if let Some(s) = self.studio.take() {
                        let h = s.hwnd;
                        drop(s);
                        unsafe { DestroyWindow(h)? };
                    }
                }
                if self.alone { send(Event::Quit); }
                if let Some(p) = self.panel(h) { p.leave(); }
                self.panels.retain_mut(|p| p.win().hwnd.0 as isize != h);
            }
            Event::Dropped(h, files) => {
                let big = self.studio.as_ref().is_some_and(|s| s.hwnd.0 as isize == h);
                match self.panel(h) {
                Some(p) => p.files(files),
                None if big => {
                    let at = crate::overlay::cursor_in(HWND(h as _));
                    if let Some(files) = self.studio.as_mut().and_then(|s| s.dropped(at, files)) { self.overlay.open_for(&self.gpu, &self.dress, files, Later::Nothing)?; }
                }
                None => self.overlay.open_for(&self.gpu, &self.dress, files, Later::Nothing)?,
                }
            }
            Event::DragOut(..) => {} // only makes sense in the outer loop, see `run`
            Event::Do(s, f) => self.act(&s, f)?,
            Event::Unlock(job, password) => {
                let again = jobs::again(&job, &password);
                self.watch(again)?;
            }
            Event::Watch(job) => self.watch(job)?,
            Event::Locked(job) => {
                let p = ask::Ask::password(&self.gpu, job)?;
                self.open(p)?;
            }
            Event::Float(s) => self.float(s, crate::overlay::cursor())?,
            Event::Menu(h) => {
                let menu = self.panels.iter_mut().filter_map(|p| (p.win().hwnd.0 as isize == h).then(|| p.menu(&self.gpu))).next();
                if let Some(mut m) = menu.transpose()?.flatten() {
                    m.frame(&self.gpu, &self.text, &self.dress)?;
                    m.win().show();
                    m.win().stir();
                    self.panels.push(m);
                }
            }
            Event::Tell(a, b) => self.tell(&a, &b)?,
            Event::Write(id, name) => {
                let t = match desk::clipboard() { Some(desk::Clip::Text(t)) => t, _ => String::new() };
                let p = Give::new(&self.gpu, give::What::Words(t), Some((id, name)))?;
                self.open(p)?;
            }
            Event::Words(t) => {
                shell::copy_text(&t)?;
                self.tell("Ready to paste", "from your phone")?;
            }
            Event::Joins(c) => {
                let w = give::LetIn::new(&self.gpu, c)?;
                self.beside(w)?;
            }
            Event::Parcel(p, over) => {
                if !over && p.wants() {
                    let w = give::Take::new(&self.gpu, p)?;
                    self.beside(w)?;
                } else {
                    let seen = self.studio.as_ref().is_some_and(|s| s.shows_devices());
                    if let Some(e) = crate::devices::news(p, over, seen) { send(e); }
                }
            }
            Event::Changed => {
                self.settings.save()?;
                self.apply();
            }
            Event::Reload => {
                self.settings = Settings::load();
                self.dress = wear(&self.gpu, &mut self.settings)?;
                self.apply();
                shell::tray(self.main, self.settings.paused);
                // the window starts anew, on the page it was on
                if let Some(h) = self.studio.take().map(|s| s.hwnd) {
                    unsafe { DestroyWindow(h)? };
                    self.studio()?;
                    if let Some(s) = &mut self.studio { s.go(Room::Settings("Backup")); }
                }
            }
            Event::Room(r) => {
                self.studio()?;
                if let Some(s) = &mut self.studio { s.go(r); }
            }
            Event::LookForUpdate => {
                std::thread::spawn(|| update::look(true));
            }
            Event::Update => {
                if !self.cards.iter().any(Card::is_update) { self.card(About::Update)?; }
            }
            Event::News => {
                self.news(Of::Since(String::new()), false)?;
            }
            Event::Message(n) => self.card(About::Message(n))?,
            Event::Read(n) => {
                notes::was_read(&n.id);
                self.news(Of::Message(n), false)?;
            }
            Event::Restart(calm) => {
                if (calm && !self.at_rest()) || !matches!(update::state(), update::State::Ready(..)) {
                    return Ok(());
                }
                if !calm && !self.cards.iter().any(Card::is_update) {
                    self.card(About::Update)?;
                }
                if let Err(e) = update::restart(calm) {
                    self.tell("Could not restart Gyre", &jobs::plain(&e))?;
                }
                // A window with reduced motion may be asleep when the card was clicked.
                for p in &mut self.panels {
                    if p.news().is_some() { p.win().stir(); }
                }
            }
            Event::FinishRestart => self.finish_restart()?,
            // Never interrupt the worker between renaming the old file and moving the new one.
            Event::Quit if matches!(update::state(), update::State::Restarting) => {}
            Event::Quit => unsafe { DestroyWindow(self.main)? },
            Event::CardAway(h) => {
                if let Some(c) = self.cards.iter_mut().find(|c| c.hwnd.0 as isize == h) { c.dismiss(); }
            }
            Event::CardPull(h) => {
                let files = self.cards.iter().find(|c| c.hwnd.0 as isize == h).map(Card::results).unwrap_or_default();
                if !files.is_empty() { send(Event::DragOut(h, files)); }
            }
            Event::Paused => shell::tray(self.main, self.settings.paused),
            Event::CardClick(h) => {
                if let Some(c) = self.cards.iter_mut().find(|c| c.hwnd.0 as isize == h) {
                    c.click();
                }
            }
        }
        Ok(())
    }

    fn note(&mut self, file: Option<PathBuf>) -> Result<()> {
        if let Some(p) = file.as_deref().and_then(|f| self.panels.iter_mut().find(|p| p.note() == Some(f))) {
            p.win().show();
            p.win().stir();
            return Ok(());
        }
        let p = Sticky::new(&self.gpu, file)?;
        self.open(p)
    }

    /// The notes that were open last time. They do not come to the front.
    fn bring_notes(&mut self) {
        if !prefs::on("note.back") { return; }
        for n in crate::sticky::places().into_iter().filter(|n| n.open).take(40) {
            let r = Sticky::new(&self.gpu, Some(n.file)).and_then(|mut p| {
                p.frame(&self.gpu, &self.text, &self.dress)?;
                unsafe { let _ = ShowWindow(p.win().hwnd, SW_SHOWNOACTIVATE); }
                p.win().stir();
                self.panels.push(Box::new(p));
                Ok(())
            });
            if let Err(e) = r { log(&format!("A note: {e:#}")); }
        }
    }

    /// Explorer starts Gyre once for each file, so more of them may follow.
    fn wait_for(&mut self, what: String, files: Vec<PathBuf>) -> Result<()> {
        if self.waited.is_some() && what != self.what { self.waited_enough()?; }
        self.what = what;
        self.waiting.extend(files);
        self.waited = Some(Instant::now());
        Ok(())
    }

    fn waited_enough(&mut self) -> Result<()> {
        self.waited = None;
        let files = std::mem::take(&mut self.waiting);
        let what = std::mem::take(&mut self.what);
        if files.is_empty() { return Ok(()); }
        if what.is_empty() { return self.overlay.open_for(&self.gpu, &self.dress, files, Later::Nothing); }
        // the words of the slice, when there is one like it
        let known = menu::Page::ALL.iter().flat_map(|p| menu::wheel(*p, &files)).flat_map(|s| std::iter::once(s.clone()).chain(s.subs)).find(|s| s.recipe == what);
        // nobody outside gets past the question before files are gone for good
        if known.is_none() && what.contains("shred") { return Ok(()); }
        self.act(&known.unwrap_or_else(|| Slice { label: what.clone(), says: what.clone(), recipe: what, subs: vec![] }), files)
    }

    /// Space during a drag shows the file next to the wheel, and Space again puts it away.
    fn look_at(&mut self, files: Vec<PathBuf>) -> Result<()> {
        if let Some(h) = self.peek.take() {
            send(Event::Closed(h));
            return Ok(());
        }
        let Some(f) = files.into_iter().next() else { return Ok(()) };
        let mut p = Float::peek(&self.gpu, f, self.overlay.beside())?;
        p.frame(&self.gpu, &self.text, &self.dress)?;
        let h = p.win().hwnd;
        // the drag would end if another window came to the front
        unsafe { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
        p.win().stir();
        self.peek = Some(h.0 as isize);
        self.panels.push(Box::new(p));
        Ok(())
    }

    fn float(&mut self, s: Source, at: (i32, i32)) -> Result<()> {
        if let Source::File(f) = &s {
            if f.starts_with(crate::sticky::dir()) && f.extension().is_some_and(|e| e == "md") { return self.note(Some(f.clone())); }
        }
        let p = Float::new(&self.gpu, s, Some(at))?;
        self.open(p)
    }

    fn floats(&mut self, files: Vec<PathBuf>) -> Result<()> {
        let at = crate::overlay::cursor();
        for (i, f) in files.into_iter().take(12).enumerate() {
            self.float(Source::of(f), (at.0 + i as i32 * 36, at.1 + i as i32 * 36))?;
        }
        Ok(())
    }

    /// Files, a picture, a link or words from the clipboard, on top of everything.
    fn float_copied(&mut self) -> Result<()> {
        match desk::clipboard() {
            Some(desk::Clip::Files(f)) => self.floats(f),
            Some(desk::Clip::Picture(p)) => { let f = desk::keep_picture(&p)?; self.floats(vec![f]) }
            Some(desk::Clip::Text(t)) if gyre_tools::link::is_link(&t) => self.float(Source::Link(t.trim().into()), crate::overlay::cursor()),
            Some(desk::Clip::Text(t)) => { let f = desk::keep_text(&t)?; self.floats(vec![f]) }
            None => self.tell("Nothing was copied", "Copy a file, a picture or the link of a film first"),
        }
    }

    /// The page for downloads, with the link that was copied.
    fn load_copied(&mut self) -> Result<()> {
        match shell::paste_text().filter(|t| gyre_tools::link::is_link(t)) {
            Some(t) => send(Event::Room(Room::Downloads(t.trim().into()))),
            None => send(Event::Room(Room::Downloads(String::new()))),
        }
        Ok(())
    }

    /// A window that came by itself, so whoever is typing goes on typing.
    fn beside(&mut self, mut w: impl Panel + 'static) -> Result<()> {
        w.frame(&self.gpu, &self.text, &self.dress)?;
        unsafe { let _ = ShowWindow(w.win().hwnd, SW_SHOWNOACTIVATE); }
        self.panels.push(Box::new(w));
        Ok(())
    }

    /// What was copied, to another device.
    fn send_copied(&mut self) -> Result<()> {
        let Some(what) = give::copied()? else { return self.tell("Nothing was copied", "Copy files, a picture or words first") };
        let p = Give::new(&self.gpu, what, None)?;
        self.open(p)
    }

    /// `gyre send Laptop "some words"`: the name in the first line, then the words.
    fn tell_device(&mut self, t: &str) -> Result<()> {
        let (name, words) = t.split_once('\n').context("Say what to send")?;
        let id = crate::devices::find(name).with_context(|| format!("No device is called {name}"))?;
        give::go(&id, give::What::Words(words.into()), true);
        Ok(())
    }

    /// Floating windows that were open last time.
    fn bring_floats(&mut self) {
        if !prefs::on("float.back") { return; }
        for s in crate::float::saved() {
            let Some(mut p) = Float::again(&self.gpu, &s) else { continue };
            if let Err(e) = p.frame(&self.gpu, &self.text, &self.dress) { log(&format!("A floating window: {e:#}")); continue; }
            unsafe { let _ = ShowWindow(p.win().hwnd, SW_SHOWNOACTIVATE); }
            p.win().stir();
            self.panels.push(Box::new(p));
        }
    }

    fn panel(&mut self, h: isize) -> Option<&mut Box<dyn Panel>> {
        self.panels.iter_mut().filter_map(|p| (p.win().hwnd.0 as isize == h).then_some(p)).next()
    }

    /// Ctrl + Alt + Space: what is picked in Explorer, or else what was copied.
    fn hotkey(&mut self, clipboard_only: bool) -> Result<()> {
        let files = if clipboard_only { vec![] } else { desk::selection() };
        if !files.is_empty() {
            return self.overlay.open_for(&self.gpu, &self.dress, files, Later::Nothing);
        }
        match desk::clipboard() {
            Some(desk::Clip::Files(f)) => self.overlay.open_for(&self.gpu, &self.dress, f, Later::Nothing),
            Some(c) => {
                let name = match &c {
                    desk::Clip::Picture(_) => "Copied picture.png",
                    desk::Clip::Text(t) if desk::link(t).is_some() => "Copied link.url",
                    _ => "Copied text.txt",
                };
                self.overlay.open_for(&self.gpu, &self.dress, vec![name.into()], Later::Copied(c))
            }
            None => self.tell("Nothing picked", "Pick files in Explorer or copy something"),
        }
    }

    /// Do what a slice says.
    fn act(&mut self, slice: &Slice, files: Vec<PathBuf>) -> Result<()> {
        if let Err(e) = self.act_now(slice, files) {
            let why = jobs::plain(&e);
            if self.overlay.on == On::Open { self.overlay.fail(why) } else { self.tell("Not done", &why)? }
        }
        Ok(())
    }

    fn act_now(&mut self, slice: &Slice, files: Vec<PathBuf>) -> Result<()> {
        let mut recipe = Recipe::parse(&slice.recipe)?;
        let is_app = |s: &Step| menu::is_app(&s.verb);
        for s in &recipe.0 { gyre_tools::policy::allow(&s.verb)?; }
        if recipe.0.first().is_some_and(is_app) {
            let first = recipe.0.remove(0);
            return self.step(first, recipe, slice, files);
        }
        // the first question there is; the window asks the others itself
        if let Some(a) = recipe.asks().into_iter().next() {
            self.overlay.close();
            if ask::file(&a, &mut recipe)? {
                if recipe.asks().is_empty() {
                    return self.act_now(&Slice { recipe: recipe.to_string(), ..slice.clone() }, files);
                }
            } else if a.starts_with("?file") {
                return Ok(());
            }
            let p = ask::Ask::new(&self.gpu, recipe, slice, files)?;
            return self.open(p);
        }
        // steps such as copy come after the work, with what was made
        let after = recipe.0.iter().position(is_app).map(|i| Recipe(recipe.0.split_off(i))).unwrap_or_default();
        let job = jobs::start_then(recipe, &slice.says, files, "", after);
        self.follow(job)
    }

    /// Show this work on the wheel when it is open, or else in a card.
    fn follow(&mut self, job: Arc<Job>) -> Result<()> {
        if self.overlay.on == On::Open {
            self.overlay.work(job);
            return Ok(());
        }
        self.watch(job)
    }

    fn watch(&mut self, job: Arc<Job>) -> Result<()> {
        self.card(About::Work(job))
    }

    pub fn tell(&mut self, title: &str, note: &str) -> Result<()> {
        self.card(About::Say(title.into(), note.into()))
    }

    fn card(&mut self, about: About) -> Result<()> {
        if let About::Say(a, b) = &about {
            if self.cards.iter_mut().any(|c| c.repeats(a, b)) { return Ok(()); }
        }
        self.cards.push(Card::new(&self.gpu, floating(CARD)?, about, 0)?);
        // on top of the others at once, and not up to there
        let i = self.cards.len() - 1;
        let row = card::row(&self.cards, i);
        self.cards[i].stand(row);
        Ok(())
    }

    /// Steps that need a window, the clipboard or Explorer. `rest` comes after an editor.
    fn step(&mut self, first: Step, rest: Recipe, slice: &Slice, files: Vec<PathBuf>) -> Result<()> {
        let name = jobs::title(&files);
        let one = files.first().context("There are no files")?.clone();
        let list = |f: &dyn Fn(&Path) -> String| files.iter().map(|p| f(p)).collect::<Vec<_>>().join("\r\n");
        let to = first.args.first().map(String::as_str).unwrap_or_default();
        let copied = |app: &mut App| if app.overlay.on == On::Open { app.overlay.done("Copied", &name) };
        match first.verb.as_str() {
            "copy" => {
                shell::copy_files(&files)?;
                copied(self);
            }
            "copy-path" => {
                shell::copy_text(&list(&|p| p.display().to_string()))?;
                copied(self);
            }
            "copy-name" => {
                shell::copy_text(&list(&|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned()))?;
                copied(self);
            }
            "copy-picture" => {
                let job = jobs::quick(&name, &slice.says, vec![one.clone()], move |j| {
                    let img = gyre_tools::run::open_picture(&one, j.cx(&|_| {}))?;
                    desk::copy_picture(&img)?;
                    Ok(jobs::Finished { title: "Copied".into(), note: format!("{} x {}", img.width(), img.height()), files: vec![] })
                });
                self.follow(job)?;
            }
            "copy-hash" => {
                let kind = to.to_string();
                let job = jobs::quick(&name, &slice.says, vec![one.clone()], move |j| {
                    let h = safe::sum(&one, &kind, j.cx(&|f| j.at(f)))?;
                    shell::copy_text(&h)?;
                    Ok(jobs::Finished { title: "Copied".into(), note: format!("{}...", &h[..16]), files: vec![] })
                });
                self.follow(job)?;
            }
            "compare" => {
                let (want, kind) = shell::paste_text().as_deref().and_then(safe::find_sum).context("Copy the checksum from the web page first, then try again")?;
                let job = jobs::quick(&name, &slice.says, vec![one.clone()], move |j| {
                    let own = safe::sum(&one, kind, j.cx(&|f| j.at(f)))?;
                    if own != want { anyhow::bail!("This is not the same file. Its checksum is another one") }
                    Ok(jobs::Finished { title: "The same file".into(), note: format!("{} matches", kind.to_uppercase()), files: vec![] })
                });
                self.follow(job)?;
            }
            "order" => {
                self.overlay.close();
                let p = crate::order::Order::new(&self.gpu, files, slice, rest)?;
                self.open(p)?;
            }
            "rename" => match rename::read(&first) {
                Some(p) => {
                    let job = jobs::quick(&name, &slice.says, files, move |j| rename::go(&j.files, &gyre_tools::names::plan(&j.files, &p)));
                    self.follow(job)?;
                }
                None => {
                    self.overlay.close();
                    let p = Rename::new(&self.gpu, files)?;
                    self.open(p)?;
                }
            },
            "unblock" => {
                let job = jobs::quick(&name, &slice.says, files, |j| {
                    let n = safe::unblock(&j.files, j.cx(&|_| {}))?;
                    Ok(jobs::Finished { title: if n == 0 { "Nothing was blocked" } else { "Not blocked any more" }.into(), note: match n { 0 => String::new(), 1 => "1 file".into(), n => format!("{n} files") }, files: vec![] })
                });
                self.follow(job)?;
            }
            "shred" => {
                if files.len() > safe::MOST { anyhow::bail!("Gyre shreds {} files at once at most", safe::MOST) }
                if let Some(w) = files.iter().find_map(|f| safe::keep(f)) { anyhow::bail!("{w}") }
                if to != "yes" {
                    self.overlay.close();
                    let what = if files.len() == 1 { format!("\"{}\" is", one.file_name().unwrap_or_default().to_string_lossy()) } else { format!("{} files are", files.len()) };
                    let says = format!("{what} written over and deleted for good. This can not be undone, and nothing goes to the bin. On an SSD, traces can stay inside the drive for a while.").replace(':', " ");
                    let r = Recipe(vec![Step { verb: "shred".into(), args: vec![format!("?sure:{says}")] }]);
                    let p = ask::Ask::new(&self.gpu, r, &Slice { label: "Shred".into(), ..slice.clone() }, files)?;
                    return self.open(p);
                }
                let job = jobs::quick(&name, &slice.says, files, |j| {
                    let n = safe::shred(&j.files, j.cx(&|f| j.at(f)))?;
                    Ok(jobs::Finished { title: "Gone for good".into(), note: if n == 1 { "1 file".into() } else { format!("{n} files") }, files: vec![] })
                });
                self.follow(job)?;
            }
            "install" => {
                let job = jobs::quick(&name, &slice.says, files, |j| {
                    let n = desk::install_fonts(&j.files)?;
                    Ok(jobs::Finished { title: "Installed".into(), note: if n == 1 { "Apps show it when they start again".into() } else { format!("{n} fonts") }, files: vec![] })
                });
                self.follow(job)?;
            }
            "paper" => {
                self.overlay.close();
                if let Some(f) = files.iter().find(|f| !crate::paper::can(f)) { anyhow::bail!("{} files have no pages to print", gyre_tools::kind::ext_of(f).to_uppercase()) }
                if let Some(job) = crate::paper::ask(self.main, files)? { self.watch(job)?; }
            }
            v @ ("copy-to" | "move-to") => {
                let mv = v == "move-to";
                let dir = match desk::known(to) {
                    Some(d) => d,
                    None => {
                        self.overlay.close();
                        match shell::pick_folder(if mv { "Move here" } else { "Copy here" })? {
                            Some(d) => d,
                            None => return Ok(()),
                        }
                    }
                };
                let job = jobs::quick(&name, &slice.says, files, move |j| jobs::carry(&j.files, &dir, mv));
                self.follow(job)?;
            }
            "reveal" => {
                self.overlay.close();
                shell::reveal(&one);
            }
            "terminal" => {
                self.overlay.close();
                shell::terminal(&one)?;
            }
            "open-with" => {
                self.overlay.close();
                desk::open_with(&one)?;
            }
            "share" => {
                desk::share(self.overlay.hwnd, &files)?;
                self.overlay.close();
            }
            "shelf" => {
                self.overlay.close();
                self.shelf(files)?;
            }
            "formats" => {
                self.overlay.close();
                let p = Formats::new(&self.gpu, files)?;
                self.open(p)?;
            }
            "facts" => {
                self.overlay.close();
                let p = Facts::new(&self.gpu, files)?;
                self.open(p)?;
            }
            "send" => {
                self.overlay.close();
                let what = give::What::Files(files);
                match crate::devices::find(to) {
                    Some(id) => give::go(&id, what, true),
                    None => { let p = Give::new(&self.gpu, what, None)?; self.open(p)?; }
                }
            }
            "phone" => {
                self.overlay.close();
                let p = Phone::new(&self.gpu, files)?;
                self.open(p)?;
            }
            "float" => {
                self.overlay.close();
                self.floats(files)?;
            }
            "load" => {
                self.overlay.close();
                for f in &files {
                    let t = String::from_utf8_lossy(&std::fs::read(f)?).into_owned();
                    let url = gyre_tools::link::shortcut(&t).context("There is no link in this file")?;
                    self.watch(crate::loads::card(crate::loads::add(&url, gyre_tools::load::Want::read(&first.args), None, None)))?;
                }
            }
            "edit" => {
                self.overlay.close();
                if !gyre_tools::run::missing(&files, &Recipe::default()).is_empty() {
                    // the card offers the module, and this window opens when it is there
                    let mut all = Recipe(vec![first.clone()]);
                    all.0.extend(rest.0);
                    let job = jobs::start_then(Recipe::default(), &slice.says, files, "", all);
                    return self.watch(job);
                }
                match to {
                    "trim" | "cut" | "bleep" => { let p = Timeline::new(&self.gpu, files, to, slice, rest)?; self.open(p)? }
                    "info" => { let p = Tagger::new(&self.gpu, files, slice, rest)?; self.open(p)? }
                    "collage" => { let p = Collage::new(&self.gpu, files, slice, rest)?; self.open(p)? }
                    "pages" => { let p = Pages::new(&self.gpu, files, slice, rest)?; self.open(p)? }
                    _ => { let p = Editor::new(&self.gpu, files, to, slice, rest)?; self.open(p)? }
                }
            }
            _ => {
                self.overlay.close();
                self.tell("Not there yet", &first.verb)?;
            }
        }
        Ok(())
    }

    /// Let Windows finish the fade while the message loop stays responsive.
    fn finish_restart(&mut self) -> Result<()> {
        if !crate::overlay::no_motion() {
            let mut shown = false;
            let mut fade = |s: &mut crate::surface::Surface| {
                if s.fade_out(FADE_MS as f32 / 1000.0).is_ok() { shown = true; }
            };
            for c in &mut self.cards { if !c.leaves() { fade(&mut c.surface); } }
            if let Some(s) = self.studio.as_mut().filter(|s| s.visible()) { fade(&mut s.surface); }
            for p in &mut self.panels {
                let w = p.win();
                if w.visible() { fade(&mut w.surface); }
            }
            if shown && unsafe { SetTimer(Some(self.main), RESTART_TIMER, FADE_MS, None) } != 0 {
                return Ok(());
            }
        }
        unsafe { DestroyWindow(self.main)? };
        Ok(())
    }

    /// Nothing is open and nothing is being worked on.
    fn at_rest(&self) -> bool {
        self.overlay.on == On::Hidden && self.panels.iter().all(|p| p.note().is_some()) && self.waited.is_none() && self.cards.iter().all(Card::can_go) && !self.studio.as_ref().is_some_and(|s| s.visible()) && !jobs::busy() && !crate::loads::busy() && !crate::devices::busy()
    }

    fn news(&mut self, of: Of, calm: bool) -> Result<()> {
        for p in &mut self.panels {
            if let Some(n) = p.news() {
                n.say(of);
                p.win().show();
                p.win().stir();
                return Ok(());
            }
        }
        let mut p = News::new(&self.gpu, of, calm)?;
        if !calm { return self.open(p); }
        // It came by itself, so whoever is typing goes on typing. Ease back in after the update.
        if !crate::overlay::no_motion() {
            let _ = p.win().surface.slide((0.0, 0.0), (0.0, 1.0), 0.26, |u| 1.0 - (1.0 - u).powi(3));
        }
        p.frame(&self.gpu, &self.text, &self.dress)?;
        unsafe { let _ = ShowWindow(p.win().hwnd, SW_SHOWNOACTIVATE); }
        self.panels.push(Box::new(p));
        Ok(())
    }

    /// After an update: say what is new, once.
    fn greet(&mut self) -> Result<()> {
        // 0.1.0 did not write down its version yet
        let had = store::home().join("settings.toml").exists();
        let seen = if self.settings.seen.is_empty() && had { "0.1.0".into() } else { std::mem::replace(&mut self.settings.seen, update::HERE.into()) };
        self.settings.seen = update::HERE.into();
        if had && seen != update::HERE {
            self.settings.save()?;
            if notes::version(&seen) < notes::version(update::HERE) {
                self.news(Of::Since(seen), true)?;
            }
        }
        Ok(())
    }

    fn shelf(&mut self, files: Vec<PathBuf>) -> Result<()> {
        for p in &mut self.panels {
            if let Some(s) = p.shelf() {
                s.add(files);
                p.win().show();
                return Ok(());
            }
        }
        let mut p = Shelf::new(&self.gpu, false)?;
        p.add(files);
        self.open(p)
    }

    /// Put a window on the screen, with something in it from the first moment.
    fn open(&mut self, mut p: impl Panel + 'static) -> Result<()> {
        p.frame(&self.gpu, &self.text, &self.dress)?;
        p.win().show();
        p.win().stir();
        self.panels.push(Box::new(p));
        Ok(())
    }

    fn studio(&mut self) -> Result<()> {
        if self.studio.is_none() {
            let hello = !store::home().join("settings.toml").exists();
            self.studio = Some(Studio::new(&self.gpu, &self.text, &self.settings, &self.dress, hello, None)?);
            if hello {
                self.settings.save()?;
            }
            self.draw_studio(); // so the window never shows up empty
        }
        if let Some(s) = &self.studio {
            s.appear();
        }
        Ok(())
    }

    fn draw_studio(&mut self) {
        if let Some(s) = &mut self.studio {
            if let Err(e) = s.frame(&self.gpu, &self.text, &mut self.settings, &mut self.dress) {
                log(&format!("{e:#}"));
            }
        }
    }

    /// Everything that can be drawn now, and what Windows signals when it wants the next frame of it.
    fn ready(&mut self) -> Vec<(Which, HANDLE)> {
        let mut v: Vec<(Which, HANDLE)> = self.overlay.ready().map(|h| (Which::Wheel, h)).into_iter().collect();
        v.extend(self.cards.iter().map(|c| (Which::Card(c.hwnd.0 as isize), c.surface.ready)));
        v.extend(self.studio.as_ref().filter(|s| s.visible() && s.rests().is_zero()).map(|s| (Which::Studio, s.surface.ready)));
        v.extend(self.panels.iter_mut().filter_map(|p| {
            let w = p.win();
            (w.awake() && w.visible()).then_some((Which::Panel(w.hwnd.0 as isize), w.surface.ready))
        }));
        v.truncate(60); // Windows waits for 63 things at most
        v
    }

    fn frame(&mut self, which: Which) -> Result<()> {
        match which {
            Which::Wheel => {
                if let Some(job) = self.overlay.frame(&self.gpu, &self.text, &self.dress)? {
                    if job.look(|s| matches!(s.end, Some(Err(Why::Locked)))) { send(Event::Locked(job)) } else { self.watch(job)? }
                }
            }
            Which::Studio => self.draw_studio(),
            Which::Card(h) => {
                if let Some(i) = self.cards.iter().position(|c| c.hwnd.0 as isize == h) {
                    self.cards[i].row = card::row(&self.cards, i);
                    self.cards[i].frame(&self.gpu, &self.text, &self.dress)?;
                    if self.cards[i].gone {
                        let c = self.cards.remove(i);
                        let h = c.hwnd;
                        drop(c);
                        unsafe { DestroyWindow(h)? };
                    }
                }
            }
            Which::Panel(h) => {
                if let Some(i) = self.panels.iter_mut().position(|p| p.win().hwnd.0 as isize == h) {
                    if let Err(e) = self.panels[i].frame(&self.gpu, &self.text, &self.dress) {
                        log(&format!("{e:#}"));
                        self.panels.remove(i);
                    }
                }
            }
        }
        Ok(())
    }

    /// One turn of everything, for while another loop runs.
    fn beat(&mut self, first: Option<HWND>) {
        self.answer();
        for (which, h) in self.ready() {
            let now = match which {
                Which::Studio => first.is_some() && self.studio.as_ref().map(|s| s.hwnd) == first,
                Which::Panel(p) => first.is_some_and(|f| f.0 as isize == p),
                _ => false,
            };
            if now || unsafe { WaitForSingleObject(h, 0) } == WAIT_OBJECT_0 {
                if let Err(e) = self.frame(which) {
                    log(&format!("{e:#}"));
                }
            }
        }
    }

    /// Answer everything that happened since the last time.
    fn answer(&mut self) {
        std::mem::take(&mut *MAIL.lock().unwrap_or_else(|e| e.into_inner())).into_iter().for_each(send);
        while let Some(e) = EVENTS.with(|q| q.borrow_mut().pop_front()) {
            if let Err(e) = self.handle(e) {
                log(&format!("{e:#}"));
            }
        }
        if let Err(e) = self.idle() {
            log(&format!("{e:#}"));
        }
    }

    fn idle(&mut self) -> Result<()> {
        self.overlay.idle(&self.gpu, &self.dress);
        if self.overlay.on == On::Hidden {
            if let Some(h) = self.peek.take() { send(Event::Closed(h)); }
        }
        if self.waited.is_some_and(|t| t.elapsed() > TOGETHER) {
            self.waited_enough()?;
        }
        Ok(())
    }
}

/// Run until quit. `files` come from the right click menu; `quiet` is a start with Windows.
pub fn run(files: Vec<PathBuf>, quiet: bool) -> Result<()> {
    if hand_over(&files) {
        return Ok(());
    }
    let text = files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join("\n") + "\n";
    if let Some(id) = files.first().and_then(|f| linked(&f.to_string_lossy())) {
        return start_with(Event::Skin(id), text);
    }
    if !files.is_empty() {
        return start_with(Event::Files(files), text);
    }
    start_with(if quiet { Event::Changed } else { Event::Show }, text)
}

/// Be the one Gyre that runs, and begin with this. `text` says the same to another Gyre that was quicker.
fn start_with(first: Event, text: String) -> Result<()> {
    let _one = unsafe { CreateMutexW(None, true, w!("Local\\GyreOneAtATime"))? };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // the other one is still starting: give it a moment
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            if say_to_it(&text) {
                return Ok(());
            }
        }
        return Ok(());
    }
    unsafe { OleInitialize(None)? };
    let mut app = App::new(false).context("Gyre could not start")?;
    if let Err(e) = app.greet() {
        log(&format!("{e:#}"));
    }
    app.bring_notes();
    app.bring_floats();
    crate::loads::go_on();
    crate::devices::go_on();
    // starting with Windows shows nothing
    if !matches!(first, Event::Changed) { send(first); }
    app.turn()?;
    crate::devices::close();
    // a new version that waits is put in place on the way out
    if matches!(update::state(), update::State::Ready(..)) {
        update::on_the_way_out();
    }
    Ok(())
}

pub enum Alone {
    Setup,
    Leave,
}

/// The setup, or the window that takes Gyre off this PC. Neither has a wheel, an icon by the clock or updates.
pub fn run_alone(what: Alone) -> Result<()> {
    unsafe { OleInitialize(None)? };
    let mut app = App::new(true).context("The setup could not start")?;
    // both wear Gyre's own look, whatever skin is on the wheel
    if let Ok(d) = wear(&app.gpu, &mut Settings::default()) { app.dress = d; }
    match what {
        Alone::Setup => {
            let p = crate::installer::Installer::new(&app.gpu)?;
            app.open(p)?;
        }
        Alone::Leave => {
            let p = crate::leave::Leave::new(&app.gpu)?;
            app.open(p)?;
        }
    }
    app.turn()
}

/// The skin a link such as `gyre://skin/vinyl` names. Links can come from any page, so nothing else is possible with
/// them, and only the workshop is asked for it.
fn linked(text: &str) -> Option<String> {
    let id = text.trim().strip_prefix("gyre://skin/")?.trim_end_matches('/').to_string();
    crate::rooms::workshop::is_id(&id).then_some(id)
}

/// `gyre --do "to png" file`, from the right click menu.
pub fn run_do(recipe: &str, files: Vec<PathBuf>) -> Result<()> {
    Recipe::parse(recipe)?;
    let text = format!("{DO}{recipe}\n{}\n", files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join("\n"));
    if say_to_it(&text) { return Ok(()); }
    // it is not running yet, so this one stays
    start_with(Event::Outside(recipe.into(), files), text)
}

/// `gyre --go qr`, from the menu of the desktop.
pub fn run_go(what: &str) -> Result<()> {
    let text = format!("{GO}{what}");
    if say_to_it(&text) { return Ok(()); }
    start_with(Event::Go(what.into()), text)
}

pub fn run_link(link: &str) -> Result<()> {
    linked(link).context("Gyre does not know this link")?;
    run(vec![PathBuf::from(link.trim())], true)
}

/// The first start after the setup, which knows which modules to fetch.
pub fn run_new(ids: &str) -> Result<()> {
    send(Event::Tell("Gyre is ready".into(), "Drag a file and press Shift".into()));
    for h in setup::modules(ids)? {
        send(Event::Watch(jobs::fetch(h, None)));
    }
    run(vec![], true)
}

impl App {
    /// Everything that happens, until quit.
    fn turn(&mut self) -> Result<()> {
    let app = self;
    loop {
        // a drag out of a window runs inside Windows until it ends
        let drag = EVENTS.with(|q| {
            let mut q = q.borrow_mut();
            let i = q.iter().position(|e| matches!(e, Event::DragOut(..)))?;
            q.remove(i)
        });
        if let Some(Event::DragOut(h, files)) = drag {
            APP.with(|a| a.set(app));
            unsafe { SetTimer(Some(app.main), 7, 8, None) };
            let r = desk::drag_out(HWND(h as _), &files);
            let _ = unsafe { KillTimer(Some(app.main), 7) };
            APP.with(|a| a.set(std::ptr::null_mut()));
            if let Err(e) = r {
                log(&format!("{e:#}"));
            }
            send(Event::Heard(h, Heard::Up));
        }
        app.answer();
        let ready = app.ready();
        let handles: Vec<HANDLE> = ready.iter().map(|r| r.1).collect();
        let pause = if app.overlay.waits() || app.waited.is_some() { 15 } else if ready.is_empty() { INFINITE } else { 1000 };
        // the big window rests between two pictures while nobody uses it
        let rest = app.studio.as_ref().filter(|s| s.visible()).map(|s| s.rests()).filter(|r| !r.is_zero());
        let pause = rest.map_or(pause, |r| pause.min(r.as_millis() as u32 + 1));
        let r = unsafe { MsgWaitForMultipleObjectsEx(Some(&handles), pause, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        let i = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
        if let Some((which, _)) = ready.get(i) {
            if let Err(e) = app.frame(*which) {
                log(&format!("{e:#}"));
                app.overlay.hide(&app.gpu);
            }
            if app.gpu.lost() {
                // the driver was reset or updated: start over with everything new
                shell::remove_tray(app.main);
                let _ = std::process::Command::new(std::env::current_exe()?).arg("--again").spawn();
                return Ok(());
            }
        }
        let here: *mut App = app;
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            if m.message == WM_QUIT {
                shell::remove_tray(app.main);
                return Ok(());
            }
            APP.with(|a| a.set(here));
            unsafe {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            APP.with(|a| a.set(std::ptr::null_mut()));
        }
    }
    }
}

/// Problems go to a small file, for bug reports. It never holds file names from the wheel.
pub fn log(text: &str) {
    use std::io::Write;
    eprintln!("{text}");
    let p = store::home().join("problems.txt");
    if p.metadata().is_ok_and(|m| m.len() > 200_000) {
        let _ = std::fs::remove_file(&p);
    }
    let _ = std::fs::create_dir_all(store::home());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{}  {}  {text}", gyre_tools::names::now(), env!("CARGO_PKG_VERSION"));
    }
}

/// The form for a problem, with what everybody is asked first already in it.
pub fn report() -> String {
    let of = |n: &str| shell::reg_machine(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", n).unwrap_or_default();
    let mut pc = vec![format!("Windows {} {} ({})", if crate::desk::windows_11() { 11 } else { 10 }, of("DisplayVersion"), of("CurrentBuild"))];
    pc.extend(gyre_tools::win::cards());
    format!("https://github.com/1nf3rn0TV/gyre/issues/new?template=problem.yml&version={}&pc={}", env!("CARGO_PKG_VERSION"), crate::rooms::workshop::escaped(&pc.join(", ")))
}

#[cfg(test)]
mod report_tests {
    #[test]
    fn a_report_starts_with_the_facts() {
        let r = super::report();
        assert!(r.contains(concat!("version=", env!("CARGO_PKG_VERSION"))) && r.contains("&pc=Windows%201"), "{r}");
        assert!(!r.contains(' ') && r.is_ascii());
    }
}
