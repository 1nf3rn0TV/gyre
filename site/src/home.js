import { stage } from './stage.js';
import { hero } from './hero.js';
import { $, $$, copy, caret, everyFrame, glider, near, page, pointer, root } from './ui.js';
import { Spring, Wheel } from './wheel.js';
import { draw } from './gl.js';

let prompt = null;
const guide = () => (prompt ??= fetch(`${root}data/prompt.txt`).then((r) => r.text()));

export function enter() {
  const slot = $('.wheel-slot'), { signal } = page;
  stage.onReady = () => { slot.dataset.on = ''; };
  hero();
  const setup = $('.agent-copy');
  setup.addEventListener('click', () => copy(
    'Connect Gyre as a local MCP server for this AI app only. Find my installed gyre.exe (usually in %LOCALAPPDATA%\\Programs\\Gyre). Run it with "mcp list" and use "mcp add" followed by this app’s ID. Keep other settings unchanged. For manual setup see https://gyre.rip/docs/agents/. Tell me how to reload and test what_can_gyre_do for PNG without changing my files.',
    setup), { signal });
  stage.hold(slot, 0.56);

  // what each key opens
  const tabs = $('.what-keys'), keys = $$('.what-key'), sides = $$('.what-side');
  const rest = glider(tabs, { items: () => keys, chosen: () => $('[aria-selected=true]', tabs) });
  const open = (i) => {
    keys.forEach((k, n) => { k.ariaSelected = String(n === i); k.tabIndex = n === i ? 0 : -1; });
    sides.forEach((s, n) => { s.toggleAttribute('data-show', n === i); s.inert = n !== i; });
    rest();
  };
  keys.forEach((k, i) => {
    k.addEventListener('click', () => open(i));
    k.addEventListener('keydown', (e) => { const by = { ArrowDown: 1, ArrowRight: 1, ArrowUp: 2, ArrowLeft: 2 }[e.key]; if (by) { e.preventDefault(); const n = (i + by) % 3; open(n); keys[n].focus(); } });
  });
  let seen = false;
  near($('.what'), (is) => { seen = is; }, '-30%');
  addEventListener('keydown', (e) => {
    const i = ['Shift', 'Control', 'Alt'].indexOf(e.key);
    if (i < 0 || !seen || e.repeat || /INPUT|TEXTAREA/.test(document.activeElement?.tagName)) return;
    if (i === 2) e.preventDefault(); // Alt alone would move to the browser's menu
    keys[i].dataset.down = '';
    open(i);
  }, { signal });
  addEventListener('keyup', () => keys.forEach((k) => delete k.dataset.down), { signal });
  addEventListener('blur', () => keys.forEach((k) => delete k.dataset.down), { signal });

  slab($('.slab'));
  compare($('.compare-box'));
  card($('.job'));

  // the skins load when they come near
  const box = $('.play');
  let asked = false;
  near(box, async (is) => { if (is && !asked) { asked = true; const { play } = await import('./play.js'); if (box.isConnected) play(box); } }, '900px');

  // describe a skin, copy the whole prompt
  const idea = $('#idea'), send = $('.idea-copy');
  caret(idea);
  idea.addEventListener('focus', guide);
  send.addEventListener('pointerenter', guide);
  send.addEventListener('click', async () => copy(`${(await guide()).trimEnd()}\n\n${idea.value.trim() || idea.placeholder}\n`, send, 'Copied'));
  idea.addEventListener('keydown', (e) => { if (e.key === 'Enter') send.click(); });
}

