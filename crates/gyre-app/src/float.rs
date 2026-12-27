//! A file that stays on top of everything: a picture, a film, a GIF, or a note.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::media::Film;
use crate::pictures::later;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, jobs, shell};
use anyhow::{Context, Result};
use gyre_tools::kind::{kind_of, Kind};
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Pictures with the seconds each one stays.
pub type Reel = Vec<(RgbaImage, f32)>;

enum Shows {
    Coming(Receiver<Result<Reel, String>>),
    Reel(Vec<(ID2D1Bitmap1, f32)>, f32),
    Film(Box<Film>),
    /// The field is the note itself.
    Note(Box<Field>),
    Broken(String),
}

pub struct Float {
    win: Win,
    file: PathBuf,
    shows: Shows,
    /// Its natural size, once that is known.
    size: Option<(f32, f32)>,
    zoom: f32,
    solid: f32,
    said: f32,
    hint: String,
    /// The note changed and has to be written.
    edited: f32,
}

const NOTE: (f32, f32) = (320.0, 260.0);

/// The frames of a GIF or a moving WebP, the first page of a PDF, or the picture.
pub fn reel(f: &Path) -> Result<Reel> {
    use image::AnimationDecoder;
    let ext = gyre_tools::kind::ext_of(f);
    let frames = |f: image::Frames| -> Reel {
        f.take(600).flatten().map(|f| { let (a, b) = f.delay().numer_denom_ms(); (f.into_buffer(), (a as f32 / b.max(1) as f32 / 1000.0).max(0.02)) }).collect()
    };
    let open = || Ok::<_, anyhow::Error>(std::io::BufReader::new(std::fs::File::open(f)?));
    let moving = match ext.as_str() {
        "gif" => frames(image::codecs::gif::GifDecoder::new(open()?)?.into_frames()),
        "webp" => { let d = image::codecs::webp::WebPDecoder::new(open()?)?; if d.has_animation() { frames(d.into_frames()) } else { vec![] } }
        "png" | "apng" => { let d = image::codecs::png::PngDecoder::new(open()?)?; if d.is_apng()? { frames(d.apng()?.into_frames()) } else { vec![] } }
        _ => vec![],
    };
    if !moving.is_empty() {
        return Ok(moving);
    }
    let never = gyre_tools::CancelToken::new();
    let cx = gyre_tools::Cx { say: &|_| {}, cancel: &never };
    let img = if kind_of(f) == Kind::Pdf {
        let mut first = None;
        let r = gyre_tools::pdf::draw(f, "", 160.0, cx, &mut |_, _, i| { first = Some(i); anyhow::bail!("one is enough") });
        if first.is_none() { r?; }
        first.context("This PDF has no pages")?
    } else {
        gyre_tools::run::open_picture(f, cx)?
    };
    let img = if img.width().max(img.height()) > 4096 { img.resize(4096, 4096, image::imageops::FilterType::Triangle) } else { img };
    Ok(vec![(img.to_rgba8(), 1.0)])
}

impl Float {
    /// Files that can float. Others open in their own app.
    pub fn can(f: &Path) -> bool {
        matches!(kind_of(f), Kind::Image | Kind::Gif | Kind::Video | Kind::Audio | Kind::Pdf | Kind::Code | Kind::Subs) || matches!(gyre_tools::kind::ext_of(f).as_str(), "txt" | "md" | "log" | "json")
    }

    pub fn new(gpu: &Gpu, file: PathBuf, at: Option<(i32, i32)>) -> Result<Float> {
        let style = WS_POPUP;
        let win = Win::new(gpu, &jobs::title(std::slice::from_ref(&file)), NOTE, (0.0, 0.0), at, style, WS_EX_TOPMOST)?;
        let mut size = None;
        let shows = match kind_of(&file) {
            Kind::Video => Shows::Film(Box::new(Film::open(gpu, &file)?)),
            Kind::Audio => {
                size = Some((320.0, 96.0));
                Shows::Film(Box::new(Film::open(gpu, &file)?))
            }
            Kind::Image | Kind::Gif | Kind::Pdf => {
                let (s, r) = channel();
                let f = file.clone();
                later(move || {
                    let _ = s.send(reel(&f).map_err(|e| jobs::plain(&e)));
                });
                Shows::Coming(r)
            }
            _ => {
                size = Some(NOTE);
                let mut f = Field::new(&gyre_tools::text::read(&file)?.replace("\r\n", "\n"));
                f.lines = true;
                Shows::Note(Box::new(f))
            }
        };
        if let Shows::Film(f) = &shows {
            f.endless(kind_of(&file) == Kind::Video);
            f.play(true);
        }
        Ok(Float { win, file, shows, size, zoom: 0.0, solid: 1.0, said: 9.0, hint: String::new(), edited: -1.0 })
    }

