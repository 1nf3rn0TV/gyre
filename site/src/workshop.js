// The community workshop.

import { stage } from './stage.js';
import { leaf } from './leaf.js';
import { Skin } from './skin.js';
import { $, page, root } from './ui.js';

const kept = new Map();
function fetched(id) {
  if (!kept.has(id)) {
    kept.set(id, fetch(`${root}workshop/${id}/skin.json`).then((r) => { if (!r.ok) throw new Error(r.status); return r.json(); }));
    kept.get(id).catch(() => kept.delete(id));
  }
  return kept.get(id);
}

export function enter() {
  stage.rest(0.55);
  const { signal } = page;
  const box = $('.play'), add = $('.add-skin', box), by = $('.play-by', box), note = $('.play-note', box);
  let waiting = 0;
  const say = (words = '') => { clearTimeout(waiting); note.textContent = words; };

  // a browser does not say whether an app took the link, only that this page is no longer in front
  add.addEventListener('click', () => {
    clearTimeout(waiting);
    waiting = setTimeout(() => { if (document.hasFocus() && !signal.aborted) say('Nothing opened? Install Gyre first, or copy the skin and paste it in the app.'); }, 1800);
  });

  leaf(box, $('.gallery'), {
    load: async (id) => new Skin(await fetched(id)),
    shown(card) { add.href = `gyre://skin/${card.dataset.id}`; by.textContent = `by ${card.dataset.author}`; say(); },
    say,
    changed: (yes) => say(yes ? 'Copy skin takes your changes along. Add to Gyre brings the original.' : ''),
  });
}
