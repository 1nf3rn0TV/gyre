// What every page shares: smooth scrolling, gliding markers, sections that rise in, the gliding caret, copying.

import Lenis from 'lenis';

/** The site's own address, whatever folder it is served from. */
export const root = new URL(document.documentElement.dataset.root || './', location.href).href;
export const $ = (q, from = document) => from.querySelector(q);
export const $$ = (q, from = document) => [...from.querySelectorAll(q)];

// ----- a page and everything it started end together -----
let scope = new AbortController();
/** Ends when the visitor goes to another page. Pass it to every listener outside the page's own elements. */
export const page = { get signal() { return scope.signal; } };
const forever = new AbortController().signal;

// ----- one clock for everything that moves -----
let jobs = [];
const always = [];
let last = 0;
export const lenis = new Lenis({ lerp: 0.075, smoothWheel: true, syncTouch: false, anchors: { offset: -96 } });
function tick(now) {
  const dt = Math.min((now - last) / 1000, 0.25);
  last = now;
  lenis.raf(now);
  for (const j of always) j(dt, now);
  for (const j of jobs) j(dt, now);
  requestAnimationFrame(tick);
}
requestAnimationFrame((t) => { last = t; tick(t); });
export const everyFrame = (job) => { jobs.push(job); };
export const everyFrameForever = (job) => { always.push(job); };
export function leave() {
  scope.abort();
  scope = new AbortController();
  jobs = [];
}

/** Where the pointer is. `fine` is false for fingers. */
export const pointer = { x: -1e4, y: -1e4, fine: false };
addEventListener('pointermove', (e) => { pointer.x = e.clientX; pointer.y = e.clientY; pointer.fine = e.pointerType !== 'touch'; }, { passive: true });
document.documentElement.addEventListener('pointerleave', () => { pointer.x = pointer.y = -1e4; });

// ----- one marker that glides to what is chosen or pointed at -----
export function glider(box, { items, chosen, hover = true, stays = false }) {
  const signal = stays ? forever : page.signal;
  let mark = $(':scope > .glider', box), shown = !!mark, wait = 0;
  if (!mark) {
    mark = document.createElement('span');
    mark.className = 'glider';
    mark.style.opacity = 0;
    box.prepend(mark);
  }
  const to = (el) => {
    if (!el || !el.offsetWidth) { mark.style.opacity = 0; shown = false; return; }
    if (!shown) mark.style.transition = 'opacity .25s';
    mark.style.opacity = 1;
    mark.style.transform = `translate(${el.offsetLeft}px, ${el.offsetTop}px)`;
    mark.style.width = `${el.offsetWidth}px`;
    mark.style.height = `${el.offsetHeight}px`;
    if (!shown) { shown = true; requestAnimationFrame(() => requestAnimationFrame(() => { mark.style.transition = ''; })); }
  };
  const rest = () => to(chosen());
  if (hover) {
    for (const el of items()) {
      el.addEventListener('pointerenter', (e) => { if (e.pointerType === 'mouse') { clearTimeout(wait); wait = setTimeout(() => to(el), 30); } }, { signal });
    }
    box.addEventListener('pointerleave', () => { clearTimeout(wait); wait = setTimeout(rest, 240); }, { signal });
  }
  const sizes = new ResizeObserver(rest);
  sizes.observe(box);
  signal.addEventListener('abort', () => sizes.disconnect());
  document.fonts?.ready.then(rest);
  rest();
  return rest;
}

