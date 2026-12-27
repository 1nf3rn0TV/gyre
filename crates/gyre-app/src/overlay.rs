//! The wheel on the desktop: a window that is only there while something is dragged.

use crate::gpu::{Behind, Gpu};
use crate::jobs::{self, Job, Why};
use crate::look::{draw, Dressed, Look};
use crate::surface::Surface;
use crate::text::Text;
use crate::words::tr;
use crate::{desk, hook, sound};
use anyhow::Result;
use gyre_tools::kind::kind_of;
use gyre_tools::menu::{self, Page, Slice};
use gyre_wheel::{Phase, Wheel};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::ID3D11ShaderResourceView;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows::Win32::UI::WindowsAndMessaging::*;

/// How far the window reaches past the wheel, so light and shadow have room to fade.
const REACH: f32 = 2.08;
/// How far the outer ring reaches.
const EDGE: f32 = 1.64;
/// Windows normally reports a drag within a few milliseconds of the pointer moving over a new window.
const NO_FILES: Duration = Duration::from_millis(180);
/// Work that takes longer than this moves to a card in the corner.
const TOO_LONG: f32 = 1.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum On {
    Hidden,
    /// Shown but empty, waiting to hear what is being dragged.
    Armed(Instant),
    Open,
}

/// Things that only become files once a slice is picked.
#[derive(Default)]
pub enum Later {
    #[default]
    Nothing,
    /// The other app hands them over when they are let go.
    Dropped,
    Copied(desk::Clip),
}

/// What was picked last for each kind of file, for doing it again.
static AGAIN: Mutex<Vec<(&str, Slice)>> = Mutex::new(Vec::new());

pub struct Overlay {
    pub hwnd: HWND,
    surface: Surface,
    pub on: On,
    wheel: Wheel,
    page: usize,
    /// The wheels that have something for these files.
    pages: Vec<usize>,
    files: Vec<PathBuf>,
    later: Later,
    /// How much it is, in words.
    weight: String,
    slices: Vec<Slice>,
    labels: Vec<String>,
    ring: Vec<String>,
    /// The slice and choice that made the last tick.
    felt: (Option<usize>, Option<usize>),
    centre: (i32, i32),
    start: (i32, i32),
    radius: f32,
    scale: f32,
    picture: Option<ID3D11ShaderResourceView>,
    /// Opened without a drag: slices are clicked.
    click: bool,
    time: f32,
    last: Instant,
    job: Option<Arc<Job>>,
    note: (String, String),
    /// The button went up but no drop has arrived yet.
    up: Option<Instant>,
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// The usable part of the screen a point is on, and its scale.
pub fn screen_at(p: (i32, i32)) -> (RECT, f32) {
    unsafe {
        let m = MonitorFromPoint(POINT { x: p.0, y: p.1 }, MONITOR_DEFAULTTONEAREST);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        (i.rcWork, dx as f32 / 96.0)
    }
}

/// What is on the screen in this square, for the glass to bend.
pub fn grab(x: i32, y: i32, side: i32) -> Result<Vec<u8>> {
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let head = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let made = CreateDIBSection(Some(dc), &head, DIB_RGB_COLORS, &mut bits, None, 0);
        let out = made.map(|b| {
            let old = SelectObject(dc, b.into());
            let _ = BitBlt(dc, 0, 0, side, side, Some(screen), x, y, SRCCOPY);
            let _ = GdiFlush();
            let v = std::slice::from_raw_parts(bits as *const u8, (side * side * 4) as usize).to_vec();
            SelectObject(dc, old);
            let _ = DeleteObject(b.into());
            v
        });
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        Ok(out?)
    }
}

/// Is a drag and drop really running? While one is, Windows' drag code holds the mouse for the source app
/// through a hidden window with a fixed class name. Holding Shift while drawing or playing has no such window.
fn drag_is_running() -> bool {
    #[cfg(debug_assertions)]
    if std::env::var_os("GYRE_TEST_DRAG").is_some() {
        return true;
    }
    let (x, y) = hook::down_at();
    let from = unsafe { GetWindowThreadProcessId(WindowFromPoint(POINT { x, y }), None) };
    // the window the drag started in, or else the one in front
    (from != 0 && drags(from)) || drags(0)
}

