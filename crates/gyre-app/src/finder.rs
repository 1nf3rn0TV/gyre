//! Everything the wheels can do for these files, found by typing. The wheel folds into a small dock with a field and
//! what fits under it.

use crate::text::FALLBACK;
use crate::ui::*;
use crate::words::tr;
use gyre_tools::menu::{also, Page, Slice};
use gyre_wheel::Spring;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_BACK, VK_CONTROL};

const WIDE: f32 = 500.0;
const FIELD: f32 = 60.0;
const ROW: f32 = 44.0;
/// So many lines are in sight.
const MOST: usize = 6;
const FOOT: f32 = 36.0;
const LONGEST: usize = 48;

/// Lower case and without accents, so "détourer" is found by "detourer".
pub fn plain(t: &str) -> String {
    t.chars().flat_map(char::to_lowercase).flat_map(|c| {
        let s: &str = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a", 'ç' => "c", 'è' | 'é' | 'ê' | 'ë' => "e", 'ì' | 'í' | 'î' | 'ï' => "i", 'ñ' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => "o", 'ù' | 'ú' | 'û' | 'ü' => "u", 'ý' | 'ÿ' => "y", 'œ' => "oe", 'æ' => "ae", 'ß' => "ss",
            _ => return vec![c],
        };
        s.chars().collect()
    }).collect()
}

fn words(t: &str) -> Vec<String> {
    plain(t).split(|c: char| !c.is_alphanumeric() && c != ':' && c != '.').map(|w| w.trim_matches(['.', ':'])).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// One letter wrong, missing, too many or in the wrong place.
fn slip(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[same..], &b[same..]);
    let rest = |v: &[char], n: usize| v.get(n..).unwrap_or_default().to_vec();
    rest(x, 1) == rest(y, 1) || *x == rest(y, 1)[..] || rest(x, 1)[..] == *y || (x.len() > 1 && y.len() > 1 && x[0] == y[1] && x[1] == y[0] && x[2..] == y[2..])
}

pub struct Entry {
    pub slice: Slice,
    pub title: String,
    pub page: usize,
    /// It opens a window instead of starting at once.
    pub window: bool,
    /// Words it is found by, and how much each kind of them counts.
    by: [(f32, Vec<String>); 4],
}

impl Entry {
    fn new(page: usize, slice: Slice, of: Option<&Slice>) -> Entry {
        let says = tr(&slice.says).into_owned();
        let both = |t: &str| { let mut w = words(&tr(t)); w.extend(words(t)); w };
        let mut c = says.chars();
        let title = c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect());
        let window = opens(&slice.recipe);
        let mut near = both(&slice.label);
        near.extend(of.map(|o| both(&o.label)).unwrap_or_default());
        let by = [(100.0, both(&slice.says)), (74.0, near), (50.0, also(&slice.recipe).flat_map(words).collect()), (34.0, both(Page::ALL[page].name()))];
        Entry { slice, title, page, window, by }
    }

    /// How well all of these words fit, or nothing. `loose` forgives a slip of the finger.
    fn fits(&self, want: &[String], loose: bool) -> Option<f32> {
        let mut all = 0.0;
        for w in want {
            let mut best = 0.0f32;
            for (worth, words) in &self.by {
                for (n, h) in words.iter().enumerate() {
                    // what the name begins with counts a little more than what comes later in it
                    let part = if h == w { 1.0 } else if h.starts_with(w.as_str()) { 0.84 } else if w.len() > 2 && h.contains(w.as_str()) { 0.36 }
                        else if loose && w.chars().count() > 3 && slip(w, &h.chars().take(w.chars().count().max(h.chars().count().min(w.chars().count() + 1))).collect::<String>()) { 0.3 } else { continue };
                    best = best.max(worth * part - n.min(3) as f32);
                }
            }
            if best <= 0.0 { return None; }
            all += best;
        }
        Some(all)
    }
}

/// Does this open a window with choices?
pub fn opens(recipe: &str) -> bool {
    let mut w = recipe.split(' ');
    match w.next().unwrap_or_default() { "edit" | "formats" | "facts" | "order" => true, "rename" | "send" | "paper" => w.next().is_none(), _ => recipe.contains("\"?") }
}

