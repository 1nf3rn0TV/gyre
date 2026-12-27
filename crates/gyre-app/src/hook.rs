//! From Clementine (MIT, Copyright (c) 2026 Tejas Lamba), see NOTICE.md. Gyre's changes: the wheel can be turned by
//! scrolling, clicks and keys are reported while it is open without a drag, the keys can be chosen, and shaking works too.
//!
//! Dedicated-thread low-level mouse & keyboard hooks (`WH_MOUSE_LL`, `WH_KEYBOARD_LL`).
//! Prevents UI rendering or modal dialogs from stalling OS input hooks, blocks key auto-repeat,
//! and forwards live cursor moves while the radial wheel is open.
use crate::keys::{self, Key};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU16, AtomicU32, AtomicUsize, Ordering::Relaxed};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const WM_APP_WHEEL_KEY: u32 = WM_APP + 1;
pub const WM_APP_DRAG_END: u32 = WM_APP + 2;
pub const WM_APP_ESC: u32 = WM_APP + 3;
pub const WM_APP_PRESS: u32 = WM_APP + 5;
pub const WM_APP_TURN: u32 = WM_APP + 6;
pub const WM_APP_TYPED: u32 = WM_APP + 7;

static TARGET: AtomicUsize = AtomicUsize::new(0);
static WHEEL_OPEN: AtomicBool = AtomicBool::new(false);
static LDOWN: AtomicBool = AtomicBool::new(false);
static LAST_VK: AtomicU16 = AtomicU16::new(0);
static DOWN_X: AtomicI32 = AtomicI32::new(0);
static DOWN_Y: AtomicI32 = AtomicI32::new(0);

/// The keys that open each wheel during a drag: Convert, Tools, Actions, Mine. What has to be held with it is in the
/// upper half, and 0 is no key.
static KEYS: [AtomicU32; 4] = [AtomicU32::new(VK_SHIFT as u32), AtomicU32::new(VK_CONTROL as u32), AtomicU32::new(VK_MENU as u32), AtomicU32::new(0)];
/// The wheel that a shake opens, counted from 1. 0 is none.
static SHAKE: AtomicU16 = AtomicU16::new(0);
/// Turning the mouse wheel during a drag opens it too.
static SCROLL: AtomicBool = AtomicBool::new(false);
/// The wheel stands open without a drag, so it hears the keyboard.
static TYPING: AtomicBool = AtomicBool::new(false);

pub fn keys(k: [Key; 4], shake: u16, scroll: bool) {
    KEYS.iter().zip(k).for_each(|(s, k)| s.store(k.vk as u32 | (k.mods as u32) << 16, Relaxed));
    SHAKE.store(shake, Relaxed);
    SCROLL.store(scroll, Relaxed);
}

pub fn set_typing(on: bool) {
    TYPING.store(on, Relaxed);
}

/// Back and forth a few times, quickly.
#[derive(Default)]
struct Shaken {
    /// Where the pointer last turned round, and which way it goes since.
    from: i32,
    way: i32,
    turns: Vec<u32>,
}

impl Shaken {
    fn feel(&mut self, x: i32, time: u32) -> bool {
        let by = x - self.from;
        if self.way == 0 || by.signum() == self.way {
            // still going the same way: the turning point moves along
            if self.way == 0 && by.abs() > 12 {
                self.way = by.signum();
            }
            if self.way != 0 {
                self.from = x;
            }
            return false;
        }
        if by.abs() > 34 {
            self.way = by.signum();
            self.from = x;
            self.turns.push(time);
            self.turns.retain(|t| time.wrapping_sub(*t) < 900);
            if self.turns.len() >= 4 {
                *self = Shaken::default();
                return true;
            }
        }
        false
    }
}

pub fn set_wheel_open(open: bool) {
    WHEEL_OPEN.store(open, Relaxed);
    if !open {
        LAST_VK.store(0, Relaxed);
    }
}

/// Where the left button went down. The window there is the one being dragged from.
pub fn down_at() -> (i32, i32) {
    (DOWN_X.load(Relaxed), DOWN_Y.load(Relaxed))
}

