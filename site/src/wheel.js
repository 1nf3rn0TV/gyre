// The wheel's motion and hit testing, the same numbers as crates/gyre-wheel/src/lib.rs.
// Positions are in wheel units: centre 0,0, edge about 1, y up. Slice 0 is at the top, then clockwise.

export const TAU = Math.PI * 2;
export const DEAD = 0.36;
const clamp = (v, a = 0, b = 1) => Math.min(Math.max(v, a), b);

export class Spring {
  constructor(x = 0) { this.x = x; this.v = 0; }
  step(to, k, d, dt) {
    this.v += ((to - this.x) * k - this.v * d) * dt;
    this.x += this.v * dt;
  }
  /** Small fixed steps, so motion is the same on every screen. */
  run(to, k, d, dt) {
    const n = Math.max(1, Math.ceil(Math.min(dt, 0.05) / 0.004));
    for (let i = 0; i < n; i++) this.step(to, k, d, Math.min(dt, 0.05) / n);
    return this.x;
  }
}

export function sliceAt(x, y, count, twist) {
  const r = Math.hypot(x, y);
  if (!count || r < DEAD) return -1;
  const a = Math.atan2(x, y) + twist * (Math.min(r, 1) - 0.7);
  return ((Math.round((a / TAU) * count) % count) + count) % count;
}

/**
 * The outer ring: more choices for one slice, just outside the wheel. It is a wheel too, seen through z -> z * z,
 * which bends a wide fan out of a round wheel. The shader does the same sum.
 */
export const BEND = 0.381, EDGE = 1.05;
const REST = 0.13, MIDDLE = 1.36;
const springs = () => Array.from({ length: 12 }, () => new Spring());
class Fan {
  constructor(of = -1, count = 0) {
    Object.assign(this, { of, count, open: Object.assign(new Spring(), { v: of < 0 ? 0 : 3 }), picked: -1, heat: springs(), rest: 0 });
  }
  get sides() { return Math.max(this.count, 8); }
  middle(slices, twist) { return (Math.max(this.of, 0) / Math.max(slices, 1)) * TAU - twist * 0.42; }
  place(x, y, slices, twist) {
    const q = Math.min(BEND * (x * x + y * y), 1);
    let a = Math.atan2(x, y) - this.middle(slices, twist);
    a -= TAU * Math.round(a / TAU);
    return (2 * a + twist * (q - 0.7)) / (TAU / this.sides) + (this.count - 1) / 2;
  }
}

