// A skin as the page uses it. The data comes from crates/gyre-web, so it is always the app's own.

import { root } from './ui.js';

const parse = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);

export class Skin {
  constructor(json) {
    Object.assign(this, json);
    this.vars = json.vars.map((v) => ({ ...v, start: v.value }));
    this.forget();
  }
  forget() { this.block = null; this.fam = null; }
  get(name) { return this.vars.find((v) => v.name === name); }
  set(name, value) { this.get(name).value = value; this.forget(); }
  reset() { for (const v of this.vars) { v.value = v.start; v.soft = null; } this.forget(); }
  changes() { return Object.fromEntries(this.vars.filter((v) => v.value !== v.start).map((v) => [v.name, v.value])); }
  // `soft` is what a setting shows while it glides to its new value
  number(name, otherwise) { const v = this.get(name); return v?.soft ?? v?.value ?? otherwise; }
  color(name) { const v = this.get(name); return v?.soft ?? parse(v?.value ?? '#ffffff'); }
  /** The font list for CSS. Fonts that are not on this computer fall back to the site's. */
  family() {
    this.fam ??= [...String(this.get('font')?.value ?? '').split(',').map((f) => `"${f.trim().replace(/"/g, '')}"`), '"Outfit"', 'sans-serif'].join(',');
    return this.fam;
  }
  /** The settings in the order the shader reads them, four numbers each. */
  uniforms() {
    if (!this.block) {
      this.block = new Float32Array(64);
      this.vars.filter((v) => v.kind !== 'font').forEach((v, i) => {
        this.block.set(v.kind === 'color' ? [...(v.soft ?? parse(v.value)), 1] : [Number(v.soft ?? v.value), 0, 0, 0], i * 4);
      });
    }
    return this.block;
  }
}

const loaded = new Map();
/** Loads a built-in skin once. Every caller gets its own copy, so changes stay where they were made. */
export async function load(id) {
  if (!loaded.has(id)) loaded.set(id, fetch(`${root}data/${id}.json`).then((r) => r.json()));
  return new Skin(await loaded.get(id));
}

// The skin checker, only downloaded when it is needed.
let checker = null;
export async function ask(what, input) {
  checker ??= WebAssembly.instantiateStreaming(fetch(`${root}data/checker.wasm`)).then((m) => m.instance.exports);
  const w = await checker;
  const bytes = new TextEncoder().encode(input);
  const p = w.gyre_alloc(bytes.length);
  new Uint8Array(w.memory.buffer, p, bytes.length).set(bytes);
  const out = w.gyre_call(what, p, bytes.length);
  const n = new DataView(w.memory.buffer).getUint32(out, true);
  const answer = JSON.parse(new TextDecoder().decode(new Uint8Array(w.memory.buffer, out + 4, n)));
  w.gyre_free(out, n + 4);
  return answer;
}
export const READ = 0, SHARE = 1, PROMPT = 2;
