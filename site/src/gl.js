// Draws Gyre skins with WebGL 2. The shaders are the app's own, translated by crates/gyre-web.
// One hidden WebGL canvas draws for every visible canvas, so each shader is compiled once.

import { TAU, BEND } from './wheel.js';

const clamp = (v, a = 0, b = 1) => Math.min(Math.max(v, a), b);
const VERTEX = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }`;

let gl = null, canvas = null, parallel = null, buffer = null;
let programs = new Map();
// the numbers a shader reads, in the order of GyreFrame in crates/gyre-skin/src/prelude.glsl
const VIEW = 0, WHEEL = 4, MOUSE = 8, MISC = 12, FAN = 16, SHAPE = 20, SLICES = 24, VARS = 72;
const frame = new Float32Array(136);

/** False when this browser cannot draw skins. */
export function start() {
  if (gl) return true;
  canvas = document.createElement('canvas');
  // without a graphics card the browser would draw every pixel on the processor: a still picture is kinder
  gl = canvas.getContext('webgl2', { failIfMajorPerformanceCaveat: true, powerPreference: 'high-performance', alpha: true, premultipliedAlpha: true, antialias: false, depth: false, stencil: false });
  if (!gl) return false;
  canvas.addEventListener('webglcontextlost', (e) => { e.preventDefault(); programs = new Map(); });
  canvas.addEventListener('webglcontextrestored', prepare);
  prepare();
  return true;
}

function prepare() {
  parallel = gl.getExtension('KHR_parallel_shader_compile');
  buffer = gl.createBuffer();
  gl.bindBuffer(gl.UNIFORM_BUFFER, buffer);
  gl.bufferData(gl.UNIFORM_BUFFER, frame.byteLength, gl.DYNAMIC_DRAW);
  gl.bindBufferBase(gl.UNIFORM_BUFFER, 0, buffer);
  gl.bindVertexArray(gl.createVertexArray());
}

// Every skin is up to three programs: the whole thing, the background alone, which is ready much sooner, and the outer
// ring, which is only prepared once the wheel is there.
const name = (skin, part) => part + (part === 'ring' ? skin.ring : skin.shader);
function program(skin, part) {
  let p = programs.get(name(skin, part));
  if (!p) {
    const shader = (kind, text) => {
      const s = gl.createShader(kind);
      gl.shaderSource(s, text);
      gl.compileShader(s);
      return s;
    };
    const id = gl.createProgram();
    gl.attachShader(id, shader(gl.VERTEX_SHADER, VERTEX));
    gl.attachShader(id, shader(gl.FRAGMENT_SHADER, part === 'ring' ? skin.ring : skin.shader.replace('\n', `\n#define GY_WHEEL ${part === 'whole'}\n`)));
    gl.linkProgram(id);
    p = { id, state: 'busy' };
    programs.set(name(skin, part), p);
  }
  if (p.state === 'busy' && (!parallel || gl.getProgramParameter(p.id, parallel.COMPLETION_STATUS_KHR))) {
    if (gl.getProgramParameter(p.id, gl.LINK_STATUS)) {
      p.state = 'ready';
      p.height = gl.getUniformLocation(p.id, 'gyHeight');
      gl.uniformBlockBinding(p.id, gl.getUniformBlockIndex(p.id, 'GyreBlock'), 0);
    } else {
      p.state = 'broken';
    }
  }
  return p;
}

/** 'busy' while the graphics card prepares it, then 'ready', or 'broken'. Asking starts it. */
export const state = (skin, alone = false) => (gl && !gl.isContextLost() ? program(skin, alone ? 'alone' : 'whole').state : 'busy');
/** Can this skin draw its outer ring yet? The first answer starts it, once the wheel itself is ready. */
export const ringed = (skin) => !!skin.ring && state(skin) === 'ready' && program(skin, 'ring').state === 'ready';

