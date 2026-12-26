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