    /// The first size: a third of the screen at most, and never larger than it is.
    fn start(&mut self, size: (f32, f32)) {
        self.size = Some(size);
        let (r, s) = crate::overlay::screen_at(self.middle());
        let most = ((r.right - r.left) as f32 * 0.36 / s, (r.bottom - r.top) as f32 * 0.5 / s);
        self.zoom = (most.0 / (size.0 / s)).min(most.1 / (size.1 / s)).min(1.0) / s;
        self.fit();
    }
    fn middle(&self) -> (i32, i32) {
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(self.win.hwnd, &mut r) };
        ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
    }
    fn fit(&self) {
        if let Some((w, h)) = self.size {
            self.win.fit((w * self.zoom).round().max(90.0), (h * self.zoom).round().max(24.0));
        }
    }
    fn say(&mut self, t: String) {
        (self.hint, self.said) = (t, 0.0);
    }
    fn keep(&mut self) {
        if let Shows::Note(f) = &self.shows {
            let t = f.text.replace('\n', "\r\n");
            if self.edited >= 0.0 && std::fs::write(&self.file, t).is_err() {
                self.say("This file can not be written".into());
            }
        }
        self.edited = -1.0;
    }
}

impl Drop for Float {
    fn drop(&mut self) {
        self.keep();
    }
}