/** Before and after, one on top of the other. The line sways by itself until someone takes it. */
function compare(box) {
  const tabs = $('.compare-tabs'), keys = $$('button', tabs), pairs = $$('.compare-pair', box), says = $$('.compare-says p');
  const line = new Spring(0.5), pen = $('canvas', box).getContext('2d'), film = $('video', box);
  let to = 0.5, now = 0, taken = false, looking = false, t = 0;
  const rest = glider(tabs, { items: () => keys, chosen: () => keys[now], hover: false });
  const roll = () => { if (looking && film.closest('[data-show]')) { film.src ||= film.dataset.src; film.play().catch(() => {}); } else film.pause(); };
  const open = (i) => {
    now = i;
    keys.forEach((k, n) => { k.ariaSelected = String(n === i); k.tabIndex = n === i ? 0 : -1; });
    for (const list of [pairs, says]) list.forEach((e, n) => { e.toggleAttribute('data-show', n === i); });
    taken = false;
    t = 0;
    rest();
    roll();
  };
  keys.forEach((k, i) => {
    k.addEventListener('click', () => open(i));
    k.addEventListener('keydown', (e) => { const by = { ArrowRight: 1, ArrowLeft: 2 }[e.key]; if (by) { open((i + by) % 3); keys[now].focus(); } });
  });
  open(0);
  near(box, (is) => { looking = is; roll(); }, '60px');

  const take = (x) => { taken = true; to = Math.min(Math.max(x, 0.02), 0.98); box.ariaValueNow = String(Math.round(to * 100)); };
  const follow = (e) => { const b = box.getBoundingClientRect(); take((e.clientX - b.left) / b.width); };
  box.addEventListener('pointerdown', (e) => { box.setPointerCapture(e.pointerId); follow(e); });
  box.addEventListener('pointermove', (e) => { if (e.pointerType === 'mouse' || box.hasPointerCapture(e.pointerId)) follow(e); });
  box.addEventListener('keydown', (e) => { const by = { ArrowLeft: -0.05, ArrowDown: -0.05, ArrowRight: 0.05, ArrowUp: 0.05 }[e.key]; if (by) { e.preventDefault(); take(to + by); } });

  everyFrame((dt) => {
    if (!looking) return;
    t += dt;
    if (!taken) to = 0.5 - Math.sin(t * 0.8) * 0.26;
    const x = line.run(to, 190, 26, dt);
    box.style.setProperty('--x', x.toFixed(4));
    if (film.closest('[data-show]') && film.readyState > 1) {
      // the film holds both versions, one above the other, so they always show the same moment
      const w = Math.min(Math.max(x, 0), 1) * 900;
      if (w > 0) pen.drawImage(film, 0, 0, w, 600, 0, 0, w, 600);
      if (w < 900) pen.drawImage(film, w, 600, 900 - w, 600, w, 0, 900 - w, 600);
    }
  });
}

/** The card for long jobs, drawn like in the app: the wheel, small, with its progress ring. */
function card(el) {
  const canvas = $('canvas', el), ctx = canvas.getContext('2d'), says = $('em', el);
  const wheel = new Wheel(8), half = canvas.width / 2;
  let looking = false, t = 0;
  near(el, (is) => { looking = is; });
  everyFrame((dt) => {
    if (!looking || !stage.ready) return;
    t = (t + dt) % 9;
    const done = t > 6.4, part = Math.min(1, t / 6.4);
    wheel.twist = stage.skin.twist;
    if (t < 0.1 && wheel.progress.x > 0.5) wheel.progress = new Spring();
    wheel.goal = part;
    wheel.begin(done ? 'done' : 'working');
    wheel.picked = done ? -1 : Math.floor(t / 0.7) % 8;
    wheel.step(dt, Math.sin(t * 1.5) * 0.75, Math.cos(t * 1.5) * 0.75);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    draw(ctx, { skin: stage.skin, wheel, at: [half, half], radius: half * 0.74, time: t + 9, sharp: 3 });
    const text = done ? 'Done, 24.6 MB' : `to MP4, ${Math.round(part * 100)}%`;
    if (says.textContent !== text) says.textContent = text;
  });
}

/** A recording that leans toward the pointer. It only plays while it can be seen. */
export function slab(el) {
  const film = $('video', el), lean = [new Spring(9), new Spring(-10)];
  let looking = false;
  // its picture and the film itself are only fetched when someone gets close
  near(el, (is) => { if (is && !film.poster) film.poster = film.dataset.poster; }, '700px');
  near(el, (is) => { looking = is; if (is) film.play().catch(() => {}); else film.pause(); }, '80px');
  everyFrame((dt, now) => {
    if (!looking) return;
    const b = el.getBoundingClientRect(), t = now / 1000;
    const mid = (b.top + b.height / 2) / innerHeight - 0.5;
    const px = pointer.fine && pointer.x > -1e3 ? pointer.x / innerWidth - 0.5 : 0;
    const x = lean[0].run(4 + mid * 16 + Math.sin(t * 0.5) * 0.8, 60, 15, dt), y = lean[1].run(px * 11 + Math.sin(t * 0.37) * 1.4, 60, 15, dt);
    el.firstElementChild.style.transform = `rotateX(${x.toFixed(3)}deg) rotateY(${y.toFixed(3)}deg)`;
  });
}