pub struct Finder {
    pub line: Field,
    /// Ctrl was not held all the time since the search began, so with a letter it is meant.
    free: bool,
    all: Vec<Entry>,
    hits: Vec<usize>,
    on: usize,
    /// What was picked last for this kind of file, so that it comes first.
    again: Option<String>,
    /// How far the lines are moved up.
    off: Spring,
    to: f32,
    caret: Spring,
    calm: f32,
    /// Where the pointer rested when a key was pressed. It picks nothing until it is moved.
    rest: Option<(i32, i32)>,
    pub glass: Option<ID2D1Bitmap1>,
    dock: Area,
    list: Area,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit { Line(usize), Dock, Out }

impl Finder {
    pub fn new(wheels: Vec<(usize, Vec<Slice>)>, more: Vec<Slice>, again: Option<String>) -> Finder {
        let mut all: Vec<Entry> = vec![];
        let mut add = |page: usize, s: Slice, of: Option<&Slice>| {
            let s = Slice { subs: vec![], ..s };
            if !all.iter().any(|e| e.slice.recipe == s.recipe) { all.push(Entry::new(page, s, of)); }
        };
        for (page, slices) in wheels {
            for mut s in slices {
                let subs = std::mem::take(&mut s.subs);
                // "Rotate, right" says more than "Rotate". A window is better known by the name of the tool
                if opens(&s.recipe) || !subs.iter().any(|c| c.recipe == s.recipe) { add(page, s.clone(), None); }
                for c in subs { add(page, c, Some(&s)); }
            }
        }
        for s in more { add(0, s, None); }
        let mut f = Finder { line: Field::default(), free: false, all, hits: vec![], on: 0, again, off: Spring::at(0.0), to: 0.0, caret: Spring::at(0.0), calm: 0.0, rest: Some(crate::overlay::cursor()), glass: None, dock: Area::default(), list: Area::default() };
        f.seek();
        f
    }

    fn seek(&mut self) {
        let want = words(&self.line.text);
        let again = |e: &Entry| if self.again.as_deref() == Some(&e.slice.recipe) { 6.0 } else { 0.0 };
        for loose in [false, true] {
            let mut v: Vec<(f32, usize)> = self.all.iter().enumerate().filter_map(|(i, e)| Some((e.fits(&want, loose)? + again(e), i))).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            self.hits = v.into_iter().map(|h| h.1).collect();
            if !self.hits.is_empty() { break; }
        }
        (self.on, self.to) = (0, 0.0);
        self.off = Spring::at(0.0);
    }

    fn touched(&mut self) {
        self.calm = 0.0;
        self.rest = Some(crate::overlay::cursor());
    }

    pub fn write(&mut self, c: char) {
        let l = &mut self.line;
        let (a, b) = l.picked();
        let stays = l.text.chars().count() + a - b;
        if stays < LONGEST && !(c == ' ' && a == 0) {
            l.insert(c.encode_utf8(&mut [0; 4]));
            self.seek();
        }
        self.touched();
    }

    /// A key that changes what is written, or walks in it. False when there was nothing left to take away.
    pub fn edit(&mut self, vk: u16, ctrl: bool, shift: bool) -> bool {
        self.touched();
        if vk == VK_BACK.0 && self.line.text.is_empty() { return false; }
        let mut i = Input { keys: vec![vk], ..Default::default() };
        if self.line.hear_with(&mut i, (ctrl, shift, false)) {
            if self.line.text.chars().count() > LONGEST { let t: String = self.line.text.chars().take(LONGEST).collect(); self.line.set(&t); }
            self.seek();
        }
        true
    }

    /// During a drag Ctrl can still be down from opening the wheel. Then it means nothing.
    pub fn means_ctrl(&self) -> bool {
        self.free
    }

    pub fn walk(&mut self, by: isize) {
        self.touched();
        if !self.hits.is_empty() { self.go((self.on as isize + by).clamp(0, self.hits.len() as isize - 1) as usize); }
    }

    fn go(&mut self, to: usize) {
        self.on = to;
        let (y, view) = (to as f32 * ROW, MOST as f32 * ROW);
        self.to = self.to.min(y).max(y + ROW - view).max(0.0);
    }

    pub fn picked(&self) -> Option<&Entry> {
        self.hits.get(self.on).map(|i| &self.all[*i])
    }

    /// Everything that is found, and which one is picked, for a screen reader.
    pub fn told(&self) -> Vec<(String, String)> {
        self.hits.iter().take(40).map(|i| (self.all[*i].title.clone(), tr(Page::ALL[self.all[*i].page].name()).into_owned())).collect()
    }

