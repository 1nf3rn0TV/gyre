// The skins, live: pick one, change its settings, or edit its code. Used on the home page, the skins page and in the workshop.

import { Pace, draw, forgetFonts, release, start, state } from './gl.js';
import { Spring, Wheel, TAU } from './wheel.js';
import { $, $$, caret, copy, everyFrame, glider, near, page, pointer } from './ui.js';
import { ask, load, PROMPT, READ, SHARE, Skin } from './skin.js';
import { paint } from './code.js';

const LABELS = ['JPG', 'PNG', 'WebP', 'AVIF', 'PDF', 'GIF', 'ICO', 'TIFF'];
const HIDDEN = ['font', 'font_size', 'font_weight', 'size'];
const el = (tag, props = {}, ...kids) => { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e; };
const clamp = (v) => Math.min(Math.max(v, 0), 1);

function toHsv([r, g, b]) {
  const m = Math.max(r, g, b), c = m - Math.min(r, g, b);
  const h = !c ? 0 : m === r ? ((g - b) / c + 6) % 6 : m === g ? (b - r) / c + 2 : (r - g) / c + 4;
  return [h / 6, m ? c / m : 0, m];
}
const fromHsv = ([h, s, v]) => [5, 3, 1].map((n) => { const k = (n + h * 6) % 6; return v - v * s * clamp(Math.min(k, 4 - k)); });
const hex = (c) => '#' + c.map((v) => Math.round(v * 255).toString(16).padStart(2, '0')).join('');

/** Follow a finger or the mouse over a box until it lets go. */
function track(box, use) {
  const at = (e) => { const b = box.getBoundingClientRect(); use(clamp((e.clientX - b.left) / b.width), clamp((e.clientY - b.top) / b.height)); };
  box.addEventListener('pointerdown', (e) => { e.preventDefault(); box.setPointerCapture(e.pointerId); at(e); });
  box.addEventListener('pointermove', (e) => { if (box.hasPointerCapture(e.pointerId)) at(e); });
}

/**
 * Takes numbers to a new place smoothly: a glide after a click, and a tight hold a moment into a drag.
 * `show` gets every step, and whether it was the last one.
 */
function chase(box, start, show) {
  const at = start.map((x) => new Spring(x));
  let to = start, grip = 0, held = false, last = 0;
  const step = (time) => {
    const dt = Math.min((time - last) / 1000, 0.05), n = Math.max(1, Math.ceil(dt / 0.002));
    last = time;
    grip = held ? Math.min(1, grip + dt / 0.22) : 0;
    const w = 18 + 77 * grip * grip;
    for (let i = 0; i < n; i++) at.forEach((s, k) => s.step(to[k], w * w, 2 * w, dt / n));
    const there = !box.isConnected || at.every((s, k) => Math.abs(s.x - to[k]) < 0.0005 && Math.abs(s.v) < 0.01);
    if (there) at.forEach((s, k) => { s.x = to[k]; s.v = 0; });
    show(at.map((s) => clamp(s.x)), there);
    if (there && !held) last = 0; else requestAnimationFrame(step);
  };
  // letting go can happen anywhere on the page
  box.addEventListener('pointerdown', () => {
    held = true;
    const free = new AbortController(), letGo = () => { held = false; free.abort(); };
    for (const end of ['pointerup', 'pointercancel', 'blur']) addEventListener(end, letGo, { signal: free.signal });
  });
  return (next) => { to = next; if (!last) { last = performance.now(); requestAnimationFrame(step); } };
}

