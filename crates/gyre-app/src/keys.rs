//! Keys as people write them: "ctrl+alt+space", "f8", "mouse4".

use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub const SHIFT: u8 = 1;
pub const CTRL: u8 = 2;
pub const ALT: u8 = 4;
pub const WIN: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Key {
    /// 0 is no key.
    pub vk: u16,
    pub mods: u8,
}

const MODS: [(u8, &str, &str); 4] = [(CTRL, "ctrl", "Ctrl"), (ALT, "alt", "Alt"), (SHIFT, "shift", "Shift"), (WIN, "win", "Windows")];
const NAMES: &[(u16, &str, &str)] = &[
    (0x10, "shift", "Shift"), (0x11, "ctrl", "Ctrl"), (0x12, "alt", "Alt"), (0x5B, "win", "Windows"),
    (0x20, "space", "Space"), (0x09, "tab", "Tab"), (0x0D, "enter", "Enter"), (0x14, "caps", "Caps Lock"),
    (0x2D, "insert", "Insert"), (0x2E, "delete", "Delete"), (0x24, "home", "Home"), (0x23, "end", "End"), (0x21, "pageup", "Page Up"), (0x22, "pagedown", "Page Down"),
    (0x25, "left", "Left"), (0x26, "up", "Up"), (0x27, "right", "Right"), (0x28, "down", "Down"), (0x13, "pause", "Pause"),
    (0x04, "mouse3", "Middle mouse button"), (0x05, "mouse4", "Mouse button 4"), (0x06, "mouse5", "Mouse button 5"),
];

/// Left and right Shift are both Shift.
pub fn plain(vk: u16) -> u16 {
    match vk { 0xA0 | 0xA1 => 0x10, 0xA2 | 0xA3 => 0x11, 0xA4 | 0xA5 => 0x12, 0x5C => 0x5B, v => v }
}

fn mod_of(vk: u16) -> u8 {
    match plain(vk) { 0x10 => SHIFT, 0x11 => CTRL, 0x12 => ALT, 0x5B => WIN, _ => 0 }
}

pub fn read(t: &str) -> Key {
    let mut k = Key::default();
    let parts: Vec<&str> = t.split('+').map(str::trim).collect();
    let Some((last, before)) = parts.split_last() else { return k };
    for p in before { k.mods |= MODS.iter().find(|m| m.1 == *p).map_or(0, |m| m.0); }
    k.vk = NAMES.iter().find(|n| n.1 == *last).map(|n| n.0).unwrap_or_else(|| {
        let b = last.as_bytes();
        match b {
            [c] if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u16,
            [b'f', ..] if last[1..].parse::<u16>().is_ok_and(|n| (1..=24).contains(&n)) => 0x6F + last[1..].parse::<u16>().unwrap_or(1),
            _ => last.strip_prefix("key").and_then(|n| n.parse().ok()).filter(|n| (1..255).contains(n)).unwrap_or(0),
        }
    });
    if k.vk == 0 { Key::default() } else { k }
}

pub fn write(k: Key) -> String {
    if k.vk == 0 { return "none".into(); }
    let own = match k.vk {
        v if NAMES.iter().any(|n| n.0 == v) => NAMES.iter().find(|n| n.0 == v).map_or(String::new(), |n| n.1.into()),
        v @ (0x30..=0x39 | 0x41..=0x5A) => (v as u8 as char).to_ascii_lowercase().to_string(),
        v @ 0x70..=0x87 => format!("f{}", v - 0x6F),
        v => format!("key{v}"),
    };
    MODS.iter().filter(|m| k.mods & m.0 != 0).map(|m| m.1.to_string()).chain([own]).collect::<Vec<_>>().join("+")
}

/// For reading: "Ctrl + Alt + Space".
pub fn show(k: Key) -> String {
    if k.vk == 0 { return "None".into(); }
    let own = match k.vk {
        v if NAMES.iter().any(|n| n.0 == v) => NAMES.iter().find(|n| n.0 == v).map_or(String::new(), |n| n.2.into()),
        v @ (0x30..=0x39 | 0x41..=0x5A) => (v as u8 as char).to_string(),
        v @ 0x70..=0x87 => format!("F{}", v - 0x6F),
        v => {
            // the keyboard knows what is printed on it
            let mut b = [0u16; 40];
            let n = unsafe { GetKeyNameTextW((MapVirtualKeyW(v as u32, MAPVK_VK_TO_VSC) << 16) as i32, &mut b) };
            if n > 0 { String::from_utf16_lossy(&b[..n as usize]) } else { format!("Key {v}") }
        }
    };
    MODS.iter().filter(|m| k.mods & m.0 != 0).map(|m| m.2.to_string()).chain([own]).collect::<Vec<_>>().join(" + ")
}