// ----- things arrive -----
const seen = new IntersectionObserver((all) => {
  for (const e of all) if (e.isIntersecting) { e.target.dataset.in = ''; seen.unobserve(e.target); }
}, { rootMargin: '0px 0px -10% 0px' });
export function arrive(from) {
  for (const el of $$('.scribble', from)) scribble(el);
  for (const el of $$('.rise, .falls', from)) seen.observe(el);
}
/** Two strokes under a word, as if underlined by hand, laid out in the box's own pixels so they stay sharp. */
function scribble(svg) {
  new ResizeObserver(([e]) => {
    const { width: w, height: h } = e.contentRect;
    if (!w) return;
    const at = (x, y) => `${(x * w).toFixed(1)} ${(y * h).toFixed(1)}`;
    const [a, b] = $$('path', svg), thick = Math.max(2.5, h * 0.2);
    a.setAttribute('d', `M${at(0.015, 0.46)} C${at(0.2, 0.24)} ${at(0.42, 0.52)} ${at(0.62, 0.33)} S${at(0.88, 0.2)} ${at(0.99, 0.26)}`);
    b.setAttribute('d', `M${at(0.985, 0.34)} C${at(0.8, 0.64)} ${at(0.58, 0.42)} ${at(0.4, 0.62)} S${at(0.14, 0.6)} ${at(0.03, 0.8)}`);
    a.setAttribute('stroke-width', thick);
    b.setAttribute('stroke-width', thick * 0.78);
  }).observe(svg);
}

/** Calls back while an element is near the screen or not. */
export function near(el, tell, margin = '120px') {
  const o = new IntersectionObserver(([e]) => tell(e.isIntersecting), { rootMargin: margin });
  o.observe(el);
  page.signal.addEventListener('abort', () => o.disconnect());
}

// ----- copying, with an answer on the button itself -----
export async function copy(text, button, says = 'Copied') {
  let ok = true;
  try { await navigator.clipboard.writeText(text); } catch {
    const t = Object.assign(document.createElement('textarea'), { value: text });
    document.body.append(t);
    t.select();
    ok = document.execCommand('copy');
    t.remove();
  }
  if (!button) return;
  const word = $('.word', button) ?? button;
  button.style.minWidth = `${button.offsetWidth}px`;
  word.dataset.was ??= word.textContent;
  word.textContent = ok ? says : 'Not copied';
  button.dataset.done = '';
  clearTimeout(button.back);
  button.back = setTimeout(() => { word.textContent = word.dataset.was; delete button.dataset.done; button.style.minWidth = ''; }, 1600);
}

// ----- the caret glides, in every text field -----
const pen = document.createElement('canvas').getContext('2d');
export function caret(field) {
  const signal = page.signal;
  const c = $(':scope > .caret', field.parentElement) ?? document.createElement('span');
  c.className = 'caret';
  field.parentElement.append(c);
  field.style.caretColor = 'transparent';
  const many = field.tagName === 'TEXTAREA';
  const place = () => {
    const s = getComputedStyle(field);
    const show = document.activeElement === field && field.selectionStart === field.selectionEnd;
    c.style.opacity = show ? 1 : 0;
    if (!show) return;
    pen.font = `${s.fontWeight} ${s.fontSize} ${s.fontFamily}`;
    pen.letterSpacing = s.letterSpacing === 'normal' ? '0px' : s.letterSpacing;
    const before = field.value.slice(0, field.selectionStart);
    const row = many ? before.split('\n').length - 1 : 0;
    const x = pen.measureText(many ? before.slice(before.lastIndexOf('\n') + 1) : before).width;
    const high = parseFloat(s.lineHeight) || field.clientHeight;
    const y = many ? parseFloat(s.paddingTop) + row * high - field.scrollTop : (field.clientHeight - high) / 2;
    c.style.height = `${high * 0.82}px`;
    c.style.transform = `translate(${field.offsetLeft + parseFloat(s.paddingLeft) + x - field.scrollLeft}px, ${field.offsetTop + y + high * 0.09}px)`;
    c.style.animation = 'none';
    void c.offsetWidth;
    c.style.animation = '';
  };
  for (const on of ['input', 'focus', 'blur', 'keyup', 'pointerup']) field.addEventListener(on, place, { signal });
  field.addEventListener('scroll', place, { signal, passive: true });
  document.addEventListener('selectionchange', () => { if (document.activeElement === field) place(); }, { signal });
  return place;
}
