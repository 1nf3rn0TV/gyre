//! The wheel itself: where slices are, which one the pointer is on, and how everything moves.
//! Positions are in wheel units: centre 0,0, edge about 1.0, y up. Slice 0 is at the top, then clockwise.

use std::f32::consts::TAU;

pub const MAX_SLICES: usize = 12;
/// Inside this distance nothing is picked, so letting go there cancels.
pub const DEAD: f32 = 0.36;

/// A value that moves like it has weight. It keeps its speed when the target changes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}

impl Spring {
    pub fn at(x: f32) -> Self {
        Spring { x, v: 0.0 }
    }
    pub fn step(&mut self, to: f32, stiffness: f32, damping: f32, dt: f32) {
        self.v += ((to - self.x) * stiffness - self.v * damping) * dt;
        self.x += self.v * dt;
    }
    /// Light comes on at once and goes out softly, so the hand never waits for it.
    pub fn glow(&mut self, on: bool, dt: f32) {
        if on { self.step(1.0, 1500.0, 66.0, dt) } else { self.step(0.0, 330.0, 27.0, dt) }
    }
    pub fn snap(&mut self, to: f32) {
        *self = Spring::at(to);
    }
}

/// The slice at a point, or none in the middle. Everything outside the wheel still counts,
/// so a quick flick in a direction is enough.
pub fn slice_at(x: f32, y: f32, count: usize, twist: f32) -> Option<usize> {
    let r = x.hypot(y);
    if count == 0 || r < DEAD {
        return None;
    }
    let a = x.atan2(y) + twist * (r.min(1.0) - 0.7);
    let w = TAU / count as f32;
    Some((a / w).round().rem_euclid(count as f32) as usize % count)
}

/// The outer ring: more choices for one slice, just outside the wheel.
///
/// Skins only know how to draw a wheel, so the ring is a wheel too, seen through z -> z * z. That bends a wide,
/// flat fan out of a round wheel without stretching anything, and every skin draws its own ring for free.
/// The shader does the same sum in `gy_bend`.
#[derive(Debug, Clone, Default)]
pub struct Fan {
    /// The slice it belongs to.
    pub of: Option<usize>,
    pub count: usize,
    pub open: Spring,
    pub picked: Option<usize>,
    pub heat: [Spring; MAX_SLICES],
    /// How long the pointer has rested on a slice that has more to offer.
    rest: f32,
}

/// Turns a distance from the centre into the distance the skin sees.
pub const FAN_BEND: f32 = 0.381;
/// The ring starts here, and reaches about 1.62.
pub const FAN_EDGE: f32 = 1.05;
/// Where the pointer is headed on its way out: the middle of the ring.
const FAN_MIDDLE: f32 = 1.36;
/// Resting this long on a slice opens its ring. Moving outwards opens it at once.
const REST: f32 = 0.13;
/// A wheel lights up what is picked from here on, while it still opens.
const AWAKE: f32 = 0.08;

impl Fan {
    /// How many blades the bent wheel has. A few choices still get blades of a normal width.
    pub fn sides(&self) -> usize {
        self.count.max(8)
    }
    /// The angle of the middle of the ring. A twisted wheel ends a little beside where it starts.
    pub fn middle(&self, slices: usize, twist: f32) -> f32 {
        self.of.unwrap_or(0) as f32 / slices.max(1) as f32 * TAU - twist * 0.42
    }
    /// Which choice is at a point, before rounding: 0 is the middle of the first one.
    fn place(&self, x: f32, y: f32, slices: usize, twist: f32) -> f32 {
        let q = (FAN_BEND * (x * x + y * y)).min(1.0);
        let a = x.atan2(y) - self.middle(slices, twist);
        let a = a - TAU * (a / TAU).round();
        (2.0 * a + twist * (q - 0.7)) / (TAU / self.sides() as f32) + (self.count as f32 - 1.0) / 2.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Open,
    /// A slice was picked and its work is running.
    Working,
    Done,
    Failed,
    Closing,
}

#[derive(Debug, Clone)]
pub struct Wheel {
    pub count: usize,
    pub twist: f32,
    pub phase: Phase,
    pub picked: Option<usize>,
    pub open: Spring,
    pub mouse_on: Spring,
    pub mouse: [Spring; 2],
    pub heat: [Spring; MAX_SLICES],
    /// How many more choices each slice has.
    pub subs: [usize; MAX_SLICES],
    pub fan: Fan,
    /// Picked with the keyboard. The pointer takes over again once it moves from this place.
    keyed: Option<(usize, Option<usize>, f32, f32)>,
    /// Where the pointer was, and how fast it goes, in wheel units a second.
    last: Option<(f32, f32)>,
    pace: (f32, f32),
    brisk: f32,
    pub progress: Spring,
    /// Progress reported by the work, 0 to 1.
    pub goal: f32,
    since: f32,
    /// No springs and no drift, for people who turned animations off in Windows.
    pub still: bool,
    /// Nothing can be picked yet, because the pointer has not moved since the wheel opened.
    pub hold: bool,
    /// How fast it opens and closes. 1 is the usual pace.
    pub quick: f32,
}

impl Wheel {
    pub fn new(count: usize, twist: f32) -> Self {
        Wheel {
            count: count.min(MAX_SLICES),
            twist,
            phase: Phase::Open,
            picked: None,
            open: Spring::default(),
            mouse_on: Spring::default(),
            mouse: [Spring::default(); 2],
            heat: [Spring::default(); MAX_SLICES],
            subs: [0; MAX_SLICES],
            fan: Fan::default(),
            keyed: None,
            last: None,
            pace: (0.0, 0.0),
            brisk: 0.0,
            progress: Spring::default(),
            goal: 0.0,
            since: 0.0,
            still: false,
            hold: false,
            quick: 1.0,
        }
    }

