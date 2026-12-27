// The moving background behind every page, drawn by the default skin. On the home page the wheel lives in it.

import { Pace, draw, forgetFonts, start, state } from './gl.js';
import { Spring, Wheel } from './wheel.js';
import { $, everyFrameForever, lenis, pointer } from './ui.js';
import { load } from './skin.js';

const touch = matchMedia('(hover: none)').matches;
const mix = (a, b, t) => a + (b - a) * t;
const soft = (t) => { t = Math.min(Math.max(t, 0), 1); return t * t * (3 - 2 * t); };

let slot = null, dim = 0.6;
export const stage = {
  skin: null, wheel: null, labels: [], ring: [], centre: ['', ''], at: [0, 0], radius: 200, ready: false, step: null, onReady: null,
  /** The home page: the wheel stands in this element. */
  hold(el, dark) { slot = el; dim = dark; if (this.ready) this.onReady?.(); },
  /** Every other page: only the light, this much darker. */
  rest(dark) { slot = null; dim = dark; this.step = null; this.labels = []; if (this.wheel) this.wheel = new Wheel(0, this.wheel.twist); },
};

export async function background() {
  const canvas = $('.stage');
  if (!start()) { document.documentElement.dataset.nogl = ''; return; }
  const ctx = canvas.getContext('2d', { alpha: false });
  const skin = await load('spiral-glass');
  Object.assign(stage, { skin, wheel: new Wheel(0, skin.twist) });
  stage.wheel.open.x = 1; // it takes over from the still picture in the page
  const pace = new Pace(touch ? 0.7 : 0.9, 0.4);
  const sway = [new Spring(), new Spring()], place = [], dark = new Spring(dim);
  let time = 6, W = 0, H = 0, dpr = 1, glued = false;
  const size = () => {
    dpr = Math.min(devicePixelRatio || 1, touch ? 2 : 1.5);
    W = canvas.clientWidth; H = canvas.clientHeight;
    canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr);
  };
  size();
  new ResizeObserver(size).observe(canvas);
  document.fonts?.load('600 16px "Outfit"').then(forgetFonts);

  everyFrameForever((dt, now) => {
    if (document.hidden || state(skin, true) !== 'ready') return;
    pace.frame(dt);
    time += Math.min(dt, 0.05);
    const page = document.documentElement.scrollHeight - innerHeight;
    const down = page > 0 ? lenis.scroll / page : 0;
    const px = pointer.fine && pointer.x > -1e3 ? pointer.x / innerWidth - 0.5 : 0, py = pointer.fine && pointer.y > -1e3 ? pointer.y / innerHeight - 0.5 : 0;

    let x = W * mix(0.78, 0.66, down), y = H * mix(0.16, 0.5, down), r = Math.min(W, H) * 0.42, d = dim, shown = false, held = false;
    if (slot?.isConnected) {
      const s = slot.getBoundingClientRect();
      r = s.width / 2 / 1.12;
      const sx = s.left + s.width / 2, sy = s.top + s.height / 2, top = -r * 1.45;
      shown = sy > top && !!stage.step;
      if (sy > top) { x = sx; y = sy; d = mix(0, dim, soft((H * 0.42 - sy) / (H * 0.55))); held = true; } else {
        // past the wheel the light wanders on, and ends up behind the last words of the page
        const from = lenis.scroll - (top - sy), t = soft((lenis.scroll - from) / Math.max(page - from, 1));
        x = mix(sx, W / 2, t); y = mix(top, H * 0.52, soft((t - 0.72) / 0.28)); d = mix(dim, 0.12, soft((t - 0.86) / 0.14));
        held = true;
      }
    }
    // between pages the light glides to its new place; once there, the wheel stays exactly on it
    const to = [x, y, r];
    if (!('on' in canvas.dataset)) glued = held;
    to.forEach((v, i) => { place[i] ??= new Spring(v); if (glued && held) { place[i].x = v; place[i].v = 0; } else place[i].run(v, 60, 15, dt); });
    glued = held && (glued || place.every((p, i) => Math.abs(p.x - to[i]) < 1.5));
    x = place[0].x + sway[0].run(px * 26, 40, 12, dt);
    y = place[1].x + sway[1].run(py * 26, 40, 12, dt);
    r = place[2].x;
    d = Math.max(0, dark.run(d, 50, 14, dt));
    canvas.dataset.on ??= '';
    if (!stage.ready && state(skin) === 'ready') { stage.ready = true; stage.onReady?.(); }
    stage.at = [x, y];
    stage.radius = r;
    if (shown && stage.ready) stage.step?.(dt, now);
    draw(ctx, { skin, wheel: stage.wheel, labels: stage.labels, ring: stage.ring, centre: stage.centre, at: [x * dpr, y * dpr], radius: r * dpr, time, sharp: pace.sharp, only: !shown || !stage.ready || !stage.wheel.count });
    if (d > 0.004) { ctx.globalAlpha = 1; ctx.fillStyle = `rgba(6,6,8,${d.toFixed(3)})`; ctx.fillRect(0, 0, canvas.width, canvas.height); }
  });
}