const fonts = new Map();
const pen = document.createElement('canvas').getContext('2d');
/** A line of text and its width. */
function line(text, family, size, weight) {
  const font = `${Math.round(weight)} ${size.toFixed(2)}px ${family}`;
  const key = font + text;
  let w = fonts.get(key);
  if (w === undefined) {
    if (fonts.size > 3000) fonts.clear();
    pen.font = font;
    w = pen.measureText(text).width;
    fonts.set(key, w);
  }
  return { text, font, w: Math.max(w, 1) };
}
export const forgetFonts = () => { fonts.clear(); seats.clear(); };

// full wheels have narrow slices, so all of their labels are a little smaller
const small = (n) => Math.min(Math.sqrt(9 / n), 1);
/** How much larger the name of a picked slice is. */
const GROWS = 1.06;
/** Where each name stands and how much of it fits, so it is worked out once. */
const seats = new Map();
/** A name in two rows, broken where the longer one is shortest. */
function halves(t) {
  let best = null;
  for (let i = 1; i < t.length - 1; i++) {
    if (t[i] !== ' ' && t[i] !== '-') continue;
    const rows = [t.slice(0, t[i] === '-' ? i + 1 : i), t.slice(i + 1)], long = Math.max(rows[0].length, rows[1].length);
    if (!best || long < best[0]) best = [long, rows];
  }
  return best && best[1];
}
const css = (c, a) => `rgba(${c.map((v) => Math.round(v * 255)).join(',')},${a})`;

/**
 * Draws one wheel or background on a normal 2D canvas.
 * While one skin replaces another, `reveal` is how far the new one reaches and `gone` how far the old one is covered.
 * `at` and `radius` are in that canvas's pixels. `sharp` is how many of its pixels the shader draws:
 * less than 1 to be faster, 3 for small pictures with clean edges. `only` draws the background without the wheel.
 * `ring` are the words on the outer ring while it is open. The same steps as crates/gyre-app/src/look.rs.
 */