    pub fn hit(&self, at: (f32, f32)) -> Hit {
        if self.list.has(at) {
            let i = ((at.1 - self.list.y + self.off.x) / ROW) as usize;
            if i < self.hits.len() { return Hit::Line(i); }
        }
        if self.dock.has(at) { Hit::Dock } else { Hit::Out }
    }

    pub fn rest(&mut self, at: Option<(i32, i32)>) {
        self.rest = at;
    }

    /// The pointer is here. It picks the line under it once it has been moved.
    pub fn point(&mut self, screen: (i32, i32), at: (f32, f32)) {
        match self.rest {
            Some(r) if (screen.0 - r.0).abs().max((screen.1 - r.1).abs()) < 5 => return,
            Some(_) => self.rest = None,
            None => {}
        }
        if let Hit::Line(i) = self.hit(at) { self.on = i; }
    }

    /// `at` is the middle of the wheel, `room` how wide the window is, `behind` where the photo of the screen lies.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, p: &Pen, ui: &mut Ui, page: &gyre_skin::Page, at: (f32, f32), room: f32, behind: Area, open: f32, hint: &str) {
        let (ink, paper) = colours(page);
        let (dt, still) = (ui.dt, ui.still);
        let w = WIDE.min(room - 20.0);
        let lines = self.hits.len().min(MOST).max(1) as f32;
        let tall = ui.flow(40, lines * ROW, 420.0, 38.0);
        let full = FIELD + MOST as f32 * ROW + 16.0 + FOOT;
        // the field stays where it is while the list grows and shrinks under it
        let a = area(at.0 - w / 2.0, at.1 - full / 2.0 + (1.0 - open) * 14.0, w, FIELD + tall + 14.0 + FOOT);
        self.dock = a;
        self.list = area(a.x + 8.0, a.y + FIELD + 6.0, a.w - 16.0, tall);
        let r = 20.0;
        for i in 0..7 { p.fill(area(a.x, a.y + 5.0, a.w, a.h).grow(2.0 + i as f32 * 3.4), r + i as f32 * 3.0, [0.0; 3], 0.05 * open); }
        p.dim(area(a.x - 4.0, a.y - 4.0, a.w + 8.0, a.h + 8.0), open);
        match &self.glass {
            Some(g) => { p.placed(g, a, r, behind, 1.0); p.fill(a, r, paper, 0.74); }
            None => p.fill(a, r, paper, 0.97),
        }
        p.fill(a, r, ink, 0.045);
        p.glow(a, r, (a.x + a.w * 0.2, a.y), 330.0, ui.tone.mark, 0.10);
        p.rim(a, r, 1.0, ink, 0.30, 0.09);