    /// Other choices, same place. The ring dips and springs back so the change is felt.
    pub fn switch(&mut self, count: usize) {
        self.count = count.min(MAX_SLICES);
        self.picked = None;
        self.keyed = None;
        self.heat = [Spring::default(); MAX_SLICES];
        self.subs = [0; MAX_SLICES];
        self.fan = Fan::default();
        if !self.still {
            self.open = Spring { x: self.open.x.min(0.62), v: 2.0 };
        }
    }

    /// Say how many more choices each slice has.
    pub fn offer(&mut self, subs: impl IntoIterator<Item = usize>) {
        for (mine, n) in self.subs.iter_mut().zip(subs) {
            *mine = n.min(MAX_SLICES);
        }
    }

    pub fn point(&mut self, x: f32, y: f32) {
        if self.phase != Phase::Open {
            return;
        }
        if let Some((i, sub, px, py)) = self.keyed {
            if (x - px).hypot(y - py) < 0.06 {
                self.picked = Some(i);
                if sub.is_some() && self.fan.of != Some(i) {
                    self.unfold(i);
                }
                self.fan.picked = sub.filter(|_| self.fan.of == Some(i));
                return;
            }
            self.keyed = None;
        }
        if self.hold {
            (self.picked, self.fan.picked) = (None, None);
            return;
        }
        // on the ring its own slice stays picked, even where another slice would be nearer
        self.fan.picked = None;
        if self.fan.of.is_some() && self.fan.of == self.picked && x.hypot(y) > FAN_EDGE {
            let at = self.fan.place(x, y, self.count, self.twist);
            if at > -0.95 && at < self.fan.count as f32 - 0.05 {
                self.fan.picked = Some((at.round().max(0.0) as usize).min(self.fan.count - 1));
                return;
            }
        }
        let slice = slice_at(x, y, self.count, self.twist);
        // on the way out to the ring, passing over the edge of a neighbour changes nothing
        if slice.is_some() && self.fan.of.is_some() && self.fan.of == self.picked && self.leaving(x, y) {
            return;
        }
        self.picked = slice;
    }

    fn follow(&mut self, dt: f32, x: f32, y: f32) {
        if let Some((a, b)) = self.last.filter(|_| dt > 0.0) {
            let k = 1.0 - (-dt / 0.04).exp();
            self.pace.0 += ((x - a) / dt - self.pace.0) * k;
            self.pace.1 += ((y - b) / dt - self.pace.1) * k;
            // the speed right now: once the hand stops, nothing may hold the pick back
            self.brisk += ((x - a).hypot(y - b) / dt - self.brisk) * (1.0 - (-dt / 0.008).exp());
        }
        self.last = Some((x, y));
    }

