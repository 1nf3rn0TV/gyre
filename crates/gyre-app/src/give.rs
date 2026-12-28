//! Three small windows: which device something goes to, whether to take what comes in, and whether to let a new device in.

use crate::devices::{self, Is, Parcel};
use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::pictures::{later, Pictures};
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, desk, jobs};
use anyhow::Result;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What is sent.
#[derive(Clone, Debug)]
pub enum What {
    Files(Vec<PathBuf>),
    Words(String),
}

/// Exactly these words as a file.
fn filed(t: &str) -> Result<What> {
    let first: String = t.trim().lines().next().unwrap_or_default().chars().take(40).collect();
    let name = gyre_tools::mail::clean(first.trim());
    let f = gyre_tools::free_name(&devices::outbox()?, if name.is_empty() { "Text" } else { &name }, "txt");
    std::fs::write(&f, t)?;
    Ok(What::Files(vec![f]))
}

/// What was copied, just as it is.
pub fn copied() -> Result<Option<What>> {
    Ok(match desk::clipboard() {
        Some(desk::Clip::Files(f)) => Some(What::Files(f)),
        Some(desk::Clip::Picture(p)) => {
            let f = gyre_tools::free_name(&devices::outbox()?, &desk::named_now("Screenshot"), "png");
            p.save(&f)?;
            Some(What::Files(vec![f]))
        }
        Some(desk::Clip::Text(t)) => Some(What::Words(t)),
        None => None,
    })
}

/// The same to a device, in one go.
pub fn go_copied(to: &str) {
    let to = to.to_string();
    // a large picture takes its time
    later(move || match copied() {
        Ok(Some(w)) => go(&to, w, false),
        Ok(None) => app::hand(app::Event::Tell("Nothing was copied".into(), "Copy files, a picture or words first".into())),
        Err(e) => app::hand(app::Event::Tell("Not sent".into(), jobs::plain(&e))),
    });
}

/// A small picture of the first file, for the other side to see before it says yes.
fn small(files: &[PathBuf]) -> Option<Vec<u8>> {
    let f = files.iter().find(|f| f.is_file())?;
    let i = crate::pictures::thumb(f, 360)?;
    let mut out = vec![];
    // glass has no place in a JPEG
    let mut flat = image::RgbImage::from_pixel(i.width(), i.height(), image::Rgb([245; 3]));
    for (t, p) in flat.pixels_mut().zip(i.pixels()) { let a = p[3] as u32; for k in 0..3 { t[k] = ((p[k] as u32 * a + t[k] as u32 * (255 - a)) / 255) as u8; } }
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 78).encode_image(&flat).ok()?;
    Some(out)
}

/// The picture somebody else sent along. It is small, or it is not shown.
pub fn seen(b: &str) -> Option<image::RgbaImage> {
    let mut r = image::ImageReader::with_format(std::io::Cursor::new(STANDARD.decode(b).ok()?), image::ImageFormat::Jpeg);
    let mut most = image::Limits::default();
    (most.max_image_width, most.max_image_height, most.max_alloc) = (Some(2000), Some(2000), Some(32 << 20));
    r.limits(most);
    Some(r.decode().ok()?.to_rgba8())
}

/// Begin to send. The card in the corner comes with it when `card` is true.
pub fn go(to: &str, what: What, card: bool) {
    let to = to.to_string();
    later(move || {
        let r = devices::engine().and_then(|e| match what {
            What::Files(f) => { let s = small(&f); e.send(&to, f, s) }
            What::Words(t) => e.send_text(&to, &t),
        });
        match r {
            Ok(p) if card && p.text.is_empty() => app::hand(app::Event::Watch(devices::card(p))),
            Ok(_) => {}
            Err(e) => app::hand(app::Event::Tell("Not sent".into(), jobs::plain(&e))),
        }
    });
}

/// Words that are longer are a file and nothing to look through.
const LONG: usize = 200_000;

pub struct Give {
    win: Win,
    what: What,
    title: String,
    weight: Receiver<u64>,
    bytes: u64,
    scroll: Scroll,
    /// The words, to look at and to change.
    words: Option<Field>,
    /// They go as a text file.
    file: bool,
    /// Where they go, when that is known already: its number and its name.
    to: Option<(String, String)>,
}