function colour(v, changed, redraw) {
  let hsv = toHsv([1, 3, 5].map((i) => parseInt(v.value.slice(i, i + 2), 16) / 255));
  const word = el('span', { className: 'hex' }), swatch = el('button', { type: 'button', className: 'swatch', ariaExpanded: 'false', ariaLabel: `Change ${v.label}` });
  const square = el('div', { className: 'square' }, el('i')), hue = el('div', { className: 'hue' }, el('i'));
  const pick = el('div', { className: 'pick' }, el('div', {}, square, hue));
  const row = el('div', { className: 'var' }, el('div', { className: 'var-head' }, el('span', { textContent: v.label }), word, swatch), pick);
  const paintAll = (seen, there = true) => {
    const rgb = fromHsv(seen), now = hex(rgb);
    v.soft = there ? null : rgb;
    word.textContent = now;
    row.style.setProperty('--now', now);
    row.style.setProperty('--hue', hex(fromHsv([seen[0], 1, 1])));
    square.firstChild.style.translate = `${seen[1] * square.clientWidth}px ${(1 - seen[2]) * square.clientHeight}px`;
    hue.firstChild.style.translate = `${seen[0] * hue.clientWidth}px 0`;
  };
  // the setting has the new colour at once, only what is shown glides there
  const glide = chase(row, hsv, (seen, there) => { paintAll(seen, there); redraw(); });
  const go = (next) => { hsv = next; changed(v.name, hex(fromHsv(hsv))); glide(hsv); };
  track(square, (x, y) => go([hsv[0], x, 1 - y]));
  track(hue, (x) => go([Math.min(x, 0.9999), hsv[1], hsv[2]]));
  swatch.addEventListener('click', () => {
    const open = row.toggleAttribute('data-open');
    swatch.ariaExpanded = open;
    for (const o of $$('.var[data-open]', row.parentElement)) if (o !== row) { o.removeAttribute('data-open'); $('.swatch', o).ariaExpanded = 'false'; }
    paintAll(hsv);
  });
  queueMicrotask(() => paintAll(hsv));
  return row;
}

function number(v, changed, redraw) {
  const whole = v.step >= 1, word = el('output'), range = el('input', { type: 'range', min: v.min, max: v.max, step: whole ? v.step : 'any', ariaLabel: v.label });
  range.value = v.value;
  const part = () => clamp((range.value - v.min) / (v.max - v.min));
  const row = el('label', { className: 'var' }, el('div', { className: 'var-head' }, el('span', { textContent: v.label }), word), el('div', { className: 'slide' }, range, el('i')));
  const say = () => { word.textContent = Number(range.value).toFixed(whole ? 0 : 2); };
  const glide = chase(row, [part()], ([x], there) => {
    v.soft = there ? null : v.min + x * (v.max - v.min);
    row.style.setProperty('--fill', x);
    redraw();
  });
  range.addEventListener('input', () => { changed(v.name, whole ? Number(range.value) : Math.round(range.value * 100) / 100); say(); glide([part()]); });
  say();
  row.style.setProperty('--fill', part());
  return row;
}

function toggle(v, changed) {
  const b = el('button', { type: 'button', className: 'switch', role: 'switch', ariaChecked: String(v.value), ariaLabel: v.label }, el('i'));
  b.addEventListener('click', () => { b.ariaChecked = String(b.ariaChecked !== 'true'); changed(v.name, b.ariaChecked === 'true'); });
  return el('div', { className: 'var' }, el('div', { className: 'var-head' }, el('span', { textContent: v.label }), b));
}

function choice(v, changed) {
  const bar = el('div', { className: 'segments' });
  v.options.forEach((o, i) => {
    const b = el('button', { type: 'button', textContent: o, ariaPressed: String(i === v.value) });
    b.addEventListener('click', () => { $$('button', bar).forEach((x) => { x.ariaPressed = String(x === b); }); changed(v.name, i); rest(); });
    bar.append(b);
  });
  let rest = () => {};
  queueMicrotask(() => { rest = glider(bar, { items: () => $$('button', bar), chosen: () => $('[aria-pressed=true]', bar), hover: false }); });
  return el('div', { className: 'var' }, el('div', { className: 'var-head' }, el('span', { textContent: v.label })), bar);
}
const CONTROL = { color: colour, number, toggle, choice };

/**
 * Brings a box to life. It shows the skins on its shelf, or without a shelf the one from `get`, and then others through
 * `wear`. `changed` hears whether the settings are still the skin's own.
 */
