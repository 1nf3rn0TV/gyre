// The live demo at the top of the home page: drag a file onto the wheel, like in the app.
// The wheels are the app's own: wheels.json is written by crates/gyre-tools/tests/website.rs, and names.json holds
// what the app called each result when every slice was tried on these three files.

import { Spring, TAU } from './wheel.js';
import { $, $$, everyFrame, lenis, page, pointer } from './ui.js';
import { ringed } from './gl.js';
import { stage } from './stage.js';
import WHEELS from './wheels.json';
import NAMES from './names.json';

const KINDS = ['Convert', 'Tools', 'Actions'];
const REACH = 1.62; // how far the outer ring goes, in wheel units
// what the app does itself, without making a file
const OWN = {
  copy: ['Copied', 'the file'], 'copy-path': ['Copied', 'its path'], 'copy-name': ['Copied', 'its name'], 'copy-picture': ['Copied', 'the picture'], 'copy-hash': ['Copied', 'its SHA-256'],
  'copy-to': ['Copied', 'to a folder'], 'move-to': ['Moved', 'to a folder'], reveal: ['Opened', 'its folder'], terminal: ['Opened', 'a terminal'], 'open-with': ['Opened', 'in another app'],
  share: ['Share', 'from Windows'], shelf: ['On the shelf', 'until you need it'], float: ['Floating', 'on top of it all'], phone: ['Phone', 'scan the code'], facts: ['Info', 'everything about it'],
  edit: ['Editor', 'opens in the app'], formats: ['Formats', 'the app lists all'], read: ['Copied', 'the text in it'],
};

function slices(kind, file) {
  const one = ([label, says, recipe, subs = []]) => {
    const end = NAMES[file.full][recipe], name = end && file.stem + end;
    return { label, says, name, note: name ? null : OWN[recipe.split(' ')[0]] ?? ['Asks first', 'in the app'], subs: subs.map(one) };
  };
  return WHEELS[file.full][kind].map(one);
}