        // the glass to look through, and what is written
        let (mx, my) = (a.x + 30.0, a.y + FIELD / 2.0);
        p.ring(area(mx - 8.5, my - 8.5, 14.0, 14.0), 7.0, 1.9, ink, 0.86);
        p.line((mx + 3.6, my + 3.6), (mx + 8.6, my + 8.6), 1.9, ink, 0.86);
        let (tx, size) = (a.x + 54.0, 19.0);
        let wide = |t: &str| p.text.line(&format!("{t}\u{200b}."), FALLBACK, size * p.s, 500.0, 9000.0, false).map_or(0.0, |l| l.w / p.s) - p.text.line(".", FALLBACK, size * p.s, 500.0, 90.0, false).map_or(0.0, |l| l.w / p.s);
        let row = p.text.line("Ag", FALLBACK, size * p.s, 500.0, 900.0, false).map_or(size * 1.3, |l| l.h / p.s);
        if unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) } >= 0 { self.free = true; }
        let f = &self.line;
        let to = wide(f.upto(f.at));
        let inside = a.w - 54.0 - 22.0;
        let slide = (to - inside + 2.0).max(0.0);
        if still { self.caret = Spring::at(to) } else { for _ in 0..4 { self.caret.step(to, 900.0, 58.0, dt / 4.0); } }
        self.calm += dt;
        let ty = my - row / 2.0;
        p.veil_across(area(tx - 2.0, a.y, inside + 4.0, FIELD));
        let (from, end) = f.picked();
        let mark = ui.flow(42, (from != end) as i32 as f32, 700.0, 50.0).clamp(0.0, 1.0);
        if from != end {
            let (l, r) = (wide(f.upto(from)), wide(f.upto(end)));
            p.fill(area(tx - slide + l - 2.0, ty - 1.0, r - l + 4.0, row + 2.0), 6.0, ui.tone.mark, 0.42 * mark);
        }
        if f.text.is_empty() {
            p.say("Search all tools and formats", FALLBACK, size, 400.0, tx + 3.0, ty, inside, false, ink, 0.62);
        } else if let Ok(l) = p.text.line(&f.text, FALLBACK, size * p.s, 500.0, 9000.0, false) {
            l.draw(p.d, (tx - slide) * p.s, ty * p.s, ink, 1.0);
        }
        let blink = if self.calm < 0.5 || still { 1.0 } else { 0.5 + 0.5 * ((self.calm - 0.5) * 5.4).cos() };
        p.fill(area(tx - slide + self.caret.x - 0.2, ty + 1.0, 2.0, row - 2.0), 1.0, ui.tone.mark, blink);
        p.lift();
        p.fill(area(a.x + 1.0, a.y + FIELD - 0.5, a.w - 2.0, 1.0), 0.0, ink, 0.10);

        // what fits
        if still { self.off = Spring::at(self.to) } else { for _ in 0..4 { self.off.step(self.to, 520.0, 44.0, dt / 4.0); } }
        let off = self.off.x;
        let l = self.list;
        if self.hits.is_empty() {
            p.say("Nothing like that for this file", FALLBACK, 15.0, 400.0, l.x + 14.0, l.y + 12.0, l.w - 28.0, false, ink, 0.86);
        } else {
            let below = (self.hits.len() as f32 * ROW - l.h - off).clamp(0.0, 20.0);
            p.veil(l, off.clamp(0.0, 20.0), below);
            let y = ui.flow(41, self.on as f32 * ROW, 640.0, 46.0);
            ui.beam(p, area(l.x, l.y + y - off + 1.0, l.w, ROW - 2.0), 12.0, ink);
            for (i, e) in self.hits.iter().enumerate().skip((off / ROW).max(0.0) as usize).take(MOST + 2) {
                let e = &self.all[*e];
                let y = l.y + i as f32 * ROW - off;
                let kind = if e.window { "Window" } else { Page::ALL[e.page].name() };
                let mut end = l.x + l.w - 14.0;
                if e.window {
                    // a small window, so it is clear that nothing happens yet
                    let b = area(end - 16.0, y + ROW / 2.0 - 6.5, 16.0, 13.0);
                    p.ring(b, 3.0, 1.5, ink, 0.86);
                    p.fill(area(b.x + 1.0, b.y + 3.4, b.w - 2.0, 1.4), 0.0, ink, 0.86);
                    end -= 24.0;
                }
                let kw = p.wide(kind, 13.0, 500.0);
                p.say(kind, FALLBACK, 13.0, 500.0, end - kw, y + 14.0, kw + 4.0, false, ink, 0.74);
                p.name(&e.title, FALLBACK, 15.5, 560.0, l.x + 14.0, y + 11.5, end - kw - l.x - 34.0, false, ink, 1.0);
            }
            p.lift();
        }
        p.say(hint, FALLBACK, 12.5, 400.0, a.x + 22.0, a.y + a.h - FOOT + 8.0, a.w - 44.0, false, ink, 0.74);
        p.lift();
    }
}