pub fn held() -> u8 {
    let on = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
    let mut m = 0;
    if on(VK_SHIFT) { m |= SHIFT; }
    if on(VK_CONTROL) { m |= CTRL; }
    if on(VK_MENU) { m |= ALT; }
    if on(VK_LWIN) || on(VK_RWIN) { m |= WIN; }
    m
}

/// Listens until somebody has pressed what they want.
#[derive(Default, Debug)]
pub struct Catch {
    /// Shift, Ctrl and such that went down, in case nothing follows.
    alone: Option<u16>,
    more: bool,
}

impl Catch {
    /// `pressed` went down since the last look, `held` is down now. `anywhere` is for shortcuts that work in every app:
    /// a bare letter would be lost for typing there, and Shift alone is no shortcut.
    pub fn look(&mut self, pressed: &[u16], held: u8, anywhere: bool) -> Option<Key> {
        for vk in pressed.iter().map(|v| plain(*v)) {
            if mod_of(vk) != 0 {
                self.more = self.alone.is_some_and(|a| a != vk) || self.more;
                self.alone = Some(vk);
                continue;
            }
            let k = Key { vk, mods: held };
            let whole = !anywhere || held & !SHIFT != 0 || (0x70..=0x87).contains(&vk) || matches!(vk, 0x13 | 0x2D);
            if whole && !(anywhere && (4..=6).contains(&vk)) { return Some(k); }
        }
        // it was let go again, so it was meant by itself
        if held == 0 {
            let (a, more) = (self.alone.take(), std::mem::take(&mut self.more));
            if let Some(vk) = a.filter(|_| !more && !anywhere) { return Some(Key { vk, mods: 0 }); }
        }
        None
    }
}

/// Ask Windows for a shortcut that works everywhere. False when another app has it.
pub fn claim(h: windows::Win32::Foundation::HWND, id: i32, k: Key) -> bool {
    let mut m = MOD_NOREPEAT;
    for (bit, w) in [(SHIFT, MOD_SHIFT), (CTRL, MOD_CONTROL), (ALT, MOD_ALT), (WIN, MOD_WIN)] { if k.mods & bit != 0 { m |= w; } }
    unsafe {
        let _ = UnregisterHotKey(Some(h), id);
        k.vk == 0 || RegisterHotKey(Some(h), id, m, k.vk as u32).is_ok()
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_written_as_they_are_read() {
        for t in ["shift", "ctrl", "alt", "space", "tab", "q", "7", "f8", "f24", "mouse4", "ctrl+alt+space", "ctrl+shift+f5", "alt+key191", "none"] {
            assert_eq!(write(read(t)), t);
        }
        assert_eq!(show(read("ctrl+alt+space")), "Ctrl + Alt + Space");
        for bad in ["", "f99", "wrong", "ctrl+", "key0"] { assert_eq!(read(bad), Key::default(), "{bad}"); }
    }

    #[test]
    fn a_key_is_caught_when_it_is_meant() {
        let mut c = Catch::default();
        assert_eq!(c.look(&[0x10], SHIFT, false), None);
        assert_eq!(c.look(&[], 0, false), Some(read("shift")), "let go alone");
        let mut c = Catch::default();
        assert_eq!(c.look(&[0x11], CTRL, true), None);
        assert_eq!(c.look(&[0x12], CTRL | ALT, true), None);
        assert_eq!(c.look(&[0x47], CTRL | ALT, true), Some(read("ctrl+alt+g")));
        let mut c = Catch::default();
        assert_eq!((c.look(&[0x47], 0, true), c.look(&[0x10], SHIFT, true), c.look(&[], 0, true)), (None, None, None), "not for every app");
        assert_eq!(c.look(&[0x77], 0, true), Some(read("f8")));
        let mut c = Catch::default();
        c.look(&[0x11, 0x12], CTRL | ALT, false);
        assert_eq!(c.look(&[], 0, false), None, "two of them are no key");
        assert_eq!(c.look(&[0x05], 0, false), Some(read("mouse4")));
    }
}