export async function play(box, { get = null, changed: tell = null } = {}) {
  if (!start()) {
    // no graphics card: say so in place of controls that would do nothing
    box.dataset.still = '';
    if (!get) $('.play-about', box).textContent = 'Live skins need a graphics card, and this browser is running without one. This is a still picture.';
    return null;
  }
  const signal = page.signal;
  const canvas = $('.play-view', box), ctx = canvas.getContext('2d');
  const shelf = $$('.shelf button', box), ids = shelf.map((b) => b.dataset.id);
  const skins = get ? [await get()] : await Promise.all(ids.map(load));
  if (signal.aborted) return null;
  const minis = (get ? [] : skins).map((s) => { const w = new Wheel(6, s.twist); w.open.x = 1; w.picked = 1; return w; });
  let at = 0, skin = skins[0], old = null, reveal = 99, wheel = new Wheel(LABELS.length, skin.twist), time = 8, orbit = 0, alone = 2, lit = -1;
  const pace = new Pace(0.95, 0.5);
  let W = 0, H = 0, dpr = 1, visible = false;
  const slot = $('.play-wheel', box);

  const size = () => {
    dpr = Math.min(devicePixelRatio || 1, 2);
    W = box.clientWidth; H = box.clientHeight;
    canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr);
    for (const b of shelf) { const c = $('canvas', b); c.width = c.height = Math.round(c.clientWidth * dpr); }
    minis.forEach((m) => { m.drawn = 0; });
  };
  new ResizeObserver(size).observe(box);
  size();
  near(box, (is) => { visible = is; });
  document.fonts?.addEventListener('loadingdone', forgetFonts, { signal });

  const vars = $('.play-vars', box);
  const redo = () => { if (minis[at]) minis[at].drawn = 0; };
  const changed = (name, value) => { skin.set(name, value); redo(); reset(); code?.stale(); };
  const again = $('.play-reset', box);
  const reset = () => {
    const mine = Object.keys(skin.changes()).length > 0;
    again.toggleAttribute('data-show', mine || !!code?.edited());
    tell?.(mine);
  };
  const dress = () => {
    box.style.setProperty('--ink', skin.ink);
    box.style.setProperty('--paper', skin.paper);
    $('.play-name', box).textContent = skin.name;
    $('.play-name', box).style.fontFamily = `${skin.page_font.split(',').map((f) => `"${f.trim()}"`).join(',')},"Unbounded"`;
    $('.play-about', box).textContent = skin.about;
    const mine = skin, redraw = () => { mine.forget(); const mini = minis[skins.indexOf(mine)]; if (mini) mini.drawn = 0; };
    vars.replaceChildren(...skin.vars.filter((v) => !HIDDEN.includes(v.name)).map((v) => CONTROL[v.kind](v, changed, redraw)));
    vars.scrollTop = 0;
    reset();
  };
  const wear = (next, from) => {
    old = from ?? skin;
    skin = next;
    reveal = 0;
    wheel.twist = skin.twist;
    dress();
  };
  const pick = (i) => {
    if (i === at) return;
    at = i;
    shelf.forEach((b, k) => { b.ariaPressed = String(k === i); });
    wear(skins[i]);
    code?.show();
  };
  shelf.forEach((b, i) => {
    b.addEventListener('click', () => pick(i));
    b.addEventListener('pointerenter', () => { lit = i; });
    b.addEventListener('pointerleave', () => { lit = -1; });
  });
  again.addEventListener('click', () => {
    if (code?.edited()) { code.forget(); return; }
    skin.reset();
    dress();
    redo();
    code?.stale();
  });

  const text = async () => (Object.keys(skin.changes()).length ? ask(SHARE, JSON.stringify({ text: skin.text, changes: skin.changes() })) : skin.text);
  $('.copy-skin', box)?.addEventListener('click', async (e) => { const b = e.currentTarget; copy(await text(), b); });
  $('.copy-prompt', box)?.addEventListener('click', async (e) => { const b = e.currentTarget; copy(await ask(PROMPT, await text()), b); });

  const code = $('.play-code', box) ? editor(box, {
    skin: () => skin, text,
    replace(json, source) {
      const next = new Skin(json);
      next.id = skin.id;
      const before = skins[at];
      skins[at] = next;
      if (next.shader === before.shader) { skin = next; dress(); } else { wear(next, before); setTimeout(() => { if (skins.every((s) => s.shader !== before.shader)) release(before); }, 1500); }
      if (!minis.length) return;
      minis[at] = Object.assign(new Wheel(6, next.twist), { picked: 1 });
      minis[at].open.x = 1;
    },
    id: () => skin.id,
    original: () => load(skin.id),
  }) : null;

  dress();
  code?.show();

  everyFrame((dt) => {
    if (!visible || document.hidden) return;
    const now = state(skin);
    if (now === 'broken') { code?.broken(); }
    const was = old && state(old) === 'ready' ? old : null;
    if (now !== 'ready' && !was) return;
    if (!('on' in canvas.dataset)) canvas.dataset.on = '';
    pace.frame(dt);
    time += Math.min(dt, 0.05) * skin.number('speed', 1);
    const b = box.getBoundingClientRect(), s = slot.getBoundingClientRect();
    const cx = s.left - b.left + s.width / 2, cy = s.top - b.top + s.height / 2;
    const r = (Math.min(s.width, s.height) / 2 / 1.14) * (skin.number('size', 210) / (skin.get('size')?.start ?? 210));
    const mx = (pointer.x - b.left - cx) / r, my = (cy - (pointer.y - b.top)) / r;
    const here = pointer.fine && Math.hypot(mx, my) < 1.5;
    alone = here ? 0 : alone + dt;
    let x = 0, y = 0;
    if (here) [x, y] = [mx, my];
    else if (alone > 0.9) { orbit += dt * 0.95; const k = 0.72 * Math.min(1, (alone - 0.9) / 0.5); [x, y] = [Math.sin(orbit) * k, Math.cos(orbit) * k]; }
    wheel.step(dt, x, y);
    const centre = ['Sunset', wheel.picked >= 0 ? `to ${LABELS[wheel.picked]}` : 'Convert'];
    const view = { wheel, labels: LABELS, centre, at: [cx * dpr, cy * dpr], radius: r * dpr, time, sharp: pace.sharp };
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    const far = Math.hypot(W, H) / r + 1;
    if (was && (reveal < far || now !== 'ready')) { wheel.twist = was.twist; draw(ctx, { ...view, skin: was, gone: now === 'ready' ? reveal : 0 }); }
    if (now === 'ready') {
      if (reveal === 0) wheel.open = Object.assign(new Spring(0.62), { v: 2 });
      wheel.twist = skin.twist;
      // the new skin opens from the centre of the wheel outwards
      reveal += dt * (3 + reveal * 3.4);
      draw(ctx, { ...view, skin, reveal: was ? reveal : 1e6 });
      if (reveal > far) old = null;
    }
    let busy = now !== 'ready' || !shelf.length;
    skins.forEach((m, i) => {
      // one new shader at a time, so the skin on show is never kept waiting
      if (busy) return;
      const w = minis[i];
      const moving = i === lit || (w.heat[1].x < 0.98);
      if (w.drawn && !moving) return;
      if (state(m) !== 'ready') { busy = state(m) === 'busy'; return; }
      if (i === lit) { w.picked = Math.floor((time * 1.6) % 6); } else w.picked = 1;
      w.step(dt, Math.sin(TAU / 6) * 0.7, Math.cos(TAU / 6) * 0.7);
      if (i !== lit) w.picked = 1;
      const c = $('canvas', shelf[i]), half = c.width / 2, pen = c.getContext('2d');
      pen.clearRect(0, 0, c.width, c.width);
      w.drawn = draw(pen, { skin: m, wheel: w, at: [half, half], radius: half * 0.74, time, sharp: 3 });
      if (w.drawn) shelf[i].dataset.on = '';
    });
  });

  return {
    /** Another skin takes the place of this one. The old shader goes once the new one covers it. */
    wear(next) {
      const before = skin;
      skins[0] = next;
      wear(next);
      code?.show();
      setTimeout(() => { if (skin.shader !== before.shader && old?.shader !== before.shader) release(before); }, 6000);
    },
  };
}

