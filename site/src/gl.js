// Draws Gyre skins with WebGL 2. The shaders are the app's own, translated by crates/gyre-web.
// One hidden WebGL canvas draws for every visible canvas, so each shader is compiled once.

const clamp = (v, a = 0, b = 1) => Math.min(Math.max(v, a), b);
const VERTEX = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }`;

let gl = null, canvas = null, parallel = null, buffer = null;
let programs = new Map();
const frame = new Float32Array(128);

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

// Every skin is two programs: the whole thing, and the background alone, which is ready much sooner.
const name = (skin, alone) => (alone ? 'alone' : 'whole') + skin.shader;
function program(skin, alone) {
  let p = programs.get(name(skin, alone));
  if (!p) {
    const shader = (kind, text) => {
      const s = gl.createShader(kind);
      gl.shaderSource(s, text);
      gl.compileShader(s);
      return s;
    };
    const id = gl.createProgram();
    gl.attachShader(id, shader(gl.VERTEX_SHADER, VERTEX));
    gl.attachShader(id, shader(gl.FRAGMENT_SHADER, skin.shader.replace('\n', `\n#define GY_WHEEL ${!alone}\n`)));
    gl.linkProgram(id);
    p = { id, state: 'busy' };
    programs.set(name(skin, alone), p);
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
export const state = (skin, alone = false) => (gl && !gl.isContextLost() ? program(skin, alone).state : 'busy');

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
export const forgetFonts = () => fonts.clear();

/**
 * Draws one wheel or background on a normal 2D canvas.
 * While one skin replaces another, `reveal` is how far the new one reaches and `gone` how far the old one is covered.
 * `at` and `radius` are in that canvas's pixels. `sharp` is how many of its pixels the shader draws:
 * less than 1 to be faster, 3 for small pictures with clean edges. `only` draws the background without the wheel.
 */
export function draw(ctx, { skin, wheel, labels = [], centre = ['', ''], at, radius, time, reveal = 1e6, gone = 0, sharp = 1, only = false }) {
  if (state(skin, only) !== 'ready') return false;
  const p = program(skin, only);
  const W = ctx.canvas.width, H = ctx.canvas.height;
  const w = Math.max(1, Math.round(W * sharp)), h = Math.max(1, Math.round(H * sharp));
  if (canvas.width < w || canvas.height < h) {
    canvas.width = Math.max(canvas.width, w);
    canvas.height = Math.max(canvas.height, h);
  }
  const grow = radius / skin.number('size', 210);
  const family = skin.family();
  const size = skin.number('font_size', 16) * grow, weight = skin.number('font_weight', 600);
  frame.fill(0);
  frame.set([at[0] * sharp, at[1] * sharp, w, h, radius * sharp, time, only ? 0 : Math.max(wheel.open.x, 0.02), Math.max(wheel?.count || 1, 1)]);
  if (wheel) frame.set([wheel.mouse[0].x, wheel.mouse[1].x, clamp(wheel.on.x), clamp(wheel.progress.x)], 8);
  frame.set([0, 1, 0, reveal], 12);
  const lines = [];
  if (!only) {
    const n = wheel.count;
    for (let i = 0; i < n; i++) {
      frame[16 + i * 4] = clamp(wheel.heat[i].x, -0.1, 1.25);
      if (!labels[i]) continue;
      const l = line(labels[i], family, size, weight);
      const [x, y, show, heat] = wheel.label(i, skin.label_radius, skin.open_turn);
      const side = Math.abs(x / Math.max(Math.hypot(x, y), 0.01));
      const chord = n > 2 ? 2 * Math.sin(Math.PI / n) * skin.label_radius : 0.8;
      const room = clamp(chord * (1 - side) + 0.6 * side, 0.2, 0.8) * radius * 0.94;
      const fit = Math.min(room / l.w, 1);
      frame[17 + i * 4] = (l.w * fit * 0.5) / radius;
      lines.push([l, x, y, show, heat, fit]);
    }
  }
  frame.set(skin.uniforms(), 64);

  gl.viewport(0, 0, w, h);
  gl.useProgram(p.id);
  gl.uniform1f(p.height, h);
  gl.bufferSubData(gl.UNIFORM_BUFFER, 0, frame);
  gl.enable(gl.SCISSOR_TEST);
  gl.scissor(0, 0, w, h);
  gl.clearColor(0, 0, 0, 0);
  gl.clear(gl.COLOR_BUFFER_BIT);
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  ctx.globalAlpha = 1;
  ctx.drawImage(canvas, 0, canvas.height - h, w, h, 0, 0, W, H);
  if (only) return true;

  const cool = skin.color('text'), hot = skin.color('text_picked');
  const css = (c, a) => `rgba(${c.map((v) => Math.round(v * 255)).join(',')},${a})`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  for (const [l, x, y, show, heat, fit] of lines) {
    if (show <= 0 || Math.hypot(x, y) > reveal || Math.hypot(x, y) < gone) continue;
    const k = fit * (1 + 0.08 * heat);
    ctx.save();
    ctx.translate(at[0] + x * radius, at[1] - y * radius + size * 0.05);
    ctx.scale(k, k);
    ctx.font = l.font;
    ctx.fillStyle = css(cool.map((c, i) => c + (hot[i] - c) * heat), show);
    ctx.fillText(l.text, 0, 0);
    ctx.restore();
  }
  const show = clamp((wheel.open.x - 0.55) / 0.35);
  const big = Math.max(size, 12 * grow) * 1.06;
  if (show > 0 && reveal > 0.2 && gone <= 0.2) {
    ctx.fillStyle = css(skin.color('text_center'), show);
    const put = (t, s, wt, dy) => {
      if (!t) return;
      const l = line(t, family, s, wt), fit = Math.min((radius * 0.66) / l.w, 1);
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
  for (const alone of [true, false]) {
    const p = programs.get(name(skin, alone));
    if (p) { gl.deleteProgram(p.id); programs.delete(name(skin, alone)); }
  }
}
