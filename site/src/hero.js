// The live demo at the top of the home page: drag a file onto the wheel, like in the app.
// What each wheel offers is the same list as in crates/gyre-app/src/jobs.rs and crates/gyre-engines/src/quick.rs.

import { Spring } from './wheel.js';
import { $, $$, everyFrame, lenis, page, pointer } from './ui.js';
import { stage } from './stage.js';

const show = (e) => (e === 'webp' ? 'WebP' : e === 'webm' ? 'WEBM' : e.toUpperCase());
const CONVERT = {
  image: ['jpg', 'png', 'webp', 'avif', 'pdf', 'gif', 'ico', 'tiff', 'bmp'],
  video: ['mp4', 'webm', 'gif', 'mp3', 'mov', 'mkv', 'wav', 'avi', 'm4a'],
  audio: ['mp3', 'wav', 'flac', 'm4a', 'ogg', 'opus', 'aac', 'aiff'],
};
const TOOLS = {
  image: [['Compress', 'small'], ['Half size', 'half'], ['Rotate', 'rotated'], ['Mirror', 'mirrored'], ['Square', 'square'], ['Strip info', 'clean'], ['Read text', null]],
  video: [['Compress', 'small'], ['Under 10 MB', 'small'], ['Half size', 'half'], ['Rotate', 'rotated'], ['Mute', 'muted'], ['2x faster', '2x'], ['Take frame', 'frame', 'png'], ['Strip info', 'clean']],
  audio: [['Compress', 'small', 'mp3'], ['Even volume', 'even'], ['Cut silence', 'trimmed'], ['Mono', 'mono'], ['2x faster', '2x'], ['Strip info', 'clean']],
};
const ACTIONS = [['Copy path', 'Copied'], ['Copy', 'Copied'], ['Copy to', 'Copied'], ['Move to', 'Moved'], ['Zip', 'Zipped', 'zip'], ['Terminal', 'Opened']];
const KINDS = ['Convert', 'Tools', 'Actions'];

function slices(kind, file) {
  if (kind === 0) return CONVERT[file.kind].filter((e) => e !== file.ext).slice(0, 8).map((e) => ({ label: show(e), says: `to ${show(e)}`, name: `${file.stem}.${e}` }));
  if (kind === 1) return TOOLS[file.kind].map(([label, word, ext]) => ({ label, says: label.toLowerCase().replace(' mb', ' MB'), name: word ? `${file.stem} ${word}.${ext ?? file.ext}` : null, note: word ? null : 'its text' }));
  return ACTIONS.map(([label, done, ext]) => ({ label, says: label.toLowerCase(), done, name: ext ? `${file.stem}.${ext}` : null, note: file.stem }));
}

