//! Cropping, size, erasing, colours, words, drawings, hiding and frames by hand. What comes out is a recipe, so it goes to every
//! file, and to every frame of a film.

use crate::clip::CopyKey;
use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::marks::{self, Mark, Spot, What};
use crate::pictures::{fit, later};
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::{app, desk, jobs, store};
use anyhow::{Context, Result};
use gyre_tools::helper::{self, Helper};
use gyre_tools::kind::{kind_of, Kind};
use gyre_tools::menu::Slice;
use gyre_tools::paint::{self, Cover, Look, Stroke, Style};
use gyre_tools::recipe::{Recipe, Step};
use gyre_tools::run::step_of;
use gyre_wheel::Spring;
use image::{DynamicImage, GenericImageView, GrayAlphaImage, GrayImage};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The longest side of the picture that is worked on. The files themselves keep their size.
const PREVIEW: u32 = 1500;
const WHOLE: Area = Area { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
const SHAPES: [(&str, f32); 12] = [("Free", 0.0), ("As it was", -1.0), ("1:1", 1.0), ("4:5", 0.8), ("5:4", 1.25), ("9:16", 9.0 / 16.0), ("16:9", 16.0 / 9.0), ("3:2", 1.5), ("2:3", 2.0 / 3.0), ("4:3", 4.0 / 3.0), ("3:4", 0.75), ("21:9", 21.0 / 9.0)];
const SWATCHES: [Rgb; 8] = [[1.0, 1.0, 1.0], [0.05, 0.05, 0.06], [0.94, 0.16, 0.22], [1.0, 0.56, 0.08], [1.0, 0.86, 0.12], [0.16, 0.76, 0.36], [0.12, 0.52, 1.0], [0.62, 0.34, 0.94]];
const COLOURS: [&str; 8] = ["White", "Black", "Red", "Orange", "Yellow", "Green", "Blue", "Purple"];
const BACKS: [(&str, &str); 8] = [("Auto", "auto"), ("Dark", "dark"), ("Glow", "glow"), ("Blurred", "blur"), ("White", "white"), ("Clear", "clear"), ("Colour", "#"), ("Two colours", "#-")];
const KINDS: [(&str, &str); 4] = [("Plain", "plain"), ("Window", "window"), ("Polaroid", "polaroid"), ("Border", "border")];
const FRAMES: [(&str, f32); 6] = [("Free", 0.0), ("1:1", 1.0), ("4:5", 0.8), ("16:9", 16.0 / 9.0), ("9:16", 9.0 / 16.0), ("3:2", 1.5)];

/// Sizes people need, whether the shape is part of it, and whether a tall picture wants it the other way round.
const READY: [(&str, u32, u32, bool); 13] = [
    ("4K", 3840, 2160, false), ("1440p", 2560, 1440, false), ("Full HD", 1920, 1080, false), ("HD", 1280, 720, false),
    ("Square post", 1080, 1080, true), ("Tall post", 1080, 1350, true), ("Story", 1080, 1920, true), ("Thumbnail", 1280, 720, true),
    ("Banner", 1500, 500, true), ("Share picture", 1200, 630, true), ("Sticker", 512, 512, true), ("Icon", 256, 256, true), ("Emoji", 128, 128, true),
];
const INTO: [(&str, &str); 3] = [("Stretch it", "stretch"), ("Cut the edges", "fill"), ("Add a background", "pad")];
const BEHIND: [(&str, &str); 5] = [("Blurred", "blur"), ("Black", "black"), ("White", "white"), ("Clear", "clear"), ("Colour", "#")];
const UNDER: [(&str, &str); 6] = [("Clear", "remove"), ("White", "white"), ("Black", "black"), ("Blurred", "blur"), ("Colour", "#"), ("Repair", "repair")];
const LONGEST: u32 = 16_000;
/// What was painted is kept up to this size. Larger pictures get it enlarged.
const PAINTED: u32 = 3000;
/// How much of what was erased still shows while the eraser is in the hand.
const GHOST: f32 = 0.24;

#[derive(Clone, Copy, PartialEq, Debug)]
enum By {
    /// The other side follows from the shape of the picture.
    Width,
    Height,
    /// As large as it goes inside of this.
    Box,
    Percent(f32),
    /// Exactly this, whatever shape the picture has.
    Free,
}

#[derive(Clone, PartialEq, Debug)]
struct Size {
    w: u32,
    h: u32,
    by: By,
    how: &'static str,
    back: String,
}

impl Size {
    /// What becomes of a picture of this size.
    fn of(&self, (w, h): (f32, f32)) -> (u32, u32) {
        let by = |k: f32| (((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1));
        match self.by {
            By::Width => (self.w, by(self.w as f32 / w).1),
            By::Height => (by(self.h as f32 / h).0, self.h),
            By::Box => by((self.w as f32 / w).min(self.h as f32 / h)),
            By::Percent(p) => by(p / 100.0),
            By::Free => (self.w, self.h),
        }
    }
    fn step(&self) -> Step {
        let (w, h) = (self.w, self.h);
        match self.by {
            // a small number before an x is taken for "so many times"
            By::Width if w > 16 => step_of("resize", &[&format!("{w}x")]),
            By::Height => step_of("resize", &[&format!("x{h}")]),
            By::Box => step_of("resize", &[&format!("{w}x{h}")]),
            By::Percent(p) => step_of("resize", &[&format!("{p}%")]),
            _ if self.how == "pad" => step_of("resize", &[&format!("{w}x{h}"), "pad", &format!("back={}", self.back)]),
            _ => step_of("resize", &[&format!("{w}x{h}"), self.how]),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Crop,
    Size,
    Erase,
    Adjust,
    Text,
    Draw,
    Sign,
    Hide,
    Meme,
    Caption,
    Frame,
    Vector,
}
impl Tool {
    fn name(self) -> &'static str {
        match self {
            Tool::Crop => "Crop",
            Tool::Size => "Size",
            Tool::Erase => "Erase",
            Tool::Adjust => "Adjust",
            Tool::Text => "Text",
            Tool::Draw => "Draw",
            Tool::Sign => "Sign",
            Tool::Hide => "Hide",
            Tool::Meme => "Meme",
            Tool::Caption => "Caption",
            Tool::Frame => "Frame",
            Tool::Vector => "Vectorize",
        }
    }
}

impl Tool {
    fn icon(self) -> &'static str {
        match self {
            Tool::Crop => "crop",
            Tool::Size => "resize",
            Tool::Erase => "eraser",
            Tool::Adjust => "adjustments",
            Tool::Text => "typography",
            Tool::Draw => "brush",
            Tool::Sign => "signature",
            Tool::Hide => "blur",
            Tool::Meme => "mood-smile",
            Tool::Caption => "message-2",
            Tool::Frame => "polaroid",
            Tool::Vector => "transform",
        }
    }
}

/// What is taken away around the subject, by itself and by hand.
#[derive(Clone, PartialEq, Debug)]
struct Cut {
    /// What the step `background` puts there.
    behind: String,
    /// The background was found by itself. The strokes go over that.
    auto: bool,
    strokes: Vec<Stroke>,
}
impl Default for Cut {
    fn default() -> Self {
        Cut { behind: "remove".into(), auto: false, strokes: vec![] }
    }
}
impl Cut {
    fn repairing(&self) -> bool { matches!(self.behind.as_str(), "repair" | "inpaint") }
    fn counts(&self) -> bool {
        self.auto || !self.strokes.is_empty()
    }
    fn step(&self) -> Step {
        step_of("background", &[&self.behind, "trim=no"])
    }
}

/// What the window shows of the picture.
#[derive(Clone, Copy, PartialEq, Debug)]
enum View {
    Done,
    Vector,
    /// All of it, around the cut.
    Crop,
    /// The picture alone, and faintly what was erased.
    Erase(bool),
}

/// Everything that was changed. Marks and hidden places are kept for each page.
#[derive(Clone, PartialEq)]
struct State {
    turn: u8,
    mirror: bool,
    tilt: f32,
    crop: Area,
    round: f32,
    look: Look,
    cutout: Option<Cut>,
    spots: BTreeMap<usize, Vec<Area>>,
    /// What the brush hid and brought back.
    veil: Vec<Stroke>,
    how: Cover,
    coarse: f32,
    marks: BTreeMap<usize, Vec<Mark>>,
    top: String,
    bottom: String,
    /// The size of those two.
    loud: f32,
    caption: String,
    frame: Option<Style>,
    size: Option<Size>,
    vector: Option<Trace>,
}

impl Default for State {
    fn default() -> Self {
        State { turn: 0, mirror: false, tilt: 0.0, crop: WHOLE, round: 0.0, look: Look::default(), cutout: None, spots: BTreeMap::new(), veil: vec![], how: Cover::Blur, coarse: 0.03, marks: BTreeMap::new(), top: String::new(), bottom: String::new(), loud: 1.0, caption: String::new(), frame: None, vector: None, size: None }
    }
}

fn recut(a: Area, old: Area, new: Area) -> Area {
    area((old.x + a.x * old.w - new.x) / new.w, (old.y + a.y * old.h - new.y) / new.h, a.w * old.w / new.w, a.h * old.h / new.h)
}

impl State {
    fn marks(&self, page: usize) -> &[Mark] {
        self.marks.get(&page).map_or(&[], Vec::as_slice)
    }
    fn spots(&self, page: usize) -> &[Area] {
        self.spots.get(&page).map_or(&[], Vec::as_slice)
    }
    /// Whether there is anything to save.
    fn changed(&self) -> bool {
        let mut s = State { how: Cover::Blur, coarse: 0.03, loud: 1.0, cutout: self.cutout.clone().filter(Cut::counts), ..self.clone() };
        s.spots.retain(|_, v| !v.is_empty());
        s.marks.retain(|_, v| !v.is_empty());
        s != State::default()
    }
    fn strokes(&mut self) -> impl Iterator<Item = &mut Stroke> {
        self.cutout.iter_mut().flat_map(|c| c.strokes.iter_mut()).chain(self.veil.iter_mut())
    }
    /// Straighten to this angle. What was painted goes with the picture, which is `w` to `h` before it is cut.
    fn lean(&mut self, to: f32, (w, h): (f32, f32)) {
        let ((s0, c0, z0), (s1, c1, z1), c) = (paint::leaning(self.tilt, w, h), paint::leaning(to, w, h), self.crop);
        let (z0, z1) = (if self.tilt.abs() > 0.04 { z0 } else { 1.0 }, if to.abs() > 0.04 { z1 } else { 1.0 });
        self.strokes().for_each(|s| {
            for p in &mut s.path {
                let (x, y) = (((c.x + p.0 * c.w - 0.5) * w) / z0, ((c.y + p.1 * c.h - 0.5) * h) / z0);
                let (x, y) = (x * c0 + y * s0, -x * s0 + y * c0);
                let (x, y) = ((x * c1 - y * s1) * z1, (x * s1 + y * c1) * z1);
                *p = ((x / w + 0.5 - c.x) / c.w, (y / h + 0.5 - c.y) / c.h);
            }
            s.size *= z1 / z0;
        });
        self.tilt = to;
    }
    /// Drawings stay where they are on the picture.
    fn cut(&mut self, new: Area) {
        let old = self.crop;
        self.strokes().for_each(|s| {
            s.path.iter_mut().for_each(|p| *p = ((old.x + p.0 * old.w - new.x) / new.w, (old.y + p.1 * old.h - new.y) / new.h));
            s.size *= old.w / new.w;
        });
        self.marks.values_mut().flatten().for_each(|m| m.recut(old, new));
        self.spots.values_mut().flatten().for_each(|a| *a = recut(*a, old, new));
        self.crop = new;
    }
    /// `shape` is the width of the cut picture over its height.
    fn right(&mut self, shape: f32) {
        self.turn = (self.turn + if self.mirror { 3 } else { 1 }) % 4;
        let r = |a: Area| area(1.0 - a.y - a.h, a.x, a.h, a.w);
        self.crop = r(self.crop);
        self.spots.values_mut().flatten().for_each(|a| *a = r(*a));
        self.marks.values_mut().flatten().for_each(|m| m.turn(shape));
        self.strokes().for_each(|s| { s.path.iter_mut().for_each(|p| *p = (1.0 - p.1, p.0)); s.size *= shape; });
    }
    fn flip(&mut self) {
        self.mirror = !self.mirror;
        self.tilt = 0.0 - self.tilt;
        let r = |a: Area| area(1.0 - a.x - a.w, a.y, a.w, a.h);
        self.crop = r(self.crop);
        self.spots.values_mut().flatten().for_each(|a| *a = r(*a));
        self.marks.values_mut().flatten().for_each(|m| m.flip());
        self.strokes().for_each(|s| s.path.iter_mut().for_each(|p| p.0 = 1.0 - p.0));
    }
}

/// The picture turned and straightened, before it is cut.
fn turned(base: &DynamicImage, s: &State) -> DynamicImage {
    let mut i = match s.turn { 1 => base.rotate90(), 2 => base.rotate180(), 3 => base.rotate270(), _ => base.clone() };
    if s.mirror { i = i.fliph(); }
    if s.tilt.abs() > 0.04 { paint::straighten(&i, s.tilt) } else { i }
}

/// The part of the turned picture that stays.
fn part(whole: &DynamicImage, c: Area) -> DynamicImage {
    if c == WHOLE { return whole.clone(); }
    let (w, h) = (whole.width() as f32, whole.height() as f32);
    whole.crop_imm((c.x * w).round() as u32, (c.y * h).round() as u32, ((c.w * w).round() as u32).max(1), ((c.h * h).round() as u32).max(1))
}

/// All strokes one after another. The older ones are remembered, so only the newest is drawn again while the hand moves.
fn painted(v: &[Stroke], (w, h): (u32, u32)) -> GrayAlphaImage {
    static KEPT: Mutex<Vec<(Vec<Stroke>, GrayAlphaImage)>> = Mutex::new(vec![]);
    let Some((last, old)) = v.split_last() else { return GrayAlphaImage::new(w, h) };
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let (n, mut img) = kept.iter().filter(|k| k.1.dimensions() == (w, h) && old.starts_with(&k.0)).max_by_key(|k| k.0.len()).map_or_else(|| (0, GrayAlphaImage::new(w, h)), |k| (k.0.len(), k.1.clone()));
    old[n..].iter().for_each(|s| paint::sweep(&mut img, s));
    if n < old.len() {
        kept.insert(0, (old.to_vec(), img.clone()));
        kept.truncate(4);
    }
    paint::sweep(&mut img, last);
    img
}

/// Show what is clear as small squares, the way every editor does.
fn squares(img: &mut image::RgbaImage) {
    let side = (img.width().max(img.height()) / 70).max(4);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (a, k) = (p[3] as f32 / 255.0, if (x / side + y / side) % 2 == 0 { 62.0 } else { 80.0 });
        for v in &mut p.0[..3] { *v = (*v as f32 * a + k * (1.0 - a)).round() as u8; }
        p[3] = 255;
    }
}

/// The picture before anything is written or drawn on it, and what it was made from. While words are typed or a frame is chosen,
/// that part stays the same.
type Ground = Mutex<Option<(Arc<DynamicImage>, Option<Arc<GrayImage>>, State, usize, bool, DynamicImage)>>;

/// A mark in the hand. It is drawn by itself over the picture without it, so it follows in every picture.
struct Air {
    i: usize,
    /// The mark as it was drawn for this, with its place then.
    of: Mark,
    was: Area,
    drawn: Option<(ID2D1Bitmap1, Area)>,
    /// The same at another size, or with its words in other lines.
    job: Option<Receiver<Option<Alone>>>,
    /// Its middle and how large it is, on the way to where the hand wants it.
    mid: Spot,
    size: f32,
    there: bool,
}

type Alone = (Mark, Ready, Area);

/// How large a mark is, in any unit that grows with it.
fn reach(k: &Mark, at: Area, w: f32, h: f32) -> f32 {
    if let What::Text { .. } = k.what { k.size * w } else { (at.w * w).hypot(at.h * h) }.max(0.01)
}

impl Air {
    fn new(i: usize, old: &Mark, w: f32, h: f32) -> Air {
        let was = old.place(w, h);
        Air { i, of: old.clone(), was, drawn: None, job: None, mid: was.mid(), size: reach(old, was, w, h), there: false }
    }
    fn wear(&mut self, gpu: &Gpu, (of, px, at): Alone, w: f32, h: f32) {
        self.was = of.place(w, h);
        self.of = of;
        self.drawn = px.bitmap(&gpu.d2d).ok().map(|b| (b, at));
    }
    /// Its size now against the one it was drawn with.
    fn grown(&self, w: f32, h: f32) -> f32 {
        self.size / reach(&self.of, self.was, w, h)
    }
    /// Its place on the way.
    fn place(&self, w: f32, h: f32) -> Area {
        let k = self.grown(w, h);
        area(self.mid.0 - self.was.w * k / 2.0, self.mid.1 - self.was.h * k / 2.0, self.was.w * k, self.was.h * k)
    }
    /// One step closer to `k`.
    fn step(&mut self, k: &Mark, w: f32, h: f32, dt: f32, still: bool) {
        let at = k.place(w, h);
        let (mid, size) = (at.mid(), reach(k, at, w, h));
        let f = if still { 1.0 } else { 1.0 - (-dt * 34.0).exp() };
        self.mid = (self.mid.0 + (mid.0 - self.mid.0) * f, self.mid.1 + (mid.1 - self.mid.1) * f);
        self.size += (size - self.size) * f;
        self.there = ((mid.0 - self.mid.0) * w).hypot((mid.1 - self.mid.1) * h) < 0.35 && (size - self.size).abs() < 0.35;
        if self.there { (self.mid, self.size) = (mid, size); }
        // much larger than it was drawn, or its words break elsewhere
        let lines = |k: &Mark| k.letters(w).map(|l| l.1);
        let k_ = size / reach(&self.of, self.was, w, h);
        if self.drawn.is_some() && self.job.is_none() && (!(0.5..1.3).contains(&k_) || k_ != 1.0 && lines(k) != lines(&self.of)) {
            let (s, r) = channel();
            let k = k.clone();
            later(move || { let _ = s.send(marks::alone(&k, w, h).ok().map(|(i, a)| (k, Ready::from(&i), a))); });
            self.job = Some(r);
        }
    }
}

struct Shown {
    before: Option<Ready>,
    stats: String,
    img: image::RgbaImage,
    /// The mark that was left out, by itself.
    alone: Option<Alone>,
    /// The place of the picture itself, inside its frame.
    at: Area,
    /// How much larger it was with everything around it than the cut picture alone, before the size was changed.
    grew: (f32, f32),
}

fn render(base: &DynamicImage, mask: Option<&GrayImage>, s: &State, page: usize, view: View, look: ((u32, u32), bool)) -> Result<Shown> {
    let (whole, pic) = ground(base, mask, s, page, view)?;
    finish(whole, pic, s, page, view, look)
}

/// The same, and what does not change is kept for the next time.
fn render_with(kept: &Ground, base: &Arc<DynamicImage>, mask: Option<&Arc<GrayImage>>, s: &State, page: usize, view: View, look: ((u32, u32), bool)) -> Result<Shown> {
    if view == View::Crop { return render(base, mask.map(|m| &**m), s, page, view, look); }
    let plain = State { marks: BTreeMap::new(), top: String::new(), bottom: String::new(), loud: 1.0, caption: String::new(), frame: None, vector: None, size: None, round: 0.0, ..s.clone() };
    let ghost = view == View::Erase(true);
    let same = |k: &(Arc<DynamicImage>, Option<Arc<GrayImage>>, State, usize, bool, DynamicImage)| Arc::ptr_eq(&k.0, base) && k.1.as_ref().map(Arc::as_ptr) == mask.map(Arc::as_ptr) && k.3 == page && k.4 == ghost && k.2 == plain;
    let had = kept.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|k| same(k)).map(|k| k.5.clone());
    let pic = match had {
        Some(pic) => pic,
        None => {
            let pic = ground(base, mask.map(|m| &**m), s, page, view)?.1;
            *kept.lock().unwrap_or_else(|e| e.into_inner()) = Some((base.clone(), mask.cloned(), plain, page, ghost, pic.clone()));
            pic
        }
    };
    finish(DynamicImage::default(), pic, s, page, view, look)
}

