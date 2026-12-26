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
    pub progress: Spring,
    /// Progress reported by the work, 0 to 1.
    pub goal: f32,
    since: f32,
    /// No springs and no drift, for people who turned animations off in Windows.
    pub still: bool,
    /// Nothing can be picked yet, because the pointer has not moved since the wheel opened.
    pub hold: bool,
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
            progress: Spring::default(),
            goal: 0.0,
            since: 0.0,
            still: false,
            hold: false,
        }
    }

    /// Other choices, same place. The ring dips and springs back so the change is felt.
    pub fn switch(&mut self, count: usize) {
        self.count = count.min(MAX_SLICES);
        self.picked = None;
        self.heat = [Spring::default(); MAX_SLICES];
        if !self.still {
            self.open = Spring { x: self.open.x.min(0.62), v: 2.0 };
        }
    }

    pub fn point(&mut self, x: f32, y: f32) {
        if self.phase == Phase::Open {
            self.picked = if self.hold { None } else { slice_at(x, y, self.count, self.twist) };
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
        self.phase == Phase::Closing && (self.open.x < 0.02 || self.since > 0.6)
    }

    /// Move everything forward. The pointer is read every frame, so the wheel never lags behind a slow message.
    pub fn step(&mut self, dt: f32, x: f32, y: f32) {
        self.since += dt;
        self.point(x, y);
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
            if self.phase == Phase::Closing {
                self.open.step(0.0, 260.0, 30.0, d);
            } else {
                self.open.step(open, 190.0, 18.5, d);
            }
            self.mouse_on.step(on, 70.0, 16.0, d);
            self.mouse[0].step(x, 320.0, 32.0, d);
            self.mouse[1].step(y, 320.0, 32.0, d);
            self.progress.step(goal, 90.0, 19.0, d);
            for (i, h) in self.heat.iter_mut().enumerate() {
                let hot = self.picked == Some(i) && (self.open.x > 0.45 || self.phase != Phase::Open);
                h.step(hot as u8 as f32, 330.0, 27.0, d);
            }
        }
    }

    /// Where slice text goes, how strongly it shows, and how picked it is.
    pub fn label(&self, i: usize, label_radius: f32, open_turn: f32) -> (f32, f32, f32, f32) {
        let h = self.heat[i].x;
        let a = i as f32 / self.count.max(1) as f32 * TAU - (1.0 - self.open.x) * open_turn;
        let r = label_radius * (0.55 + 0.45 * self.open.x) + 0.045 * h;
        (a.sin() * r, a.cos() * r, ((self.open.x - 0.45) / 0.4).clamp(0.0, 1.0), h.clamp(0.0, 1.0))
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
