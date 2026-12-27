// The community workshop: one skin is live on top, the pictures of all of them are below.

import { stage } from './stage.js';
import { play } from './play.js';
import { Skin } from './skin.js';
import { $, $$, glider, lenis, page, root } from './ui.js';

const kept = new Map();
function fetched(id) {
  if (!kept.has(id)) {
    kept.set(id, fetch(`${root}workshop/${id}/skin.json`).then((r) => { if (!r.ok) throw new Error(r.status); return r.json(); }));
    kept.get(id).catch(() => kept.delete(id));
  }
  return kept.get(id);
}
const get = async (id) => new Skin(await fetched(id));

export async function enter() {
  stage.rest(0.55);
  const { signal } = page;
  const box = $('.play'), still = $('.play-still', box), add = $('.add-skin', box), by = $('.play-by', box), note = $('.play-note', box);
  const grid = $('.gallery'), cards = $$('[data-id]', grid);
  const named = () => cards.find((c) => c.dataset.id === decodeURIComponent(location.hash.slice(1)));
  let now = named() ?? cards[0], live = null, waiting = 0;

  const say = (words = '') => { clearTimeout(waiting); note.textContent = words; };
  const mark = () => { cards.forEach((c) => { c.ariaPressed = String(c === now); }); rest(); };
  const rest = glider(grid, { items: () => cards, chosen: () => now, hover: false });
  /** Everything about the skin that needs no graphics card. */
  const name = () => {
    const { id, name: called, author, about } = now.dataset;
    add.href = `gyre://skin/${id}`;
    by.textContent = `by ${author}`;
    still.src = $('img', now).src;
    if (box.dataset.still === '') { $('.play-name', box).textContent = called; $('.play-about', box).textContent = about; }
    say();
  };
  const pick = async (card, up = true) => {
    if (up && box.getBoundingClientRect().top < 0) lenis.scrollTo(box, { offset: -96, duration: 1.3 });
    if (card === now) return;
    now = card;
    mark();
    history.replaceState(history.state, '', `#${card.dataset.id}`);
    try {
      const skin = await get(card.dataset.id);
      if (now !== card || signal.aborted) return;
      name();
      live?.wear(skin);
    } catch { if (now === card) say('This skin did not load. Are you online?'); }
  };
  mark();
  name();
  for (const c of cards) {
    c.addEventListener('click', () => pick(c));
    c.addEventListener('pointerenter', () => { fetched(c.dataset.id).catch(() => {}); });
  }
  addEventListener('hashchange', () => { const c = named(); if (c) pick(c, false); }, { signal });

  // a browser does not say whether an app took the link, only that this page is no longer in front
  add.addEventListener('click', () => {
    clearTimeout(waiting);
    waiting = setTimeout(() => { if (document.hasFocus() && !signal.aborted) say('Nothing opened? Install Gyre first, or copy the skin and paste it in the app.'); }, 1800);
  });

  try {
    live = await play(box, {
      get: () => get(now.dataset.id),
      changed: (yes) => say(yes ? 'Copy skin takes your changes along. Add to Gyre brings the original.' : ''),
    });
    if (!live) name();
  } catch { say('This skin did not load. Are you online?'); }
}