impl Give {
    pub fn new(gpu: &Gpu, what: What, to: Option<(String, String)>) -> Result<Give> {
        let what = match what { What::Words(t) if t.len() > LONG => filed(&t)?, w => w };
        let size = if matches!(what, What::Words(_)) { (540.0, 520.0) } else { (420.0, 460.0) };
        let win = Win::new(gpu, "Send", size, (360.0, 120.0), None, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU, WINDOW_EX_STYLE::default())?;
        let (s, weight) = channel();
        let (mut title, mut words) = (String::new(), None);
        match &what {
            What::Files(f) => { let f = f.clone(); title = jobs::title(&f); later(move || { let _ = s.send(f.iter().map(|f| jobs::weight(f)).sum()); }); }
            What::Words(t) => {
                let mut f = Field::new(&t.replace("\r\n", "\n"));
                (f.lines, f.mono) = (true, t.trim().contains('\n'));
                f.all_from_top();
                words = Some(f);
            }
        }
        let mut g = Give { win, what, title, weight, bytes: 0, scroll: Scroll::default(), words, file: false, to };
        if g.words.is_some() { g.win.ui.focus = Some(20); }
        Ok(g)
    }
    /// What goes out now. The words are the ones that were copied, down to the ends of their lines.
    fn out(&self) -> Result<What> {
        let (What::Words(had), Some(f)) = (&self.what, &self.words) else { return Ok(self.what.clone()) };
        let t = if had.contains("\r\n") { f.text.replace('\n', "\r\n") } else { f.text.clone() };
        if self.file { filed(&t) } else { Ok(What::Words(t)) }
    }
}