fn post(msg: u32, wp: usize, lp: isize) {
    let hwnd = TARGET.load(Relaxed);
    if hwnd != 0 {
        unsafe { PostMessageW(hwnd as _, msg, wp, lp) };
    }
}

fn canonical_vk(vk: u16) -> u16 {
    match vk {
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT => VK_SHIFT,
        VK_MENU | VK_LMENU | VK_RMENU => VK_MENU,
        VK_CONTROL | VK_LCONTROL | VK_RCONTROL => VK_CONTROL,
        VK_LWIN | VK_RWIN => VK_LWIN,
        _ => vk,
    }
}

fn mode_for(keys: [u32; 4], canon: u16, held: u8) -> Option<usize> {
    if canon == 0 { return None; }
    // several keys together say exactly what they want. One key alone also works while Explorer's own keys are held
    keys.iter().position(|k| *k >> 16 != 0 && *k as u16 == canon && (*k >> 16) as u8 == held).or_else(|| keys.iter().position(|k| *k == canon as u32))
}
fn mode_for_vk(canon: u16) -> Option<usize> {
    mode_for(std::array::from_fn(|i| KEYS[i].load(Relaxed)), canon, keys::held())
}

unsafe extern "system" fn mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let ms = &*(lp as *const MSLLHOOKSTRUCT);
        match wp as u32 {
            WM_MOUSEMOVE if SHAKE.load(Relaxed) > 0 && LDOWN.load(Relaxed) && !WHEEL_OPEN.load(Relaxed) => {
                thread_local!(static FELT: std::cell::RefCell<Shaken> = std::cell::RefCell::default());
                if FELT.with(|f| f.borrow_mut().feel(ms.pt.x, ms.time)) {
                    post(WM_APP_WHEEL_KEY, SHAKE.load(Relaxed).max(1) as usize - 1, 1);
                }
            }
            WM_LBUTTONDOWN => {
                LDOWN.store(true, Relaxed);
                DOWN_X.store(ms.pt.x, Relaxed);
                DOWN_Y.store(ms.pt.y, Relaxed);
                if WHEEL_OPEN.load(Relaxed) {
                    post(WM_APP_PRESS, ms.pt.x as isize as usize, ms.pt.y as isize);
                }
            }
            WM_RBUTTONDOWN => {
                if WHEEL_OPEN.load(Relaxed) {
                    post(WM_APP_ESC, 0, 0);
                }
            }
            WM_MOUSEWHEEL => {
                if WHEEL_OPEN.load(Relaxed) {
                    post(WM_APP_TURN, 0, (ms.mouseData >> 16) as i16 as isize);
                    return 1; // the window under the wheel must not scroll
                }
                if SCROLL.load(Relaxed) && LDOWN.load(Relaxed) {
                    post(WM_APP_WHEEL_KEY, 0, 1);
                }
            }
            WM_MBUTTONDOWN | WM_XBUTTONDOWN if LDOWN.load(Relaxed) || WHEEL_OPEN.load(Relaxed) => {
                let vk = if wp as u32 == WM_MBUTTONDOWN { VK_MBUTTON } else { VK_MBUTTON + (ms.mouseData >> 16) as u16 };
                if let Some(mode) = mode_for_vk(vk) {
                    post(WM_APP_WHEEL_KEY, mode, 0);
                }
            }
            WM_LBUTTONUP => {
                LDOWN.store(false, Relaxed);
                LAST_VK.store(0, Relaxed);
                if WHEEL_OPEN.load(Relaxed) {
                    post(WM_APP_DRAG_END, ms.pt.x as isize as usize, ms.pt.y as isize);
                }
            }
            _ => {}
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wp, lp)
}

