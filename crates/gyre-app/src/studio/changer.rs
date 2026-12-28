//! The skin changer: a key on either side of the wheel, a strip of small wheels under it that glides, and a page with
//! all of them.

use super::*;
use crate::gpu::Canvas;
use std::hash::{Hash, Hasher};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

/// The small wheel in the middle of the strip, the ones far from it, and the room between them.
const BIG: f32 = 92.0;
const SMALL: f32 = 56.0;
const GAP: f32 = 15.0;
/// The middle of the strip and the line under it, from the bottom of the window.
pub(super) const STRIP: f32 = 112.0;
const LINE: f32 = 42.0;
/// How much of the window's height the strip needs.
pub(super) const UNDER: f32 = 172.0;
/// Half as wide as an arrow key.
const ARROW: f32 = 23.0;

/// The numbers of the controls. The keys that take a skin away come first.
pub(super) const KEYS: u32 = 5_000_000;
const TILES: u32 = KEYS + 10_000;
const LIT: u32 = KEYS + 20_000;
const OTHERS: u32 = KEYS + 90_000;
const FIND: u32 = OTHERS + 40;

pub(super) struct Changer {
    /// Where the strip stands and where it goes, counted in skins. It goes round, so the last one is next to the first.
    at: Spring,
    to: f32,
    /// The skin in the middle. The page follows once the hand is calm.
    pub aim: usize,
    calm: f32,
    since: f32,
    /// The arrow that is held down, and when it counts again.
    hold: (u32, f32),
    turned: f32,
    minis: HashMap<String, Wheel>,
    /// The name under the strip, and how much of it is there.
    said: (usize, f32),
    /// The page with all skins.
    pub all: bool,
    find: Field,
    scroll: Scroll,
    /// What it shows, in rows of this many.
    list: Vec<usize>,
    across: usize,
    /// Scroll to the chosen one: at once, or gliding.
    bring: Option<bool>,
    tiles: HashMap<String, (u64, ID2D1Bitmap1)>,
}

/// A small wheel on the page.
struct Spot {
    i: usize,
    a: Area,
    show: f32,
    /// In the strip, not on the page with all skins.
    strip: bool,
    /// Drawn anew in every frame. The others are pictures.
    live: bool,
    hover: f32,
}

/// Where everything stands in this frame.
pub(super) struct Seen {
    spots: Vec<Spot>,
    crosses: Vec<(bool, f32, f32, f32, f32)>,
    /// Middle of the two arrows, how far they are pressed and lit.
    arrows: [((f32, f32), f32, f32); 2],
    strip: (f32, f32),
    low: f32,
    /// How far the page with all skins is open, and its part that scrolls.
    grid: f32,
    view: Area,
    found: usize,
    hovered: Option<usize>,
}

/// How large a small wheel is at this distance from the middle, and how far from there it stands.
pub(super) fn size(d: f32) -> f32 {
    SMALL + (BIG - SMALL) / (1.1 * d).cosh().powi(2)
}
pub(super) fn place(d: f32) -> f32 {
    d * (SMALL + GAP) + (BIG - SMALL) / 1.1 * (1.1 * d).tanh()
}
/// The shortest way round from here, for a ring of `n`.
fn around(d: f32, n: usize) -> f32 {
    let n = n.max(1) as f32;
    d - n * (d / n).round()
}

impl Changer {
    pub fn new(at: usize) -> Changer {
        Changer { at: Spring::at(at as f32), to: at as f32, aim: at, calm: 0.0, since: 9.0, hold: (0, 0.0), turned: 0.0, minis: HashMap::new(), said: (at, 1.0), all: false, find: Field::new(""), scroll: Scroll::default(), list: vec![], across: 1, bring: None, tiles: HashMap::new() }
    }

    /// Bring this one to the middle, the short way round.
    pub fn turn_to(&mut self, i: usize, n: usize) {
        self.to += around(i as f32 - self.to, n);
        // from far away it only comes in the last steps
        self.at.x = self.at.x.clamp(self.to - 6.0, self.to + 6.0);
        self.aim = i;
        self.calm = 0.0;
    }

