//! The running app: one hidden window for messages, the wheel, the cards and the studio, all on one thread.

use crate::card::Card;
use crate::compile;
use crate::drop_target as drops;
use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::overlay::{On, Overlay};
use crate::store::{self, Settings};
use crate::studio::{Heard, Studio};
use crate::text::Text;
use crate::{hook, shell};
use anyhow::{Context, Result};
use gyre_skin::Skin;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::{CreateMutexW, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::*;

const MAIN: PCWSTR = w!("GyreMain");
const WHEEL: PCWSTR = w!("GyreWheel");
const CARD: PCWSTR = w!("GyreCard");
/// Marks messages from a second Gyre: its files, or "show yourself".
const HELLO: usize = 0x67_79_72_65;
/// Explorer starts Gyre once per file. Files that arrive this close together belong together.
const TOGETHER: Duration = Duration::from_millis(180);

pub enum Event {
    Key(usize),
    Esc,
    Press((i32, i32)),
    Turn(isize),
    Up,
    Enter,
    Drop((i32, i32)),
    Leave,
    Files(Vec<PathBuf>),
    Show,
    TrayMenu,
    CardClick(isize),
    Studio(Heard),
    StudioClosed,
    Paused,
}

thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    /// The app, for the moments when Windows runs a loop of its own. Null while the app is already busy.
    static APP: Cell<*mut App> = const { Cell::new(std::ptr::null_mut()) };
}

pub fn send(e: Event) {
    EVENTS.with(|q| q.borrow_mut().push_back(e));
}

/// Keep drawing while the studio is being moved or resized.
pub fn while_moving() {
    let app = APP.with(|a| a.replace(std::ptr::null_mut()));
    if !app.is_null() {
        // SAFETY: the pointer is only here between two uses of the app in `run`, on this same thread
        unsafe { (*app).draw_studio() };
        APP.with(|a| a.set(app));
    }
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
    waiting: Vec<PathBuf>,
    waited: Option<Instant>,
}