impl Panel for Give {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }
    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, dress)?;
        let ui = &mut self.win.ui;
        let (x, room) = (28.0, w - 56.0);
        if let Ok(b) = self.weight.try_recv() { self.bytes = b; }
        let mut close = ui.key(VK_ESCAPE);
        let mut goes: Option<String> = None;
        let mut y = 20.0;
        match &self.to {
            Some((_, name)) => { let t = format!("{} {name}", crate::words::tr("Send to")); y += p.name(&t, &page.font, 26.0, 600.0, x, y, room, false, ink, 1.0).1 + 14.0; }
            None => y += p.say("Send to", &page.font, 26.0, 600.0, x, y, room, false, ink, 1.0).1 + 2.0,
        }
        let mut any = true;
        if let Some(f) = &mut self.words {
            if self.to.is_none() { y += 10.0; }
            let rows = f.text.matches('\n').count().clamp(2, 10) as f32 + 1.0;
            let tall = ui.flow(18, rows * 19.0 + 24.0, 260.0, 30.0);
            ui.field(&p, 20, area(x, y, room, tall), f, "Words, a link or code", 14.0, ink, paper);
            any = !f.text.trim().is_empty();
            y += tall + 12.0;
            let names = ["To paste", "As a text file"];
            if let (_, Some(i)) = ui.segments(&p, 30, x, y, 38.0, &names, self.file as usize, ink, paper, Some(room)) { self.file = i == 1; }
            y += 38.0 + 16.0;
        } else {
            let t = if self.bytes > 0 { format!("{}, {}", self.title, crate::words::tr(&gyre_tools::size(self.bytes))) } else { self.title.clone() };
            y += p.name(&t, FALLBACK, 13.5, 400.0, x, y, room, false, ink, 0.86).1 + 16.0;
        }
        let list = if self.to.is_some() { vec![] } else { devices::engine().map(|e| devices::all(&e)).unwrap_or_default() };
        let mut add = false;
        if let Some((id, _)) = &self.to {
            let on = ui.flow(41, any as i32 as f32, 200.0, 26.0).clamp(0.0, 1.0);
            let enter = ui.input.keys.contains(&VK_RETURN.0) && unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
            if (ui.button(&p, 40, area(x, y, 140.0, 44.0), "Send", on, ink, paper) || enter) && any { goes = Some(id.clone()); }
            if ui.button(&p, 44, area(x + 150.0, y, 120.0, 44.0), "Cancel", 0.0, ink, paper) { close = true; }
            y += 44.0 + 24.0;
        } else if list.is_empty() {
            y += devices::hint(&p, "No other device is linked yet. Link one with a short code, and files go straight there, as large as you like.", x, y, room, ink) + 18.0;
            add = ui.button(&p, 5, area(x, y, 160.0, 44.0), "Link a device", 1.0, ink, paper);
            y += 44.0 + 24.0;
        } else {
            const ROW: f32 = 66.0;
            let view = area(x - 12.0, y, room + 24.0, h - y - 12.0);
            let off = ui.scroll(&p, view, &mut self.scroll);
            for (i, d) in list.iter().enumerate() {
                let r = area(x - 8.0, y + i as f32 * ROW - off, room + 16.0, ROW - 6.0);
                let id = 100 + i as u32 * 10;
                let (over, held, click) = ui.touch(id, r);
                let g = ui.flow(id + 1, over as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
                let k = ui.flow(id + 2, held as i32 as f32, 700.0, 30.0) * 2.0;
                ui.card(&p, area(r.x + k, r.y + k / 2.0, r.w - k * 2.0, r.h - k), 16.0, ink, paper, g);
                let there = ui.flow(id + 3, devices::here(d.way) as i32 as f32, 200.0, 26.0).clamp(0.0, 1.0);
                devices::face(&p, (&d.kind, d.way), area(r.x + 9.0, r.y + 8.0, 44.0, 44.0), ink, paper, there);
                p.name(&d.name, FALLBACK, 15.0, 600.0, r.x + 68.0, r.y + 11.0, r.w - 84.0, false, ink, 1.0);
                p.say(devices::way(d.way), FALLBACK, 13.0, 400.0, r.x + 68.0, r.y + 32.0, r.w - 84.0, false, ink, 0.86);
                if click && any { goes = Some(d.id.clone()); }
            }
            self.scroll.tall = list.len() as f32 * ROW + 6.0;
            ui.end_scroll(&p);
            y += (list.len() as f32 * ROW).min(ROW * 7.0) + 18.0;
        }
        self.win.end(gpu)?;
        self.win.fit(w, y);
        self.win.lively = list.iter().any(|d| d.way == devices::Way::Looking);
        if let Some(id) = goes {
            match self.out() {
                Ok(what) => { go(&id, what, true); close = true; }
                Err(e) => app::hand(app::Event::Tell("Not sent".into(), jobs::plain(&e))),
            }
        }
        if add { app::send(app::Event::Room(crate::studio::Room::Devices)); }
        if close || add { app::send(app::Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}

/// Somebody wants to send something.
pub struct Take {
    win: Win,
    parcel: Arc<Parcel>,
    pictures: Pictures,
    said: bool,
}

impl Take {
    pub fn new(gpu: &Gpu, parcel: Arc<Parcel>) -> Result<Take> {
        let win = Win::new(gpu, "Gyre", (440.0, 330.0), (380.0, 120.0), None, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU, WINDOW_EX_STYLE::default())?;
        Ok(Take { win, parcel, pictures: Pictures::default(), said: false })
    }
    fn say(&mut self, yes: bool) {
        if std::mem::replace(&mut self.said, true) { return; }
        let p = self.parcel.clone();
        if let Ok(e) = devices::engine() { e.answer(&p, yes); }
        if yes { app::send(app::Event::Watch(devices::card(p))); }
    }
}

impl Panel for Take {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }
    fn leave(&mut self) {
        self.say(false);
    }
    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, _) = self.win.begin(gpu, text, dress)?;
        let ui = &mut self.win.ui;
        let (x, room) = (28.0, w - 56.0);
        let q = self.parcel.clone();
        let mut y = 22.0;
        y += p.say(&devices::says(&q).0, &page.font, 21.0, 600.0, x, y, room, true, ink, 1.0).1 + 16.0;
        let mut tx = x;
        if !q.small.is_empty() {
            let b = q.small.clone();
            let pic = area(x, y, 116.0, 88.0);
            p.fill(pic, 12.0, ink, 0.09);
            let img = self.pictures.get(gpu, "small", move || seen(&b));
            if let Some((b, _)) = img { p.zoomed(&b, pic, 12.0, 1.0, 1.0); }
            tx += 134.0;
        }
        let tops = q.tops();
        let mut ty = y;
        for t in tops.iter().take(if tops.len() > 4 { 3 } else { 4 }) { ty += p.say(t, FALLBACK, 14.0, 500.0, tx, ty, x + room - tx, false, ink, 1.0).1 + 4.0; }
        if tops.len() > 4 { ty += p.say(&format!("and {} more", tops.len() - 3), FALLBACK, 14.0, 400.0, tx, ty, x + room - tx, false, ink, 0.86).1 + 4.0; }
        y = ty.max(if tx > x { y + 88.0 } else { y }) + 14.0;
        y += p.say(&format!("Goes into {}", devices::folder().display()), FALLBACK, 13.0, 400.0, x, y, room, true, ink, 0.86).1 + 18.0;
        let yes = ui.button(&p, 1, area(x, y, 130.0, 44.0), "Take it", 1.0, ink, paper) || ui.key(VK_RETURN);
        let no = ui.button(&p, 4, area(x + 140.0, y, 110.0, 44.0), "No", 0.0, ink, paper) || ui.key(VK_ESCAPE);
        y += 44.0 + 24.0;
        self.win.end(gpu)?;
        self.win.fit(w, y);
        self.win.lively = self.pictures.busy();
        if yes || no { self.say(yes); }
        // it was called off, or answered on the page
        if yes || no || q.is() != Is::Asks { self.said = true; app::send(app::Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}

/// A device that signed in with the same mail. Until somebody says yes here it knows nothing and can do nothing.
pub struct LetIn {
    win: Win,
    card: gyre_devices::Card,
    born: f32,
}

impl LetIn {
    pub fn new(gpu: &Gpu, card: gyre_devices::Card) -> Result<LetIn> {
        let win = Win::new(gpu, "Gyre", (440.0, 360.0), (400.0, 120.0), None, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU, WINDOW_EX_STYLE::default())?;
        Ok(LetIn { win, card, born: 0.0 })
    }
}

impl Panel for LetIn {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }
    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, _) = self.win.begin(gpu, text, dress)?;
        let ui = &mut self.win.ui;
        self.born += ui.dt;
        let (x, room) = (28.0, w - 56.0);
        let mut y = 24.0;
        devices::face(&p, (&self.card.kind, devices::Way::Unknown), area(x, y, 60.0, 60.0), ink, paper, 1.0);
        p.name(&self.card.name, &page.font, 22.0, 600.0, x + 76.0, y + 5.0, room - 76.0, false, ink, 1.0);
        p.say("signed in with your mail", FALLBACK, 14.0, 400.0, x + 76.0, y + 35.0, room - 76.0, false, ink, 0.88);
        y += 78.0;
        y += p.say("Is it yours, and does it show this number?", FALLBACK, 14.5, 400.0, x, y, room, true, ink, 0.92).1 + 10.0;
        y += p.say(&gyre_devices::number(&self.card.id), &page.font, 32.0, 600.0, x, y, room, false, ink, 1.0).1 + 10.0;
        y += p.say("If you did not just sign in somewhere, say no. Then change the password of your mail.", FALLBACK, 13.0, 400.0, x, y, room, true, ink, 0.86).1 + 18.0;
        let yes = ui.button(&p, 1, area(x, y, 130.0, 44.0), "Let it in", 1.0, ink, paper);
        let no = ui.button(&p, 4, area(x + 140.0, y, 110.0, 44.0), "No", 0.0, ink, paper);
        let later = ui.key(VK_ESCAPE);
        y += 44.0 + 24.0;
        self.win.end(gpu)?;
        self.win.fit(w, y);
        let e = devices::engine()?;
        if yes || no { e.let_in(&self.card.id, yes); }
        // answered on the page or on another device
        let there = self.born < 1.0 || devices::joins(&e).iter().any(|c| c.id == self.card.id);
        if yes || no || later || !there { app::send(app::Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Code arrives letter by letter as it was copied: tabs, empty lines and the ends of the lines.
    #[test]
    fn words_stay_as_they_are() {
        let gpu = Gpu::new().unwrap();
        let words = |g: &Give| match g.out().unwrap() { What::Words(t) => t, w => panic!("{w:?}") };
        for code in ["\tif a {\r\n\t\tb();\r\n\r\n\t}\r\n", "  one\n    two  \n", " x "] {
            let mut g = Give::new(&gpu, What::Words(code.into()), Some(("id".into(), "Laptop".into()))).unwrap();
            assert_eq!(words(&g), code);
            g.file = true;
            let What::Files(f) = g.out().unwrap() else { panic!() };
            assert_eq!((std::fs::read_to_string(&f[0]).unwrap().as_str(), f[0].extension().unwrap()), (code, "txt".as_ref()));
            std::fs::remove_file(&f[0]).unwrap();
        }
        // too much to look through is a file from the start
        let g = Give::new(&gpu, What::Words("a line\n".repeat(LONG / 5)), None).unwrap();
        let What::Files(f) = g.out().unwrap() else { panic!() };
        assert_eq!((std::fs::metadata(&f[0]).unwrap().len() as usize, f[0].file_name().unwrap()), (LONG / 5 * 7, "a line.txt".as_ref()));
        std::fs::remove_file(&f[0]).unwrap();
    }
}