/// Keys the open wheel takes for itself.
fn heard(vk: u16) -> bool {
    if !WHEEL_OPEN.load(Relaxed) {
        return false;
    }
    if !TYPING.load(Relaxed) {
        // during a drag the keyboard belongs to the drag, except for going to the next wheel and looking at the file
        return matches!(vk, VK_TAB | VK_SPACE) && mode_for_vk(vk).is_none();
    }
    let held = |k: u16| unsafe { GetAsyncKeyState(k as i32) } < 0;
    let free = !held(VK_CONTROL) && !held(VK_MENU) && !held(VK_LWIN) && !held(VK_RWIN);
    free && matches!(vk, VK_0..=VK_9 | VK_NUMPAD0..=VK_NUMPAD9 | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_RETURN | VK_SPACE | VK_TAB | VK_R)
}

unsafe extern "system" fn key_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let raw_vk = (*(lp as *const KBDLLHOOKSTRUCT)).vkCode as u16;
        let canon = canonical_vk(raw_vk);
        match wp as u32 {
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if raw_vk == VK_ESCAPE && WHEEL_OPEN.load(Relaxed) {
                    LAST_VK.store(0, Relaxed);
                    post(WM_APP_ESC, 0, 0);
                    if TYPING.load(Relaxed) {
                        return 1; // the window in front must not close as well
                    }
                } else if heard(raw_vk) {
                    post(WM_APP_TYPED, raw_vk as usize, 0);
                    return 1;
                } else if let Some(mode) = mode_for_vk(canon) {
                    // Ignore key auto-repeat while modifier is held down
                    if LAST_VK.swap(canon, Relaxed) != canon {
                        let lbutton_down = LDOWN.load(Relaxed)
                            || ((GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0);
                        if lbutton_down || WHEEL_OPEN.load(Relaxed) {
                            post(WM_APP_WHEEL_KEY, mode, 0);
                        }
                    }
                }
            }
            WM_KEYUP | WM_SYSKEYUP => {
                if heard(raw_vk) {
                    return 1;
                }
                if LAST_VK.load(Relaxed) == canon {
                    LAST_VK.store(0, Relaxed);
                }
            }
            _ => {}
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wp, lp)
}

/// Spawns a dedicated background thread with its own Win32 message loop for the low-level hooks.
pub fn install(target: usize) {
    TARGET.store(target, Relaxed);
    std::thread::Builder::new()
        .name("gyre-hooks".into())
        .spawn(|| unsafe {
            let h = GetModuleHandleW(std::ptr::null());
            let hk_m = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), h, 0);
            let hk_k = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), h, 0);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if !hk_m.is_null() {
                UnhookWindowsHookEx(hk_m);
            }
            if !hk_k.is_null() {
                UnhookWindowsHookEx(hk_k);
            }
        })
        .expect("spawn hook thread");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_together_come_before_one_alone() {
        let k = |t: &str| { let k = keys::read(t); k.vk as u32 | (k.mods as u32) << 16 };
        let all = [k("q"), k("ctrl+q"), k("mouse4"), k("none")];
        assert_eq!(mode_for(all, 0x51, 0), Some(0));
        assert_eq!(mode_for(all, 0x51, keys::CTRL), Some(1));
        assert_eq!(mode_for(all, 0x51, keys::SHIFT), Some(0), "Explorer's Shift may be held");
        assert_eq!(mode_for(all, 5, 0), Some(2));
        assert_eq!(mode_for(all, 0, 0), None);
        assert_eq!(mode_for([k("shift"), k("ctrl"), k("alt"), 0], 0x10, keys::SHIFT), Some(0));
    }

    #[test]
    fn a_shake_is_quick_and_goes_both_ways() {
        let play = |step: u32, xs: &[i32]| {
            let mut s = Shaken::default();
            xs.iter().enumerate().any(|(i, x)| s.feel(*x, 1000 + i as u32 * step))
        };
        let shake: Vec<i32> = (0..80).map(|i| 500 + ((i as f32 * 0.7).sin() * 60.0) as i32).collect();
        assert!(play(12, &shake));
        assert!(!play(90, &shake), "slowly back and forth is not a shake");
        assert!(!play(12, &(0..80).map(|i| i * 14).collect::<Vec<_>>()), "a long straight drag");
        assert!(!play(12, &(0..80).map(|i| 500 + i % 7).collect::<Vec<_>>()), "a trembling hand");
    }
}