export function hero() {
  const files = $$('.file').map((el) => {
    const f = { el, kind: el.dataset.kind, full: el.dataset.name, x: new Spring(), y: new Spring(), turn: new Spring(), size: new Spring(1), held: false, hidden: false };
    [f.stem, f.ext] = [f.full.slice(0, f.full.lastIndexOf('.')), f.full.slice(f.full.lastIndexOf('.') + 1)];
    return f;
  });
  const keys = $$('.key[data-kind]');
  let file = files[0], kind = 0, list = [], held = null, idle = 0, orbit = 0, until = 0, result = null;

  const fill = () => {
    list = slices(kind, file);
    stage.labels = list.map((s) => s.label);
    if (!stage.wheel) return; // still loading: the first frame fills it
    if (stage.wheel.count) stage.wheel.switch(list.length); else stage.wheel.count = list.length;
    keys.forEach((k, i) => k.setAttribute('aria-pressed', i === kind));
  };
  const turnTo = (k) => { if (k !== kind && stage.wheel?.phase === 'open') { kind = k; fill(); } };
  const choose = (f) => { if (f !== file) { file = f; fill(); } };

  keys.forEach((k, i) => k.addEventListener('click', () => { turnTo(i); idle = -2; }));
  const signal = page.signal;
  addEventListener('keydown', (e) => {
    const i = ['Shift', 'Control', 'Alt'].indexOf(e.key);
    if (i < 0 || e.repeat || lenis.scroll > innerHeight * 0.7 || /INPUT|TEXTAREA/.test(document.activeElement?.tagName)) return;
    if (held) e.preventDefault(); // Alt alone would move to the browser's menu
    keys[i].dataset.down = '';
    turnTo(i);
  }, { signal });
  addEventListener('keyup', (e) => { const i = ['Shift', 'Control', 'Alt'].indexOf(e.key); if (i >= 0) { delete keys[i].dataset.down; if (held) e.preventDefault(); } }, { signal });
  addEventListener('blur', () => keys.forEach((k) => delete k.dataset.down), { signal });

  const inside = (x, y) => Math.hypot(x - stage.at[0], y - stage.at[1]) < stage.radius * 1.12;
  function run(slice, f) {
    if (!slice || stage.wheel?.phase !== 'open') return false;
    stage.wheel.picked = list.indexOf(slice);
    stage.wheel.begin('working');
    stage.wheel.goal = 0;
    result = { slice, f };
    until = 0;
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
      if (e.type === 'pointerup' && stage.ready && inside(x, y) && stage.wheel.picked >= 0 && run(list[stage.wheel.picked], f)) f.hidden = true;
      if (e.pointerType === 'touch') pointer.x = pointer.y = -1e4;
    };
    f.el.addEventListener('pointerup', drop);
    f.el.addEventListener('pointercancel', drop);
    f.el.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); choose(f); if (run(list[2], f)) f.hidden = true; } });
  }
  $('.wheel-slot').addEventListener('click', (e) => { if (stage.ready && inside(e.clientX, e.clientY) && stage.wheel.picked >= 0 && run(list[stage.wheel.picked], file)) file.hidden = true; });

  const rename = (f, name) => {
    f.el.toggleAttribute('data-fresh', !!name);
    $('.file-name', f.el).textContent = name ?? f.full;
  };

  stage.step = (dt, now) => {
    const w = stage.wheel;
    if (!w.count) fill();
    const near = pointer.x > -1e3 && Math.hypot(pointer.x - stage.at[0], pointer.y - stage.at[1]) < stage.radius * 1.5 && (held || pointer.fine);
    idle = near || held ? 0 : idle + dt;
    let x, y;
    if (idle > 1.1 && w.phase === 'open') {
      // nobody is pointing at it: it shows itself
      orbit += dt * 0.95;
      const r = 0.72 * Math.min(1, (idle - 1.1) / 0.5);
      [x, y] = [Math.sin(orbit) * r, Math.cos(orbit) * r];
    } else {
      [x, y] = near ? [(pointer.x - stage.at[0]) / stage.radius, (stage.at[1] - pointer.y) / stage.radius] : [0, 0];
    }
    if (w.phase === 'working') {
      w.goal = Math.min(1, w.since / 0.75);
      if (w.since > 0.95) w.begin('done');
    } else if (w.phase === 'done' && w.since > 1.35) {
      const { f, slice } = result;
      if (slice.name) { rename(f, slice.name); until = now + 4200; f.until = until; }
      f.hidden = false;
      f.x = new Spring(); f.y = new Spring(); f.size = new Spring(0.2);
      w.begin('open');
      result = null;
    }
    w.step(dt, x, y);
    const picked = list[w.picked];
    stage.centre = w.phase === 'done' ? [result?.slice.done ?? (result?.slice.name ? 'Done' : 'Copied'), result?.slice.name ?? result?.slice.note ?? '']
      : [file.stem, w.phase === 'working' ? `${Math.round(Math.min(1, w.progress.x) * 100)}%` : picked?.says ?? KINDS[kind]];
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