/// The turned picture, and the part of it that stays with everything done to it that is not drawn on top.
fn ground(base: &DynamicImage, mask: Option<&GrayImage>, s: &State, page: usize, view: View) -> Result<(DynamicImage, DynamicImage)> {
    let whole = turned(base, s);
    let c = s.crop;
    let mut pic = part(&whole, c);
    if let Some(k) = s.cutout.as_ref().filter(|k| k.counts()) {
        let mut m = match mask.filter(|_| k.auto) {
            Some(m) => part(&turned(&DynamicImage::ImageLuma8(m.clone()), s), c).to_luma8().iter().map(|v| *v as f32 / 255.0).collect(),
            None => vec![1.0; (pic.width() * pic.height()) as usize],
        };
        if k.auto && k.repairing() { paint::removal_mask(&pic, &mut m, k.behind == "inpaint"); }
        paint::fix(&mut m, &painted(&k.strokes, pic.dimensions()));
        pic = paint::behind_it(&pic, &m, &k.step(), if view == View::Erase(true) { GHOST } else { 0.0 })?;
    }
    if s.look != Look::default() { pic = paint::adjust(&pic, &s.look); }
    let (pw, ph) = (pic.width() as f32, pic.height() as f32);
    if !s.spots(page).is_empty() || !s.veil.is_empty() {
        let v: Vec<_> = s.spots(page).iter().map(|a| gyre_tools::win::Area { x: a.x * pw, y: a.y * ph, w: a.w * pw, h: a.h * ph }).collect();
        pic = paint::hide_with(&pic, &v, &painted(&s.veil, pic.dimensions()), s.how, s.coarse);
    }
    Ok((whole, pic))
}