unsafe extern "system" fn main_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = (wp.0 as i32, lp.0 as i32);
    match m {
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
                let files: Vec<PathBuf> = String::from_utf8_lossy(b).lines().map(PathBuf::from).filter(|p| p.exists()).collect();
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

/// Explorer says this when it restarts. Tray icons have to be added again.
fn taskbar_made() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

unsafe extern "system" fn quiet_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONUP => {
            send(Event::CardClick(h.0 as isize));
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
    Ok(unsafe { CreateWindowExW(ex, name, w!("Gyre"), WS_POPUP, 0, 0, 8, 8, None, None, Some(GetModuleHandleW(None)?.into()), None)? })
}

/// If Gyre is already running, hand it the files and say so.
pub fn hand_over(files: &[PathBuf]) -> bool {
    unsafe {
        let Ok(h) = FindWindowW(MAIN, None) else { return false };
        let text = files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join("\n") + "\n";
        let d = COPYDATASTRUCT { dwData: HELLO, cbData: text.len() as u32, lpData: text.as_ptr() as _ };
        // let the running Gyre come to the front
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 3000, None).0 != 0
    }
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
    let wanted = all.iter().find(|e| e.skin.id == settings.skin).map(|e| make(&e.skin));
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
    fn new() -> Result<App> {
        let gpu = Gpu::new()?;
        let mut settings = Settings::load();
        let dress = wear(&gpu, &mut settings)?;
        class(MAIN, Some(main_proc))?;
        class(WHEEL, Some(quiet_proc))?;
        class(CARD, Some(quiet_proc))?;
        let main = unsafe { CreateWindowExW(Default::default(), MAIN, w!("Gyre"), WS_POPUP, 0, 0, 0, 0, None, None, Some(GetModuleHandleW(None)?.into()), None)? };
        let overlay = Overlay::new(&gpu, floating(WHEEL)?)?;
        drops::register(main.0 as usize, overlay.hwnd.0 as usize).map_err(anyhow::Error::msg)?;
        hook::install(main.0 as usize);
        shell::tray(main, settings.paused);
        shell::follow_exe();
        Ok(App { gpu, text: Text::new()?, settings, dress, main, overlay, cards: vec![], studio: None, waiting: vec![], waited: None })
    }

    fn handle(&mut self, e: Event) -> Result<()> {
        match e {
            Event::Key(k) if !self.settings.paused => self.overlay.key(&self.gpu, &self.dress, k)?,
            Event::Key(_) => {}
            Event::Esc => self.overlay.escape(),
            Event::Press(p) => self.overlay.press(p),
            Event::Turn(by) => self.overlay.turn(by),
            Event::Up => self.overlay.released(),
            Event::Enter => {
                let files = drops::take();
                self.overlay.entered(&self.gpu, &self.dress, files);
            }
            Event::Drop(p) => self.overlay.choose(p),
            Event::Leave => self.overlay.left(),
            Event::Files(f) => {
                self.waiting.extend(f);
                self.waited = Some(Instant::now());
            }
            Event::Show => self.studio()?,
            Event::TrayMenu => match shell::tray_menu(self.main, self.settings.paused) {
                Some(shell::Pick::Open) => self.studio()?,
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
                Some(shell::Pick::Quit) => unsafe { DestroyWindow(self.main)? },
                None => {}
            },
            Event::Studio(h) => {
                if let Some(s) = &mut self.studio {
                    s.hear(h);
                }
            }
            Event::StudioClosed => {
                if let Some(s) = self.studio.take() {
                    let h = s.hwnd;
                    drop(s);
                    unsafe { DestroyWindow(h)? };
                }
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

    fn frame(&mut self, i: usize, wheel: bool) -> Result<()> {
        if wheel && i == 0 {
            if let Some(job) = self.overlay.frame(&self.gpu, &self.text, &self.dress)? {
                let h = floating(CARD)?;
                self.cards.push(Card::new(&self.gpu, h, job, self.cards.len())?);
            }
            return Ok(());
        }
        if i - wheel as usize == self.cards.len() {
            self.draw_studio();
            return Ok(());
        }
        if let Some(c) = self.cards.get_mut(i - wheel as usize) {
            c.frame(&self.gpu, &self.text, &self.dress)?;
            if c.gone {
                let c = self.cards.remove(i - wheel as usize);
                let h = c.hwnd;
                drop(c);
                unsafe { DestroyWindow(h)? };
            }
        }
        Ok(())
    }

    fn idle(&mut self) -> Result<()> {
        self.overlay.idle(&self.gpu);
        if self.waited.is_some_and(|t| t.elapsed() > TOGETHER) {
            self.waited = None;
            let files = std::mem::take(&mut self.waiting);
            self.overlay.open_for(&self.gpu, &self.dress, files)?;
        }
        Ok(())
    }
}

/// Run until quit. `files` come from the right click menu; `quiet` is a start with Windows.
pub fn run(files: Vec<PathBuf>, quiet: bool) -> Result<()> {
    if hand_over(&files) {
        return Ok(());
    }
    let _one = unsafe { CreateMutexW(None, true, w!("Local\\GyreOneAtATime"))? };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // the other one is still starting: give it a moment
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            if hand_over(&files) {
                return Ok(());
            }
        }
        return Ok(());
    }
    unsafe { OleInitialize(None)? };
    let mut app = App::new().context("Gyre could not start")?;
    if !files.is_empty() {
        send(Event::Files(files));
    } else if !quiet {
        send(Event::Show);
    }
    loop {
        while let Some(e) = EVENTS.with(|q| q.borrow_mut().pop_front()) {
            if let Err(e) = app.handle(e) {
                log(&format!("{e:#}"));
            }
        }
        if let Err(e) = app.idle() {
            log(&format!("{e:#}"));
        }
        let wheel = app.overlay.ready();
        let studio = app.studio.as_ref().filter(|s| s.visible()).map(|s| s.surface.ready);
        let ready: Vec<HANDLE> = wheel.into_iter().chain(app.cards.iter().map(|c| c.surface.ready)).chain(studio).collect();
        let pause = if matches!(app.overlay.on, On::Armed(_)) || app.waited.is_some() { 15 } else if ready.is_empty() { INFINITE } else { 1000 };
        let r = unsafe { MsgWaitForMultipleObjectsEx(Some(&ready), pause, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        let i = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
        if i < ready.len() {
            if let Err(e) = app.frame(i, wheel.is_some()) {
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
        let here: *mut App = &mut app;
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
        let _ = writeln!(f, "{text}");
    }
}
