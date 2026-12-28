//! Pictures that are read on another thread and drawn as soon as they are there.

use crate::gpu::Gpu;
use crate::ui::Ready;
use image::RgbaImage;
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows::core::HSTRING;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::*;

type Work = Box<dyn FnOnce() + Send>;

/// Do this on one of a few threads that wait for work like it.
pub fn later(f: impl FnOnce() + Send + 'static) {
    static POOL: OnceLock<Mutex<Sender<Work>>> = OnceLock::new();
    let s = POOL.get_or_init(|| {
        let (s, r) = channel::<Work>();
        let r: &'static Mutex<Receiver<Work>> = Box::leak(Box::new(Mutex::new(r)));
        for _ in 0..4 {
            std::thread::spawn(move || {
                let _com = crate::shell::Com::new();
                loop {
                    let next = r.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    let Ok(f) = next else { return };
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
                    crate::app::wake();
                }
            });
        }
        Mutex::new(s)
    });
    let _ = s.lock().unwrap_or_else(|e| e.into_inner()).send(Box::new(f));
}

enum Slot {
    Coming(Receiver<Option<Ready>>),
    /// Read, and its turn to go to the graphics card comes.
    Next(Ready),
    Here(ID2D1Bitmap1, (f32, f32)),
    Missing,
}

/// So many pixels go to the graphics card for one picture of the window. More of them wait for the next one, so nothing stands still.
const AT_ONCE: u32 = 900_000;

#[derive(Default)]
pub struct Pictures {
    all: HashMap<String, Slot>,
    sent: Option<(Instant, u32)>,
}

impl Pictures {
    /// The picture under this name, once it was read. Asking the first time starts the reading.
    pub fn get(&mut self, gpu: &Gpu, key: &str, read: impl FnOnce() -> Option<RgbaImage> + Send + 'static) -> Option<(ID2D1Bitmap1, (f32, f32))> {
        self.ask(key, read);
        let slot = self.all.get_mut(key)?;
        if let Slot::Coming(r) = slot {
            match r.try_recv() {
                Ok(Some(img)) => *slot = Slot::Next(img),
                Ok(None) | Err(TryRecvError::Disconnected) => *slot = Slot::Missing,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Slot::Next(img) = slot {
            let (px, size) = (img.size.0 * img.size.1, (img.size.0 as f32, img.size.1 as f32));
            // what was sent within these milliseconds was for the same picture of the window
            let had = self.sent.filter(|s| s.0.elapsed().as_millis() < 4);
            if had.is_none_or(|h| h.1 + px <= AT_ONCE) {
                self.sent = Some(had.map_or((Instant::now(), px), |h| (h.0, h.1 + px)));
                *slot = img.bitmap(&gpu.d2d).map_or(Slot::Missing, |b| Slot::Here(b, size));
            }
        }
        match slot {
            Slot::Here(b, s) => Some((b.clone(), *s)),
            _ => None,
        }
    }
    /// Read it already, it will be looked at soon.
    pub fn ask(&mut self, key: &str, read: impl FnOnce() -> Option<RgbaImage> + Send + 'static) {
        if self.all.contains_key(key) { return; }
        let (s, r) = channel();
        later(move || {
            let _ = s.send(read().map(|i| Ready::from(&i)));
        });
        self.all.insert(key.into(), Slot::Coming(r));
    }
    /// What Explorer shows for a file.
    pub fn file(&mut self, gpu: &Gpu, f: &Path, side: u32) -> Option<(ID2D1Bitmap1, (f32, f32))> {
        let p = f.to_path_buf();
        self.get(gpu, &format!("{side} {}", f.display()), move || thumb(&p, side))
    }
    pub fn busy(&self) -> bool {
        self.all.values().any(|s| matches!(s, Slot::Coming(_) | Slot::Next(_)))
    }
}

/// The small picture Explorer has for a file, or its icon. Call it on a thread with COM.
pub fn thumb(p: &Path, side: u32) -> Option<RgbaImage> {
    // Windows shows a plain icon for most PDFs, and the first page says more
    if gyre_tools::kind::ext_of(p) == "pdf" {
        if let Ok(i) = gyre_tools::pdf::Book::open(p, "").and_then(|b| b.small(0, side)) { return Some(i.to_rgba8()); }
    }
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(p), None).ok()?;
        let h = f.GetImage(SIZE { cx: side as i32, cy: side as i32 }, SIIGBF_BIGGERSIZEOK).ok()?;
        let out = pixels(h);
        let _ = DeleteObject(h.into());
        out
    }
}

/// A Windows bitmap with see-through parts, as a picture of ours.
unsafe fn pixels(h: HBITMAP) -> Option<RgbaImage> {
    let mut b = BITMAP::default();
    if GetObjectW(h.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) == 0 || b.bmWidth <= 0 {
        return None;
    }
    let (w, ht) = (b.bmWidth, b.bmHeight.abs());
    let mut i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -ht, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut px = vec![0u8; (w * ht * 4) as usize];
    let dc = GetDC(None);
    let n = GetDIBits(dc, h, 0, ht as u32, Some(px.as_mut_ptr() as _), &mut i, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if n == 0 {
        return None;
    }
    let solid = px.chunks_exact(4).all(|p| p[3] == 0);
    px.chunks_exact_mut(4).for_each(|p| {
        p.swap(0, 2);
        let a = p[3] as u32;
        if solid {
            p[3] = 255;
        } else if a > 0 && a < 255 {
            p[..3].iter_mut().for_each(|c| *c = (*c as u32 * 255 / a).min(255) as u8);
        }
    });
    RgbaImage::from_raw(w as u32, ht as u32, px)
}

/// The part of `a` a picture of this shape fills when it is shown whole.
pub fn fit(a: crate::ui::Area, size: (f32, f32)) -> crate::ui::Area {
    let k = (a.w / size.0.max(1.0)).min(a.h / size.1.max(1.0));
    let (w, h) = (size.0 * k, size.1 * k);
    crate::ui::area(a.x + (a.w - w) / 2.0, a.y + (a.h - h) / 2.0, w, h)
}

#[cfg(test)]
mod tests {
    #[test]
    fn explorers_picture_of_a_file() {
        let d = std::env::temp_dir().join(format!("gyre-thumb-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("green.png");
        image::RgbImage::from_pixel(200, 100, image::Rgb([20, 200, 60])).save(&f).unwrap();
        let _com = crate::shell::Com::new();
        let t = super::thumb(&f, 96).expect("a picture");
        let p = t.get_pixel(t.width() / 2, t.height() / 2);
        // Windows Server shows icons in place of pictures until someone changes that
        let icons = std::env::var_os("CI").is_some() && t.width() > 0;
        assert!(icons || p[1] > 150 && p[0] < 90 && p[3] == 255, "{p:?} in {:?}", t.dimensions());
        std::fs::remove_dir_all(d).unwrap();
    }
}