    /// Open or close the page with all skins.
    pub fn open(&mut self, on: bool, ui: &mut Ui) {
        if on && !self.all { (self.find, self.bring) = (Field::new(""), Some(true)); }
        self.all = on;
        ui.focus = on.then_some(FIND);
    }

    /// The skins changed places.
    pub fn sorted(&mut self, at: usize) {
        (self.to, self.aim) = (at as f32, at);
        self.at = Spring::at(self.to + 0.7);
    }
}

fn state(skin: &Skin, side: u32) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    side.hash(&mut h);
    for v in skin.uniforms().iter().flatten() { v.to_bits().hash(&mut h); }
    h.finish()
}

impl Studio {
    /// Have this one compiled, unless it is or was already.
    pub(super) fn want(&mut self, i: usize) {
        let it = &mut self.shelf[i];
        if !it.asked && it.ready.is_none() && it.broken.is_none() {
            it.asked = true;
            let _ = self.ask.send((it.skin.id.clone(), it.skin.clone(), false));
        }
    }

    /// One skin on, or back. In a hurry only the strip moves, and the page follows at the end.
    pub(super) fn step(&mut self, by: i32) {
        let n = self.shelf.len();
        let c = &mut self.changer;
        c.aim = (c.aim as i32 + by).rem_euclid(n as i32) as usize;
        c.to += by as f32;
        if std::mem::take(&mut c.since) > 0.3 || self.ui.still { self.show(self.changer.aim) } else { c.calm = 0.17 }
    }