    /// Is the pointer on its way from an open slice to a choice on its ring? It has to go outwards, or be quick.
    fn leaving(&self, x: f32, y: f32) -> bool {
        let speed = self.pace.0.hypot(self.pace.1);
        if self.brisk < 0.6 || speed < 0.05 {
            return false;
        }
        let (ux, uy) = (self.pace.0 / speed, self.pace.1 / speed);
        let (r, out) = (x.hypot(y), x * ux + y * uy);
        // where it crosses the ring if it goes on like this
        let far = (out * out - r * r + FAN_MIDDLE * FAN_MIDDLE).max(0.0).sqrt() - out;
        let at = self.fan.place(x + ux * far, y + uy * far, self.count, self.twist);
        at > -0.95 && at < self.fan.count as f32 - 0.05 && (out > 0.5 * r || self.brisk > 2.5)
    }

    fn unfold(&mut self, slice: usize) {
        self.fan = Fan { of: Some(slice), count: self.subs[slice], open: Spring { x: 0.0, v: 3.0 }, ..Default::default() };
    }

    /// Pick with the keyboard: around the wheel, and out to the ring or back.
    pub fn walk(&mut self, around: isize, out: isize, x: f32, y: f32) {
        if self.phase != Phase::Open || self.count == 0 {
            return;
        }
        let go = |at: usize, by: isize, n: usize| (at as isize + by).rem_euclid(n.max(1) as isize) as usize;
        let (slice, sub) = match (self.picked, self.fan.picked) {
            (None, _) => (if around < 0 { self.count - 1 } else { 0 }, None),
            (Some(i), None) if out > 0 && self.subs[i] > 0 => (i, Some((self.subs[i] - 1) / 2)),
            (Some(i), Some(_)) if out < 0 => (i, None),
            (Some(i), Some(s)) => (i, Some(go(s, around, self.subs[i]))),
            (Some(i), None) => (go(i, around, self.count), None),
        };
        self.set_keyed(slice, sub, x, y);
    }

    pub fn set_keyed(&mut self, slice: usize, sub: Option<usize>, x: f32, y: f32) {
        self.keyed = Some((slice.min(self.count.saturating_sub(1)), sub, x, y));
        self.point(x, y);
    }

    /// Open the ring of the slice the pointer rests on, and close it when the pointer moves on.
    fn turn_fan(&mut self, dt: f32, x: f32, y: f32) {
        let has = self.picked.filter(|i| self.phase == Phase::Open && self.subs[*i] > 0);
        let same = has.is_some() && has == self.fan.of;
        self.fan.rest = if has.is_some() && !same { self.fan.rest + dt } else { 0.0 };
        if let Some(i) = has.filter(|_| !same) {
            let out = x.hypot(y) > 0.86;
            let free = self.fan.of.is_none() || self.fan.open.x < 0.12;
            if self.still || (free && (self.fan.rest > REST || out)) {
                self.unfold(i);
            }
        }
        if self.fan.of.is_none() {
            return;
        }
        let stays = has == self.fan.of || (self.phase == Phase::Working && self.picked == self.fan.of && self.fan.picked.is_some() && self.since < 0.12);
        if self.still {
            self.fan.open.snap(stays as u8 as f32);
        }
        if !stays && self.fan.open.x < 0.03 {
            self.fan = Fan::default();
            return;
        }
        if self.still {
            for (i, h) in self.fan.heat.iter_mut().enumerate() {
                h.snap((self.fan.picked == Some(i)) as u8 as f32);
            }
            return;
        }
        let n = (dt.min(0.05) / 0.004).ceil().max(1.0) as usize;
        let d = dt.min(0.05) / n as f32;
        for _ in 0..n {
            if stays {
                self.fan.open.step(1.0, 480.0, 31.0, d);
            } else {
                self.fan.open.step(0.0, 620.0, 50.0, d);
            }
            for (i, h) in self.fan.heat.iter_mut().enumerate() {
                h.glow(self.fan.picked == Some(i) && self.fan.open.x > AWAKE, d);
            }
        }
    }

    pub fn begin(&mut self, phase: Phase) {
        if self.phase != phase {
            self.phase = phase;
            self.since = 0.0;
        }
    }

    /// Seconds since the phase began.
    pub fn age(&self) -> f32 {
        self.since
    }

    /// True once a closing wheel can no longer be seen.
    pub fn gone(&self) -> bool {
        self.phase == Phase::Closing && (self.open.x < 0.02 || self.since > 0.6 / self.quick.min(1.0))
    }

