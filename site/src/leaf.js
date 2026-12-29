// A page with many skins: one is live on top, with a key on either side, and the pictures of all of them are below.

import { play } from './play.js';
import { $, $$, glider, lenis, page } from './ui.js';

/**
 * `load` fetches a skin by its name. `shown` hears which picture is chosen now, and whether the live wheel is there.
 * `say` puts a line on the page. The rest goes to `play`.
 */
export async function leaf(box, grid, { load, shown = () => {}, say = () => {}, ...rest }) {
  const { signal } = page;
  const cards = $$('[data-id]', grid), still = $('.play-still', box);
  const named = () => cards.find((c) => c.dataset.id === decodeURIComponent(location.hash.slice(1)));
  let now = named() ?? cards[0], live = null;

  const glide = glider(grid, { items: () => cards, chosen: () => now, hover: false });
  const mark = () => { cards.forEach((c) => { c.ariaPressed = String(c === now); }); glide(); };
  const tell = () => {
    // without a graphics card the picture stands in for the wheel
    if (box.dataset.still === '') {
      still.hidden = false;
      $('.play-name', box).textContent = now.dataset.name;
      $('.play-about', box).textContent = now.dataset.about;
    }
    if (!still.hidden) still.src = $('img', now).src;
    shown(now);
  };
  const ahead = (card) => { load(card.dataset.id).catch(() => {}); };
  grid.addEventListener('filter', glide);
  const beside = (by) => {
    const visible = cards.filter((card) => !card.hidden);
    if (!visible.length) return now;
    const i = visible.indexOf(now);
    if (i < 0) return by > 0 ? visible[0] : visible.at(-1);
    return visible[(i + by + visible.length) % visible.length];
  };
  const pick = async (card, up = true) => {
    if (up && box.getBoundingClientRect().top < 0) lenis.scrollTo(box, { offset: -96, duration: 1.3 });
    if (card === now) return;
    now = card;
    mark();
    history.replaceState(history.state, '', `#${card.dataset.id}`);
    try {
      const skin = await load(card.dataset.id);
      if (now !== card || signal.aborted) return;
      tell();
      live?.wear(skin);
    } catch { if (now === card) say('This skin did not load. Are you online?'); }
  };
  const step = (by) => { pick(beside(by), false); ahead(beside(by)); };

  mark();
  tell();
  for (const c of cards) {
    c.addEventListener('click', () => pick(c));
    c.addEventListener('pointerenter', () => ahead(c));
  }
  for (const b of $$('.step', box)) {
    b.addEventListener('click', () => step(Number(b.dataset.by)));
    b.addEventListener('pointerenter', () => ahead(beside(Number(b.dataset.by))));
  }
  addEventListener('keydown', (e) => {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!by || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || e.target.closest?.('input, textarea, [role=tablist]')) return;
    const b = box.getBoundingClientRect();
    if (b.bottom > 80 && b.top < innerHeight) { e.preventDefault(); step(by); }
  }, { signal });
  addEventListener('hashchange', () => { const c = named(); if (c) pick(c, false); }, { signal });

  try {
    live = await play(box, { get: () => load(now.dataset.id), ...rest });
    if (!live) tell();
  } catch { say('This skin did not load. Are you online?'); }
}