export function draw(ctx, { skin, wheel, labels = [], ring = [], centre = ['', ''], at, radius, time, reveal = 1e6, gone = 0, sharp = 1, only = false }) {
  if (state(skin, only) !== 'ready') return false;
  const W = ctx.canvas.width, H = ctx.canvas.height;
  const w = Math.max(1, Math.round(W * sharp)), h = Math.max(1, Math.round(H * sharp));
  if (canvas.width < w || canvas.height < h) {
    canvas.width = Math.max(canvas.width, w);
    canvas.height = Math.max(canvas.height, h);
  }
  const grow = radius / skin.number('size', 210);
  const family = skin.family();
  const size = skin.number('font_size', 16) * grow, weight = skin.number('font_weight', 600);
  const fan = !only && wheel.fan.of >= 0 && reveal > 2 && !gone && ringed(skin) ? wheel.fan : null;
  frame.fill(0);
  frame.set([at[0] * sharp, at[1] * sharp, w, h], VIEW);
  frame.set([radius * sharp, time, only ? 0 : Math.max(wheel.open.x, 0.02), Math.max(wheel?.count || 1, 1)], WHEEL);
  if (wheel) frame.set([wheel.mouse[0].x, wheel.mouse[1].x, clamp(wheel.on.x), clamp(wheel.progress.x)], MOUSE);
  frame.set([0, 1, 0, reveal], MISC);
  frame.set(fan ? [fan.middle(wheel.count, wheel.twist), fan.sides, fan.count, clamp(fan.open.x, 0, 1.2)] : [0, 8, 0, 0], FAN);
  frame.set([skin.twist, skin.open_turn, 0, 0], SHAPE);
  const lines = [];
  if (!only) {
    const n = wheel.count;
    // every name stays inside its slice, also while it is picked and a little larger
    const put = (words, on, count) => {
      const s = size * small(on ? fan.sides : n), fits = [];
      for (let i = 0; i < count; i++) {
        if (!words[i]) continue;
        const key = [on, i, n, wheel.twist, on ? [fan.of, fan.count] : '', skin.label_radius, skin.plated, words[i], family, weight, (s / radius).toFixed(3)].join();
        let seat = seats.get(key);
        if (!seat) {
          const at = (l, tall, out) => wheel.seat(on, i, skin.label_radius + out, (l.w * GROWS) / radius, (s * tall * GROWS) / radius, 0.03, skin.plated);
          // on a plate a picked name moves out with it
          const wide = skin.plate ? (skin.plate * 2 * Math.sin(Math.PI / (on ? fan.sides * 2 : Math.max(n, 3))) * (on ? Math.sqrt(skin.label_radius / BEND) : skin.label_radius) * radius) / GROWS : 1e6;
          const room = (l, tall) => { const a = at(l, tall, 0); return skin.plated ? [0, Math.min(a[1], at(l, tall, 0.045)[1], wide / l.w)] : a; };
          const one = [[words[i]], ...room(line(words[i], family, s, weight), 0.95)];
          const rows = one[2] < 0.92 ? halves(words[i]) : null;
          // two rows only when they make the letters clearly larger
          const two = rows && [rows, ...room(line(rows.reduce((a, b) => (line(a, family, s, weight).w > line(b, family, s, weight).w ? a : b)), family, s, weight), 1.95)];
          if (seats.size > 600) seats.clear();
          seats.set(key, (seat = two && two[2] > one[2] * 1.12 ? two : one));
        }
        fits.push([i, ...seat]);
      }
      // letters of one size look calm, so everybody follows the tightest slice, down to a point
      const common = Math.max(0.78, Math.min(1, ...fits.map((f) => f[3])));
      for (const [i, rows, aside, own] of fits) {
        const [x, y, show, heat] = on ? wheel.fanLabel(i, skin.label_radius, skin.open_turn, !skin.plated) : wheel.label(i, skin.label_radius, skin.open_turn, !skin.plated);
        const fit = Math.max(Math.min(own, common), 0.45), l = rows.map((r) => line(r, family, s, weight));
        frame[SLICES + i * 4 + (on ? 3 : 1)] = (Math.max(...l.map((l) => l.w)) * fit * 0.5) / radius;
        lines.push([l, x + aside * (on ? fan.open.x : wheel.open.x), y, show, heat, fit, s]);
      }
    };
    for (let i = 0; i < n; i++) frame[SLICES + i * 4] = clamp(wheel.heat[i].x, -0.1, 1.25);
    put(labels, false, n);
    for (let i = 0; fan && i < fan.count; i++) frame[SLICES + i * 4 + 2] = clamp(fan.heat[i].x, -0.1, 1.25);
    if (fan) put(ring, true, fan.count);
  }
  frame.set(skin.uniforms(), VARS);

  gl.viewport(0, 0, w, h);
  gl.bufferSubData(gl.UNIFORM_BUFFER, 0, frame);
  gl.enable(gl.SCISSOR_TEST);
  gl.clearColor(0, 0, 0, 0);
  ctx.globalAlpha = 1;
  for (const part of only ? ['alone'] : fan ? ['whole', 'ring'] : ['whole']) {
    const p = program(skin, part);
    // the ring only covers its own surroundings
    const [x, y, r] = part === 'ring' ? [at[0] * sharp, h - at[1] * sharp, radius * sharp * 2] : [w / 2, h / 2, w + h];
    const [left, low] = [Math.max(0, Math.floor(x - r)), Math.max(0, Math.floor(y - r))];
    const box = [left, low, Math.min(w, Math.ceil(x + r)) - left, Math.min(h, Math.ceil(y + r)) - low];
    if (box[2] <= 0 || box[3] <= 0) continue;
    gl.useProgram(p.id);
    gl.uniform1f(p.height, h);
    gl.scissor(...box);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    const k = [W / w, H / h];
    ctx.drawImage(canvas, box[0], canvas.height - box[1] - box[3], box[2], box[3], box[0] * k[0], (h - box[1] - box[3]) * k[1], box[2] * k[0], box[3] * k[1]);
  }
  if (only) return true;

  const cool = skin.color('text'), hot = skin.color('text_picked');
  const warm = (heat) => cool.map((c, i) => c + (hot[i] - c) * heat);
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  for (const [rows, x, y, show, heat, fit, s] of lines) {
    if (show <= 0 || Math.hypot(x, y) > reveal || Math.hypot(x, y) < gone) continue;
    const k = fit * (1 + (GROWS - 1) * heat);
    ctx.save();
    ctx.translate(at[0] + x * radius, at[1] - y * radius + size * 0.05);
    ctx.scale(k, k);
    ctx.fillStyle = css(warm(heat), show);
    rows.forEach((l, i) => { ctx.font = l.font; ctx.fillText(l.text, 0, (i - (rows.length - 1) / 2) * s * 1.08); });
    ctx.restore();
  }
  // a small arrow on every slice that has more to offer
  for (let i = 0; i < wheel.count; i++) {
    if (!(wheel.subs[i] > 0) || reveal < 1 || gone) continue;
    const [, , show, heat] = wheel.label(i, 0.7, 0);
    const mine = wheel.fan.of === i ? clamp(wheel.fan.open.x) : 0, out = 0.925 + 0.05 * heat + 0.03 * mine;
    const a = (i / wheel.count) * TAU - wheel.twist * (out - 0.7) - (1 - wheel.open.x) * skin.open_turn;
    const dx = Math.sin(a), dy = -Math.cos(a), px = at[0] + dx * out * radius, py = at[1] + dy * out * radius, s = Math.max(0.024 * radius, 2.8);
    ctx.strokeStyle = css(warm(heat), show * (0.62 + 0.38 * heat) * (1 - 0.6 * mine));
    ctx.lineWidth = Math.max(0.0105 * radius, 1.4);
    ctx.lineCap = ctx.lineJoin = 'round';
    ctx.beginPath();
    ctx.moveTo(px - dx * s * 0.5 + dy * s, py - dy * s * 0.5 - dx * s);
    ctx.lineTo(px + dx * s * 0.6, py + dy * s * 0.6);
    ctx.lineTo(px - dx * s * 0.5 - dy * s, py - dy * s * 0.5 + dx * s);
    ctx.stroke();
  }
  const show = clamp((wheel.open.x - 0.55) / 0.35);
  const big = Math.max(size, 12 * grow) * 1.06;
  if (show > 0 && reveal > 0.2 && gone <= 0.2) {
    ctx.fillStyle = css(skin.color('text_center'), show);
    const put = (t, s, wt, dy) => {
      if (!t) return;
      const l = line(t, family, s, wt), fit = Math.min((radius * 0.62) / l.w, 1);
      ctx.save();
      ctx.translate(at[0], at[1] + dy + size * 0.05);
      ctx.scale(fit, fit);
      ctx.font = l.font;
      ctx.fillText(t, 0, 0);
      ctx.restore();
    };
    put(centre[0], big, Math.max(weight, 600), centre[1] ? -big * 0.6 : 0);
    put(centre[1], big * 0.88, Math.max(weight - 100, 400), big * 0.6);
  }
  return true;
}

/** Lowers the sharpness of a view when this computer cannot keep up, so motion stays smooth. */
export class Pace {
  constructor(sharp = 1, least = 0.45) { this.sharp = sharp; this.least = least; this.bad = 0; }
  frame(dt) {
    if (dt > 0.2) return; // the page was hidden
    this.bad = dt > 0.0225 ? this.bad + 1 : Math.max(0, this.bad - 0.34);
    if (this.bad > 14 && this.sharp > this.least) {
      this.sharp = Math.max(this.least, this.sharp * 0.82);
      this.bad = 0;
    }
  }
}

/** Lets go of a shader that will not be drawn again, such as an older version in the editor. */
export function release(skin) {
  for (const part of ['alone', 'whole', 'ring']) {
    const p = programs.get(name(skin, part));
    if (p) { gl.deleteProgram(p.id); programs.delete(name(skin, part)); }
  }
}
