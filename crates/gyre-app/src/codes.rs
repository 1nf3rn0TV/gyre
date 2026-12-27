//! QR codes that are somewhere on the screen: what they say, and what can be done with it.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, desk, overlay, shell};
use anyhow::Result;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, PartialEq)]
pub enum Says {
    Link(String),
    /// The name of the network and its password.
    Wifi(String, String),
    Contact(String),
    Text,
}

pub fn read(t: &str) -> Says {
    let low = t.trim().to_ascii_lowercase();
    if low.starts_with("wifi:") {
        // WIFI:T:WPA;S:name;P:password;; where \ comes before signs that would end a part
        let (mut parts, mut now, mut c) = (vec![], String::new(), t.trim()[5..].chars());
        while let Some(x) = c.next() {
            match x { '\\' => now.extend(c.next()), ';' => parts.push(std::mem::take(&mut now)), _ => now.push(x) }
        }
        parts.push(now);
        let get = |k: &str| parts.iter().find_map(|p| p.strip_prefix(k)).unwrap_or_default().to_string();
        return Says::Wifi(get("S:"), get("P:"));
    }
    if low.starts_with("begin:vcard") {
        let name = t.lines().find_map(|l| l.strip_prefix("FN:").or_else(|| l.strip_prefix("N:"))).unwrap_or("Contact");
        return Says::Contact(name.trim_matches([';', ' ', '\r']).replace(';', " "));
    }
    // only links that a browser opens
    match desk::link(t.trim()) { Some(l) => Says::Link(l), None => Says::Text }
}

/// Look at every screen, away from the windows' thread.
pub fn look() {
    std::thread::spawn(|| {
        // the menu that was clicked needs a moment to fade
        std::thread::sleep(std::time::Duration::from_millis(260));
        let mut all: Vec<String> = vec![];
        for r in overlay::screens() {
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let Ok(mut b) = overlay::grab_area(r.left, r.top, w, h) else { continue };
            b.chunks_exact_mut(4).for_each(|p| { p.swap(0, 2); p[3] = 255; });
            let Some(i) = image::RgbaImage::from_raw(w as u32, h as u32, b) else { continue };
            for c in gyre_tools::paint::read_codes(&i.into()) { if !all.contains(&c) { all.push(c); } }
        }
        app::hand(app::Event::Codes(all));
    });
}

pub struct Codes {
    win: Win,
    all: Vec<String>,
    scroll: Scroll,
    copied: Option<(u32, f32)>,
}

impl Codes {
    pub fn new(gpu: &Gpu, all: Vec<String>) -> Result<Codes> {
        let win = Win::new(gpu, "QR code", (480.0, 240.0), (380.0, 180.0), None, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU, WS_EX_TOPMOST)?;
        Ok(Codes { win, all, scroll: Scroll::default(), copied: None })
    }
}

impl Panel for Codes {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, ink, paper)?;
        let ui = &mut self.win.ui;
        let mut close = ui.key(VK_ESCAPE);
        let (x, room) = (28.0, w - 56.0);
        let off = ui.scroll(&p, area(0.0, 0.0, w, h), &mut self.scroll);
        let mut y = 26.0 - off;
        let top = y;
        let mut copy = None;
        for (i, t) in self.all.iter().enumerate() {
            let id = 10 + i as u32 * 20;
            let says = read(t);
            let (title, body) = match &says {
                Says::Link(l) => (l.split('/').nth(2).unwrap_or(l).to_string(), t.clone()),
                Says::Wifi(n, k) => (n.clone(), if k.is_empty() { "Wi-Fi without a password".into() } else { format!("Wi-Fi password: {k}") }),
                Says::Contact(n) => (n.clone(), t.clone()),
                Says::Text => ("Text".into(), t.clone()),
            };
            y += p.say(&title, &page.font, 22.0, 600.0, x, y, room, true, ink, 1.0).1 + 6.0;
            if body != title {
                if let Ok(l) = p.text.line(&body, FALLBACK, 14.0 * p.s, 400.0, room * p.s, true) {
                    l.draw(p.d, x * p.s, y * p.s, ink, 0.88);
                    y += l.h / p.s;
                }
            }
            y += 14.0;
            let mut bx = x;
            let mut button = |ui: &mut Ui, k: u32, name: &str, solid: f32| {
                let bw = p.wide(name, 14.0, 600.0) + 40.0;
                let hit = ui.button(&p, id + k, area(bx, y, bw, 40.0), name, solid, ink, paper);
                bx += bw + 8.0;
                hit
            };
            let just = self.copied.is_some_and(|c| c.0 == id && c.1 < 1.4);
            let word = |t: &'static str| if just { "Copied" } else { t };
            match &says {
                Says::Link(l) => {
                    if button(ui, 0, "Open", 1.0) { shell::open(l); close = true; }
                    if button(ui, 5, word("Copy"), 0.0) { copy = Some((id, t.clone())); }
                }
                Says::Wifi(_, k) if !k.is_empty() => {
                    if button(ui, 0, word("Copy the password"), 1.0) { copy = Some((id, k.clone())); }
                    if button(ui, 5, "Wi-Fi settings", 0.0) { shell::open("ms-availablenetworks:"); }
                }
                Says::Contact(n) => {
                    if button(ui, 0, "Save", 1.0) {
                        let f = gyre_tools::free_name(&desk::found_dir(), &gyre_tools::names::clean(n), "vcf");
                        std::fs::write(&f, t)?;
                        shell::reveal(&f);
                        close = true;
                    }
                    if button(ui, 5, word("Copy"), 0.0) { copy = Some((id, t.clone())); }
                }
                _ => if button(ui, 0, word("Copy"), 1.0) { copy = Some((id, t.clone())); },
            }
            y += 62.0;
        }
        let tall = y - top + 20.0;
        self.scroll.tall = tall;
        ui.end_scroll(&p);
        if let Some(c) = &mut self.copied { c.1 += ui.dt; }
        self.win.end(gpu)?;
        self.win.fit(w, (tall + 10.0).clamp(180.0, 620.0));
        if let Some((id, t)) = copy {
            shell::copy_text(&t)?;
            self.copied = Some((id, 0.0));
        }
        self.win.lively = self.copied.is_some_and(|c| c.1 < 1.5);
        if close { app::send(app::Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_say_what_they_are() {
        assert_eq!(read(r"WIFI:T:WPA;S:My\;Net;P:pa\\ss\:1;;"), Says::Wifi("My;Net".into(), r"pa\ss:1".into()));
        assert_eq!(read("https://example.com/a?b=c"), Says::Link("https://example.com/a?b=c".into()));
        for t in ["hello", "javascript:alert(1)", "file:///C:/x.exe", "ms-settings:"] { assert_eq!(read(t), Says::Text, "{t}"); }
        assert_eq!(read("BEGIN:VCARD\nFN:Ada L\nEND:VCARD"), Says::Contact("Ada L".into()));
    }
}