    /// Move everything forward. The pointer is read every frame, so the wheel never lags behind a slow message.
    pub fn step(&mut self, dt: f32, x: f32, y: f32) {
        self.since += dt;
        self.follow(dt, x, y);
        self.point(x, y);
        self.turn_fan(dt, x, y);
        let open = if self.phase == Phase::Closing { 0.0 } else { 1.0 };
        let on = if self.phase == Phase::Open { 1.0 } else { 0.0 };
        let goal = match self.phase {
            Phase::Working => self.goal.clamp(0.0, 0.98),
            Phase::Done => 1.0,
            _ => 0.0,
        };
        if self.still {
            self.open.snap(open);
            self.mouse_on.snap(on);
            self.mouse = [Spring::at(x), Spring::at(y)];
            self.progress.snap(goal);
            for (i, h) in self.heat.iter_mut().enumerate() {
                h.snap((self.picked == Some(i)) as u8 as f32);
            }
            return;
        }
        // small fixed steps keep the springs the same at 60 and 240 frames a second
        let n = (dt.min(0.05) / 0.004).ceil().max(1.0) as usize;
        let d = dt.min(0.05) / n as f32;
        for _ in 0..n {
            for _ in 0..2 {
                let d = d * self.quick / 2.0;
                if self.phase == Phase::Closing {
                    self.open.step(0.0, 420.0, 38.0, d);
                } else {
                    self.open.step(open, 480.0, 31.0, d);
                }
            }
            self.mouse_on.step(on, 70.0, 16.0, d);
            self.mouse[0].step(x, 3000.0, 106.0, d);
            self.mouse[1].step(y, 3000.0, 106.0, d);
            self.progress.step(goal, 90.0, 19.0, d);
            for (i, h) in self.heat.iter_mut().enumerate() {
                h.glow(self.picked == Some(i) && (self.open.x > AWAKE || self.phase != Phase::Open), d);
            }
        }
    }

    /// How much larger a wheel is when it has many slices, so each one keeps room for its name.
    pub fn grown(count: usize) -> f32 {
        1.0 + 0.055 * count.clamp(8, MAX_SLICES).saturating_sub(8) as f32
    }

    /// Is this place on slice `i` of the open wheel, or on that choice of its ring, and this far from every edge?
    pub fn holds(&self, ring: bool, i: usize, x: f32, y: f32, gap: f32) -> bool {
        let r = x.hypot(y);
        if ring {
            let off = (self.fan.place(x, y, self.count, self.twist) - i as f32).abs();
            // half a choice is this wide out here
            let half = TAU / self.fan.sides() as f32 / 4.0 * r;
            return r > FAN_EDGE + 0.02 + gap && r < 1.54 - gap && half * (1.0 - 2.0 * off) > gap;
        }
        let w = TAU / self.count.max(1) as f32;
        let a = x.atan2(y) + self.twist * (r.min(1.0) - 0.7) - i as f32 * w;
        let off = (a - TAU * (a / TAU).round()).abs();
        r > 0.40 + gap && r < 0.90 - gap && (w / 2.0 - off) * r > gap
    }

    /// How far to move a name sideways so it stands in the middle of its slice. Curved slices reach much further to
    /// one side than to the other.
    pub fn seat(&self, ring: bool, i: usize, (x, y): (f32, f32), h: f32, gap: f32) -> f32 {
        const FAR: f32 = 0.15;
        if self.count < 3 && !ring { return 0.0; }
        let free = |side: f32| {
            let mut t = 0.0;
            while t < 0.6 && [-0.5, 0.0, 0.5].iter().all(|v| self.holds(ring, i, x + side * (t + 0.01), y + v * h, gap)) { t += 0.01; }
            t
        };
        ((free(1.0) - free(-1.0)) / 2.0).clamp(-FAR, FAR)
    }

    /// How large a box of this size can be drawn around a place on a slice without touching its edges, 1 at most.
    pub fn room(&self, ring: bool, i: usize, (x, y): (f32, f32), (w, h): (f32, f32), gap: f32) -> f32 {
        let fits = |s: f32| {
            let (a, b) = (w * s / 2.0, h * s / 2.0);
            [(-1.0, -1.0), (-0.5, -1.0), (0.0, -1.0), (0.5, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.5, 1.0), (0.0, 1.0), (-0.5, 1.0), (-1.0, 1.0), (-1.0, 0.0)]
                .into_iter().all(|(u, v)| self.holds(ring, i, x + u * a, y + v * b, gap))
        };
        if fits(1.0) { return 1.0; }
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..7 {
            let m = (lo + hi) / 2.0;
            if fits(m) { lo = m } else { hi = m }
        }
        lo
    }