fn drags(thread: u32) -> bool {
    unsafe {
        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        if GetGUIThreadInfo(thread, &mut g).is_err() || g.hwndCapture.is_invalid() {
            return false;
        }
        class_of(g.hwndCapture).eq_ignore_ascii_case("CLIPBRDWNDCLASS")
    }
}

pub fn class_of(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}

fn busy_screen() -> bool {
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| [QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE, QUNS_BUSY].contains(&s))
}

pub fn no_motion() -> bool {
    let mut on = BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), Default::default()) };
    !on.as_bool()
}
use windows::core::BOOL;

impl Overlay {
    pub fn new(gpu: &Gpu, hwnd: HWND) -> Result<Overlay> {
        Ok(Overlay {
            hwnd,
            surface: Surface::new(gpu, hwnd, 8, 8)?,
            on: On::Hidden,
            wheel: Wheel::new(8, 0.0),
            page: 0,
            pages: vec![],
            files: vec![],
            later: Later::Nothing,
            weight: String::new(),
            slices: vec![],
            labels: vec![],
            ring: vec![],
            felt: (None, None),
            centre: (0, 0),
            start: (0, 0),
            radius: 200.0,
            scale: 1.0,
            picture: None,
            click: false,
            time: 0.0,
            last: Instant::now(),
            job: None,
            note: Default::default(),
            up: None,
        })
    }

    pub fn ready(&self) -> Option<HANDLE> {
        (self.on == On::Open).then_some(self.surface.ready)
    }