/// The photo of the screen, small and soft, to put behind the glass of the dock.
pub fn frost(px: &[u8], side: u32) -> Option<image::RgbaImage> {
    const BY: u32 = 12;
    let n = side / BY;
    if n < 2 || px.len() < (side * side * 4) as usize { return None; }
    let mut out = image::RgbaImage::new(n, n);
    for (x, y, o) in out.enumerate_pixels_mut() {
        let mut sum = [0u32; 3];
        for dy in 0..BY {
            let at = (((y * BY + dy) * side + x * BY) * 4) as usize;
            for q in px[at..at + (BY * 4) as usize].chunks_exact(4) { for (s, v) in sum.iter_mut().zip(q) { *s += *v as u32; } }
        }
        // the photo is blue first
        let [b, g, r] = sum.map(|s| (s / (BY * BY)) as u8);
        *o = image::Rgba([r, g, b, 255]);
    }
    Some(image::imageops::blur(&out, 1.3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gyre_tools::menu;

    fn found(file: &str, what: &str) -> Vec<String> {
        let files = [std::path::PathBuf::from(file)];
        let wheels = (0..Page::ALL.len()).map(|p| (p, menu::wheel(Page::ALL[p], &files))).collect();
        let more = menu::common(&files).into_iter().map(menu::plain).collect();
        let mut f = Finder::new(wheels, more, None);
        what.chars().for_each(|c| f.write(c));
        f.hits.iter().map(|i| f.all[*i].slice.recipe.clone()).collect()
    }

    #[test]
    fn typing_finds_what_people_mean() {
        for (file, what, first) in [
            ("a.jpg", "upscale", "upscale 2x"), ("a.jpg", "4x", "upscale 4x"), ("a.mp4", "gif", "to gif"), ("a.jpg", "png", "to png"),
            ("a.jpg", "resize", "edit size"), ("a.jpg", "square", "crop square"), ("a.jpg", "meme", "edit meme"), ("a.mp4", "mute", "sound mute"),
            ("a.jpg", "detourer", "background remove"), ("a.jpg", "Détourer", "background remove"), ("a.jpg", "ocr", "read"), ("a.jpg", "rename", "rename"),
            ("a.jpg", "tiff", "to tiff"), ("a.jpg", "200 kb", "compress 200kb"), ("a.mp4", "8 mb", "compress 8mb"), ("a.jpg", "brush", "edit draw"),
        ] {
            assert_eq!(found(file, what).first().map(String::as_str), Some(first), "{what} for {file}: {:?}", found(file, what).iter().take(5).collect::<Vec<_>>());
        }
        assert!(found("a.jpg", "convert").iter().take(6).all(|r| r.starts_with("to ")));
        assert!(found("a.jpg", "blur").iter().any(|r| r == "background blur") && found("a.jpg", "blur").iter().any(|r| r == "hide faces"));
        assert!(found("a.jpg", "zzzz").is_empty());
    }

    /// Ctrl + A marks everything, and the next letter or Backspace takes its place.
    #[test]
    fn the_text_can_be_marked_and_replaced() {
        let mut f = Finder::new(vec![(0, gyre_tools::menu::wheel(Page::ALL[0], &["a.jpg".into()]))], vec![], None);
        "gif".chars().for_each(|c| f.write(c));
        assert!(f.edit(0x41, true, false));
        assert_eq!(f.line.picked(), (0, 3));
        f.write('p');
        assert_eq!((f.line.text.as_str(), f.line.picked()), ("p", (1, 1)));
        "ng".chars().for_each(|c| f.write(c));
        // to the front and a letter there
        assert!(f.edit(0x24, false, false));
        f.write(' ');
        f.write('x');
        assert_eq!(f.line.text, "xpng");
        assert!(f.edit(0x41, true, false) && f.edit(VK_BACK.0, false, false) && f.line.text.is_empty());
        assert!(!f.edit(VK_BACK.0, false, false), "with nothing left it goes back to the wheel");
        (0..90).for_each(|_| f.write('a'));
        assert_eq!(f.line.text.len(), LONGEST);
    }

    #[test]
    fn a_slip_of_the_finger_is_forgiven() {
        for (what, first) in [("upscal", "upscale 2x"), ("upsacle", "upscale 2x"), ("comprss", "compress"), ("rotatte", "rotate right")] {
            assert!(found("a.jpg", what).first().is_some_and(|r| r.starts_with(first.split(' ').next().unwrap())), "{what}: {:?}", found("a.jpg", what).iter().take(3).collect::<Vec<_>>());
        }
        assert!(slip("gfi", "gif") && slip("gif", "giff") && !slip("gif", "png"));
    }

    #[test]
    fn everything_is_there_once() {
        let mut all = found("a.jpg", "");
        let n = all.len();
        assert!(n > 80, "{n}");
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
    }

    #[test]
    fn windows_are_known() {
        assert!(opens("edit size") && opens("compress \"?size:Largest size\"") && opens("rename") && !opens("rename \"{date}\"") && !opens("to jpg"));
    }

    #[test]
    fn the_photo_gets_small_and_keeps_its_colours() {
        let px: Vec<u8> = (0..48 * 48).flat_map(|_| [10, 20, 200, 0]).collect();
        let f = frost(&px, 48).unwrap();
        assert_eq!((f.width(), f.get_pixel(2, 2).0), (4, [200, 20, 10, 255]));
    }
}