impl Panel for Float {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        if let Shows::Coming(r) = &self.shows {
            match r.try_recv() {
                Ok(Ok(reel)) => {
                    let first = reel.first().map(|r| (r.0.width() as f32, r.0.height() as f32)).unwrap_or(NOTE);
                    self.shows = Shows::Reel(reel.iter().filter_map(|(i, s)| Some((bitmap(&gpu.d2d, i).ok()?, *s))).collect(), 0.0);
                    self.start(first);
                    let hint = "Turn the wheel for its size, with Ctrl for how solid it is";
                    self.say(hint.into());
                }
                Ok(Err(e)) => self.shows = Shows::Broken(e),
                Err(_) => {}
            }
        }
        if let Shows::Film(f) = &self.shows {
            if f.failed() {
                self.shows = Shows::Broken("Windows can not play this file. Convert it to MP4 first".into());
            } else if let Some(s) = f.size().filter(|_| self.size.is_none()) {
                self.start(s);
            }
        }
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let glass = !matches!(self.shows, Shows::Note(_) | Shows::Broken(_)) && self.size != Some((320.0, 96.0));
        let (p, w, h) = self.win.begin_on(gpu, text, ink, paper, 0.0)?;
        let ui = &mut self.win.ui;
        let whole = area(0.0, 0.0, w, h);
        let r = 14.0;
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let typing = ui.focus.is_some();
        let esc = ui.key(VK_ESCAPE);
        let mut close = esc || (ui.input.other && !typing);
        let over = ui.flow(1, whole.has(ui.input.at) as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
        let mut busy = false;
        let mut bars = 0.0;
        match &mut self.shows {
            Shows::Coming(_) => {
                p.fill(whole, r, paper, 0.96);
                p.mid("Opening", 14.0, 500.0, w / 2.0, h / 2.0, ink, 0.86);
                busy = true;
            }
            Shows::Reel(all, at) => {
                let long: f32 = all.iter().map(|a| a.1).sum();
                *at = (*at + ui.dt) % long.max(0.02);
                let mut left = *at;
                let now = all.iter().find(|a| { left -= a.1; left < 0.0 }).or(all.last());
                if let Some((b, _)) = now {
                    p.image(b, whole, r, self.solid);
                }
                busy = all.len() > 1;
            }
            Shows::Film(f) => {
                if self.size == Some((320.0, 96.0)) {
                    p.fill(whole, r, paper, 0.96);
                    p.say(&jobs::title(std::slice::from_ref(&self.file)), &page.font, 17.0, 600.0, 18.0, 16.0, w - 60.0, false, ink, 1.0);
                    bars = 1.0;
                } else if let Some(b) = f.frame(gpu) {
                    p.image(&b, whole, r, self.solid);
                    bars = over;
                } else {
                    p.fill(whole, r, paper, 0.96);
                    p.mid("Opening", 14.0, 500.0, w / 2.0, h / 2.0, ink, 0.86);
                }
                busy = f.playing() || !f.ready();
                if bars > 0.01 {
                    if glass {
                        p.wash(area(0.0, h - 70.0, w, 70.0), 0.0, false, &[(0.0, [0.0; 3], 0.0), (1.0, [0.0; 3], 0.66 * bars)]);
                    }
                    let c = if glass { [1.0; 3] } else { ink };
                    let y = h - 32.0;
                    let on = f.playing();
                    if ui.touch(10, area(8.0, y - 14.0, 36.0, 36.0)).2 || ui.key(VK_SPACE) {
                        f.play(!on);
                        if !on && f.time() >= f.long() - 0.05 { f.seek(0.0); }
                    }
                    if on {
                        p.fill(area(19.0, y - 3.0, 4.0, 14.0), 1.5, c, bars);
                        p.fill(area(27.0, y - 3.0, 4.0, 14.0), 1.5, c, bars);
                    } else {
                        p.triangle(20.0, y - 4.0, 13.0, 16.0, c, bars);
                    }
                    let sound = area(w - 78.0, y - 12.0, 70.0, 32.0);
                    let mute = f.muted();
                    if ui.touch(11, sound).2 { f.mute(!mute); }
                    p.mid(if mute { "Muted" } else { "Sound" }, 13.0, 600.0, sound.x + 35.0, y + 4.0, c, bars);
                    let bar = area(54.0, y - 8.0, w - 54.0 - 90.0, 24.0);
                    let long = f.long().max(0.01);
                    let (_, held, _) = ui.touch(12, bar);
                    if held { f.seek(((ui.input.at.0 - bar.x) / bar.w).clamp(0.0, 1.0) as f64 * long); }
                    let t = (f.time() / long).clamp(0.0, 1.0) as f32;
                    p.fill(area(bar.x, y + 2.0, bar.w, 4.0), 2.0, c, 0.3 * bars);
                    p.fill(area(bar.x, y + 2.0, bar.w * t, 4.0), 2.0, c, bars);
                    p.dot(bar.x + bar.w * t, y + 4.0, 6.0, c, bars);
                }
            }
            Shows::Note(f) => {
                p.fill(whole, r, paper, 0.97 * self.solid);
                p.ring(area(0.5, 0.5, w - 1.0, h - 1.0), r, 1.0, ink, 0.16);
                p.say(&jobs::title(std::slice::from_ref(&self.file)), &page.font, 14.0, 600.0, 18.0, 13.0, w - 64.0, false, ink, 0.9);
                if ui.field(&p, 20, area(8.0, 40.0, w - 16.0, h - 48.0), f, "Write something", 15.0, ink, paper) {
                    self.edited = 0.0;
                }
                if self.edited >= 0.0 { self.edited += ui.dt; }
                busy = self.edited >= 0.0;
            }
            Shows::Broken(e) => {
                p.fill(whole, r, paper, 0.97);
                p.say(e, FALLBACK, 14.5, 500.0, 20.0, 22.0, w - 64.0, true, ink, 1.0);
            }
        }
        // the cross is there while the pointer is on it
        let x = area(w - 40.0, 8.0, 32.0, 32.0);
        if glass { p.dot(x.x + 16.0, x.y + 16.0, 15.0, [0.0; 3], 0.55 * over); }
        p.cross(x.x + 16.0, x.y + 16.0, 5.0, if glass { [1.0; 3] } else { ink }, over);
        close |= ui.touch(2, x).2;
        self.said += ui.dt;
        let o = ((2.6 - self.said) / 0.4).clamp(0.0, 1.0);
        if o > 0.0 {
            let tw = p.wide(&self.hint, 13.0, 600.0).min(w - 40.0);
            let l = p.text.line(&crate::words::tr(&self.hint), FALLBACK, 13.0 * p.s, 600.0, (w - 40.0) * p.s, true);
            let th = l.as_ref().map_or(18.0, |l| l.h / p.s);
            let a = area((w - tw) / 2.0 - 13.0, 12.0, tw + 26.0, th + 14.0);
            p.fill(a, 15.0, [0.0; 3], 0.72 * o);
            if let Ok(l) = l { l.draw(p.d, (a.x + 13.0) * p.s, (a.y + 7.0) * p.s, [1.0; 3], o); }
        }
        let turn = std::mem::take(&mut ui.input.turn);
        let copy = ctrl && !typing && ui.input.keys.contains(&(b'C' as u16));
        // everywhere else it is held to move it
        let move_it = ui.input.hit && ui.held.is_none() && !(matches!(self.shows, Shows::Note(_)) && ui.input.at.1 > 40.0);
        if move_it { ui.input.down = false; }
        self.win.end(gpu)?;
        if turn != 0.0 {
            if ctrl {
                self.solid = (self.solid + turn * 0.08).clamp(0.15, 1.0);
                self.say(format!("{:.0}% solid", self.solid * 100.0));
            } else if self.size.is_some() && glass {
                self.zoom = (self.zoom * 1.1f32.powf(turn)).clamp(0.03, 8.0);
                self.fit();
                self.say(format!("{:.0}%", self.zoom * self.win.ui.scale * 100.0));
            } else if let Some(s) = self.size.filter(|_| matches!(self.shows, Shows::Note(_))) {
                let k = 1.06f32.powf(turn);
                let s = ((s.0 * k).clamp(200.0, 900.0), (s.1 * k).clamp(140.0, 900.0));
                self.size = Some(s);
                self.win.fit(s.0.round(), s.1.round());
            }
        }
        if copy {
            shell::copy_files(std::slice::from_ref(&self.file))?;
            self.say("Copied".into());
        }
        if self.edited > 0.8 {
            self.keep();
        }
        if move_it {
            // Windows moves the window itself, with its snapping and all
            unsafe {
                let _ = ReleaseCapture();
                let _ = PostMessageW(Some(self.win.hwnd), WM_SYSCOMMAND, WPARAM(0xF012), LPARAM(0));
            }
        }
        self.win.lively = busy || self.said < 3.0;
        if close {
            app::send(app::Event::Closed(self.win.hwnd.0 as isize));
        }
        Ok(())
    }

    fn files(&mut self, files: Vec<PathBuf>) {
        if let Some(f) = files.into_iter().next() {
            app::send(app::Event::Float(f));
        }
    }
}