    /// What the hand does with the changer, and where everything of it stands. `most` is
    /// the largest a wheel can be here: the arrows stand beside that, so they never move away from under the pointer.
    /// `low` is how far the strip has left.
    pub(super) fn change(&mut self, w: f32, h: f32, most: f32, low: f32, shelf: bool) -> Seen {
        let (n, dt, at) = (self.shelf.len(), self.ui.dt, self.ui.input.at);
        let grid = self.changer.all;
        let open = self.ui.flow(27, grid as i32 as f32, 130.0, 22.0).clamp(0.0, 1.0);
        let mut seen = Seen { spots: vec![], crosses: vec![], arrows: [((0.0, 0.0), 0.0, 0.0); 2], strip: (SIDE + (w - SIDE) / 2.0 - 10.0, h - STRIP + low * 210.0), low, grid: open, view: Area { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }, found: 0, hovered: None };
        let c = &mut self.changer;
        c.since += dt;
        if c.aim != self.at {
            c.calm -= dt;
            if c.calm <= 0.0 { self.todo.push(Todo::Show(c.aim)); }
        }
        // the same place, a whole round or more earlier
        let rounds = (c.to / n as f32).floor() * n as f32;
        c.to -= rounds;
        c.at.x -= rounds;
        if self.ui.still { c.at = Spring::at(c.to); } else { for _ in 0..4 { c.at.step(c.to, 230.0, 30.0, dt / 4.0); } }

        // ----- the strip -----
        let (cx, cy) = seen.strip;
        let half = (w - SIDE) / 2.0 - 12.0;
        if low < 0.98 {
            let on = shelf && !grid;
            if on && at.0 > SIDE - 20.0 && at.1 > 76.0 && self.ui.input.turn != 0.0 {
                self.changer.turned += self.ui.input.turn;
                self.ui.input.turn = 0.0;
                while self.changer.turned.abs() >= 0.99 {
                    let by = self.changer.turned.signum();
                    self.changer.turned -= by;
                    self.todo.push(Todo::Step(-by as i32));
                }
            }
            for i in 0..n {
                let d = around(i as f32 - self.changer.at.x, n);
                let (x, s) = (cx + place(d), size(d));
                let show = ((half - (x - cx).abs()) / 80.0).min((n as f32 / 2.0 - d.abs()) / 0.5).clamp(0.0, 1.0);
                // the ones that come next are made ready before they are seen
                if d.abs() < half / (SMALL + GAP) + 3.0 { self.want(i); }
                if show <= 0.0 { continue; }
                let a = area(x - s / 2.0, cy - s / 2.0, s, s);
                self.spot(&mut seen, i, a, show, area(a.x - GAP / 2.0, a.y - 6.0, a.w + GAP, a.h + 12.0), on, true);
            }
        }
        // ----- the two arrows -----
        let away = (most * 1.42 + 36.0).min((w - SIDE) / 2.0 - 28.0);
        let y = 76.0 + (h - 76.0 - UNDER) / 2.0;
        for (k, by) in [-1, 1].into_iter().enumerate() {
            let (id, x) = (OTHERS + k as u32 * 10, cx + by as f32 * away);
            let (over, held, click) = if shelf && !grid { self.ui.sign(id, area(x - ARROW - 7.0, y - ARROW - 7.0, ARROW * 2.0 + 14.0, ARROW * 2.0 + 14.0), ["The skin before", "The next skin"][k]) } else { (false, false, false) };
            let c = &mut self.changer;
            let mut go = false;
            if held && c.hold.0 != id {
                (c.hold, go) = ((id, 0.42), true);
            } else if held {
                c.hold.1 -= dt;
                if c.hold.1 <= 0.0 { (c.hold.1, go) = (0.12, over); }
            }
            // pressed and let go within one frame
            go |= click && c.hold.0 != id;
            if (!held || click) && c.hold.0 == id { c.hold.0 = 0; }
            if go { self.todo.push(Todo::Step(by)); }
            let press = self.ui.flow(id + 1, held as i32 as f32, 1100.0, 48.0).clamp(0.0, 1.1);
            let glow = self.ui.flow(id + 2, over as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
            seen.arrows[k] = ((x, y), press, glow);
        }
        if open > 0.01 {
            if grid { self.keys_in_grid(); }
            self.tiles(&mut seen, w, h, grid);
        }
        seen
    }

    /// The arrow keys walk over the page with all skins, Enter takes the one they stand on, Escape goes back.
    fn keys_in_grid(&mut self) {
        let c = &mut self.changer;
        let typed = !c.find.text.is_empty();
        let (list, across, at) = (std::mem::take(&mut c.list), c.across as i32, self.at);
        let (mut by, mut end) = (0, false);
        self.ui.input.keys.retain(|k| {
            match VIRTUAL_KEY(*k) {
                VK_LEFT if !typed => by -= 1,
                VK_RIGHT if !typed => by += 1,
                VK_UP => by -= across,
                VK_DOWN => by += across,
                VK_RETURN | VK_ESCAPE => {
                    // Enter after a search takes the first one that was found
                    if VIRTUAL_KEY(*k) == VK_RETURN && !list.contains(&at) { if let Some(i) = list.first() { self.todo.push(Todo::Show(*i)); } }
                    end = true;
                }
                _ => return true,
            }
            false
        });
        if by != 0 && !list.is_empty() {
            let to = match list.iter().position(|i| *i == at) { Some(p) => p as i32 + by, None => 0 };
            // past the end of a row's column it stays where it is
            if (0..list.len() as i32).contains(&to) {
                self.todo.push(Todo::Show(list[to as usize]));
                self.changer.bring = Some(false);
            }
        }
        if end { self.todo.push(Todo::All(false)); }
        self.changer.list = list;
    }

    /// The page with all skins: where its pictures stand.
    fn tiles(&mut self, seen: &mut Seen, w: f32, h: f32, on: bool) {
        const G: f32 = 18.0;
        let wide = w - SIDE - 32.0;
        let across = ((wide + G) / (132.0 + G)).floor().max(2.0);
        let cw = (wide - G * (across - 1.0)) / across;
        let ch = cw + 38.0;
        let view = area(SIDE - 10.0, 146.0, wide + 20.0, h - 146.0 - 14.0);
        let words = self.changer.find.text.to_lowercase();
        // the beginning of any word in its name or description, in both languages
        let fits = |s: &Skin| {
            let all = format!("{} {} {} {}", s.name, s.about, tr(&s.about), s.author).to_lowercase();
            words.split_whitespace().all(|w| all.split(|c: char| !c.is_alphanumeric()).any(|a| a.starts_with(w)))
        };
        let list: Vec<usize> = (0..self.shelf.len()).filter(|i| words.is_empty() || fits(&self.shelf[*i].skin)).collect();
        let sc = &mut self.changer.scroll;
        if on && view.has(self.ui.input.at) && self.ui.input.turn != 0.0 {
            sc.to -= self.ui.input.turn * 110.0;
            self.ui.input.turn = 0.0;
        }
        sc.tall = (list.len() as f32 / across).ceil() * ch + 12.0;
        if let Some(p) = list.iter().position(|i| *i == self.at) {
            let y = (p as f32 / across).floor() * ch;
            match self.changer.bring.take() {
                Some(true) => (sc.to, sc.at) = (y - view.h / 2.0 + ch / 2.0, Spring::at((y - view.h / 2.0 + ch / 2.0).clamp(0.0, (sc.tall - view.h).max(0.0)))),
                Some(false) => sc.to = sc.to.min(y).max(y + ch + 12.0 - view.h),
                None => {}
            }
        }
        sc.to = sc.to.clamp(0.0, (sc.tall - view.h).max(0.0));
        glide(&mut sc.at, sc.to, self.ui.dt, self.ui.still);
        let off = sc.at.x;
        (seen.view, seen.found) = (view, list.len());
        self.ui.clip = Some(view);
        for (k, i) in list.iter().copied().enumerate() {
            let a = area(SIDE + (k as f32 % across) * (cw + G), view.y + 10.0 + (k as f32 / across).floor() * ch - off, cw, cw);
            // one row more than can be seen, so it is there when it is scrolled to
            if a.y > view.y + view.h + ch || a.y + ch < view.y - ch { continue; }
            self.want(i);
            self.spot(seen, i, a, seen.grid, area(a.x, a.y, a.w, a.h + 28.0), on, false);
        }
        self.ui.clip = None;
        (self.changer.list, self.changer.across) = (list, across as usize);
    }

    /// One small wheel: what the pointer does with it and with the key on its corner.
    #[allow(clippy::too_many_arguments)]
    fn spot(&mut self, seen: &mut Seen, i: usize, a: Area, show: f32, reach: Area, on: bool, strip: bool) {
        let corner = area(a.x + a.w - 19.0, a.y - 9.0, 28.0, 28.0);
        let own = !self.shelf[i].built_in && on && show > 0.9;
        let key = KEYS + i as u32;
        let from_keys = [Some(key), Some(TILES + i as u32)].contains(&self.ui.ring) && self.ui.ring.is_some();
        let near = own && corner.has(self.ui.input.at);
        // the key comes first, since it lies on top of the picture
        let (over, held, gone) = if near || own && (self.ui.held == Some(key) || from_keys) { self.ui.touch(key, corner) } else { (false, false, false) };
        if near || own && (held || from_keys) { self.ui.about("Remove", &self.shelf[i].skin.name); }
        if gone { self.todo.push(Todo::Remove(i)); }
        let (hover, _, click) = if near || held { (true, false, false) } else if on { self.ui.touch(TILES + i as u32, reach) } else { (false, false, false) };
        if on && !near && !held {
            self.ui.one_of(TILES, i == self.at, true);
            self.ui.named(&self.shelf[i].skin.name);
        }
        if click {
            self.todo.push(Todo::Show(i));
            if !strip { self.todo.push(Todo::All(false)); }
        }
        if own {
            let there = self.ui.flow(LIT + i as u32 * 3, hover as i32 as f32, 420.0, 34.0).clamp(0.0, 1.0);
            let lit = self.ui.flow(LIT + i as u32 * 3 + 1, over as i32 as f32, 420.0, 34.0).clamp(0.0, 1.0);
            if there > 0.01 { let (x, y) = corner.mid(); seen.crosses.push((strip, x, y, there * show, lit)); }
        }
        if hover { seen.hovered = Some(i); }
        let warm = self.ui.flow(LIT + i as u32 * 3 + 2, hover as i32 as f32, 260.0, 28.0).clamp(0.0, 1.0);
        let live = strip || hover || warm > 0.02;
        if live {
            let skin = &self.shelf[i].skin;
            let (still, dt, p) = (self.ui.still, self.ui.dt, self.ui.input.at);
            let m = self.changer.minis.entry(skin.id.clone()).or_insert_with(|| mini(skin));
            m.still = still;
            let r = a.w * 0.36;
            let (x, y) = a.mid();
            if hover { m.step(dt, (p.0 - x) / r, (y - p.1) / r) } else { m.step(dt, 0.0, 0.0) }
        }
        seen.spots.push(Spot { i, a, show, strip, live, hover: warm });
    }

    /// The small wheels. Those on the page with all skins are drawn once and kept, so any number of them is light.
    pub(super) fn draw_small(&mut self, gpu: &Gpu, c: &Canvas, seen: &Seen, now: &Dressed) {
        let s = self.ui.scale;
        let whole = RECT { left: ((SIDE - 14.0) * s) as i32, top: 0, right: c.size.0 as i32, bottom: c.size.1 as i32 };
        let view = RECT { top: (seen.view.y * s) as i32, bottom: ((seen.view.y + seen.view.h) * s) as i32, ..whole };
        let (t0, mut drawn) = (Instant::now(), 0);
        for q in &seen.spots {
            let Some(d) = self.shelf[q.i].ready.as_ref().map(|d| if q.i == self.at && now.skin.id == d.skin.id { now } else { d }) else { continue };
            if q.live {
                let half = q.a.w / 2.0 * s;
                let (x, y) = q.a.mid();
                let Some(m) = self.changer.minis.get(&d.skin.id) else { continue };
                let f = Frame::new(&d.skin, m, (x * s, y * s), c.size, half * 0.72, self.time + 5.0, Behind::Thumb { half, gone: 1.0 - q.show });
                gpu.draw(c, &d.ps, &f, None, Some(if q.strip { whole } else { view }));
            }
            if !q.strip {
                let side = (q.a.w * s).round().max(8.0) as u32;
                let key = state(&d.skin, side);
                if self.changer.tiles.get(&d.skin.id).is_some_and(|t| t.0 == key) { continue; }
                // a few in each frame, so the page opens smoothly
                if drawn > 1 && !self.ui.still && t0.elapsed().as_millis() >= 4 { continue; }
                drawn += 1;
                if let Ok(b) = gpu.small(&d.skin, &d.ps, &mini(&d.skin), side) { self.changer.tiles.insert(d.skin.id.clone(), (key, b)); }
            }
        }
    }

    /// On top of a wallpaper everything gets a plate, so it can be read on any picture.
    pub(super) fn back(&self, p: &Pen, seen: &Seen, w: f32, h: f32, paper: Rgb) {
        let there = 1.0 - seen.low;
        if there > 0.02 { p.fill(area(SIDE - 14.0, h - UNDER + seen.low * 210.0, w - SIDE, UNDER - 12.0), 26.0, paper, 0.84 * there); }
        if seen.grid > 0.02 { p.fill(area(SIDE - 14.0, 82.0, w - SIDE, h - 94.0), 26.0, paper, 0.88 * seen.grid); }
    }

    /// Everything of the changer that is written, and its keys.
    pub(super) fn write_small(&mut self, p: &Pen, seen: &Seen, w: f32, h: f32, ink: Rgb, paper: Rgb) {
        let (cx, cy) = seen.strip;
        if seen.low < 0.98 {
            for q in seen.spots.iter().filter(|q| q.strip) { self.plate(p, q, q.show, ink); }
            let there = 1.0 - seen.low;
            p.ring(area(cx - BIG / 2.0 - 5.5, cy - BIG / 2.0 - 5.5, BIG + 11.0, BIG + 11.0), 27.5, 2.5, ink, there);
            // the name of the one under the pointer, or of the one in the middle
            let say = seen.hovered.unwrap_or(self.changer.aim).min(self.shelf.len() - 1);
            let word = &mut self.changer.said;
            if word.0 != say { *word = (say, 0.0); }
            word.1 = if self.ui.still { 1.0 } else { (word.1 + self.ui.dt / 0.2).min(1.0) };
            let (y, name) = (h - LINE + seen.low * 210.0, &self.shelf[say].skin.name);
            let bw = p.wide("All skins", 14.0, 620.0) + 34.0;
            if let Ok(l) = p.text.line(name, FALLBACK, 16.0 * p.s, 620.0, (w - SIDE - 320.0).max(200.0) * p.s, false) {
                // it stands under the one it belongs to, between the number and the key
                let over = seen.hovered.and_then(|i| seen.spots.iter().find(|q| q.strip && q.i == i)).map_or(cx, |q| q.a.mid().0);
                let half = l.w / p.s / 2.0;
                let x = self.ui.flow(OTHERS + 25, over, 300.0, 30.0).max(SIDE + 104.0 + half).min(w - 52.0 - bw - half);
                l.middle(p.d, x * p.s, y * p.s, 1.0, ink, there * word.1);
            }
            let count = format!("{} of {}", self.changer.aim + 1, self.shelf.len());
            p.say(&count, FALLBACK, 13.5, 500.0, SIDE + 12.0, y - 10.0, 120.0, false, ink, 0.84 * there);
            if self.ui.button(p, OTHERS + 30, area(w - 32.0 - bw, y - 19.0, bw, 38.0), "All skins", 0.0, ink, paper) && seen.low < 0.1 {
                self.todo.push(Todo::All(true));
            }
            for (k, (at, press, glow)) in seen.arrows.iter().enumerate() {
                self.arrow(p, *at, k == 1, *press, *glow, there);
            }
            self.crosses(p, seen, true, ink, paper);
        }
        if seen.grid > 0.01 {
            p.dim(area(SIDE - 20.0, 78.0, w, h), seen.grid);
            let on = self.changer.all;
            let field = area(SIDE, 92.0, 280.0f32.min(w - SIDE - 170.0), 40.0);
            let had = self.changer.find.text.clone();
            self.ui.field(p, FIND, field, &mut self.changer.find, "Search", 14.0, ink, paper);
            if self.changer.find.text != had { self.changer.scroll.to = 0.0; }
            let bw = p.wide("Back", 14.0, 620.0) + 40.0;
            if self.ui.button(p, OTHERS + 50, area(w - 32.0 - bw, 92.0, bw, 40.0), "Back", 0.0, ink, paper) && on { self.todo.push(Todo::All(false)); }
            let sc = &self.changer.scroll;
            p.veil(seen.view, sc.at.x.clamp(0.0, 18.0), (sc.tall - seen.view.h - sc.at.x).clamp(0.0, 26.0));
            for q in seen.spots.iter().filter(|q| !q.strip) {
                let id = &self.shelf[q.i].skin.id;
                match self.changer.tiles.get(id) {
                    // the picture gives way to the living wheel under the pointer
                    Some((_, b)) => p.image(b, q.a, 0.0, if q.live { 1.0 - q.hover } else { 1.0 }),
                    None => self.plate(p, q, 1.0, ink),
                }
                let mine = q.i == self.at;
                if mine || q.hover > 0.01 { p.ring(q.a.grow(4.5), q.a.w * 0.24 + 4.5, 2.5, ink, if mine { 1.0 } else { 0.45 * q.hover }); }
                if let Ok(l) = p.text.line(&self.shelf[q.i].skin.name, FALLBACK, 13.0 * p.s, 560.0, (q.a.w + 10.0) * p.s, false) {
                    l.middle(p.d, (q.a.x + q.a.w / 2.0) * p.s, (q.a.y + q.a.h + 17.0) * p.s, 1.0, ink, 0.88 + 0.12 * q.hover);
                }
            }
            self.crosses(p, seen, false, ink, paper);
            p.lift();
            if seen.found == 0 { p.say("No skin fits that.", FALLBACK, 15.0, 500.0, SIDE, 160.0, w - SIDE - 40.0, false, ink, 0.9); }
            p.lift();
        }
    }

    /// Stands where a skin is not ready or does not work.
    fn plate(&self, p: &Pen, q: &Spot, show: f32, ink: Rgb) {
        let it = &self.shelf[q.i];
        if q.strip && it.ready.is_some() { return; }
        p.fill(q.a, q.a.w * 0.24, ink, 0.10 * show);
        if it.broken.is_some() { p.mid("Broken", 12.5, 500.0, q.a.x + q.a.w / 2.0, q.a.y + q.a.h / 2.0, ink, 0.86 * show); }
    }

    /// The keys that take a skin away.
    fn crosses(&self, p: &Pen, seen: &Seen, strip: bool, ink: Rgb, paper: Rgb) {
        let t = self.ui.tone;
        for (_, x, y, there, lit) in seen.crosses.iter().filter(|c| c.0 == strip) {
            let r = 12.0 * (0.7 + 0.3 * there) + lit;
            p.dot(*x, y + 2.0, r, mix(paper, t.side, *lit), *there);
            p.dot(*x, *y, r, mix(mix(paper, ink, 0.18), t.lit, *lit), *there);
            p.cross(*x, *y, 3.6, mix(ink, t.text, *lit), *there);
        }
    }

    /// A round key with an arrow on it.
    fn arrow(&self, p: &Pen, at: (f32, f32), right: bool, press: f32, glow: f32, there: f32) {
        let t = self.ui.tone;
        let r = ARROW * (0.6 + 0.4 * there);
        let down = 4.0 * (0.28 * glow).max(press);
        let (x, y) = (at.0, at.1 - 2.0);
        let b = area(x - r, y - r + down, r * 2.0, r * 2.0);
        p.dot(x, y + 4.0, r, t.side, there);
        if there > 0.98 { p.wash(b, r, false, &[(0.0, mix(t.lit, [1.0; 3], 0.10 * glow), 1.0), (1.0, t.deep, 1.0)]); } else { p.fill(b, r, t.lit, there); }
        p.rim(b, r, 1.0, [1.0; 3], (0.30 + 0.12 * glow) * there, 0.03);
        // Tabler's chevron
        let k = if right { 1.0 } else { -1.0 };
        let (x, y) = (x + k * (0.6 + 1.2 * glow), y + down);
        let u = r / 23.0 * 1.02;
        for e in [-1.0, 1.0] { p.line((x - k * 3.0 * u, y + e * 6.0 * u), (x + k * 3.0 * u, y), 2.4 * u, t.text, there); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_wheels_never_touch() {
        for k in 0..400 {
            let d = -6.0 + k as f32 * 0.03;
            let gap = place(d + 1.0) - place(d) - (size(d) + size(d + 1.0)) / 2.0;
            assert!(gap > 8.0, "{gap} at {d}");
        }
    }

    #[test]
    fn the_strip_goes_the_short_way_round() {
        let mut c = Changer::new(0);
        c.turn_to(54, 55);
        assert_eq!(c.to, -1.0);
        c.turn_to(1, 55);
        assert_eq!(c.to, 1.0);
        assert!((around(54.0 - 0.0, 55) + 1.0).abs() < 1e-5 && around(3.0, 55) == 3.0);
    }
}