/** The code side of the skins page: the same checker as in the app, on every change. */
function editor(box, { skin, text, replace, id, original }) {
  const field = $('textarea', box), under = $('.play-code pre', box), note = $('.code-note', box), fix = $('.copy-fix', box);
  const tabs = $('.play-tabs', box), sides = $$('.play-tab', box);
  let wait = 0, old = true, last = '', fixText = '', touched = false;
  const key = () => `gyre:draft:${id()}`;
  const place = caret(field);
  const colours = () => { under.innerHTML = paint(field.value) + '\n'; under.style.transform = `translate(${-field.scrollLeft}px, ${-field.scrollTop}px)`; };
  const say = (words, kind) => { note.textContent = words; note.dataset.kind = kind; fix.toggleAttribute('data-show', kind === 'bad'); };
  const rest = glider($('.play-tabs', box), { items: () => $$('button', tabs), chosen: () => $('[aria-selected=true]', tabs), hover: false });
  const write = async () => { if (!old) return; old = false; field.value = last = await text(); colours(); place(); };
  const go = (name) => {
    $$('button', tabs).forEach((b) => { b.ariaSelected = String(b.dataset.tab === name); });
    sides.forEach((s) => { s.toggleAttribute('data-show', s.dataset.tab === name); });
    rest();
    if (name === 'code') write();
  };
  tabs.addEventListener('click', (e) => { const b = e.target.closest('button'); if (b) go(b.dataset.tab); });

  const check = async () => {
    const source = field.value;
    const answer = await ask(READ, source);
    if (source !== field.value) return;
    if (answer.ok) {
      last = source;
      say('Works. This is what Gyre will show.', 'good');
      replace(answer.ok, source);
    } else {
      say(answer.line ? `Line ${answer.line} of the shader: ${answer.error.replace(/^.*?line \d+:?\s*/i, '')}` : answer.error, 'bad');
      fixText = answer.fix;
    }
    try { localStorage.setItem(key(), source); } catch { /* private window */ }
  };
  field.addEventListener('input', () => { touched = true; colours(); clearTimeout(wait); say('Checking', 'busy'); wait = setTimeout(check, 320); });
  field.addEventListener('scroll', colours, { passive: true });
  field.addEventListener('keydown', (e) => {
    if (e.key !== 'Tab' || e.shiftKey) return;
    e.preventDefault();
    field.setRangeText('  ', field.selectionStart, field.selectionEnd, 'end');
    field.dispatchEvent(new Event('input'));
  });
  fix.addEventListener('click', () => copy(fixText, fix));
  if (location.hash === '#code') queueMicrotask(() => go('code'));

  return {
    stale() { old = true; if ($('[data-tab=code]', tabs).ariaSelected === 'true') write(); },
    edited: () => touched,
    broken() { if (note.dataset.kind !== 'bad') { say('Gyre can read this skin, but this browser could not draw it. Try it in the app.', 'bad'); fixText = ''; fix.removeAttribute('data-show'); } },
    async show() {
      old = true;
      touched = false;
      say('Change anything. The wheel follows.', 'idle');
      let draft = null;
      try { draft = localStorage.getItem(key()); } catch { /* private window */ }
      if (draft && draft !== skin().text && $('[data-tab=code]', tabs).ariaSelected === 'true') { old = false; touched = true; field.value = draft; colours(); check(); return; }
      if ($('[data-tab=code]', tabs).ariaSelected === 'true') write();
    },
    async forget() {
      try { localStorage.removeItem(key()); } catch { /* private window */ }
      touched = false;
      old = true;
      replace(await original(), '');
      say('Change anything. The wheel follows.', 'idle');
      write();
    },
  };
}