    /// The same wheel once it stands open, for finding out where things will be.
    pub fn settled(&self) -> Wheel {
        let mut w = self.clone();
        (w.open, w.fan.open) = (Spring::at(1.0), Spring::at(1.0));
        w.heat = [Spring::default(); MAX_SLICES];
        w.fan.heat = [Spring::default(); MAX_SLICES];
        w
    }

    /// Where slice text goes, how strongly it shows, and how picked it is.
    pub fn label(&self, i: usize, label_radius: f32, open_turn: f32) -> (f32, f32, f32, f32) {
        let h = self.heat[i].x;
        let a = i as f32 / self.count.max(1) as f32 * TAU - (1.0 - self.open.x) * open_turn;
        let r = label_radius * (0.55 + 0.45 * self.open.x) + 0.045 * h;
        (a.sin() * r, a.cos() * r, ((self.open.x - 0.25) / 0.45).clamp(0.0, 1.0), h.clamp(0.0, 1.0))
    }

    /// The same for a choice on the outer ring.
    pub fn fan_label(&self, i: usize, label_radius: f32, open_turn: f32) -> (f32, f32, f32, f32) {
        let f = &self.fan;
        let (h, open) = (f.heat[i].x, f.open.x);
        let q = label_radius * (0.55 + 0.45 * open) + 0.045 * h;
        let w = TAU / f.sides() as f32;
        let b = (i as f32 - (f.count as f32 - 1.0) / 2.0) * w - self.twist * (label_radius - 0.7) - (1.0 - open) * open_turn;
        let (a, r) = (b / 2.0 + f.middle(self.count, self.twist), (q.max(0.0) / FAN_BEND).sqrt());
        (a.sin() * r, a.cos() * r, ((open - 0.25) / 0.45).clamp(0.0, 1.0), h.clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(i: usize, n: usize, r: f32) -> (f32, f32) {
        let a = i as f32 / n as f32 * TAU;
        (a.sin() * r, a.cos() * r)
    }

    #[test]
    fn every_slice_is_found_at_every_count() {
        for n in 1..=MAX_SLICES {
            for i in 0..n {
                let (x, y) = on(i, n, 0.7);
                assert_eq!(slice_at(x, y, n, 0.0), Some(i), "slice {i} of {n}");
                assert_eq!(slice_at(x, y, n, 1.15), Some(i), "twisted slice {i} of {n}");
                let (x, y) = on(i, n, 9.0);
                assert_eq!(slice_at(x, y, n, 0.0), Some(i), "far flick to {i} of {n}");
            }
        }
        assert_eq!(slice_at(0.1, 0.1, 8, 0.0), None);
        assert_eq!(slice_at(0.7, 0.0, 0, 0.0), None);
    }

    #[test]
    fn twist_moves_the_edges_the_same_way_the_shader_does() {
        // shader: id = round((atan(x, y) + twist * (r - 0.7)) / width)
        let (n, twist, r) = (8, 1.15_f32, 0.95_f32);
        let w = TAU / n as f32;
        let edge = 0.5 * w - twist * (r - 0.7);
        for (a, want) in [(edge - 0.02, 0), (edge + 0.02, 1)] {
            assert_eq!(slice_at(a.sin() * r, a.cos() * r, n, twist), Some(want));
        }
    }

    #[test]
    fn it_opens_fast_and_settles() {
        let mut w = Wheel::new(8, 0.0);
        let (x, y) = on(2, 8, 0.7);
        for _ in 0..24 {
            w.step(1.0 / 120.0, x, y);
        }
        assert!(w.open.x > 0.85, "nearly open after 0.2 s, got {}", w.open.x);
        for _ in 0..240 {
            w.step(1.0 / 120.0, x, y);
        }
        assert!((w.open.x - 1.0).abs() < 0.01 && w.heat[2].x > 0.99 && w.heat[3].x.abs() < 0.01);
    }

    #[test]
    fn a_flick_right_after_the_key_lights_its_slice_at_once() {
        let mut w = Wheel::new(8, 1.15);
        let (x, y) = on(2, 8, 0.7);
        for _ in 0..10 {
            w.step(1.0 / 100.0, x, y);
        }
        assert!(w.heat[2].x > 0.75, "a tenth of a second after it appeared, got {}", w.heat[2].x);
        // and an open wheel follows the hand
        for _ in 0..60 { w.step(1.0 / 100.0, x, y); }
        let (x, y) = on(5, 8, 0.7);
        for _ in 0..5 {
            w.step(1.0 / 100.0, x, y);
        }
        assert!(w.heat[5].x > 0.65 && w.mouse[0].x < -0.2, "{} {}", w.heat[5].x, w.mouse[0].x);
    }

    #[test]
    fn a_name_that_fits_stays_inside_its_slice() {
        for twist in [0.0, 1.15] {
            for n in 1..=MAX_SLICES {
                let mut w = Wheel::new(n, twist);
                w.offer(vec![n; n]);
                (w.fan.of, w.fan.count) = (Some(0), n);
                let w = w.settled();
                for i in 0..n {
                    for ring in [false, true] {
                        let (x, y, ..) = if ring { w.fan_label(i, 0.73, 1.7) } else { w.label(i, 0.73, 1.7) };
                        let before = w.room(ring, i, (x, y), (0.7, 0.09), 0.02);
                        let x = x + w.seat(ring, i, (x, y), 0.09, 0.02);
                        let s = w.room(ring, i, (x, y), (0.7, 0.09), 0.02);
                        assert!(s > before - 0.04, "slice {i} of {n}, ring {ring}, twist {twist} lost room: {before} to {s}");
                        assert!(s > 0.25, "slice {i} of {n}, ring {ring}, twist {twist} has room for {s}");
                        if !ring && n > 1 {
                            for side in [-1.0, 1.0] {
                                assert_eq!(slice_at(x + side * s * 0.35, y, n, twist), Some(i));
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_flick_over_an_open_ring_lights_where_it_stops() {
        for (twist, of, to) in [(1.15, 0, 3), (0.0, 1, 4), (1.15, 6, 1)] {
            let mut w = Wheel::new(8, twist);
            w.offer([9; 8]);
            let (x, y) = on(of, 8, 0.9);
            for _ in 0..60 { w.step(1.0 / 120.0, x, y); }
            assert_eq!(w.fan.of, Some(of));
            let (x, y) = on(to, 8, 0.72);
            for _ in 0..6 { w.step(1.0 / 120.0, x, y); }
            assert_eq!(w.picked, slice_at(x, y, 8, twist), "0.05 s after the hand stopped, twist {twist}");
        }
    }

    #[test]
    fn motion_is_the_same_at_any_refresh_rate() {
        let run = |hz: usize| {
            let mut w = Wheel::new(8, 0.0);
            for _ in 0..hz / 4 {
                w.step(1.0 / hz as f32, 0.0, 0.7);
            }
            w.open.x
        };
        assert!((run(60) - run(240)).abs() < 0.03, "{} {}", run(60), run(240));
    }

    #[test]
    fn a_long_stall_does_not_throw_the_wheel_away() {
        let mut w = Wheel::new(8, 0.0);
        w.step(4.0, 0.0, 0.7);
        assert!(w.open.x.abs() < 1.5 && w.open.x.is_finite());
    }

    #[test]
    fn the_pick_is_locked_once_work_starts() {
        let mut w = Wheel::new(4, 0.0);
        w.point(0.0, 0.7);
        w.begin(Phase::Working);
        w.point(0.7, 0.0);
        assert_eq!(w.picked, Some(0));
    }

    #[test]
    fn a_slice_opens_its_ring_and_every_choice_on_it_can_be_picked() {
        for twist in [0.0, 1.15] {
            for n in [1, 2, 3, 4, 8, 12] {
                for of in 0..8 {
                    let mut w = Wheel::new(8, twist);
                    w.still = true;
                    w.subs[of] = n;
                    let (x, y) = on(of, 8, 0.7);
                    w.step(0.01, x, y);
                    assert_eq!((w.fan.of, w.fan.count, w.fan.picked), (Some(of), n, None));
                    for i in 0..n {
                        let (x, y, show, _) = w.fan_label(i, 0.73, 1.7);
                        assert!(x.hypot(y) > 1.25 && x.hypot(y) < 1.5 && show == 1.0);
                        w.step(0.01, x, y);
                        assert_eq!((w.picked, w.fan.picked), (Some(of), Some(i)), "choice {i} of {n} beside slice {of}, twist {twist}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_ring_waits_a_moment_and_leaves_with_its_slice() {
        let mut w = Wheel::new(8, 0.0);
        w.subs[1] = 3;
        let run = |w: &mut Wheel, secs: f32, at: (f32, f32)| (0..(secs * 120.0) as usize).for_each(|_| w.step(1.0 / 120.0, at.0, at.1));
        run(&mut w, 0.05, on(1, 8, 0.6));
        assert_eq!(w.fan.of, None, "passing over a slice opens nothing");
        run(&mut w, 0.4, on(1, 8, 0.6));
        assert_eq!(w.fan.of, Some(1));
        assert!(w.fan.open.x > 0.8);
        run(&mut w, 0.3, on(3, 8, 0.6));
        assert_eq!((w.fan.of, w.picked), (None, Some(3)));
        // moving straight out opens it at once
        run(&mut w, 0.02, on(1, 8, 0.95));
        assert_eq!(w.fan.of, Some(1));
        // far past the ring's side the pointer is on another slice again
        run(&mut w, 0.02, on(5, 8, 1.3));
        assert_eq!((w.picked, w.fan.picked), (Some(5), None));
    }

    #[test]
    fn a_straight_way_to_the_ring_is_not_caught_by_a_neighbour() {
        let go = |w: &mut Wheel, from: (f32, f32), to: (f32, f32), secs: f32| {
            let n = (secs * 120.0) as usize;
            for i in 1..=n {
                let t = i as f32 / n as f32;
                let t = t * t * (3.0 - 2.0 * t);
                w.step(1.0 / 120.0, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            }
        };
        for (twist, n, count) in [(0.0, 5, 8), (1.15, 9, 11), (1.15, 5, 11), (0.0, 12, 9)] {
            for of in 0..count {
                for i in 0..n {
                    let mut w = Wheel::new(count, twist);
                    w.offer(vec![n; count]);
                    let at = on(of, count, 0.72);
                    go(&mut w, at, at, 0.4);
                    let (x, y, ..) = w.fan_label(i, 0.73, 1.7);
                    go(&mut w, at, (x, y), 0.3);
                    assert_eq!((w.picked, w.fan.picked), (Some(of), Some(i)), "from slice {of} of {count} to choice {i} of {n}, twist {twist}");
                }
            }
        }
        // from slice to slice at an easy pace, each one is picked as soon as the pointer is on it
        let mut w = Wheel::new(8, 0.0);
        w.offer([9; 8]);
        go(&mut w, on(1, 8, 0.7), on(1, 8, 0.7), 0.4);
        for i in 0..180 {
            let a = (1.0 + i as f32 / 90.0) / 8.0 * TAU;
            let (x, y) = (a.sin() * 0.7, a.cos() * 0.7);
            w.step(1.0 / 120.0, x, y);
            assert_eq!(w.picked, slice_at(x, y, 8, 0.0));
        }
    }

    #[test]
    fn the_keyboard_walks_the_wheel_until_the_pointer_moves() {
        let mut w = Wheel::new(6, 0.0);
        w.offer([0, 4, 0, 0, 0, 0]);
        w.walk(1, 0, 0.0, 0.0);
        assert_eq!(w.picked, Some(0));
        w.walk(1, 0, 0.0, 0.0);
        w.walk(0, 1, 0.0, 0.0);
        assert_eq!((w.picked, w.fan.picked), (Some(1), Some(1)));
        w.walk(1, 0, 0.0, 0.0);
        w.step(0.01, 0.0, 0.0);
        assert_eq!((w.picked, w.fan.picked), (Some(1), Some(2)));
        w.walk(0, -1, 0.0, 0.0);
        assert_eq!((w.picked, w.fan.picked), (Some(1), None));
        w.walk(-1, 0, 0.0, 0.0);
        w.walk(-1, 0, 0.0, 0.0);
        assert_eq!(w.picked, Some(5));
        w.step(0.01, 0.0, -0.7);
        assert_eq!(w.picked, Some(3), "the pointer took over");
    }

    #[test]
    fn closing_ends_and_stillness_is_instant() {
        let mut w = Wheel::new(8, 0.0);
        w.still = true;
        w.step(0.01, 0.0, 0.7);
        assert_eq!((w.open.x, w.heat[0].x), (1.0, 1.0));
        w.still = false;
        w.begin(Phase::Closing);
        for _ in 0..90 {
            w.step(1.0 / 120.0, 0.0, 0.7);
        }
        assert!(w.gone());
    }
}
