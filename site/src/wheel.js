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
    this.heat = Array.from({ length: 12 }, () => new Spring());
    this.progress = new Spring();
  }
  /** Other choices, same place. The ring dips and springs back so the change is felt. */
  switch(count) {
    this.count = count;
    this.picked = -1;
    this.heat = Array.from({ length: 12 }, () => new Spring());
    this.open.x = Math.min(this.open.x, 0.62);
    this.open.v = 2;
  }
  begin(phase) {
    if (this.phase !== phase) { this.phase = phase; this.since = 0; }
  }
  step(dt, x, y) {
    this.since += dt;
    if (this.phase === 'open') this.picked = sliceAt(x, y, this.count, this.twist);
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
}