fn finish(whole: DynamicImage, mut pic: DynamicImage, s: &State, page: usize, view: View, (full, film): ((u32, u32), bool)) -> Result<Shown> {
    let (w, h, c) = (whole.width() as f32, whole.height() as f32, s.crop);
    let (pw, ph) = (pic.width() as f32, pic.height() as f32);
    if !s.marks(page).is_empty() {
        let mut px = pic.to_rgba8();
        marks::draw(&mut px, s.marks(page))?;
        pic = DynamicImage::ImageRgba8(px);
    }
    if let View::Erase(_) = view {
        let mut img = pic.to_rgba8();
        squares(&mut img);
        return Ok(Shown { before: None, stats: String::new(), img, alone: None, at: WHOLE, grew: (1.0, 1.0) });
    }
    if view == View::Crop {
        let mut all = whole.to_rgba8();
        image::imageops::replace(&mut all, &pic.to_rgba8(), (c.x * w).round() as i64, (c.y * h).round() as i64);
        return Ok(Shown { before: None, stats: String::new(), img: all, alone: None, at: WHOLE, grew: (1.0, 1.0) });
    }
    if s.round > 0.0 { pic = paint::round(&pic, s.round / 100.0); }
    if !s.top.trim().is_empty() || !s.bottom.trim().is_empty() {
        pic = paint::over(&pic, &gyre_tools::svg::meme(pic.width(), pic.height(), &s.top, &s.bottom, s.loud))?;
    }
    let mut at = WHOLE;
    if !s.caption.trim().is_empty() {
        pic = paint::caption(&pic, &s.caption)?;
        let band = 1.0 - ph / pic.height() as f32;
        at = area(0.0, band, 1.0, 1.0 - band);
    }
    if let Some(f) = &s.frame {
        let (fw, fh, x, y) = paint::frame_place(pic.width(), pic.height(), f);
        let (kw, kh) = (pic.width() as f32 / fw as f32, pic.height() as f32 / fh as f32);
        at = area(x as f32 / fw as f32 + at.x * kw, y as f32 / fh as f32 + at.y * kh, at.w * kw, at.h * kh);
        pic = paint::frame(&pic, f);
    }
    let grew = (pic.width() as f32 / pw, pic.height() as f32 / ph);
    if let Some(z) = &s.size {
        let (w, h) = z.of(source(s, full, grew));
        // the file gets the real size, this picture as much of it as a screen shows
        let k = (PREVIEW as f32 / w.max(h) as f32).min(1.0);
        let (img, [x, y, aw, ah]) = paint::sized(&pic, ((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1), if z.by == By::Free { z.how } else { "stretch" }, &z.back, !film);
        pic = img;
        at = area(x + at.x * aw, y + at.y * ah, at.w * aw, at.h * ah);
    }
    let mut before = None;
    let mut stats = String::new();
    if view == View::Vector {
        if let Some(t) = s.vector {
            before = Some(Ready::from(&pic.to_rgba8()));
            if t.mode == 6 {
                let jpg = gyre_tools::pic::jpg(&pic, t.detail.max(1))?;
                let (w,h) = s.size.as_ref().map(|z| z.of(source(s, full, grew))).unwrap_or_else(|| { let (w,h) = source(s, full, grew); (w.round() as u32,h.round() as u32) });
                let ratio = (w as f64 * h as f64)/(pic.width() as f64 * pic.height() as f64);
                stats = format!("≈ {:.0} KB", (jpg.len() as f64 * ratio / 1024.0).max(1.0));
                pic = image::load_from_memory(&jpg)?;
            } else {
                let small;
                let input = if pic.width().max(pic.height()) > 800 {
                    small = pic.thumbnail(800, 800);
                    &small
                } else { &pic };
                let svg = gyre_tools::pic::trace_step(input, &t.step())?;
                stats = format!("{} paths · {:.1} KB", svg.matches("<path").count(), svg.len() as f64 / 1024.0);
                pic = DynamicImage::ImageRgba8(gyre_tools::svg::draw(&svg, pic.width(), pic.height())?);
            }
        }
    }
    Ok(Shown { img: pic.into_rgba8(), alone: None, at, grew, before, stats })
}

/// The size of the file after everything but the size, in pixels.
fn source(s: &State, full: (u32, u32), grew: (f32, f32)) -> (f32, f32) {
    let (w, h) = if s.turn % 2 == 1 { (full.1, full.0) } else { full };
    ((w as f32 * s.crop.w * grew.0).round().max(1.0), (h as f32 * s.crop.h * grew.1).round().max(1.0))
}

/// What was changed, as steps. Drawings are saved as clear pictures in `dir`.
fn recipe(s: &State, mask: Option<&GrayImage>, kind: Kind, full: (u32, u32), many: bool, shape: f32, dir: &std::path::Path) -> Result<Vec<Step>> {
    let mut v = vec![];
    let (w, h) = if s.turn % 2 == 1 { (full.1, full.0) } else { full };
    let size = (((w as f32 * s.crop.w).round() as u32).max(1), ((h as f32 * s.crop.h).round() as u32).max(1));
    let brushed = |v: &[Stroke]| -> Result<String> {
        let k = (PAINTED as f32 / size.0.max(size.1) as f32).min(1.0);
        std::fs::create_dir_all(dir)?;
        let f = gyre_tools::free_name(dir, "brush", "png");
        painted(v, (((size.0 as f32 * k).round() as u32).max(1), ((size.1 as f32 * k).round() as u32).max(1))).save(&f)?;
        Ok(f.display().to_string())
    };
    let pdf = kind == Kind::Pdf;
    let pc = |a: Area| format!("{:.3}%,{:.3}%,{:.3}%,{:.3}%", a.x * 100.0, a.y * 100.0, a.w * 100.0, a.h * 100.0);
    match s.turn { 1 => v.push(step_of("rotate", &["right"])), 2 => v.push(step_of("rotate", &["half"])), 3 => v.push(step_of("rotate", &["left"])), _ => {} }
    if s.mirror { v.push(step_of("mirror", &[])); }
    if s.tilt.abs() > 0.04 { v.push(step_of("straighten", &[&format!("{:.2}", s.tilt)])); }
    if s.crop != WHOLE {
        v.push(step_of("crop", &[&pc(s.crop)]));
        // files of another shape end up with the chosen one too
        if many && shape > 0.0 && !pdf { v.push(step_of("crop", &[&format!("{shape:.5}:1")])); }
    }
    if let Some(k) = s.cutout.as_ref().filter(|k| k.counts() && kind == Kind::Image) {
        let mut st = k.step();
        match mask.filter(|_| k.auto) {
            // every file has a background of its own
            Some(_) if many => {}
            Some(m) => {
                std::fs::create_dir_all(dir)?;
                let f = gyre_tools::free_name(dir, "mask", "png");
                part(&turned(&DynamicImage::ImageLuma8(m.clone()), s), s.crop).to_luma8().save(&f)?;
                st.args.push(format!("mask={}", f.display()));
            }
            None => st.args.push("mask=none".into()),
        }
        if !k.strokes.is_empty() { st.args.push(format!("fix={}", brushed(&k.strokes)?)); }
        v.push(st);
    }
    if s.round > 0.0 { v.push(step_of("round", &[&format!("{:.1}", s.round)])); }
    if s.look != Look::default() { v.push(Step { verb: "adjust".into(), args: s.look.words() }); }
    let veil = !pdf && !s.veil.is_empty();
    if veil || s.spots.values().any(|v| !v.is_empty()) {
        let mut st = Step { verb: if pdf { "redact" } else { "hide" }.into(), args: vec![] };
        for (p, all) in &s.spots {
            st.args.extend(all.iter().map(|a| if pdf { format!("{}:{}", p + 1, pc(*a)) } else { pc(*a) }));
        }
        match s.how { Cover::Solid if !pdf => st.args.push("solid".into()), Cover::Pixels if !pdf => st.args.push("pixels".into()), _ => {} }
        if veil { st.args.extend([format!("brush={}", brushed(&s.veil)?), format!("coarse={:.4}", s.coarse)]); }
        v.push(st);
    }
    for (p, m) in s.marks.iter().filter(|m| !m.1.is_empty()) {
        let mut img = image::RgbaImage::new(size.0, size.1);
        marks::draw(&mut img, m)?;
        std::fs::create_dir_all(dir)?;
        let f = gyre_tools::free_name(dir, "drawing", "png");
        img.save(&f)?;
        let f = f.display().to_string();
        v.push(if pdf { step_of("overlay", &[&f, &(p + 1).to_string()]) } else { step_of("overlay", &[&f]) });
    }
    if !s.top.trim().is_empty() || !s.bottom.trim().is_empty() {
        let mut st = step_of("meme", &[s.top.trim(), s.bottom.trim()]);
        if (s.loud - 1.0).abs() > 0.01 { st.args.push(format!("size={:.2}", s.loud)); }
        v.push(st);
    }
    if !s.caption.trim().is_empty() { v.push(step_of("caption", &[s.caption.trim()])); }
    if let Some(f) = &s.frame { v.push(Step { verb: "frame".into(), args: f.words() }); }
    if let Some(z) = &s.size { v.push(z.step()); }
    if let Some(t) = s.vector { v.push(t.step()); }
    Ok(v)
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Trace { mode: usize, colors: u8, detail: u8, high: bool }

impl Default for Trace {
    fn default() -> Self { Self { mode: 5, colors: 0, detail: 50, high: false } }
}

impl Trace {
    fn step(self) -> Step {
        if self.mode == 6 { return step_of("to", &["jpg", &self.detail.max(1).to_string()]); }
        let mode = ["logo", "illustration", "photo", "lineart", "bw", "auto"][self.mode];
        let mut st = step_of("to", &["svg", mode, &format!("detail={}", self.detail)]);
        if self.high { st.args.push("edge=4096".into()); }
        if self.mode < 2 && self.colors > 0 { st.args.push(format!("colors={}", self.colors)); }
        st
    }
}

/// What the hand holds.
#[derive(Clone)]
enum Grab {
    Cut { from: Spot, old: Area, sides: [bool; 4] },
    Stroke,
    Drag,
    Mark { from: Spot, old: Mark },
    Size { old: Mark, corner: Spot },
    Spot { from: Spot, old: Area },
    Corner { old: Area },
    Pad,
    Brush,
    /// The whole picture, while the space bar is down.
    Hand { from: Spot, old: Spot },
}

type Read = Result<(DynamicImage, (u32, u32), usize), String>;

pub struct Editor {
    win: Win,
    files: Vec<PathBuf>,
    slice: Slice,
    rest: Recipe,
    kind: Kind,
    tools: Vec<Tool>,
    tool: usize,
    base: Option<Arc<DynamicImage>>,
    /// The size of the file itself.
    full: (u32, u32),
    coming: Option<Receiver<Read>>,
    error: Option<String>,
    now: State,
    last: State,
    past: Vec<State>,
    next: Vec<State>,
    calm: f32,
    shown: Option<(ID2D1Bitmap1, (f32, f32), Area)>,
    work: Option<Receiver<Result<(Shown, Ready)>>>,
    drawn: Option<(State, View, usize)>,
    ground: Arc<Ground>,
    /// Marks in the hand or on their way back into the picture, and the one that the newest picture leaves out.
    airs: Vec<Air>,
    left: Option<usize>,
    /// The newest mark that the picture on screen holds, and how many there are.
    holds: (usize, Option<Mark>),
    /// What is in front of the background, and whether it was looked for already.
    mask: Option<Arc<GrayImage>>,
    cutting: Option<Receiver<Result<GrayImage, String>>>,
    sought: bool,
    /// The brush: its width on the screen, how soft its border is, and what it does.
    brush: f32,
    soft: f32,
    restore: bool,
    /// Hiding by areas, by brush, or bringing back.
    hiding: usize,
    ghost: bool,
    split: f32,
    before: Option<ID2D1Bitmap1>,
    stats: String,
    icons: crate::icons::Icons,
    copy: CopyKey,
    /// The recipe for the clipboard, while it is written down.
    copying: Option<Receiver<Result<(Recipe, Vec<PathBuf>)>>>,
    /// What was on screen when it was last copied. That is not lost when the window closes.
    kept: Option<State>,
    under: Picker,
    /// How far the picture is zoomed in and where it was pushed to, and the way there.
    zoom: (f32, Spot),
    lens: [Spring; 3],
    finding: Option<Receiver<Result<Vec<Area>, String>>>,
    note: (String, f32),
    shape: usize,
    pen: usize,
    colour: Rgb,
    size: f32,
    letters: f32,
    solid: bool,
    font: usize,
    style: usize,
    text: Field,
    top: Field,
    bottom: Field,
    caption: Field,
    backs: [Picker; 2],
    back: usize,
    picker: Picker,
    picked: Option<usize>,
    grab: Option<Grab>,
    page: usize,
    pages: usize,
    /// Several files one after another, and which one it is now.
    each: bool,
    nth: usize,
    grew: (f32, f32),
    /// Width and height, of the whole and of the cut.
    typed: [Field; 4],
    free: bool,
    into: usize,
    behind: usize,
    paper: Picker,
    glide: [Spring; 2],
    moving: bool,
    pad: Vec<Vec<Spot>>,
    scroll: Scroll,
    leave: bool,
}

fn read(f: PathBuf, kind: Kind, page: usize) -> Result<(DynamicImage, (u32, u32), usize)> {
    let never = gyre_tools::CancelToken::new();
    let cx = gyre_tools::Cx { say: &|_| {}, cancel: &never };
    let (img, pages) = match kind {
        Kind::Pdf => gyre_tools::pdf::one(&f, "", page, PREVIEW)?,
        Kind::Video | Kind::Gif => {
            let p = gyre_tools::av::probe(&f)?;
            (gyre_tools::av::picture_at(&f, (p.seconds * 0.3).min(2.0), cx)?, 1)
        }
        _ => (gyre_tools::run::open_picture(&f, cx)?, 1),
    };
    let full = if kind == Kind::Pdf { (img.width() * 2, img.height() * 2) } else { img.dimensions() };
    let img = if img.width().max(img.height()) > PREVIEW { img.resize(PREVIEW, PREVIEW, image::imageops::FilterType::Triangle) } else { img };
    Ok((if img.color().has_alpha() { DynamicImage::ImageRgba8(img.to_rgba8()) } else { DynamicImage::ImageRgb8(img.to_rgb8()) }, full, pages))
}

impl Editor {
    pub fn new(gpu: &Gpu, files: Vec<PathBuf>, what: &str, slice: &Slice, rest: Recipe) -> Result<Editor> {
        let first = files.first().context("There are no files")?.clone();
        let kind = kind_of(&first);
        let win = Win::new(gpu, &format!("{} {}", match what { "vector" => "Vectorize", "size" => "Resize", "crop" => "Crop", "erase" => "Erase", "hide" | "redact" => "Hide", "meme" => "Meme", "frame" => "Frame", _ => "Edit" }, jobs::title(&files)), (1140.0, 740.0), (860.0, 540.0), None, WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0))?;
        let mut tools = match kind {
            Kind::Pdf => vec![Tool::Text, Tool::Draw, Tool::Sign, Tool::Hide, Tool::Crop],
            Kind::Image => vec![Tool::Crop, Tool::Size, Tool::Erase, Tool::Hide, Tool::Adjust, Tool::Text, Tool::Draw, Tool::Meme, Tool::Caption, Tool::Frame],
            _ => vec![Tool::Crop, Tool::Size, Tool::Hide, Tool::Adjust, Tool::Text, Tool::Draw, Tool::Meme, Tool::Caption, Tool::Frame],
        };
        if kind == Kind::Image && rest.0.is_empty() { tools.push(Tool::Vector); }
        let start = match what { "vector" | "compress" => Tool::Vector, "repair" => Tool::Erase, "screenshot" => Tool::Frame, "crop" | "straighten" => Tool::Crop, "size" => Tool::Size, "erase" => Tool::Erase, "frame" => Tool::Frame, "text" => Tool::Text, "meme" => Tool::Meme, "caption" => Tool::Caption, "hide" | "redact" => Tool::Hide, "adjust" => Tool::Adjust, "sign" => Tool::Sign, _ => Tool::Draw };
        let tool = tools.iter().position(|t| *t == start).unwrap_or(0);
        let mut now = State { how: if kind == Kind::Pdf { Cover::Solid } else { Cover::Blur }, ..State::default() };
        if what == "compress" && tools[tool] == Tool::Vector { now.vector = Some(Trace { mode: 6, detail: 80, ..Default::default() }); }
        if what == "repair" && kind == Kind::Image { now.cutout = Some(Cut { behind: "repair".into(), ..Default::default() }); }
        if what == "screenshot" { now.frame = Some(Style::read(&step_of("frame", &["screenshot"]))); }
        let red = SWATCHES[2];
        let mut e = Editor {
            win, files, slice: slice.clone(), rest, kind, tools, tool, base: None, full: (1, 1), coming: None, error: None, last: now.clone(), now, past: vec![], next: vec![], calm: 0.0,
            shown: None, work: None, drawn: None, ground: Default::default(), airs: vec![], left: None, holds: (0, None), mask: None, cutting: None, sought: false, brush: 46.0, soft: 0.25, restore: false, hiding: 1, ghost: true, split: 0.0, before: None, stats: String::new(), icons: Default::default(), copy: Default::default(), copying: None, kept: None, under: Picker::on([0.93, 0.36, 0.42]), zoom: (1.0, (0.0, 0.0)), lens: [Spring::at(1.0), Spring::at(0.0), Spring::at(0.0)], finding: None, note: (String::new(), 9.0), shape: 0, pen: 0, colour: red, size: 0.006, letters: 0.07, solid: false, font: 0, style: 0,
            text: Field::default(), top: Field::default(), bottom: Field::default(), caption: Field::default(), backs: [Picker::on([0.93, 0.36, 0.42]), Picker::on([0.36, 0.30, 0.86])], back: 0,
            picker: Picker::on(red), picked: None, grab: None, page: 0, pages: 1, each: false, nth: 0, grew: (1.0, 1.0), typed: Default::default(), free: false, into: 1, behind: 0, paper: Picker::on([0.12, 0.12, 0.14]), glide: [Spring::at(0.0); 2], moving: false, pad: vec![], scroll: Scroll::default(), leave: false,
        };
        e.text.lines = true;
        e.caption.lines = true;
        e.load();
        e.enter();
        if what == "compress" { e.split = 0.5; }
        if what == "screenshot" {
            e.backs = [Picker::on(paint::colour("#47337b").unwrap()), Picker::on(paint::colour("#e47765").unwrap())];
        }
        Ok(e)
    }

    fn load(&mut self) {
        let (s, r) = channel();
        let (f, k, p) = (self.files[self.nth].clone(), self.kind, self.page);
        later(move || {
            let _ = s.send(read(f, k, p).map_err(|e| if e.is::<gyre_tools::pdf::Locked>() { "This PDF has a password. Unlock it first".into() } else { jobs::plain(&e) }));
        });
        self.coming = Some(r);
    }

    fn tool(&self) -> Tool {
        self.tools[self.tool]
    }

    /// Another tool was picked.
    fn enter(&mut self) {
        self.picked = None;
        self.grab = None;
        self.scroll = Scroll::default();
        self.win.ui.focus = match self.tool() { Tool::Meme => Some(300), Tool::Caption => Some(320), _ => None };
        if !self.zooms() { self.zoom = (1.0, (0.0, 0.0)); }
        self.split = 0.0;
        if self.tool() == Tool::Vector { self.now.vector.get_or_insert_with(Trace::default); }
        if self.tool() == Tool::Frame && self.now.frame.is_none() {
            self.now.frame = Some(Style::default());
        }
    }

    /// The tools that work closer to the picture.
    fn zooms(&self) -> bool {
        matches!(self.tool(), Tool::Erase | Tool::Hide | Tool::Text | Tool::Draw | Tool::Sign | Tool::Vector)
    }
    /// The brush is in the hand.
    fn brushing(&self) -> bool {
        self.tool() == Tool::Erase || self.tool() == Tool::Hide && self.kind != Kind::Pdf && self.hiding > 0
    }
    fn view(&self) -> View {
        match self.tool() { Tool::Vector => View::Vector, Tool::Crop => View::Crop, Tool::Erase => View::Erase(self.ghost), _ => View::Done }
    }

    /// Look for what is in front, with the module on this PC.
    fn cut_out(&mut self) {
        let Some(b) = self.base.clone() else { return };
        self.sought = true;
        if self.mask.is_some() { self.now.cutout.get_or_insert_default().auto = true; return; }
        let (s, r) = channel();
        later(move || {
            let m = paint::cutout(&b, &step_of("background", &["remove"])).map(|m| GrayImage::from_fn(b.width(), b.height(), |x, y| image::Luma([(m[(y * b.width() + x) as usize] * 255.0).round() as u8])));
            let _ = s.send(m.map_err(|e| jobs::plain(&e)));
        });
        self.cutting = Some(r);
        self.say("Looking for the background");
    }

    fn say(&mut self, t: &str) {
        self.note = (t.into(), 0.0);
    }

    /// The size of the cut picture in the preview.
    fn size_now(&self) -> (f32, f32) {
        let (w, h) = self.base.as_ref().map_or((1.0, 1.0), |b| (b.width() as f32, b.height() as f32));
        let (w, h) = if self.now.turn % 2 == 1 { (h, w) } else { (w, h) };
        (w * self.now.crop.w, h * self.now.crop.h)
    }

    fn marks(&mut self) -> &mut Vec<Mark> {
        self.now.marks.entry(self.page).or_default()
    }
    fn spots(&mut self) -> &mut Vec<Area> {
        self.now.spots.entry(self.page).or_default()
    }

    /// Take over what an older state says into the fields.
    fn put(&mut self, s: State) {
        self.top.set(&s.top);
        self.bottom.set(&s.bottom);
        self.caption.set(&s.caption);
        if let Some(z) = &s.size {
            self.free = z.by == By::Free;
            self.into = INTO.iter().position(|i| i.1 == z.how).unwrap_or(1);
        }
        self.airs.clear();
        self.now = s.clone();
        self.last = s;
        self.picked = None;
    }
    fn undo(&mut self) {
        if self.now != self.last { self.past.push(self.last.clone()); self.last = self.now.clone(); }
        if let Some(s) = self.past.pop() { self.next.push(self.now.clone()); self.put(s); }
    }
    fn redo(&mut self) {
        if let Some(s) = self.next.pop() { self.past.push(self.now.clone()); self.put(s); }
    }

    fn save(&mut self) {
        let all = self.files.len() > 1 && !self.each;
        let (s, mask, kind, full, many, shape) = (self.now.clone(), self.mask.clone(), self.kind, self.full, all, SHAPES[self.shape].1);
        let (files, slice, rest) = (if self.each { vec![self.files[self.nth].clone()] } else { self.files.clone() }, self.slice.clone(), self.rest.clone());
        later(move || match recipe(&s, mask.as_deref(), kind, full, many, shape, &store::edits_dir()) {
            Ok(mut v) => {
                v.extend(rest.0);
                app::hand(app::Event::Do(Slice { recipe: Recipe(v).to_string(), label: "Edit".into(), says: "Edited".into(), ..slice }, files));
            }
            Err(e) => app::hand(app::Event::Tell("Not done".into(), jobs::plain(&e))),
        });
        self.next_one();
    }

    /// The same result for the clipboard. The window stays, for one more change.
    fn copy(&mut self) {
        let all = self.files.len() > 1 && !self.each;
        let (s, mask, kind, full, many, shape) = (self.now.clone(), self.mask.clone(), self.kind, self.full, all, SHAPES[self.shape].1);
        let files = if self.each { vec![self.files[self.nth].clone()] } else { self.files.clone() };
        let (tell, r) = channel();
        later(move || {
            let _ = tell.send(if s.changed() { recipe(&s, mask.as_deref(), kind, full, many, shape, &store::edits_dir()) } else { Ok(vec![]) }.map(|v| (Recipe(v), files)));
            app::wake();
        });
        (self.copying, self.kept) = (Some(r), Some(self.now.clone()));
    }

    /// The next file, or the end.
    fn next_one(&mut self) {
        if !self.each || self.nth + 1 >= self.files.len() { return app::send(app::Event::Closed(self.win.hwnd.0 as isize)); }
        self.nth += 1;
        // the shape or the size goes on to the next one, everything else begins anew
        let size = self.now.size.clone().filter(|_| self.tool() == Tool::Size);
        if self.tool() != Tool::Crop { self.shape = 0; }
        self.put(State { how: self.now.how, coarse: self.now.coarse, vector: self.now.vector, size, ..State::default() });
        (self.mask, self.cutting, self.sought, self.zoom) = (None, None, false, (1.0, (0.0, 0.0)));
        (self.past, self.next, self.base, self.shown, self.drawn, self.error, self.page, self.pages) = (vec![], vec![], None, None, None, None, 0, 1);
        self.grew = (1.0, 1.0);
        self.load();
    }

    fn film(&self) -> bool {
        matches!(self.kind, Kind::Video | Kind::Gif)
    }
    fn resize(&mut self, w: u32, h: u32, by: By) {
        let back = match BEHIND[self.behind].1 { "#" => marks::hex(from_hsv(self.paper.hsv)), b => b.into() };
        let z = Size { w: w.clamp(1, LONGEST), h: h.clamp(1, LONGEST), by, how: INTO[self.into].1, back };
        let src = source(&self.now, self.full, self.grew);
        self.now.size = Some(z).filter(|z| z.of(src) != (src.0 as u32, src.1 as u32));
    }
    /// The same numbers again, after something about them was changed.
    fn again(&mut self) {
        let (w, h) = self.sized();
        self.resize(w, h, if self.free { By::Free } else { By::Width });
    }
    /// How large the file will be.
    fn sized(&self) -> (u32, u32) {
        let src = source(&self.now, self.full, self.grew);
        self.now.size.as_ref().map_or((src.0 as u32, src.1 as u32), |z| z.of(src))
    }

    /// Width and height as numbers that can be typed. Gives what was typed, and which of the two.
    fn numbers(&mut self, p: &Pen, first: usize, (x, y, w): (f32, f32, f32), now: (u32, u32), ink: Rgb, paper: Rgb) -> Option<(bool, u32)> {
        let half = (w - 24.0) / 2.0;
        let mut out = None;
        for (i, name) in ["Width", "Height"].iter().enumerate() {
            let (id, fx) = (500 + (first + i) as u32 * 10, x + i as f32 * (half + 24.0));
            p.say(name, FALLBACK, 13.5, 600.0, fx, y, half, false, ink, 0.92);
            let f = &mut self.typed[first + i];
            let t = if i == 0 { now.0 } else { now.1 }.to_string();
            if self.win.ui.focus != Some(id) && f.text != t { f.set(&t); }
            if self.win.ui.field(p, id, area(fx, y + 22.0, half, 42.0), f, "", 16.0, ink, paper) {
                out = f.text.trim().parse::<u32>().ok().filter(|n| (1..=LONGEST).contains(n)).map(|n| (i == 0, n)).or(out);
            }
        }
        p.cross(x + w / 2.0, y + 43.0, 4.0, ink, 0.7);
        out
    }

    /// Look for something to hide in the picture as it is now.
    fn find(&mut self, what: &'static str) {
        let Some(b) = self.base.clone() else { return };
        let (s, r) = channel();
        let now = State { spots: BTreeMap::new(), veil: vec![], cutout: None, marks: BTreeMap::new(), frame: None, caption: String::new(), top: String::new(), bottom: String::new(), round: 0.0, look: Look::default(), size: None, ..self.now.clone() };
        let look = (self.full, self.film());
        later(move || {
            let all = render(&b, None, &now, 0, View::Done, look).and_then(|p| {
                let img = DynamicImage::ImageRgba8(p.img);
                let (w, h) = (img.width() as f32, img.height() as f32);
                Ok(paint::places(&img, what)?.into_iter().map(|a| area(a.x / w, a.y / h, a.w / w, a.h / h)).collect::<Vec<_>>())
            });
            let _ = s.send(all.map_err(|e| jobs::plain(&e)));
        });
        self.finding = Some(r);
        self.say("Looking");
    }

    /// Cut to this shape, as large as it goes around the middle of the cut there is.
    fn reshape(&mut self) {
        let shape = SHAPES[self.shape].1;
        let (w, h) = self.size_now();
        let (w, h) = (w / self.now.crop.w, h / self.now.crop.h);
        let k = match shape { 0.0 => return, s if s < 0.0 => 1.0, s => s * h / w };
        let (cw, ch) = if k > 1.0 { (1.0, 1.0 / k) } else { (k, 1.0) };
        let m = self.now.crop.mid();
        self.now.cut(area((m.0 - cw / 2.0).clamp(0.0, 1.0 - cw), (m.1 - ch / 2.0).clamp(0.0, 1.0 - ch), cw, ch));
    }

    /// Cut to so many pixels around the middle of the cut there is.
    fn cut_to(&mut self, wide: bool, n: u32) {
        let (fw, fh) = if self.now.turn % 2 == 1 { (self.full.1, self.full.0) } else { self.full };
        let (fw, fh, c, shape) = (fw as f32, fh as f32, self.now.crop, SHAPES[self.shape].1);
        let (mut w, mut h) = (c.w * fw, c.h * fh);
        if wide { w = n as f32 } else { h = n as f32 }
        let shape = if shape < 0.0 { fw / fh } else { shape };
        if shape > 0.0 { if wide { h = w / shape } else { w = h * shape } }
        let k = if shape > 0.0 { (fw / w).min(fh / h).min(1.0) } else { 1.0 };
        let (cw, ch) = ((w * k / fw).min(1.0), (h * k / fh).min(1.0));
        let m = c.mid();
        self.now.cut(area((m.0 - cw / 2.0).clamp(0.0, 1.0 - cw), (m.1 - ch / 2.0).clamp(0.0, 1.0 - ch), cw, ch));
    }

    /// The cut after one of its sides or corners was dragged to `m`.
    fn drag_cut(&self, old: Area, sides: [bool; 4], m: Spot) -> Area {
        let (l, t, r, b) = (old.x, old.y, old.x + old.w, old.y + old.h);
        let least = 0.02;
        let [left, top, right, bottom] = sides;
        let (mut nl, mut nt, mut nr, mut nb) = (l, t, r, b);
        if left { nl = m.0.clamp(0.0, r - least); }
        if right { nr = m.0.clamp(l + least, 1.0); }
        if top { nt = m.1.clamp(0.0, b - least); }
        if bottom { nb = m.1.clamp(t + least, 1.0); }
        let shape = SHAPES[self.shape].1;
        if shape == 0.0 { return area(nl, nt, nr - nl, nb - nt); }
        let (w, h) = self.size_now();
        let (w, h) = (w / self.now.crop.w, h / self.now.crop.h);
        let k = if shape < 0.0 { 1.0 } else { shape * h / w };
        let (across, down) = (left || right, top || bottom);
        let mut cw = if across && down { (nr - nl).max((nb - nt) * k) } else if across { nr - nl } else { (nb - nt) * k };
        // where the still side is, and how much room there is on the other
        let (mx, my) = ((l + r) / 2.0, (t + b) / 2.0);
        let room_x = if left { r } else if right { 1.0 - l } else { 2.0 * mx.min(1.0 - mx) };
        let room_y = if top { b } else if bottom { 1.0 - t } else { 2.0 * my.min(1.0 - my) };
        cw = cw.min(room_x).min(room_y * k).max(least);
        let ch = cw / k;
        area(if left { r - cw } else if right { l } else { mx - cw / 2.0 }, if top { b - ch } else if bottom { t } else { my - ch / 2.0 }, cw, ch)
    }

    /// Work on the picture with the pointer. `pa` is where it is on the screen.
    fn canvas(&mut self, p: &Pen, view: Area, pa: Area, ink: Rgb, paper: Rgb) {
        let at = self.win.ui.input.at;
        let m: Spot = ((at.0 - pa.x) / pa.w, (at.1 - pa.y) / pa.h);
        let over = view.has(at) && !self.fits(view).is_some_and(|a| a.has(at));
        let (zooms, ui) = (self.zooms(), &mut self.win.ui);
        let (hit, down) = (ui.input.hit && over && ui.held.is_none(), ui.input.down);
        if hit { ui.held = Some(7); }
        // the space bar moves the whole picture
        if zooms && ui.focus.is_none() && unsafe { GetKeyState(VK_SPACE.0 as i32) } < 0 || matches!(self.grab, Some(Grab::Hand { .. })) {
            if hit { self.grab = Some(Grab::Hand { from: at, old: self.zoom.1 }); }
            if let (Some(Grab::Hand { from, old }), true) = (&self.grab, down) { self.zoom.1 = (old.0 + at.0 - from.0, old.1 + at.1 - from.1); }
            if over { ui.cursor = Some(IDC_SIZEALL); }
            if !down { self.grab = None; }
            return;
        }
        let to = |s: Spot| (pa.x + s.0 * pa.w, pa.y + s.1 * pa.h);
        let near = |a: Spot, r: f32| (to(a).0 - at.0).hypot(to(a).1 - at.1) < r;
        let tool = self.tools[self.tool];
        match tool {
            Tool::Crop => {
                let c = self.now.crop;
                let (l, t, r, b) = (c.x, c.y, c.x + c.w, c.y + c.h);
                let a = area(pa.x + l * pa.w, pa.y + t * pa.h, c.w * pa.w, c.h * pa.h);
                for d in [area(pa.x, pa.y, pa.w, a.y - pa.y), area(pa.x, a.y + a.h, pa.w, pa.y + pa.h - a.y - a.h), area(pa.x, a.y, a.x - pa.x, a.h), area(a.x + a.w, a.y, pa.x + pa.w - a.x - a.w, a.h)] {
                    if d.w > 0.0 && d.h > 0.0 { p.fill(d, 0.0, [0.02; 3], 0.62); }
                }
                p.ring(a, 0.0, 1.6, [1.0; 3], 0.95);
                let grid = self.win.ui.flow(8, self.grab.is_some() as i32 as f32, 240.0, 30.0).clamp(0.0, 1.0);
                for i in 1..3 {
                    let k = i as f32 / 3.0;
                    p.line((a.x + a.w * k, a.y), (a.x + a.w * k, a.y + a.h), 1.0, [1.0; 3], 0.20 + 0.35 * grid);
                    p.line((a.x, a.y + a.h * k), (a.x + a.w, a.y + a.h * k), 1.0, [1.0; 3], 0.20 + 0.35 * grid);
                }
                // corners and sides
                let long = 20f32.min(a.w / 3.0).min(a.h / 3.0);
                for (x, y, sx, sy) in [(a.x, a.y, 1.0, 1.0), (a.x + a.w, a.y, -1.0, 1.0), (a.x, a.y + a.h, 1.0, -1.0), (a.x + a.w, a.y + a.h, -1.0, -1.0)] {
                    p.line((x, y), (x + long * sx, y), 5.0, [1.0; 3], 1.0);
                    p.line((x, y), (x, y + long * sy), 5.0, [1.0; 3], 1.0);
                }
                for (x, y, dx, dy) in [(a.x + a.w / 2.0, a.y, 11.0, 0.0), (a.x + a.w / 2.0, a.y + a.h, 11.0, 0.0), (a.x, a.y + a.h / 2.0, 0.0, 11.0), (a.x + a.w, a.y + a.h / 2.0, 0.0, 11.0)] {
                    p.line((x - dx, y - dy), (x + dx, y + dy), 5.0, [1.0; 3], 1.0);
                }
                let grip = 15.0;
                let by = |v: f32, line: f32| (v - line).abs() < grip;
                let (inx, iny) = (at.0 > a.x - grip && at.0 < a.x + a.w + grip, at.1 > a.y - grip && at.1 < a.y + a.h + grip);
                let mut sides = [by(at.0, a.x) && iny, by(at.1, a.y) && inx, by(at.0, a.x + a.w) && iny, by(at.1, a.y + a.h) && inx];
                if sides[0] && sides[2] { sides[0] = false; }
                if sides[1] && sides[3] { sides[1] = false; }
                let shown = match &self.grab { Some(Grab::Cut { sides, .. }) => *sides, _ => sides };
                let inside = a.has(at);
                self.win.ui.cursor = match shown {
                    [true, true, ..] | [_, _, true, true] => Some(IDC_SIZENWSE),
                    [true, _, _, true] | [_, true, true, _] => Some(IDC_SIZENESW),
                    [true, ..] | [_, _, true, _] => Some(IDC_SIZEWE),
                    [_, true, ..] | [_, _, _, true] => Some(IDC_SIZENS),
                    _ if inside || matches!(self.grab, Some(Grab::Cut { .. })) => Some(IDC_SIZEALL),
                    _ => None,
                }.filter(|_| over || self.grab.is_some());
                if hit && (inside || sides.contains(&true)) {
                    self.grab = Some(Grab::Cut { from: m, old: c, sides });
                }
                if let (Some(Grab::Cut { from, old, sides }), true) = (self.grab.clone(), down) {
                    let new = if sides == [false; 4] {
                        area((old.x + m.0 - from.0).clamp(0.0, 1.0 - old.w), (old.y + m.1 - from.1).clamp(0.0, 1.0 - old.h), old.w, old.h)
                    } else {
                        self.drag_cut(old, sides, m)
                    };
                    if new != self.now.crop { self.now.cut(new); }
                }
                let _ = (r, b);
            }
            Tool::Erase | Tool::Hide if self.brushing() => {
                let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                // shift is the other end of the brush
                let on = if tool == Tool::Erase { self.restore } else { self.hiding == 1 } != shift;
                if hit && self.base.is_some() {
                    let s = Stroke { path: vec![m], size: self.brush / pa.w, soft: self.soft, on };
                    if tool == Tool::Erase { self.now.cutout.get_or_insert_default().strokes.push(s) } else { self.now.veil.push(s) }
                    self.grab = Some(Grab::Brush);
                }
                if let (Some(Grab::Brush), true) = (&self.grab, down) {
                    let last = if tool == Tool::Erase { self.now.cutout.as_mut().and_then(|c| c.strokes.last_mut()) } else { self.now.veil.last_mut() };
                    if let Some(s) = last {
                        if s.path.last().is_none_or(|l| ((l.0 - m.0) * pa.w).hypot((l.1 - m.1) * pa.h) > (self.brush / 14.0).max(1.5)) { s.path.push(m); }
                    }
                }
                if over || self.grab.is_some() {
                    self.win.ui.cursor = Some(IDC_CROSS);
                    let r = self.brush / 2.0;
                    let ring = |r: f32, o: f32| {
                        let a = area(at.0 - r, at.1 - r, r * 2.0, r * 2.0);
                        p.ring(a, r, 3.2, [0.03; 3], 0.42 * o);
                        p.ring(a, r, 1.5, [1.0; 3], o);
                    };
                    ring(r, 1.0);
                    if self.soft > 0.08 && r > 9.0 { ring(r * (1.0 - self.soft).max(0.12), 0.34); }
                    // a small sign says which end it is
                    let (x, y) = (at.0 + r * 0.71 + 9.0, at.1 - r * 0.71 - 9.0);
                    p.dot(x, y, 8.0, [0.05; 3], 0.82);
                    p.line((x - 3.6, y), (x + 3.6, y), 1.8, [1.0; 3], 1.0);
                    if on { p.line((x, y - 3.6), (x, y + 3.6), 1.8, [1.0; 3], 1.0); }
                }
                if tool == Tool::Hide {
                    for a in self.now.spots(self.page) { p.ring(area(pa.x + a.x * pa.w, pa.y + a.y * pa.h, a.w * pa.w, a.h * pa.h), 3.0, 1.2, [1.0; 3], 0.4); }
                }
            }
            Tool::Hide => {
                let page = self.page;
                self.win.ui.cursor = over.then_some(IDC_CROSS);
                let spots = self.now.spots(page).to_vec();
                let corner = |a: &Area| (a.x + a.w, a.y + a.h);
                let on = spots.iter().rposition(|a| a.has(m) || near(corner(a), 12.0));
                if on.is_some() && over { self.win.ui.cursor = Some(IDC_SIZEALL); }
                if hit {
                    self.picked = on;
                    self.grab = Some(match on {
                        Some(i) if near(corner(&spots[i]), 12.0) => Grab::Corner { old: spots[i] },
                        Some(i) => Grab::Spot { from: m, old: spots[i] },
                        None => {
                            self.spots().push(area(m.0, m.1, 0.0, 0.0));
                            self.picked = Some(self.now.spots(page).len() - 1);
                            Grab::Corner { old: area(m.0, m.1, 0.0, 0.0) }
                        }
                    });
                }
                if let (Some(g), Some(i), true) = (self.grab.clone(), self.picked, down) {
                    let new = match g {
                        Grab::Spot { from, old } => area(old.x + m.0 - from.0, old.y + m.1 - from.1, old.w, old.h),
                        Grab::Corner { old } => { let q = (m.0.clamp(0.0, 1.0), m.1.clamp(0.0, 1.0)); area(old.x.min(q.0), old.y.min(q.1), (q.0 - old.x).abs(), (q.1 - old.y).abs()) }
                        _ => return,
                    };
                    if let Some(a) = self.spots().get_mut(i) { *a = new; }
                }
                if self.win.ui.input.other && over { if let Some(i) = on { self.spots().remove(i); self.picked = None; } }
                for (i, a) in self.now.spots(page).iter().enumerate() {
                    let mine = self.picked == Some(i);
                    let r = area(pa.x + a.x * pa.w, pa.y + a.y * pa.h, a.w * pa.w, a.h * pa.h);
                    p.ring(r, 3.0, if mine { 2.4 } else { 1.4 }, [1.0; 3], if mine { 1.0 } else { 0.6 });
                    if mine { p.dot(r.x + r.w, r.y + r.h, 7.5, [0.05; 3], 0.5); p.dot(r.x + r.w, r.y + r.h, 6.0, [1.0; 3], 1.0); }
                }
            }
            Tool::Text | Tool::Draw | Tool::Sign => {
                let page = self.page;
                let (w, h) = self.size_now();
                let moving = tool != Tool::Draw || self.pen == 6;
                let places: Vec<Area> = self.now.marks(page).iter().map(|k| k.place(w, h)).collect();
                let mine = |k: &Mark| match tool { Tool::Text => matches!(k.what, What::Text { .. }), _ => true };
                let on = if moving { places.iter().zip(self.now.marks(page)).rposition(|(a, k)| mine(k) && a.grow(0.008).has(m)) } else { None };
                let corner = self.picked.and_then(|i| places.get(i)).map(|a| (a.x + a.w, a.y + a.h));
                let sizing = moving && corner.is_some_and(|c| near(c, 13.0));
                if over || self.grab.is_some() {
                    self.win.ui.cursor = Some(if sizing || matches!(self.grab, Some(Grab::Size { .. })) { IDC_SIZENWSE } else if on.is_some() { IDC_SIZEALL } else if tool == Tool::Text { IDC_IBEAM } else if moving { IDC_ARROW } else { IDC_CROSS });
                }
                if hit && self.base.is_some() {
                    self.win.ui.focus = None;
                    if let (true, Some(i)) = (sizing, self.picked) {
                        let old = self.now.marks(page)[i].clone();
                        self.grab = Some(Grab::Size { old, corner: (places[i].x, places[i].y) });
                    } else if let Some(i) = on {
                        let old = self.now.marks(page)[i].clone();
                        self.pick(i);
                        self.grab = Some(Grab::Mark { from: m, old });
                    } else if tool == Tool::Text {
                        // a click on an empty place starts new words there
                        let k = Mark { what: What::Text { text: "Text".into(), font: self.font, style: self.style }, a: (m.0.clamp(0.05, 0.95), m.1.clamp(0.05, 0.95)), b: (0.0, 0.0), colour: self.colour, size: self.letters, solid: false };
                        self.marks().push(k);
                        let i = self.now.marks(page).len() - 1;
                        self.pick(i);
                        self.win.ui.focus = Some(200);
                        self.text.all();
                    } else if moving {
                        self.picked = None;
                    } else {
                        let what = match self.pen { 0 => What::Pen(vec![m]), 1 => What::Marker(vec![m]), 2 => What::Arrow, 3 => What::Line, 4 => What::Box, _ => What::Ring };
                        let k = Mark { what, a: m, b: m, colour: self.colour, size: self.size, solid: self.solid };
                        self.marks().push(k);
                        self.picked = None;
                        self.grab = Some(if self.pen < 2 { Grab::Stroke } else { Grab::Drag });
                    }
                }
                let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                let picked = self.picked;
                match self.grab.clone().filter(|_| down) {
                    Some(Grab::Stroke) => {
                        if let Some(What::Pen(v) | What::Marker(v)) = self.marks().last_mut().map(|k| &mut k.what) {
                            if v.last().is_none_or(|l| ((l.0 - m.0) * pa.w).hypot((l.1 - m.1) * pa.h) > 1.5) { v.push(m); }
                        }
                    }
                    Some(Grab::Drag) => {
                        if let Some(k) = self.marks().last_mut() {
                            k.b = m;
                            if shift {
                                // straight lines, squares and circles
                                let (dx, dy) = ((m.0 - k.a.0) * pa.w, (m.1 - k.a.1) * pa.h);
                                let (dx, dy) = if matches!(k.what, What::Line | What::Arrow) {
                                    let (long, step) = (dx.hypot(dy), std::f32::consts::FRAC_PI_4);
                                    let t = (dy.atan2(dx) / step).round() * step;
                                    (long * t.cos(), long * t.sin())
                                } else { let s = dx.abs().max(dy.abs()); (s.copysign(dx), s.copysign(dy)) };
                                k.b = (k.a.0 + dx / pa.w, k.a.1 + dy / pa.h);
                            }
                        }
                    }
                    Some(Grab::Mark { from, old }) => {
                        if let Some(i) = picked.filter(|_| ((m.0 - from.0) * pa.w).hypot((m.1 - from.1) * pa.h) > 1.0) { self.lift(i, &old); }
                        if let Some(k) = picked.and_then(|i| self.marks().get_mut(i)) {
                            *k = old;
                            k.shift(m.0 - from.0, m.1 - from.1);
                        }
                    }
                    Some(Grab::Size { old, corner }) => {
                        let was = old.place(w, h);
                        let k = (((m.0 - corner.0) / was.w.max(1e-4)).max((m.1 - corner.1) / was.h.max(1e-4))).clamp(0.05, 40.0);
                        if let Some(i) = picked {
                            if k != 1.0 { self.lift(i, &old); }
                            let mut new = old;
                            new.scale(k, corner);
                            if let What::Text { .. } = new.what { self.letters = new.size; }
                            if let Some(k) = self.marks().get_mut(i) { *k = new; }
                        }
                    }
                    _ => {}
                }
                if !down && matches!(self.grab, Some(Grab::Drag)) {
                    // a click without a drag draws nothing
                    if self.now.marks(page).last().is_some_and(|k| ((k.a.0 - k.b.0) * pa.w).hypot((k.a.1 - k.b.1) * pa.h) < 3.0) { self.marks().pop(); }
                }
                if self.win.ui.input.other && over { if let Some(i) = on { self.marks().remove(i); self.picked = None; self.airs.clear(); } }
                // what is in the hand, over the picture without it
                let (dt, still) = (self.win.ui.dt, self.win.ui.still);
                // Follow the pointer even while the worker is separating the mark.
                // Its first visible frame should be here, not back at the starting point.
                for a in &mut self.airs {
                    if let Some(new) = a.job.as_ref().and_then(|r| r.try_recv().ok()) {
                        a.job = None;
                        if let Some((of, px, at)) = new { if let Ok(b) = px.bitmap(p.d) { (a.was, a.of, a.drawn) = (of.place(w, h), of, Some((b, at))); } }
                    }
                    if let Some(k) = self.now.marks.get(&page).and_then(|v| v.get(a.i)) { a.step(k, w, h, dt, still); }
                    let (k, was) = (a.grown(w, h), a.was.mid());
                    let Some((b, at)) = &a.drawn else { continue };
                    let r = area(a.mid.0 + (at.x - was.0) * k, a.mid.1 + (at.y - was.1) * k, at.w * k, at.h * k);
                    p.veil_across(pa);
                    p.image(b, area(pa.x + r.x * pa.w, pa.y + r.y * pa.h, r.w * pa.w, r.h * pa.h), 0.0, 1.0);
                    p.lift();
                }
                if let Some((i, k)) = self.picked.filter(|_| moving).and_then(|i| Some((i, self.now.marks(page).get(i)?))) {
                    let a = self.airs.iter().find(|a| a.i == i).map_or_else(|| k.place(w, h), |a| a.place(w, h));
                    let r = area(pa.x + a.x * pa.w, pa.y + a.y * pa.h, a.w * pa.w, a.h * pa.h);
                    p.ring(r.grow(6.0), 6.0, 3.0, [0.05; 3], 0.35);
                    p.ring(r.grow(6.0), 6.0, 1.6, [1.0; 3], 1.0);
                    p.dot(r.x + r.w + 5.0, r.y + r.h + 5.0, 8.0, [0.05; 3], 0.45);
                    p.dot(r.x + r.w + 5.0, r.y + r.h + 5.0, 6.5, [1.0; 3], 1.0);
                }
                // what is being drawn is there before the picture with it is
                let v = self.now.marks(page);
                if let (Some(k), false) = (v.last(), moving || (self.holds.0, self.holds.1.as_ref()) == (v.len(), v.last()) || v.len() < self.holds.0) {
                    p.veil_across(pa);
                    let line = k.size * pa.w;
                    let r = { let (a, b) = (to(k.a), to(k.b)); area(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()) };
                    let all = |v: &[Spot]| v.iter().map(|s| to(*s)).collect::<Vec<_>>();
                    match &k.what {
                        What::Pen(v) => p.stroke(&all(v), line, k.colour, 1.0),
                        What::Marker(v) => p.stroke(&all(v), line * 4.0, k.colour, 0.45),
                        What::Line => p.stroke(&[to(k.a), to(k.b)], line, k.colour, 1.0),
                        What::Arrow => {
                            let (a, b) = (to(k.a), to(k.b));
                            let long = (b.0 - a.0).hypot(b.1 - a.1).max(0.1);
                            let (ux, uy) = ((b.0 - a.0) / long, (b.1 - a.1) / long);
                            let head = (line * 4.2).min(long);
                            let side = head * 0.52;
                            p.stroke(&[a, (b.0 - ux * head * 0.8, b.1 - uy * head * 0.8)], line, k.colour, 1.0);
                            p.shape_of(&[b, (b.0 - ux * head - uy * side, b.1 - uy * head + ux * side), (b.0 - ux * head + uy * side, b.1 - uy * head - ux * side)], k.colour, 1.0);
                        }
                        What::Box if k.solid => p.fill(r, line * 0.8, k.colour, 1.0),
                        What::Box => p.ring(r, line * 0.8, line, k.colour, 1.0),
                        What::Ring => p.oval(r, (!k.solid).then_some(line), k.colour, 1.0),
                        _ => {}
                    }
                    p.lift();
                }
            }
            _ => {}
        }
        if !down { self.grab = None; }
        let _ = (ink, paper);
    }

    /// The button that shows the whole picture again.
    fn fits(&self, view: Area) -> Option<Area> {
        (self.zoom.0 > 1.01).then(|| area(view.x + view.w - 110.0, view.y + view.h - 50.0, 96.0, 36.0))
    }

    /// The hand moves this mark: from now on it is drawn by itself.
    fn lift(&mut self, i: usize, old: &Mark) {
        if self.airs.last().is_some_and(|a| a.i == i) { return; }
        let (w, h) = self.size_now();
        self.airs.retain(|a| a.i != i);
        self.airs.push(Air::new(i, old, w, h));
    }

    /// Choose a mark, and show its settings.
    fn pick(&mut self, i: usize) {
        self.picked = Some(i);
        let Some(k) = self.now.marks(self.page).get(i).cloned() else { return };
        self.colour = k.colour;
        self.picker.aim(k.colour);
        if let What::Text { text, font, style } = &k.what {
            self.text.set(text);
            (self.font, self.style, self.letters) = (*font, *style, k.size);
        } else {
            (self.size, self.solid) = (k.size, k.solid);
        }
    }

    /// Give the picked mark the settings on the right.
    fn wear(&mut self) {
        let (page, i) = (self.page, self.picked);
        let (colour, size, letters, solid, font, style, text) = (self.colour, self.size, self.letters, self.solid, self.font, self.style, self.text.text.clone());
        if let Some(k) = i.and_then(|i| self.now.marks.get_mut(&page)?.get_mut(i)) {
            k.colour = colour;
            match &mut k.what {
                What::Text { text: t, font: f, style: s } => { (*t, *f, *s) = (text, font, style); k.size = letters; }
                What::Picture(_) | What::Sign(_) => {}
                _ => { k.size = size; k.solid = solid; }
            }
        }
    }

    fn colours(&mut self, p: &Pen, x: f32, y: f32, w: f32, ink: Rgb) -> (f32, bool) {
        let ui = &mut self.win.ui;
        p.say("Colour", FALLBACK, 13.5, 600.0, x, y, w, false, ink, 0.92);
        let step = w / SWATCHES.len() as f32;
        let mut new = None;
        let at = SWATCHES.iter().position(|c| c.iter().zip(&self.colour).all(|(a, b)| (a - b).abs() < 0.01));
        // one ring glides to the colour in use
        let show = ui.flow(151, at.is_some() as i32 as f32, 300.0, 30.0).clamp(0.0, 1.0);
        let rx = ui.flow(150, at.unwrap_or(0) as f32 * step, 330.0, 30.0);
        for (i, c) in SWATCHES.iter().enumerate() {
            let (cx, cy) = (x + step * (i as f32 + 0.5), y + 38.0);
            let (over, _, click) = ui.touch(160 + i as u32, area(cx - step / 2.0, cy - 16.0, step, 32.0));
            ui.one_of(160, at == Some(i), false);
            ui.called(COLOURS[i]);
            let g = ui.flow(170 + i as u32, over as i32 as f32, 320.0, 28.0);
            p.dot(cx, cy, 10.8 + g, ink, 0.26);
            p.dot(cx, cy, 10.0 + g, *c, 1.0);
            if click { new = Some(*c); }
        }
        p.ring(area(x + rx + step / 2.0 - 15.0, y + 23.0, 30.0, 30.0), 15.0, 2.0, ink, show);
        if let Some(c) = new { self.picker.aim(c); }
        let (dt, still) = (ui.dt, ui.still);
        self.picker.chase(self.colour, dt, still);
        if let Some(c) = self.picker.draw(ui, p, 180, area(x, y + 62.0, w, 160.0), 1.0, true) { new = Some(c); }
        if let Some(c) = new { self.colour = c; }
        (222.0, new.is_some())
    }

    /// The settings of the tool. Gives their height.
    fn side(&mut self, p: &Pen, x: f32, top: f32, w: f32, ink: Rgb, paper: Rgb) -> f32 {
        let mut y = top;
        let film = self.film();
        let names = |v: &[(&'static str, f32)]| v.iter().map(|s| s.0).collect::<Vec<_>>();
        macro_rules! ui { () => { self.win.ui } }
        match self.tool() {
            Tool::Crop => {
                let (h, i) = ui!().choice(p, 100, (x, y, w), &names(&SHAPES), self.shape, ink, paper);
                if let Some(i) = i { self.shape = i; self.reshape(); }
                y += h + 18.0;
                if self.kind != Kind::Pdf {
                    let half = (w - 8.0) / 2.0;
                    let shape = { let s = self.size_now(); s.0 / s.1 };
                    let mut hit = None;
                    for (i, n) in ["Turn left", "Turn right", "Mirror", "Flip"].iter().enumerate() {
                        let a = area(x + (i % 2) as f32 * (half + 8.0), y + (i / 2) as f32 * 44.0, half, 36.0);
                        if ui!().button(p, 110 + i as u32, a, n, 0.0, ink, paper) { hit = Some(i); }
                    }
                    match hit {
                        Some(0) => { self.now.right(shape); self.now.right(1.0 / shape); self.now.right(shape); }
                        Some(1) => self.now.right(shape),
                        Some(2) => self.now.flip(),
                        Some(3) => { self.now.right(shape); self.now.right(1.0 / shape); self.now.flip(); }
                        _ => {}
                    }
                    if matches!(hit, Some(0 | 1)) && SHAPES[self.shape].1 > 0.0 { self.shape = 0; }
                    y += 104.0;
                    let mut t = self.now.tilt;
                    if ui!().slide(p, 120, (x, y, w), "Straighten", &format!("{t:.1}\u{b0}"), &mut t, (-45.0, 45.0, 0.1), ink) {
                        let b = self.base.as_ref().map_or((1.0, 1.0), |b| (b.width() as f32, b.height() as f32));
                        self.now.lean(if t.abs() < 0.35 { 0.0 } else { t }, if self.now.turn % 2 == 1 { (b.1, b.0) } else { b });
                    }
                    y += 62.0;
                    if !film {
                        let mut r = self.now.round;
                        if ui!().slide(p, 124, (x, y, w), "Round corners", &format!("{r:.0}"), &mut r, (0.0, 50.0, 1.0), ink) { self.now.round = r; }
                        y += 62.0;
                    }
                }
                let (fw, fh) = if self.now.turn % 2 == 1 { (self.full.1, self.full.0) } else { self.full };
                if self.kind != Kind::Pdf && self.base.is_some() {
                    let now = ((fw as f32 * self.now.crop.w).round() as u32, (fh as f32 * self.now.crop.h).round() as u32);
                    if let Some((wide, n)) = self.numbers(p, 2, (x, y, w), now, ink, paper) { self.cut_to(wide, n); }
                    y += 78.0;
                    let was = State { crop: WHOLE, turn: 0, mirror: false, tilt: 0.0, round: 0.0, ..self.now.clone() };
                    if was != self.now && ui!().button(p, 126, area(x, y, w, 36.0), "Reset", 0.0, ink, paper) {
                        self.shape = 0;
                        let b = self.base.as_ref().map_or((1.0, 1.0), |b| (b.width() as f32, b.height() as f32));
                        self.now.lean(0.0, if self.now.turn % 2 == 1 { (b.1, b.0) } else { b });
                        if self.now.mirror { self.now.flip(); }
                        while self.now.turn != 0 { let s = self.size_now(); self.now.right(s.0 / s.1); }
                        self.now.cut(WHOLE);
                        self.now.round = 0.0;
                    }
                    y += 48.0;
                }
            }
            Tool::Size => {
                let src = source(&self.now, self.full, self.grew);
                let now = self.sized();
                if self.base.is_none() { return 0.0; }
                if let Some((wide, n)) = self.numbers(p, 0, (x, y, w), now, ink, paper) {
                    if self.free { self.resize(if wide { n } else { now.0 }, if wide { now.1 } else { n }, By::Free) } else { self.resize(n, n, if wide { By::Width } else { By::Height }) }
                }
                y += 80.0;
                p.say("Keep the ratio", FALLBACK, 14.0, 600.0, x, y + 8.0, w - 60.0, false, ink, 0.92);
                if ui!().switch(p, 540, area(x, y, w, 36.0), !self.free, ink, paper) { self.free = !self.free; self.again(); }
                y += 52.0;
                let mut k = (now.0 as f32 / src.0 * 100.0).round();
                if ui!().slide(p, 544, (x, y, w), "Scale", &format!("{k:.0}%"), &mut k, (1.0, 200.0, 1.0), ink) {
                    if self.free { let nw = src.0 * k / 100.0; self.resize(nw.round() as u32, (nw * now.1 as f32 / now.0 as f32).round() as u32, By::Free) } else { self.resize(now.0, now.1, By::Percent(k)) }
                }
                y += 58.0;
                // a tall photo is as large as a wide one, only standing
                let stands = |r: &(&str, u32, u32, bool)| if !r.3 && src.1 > src.0 { (r.2, r.1) } else { (r.1, r.2) };
                let mut list = vec!["As it was"];
                list.extend(READY.iter().map(|r| r.0));
                let at = if self.now.size.is_none() { 0 } else {
                    READY.iter().position(|r| { let b = stands(r); if r.3 { self.free && now == b } else { !self.free && Size { w: b.0, h: b.1, by: By::Box, how: "", back: String::new() }.of(src) == now } }).map_or(list.len(), |i| i + 1)
                };
                if at == list.len() { list.push("Own size"); }
                let (h, i) = ui!().choice(p, 550, (x, y, w), &list, at, ink, paper);
                match i {
                    Some(0) => { self.now.size = None; self.free = false; }
                    Some(i) if i <= READY.len() => {
                        let r = &READY[i - 1];
                        let b = stands(r);
                        self.free = r.3;
                        self.resize(b.0, b.1, if r.3 { By::Free } else { By::Box });
                    }
                    _ => {}
                }
                y += h + 16.0;
                // what happens to a picture of another shape
                let on = ui!().flow(590, (self.free && (now.0 as f32 / now.1 as f32 - src.0 / src.1).abs() > 0.004) as i32 as f32, 240.0, 29.0).clamp(0.0, 1.0);
                if on > 0.02 {
                    y += p.say("To get this shape", FALLBACK, 13.5, 600.0, x, y, w, false, ink, 0.92 * on).1 + 6.0;
                    let (h, i) = ui!().choice(p, 592, (x, y, w), &INTO.map(|i| i.0), self.into, ink, paper);
                    if let Some(i) = i { self.into = i; self.again(); }
                    y += h + 12.0;
                    if INTO[self.into].1 == "pad" {
                        let of: Vec<&str> = BEHIND.iter().map(|b| b.0).filter(|b| *b != "Clear" || self.kind == Kind::Image).collect();
                        let at = of.iter().position(|n| *n == BEHIND[self.behind].0).unwrap_or(0);
                        let (h, i) = ui!().choice(p, 610, (x, y, w), &of, at, ink, paper);
                        if let Some(i) = i { self.behind = BEHIND.iter().position(|b| b.0 == of[i]).unwrap_or(0); self.again(); }
                        y += h + 12.0;
                        if BEHIND[self.behind].1 == "#" {
                            let (dt, still) = (ui!().dt, ui!().still);
                            let c = from_hsv(self.paper.hsv);
                            self.paper.chase(c, dt, still);
                            if self.paper.draw(&mut self.win.ui, p, 630, area(x, y, w, 150.0), 1.0, true).is_some() { self.again(); }
                            y += 164.0;
                        }
                    }
                }
                let tell = if self.now.size.is_none() { format!("It is {:.0} x {:.0} pixels now.", src.0, src.1) } else { format!("From {:.0} x {:.0} to {} x {} pixels.", src.0, src.1, now.0, now.1) };
                y += p.say(&tell, FALLBACK, 13.5, 500.0, x, y, w, true, ink, 0.9).1 + 6.0;
                if now.0 as f32 > src.0 * 1.05 && now.1 as f32 > src.1 * 1.05 { y += p.say("Larger does not make it sharper. The Upscale slice adds detail.", FALLBACK, 13.0, 400.0, x, y, w, true, ink, 0.86).1 + 6.0; }
                if self.kind == Kind::Video { y += p.say("Films get even numbers, because their formats need them.", FALLBACK, 13.0, 400.0, x, y, w, true, ink, 0.84).1 + 6.0; }
                y += 8.0;
            }
            Tool::Erase => {
                if let Some(i) = ui!().segments(p, 700, x, y, 38.0, &["Erase", "Restore"], self.restore as usize, ink, paper, Some(w)).1 { self.restore = i == 1; }
                y += 52.0;
                y += p.say(if self.restore { "Paint over what should come back. Shift erases." } else { "Paint over what should go. Shift brings it back." }, FALLBACK, 14.0, 400.0, x, y, w, true, ink, 0.9).1 + 14.0;
                y = self.brush_side(p, x, y, w, ink);
                if self.now.cutout.as_ref().is_some_and(Cut::repairing) {
                    if self.work.is_some() && self.now.cutout.as_ref().is_some_and(|k| k.behind == "inpaint") {
                        p.say("Repairing…", FALLBACK, 14.0, 500.0, x, y+7.0, w, false, ink, 0.92);
                    } else if helper::is_ready(Helper::Repair) {
                        let ai = self.now.cutout.as_ref().is_some_and(|k| k.behind == "inpaint");
                        if let Some(i) = ui!().segments(p, 715, x, y, 36.0, &["Quick", "AI repair"], ai as usize, ink, paper, Some(w)).1 {
                            self.now.cutout.get_or_insert_default().behind = ["repair","inpaint"][i].into();
                        }
                    } else if ui!().button(p, 715, area(x,y,w,36.0), "Get AI repair", 0.0, ink, paper) {
                        app::send(app::Event::Room(crate::studio::Room::Module(Helper::Repair)));
                    }
                    y += 46.0;
                } else {
                p.say("Show what is gone", FALLBACK, 14.0, 600.0, x, y + 8.0, w - 60.0, false, ink, 0.92);
                if ui!().switch(p, 712, area(x, y, w, 36.0), self.ghost, ink, paper) { self.ghost = !self.ghost; }
                y += 52.0;
                }
                y += p.say("Behind it", FALLBACK, 13.5, 600.0, x, y, w, false, ink, 0.92).1 + 6.0;
                let now = self.now.cutout.as_ref().map_or("remove", |c| c.behind.as_str());
                let at = if now == "inpaint" { 5 } else if now.starts_with('#') { 4 } else { UNDER.iter().position(|u| u.1 == now).unwrap_or(0) };
                let (h, i) = ui!().choice(p, 720, (x, y, w), &UNDER.map(|u| u.0), at, ink, paper);
                y += h + 12.0;
                let mut new = i.map(|i| if i == 4 { marks::hex(from_hsv(self.under.hsv)) } else { UNDER[i].1.into() });
                if at == 4 {
                    let (dt, still) = (ui!().dt, ui!().still);
                    let c = from_hsv(self.under.hsv);
                    self.under.chase(c, dt, still);
                    if let Some(c) = self.under.draw(&mut self.win.ui, p, 740, area(x, y, w, 150.0), 1.0, true) { new = Some(marks::hex(c)); }
                    y += 164.0;
                }
                if let Some(b) = new { self.now.cutout.get_or_insert_default().behind = b; }
                let (auto, any) = self.now.cutout.as_ref().map_or((false, false), |c| (c.auto, c.counts()));
                if helper::is_ready(Helper::Cutout) {
                    if !auto && self.cutting.is_none() {
                        if ui!().button(p, 760, area(x, y, w, 36.0), if self.now.cutout.as_ref().is_some_and(|k| k.repairing()) { "Remove subject" } else { "Remove the background" }, 0.0, ink, paper) { self.cut_out(); }
                        y += 44.0;
                    }
                } else {
                    y += p.say("Gyre can find the background by itself. That needs a free module.", FALLBACK, 13.0, 400.0, x, y, w, true, ink, 0.86).1 + 8.0;
                    if ui!().button(p, 762, area(x, y, w, 36.0), "Get the module", 0.0, ink, paper) { app::send(app::Event::Room(crate::studio::Room::Module(Helper::Cutout))); }
                    y += 44.0;
                }
                if any {
                    if ui!().button(p, 764, area(x, y, w, 36.0), "Start over", 0.0, ink, paper) { self.now.cutout = self.now.cutout.take().map(|c| Cut { behind: c.behind, ..Cut::default() }); }
                    y += 44.0;
                }
            }
            Tool::Adjust => {
                let mut l = self.now.look;
                let mut one = |ui: &mut Ui, i: u32, n: &str, v: &mut f32, from: f32| {
                    ui.slide(p, 130 + i * 4, (x, y, w), n, &format!("{v:.0}"), v, (from, 100.0, 1.0), ink);
                    if v.abs() < 1.5 && ui.held.is_none() { *v = 0.0; }
                    y += 55.0;
                };
                let ui = &mut self.win.ui;
                one(ui, 0, "Light", &mut l.light, -100.0);
                one(ui, 1, "Contrast", &mut l.contrast, -100.0);
                one(ui, 2, "Colour strength", &mut l.colour, -100.0);
                one(ui, 3, "Warmth", &mut l.warmth, -100.0);
                one(ui, 4, "Shadows", &mut l.shadows, -100.0);
                one(ui, 5, "Highlights", &mut l.highlights, -100.0);
                one(ui, 6, "Fade", &mut l.fade, 0.0);
                one(ui, 7, "Dark edges", &mut l.vignette, 0.0);
                self.now.look = l;
                if self.win.ui.button(p, 170, area(x, y + 4.0, w, 36.0), "Reset", 0.0, ink, paper) { self.now.look = Look::default(); }
                y += 52.0;
            }
            Tool::Text => {
                let on = self.picked.is_some();
                if on {
                    let rows = self.text.text.split('\n').count().clamp(2, 5) as f32;
                    let changed = self.win.ui.field(p, 200, area(x, y, w, rows * 20.0 + 24.0), &mut self.text, "Your words", 15.0, ink, paper);
                    y += rows * 20.0 + 38.0;
                    if changed { self.wear(); }
                } else {
                    y += p.say("Click on the picture to write there.", FALLBACK, 14.0, 500.0, x, y, w, true, ink, 0.9).1 + 16.0;
                }
                let mut any = false;
                let (h, i) = ui!().choice(p, 210, (x, y, w), &marks::FONTS, self.font, ink, paper);
                if let Some(i) = i { self.font = i; any = true; }
                y += h + 10.0;
                if let Some(i) = ui!().segments(p, 230, x, y, 36.0, &["Plain", "Outline", "Band"], self.style, ink, paper, Some(w)).1 { self.style = i; any = true; }
                y += 52.0;
                let mut s = self.letters * 1000.0;
                if ui!().slide(p, 245, (x, y, w), "Size", &format!("{:.0}", self.letters * self.full.0 as f32), &mut s, (8.0, 300.0, 1.0), ink) { self.letters = s / 1000.0; any = true; }
                y += 60.0;
                let (h, c) = self.colours(p, x, y, w, ink);
                y += h + 14.0;
                if any || c { self.wear(); }
                y = self.gone(p, x, y, w, ink, paper);
            }
            Tool::Draw => {
                let mut any = false;
                let (h, i) = ui!().choice(p, 250, (x, y, w), &["Pen", "Marker", "Arrow", "Line", "Box", "Circle", "Move"], self.pen, ink, paper);
                if let Some(i) = i { self.pen = i; if i != 6 { self.picked = None; } }
                y += h + 18.0;
                let mut s = self.size * 1000.0;
                if ui!().slide(p, 270, (x, y, w), "Width", &format!("{:.0}", (self.size * self.full.0 as f32).max(1.0)), &mut s, (1.0, 40.0, 0.5), ink) { self.size = s / 1000.0; any = true; }
                y += 58.0;
                if matches!(self.pen, 4 | 5) || self.picked.is_some() {
                    p.say("Filled", FALLBACK, 14.0, 600.0, x, y + 8.0, w - 60.0, false, ink, 0.92);
                    if ui!().switch(p, 274, area(x, y, w, 36.0), self.solid, ink, paper) { self.solid = !self.solid; any = true; }
                    y += 48.0;
                }
                let (h, c) = self.colours(p, x, y, w, ink);
                y += h + 14.0;
                if any || c { self.wear(); }
                if ui!().button(p, 280, area(x, y, w, 36.0), "Add a picture", 0.0, ink, paper) { self.add_picture(); }
                y += 44.0;
                y = self.gone(p, x, y, w, ink, paper);
            }
            Tool::Sign => {
                y += p.say("Sign here with the mouse or a pen.", FALLBACK, 14.0, 500.0, x, y, w, true, ink, 0.9).1 + 10.0;
                let a = area(x, y, w, w * 0.5);
                p.fill(a, 14.0, [1.0; 3], 1.0);
                p.line((a.x + 18.0, a.y + a.h * 0.76), (a.x + a.w - 18.0, a.y + a.h * 0.76), 1.0, [0.5; 3], 0.5);
                let (over, held, _) = ui!().touch(290, a);
                // nobody can sign with the keyboard
                ui!().told.pop();
                if over { ui!().cursor = Some(IDC_CROSS); }
                let m = (((ui!().input.at.0 - a.x) / a.w).clamp(0.0, 1.0), ((ui!().input.at.1 - a.y) / a.h).clamp(0.0, 1.0));
                if held {
                    if ui!().input.hit { self.pad.push(vec![]); self.grab = Some(Grab::Pad); }
                    if let Some(s) = self.pad.last_mut() { if s.last() != Some(&m) { s.push(m); } }
                }
                for s in &self.pad {
                    let at = |q: &Spot| (a.x + q.0 * a.w, a.y + q.1 * a.h);
                    s.windows(2).for_each(|v| { p.line(at(&v[0]), at(&v[1]), 2.4, [0.05, 0.07, 0.2], 1.0); p.dot(at(&v[1]).0, at(&v[1]).1, 1.2, [0.05, 0.07, 0.2], 1.0); });
                }
                y += a.h + 12.0;
                let half = (w - 8.0) / 2.0;
                if ui!().button(p, 292, area(x, y, half, 36.0), "Clear all", 0.0, ink, paper) { self.pad.clear(); }
                if ui!().button(p, 294, area(x + half + 8.0, y, half, 36.0), "Put it down", 1.0, ink, paper) { self.put_sign(0.5); }
                y += 46.0;
                if ui!().button(p, 296, area(x, y, w, 36.0), "Use a picture of it", 0.0, ink, paper) { self.add_picture(); }
                y += 44.0;
                if self.pad.is_empty() {
                    if let Some(s) = saved_sign() {
                        if ui!().button(p, 298, area(x, y, w, 36.0), "Use the last one", 0.0, ink, paper) { self.pad = s; }
                        y += 44.0;
                    }
                }
                y = self.gone(p, x, y, w, ink, paper);
            }
            Tool::Hide => {
                if self.kind == Kind::Pdf {
                    y += p.say("Draw over what nobody should read. It is taken out of the file for good.", FALLBACK, 14.0, 400.0, x, y, w, true, ink, 0.9).1 + 16.0;
                } else {
                    if let Some(i) = ui!().segments(p, 700, x, y, 38.0, &["Area", "Brush", "Restore"], self.hiding, ink, paper, Some(w)).1 { self.hiding = i; self.picked = None; }
                    y += 52.0;
                    y += p.say(["Draw a box over what nobody should see.", "Paint over what nobody should see. Shift brings it back.", "Paint over what should be seen again. Shift hides."][self.hiding], FALLBACK, 14.0, 400.0, x, y, w, true, ink, 0.9).1 + 14.0;
                    if self.hiding > 0 { y = self.brush_side(p, x, y, w, ink); }
                    let at = match self.now.how { Cover::Blur => 0, Cover::Pixels => 1, Cover::Solid => 2 };
                    if let Some(i) = ui!().segments(p, 716, x, y, 36.0, &["Blur", "Pixels", "Black"], at, ink, paper, Some(w)).1 { self.now.how = [Cover::Blur, Cover::Pixels, Cover::Solid][i]; }
                    y += 50.0;
                    if self.now.how != Cover::Solid && (self.hiding > 0 || !self.now.veil.is_empty()) {
                        let mut k = self.now.coarse * 100.0;
                        if ui!().slide(p, 724, (x, y, w), "Strength", &format!("{:.0}", k * 10.0), &mut k, (1.0, 10.0, 0.1), ink) { self.now.coarse = k / 100.0; }
                        y += 58.0;
                    }
                }
                for (i, (n, k)) in [("Find faces", "faces"), ("Find private data", "personal"), ("Find all text", "text")].into_iter().enumerate() {
                    if ui!().button(p, 310 + i as u32, area(x, y, w, 36.0), n, 0.0, ink, paper) && self.finding.is_none() { self.find(k); }
                    y += 44.0;
                }
                if film { y += p.say("In a film the places stay where they are.", FALLBACK, 13.0, 400.0, x, y + 2.0, w, true, ink, 0.84).1 + 12.0; }
                if self.picked.is_some() && ui!().button(p, 330, area(x, y, w, 36.0), "Remove", 0.0, ink, paper) {
                    if let Some(i) = self.picked.take() { let v = self.spots(); if i < v.len() { v.remove(i); } }
                }
                y += 44.0;
            }
            Tool::Meme => {
                let mut any = false;
                for (i, n) in ["Top", "Bottom"].iter().enumerate() {
                    y += p.say(n, FALLBACK, 13.5, 600.0, x, y, w, false, ink, 0.92).1 + 6.0;
                    let f = if i == 0 { &mut self.top } else { &mut self.bottom };
                    if self.win.ui.field(p, 300 + i as u32 * 10, area(x, y, w, 44.0), f, if i == 0 { "When the wheel opens" } else { "And it converts everything" }, 15.0, ink, paper) {
                        if i == 0 { self.now.top = f.text.clone() } else { self.now.bottom = f.text.clone() }
                    }
                    y += 60.0;
                    any |= !if i == 0 { &self.now.top } else { &self.now.bottom }.trim().is_empty();
                }
                if any {
                    let mut k = self.now.loud * 100.0;
                    if ui!().slide(p, 330, (x, y, w), "Size", &format!("{k:.0}%"), &mut k, (40.0, 200.0, 1.0), ink) { self.now.loud = k / 100.0; }
                    y += 60.0;
                }
                y += p.say("More on it", FALLBACK, 13.5, 600.0, x, y, w, false, ink, 0.92).1 + 8.0;
                let go = |e: &mut Editor, t: Tool| { e.tool = e.tools.iter().position(|k| *k == t).unwrap_or(e.tool); e.enter(); };
                if ui!().button(p, 334, area(x, y, w, 36.0), "Words anywhere", 0.0, ink, paper) {
                    // the letters every meme has, ready to be moved
                    (self.font, self.style, self.colour, self.letters) = (2, 1, SWATCHES[0], 0.09);
                    self.picker.aim(SWATCHES[0]);
                    go(self, Tool::Text);
                    let k = Mark { what: What::Text { text: "TEXT".into(), font: 2, style: 1 }, a: (0.5, 0.5), b: (0.0, 0.0), colour: SWATCHES[0], size: 0.09, solid: false };
                    self.marks().push(k);
                    let i = self.now.marks(self.page).len() - 1;
                    self.pick(i);
                    self.win.ui.focus = Some(200);
                    self.text.all();
                }
                y += 44.0;
                if ui!().button(p, 336, area(x, y, w, 36.0), "Add a picture", 0.0, ink, paper) { go(self, Tool::Draw); self.add_picture(); }
                y += 44.0;
                if ui!().button(p, 338, area(x, y, w, 36.0), "Words on a white band above", 0.0, ink, paper) { go(self, Tool::Caption); }
                y += 44.0;
                if self.tools.contains(&Tool::Erase) {
                    if ui!().button(p, 340, area(x, y, w, 36.0), "Erase parts of it", 0.0, ink, paper) { go(self, Tool::Erase); }
                    y += 44.0;
                }
            }
            Tool::Caption => {
                y += p.say("Words on a white band above", FALLBACK, 13.5, 600.0, x, y, w, false, ink, 0.92).1 + 6.0;
                if self.win.ui.field(p, 320, area(x, y, w, 110.0), &mut self.caption, "Me explaining why", 15.0, ink, paper) { self.now.caption = self.caption.text.clone(); }
                y += 126.0;
            }
            Tool::Vector => {
                let mut t = self.now.vector.unwrap_or_default();
                if let Some(i) = ui!().segments(p, 802, x, y, 36.0, &["SVG","JPEG"], (t.mode == 6) as usize, ink, paper, Some(w)).1 {
                    t = if i == 1 { Trace { mode: 6, detail: 80, ..Default::default() } } else { Trace::default() };
                    self.now.vector = Some(t);
                }
                y += 46.0;
                let jpeg = t.mode == 6;
                if !jpeg {
                    let (h, pick) = ui!().choice(p, 810, (x, y, w), &["Logo", "Illustration", "Photo", "Single strokes", "Black and white", "Auto"], t.mode, ink, paper);
                    if let Some(i) = pick { t.mode = i; self.now.vector = Some(t); }
                    y += h + 18.0;
                }
                let mut detail = t.detail as f32;
                ui!().slide(p, 830, (x, y, w), if jpeg { "Quality" } else { "Detail" }, &t.detail.to_string(), &mut detail, (if jpeg {1.0} else {0.0}, 100.0, 1.0), ink);
                t.detail = detail as u8;
                y += 54.0;
                if t.mode < 2 {
                    let mut colors = t.colors.max(1) as f32;
                    let label = if t.colors == 0 { crate::words::tr("Auto").to_string() } else { t.colors.to_string() };
                    ui!().slide(p, 840, (x, y, w), "Colours", &label, &mut colors, (1.0, 32.0, 1.0), ink);
                    t.colors = if colors < 2.0 { 0 } else { colors as u8 };
                    y += 54.0;
                }
                if !jpeg {
                    if let Some(i) = ui!().segments(p, 843, x, y, 36.0, &["2K","4K"], t.high as usize, ink, paper, Some(w)).1 { t.high = i == 1; }
                    y += 46.0;
                }
                if self.now.vector.is_some() || t != Trace::default() { self.now.vector = Some(t); }
                if let Some(i) = ui!().segments(p, 850, x, y, 36.0, &["Original", "Split", "Result"], if self.split == 0.0 {2} else if self.split == 1.0 {0} else {1}, ink, paper, Some(w)).1 {
                    self.split = [1.0,0.5,0.0][i];
                }
                y += 44.0;
                y += p.say("Drag on the picture to compare", FALLBACK, 13.0, 400.0, x, y, w, true, ink, 0.8).1 + 8.0;
                p.say(if jpeg { "Estimated size" } else { "Preview" }, FALLBACK, 13.0, 600.0, x, y, w, false, ink, 0.8);
                y += 22.0;
                p.say(&self.stats, FALLBACK, 14.0, 600.0, x, y, w, false, ink, 1.0);
                y += 34.0;
                if ui!().button(p, 860, area(x, y, w, 36.0), "Reset export", 0.0, ink, paper) {
                    self.now.vector = None;
                    self.tool = 0;
                    self.enter();
                }
                y += 36.0;
            }
            Tool::Frame => {
                let mut f = self.now.frame.clone().unwrap_or_default();
                let k = KINDS.iter().position(|k| k.1 == f.kind).unwrap_or(0);
                let (h, i) = ui!().choice(p, 400, (x, y, w), &KINDS.map(|k| k.0), k, ink, paper);
                if let Some(i) = i {
                    f = match KINDS[i].1 { k @ ("polaroid" | "border") => Style::read(&step_of("frame", &[k])), k => Style { kind: k.into(), ..Style::default() } };
                }
                y += h + 14.0;
                y += p.say("Background", FALLBACK, 13.5, 600.0, x, y, w, false, ink, 0.92).1 + 6.0;
                let b = if f.back.contains('-') { 7 } else if f.back.starts_with('#') { 6 } else { BACKS.iter().position(|b| b.1 == f.back).unwrap_or(0) };
                let (h, i) = ui!().choice(p, 420, (x, y, w), &BACKS.map(|b| b.0), b, ink, paper);
                let own = |s: &Editor| (marks::hex(from_hsv(s.backs[0].hsv)), marks::hex(from_hsv(s.backs[1].hsv)));
                if let Some(i) = i {
                    f.back = match i { 6 => own(self).0, 7 => { let c = own(self); format!("{}-{}", c.0, c.1) } i => BACKS[i].1.into() };
                }
                y += h + 14.0;
                if f.back.starts_with('#') && f.kind != "polaroid" {
                    let two = f.back.contains('-');
                    if two {
                        if let Some(i) = ui!().segments(p, 440, x, y, 36.0, &["First", "Second"], self.back, ink, paper, Some(w)).1 { self.back = i; }
                        y += 46.0;
                    } else { self.back = 0; }
                    let (dt, still) = (self.win.ui.dt, self.win.ui.still);
                    let k = &mut self.backs[self.back];
                    k.chase(from_hsv(k.hsv), dt, still);
                    if k.draw(&mut self.win.ui, p, 450, area(x, y, w, 150.0), 1.0, true).is_some() {
                        let c = own(self);
                        f.back = if two { format!("{}-{}", c.0, c.1) } else { c.0 };
                    }
                    y += 166.0;
                }
                y += p.say("Shape", FALLBACK, 13.5, 600.0, x, y, w, false, ink, 0.92).1 + 6.0;
                let s = f.shape.map_or(0, |s| FRAMES.iter().position(|f| (f.1 - s).abs() < 0.01).unwrap_or(0));
                let (h, i) = ui!().choice(p, 460, (x, y, w), &names(&FRAMES), s, ink, paper);
                if let Some(i) = i { f.shape = Some(FRAMES[i].1).filter(|s| *s > 0.0); }
                y += h + 16.0;
                for (i, (n, v, most)) in [("Room around it", &mut f.pad, 40.0), ("Round corners", &mut f.radius, 20.0), ("Shadow", &mut f.shadow, 100.0)].into_iter().enumerate() {
                    let mut t = *v * 100.0;
                    if ui!().slide(p, 480 + i as u32 * 4, (x, y, w), n, &format!("{t:.0}"), &mut t, (0.0, most, 0.5), ink) { *v = t / 100.0; }
                    y += 55.0;
                }
                self.now.frame = Some(f);
                if ui!().button(p, 496, area(x, y + 4.0, w, 36.0), "No frame", 0.0, ink, paper) { self.now.frame = None; self.tool = 0; self.enter(); }
                y += 52.0;
            }
        }
        y - top
    }

    /// The two settings every brush has.
    fn brush_side(&mut self, p: &Pen, x: f32, mut y: f32, w: f32, ink: Rgb) -> f32 {
        let mut n = self.brush;
        if self.win.ui.slide(p, 704, (x, y, w), "Brush", &format!("{n:.0}"), &mut n, (4.0, 300.0, 1.0), ink) { self.brush = n; }
        y += 56.0;
        let mut n = self.soft * 100.0;
        if self.win.ui.slide(p, 708, (x, y, w), "Soft edge", &format!("{n:.0}"), &mut n, (0.0, 100.0, 1.0), ink) { self.soft = n / 100.0; }
        y + 58.0
    }

    /// A button that takes the picked mark away.
    fn gone(&mut self, p: &Pen, x: f32, y: f32, w: f32, ink: Rgb, paper: Rgb) -> f32 {
        if let Some(i) = self.picked {
            if self.win.ui.button(p, 330, area(x, y, w, 36.0), "Remove", 0.0, ink, paper) {
                let v = self.marks();
                if i < v.len() { v.remove(i); }
                self.picked = None;
            }
            return y + 44.0;
        }
        y
    }

    fn add_picture(&mut self) {
        let Ok(all) = desk::pick_files("Pick a picture", &["png", "jpg", "jpeg", "webp", "svg", "gif", "bmp"], false) else { return };
        let Some(f) = all.into_iter().next() else { return };
        let Ok(i) = gyre_tools::pic::open(&f) else { return self.say("This picture can not be opened") };
        let (w, h) = self.size_now();
        let (pw, ph) = (0.3, 0.3 * w / h * i.height() as f32 / i.width() as f32);
        let k = Mark { what: What::Picture(f), a: (0.5 - pw / 2.0, 0.5 - ph / 2.0), b: (0.5 + pw / 2.0, 0.5 + ph / 2.0), colour: self.colour, size: self.size, solid: false };
        self.lay(k);
    }
    fn lay(&mut self, k: Mark) {
        self.marks().push(k);
        self.pen = 6;
        self.picked = Some(self.now.marks(self.page).len() - 1);
    }

    /// Put the signature on the page, without the empty paper around it.
    fn put_sign(&mut self, shape: f32) {
        let all: Vec<Spot> = self.pad.iter().flatten().copied().collect();
        if all.len() < 3 { return self.say("Sign in the white field first"); }
        let lo = all.iter().fold((1.0f32, 1.0f32), |a, p| (a.0.min(p.0), a.1.min(p.1)));
        let hi = all.iter().fold((0.0f32, 0.0f32), |a, p| (a.0.max(p.0), a.1.max(p.1)));
        let (sw, sh) = ((hi.0 - lo.0).max(0.02), (hi.1 - lo.1).max(0.02));
        let strokes: Vec<Vec<Spot>> = self.pad.iter().filter(|s| !s.is_empty()).map(|s| s.iter().map(|p| ((p.0 - lo.0) / sw, (p.1 - lo.1) / sh)).collect()).collect();
        keep_sign(&self.pad);
        let (w, h) = self.size_now();
        let pw = 0.28;
        let ph = pw * w / h * (sh * shape) / sw;
        self.lay(Mark { what: What::Sign(strokes), a: (0.64, 0.92 - ph), b: (0.64 + pw, 0.92), colour: [0.05, 0.07, 0.2], size: 0.004, solid: false });
    }
}

/// The signature is kept on this PC only, in Gyre's own folder.
fn keep_sign(v: &[Vec<Spot>]) {
    let t = v.iter().map(|s| s.iter().map(|p| format!("{:.4},{:.4}", p.0, p.1)).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n");
    let _ = store::write(&store::home().join("signature.txt"), &t);
}
fn saved_sign() -> Option<Vec<Vec<Spot>>> {
    let t = std::fs::read_to_string(store::home().join("signature.txt")).ok()?;
    let v: Vec<Vec<Spot>> = t.lines().map(|l| l.split(' ').filter_map(|p| { let (a, b) = p.split_once(',')?; Some((a.parse().ok()?, b.parse().ok()?)) }).collect()).collect();
    (!v.is_empty()).then_some(v)
}

impl Panel for Editor {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        if let Some(r) = self.coming.as_ref().and_then(|r| r.try_recv().ok()) {
            self.coming = None;
            match r {
                Ok((i, full, pages)) => {
                    (self.base, self.full, self.pages) = (Some(Arc::new(i)), full, pages);
                    self.drawn = None;
                    if self.nth > 0 && self.shape > 0 && self.now.crop == WHOLE { self.reshape(); self.last = self.now.clone(); }
                }
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(r) = self.finding.as_ref().and_then(|r| r.try_recv().ok()) {
            self.finding = None;
            match r {
                Ok(v) if v.is_empty() => self.say("Nothing was found"),
                Ok(v) => { self.say(&format!("Found {}", v.len())); self.spots().extend(v); }
                Err(e) => self.say(&e),
            }
        }
        if let Some(r) = self.cutting.as_ref().and_then(|r| r.try_recv().ok()) {
            self.cutting = None;
            match r {
                Ok(m) => {
                    self.mask = Some(Arc::new(m));
                    self.now.cutout.get_or_insert_default().auto = true;
                    self.say(if self.now.cutout.as_ref().is_some_and(|k| k.repairing()) { "Subject removed" } else { "The background is gone. Paint to correct it" });
                }
                Err(e) => self.say(&e),
            }
        }
        // the first look goes by itself, or the window would open with nothing done
        if self.tool() == Tool::Erase && !self.sought && self.base.is_some() {
            if helper::is_ready(Helper::Cutout) && !self.now.cutout.as_ref().is_some_and(|k| k.repairing()) { self.cut_out(); } else { self.sought = true; }
        }
        if self.cutting.is_some() || self.finding.is_some() { self.note.1 = self.note.1.min(1.0); }
        // the newest state is drawn next; the ones in between are skipped
        if let Some(r) = self.work.as_ref().and_then(|r| r.try_recv().ok()) {
            self.work = None;
            match r {
                Ok((mut s, ready)) => {
                    let (w, h) = self.size_now();
                    let v = self.drawn.as_ref().map_or(&[][..], |d| d.0.marks(d.2));
                    self.holds = (v.len(), v.last().cloned());
                    // what this picture holds again need not be drawn over it any more
                    self.airs.retain(|a| Some(a.i) == self.left);
                    if let (Some(a), Some(alone)) = (self.airs.first_mut(), s.alone.take()) { a.wear(gpu, alone, w, h); }
                    self.before = s.before.take().map(|b| b.bitmap(&gpu.d2d)).transpose()?;
                    self.stats = s.stats;
                    self.grew = if self.drawn.as_ref().is_some_and(|d| !matches!(d.1, View::Done | View::Vector)) { self.grew } else { s.grew }; self.shown = Some((ready.bitmap(&gpu.d2d)?, (s.img.width() as f32, s.img.height() as f32), s.at));
                }
                Err(e) => self.say(&jobs::plain(&e)),
            }
        }
        let view = self.view();
        let count = self.now.marks(self.page).len();
        self.airs.retain(|a| a.i < count);
        // what the hand holds is not in the picture, so the picture need not be made again for every move
        let left = match &self.grab {
            Some(Grab::Drag | Grab::Stroke) => count.checked_sub(1),
            Some(Grab::Mark { .. } | Grab::Size { .. }) => self.airs.last().map(|a| a.i),
            _ => self.airs.last().filter(|a| a.drawn.is_none() || !a.there).map(|a| a.i),
        };
        let bare = left.map(|i| { let mut s = self.now.clone(); if let Some(v) = s.marks.get_mut(&self.page) { v.remove(i); } s });
        let want = bare.as_ref().unwrap_or(&self.now);
        // Keep brush feedback local while dragging. Only the released stroke needs LaMa.
        let mut fast;
        let want = if self.win.ui.input.down && self.tool() == Tool::Erase && want.cutout.as_ref().is_some_and(|c| c.behind == "inpaint") {
            fast = want.clone();
            fast.cutout.as_mut().unwrap().behind = "repair".into();
            &fast
        } else { want };
        if let (Some(b), None) = (&self.base, &self.work) {
            if self.drawn.as_ref().is_none_or(|d| d.0 != *want || d.1 != view || d.2 != self.page) {
                let (s, r) = channel();
                let (b, m, now, page, kept) = (b.clone(), self.mask.clone(), want.clone(), self.page, self.ground.clone());
                let air = left.filter(|_| self.airs.last().is_some_and(|a| a.drawn.is_none())).map(|i| (self.now.marks(page)[i].clone(), self.size_now()));
                self.left = left;
                self.drawn = Some((now.clone(), view, page));
                let look = (self.full, self.film());
                later(move || {
                    let _ = s.send(render_with(&kept, &b, m.as_ref(), &now, page, view, look).map(|mut d| {
                        d.alone = air.and_then(|(k, (w, h))| marks::alone(&k, w, h).ok().map(|(i, a)| (k, Ready::from(&i), a)));
                        let ready = Ready::from(&d.img);
                        (d, ready)
                    }));
                });
                self.work = Some(r);
            }
        }

        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, h) = self.win.begin(gpu, text, dress)?;
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let typing = self.win.ui.focus.is_some();
        let (left, right) = (138.0, 292.0);
        let view = area(left + 14.0, 14.0, w - left - right - 28.0, h - 28.0 - if self.pages > 1 { 48.0 } else { 0.0 });
        p.glass(view, 18.0, ink, paper, 1.0);

        // tools on the left
        let names: Vec<&str> = self.tools.iter().map(|t| t.name()).collect();
        if let Some(i) = self.win.ui.column_from(&p, 20, (12.0, 16.0, left - 12.0), &names, self.tool, ink, 39.0) { self.tool = i; self.enter(); }
        for (i, t) in self.tools.iter().enumerate() { self.icons.draw(&p, t.icon(), area(23.0, 16.0 + i as f32 * 40.0 + 9.0, 18.0, 18.0), ink, if i == self.tool { 1.0 } else { 0.84 }); }
        let (undo, redo) = (!self.past.is_empty() || self.now != self.last, !self.next.is_empty());
        let mut back = 0;
        if undo && self.win.ui.button(&p, 60, area(12.0, h - 96.0, left - 12.0, 36.0), "Undo", 0.0, ink, paper) { back = 1; }
        if redo && self.win.ui.button(&p, 62, area(12.0, h - 52.0, left - 12.0, 36.0), "Redo", 0.0, ink, paper) { back = 2; }

        // the picture
        if let Some((b, size, at)) = self.shown.clone() {
            let mut a = fit(view.grow(-18.0), size);
            // a small one is shown as small as it is, and the way there glides
            let sizing = self.tool() == Tool::Size;
            if sizing {
                let real = self.sized().0 as f32 / self.win.ui.scale;
                if real < a.w { let k = (real / a.w).max(24.0 / a.w); a = area(a.mid().0 - a.w * k / 2.0, a.mid().1 - a.h * k / 2.0, a.w * k, a.h * k); }
            }
            let still = self.win.ui.still || !sizing || self.glide[0].x == 0.0;
            for (s, to) in self.glide.iter_mut().zip([a.w, a.h]) { glide(s, to, self.win.ui.dt, still); }
            if sizing && (self.glide[0].x - a.w).abs() + (self.glide[1].x - a.h).abs() > 0.2 { self.moving = true; } else { self.moving = false; }
            let a = area(a.mid().0 - self.glide[0].x / 2.0, a.mid().1 - self.glide[1].x / 2.0, self.glide[0].x, self.glide[1].x);
            let (brushing, ui) = (self.brushing(), &mut self.win.ui);
            if brushing && ctrl && view.has(ui.input.at) && ui.input.turn != 0.0 {
                self.brush = (self.brush * 1.12f32.powf(ui.input.turn)).clamp(4.0, 300.0);
                ui.input.turn = 0.0;
            }
            if self.zooms() && view.has(self.win.ui.input.at) && self.win.ui.input.turn != 0.0 {
                // what is under the pointer stays under it
                let (k, o) = self.zoom;
                let new = (k * 1.25f32.powf(self.win.ui.input.turn)).clamp(1.0, 12.0);
                let q = (self.win.ui.input.at.0 - a.mid().0, self.win.ui.input.at.1 - a.mid().1);
                self.zoom = (new, (q.0 - (q.0 - o.0) * new / k, q.1 - (q.1 - o.1) * new / k));
                self.win.ui.input.turn = 0.0;
            }
            let (k, o) = &mut self.zoom;
            let room = |side: f32, all: f32| ((side * *k - all.min(side)) / 2.0).max(0.0);
            (o.0, o.1) = (o.0.clamp(-room(a.w, view.w), room(a.w, view.w)), o.1.clamp(-room(a.h, view.h), room(a.h, view.h)));
            // while the hand holds the picture it does not lag behind
            let held = matches!(self.grab, Some(Grab::Hand { .. }));
            for (s, to) in self.lens.iter_mut().zip([*k, o.0, o.1]) {
                glide(s, to, self.win.ui.dt, self.win.ui.still || held);
                self.moving |= (s.x - to).abs() > 0.002;
            }
            let [k, ox, oy] = [self.lens[0].x, self.lens[1].x, self.lens[2].x];
            let a = area(a.mid().0 + ox - a.w * k / 2.0, a.mid().1 + oy - a.h * k / 2.0, a.w * k, a.h * k);
            p.veil_across(view.grow(-1.0));
            // the corners of a picture that fills the panel are as round as the panel's
            let v = view.grow(-1.0);
            let (x, y) = (a.x.max(v.x), a.y.max(v.y));
            let seen = area(x, y, (a.x + a.w).min(v.x + v.w) - x, (a.y + a.h).min(v.y + v.h) - y);
            let radius = (17.0 - (x - v.x).max(y - v.y)).max(0.0);
            // Ink paths have no paper in the file. Keep them legible on dark skins.
            if self.tool() == Tool::Vector && self.now.vector.is_some_and(|t| matches!(t.mode, 3 | 4)) {
                p.fill(seen, radius, [1.0; 3], 1.0);
            }
            let comparing = self.tool() == Tool::Vector && self.now.vector.is_some() && self.before.is_some();
            if comparing && self.split > 0.0 {
                if self.split < 1.0 {
                    p.placed(&b, area(seen.x + self.split*seen.w, seen.y, seen.w*(1.0-self.split), seen.h), 0.0, a, 1.0);
                }
            } else { p.placed(&b, seen, radius, a, 1.0); }
            if comparing {
                if let Some(before) = &self.before {
                    // Clip the original over the result. Moving the divider needs no new trace.
                    if self.split > 0.0 {
                        let edge = seen.x + self.split * seen.w;
                        p.placed(before, area(seen.x, seen.y, edge-seen.x, seen.h), 0.0, a, 1.0);
                        if self.split < 1.0 {
                            p.line((edge,seen.y),(edge,seen.y+seen.h),2.0,[1.0;3],1.0);
                            p.fill(area(edge-14.0,seen.mid().1-14.0,28.0,28.0),14.0,[0.12;3],0.96);
                            p.mid("↔",15.0,600.0,edge,seen.mid().1,[1.0;3],1.0);
                        }
                    }
                    if self.win.ui.touch(873,seen).1 && unsafe { GetKeyState(VK_SPACE.0 as i32) } >= 0 {
                        self.split = ((self.win.ui.input.at.0-seen.x)/seen.w.max(1.0)).clamp(0.0,1.0);
                    }
                }
            }
            let pa = area(a.x + at.x * a.w, a.y + at.y * a.h, at.w * a.w, at.h * a.h);
            p.lift();
            p.veil_across(view);
            self.canvas(&p, view, pa, ink, paper);
            p.lift();
            if let Some(f) = self.fits(view) {
                p.fill(f, 12.0, paper, 0.86);
                if self.win.ui.button(&p, 74, f, "See it all", 0.0, ink, paper) { self.zoom = (1.0, (0.0, 0.0)); }
            }
        } else {
            let m = view.mid();
            let t = self.error.clone().unwrap_or_else(|| "Opening".into());
            p.mid(&t, 15.0, 500.0, m.0, m.1, ink, 0.86);
        }
        if self.pages > 1 {
            let (cx, cy) = (view.x + view.w / 2.0, h - 34.0);
            p.mid(&format!("Page {} of {}", self.page + 1, self.pages), 14.0, 600.0, cx, cy, ink, 1.0);
            let mut go = 0i32;
            for (i, d) in [(-1i32, -90.0f32), (1, 90.0)].into_iter().enumerate() {
                let a = area(cx + d.1 - 19.0, cy - 19.0, 38.0, 38.0);
                if self.win.ui.button(&p, 70 + i as u32, a, "", 0.0, ink, paper) { go = d.0; }
                self.win.ui.called(["The page before", "The next page"][i]);
                let (x, s) = (a.x + 19.0, d.0 as f32);
                p.line((x - 3.0 * s, cy - 6.0), (x + 3.0 * s, cy), 1.8, ink, 1.0);
                p.line((x + 3.0 * s, cy), (x - 3.0 * s, cy + 6.0), 1.8, ink, 1.0);
            }
            if !typing { go += self.win.ui.key(VK_NEXT) as i32 - self.win.ui.key(VK_PRIOR) as i32; }
            let to = (self.page as i32 + go).clamp(0, self.pages as i32 - 1) as usize;
            if to != self.page && self.coming.is_none() { self.page = to; self.picked = None; self.airs.clear(); self.load(); }
        }

        // settings on the right
        let x = w - right + 4.0;
        let sw = right - 26.0;
        p.say(if self.tool() == Tool::Vector && self.now.vector.is_some_and(|t| t.mode == 6) { "JPEG preview" } else if self.tool() == Tool::Erase && self.now.cutout.as_ref().is_some_and(|k| k.repairing()) { "Repair brush" } else { self.tool().name() }, &page.font, 24.0, 600.0, x, 16.0, sw, false, ink, 1.0);
        let many = self.files.len() > 1;
        let foot = if many { 224.0 } else { 150.0 };
        let v = area(x - 10.0, 56.0, sw + 20.0, h - 56.0 - foot);
        let mut s = self.scroll.clone();
        let off = self.win.ui.scroll(&p, v, &mut s);
        s.tall = self.side(&p, x, 62.0 - off, sw, ink, paper) + 16.0;
        self.scroll = s;
        self.win.ui.end_scroll(&p);
        if many {
            if let Some(i) = self.win.ui.segments(&p, 88, x, h - 214.0, 36.0, &["All at once", "One by one"], self.each as usize, ink, paper, Some(sw)).1 {
                self.each = i == 1;
                if !self.each && self.nth > 0 { self.files.drain(..self.nth); self.nth = 0; }
            }
            let name = self.files[self.nth].file_name().unwrap_or_default().to_string_lossy();
            let t = if self.each { format!("{} of {}, {name}", self.nth + 1, self.files.len()) } else { format!("Goes to all {} files", self.files.len()) };
            p.say(&t, FALLBACK, 13.0, 500.0, x, h - 168.0, sw, false, ink, 0.9);
        }
        let last = self.nth + 1 >= self.files.len();
        let ready = self.base.is_some() && self.now.changed();
        let solid = self.win.ui.flow(80, if ready { 1.0 } else { 0.25 }, 260.0, 30.0).clamp(0.0, 1.0);
        let mut save = self.win.ui.button(&p, 81, area(x, h - 144.0, sw, 40.0), if self.each && !last { "Save, then the next" } else if self.now.vector.is_some_and(|t| t.mode == 6) { "Save JPEG" } else if self.now.vector.is_some() { "Save SVG" } else { "Save" }, solid, ink, paper) && ready;
        let there = self.base.is_some() && self.copying.is_none();
        let mut copy = self.copy.draw(&p, &mut self.win.ui, 87, area(x, h - 98.0, sw, 40.0), there, ink, paper);
        let cw = if self.each { (sw - 8.0) / 2.0 } else { sw };
        let mut close = self.win.ui.button(&p, 83, area(x + sw - cw, h - 52.0, cw, 38.0), "Cancel", 0.0, ink, paper);
        let skip = self.each && self.win.ui.button(&p, 85, area(x, h - 52.0, cw, 38.0), "Skip", 0.0, ink, paper);
        self.note.1 += self.win.ui.dt;
        let o = ((2.6 - self.note.1) / 0.35).clamp(0.0, 1.0);
        if o > 0.0 && !self.note.0.is_empty() {
            let tw = p.wide(&self.note.0, 14.0, 600.0);
            let m = view.mid();
            p.fill(area(m.0 - tw / 2.0 - 18.0, view.y + view.h - 58.0, tw + 36.0, 40.0), 20.0, ink, 0.96 * o);
            p.mid(&self.note.0, 14.0, 600.0, m.0, view.y + view.h - 38.0, paper, o);
        }

        // keys
        if self.brushing() && !typing {
            for c in self.win.ui.input.chars.clone().chars() {
                match c {
                    '+' | ']' => self.brush = (self.brush * 1.15).min(300.0),
                    '-' | '[' => self.brush = (self.brush / 1.15).max(4.0),
                    'x' | 'X' if !ctrl => if self.tool() == Tool::Erase { self.restore = !self.restore } else { self.hiding = 3 - self.hiding },
                    _ => {}
                }
            }
        }
        let keys = self.win.ui.input.keys.clone();
        let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        for k in keys {
            match VIRTUAL_KEY(k) {
                VK_Z if ctrl && shift => back = 2,
                VK_Z if ctrl => back = 1,
                VK_Y if ctrl => back = 2,
                VK_S if ctrl => save = ready,
                VK_C if ctrl && !typing => copy = there && !self.copy.lively(),
                VK_RETURN if !typing || ctrl => save = ready,
                VK_DELETE | VK_BACK if !typing => {
                    if let Some(i) = self.picked.take() {
                        if self.tool() == Tool::Hide { let v = self.spots(); if i < v.len() { v.remove(i); } } else { let v = self.marks(); if i < v.len() { v.remove(i); } }
                    }
                }
                VK_ESCAPE => {
                    if typing { self.win.ui.focus = None; } else if self.picked.is_some() { self.picked = None; } else if !ready || self.leave || self.kept.as_ref() == Some(&self.now) { close = true; } else { self.leave = true; self.say("Press Esc again to leave without saving"); }
                }
                _ => {}
            }
        }
        if self.note.1 > 2.6 { self.leave = false; }
        match back { 1 => self.undo(), 2 => self.redo(), _ => {} }
        // a step back is what was there before the hand touched it
        if self.now != self.last && back == 0 {
            self.calm = if self.win.ui.input.down { 0.0 } else { self.calm + self.win.ui.dt };
            if self.calm > 0.35 || (!typing && !self.win.ui.input.down) {
                self.past.push(std::mem::replace(&mut self.last, self.now.clone()));
                if self.past.len() > 200 { self.past.remove(0); }
                self.next.clear();
                self.calm = 0.0;
            }
        }
        if let Some(r) = self.copying.as_ref().and_then(|r| r.try_recv().ok()) {
            self.copying = None;
            match r {
                Ok((r, files)) => self.copy.start(r, &self.rest, &self.slice, "Edited", files),
                Err(e) => app::send(app::Event::Tell("Not done".into(), jobs::plain(&e))),
            }
        }
        self.win.end(gpu)?;
        self.win.lively = self.copy.lively() || self.copying.is_some() || self.moving || self.coming.is_some() || self.work.is_some() || !self.airs.is_empty() || self.finding.is_some() || self.cutting.is_some() || self.note.1 < 3.0 || self.drawn.as_ref().is_some_and(|d| d.0 != self.now);
        if copy { self.copy(); }
        if save { self.save(); } else if skip { self.next_one(); } else if close { app::send(app::Event::Closed(self.win.hwnd.0 as isize)); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jpeg_comparison_shows_the_encoded_pixels() {
        let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(160, 100, |x, y| image::Rgb([(x*y) as u8,x as u8,y as u8])));
        let t = Trace { mode: 6, detail: 31, ..Trace::default() };
        let s = State { vector: Some(t), ..State::default() };
        let shown = render(&img, None, &s, 0, View::Vector, ((160,100),false)).unwrap();
        assert_eq!(t.step().args, ["jpg","31"]);
        let jpeg = gyre_tools::pic::jpg(&img,31).unwrap();
        assert!(shown.before.is_some() && shown.stats.contains("KB"));
        assert_eq!(shown.img, image::load_from_memory(&jpeg).unwrap().to_rgba8());
    }

    #[test]
    fn trace_preview_and_saved_paths_agree() {
        let d = std::env::temp_dir().join(format!("gyre-trace-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.png");
        let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(160, 100, |x, y|
            image::Rgb(if (20..140).contains(&x) && (30..34).contains(&y) { [12, 18, 30] } else { [255; 3] })));
        img.save(&f).unwrap();
        let never = gyre_tools::CancelToken::new();
        for mode in 0..5 {
            let s = State { vector: Some(Trace { mode, colors: 3, detail: 70, high: false }), ..State::default() };
            let shown = render(&img, None, &s, 0, View::Vector, ((160, 100), false)).unwrap().img;
            let r = Recipe(recipe(&s, None, Kind::Image, (160, 100), false, 0.0, &d).unwrap());
            let r = Recipe::parse(&r.to_string()).unwrap();
            let done = gyre_tools::run::run(std::slice::from_ref(&f), &r, &d, "", gyre_tools::Cx { say: &|_| {}, cancel: &never }).unwrap();
            let svg = std::fs::read_to_string(&done.files[0]).unwrap();
            assert!(svg.contains("<path") && !svg.contains("<image"), "{r}");
            assert_eq!(gyre_tools::svg::draw(&svg, 160, 100).unwrap(), shown, "{r}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    /// The recipe makes from the file what the window showed.
    #[test]
    fn what_is_saved_is_what_was_shown() {
        let d = std::env::temp_dir().join(format!("gyre-editor-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.png");
        let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(600, 400, |x, y| image::Rgb([(x / 3) as u8, (y / 2) as u8, 90])));
        img.save(&f).unwrap();
        let mut s = State { crop: area(0.1, 0.2, 0.5, 0.6), top: "Top".into(), frame: Some(Style::default()), ..State::default() };
        s.marks.insert(0, vec![Mark { what: What::Arrow, a: (0.2, 0.2), b: (0.7, 0.6), colour: [1.0, 0.0, 0.0], size: 0.02, solid: false }]);
        s.spots.insert(0, vec![area(0.6, 0.6, 0.3, 0.3)]);
        s.right(1.25);
        s.flip();
        s.look.contrast = 30.0;
        let shown = render(&img, None, &s, 0, View::Done, ((600, 400), false)).unwrap().img;
        let r = Recipe(recipe(&s, None, Kind::Image, (600, 400), false, 0.0, &d).unwrap());
        let r = Recipe::parse(&r.to_string()).unwrap();
        let out = d.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let never = gyre_tools::CancelToken::new();
        let done = gyre_tools::run::run(&[f], &r, &out, "", gyre_tools::Cx { say: &|_| {}, cancel: &never }).unwrap();
        let made = image::open(&done.files[0]).unwrap().to_rgba8();
        assert_eq!(made.dimensions(), shown.dimensions(), "{r}");
        let far = made.pixels().zip(shown.pixels()).filter(|(a, b)| a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 24)).count();
        assert!(far < (made.width() * made.height()) as usize / 200, "{far} pixels differ for {r}");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// What was erased and hidden by hand ends in the file where it was painted, also after the picture was cut and turned.
    #[test]
    fn what_was_painted_is_where_it_was_painted() {
        let d = std::env::temp_dir().join(format!("gyre-brush-{}", std::process::id()));
        std::fs::create_dir_all(d.join("out")).unwrap();
        let f = d.join("a.png");
        let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(600, 400, |x, y| image::Rgb([(x / 3) as u8, (y / 2) as u8, 90])));
        img.save(&f).unwrap();
        // what stands in front is the right half
        let mask = GrayImage::from_fn(600, 400, |x, _| image::Luma([if x < 300 { 0 } else { 255 }]));
        let pull = |x: f32, y: f32, on: bool| Stroke { path: vec![(x, y), (x + 0.1, y)], size: 0.12, soft: 0.2, on };
        let mut s = State { cutout: Some(Cut { behind: "remove".into(), auto: true, strokes: vec![pull(0.1, 0.3, true), pull(0.7, 0.7, false)] }), ..State::default() };
        s.veil = vec![pull(0.6, 0.2, true), pull(0.66, 0.2, false)];
        s.coarse = 0.08;
        s.spots.insert(0, vec![area(0.55, 0.1, 0.3, 0.2)]);
        let look = |s: &State| render(&img, Some(&mask), s, 0, View::Done, ((600, 400), false)).unwrap().img;
        let first = look(&s);
        let a = |x: u32, y: u32| first.get_pixel(x, y).0[3];
        assert_eq!((a(20, 200), a(90, 120), a(560, 200), a(450, 280)), (0, 255, 255, 0), "gone, brought back, in front, erased");
        for step in 0..3 {
            match step { 1 => { s.cut(area(0.05, 0.1, 0.9, 0.8)); s.right(600.0 * 0.9 / (400.0 * 0.8)); s.flip(); } 2 => { s.lean(7.0, (400.0, 600.0)); } _ => {} }
            let shown = look(&s);
            if step == 1 {
                // the same pixel after the picture was cut, turned and mirrored
                let (w, h) = shown.dimensions();
                for (x, y) in [(90.0f32, 120.0f32), (450.0, 280.0), (200.0, 200.0)] {
                    let (u, v) = ((x / 600.0 - 0.05) / 0.9, (y / 400.0 - 0.1) / 0.8);
                    let (u, v) = (v, u);
                    assert_eq!(shown.get_pixel((u * w as f32) as u32, (v * h as f32) as u32).0[3], first.get_pixel(x as u32, y as u32).0[3], "{x} {y}");
                }
            }
            let r = Recipe(recipe(&s, Some(&mask), Kind::Image, (600, 400), false, 0.0, &d).unwrap());
            let r = Recipe::parse(&r.to_string()).unwrap();
            let never = gyre_tools::CancelToken::new();
            let done = gyre_tools::run::run(&[f.clone()], &r, &d.join("out"), "", gyre_tools::Cx { say: &|_| {}, cancel: &never }).unwrap();
            let made = image::open(&done.files[0]).unwrap().to_rgba8();
            assert_eq!(made.dimensions(), shown.dimensions(), "{r}");
            let far = made.pixels().zip(shown.pixels()).filter(|(a, b)| a[3].abs_diff(b[3]) > 60 || a[3] > 200 && b[3] > 200 && a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 30)).count();
            assert!(far < (made.width() * made.height()) as usize / 100, "{far} pixels differ at {step} for {r}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Straightening moves what was painted with the picture under it.
    #[test]
    fn strokes_lean_with_the_picture() {
        let mut img = image::RgbImage::from_pixel(600, 400, image::Rgb([0, 0, 0]));
        for (x, y) in (0..14).flat_map(|x| (0..14).map(move |y| (x, y))) { img.put_pixel(150 + x, 100 + y, image::Rgb([255, 255, 255])); }
        let img = DynamicImage::ImageRgb8(img);
        let mut s = State { veil: vec![Stroke { path: vec![(157.0 / 600.0, 107.0 / 400.0)], size: 0.1, soft: 0.0, on: true }], ..State::default() };
        for t in [9.0, -4.0, 0.0] {
            s.lean(t, (600.0, 400.0));
            let i = turned(&img, &s).to_rgb8();
            let (n, x, y) = i.enumerate_pixels().filter(|p| p.2[0] > 128).fold((0.0, 0.0, 0.0), |a, p| (a.0 + 1.0, a.1 + p.0 as f32, a.2 + p.1 as f32));
            let p = s.veil[0].path[0];
            assert!((x / n - p.0 * 600.0).abs() < 2.0 && (y / n - p.1 * 400.0).abs() < 2.0, "{t}: the picture is at {} {}, the stroke at {} {}", x / n, y / n, p.0 * 600.0, p.1 * 400.0);
        }
        assert!((s.veil[0].size - 0.1).abs() < 1e-4);
    }

    /// Every way to a new size gives the file the size the window says.
    #[test]
    fn a_new_size_is_the_one_that_was_shown() {
        let d = std::env::temp_dir().join(format!("gyre-sizes-{}", std::process::id()));
        std::fs::create_dir_all(d.join("out")).unwrap();
        let f = d.join("a.png");
        let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(601, 403, |x, y| image::Rgb([(x / 3) as u8, (y / 2) as u8, 90])));
        img.save(&f).unwrap();
        let z = |w: u32, h: u32, by: By, how: &'static str| Size { w, h, by, how, back: "#102030".into() };
        let never = gyre_tools::CancelToken::new();
        for (z, crop, want) in [
            (z(300, 1, By::Width, ""), WHOLE, (300, 201)),
            (z(9, 6, By::Width, "stretch"), WHOLE, (9, 6)),
            (z(1, 200, By::Height, ""), WHOLE, (298, 200)),
            (z(320, 320, By::Box, ""), WHOLE, (320, 215)),
            (z(1, 1, By::Percent(37.0), ""), WHOLE, (222, 149)),
            (z(200, 200, By::Free, "stretch"), WHOLE, (200, 200)),
            (z(200, 300, By::Free, "fill"), area(0.1, 0.2, 0.5, 0.6), (200, 300)),
            (z(320, 180, By::Free, "pad"), area(0.0, 0.0, 0.5, 1.0), (320, 180)),
        ] {
            let s = State { size: Some(z.clone()), crop, ..State::default() };
            let shown = render(&img, None, &s, 0, View::Done, ((601, 403), false)).unwrap().img;
            assert_eq!(shown.dimensions(), want, "{z:?}");
            let r = Recipe(recipe(&s, None, Kind::Image, (601, 403), false, 0.0, &d).unwrap());
            let r = Recipe::parse(&r.to_string()).unwrap();
            let done = gyre_tools::run::run(&[f.clone()], &r, &d.join("out"), "", gyre_tools::Cx { say: &|_| {}, cancel: &never }).unwrap();
            let made = image::open(&done.files[0]).unwrap().to_rgba8();
            assert_eq!(made.dimensions(), want, "{r}");
            let far = made.pixels().zip(shown.pixels()).filter(|(a, b)| a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 24)).count();
            assert!(far <= (want.0 * want.1) as usize / 100, "{far} pixels differ for {r}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Words that are dragged follow in every picture, the picture below is not made again for every move, and at the end they are in it.
    #[test]
    fn words_follow_the_hand() {
        use crate::ui::Heard;
        let d = std::env::temp_dir().join(format!("gyre-air-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.png");
        image::RgbImage::from_fn(1500, 1000, |x, y| image::Rgb([(x / 6) as u8, (y / 4) as u8, 90])).save(&f).unwrap();
        let (gpu, text) = (Gpu::new().unwrap(), Text::new().unwrap());
        let dress = crate::shot::test_dress(&gpu).unwrap();
        let mut e = Editor::new(&gpu, vec![f], "text", &Slice::default(), Recipe::default()).unwrap();
        let rest = |e: &mut Editor| for i in 0.. {
            e.frame(&gpu, &text, &dress).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(5));
            if e.shown.is_some() && e.work.is_none() && e.airs.is_empty() && e.drawn.as_ref().is_some_and(|d| d.0 == e.now) { break; }
            assert!(i < 3000, "it never comes to rest");
        };
        let words = |t: &str, a: Spot| Mark { what: What::Text { text: t.into(), font: 0, style: 1 }, a, b: (0.0, 0.0), colour: [1.0; 3], size: 0.06, solid: false };
        e.now.marks.insert(0, vec![words("Hello", (0.3, 0.3)), words("There", (0.7, 0.7))]);
        rest(&mut e);
        // where a place of the picture is in the window
        let k = e.win.ui.scale;
        let (w, h) = (e.win.surface.size.0 as f32 / k, e.win.surface.size.1 as f32 / k);
        let a = fit(area(152.0, 14.0, w - 138.0 - 292.0 - 28.0, h - 28.0).grow(-18.0), (1500.0, 1000.0));
        let at = |s: Spot| Heard::Move(((a.x + s.0 * a.w) * k).round() as i32, ((a.y + s.1 * a.h) * k).round() as i32);
        e.win.hear(at((0.3, 0.3)));
        e.win.hear(Heard::Down);
        e.frame(&gpu, &text, &dress).unwrap();
        assert_eq!((e.picked, e.airs.len()), (Some(0), 0), "a click alone lifts nothing");
        let (mut made, mut was) = (0, 0.3);
        let mut slow: Vec<f32> = vec![];
        for n in 1..=60 {
            let x = 0.3 + n as f32 * 0.005;
            e.win.hear(at((x, 0.4)));
            let (before, t) = (e.drawn.clone().map(|d| d.0), std::time::Instant::now());
            e.frame(&gpu, &text, &dress).unwrap();
            slow.push(t.elapsed().as_secs_f32() * 1000.0);
            if e.drawn.clone().map(|d| d.0) != before { made += 1; }
            let air = &e.airs[0];
            // The grab and move are both rounded to physical pixels. Check the
            // actual destination, then check it against the ideal drag within one pixel.
            let goal = e.now.marks(0)[0].a.0;
            assert!((goal - x).abs() * a.w * k <= 1.001, "the cursor is at {x}, destination {goal}");
            assert!(air.mid.0 >= was - 1e-4 && air.mid.0 <= goal + 1e-4, "{} after {was}, destination {goal}", air.mid.0);
            was = air.mid.0;
            std::thread::sleep(std::time::Duration::from_millis(7));
        }
        assert!(made <= 1, "the picture was made {made} times");
        assert!(0.6 - was < 0.05, "it hangs behind: {was}");
        let wait = std::time::Instant::now();
        while e.airs[0].drawn.is_none() {
            assert!(wait.elapsed().as_secs() < 15, "the text never appeared");
            e.frame(&gpu, &text, &dress).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(0.6 - e.airs[0].mid.0 < 0.05, "the text jumped back when it appeared");
        slow.sort_by(f32::total_cmp);
        eprintln!("a picture of the window while dragging: {:.1} ms in the middle, {:.1} ms for the slowest", slow[30], slow[59]);
        e.win.hear(Heard::Up);
        rest(&mut e);
        assert!((e.now.marks(0)[0].a.0 - 0.6).abs() < 0.01 && e.holds.0 == 2, "{:?}", e.now.marks(0)[0].a);
        // the same by its corner
        let p = e.now.marks(0)[0].place(1500.0, 1000.0);
        e.win.hear(at((p.x + p.w, p.y + p.h)));
        e.win.hear(Heard::Down);
        e.frame(&gpu, &text, &dress).unwrap();
        for n in 1..=40 {
            e.win.hear(at((p.x + p.w * (1.0 + n as f32 * 0.02), p.y + p.h * (1.0 + n as f32 * 0.02))));
            e.frame(&gpu, &text, &dress).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(7));
        }
        e.win.hear(Heard::Up);
        rest(&mut e);
        let size = e.now.marks(0)[0].size;
        assert!((size / 0.06 - 1.8).abs() < 0.03, "{size}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn turning_four_times_and_mirroring_twice_changes_nothing() {
        let mut s = State { crop: area(0.1, 0.2, 0.5, 0.6), tilt: 3.0, ..State::default() };
        let mut shape = 1.25;
        for _ in 0..4 { s.right(shape); shape = 1.0 / shape; }
        s.flip();
        s.flip();
        assert_eq!((s.turn, s.mirror, s.tilt), (0, false, 3.0));
        assert!((s.crop.x - 0.1).abs() < 1e-5 && (s.crop.h - 0.6).abs() < 1e-5);
    }
}