    /// Put an empty window under the pointer and wait to hear what is being dragged.
    pub fn arm(&mut self, gpu: &Gpu, dress: &Dressed, page: usize) -> Result<()> {
        let p = cursor();
        let (area, scale) = screen_at(p);
        let radius = dress.skin.number("size") * scale;
        let half = (radius * REACH).ceil() as i32;
        // the whole wheel stays on this screen, with its outer ring
        let edge = (radius * EDGE) as i32;
        let keep = |v: i32, lo: i32, hi: i32| if hi - lo < edge * 2 { (lo + hi) / 2 } else { v.clamp(lo + edge, hi - edge) };
        self.centre = (keep(p.0, area.left, area.right), keep(p.1, area.top, area.bottom));
        (self.start, self.radius, self.scale, self.page) = (p, radius, scale, page);
        let (x, y) = (self.centre.0 - half, self.centre.1 - half);
        self.surface.resize(gpu, half as u32 * 2, half as u32 * 2)?;
        self.picture = grab(x, y, half * 2).and_then(|b| gpu.picture(&b, half as u32 * 2, half as u32 * 2)).ok();
        self.blank(gpu)?;
        unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, half * 2, half * 2, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOCOPYBITS)? };
        self.on = On::Armed(Instant::now());
        self.up = None;
        Ok(())
    }

    /// A key was pressed during a drag, or the file was shaken.
    pub fn key(&mut self, gpu: &Gpu, dress: &Dressed, page: usize) -> Result<()> {
        match self.on {
            On::Open if self.wheel.phase == Phase::Open => self.turn_to(page),
            On::Hidden if !busy_screen() && drag_is_running() => {
                self.click = false;
                self.arm(gpu, dress, page)?;
                nudge();
            }
            _ => {}
        }
        Ok(())
    }

    /// Opened from the right click menu, the hotkey or a window of Gyre.
    pub fn open_for(&mut self, gpu: &Gpu, dress: &Dressed, files: Vec<PathBuf>, later: Later) -> Result<()> {
        if self.on != On::Hidden {
            self.hide(gpu);
        }
        self.arm(gpu, dress, 0)?;
        self.click = true;
        self.open(dress, files, later);
        Ok(())
    }

    /// Windows told us which files are being dragged.
    pub fn entered(&mut self, gpu: &Gpu, dress: &Dressed, files: Vec<PathBuf>, later: Later) {
        if matches!(self.on, On::Armed(_)) {
            if files.is_empty() {
                self.hide(gpu);
            } else {
                self.open(dress, files, later);
            }
        }
    }

    fn open(&mut self, dress: &Dressed, files: Vec<PathBuf>, later: Later) {
        self.pages = (0..Page::ALL.len()).filter(|i| !menu::wheel(Page::ALL[*i], &files).is_empty()).collect();
        let bytes: u64 = files.iter().filter_map(|f| f.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum();
        self.weight = if bytes > 0 { gyre_tools::size(bytes) } else { String::new() };
        (self.files, self.later) = (files, later);
        self.wheel = Wheel::new(0, dress.skin.shape.twist);
        self.wheel.hold = true;
        self.wheel.still = no_motion();
        self.job = None;
        self.note = Default::default();
        let page = (0..4).map(|i| (self.page + i) % 4).find(|p| self.pages.contains(p)).unwrap_or(2);
        self.show(page);
        self.wheel.open = Default::default();
        self.last = Instant::now();
        self.on = On::Open;
        hook::set_typing(self.click);
        hook::set_wheel_open(true);
        sound::play(sound::Tone::Open);
    }

    fn show(&mut self, page: usize) {
        self.page = page;
        self.slices = menu::wheel(Page::ALL[page], &self.files);
        self.labels = self.slices.iter().map(|s| tr(&s.label).into_owned()).collect();
        self.wheel.switch(self.slices.len());
        self.wheel.offer(self.slices.iter().map(|s| s.subs.len()));
        self.ring.clear();
        self.felt = (None, None);
    }

    fn picking(&self) -> bool {
        self.on == On::Open && self.wheel.phase == Phase::Open
    }

    /// Change to another wheel, if it has anything for these files.
    pub fn turn_to(&mut self, page: usize) {
        if self.picking() && page != self.page && self.pages.contains(&page) {
            self.show(page);
        }
    }

    pub fn turn(&mut self, by: isize) {
        if let Some(at) = self.pages.iter().position(|p| *p == self.page) {
            let n = self.pages.len();
            self.turn_to(self.pages[if by < 0 { at + 1 } else { at + n - 1 } % n]);
        }
    }

    fn local(&self, p: (i32, i32)) -> (f32, f32) {
        ((p.0 - self.centre.0) as f32 / self.radius, -(p.1 - self.centre.1) as f32 / self.radius)
    }

    fn moved(&mut self, p: (i32, i32)) {
        let far = ((p.0 - self.start.0) as f32).hypot((p.1 - self.start.1) as f32);
        if far > 12.0 * self.scale {
            self.wheel.hold = false;
        }
    }

    /// The slice, or the choice on its ring, that is picked now.
    fn picked(&self) -> Option<&Slice> {
        let s = self.slices.get(self.wheel.picked?)?;
        Some(self.wheel.fan.picked.filter(|_| self.wheel.fan.of == self.wheel.picked).and_then(|i| s.subs.get(i)).unwrap_or(s))
    }

    /// Files were let go, or a slice was clicked. Gives what to do with which files.
    pub fn choose(&mut self, p: (i32, i32)) -> Option<(Slice, Vec<PathBuf>)> {
        self.up = None;
        if !self.picking() {
            return None;
        }
        self.moved(p);
        let (x, y) = self.local(p);
        self.wheel.point(x, y);
        self.take()
    }

    fn take(&mut self) -> Option<(Slice, Vec<PathBuf>)> {
        let Some(slice) = self.picked().cloned() else {
            self.close();
            return None;
        };
        // what had no file until now gets one
        let files = match std::mem::take(&mut self.later) {
            Later::Nothing => Ok(self.files.clone()),
            Later::Dropped => crate::drop_target::keep(),
            Later::Copied(desk::Clip::Picture(i)) => desk::keep_picture(&i).map(|f| vec![f]),
            Later::Copied(desk::Clip::Text(t)) => desk::keep_text(&t).map(|f| vec![f]),
            Later::Copied(desk::Clip::Files(f)) => Ok(f),
        };
        match files {
            Ok(files) => {
                let kind = menu::key(kind_of(&files[0]));
                let mut a = AGAIN.lock().unwrap_or_else(|e| e.into_inner());
                a.retain(|x| x.0 != kind);
                a.push((kind, slice.clone()));
                Some((slice, files))
            }
            Err(e) => {
                self.fail(jobs::plain(&e));
                None
            }
        }
    }

    /// The wheel stands open without a drag and a key was pressed.
    pub fn typed(&mut self, vk: u16) -> Option<(Slice, Vec<PathBuf>)> {
        if !self.picking() {
            return None;
        }
        let (x, y) = self.local(cursor());
        match VIRTUAL_KEY(vk) {
            VK_TAB => {
                let back = unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0;
                self.turn(if back { 1 } else { -1 });
            }
            _ if !self.click => {}
            VK_LEFT => self.wheel.walk(-1, 0, x, y),
            VK_RIGHT => self.wheel.walk(1, 0, x, y),
            VK_UP => self.wheel.walk(0, 1, x, y),
            VK_DOWN => self.wheel.walk(0, -1, x, y),
            VK_RETURN if self.wheel.picked.is_some() => return self.take(),
            VK_SPACE => {
                if let (Later::Nothing, Some(f)) = (&self.later, self.files.first()) {
                    let show = Slice { label: "Preview".into(), says: "preview".into(), recipe: "float".into(), subs: vec![] };
                    return Some((show, vec![f.clone()]));
                }
            }
            VK_R => {
                let kind = menu::key(kind_of(self.files.first()?));
                let last = AGAIN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|a| a.0 == kind).map(|a| a.1.clone());
                if let Some(s) = last {
                    self.slices = vec![s];
                    (self.wheel.picked, self.wheel.fan.picked) = (Some(0), None);
                    return self.take();
                }
            }
            _ => {
                let n = if (VK_NUMPAD0.0..=VK_NUMPAD9.0).contains(&vk) { vk - VK_NUMPAD0.0 } else { vk.wrapping_sub(VK_0.0) };
                let i = if n == 0 { 9 } else { n as usize - 1 };
                if n < 10 && i < self.slices.len() {
                    self.wheel.set_keyed(i, None, x, y);
                    return self.take();
                }
            }
        }
        None
    }

    /// Show how far this work is.
    pub fn work(&mut self, job: Arc<Job>) {
        self.note = (job.title.clone(), job.says.clone());
        self.job = Some(job);
        self.wheel.begin(Phase::Working);
    }

    pub fn done(&mut self, title: &str, note: &str) {
        self.note = (title.into(), note.into());
        self.wheel.begin(Phase::Done);
    }

    pub fn fail(&mut self, why: String) {
        self.note = ("Not done".into(), why);
        self.wheel.begin(Phase::Failed);
    }

    pub fn press(&mut self, p: (i32, i32)) -> Option<(Slice, Vec<PathBuf>)> {
        if self.click && self.on == On::Open {
            if self.wheel.phase == Phase::Open {
                return self.choose(p);
            } else if self.wheel.phase != Phase::Working {
                self.close();
            }
        }
        None
    }

    pub fn released(&mut self) {
        if !self.click && self.picking() {
            self.up = Some(Instant::now());
        }
    }

    pub fn left(&mut self) {
        if !self.click && self.picking() {
            self.close();
        }
    }

    pub fn escape(&mut self) {
        if self.on == On::Open {
            if let (Some(j), Phase::Working) = (&self.job, self.wheel.phase) {
                j.cancel.cancel();
            }
            self.job = None;
            self.close();
        }
    }

    pub fn close(&mut self) {
        if self.on == On::Open {
            self.wheel.begin(Phase::Closing);
            hook::set_wheel_open(false);
        }
    }

    fn blank(&mut self, gpu: &Gpu) -> Result<()> {
        gpu.clear(self.surface.canvas(gpu)?, [0.0; 4]);
        self.surface.present()
    }

    pub fn hide(&mut self, gpu: &Gpu) {
        let _ = self.blank(gpu);
        let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        self.on = On::Hidden;
        self.picture = None;
        self.files.clear();
        self.later = Later::Nothing;
        hook::set_wheel_open(false);
    }

    /// Time that passes without a frame being drawn.
    pub fn idle(&mut self, gpu: &Gpu) {
        if matches!(self.on, On::Armed(t) if t.elapsed() > NO_FILES) {
            self.hide(gpu);
        }
    }

    /// Draw one frame. Returns work that takes long, or that needs something first, for a card in the corner.
    pub fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<Option<Arc<Job>>> {
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.time += dt.min(0.1) * dress.skin.number("speed");
        let p = cursor();
        self.moved(p);
        let (x, y) = self.local(p);
        if self.up.is_some_and(|t| t.elapsed().as_millis() > 60) {
            self.up = None;
            self.close();
        }
        let mut long = None;
        match self.wheel.phase {
            Phase::Working => {
                if let Some(job) = &self.job {
                    let (f, end) = job.look(|s| (s.fraction, s.end.clone()));
                    self.wheel.goal = f;
                    // always let the ring be seen moving, even when the work took no time
                    match end {
                        Some(e) if self.wheel.age() > 0.22 => {
                            let job = self.job.take();
                            match e {
                                Ok(d) => self.done(&d.title, &d.note),
                                Err(Why::Cancelled) => self.close(),
                                Err(Why::Missing(_) | Why::Locked) => {
                                    long = job;
                                    self.close();
                                }
                                Err(w) => self.fail(w.words()),
                            }
                        }
                        None if self.wheel.age() > TOO_LONG => {
                            long = self.job.take();
                            self.close();
                        }
                        _ => {}
                    }
                }
            }
            Phase::Done if self.wheel.age() > 0.95 => self.close(),
            Phase::Failed if self.wheel.age() > 2.8 => self.close(),
            _ => {}
        }
        self.wheel.step(dt, x, y);
        if self.wheel.gone() {
            self.hide(gpu);
            return Ok(long);
        }
        if self.wheel.phase == Phase::Open {
            let now = (self.wheel.picked, self.wheel.fan.picked);
            if now != self.felt && now.0.is_some() {
                sound::play(sound::Tone::Tick);
            }
            self.felt = now;
        }
        match self.wheel.fan.of.and_then(|i| self.slices.get(i)) {
            Some(s) if self.ring.len() != s.subs.len() || s.subs.iter().zip(&self.ring).any(|(s, r)| tr(&s.label) != *r) => {
                self.ring = s.subs.iter().map(|s| tr(&s.label).into_owned()).collect();
            }
            _ => {}
        }
        let name = tr(&jobs::title(&self.files)).into_owned();
        let page = tr(Page::ALL[self.page].name());
        let (bold, plain) = match self.wheel.phase {
            Phase::Open => (name, match self.picked() {
                Some(s) => tr(&s.says).into_owned(),
                None if self.weight.is_empty() => page.into_owned(),
                None => format!("{page}, {}", self.weight),
            }),
            _ => (tr(&self.note.0).into_owned(), tr(&self.note.1).into_owned()),
        };
        let dots = self.pages.iter().position(|p| *p == self.page).filter(|_| self.wheel.phase == Phase::Open).map(|i| (i, self.pages.len()));
        let c = self.surface.canvas(gpu)?;
        gpu.clear(c, [0.0; 4]);
        let half = c.size.0 as f32 / 2.0;
        draw(gpu, text, c, &Look {
            dress,
            wheel: &self.wheel,
            labels: &self.labels,
            ring: &self.ring,
            page: dots,
            centre: (&bold, &plain),
            at: (half, half),
            radius: self.radius,
            time: self.time,
            behind: Behind::Desktop,
            picture: self.picture.as_ref(),
            only: None,
        })?;
        self.surface.present()?;
        Ok(long)
    }
}