export class Wheel {
  constructor(count, twist = 0) {
    this.count = count;
    this.twist = twist;
    this.phase = 'open';
    this.picked = -1;
    this.goal = 0;
    this.since = 0;
    this.open = new Spring();
    this.on = new Spring();
    this.mouse = [new Spring(), new Spring()];
    this.heat = springs();
    /** How many more choices each slice has. A page sets it once it can draw the ring. */
    this.subs = [];
    this.fan = new Fan();
    this.progress = new Spring();
    /** Where the pointer was, and how fast it goes, in wheel units a second. */
    this.last = null;
    this.pace = [0, 0];
  }
  /** Other choices, same place. The ring dips and springs back so the change is felt. */
  switch(count) {
    this.count = count;
    this.picked = -1;
    this.heat = springs();
    this.subs = [];
    this.fan = new Fan();
    this.open.x = Math.min(this.open.x, 0.62);
    this.open.v = 2;
  }
  begin(phase) {
    if (this.phase !== phase) { this.phase = phase; this.since = 0; }
  }
  point(x, y) {
    if (this.phase !== 'open') return;
    const f = this.fan;
    f.picked = -1;
    // on the ring its own slice stays picked, even where another slice would be nearer
    if (f.of >= 0 && f.of === this.picked && Math.hypot(x, y) > EDGE) {
      const at = f.place(x, y, this.count, this.twist);
      if (at > -0.95 && at < f.count - 0.05) { f.picked = Math.min(Math.max(Math.round(at), 0), f.count - 1); return; }
    }
    const slice = sliceAt(x, y, this.count, this.twist);
    // on the way out to the ring, passing over the edge of a neighbour changes nothing
    if (slice >= 0 && f.of >= 0 && f.of === this.picked && this.leaving(x, y)) return;
    this.picked = slice;
  }
  follow(dt, x, y) {
    if (this.last && dt > 0) {
      const k = 1 - Math.exp(-dt / 0.04);
      [x, y].forEach((p, i) => { this.pace[i] += ((p - this.last[i]) / dt - this.pace[i]) * k; });
    }
    this.last = [x, y];
  }
  /** Is the pointer on its way from an open slice to a choice on its ring? It has to go outwards, or be quick. */
  leaving(x, y) {
    const speed = Math.hypot(...this.pace);
    if (speed < 0.4) return false;
    const [ux, uy] = this.pace.map((v) => v / speed), out = x * ux + y * uy, r = Math.hypot(x, y);
    // where it crosses the ring if it goes on like this
    const far = Math.sqrt(Math.max(out * out - r * r + MIDDLE * MIDDLE, 0)) - out;
    const at = this.fan.place(x + ux * far, y + uy * far, this.count, this.twist);
    return at > -0.95 && at < this.fan.count - 0.05 && (out > 0.5 * r || speed > 2.5);
  }
  /** Opens the ring of the slice the pointer rests on, and closes it when the pointer moves on. */
  turn(dt, x, y) {
    const has = this.phase === 'open' && this.subs[this.picked] > 0 ? this.picked : -1;
    const same = has >= 0 && has === this.fan.of;
    this.fan.rest = has >= 0 && !same ? this.fan.rest + dt : 0;
    if (has >= 0 && !same && (this.fan.of < 0 || this.fan.open.x < 0.12) && (this.fan.rest > REST || Math.hypot(x, y) > 0.86)) this.fan = new Fan(has, this.subs[has]);
    const f = this.fan;
    if (f.of < 0) return;
    const stays = has === f.of || (this.phase === 'working' && this.picked === f.of && f.picked >= 0 && this.since < 0.12);
    if (!stays && f.open.x < 0.03) { this.fan = new Fan(); return; }
    const n = Math.max(1, Math.ceil(Math.min(dt, 0.05) / 0.004)), d = Math.min(dt, 0.05) / n;
    for (let i = 0; i < n; i++) {
      if (stays) f.open.step(1, 260, 22, d); else f.open.step(0, 620, 50, d);
      for (let s = 0; s < f.count; s++) f.heat[s].step(f.picked === s && f.open.x > 0.4 ? 1 : 0, 360, 27, d);
    }
  }
  step(dt, x, y) {
    this.since += dt;
    this.follow(dt, x, y);
    this.point(x, y);
    this.turn(dt, x, y);
    const closing = this.phase === 'closing';
    const goal = this.phase === 'working' ? clamp(this.goal, 0, 0.98) : this.phase === 'done' ? 1 : 0;
    const n = Math.max(1, Math.ceil(Math.min(dt, 0.05) / 0.004));
    const d = Math.min(dt, 0.05) / n;
    for (let i = 0; i < n; i++) {
      if (closing) this.open.step(0, 260, 30, d); else this.open.step(1, 190, 18.5, d);
      this.on.step(this.phase === 'open' ? 1 : 0, 70, 16, d);
      this.mouse[0].step(x, 320, 32, d);
      this.mouse[1].step(y, 320, 32, d);
      this.progress.step(goal, 90, 19, d);
      for (let s = 0; s < this.count; s++) {
        const hot = this.picked === s && (this.open.x > 0.45 || this.phase !== 'open');
        this.heat[s].step(hot ? 1 : 0, 330, 27, d);
      }
    }
  }
  label(i, radius, turn) {
    const h = this.heat[i].x;
    const a = (i / this.count) * TAU - (1 - this.open.x) * turn;
    const r = radius * (0.55 + 0.45 * this.open.x) + 0.045 * h;
    return [Math.sin(a) * r, Math.cos(a) * r, clamp((this.open.x - 0.45) / 0.4), clamp(h)];
  }
  /** The same for a choice on the outer ring. */
  fanLabel(i, radius, turn) {
    const f = this.fan, h = f.heat[i].x;
    const q = radius * (0.55 + 0.45 * f.open.x) + 0.045 * h;
    const b = (i - (f.count - 1) / 2) * (TAU / f.sides) - this.twist * (radius - 0.7) - (1 - f.open.x) * turn;
    const a = b / 2 + f.middle(this.count, this.twist), r = Math.sqrt(q / BEND);
    return [Math.sin(a) * r, Math.cos(a) * r, clamp((f.open.x - 0.45) / 0.4), clamp(h)];
  }
}