export function hero() {
  const files = $$('.file').map((el) => {
    const f = { el, full: el.dataset.name, x: new Spring(), y: new Spring(), turn: new Spring(), size: new Spring(1), held: false, hidden: false };
    f.stem = f.full.slice(0, f.full.lastIndexOf('.'));
    return f;
  });
  const keys = $$('.key[data-kind]');
  let file = files[0], kind = 0, list = [], held = null, idle = 0, result = null, roomy = '', since = 0;

  const fill = () => {
    list = slices(kind, file);
    stage.labels = list.map((s) => s.label);
    if (!stage.wheel) return; // still loading: the first frame fills it
    if (stage.wheel.count) stage.wheel.switch(list.length); else stage.wheel.count = list.length;
    roomy = '';
    tour = null;
    keys.forEach((k, i) => k.setAttribute('aria-pressed', i === kind));
  };
  const turnTo = (k) => { if (k !== kind && stage.wheel?.phase === 'open') { kind = k; fill(); } };
  const choose = (f) => { if (f !== file) { file = f; fill(); } };
  const picked = () => { const w = stage.wheel, s = list[w.picked]; return (w.fan.of === w.picked && s?.subs[w.fan.picked]) || s; };

  /** A slice gets its ring where the page has room for it. */
  function offer() {
    const w = stage.wheel, now = [innerWidth, innerHeight, stage.radius | 0].join();
    if (now === roomy || !ringed(stage.skin)) return;
    roomy = now;
    const [x, y, r] = [stage.at[0], stage.at[1] + lenis.scroll, stage.radius * REACH];
    w.subs = list.map((s, i) => {
      const mid = (i / list.length) * TAU - w.twist * 0.42, half = (s.subs.length * TAU) / Math.max(s.subs.length, 8) / 4;
      for (let a = -half; a <= half; a += 0.1) { const px = x + Math.sin(mid + a) * r, py = y - Math.cos(mid + a) * r; if (px < 4 || px > innerWidth - 4 || py < 62) return 0; }
      return s.subs.length;
    });
  }

  keys.forEach((k, i) => k.addEventListener('click', () => { turnTo(i); idle = -2; }));
  const signal = page.signal;
  addEventListener('keydown', (e) => {
    const i = ['Shift', 'Control', 'Alt'].indexOf(e.key);
    if (i < 0 || e.repeat || lenis.scroll > innerHeight * 0.7 || /INPUT|TEXTAREA/.test(document.activeElement?.tagName)) return;
    if (held) e.preventDefault(); // Alt alone would move to the browser's menu
    keys[i].dataset.down = '';
    turnTo(i);
    idle = Math.min(idle, -2);
  }, { signal });
  addEventListener('keyup', (e) => { const i = ['Shift', 'Control', 'Alt'].indexOf(e.key); if (i >= 0) { delete keys[i].dataset.down; if (held) e.preventDefault(); } }, { signal });
  addEventListener('blur', () => keys.forEach((k) => delete k.dataset.down), { signal });

  const far = (x, y) => Math.hypot(x - stage.at[0], y - stage.at[1]) / stage.radius;
  const inside = (x, y) => far(x, y) < (stage.wheel.fan.picked >= 0 ? 1.75 : 1.12);
  function run(slice, f) {
    if (!slice || stage.wheel?.phase !== 'open') return false;
    stage.wheel.begin('working');
    stage.wheel.goal = 0;
    result = { slice, f };
    return true;
  }

  for (const f of files) {
    f.el.addEventListener('pointerdown', (e) => {
      if (e.button || held || f.hidden) return;
      e.preventDefault();
      f.el.setPointerCapture(e.pointerId);
      const b = f.el.getBoundingClientRect();
      held = { f, from: [e.clientX - f.x.x, e.clientY - f.y.x], at: [e.clientX, e.clientY], grip: [e.clientX - b.left - b.width / 2, e.clientY - b.top - b.height / 2] };
      f.held = true;
      f.el.dataset.held = '';
      choose(f);
      Object.assign(pointer, { x: e.clientX, y: e.clientY });
    });
    f.el.addEventListener('pointermove', (e) => { if (held?.f === f) { held.at = [e.clientX, e.clientY]; Object.assign(pointer, { x: e.clientX, y: e.clientY }); } });
    const drop = (e) => {
      if (held?.f !== f) return;
      const [x, y] = held.at;
      held = null;
      f.held = false;
      delete f.el.dataset.held;
      if (e.type === 'pointerup' && stage.ready && inside(x, y) && stage.wheel.picked >= 0 && run(picked(), f)) f.hidden = true;
      if (e.pointerType === 'touch') pointer.x = pointer.y = -1e4;
    };
    f.el.addEventListener('pointerup', drop);
    f.el.addEventListener('pointercancel', drop);
    f.el.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter' && e.key !== ' ') return;
      e.preventDefault();
      choose(f);
      if (kind) turnTo(0);
      stage.wheel.picked = 1;
      if (run(list[1], f)) f.hidden = true;
    });
  }
  // the ring reaches past the wheel's own box, so a click counts anywhere in this part of the page
  $('.hero').addEventListener('click', (e) => {
    if (e.target.closest('a, button, .file')) return;
    if (stage.ready && inside(e.clientX, e.clientY) && stage.wheel.picked >= 0 && run(picked(), file)) file.hidden = true;
  });

  const rename = (f, name) => {
    f.el.toggleAttribute('data-fresh', !!name);
    $('.file-name', f.el).textContent = name ?? f.full;
  };

  // ----- nobody is pointing at it: it shows itself. Around the wheel, out to one ring, then the next wheel. -----
  const SHOW = [['WebP', 'Resize'], ['Rotate', 'Speed', 'Effects'], ['Copy', 'Zip']];
  let tour = null, orbit = 0;
  const angle = (i) => (i / list.length) * TAU;
  function wander(dt) {
    const w = stage.wheel;
    if (!tour) {
      const wants = list.findIndex((s, i) => w.subs[i] > 2 && SHOW[kind].includes(s.label));
      const goal = wants >= 0 ? wants : list.findIndex((s, i) => w.subs[i] > 2);
      // the long way round, so several slices light up first
      const from = orbit % TAU;
      let to = angle(Math.max(goal, 0));
      while (to < from + 2.4) to += TAU;
      tour = { t: 0, goal, from, to, time: (to - from) / 1.5, n: goal < 0 ? 0 : w.subs[goal] };
    }
    tour.t += dt;
    const { t, goal, from, to, time, n } = tour, soft = (x) => { x = Math.min(Math.max(x, 0), 1); return x * x * (3 - 2 * x); };
    const slow = (x) => Math.sin(Math.min(Math.max(x, 0), 1) * Math.PI - Math.PI / 2) / 2 + 0.5;
    orbit = from + (to - from) * slow(t / time);
    // passing by is too quick to open a ring
    if (t < time) w.fan.rest = 0;
    const into = Math.min(1, idle - 1.1);
    let a = orbit, r = 0.72 * Math.min(1, into / 0.4);
    const sweep = 0.55 + n * 0.42;
    if (n && t > time + 0.5) {
      const s = t - time - 0.5, half = ((n - 1) / 2) * (TAU / Math.max(n, 8) / 2);
      const out = soft(s / 0.45) * (1 - soft((s - sweep) / 0.45));
      r += (1.4 - 0.72) * out;
      a += (2 * half * soft((s - 0.35) / (sweep - 0.45)) - half - w.twist * 0.42) * out;
    }
    if (t > time + (n ? 0.5 + sweep + 0.7 : 1.2)) { kind = (kind + 1) % 3; const at = orbit % TAU; fill(); orbit = at; }
    return [Math.sin(a) * r, Math.cos(a) * r];
  }

  stage.step = (dt, now) => {
    const w = stage.wheel;
    if (!w.count) fill();
    // the ring is prepared a little later, once everything else is there
    if ((since += dt) > 1.2) offer();
    const near = pointer.x > -1e3 && far(pointer.x, pointer.y) < 1.8 && (held || pointer.fine);
    idle = near || held ? 0 : idle + dt;
    if (near) tour = null;
    let x, y;
    if (idle > 1.1 && w.phase === 'open') [x, y] = wander(dt);
    else [x, y] = near ? [(pointer.x - stage.at[0]) / stage.radius, (stage.at[1] - pointer.y) / stage.radius] : [0, 0];
    if (w.phase === 'working') {
      w.goal = Math.min(1, w.since / 0.75);
      if (w.since > 0.95) w.begin('done');
    } else if (w.phase === 'done' && w.since > 1.35) {
      const { f, slice } = result;
      if (slice.name) { rename(f, slice.name); f.until = now + 4200; }
      f.hidden = false;
      f.x = new Spring(); f.y = new Spring(); f.size = new Spring(0.2);
      w.begin('open');
      result = null;
    }
    w.step(dt, x, y);
    if (w.fan.of >= 0) stage.ring = list[w.fan.of]?.subs.map((s) => s.label) ?? [];
    const says = picked()?.says;
    stage.centre = w.phase === 'done' ? (result?.slice.name ? ['Done', result.slice.name] : result?.slice.note ?? ['Done', ''])
      : [file.stem, w.phase === 'working' ? `${Math.round(Math.min(1, w.progress.x) * 100)}%` : says ?? KINDS[kind]];
  };

  everyFrame((dt, now) => {
    for (const f of files) {
      if (f.until && now > f.until) { f.until = 0; rename(f, null); f.size.v = 3; }
      const mine = held?.f === f;
      const tx = mine ? held.at[0] - held.from[0] : f.hidden ? f.x.x : 0, ty = mine ? held.at[1] - held.from[1] : f.hidden ? f.y.x : 0;
      f.x.run(tx, mine ? 900 : 190, mine ? 52 : 20, dt);
      f.y.run(ty, mine ? 900 : 190, mine ? 52 : 20, dt);
      f.turn.run(mine ? Math.max(-16, Math.min(16, f.x.v * 0.012)) : 0, 170, 12, dt);
      f.size.run(f.hidden ? 0 : mine ? 0.86 : 1, 260, f.hidden ? 34 : 19, dt);
      const s = Math.max(f.size.x, 0);
      f.el.style.transform = `translate3d(${f.x.x.toFixed(2)}px, ${f.y.x.toFixed(2)}px, 0) rotate(${f.turn.x.toFixed(2)}deg) scale(${s.toFixed(3)})`;
      f.el.style.opacity = Math.min(1, s * 1.6).toFixed(3);
    }
  });
}