/// Move the pointer one pixel and back, so Windows looks again at which window is under the drag.
fn nudge() {
    let go = |dx| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dwFlags: MOUSEEVENTF_MOVE, ..Default::default() } },
    };
    unsafe { SendInput(&[go(1), go(-1)], size_of::<INPUT>() as i32) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::{implement, HRESULT};
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::*;
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName};

    #[implement(IDropSource)]
    struct Source {
        started: Instant,
        /// Let go after this long.
        end: Duration,
        /// Really drop, and only when Gyre's own wheel is under the pointer.
        drop: bool,
    }
    impl IDropSource_Impl for Source_Impl {
        fn QueryContinueDrag(&self, _: BOOL, _: MODIFIERKEYS_FLAGS) -> HRESULT {
            if self.started.elapsed() < self.end {
                return S_OK;
            }
            let (x, y) = cursor();
            let over = class_of(unsafe { WindowFromPoint(POINT { x, y }) });
            if self.drop && over == "GyreWheel" { DRAGDROP_S_DROP } else { DRAGDROP_S_CANCEL }
        }
        fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }

    fn data(file: &std::path::Path) -> IDataObject {
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(crate::text::Wide::new(file).ptr(), None) }.unwrap();
        unsafe { item.BindToHandler(None, &BHID_DataObject) }.unwrap()
    }

    fn drag(file: PathBuf, end: Duration, drop: bool) -> (u32, std::thread::JoinHandle<(HRESULT, DROPEFFECT)>) {
        let (tell, told) = std::sync::mpsc::channel();
        let t = std::thread::spawn(move || unsafe {
            OleInitialize(None).unwrap();
            tell.send(GetCurrentThreadId()).unwrap();
            let source: IDropSource = Source { started: Instant::now(), end, drop }.into();
            let mut eff = DROPEFFECT_NONE;
            let r = DoDragDrop(&data(&file), &source, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK, &mut eff);
            (r, eff)
        });
        (told.recv().unwrap(), t)
    }

    /// A drag only looks around when a mouse message comes in. This program is not in front, so it gets none by itself.
    fn keep_going(thread: u32, t: &std::thread::JoinHandle<(HRESULT, DROPEFFECT)>, most: Duration) {
        let t0 = Instant::now();
        while !t.is_finished() {
            assert!(t0.elapsed() < most, "the drag never ended");
            let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            if unsafe { GetGUIThreadInfo(thread, &mut g) }.is_ok() && !g.hwndCapture.is_invalid() {
                let (x, y) = cursor();
                let mut p = POINT { x, y };
                let _ = unsafe { ScreenToClient(g.hwndCapture, &mut p) };
                let at = (p.x as u16 as isize) | ((p.y as u16 as isize) << 16);
                let _ = unsafe { PostMessageW(Some(g.hwndCapture), WM_MOUSEMOVE, WPARAM(1), LPARAM(at)) };
            }
            std::thread::sleep(Duration::from_millis(12));
        }
    }

    /// There is one mouse pointer, so real drags take turns.
    static POINTER: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn a_running_drag_is_recognised() {
        let _turn = POINTER.lock().unwrap_or_else(|e| e.into_inner());
        let f = std::env::temp_dir().join(format!("gyre-drag-{}.txt", std::process::id()));
        std::fs::write(&f, "x").unwrap();
        assert!(!drags(unsafe { GetCurrentThreadId() }));
        let (thread, t) = drag(f.clone(), Duration::from_millis(250), false);
        let t0 = Instant::now();
        let mut seen = false;
        while t0.elapsed().as_millis() < 240 && !seen {
            seen = drags(thread);
            std::thread::sleep(Duration::from_millis(5));
        }
        keep_going(thread, &t, Duration::from_secs(3));
        let (r, _) = t.join().unwrap();
        std::fs::remove_file(f).unwrap();
        assert!(seen, "the drag was not seen");
        assert_eq!(r, DRAGDROP_S_CANCEL);
    }

    /// A window like the wheel's, but 8 pixels wide, gets a real drag from another thread.
    #[test]
    fn dragged_files_arrive_at_the_window() {
        use crate::drop_target as drops;
        use windows::core::w;
        unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if m == WM_NCHITTEST { LRESULT(HTCLIENT as isize) } else { DefWindowProcW(h, m, wp, lp) }
        }
        let _turn = POINTER.lock().unwrap_or_else(|e| e.into_inner());
        let f = std::env::temp_dir().join(format!("gyre drop {}.txt", std::process::id()));
        std::fs::write(&f, "x").unwrap();
        unsafe {
            OleInitialize(None).unwrap();
            crate::app::class(w!("GyreWheel"), Some(proc)).unwrap();
            let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
            let (x, y) = cursor();
            let h = CreateWindowExW(ex, w!("GyreWheel"), None, WS_POPUP, x - 4, y - 4, 8, 8, None, None, None, None).unwrap();
            drops::register(h.0 as usize, h.0 as usize).unwrap();
            SetWindowPos(h, Some(HWND_TOPMOST), x - 4, y - 4, 8, 8, SWP_NOACTIVATE | SWP_SHOWWINDOW).unwrap();
            let (thread, t) = drag(f.clone(), Duration::from_millis(350), true);
            let pusher = std::thread::spawn(move || {
                keep_going(thread, &t, Duration::from_secs(3));
                t.join().unwrap()
            });
            let (mut got, mut files, mut m, t0) = (vec![], vec![], MSG::default(), Instant::now());
            while (!pusher.is_finished() || PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE).as_bool()) && t0.elapsed().as_secs() < 4 {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if (WM_APP + 10..WM_APP + 14).contains(&m.message) {
                        got.push(m.message - WM_APP);
                        if m.message == drops::WM_APP_ENTER {
                            files = drops::now().paths;
                        }
                    }
                    DispatchMessageW(&m);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            let end = pusher.join().unwrap();
            let _ = DestroyWindow(h);
            // Windows may hand over the long form of a short folder name such as RUNNER~1
            let full = |p: &PathBuf| std::fs::canonicalize(p).unwrap();
            let (files, f_full) = (files.iter().map(full).collect::<Vec<_>>(), full(&f));
            std::fs::remove_file(&f).unwrap();
            if cursor() != (x, y) {
                eprintln!("skipped: someone is using the mouse, so this run says nothing");
                return;
            }
            assert_eq!((got, files), (vec![10, 12], vec![f_full]));
            assert_eq!(end, (DRAGDROP_S_DROP, DROPEFFECT_COPY), "a move would make the source delete its file");
        }
    }

    /// Drives a running Gyre with a real drag. Started by hand: it moves the pointer for two seconds.
    /// GYRE_DRAG_FILE is the file, GYRE_DRAG_KEY the wheel, GYRE_DRAG_TO the direction as "x,y".
    #[test]
    #[ignore]
    fn drag_onto_a_running_gyre() {
        let file = PathBuf::from(std::env::var("GYRE_DRAG_FILE").unwrap());
        let get = |n: &str, d: &str| std::env::var(n).unwrap_or(d.into());
        let key: usize = get("GYRE_DRAG_KEY", "0").parse().unwrap();
        let to: Vec<i32> = get("GYRE_DRAG_TO", "0,-120").split(',').map(|v| v.parse().unwrap()).collect();
        let main = unsafe { FindWindowW(windows::core::w!("GyreMain"), None) }.expect("Gyre is not running");
        let (thread, t) = drag(file, Duration::from_millis(1500), true);
        let home = cursor();
        let moves = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(900));
            for i in 1..=15 {
                let _ = unsafe { SetCursorPos(home.0 + to[0] * i / 15, home.1 + to[1] * i / 15) };
                std::thread::sleep(Duration::from_millis(12));
            }
        });
        std::thread::sleep(Duration::from_millis(100));
        unsafe { PostMessageW(Some(main), hook::WM_APP_WHEEL_KEY, WPARAM(key), LPARAM(0)) }.unwrap();
        keep_going(thread, &t, Duration::from_secs(5));
        moves.join().unwrap();
        let (r, eff) = t.join().unwrap();
        let _ = unsafe { SetCursorPos(home.0, home.1) };
        println!("drag ended: {r:?} {eff:?}");
        assert_eq!(r, DRAGDROP_S_DROP);
        assert_eq!(eff, DROPEFFECT_COPY, "Gyre must never report a move, or the source deletes its file");
    }
}
