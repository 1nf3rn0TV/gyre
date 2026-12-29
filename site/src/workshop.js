// The community workshop.

import { stage } from './stage.js';
import { leaf } from './leaf.js';
import { Skin } from './skin.js';
import { $, $$, page, root } from './ui.js';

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

  const grid = $('.gallery'), search = $('.shop-search');
  const query = $('input[type=search]', search), hideBundled = $('input[type=checkbox]', search);
  const cards = $$('[data-id]', grid).map((card) => {
    const { name, author, about } = card.dataset;
    return { card, text: `${name} ${author} ${about}`.toLowerCase() };
  });
  const filter = () => {
    const words = query.value.toLowerCase().trim().split(/\s+/);
    let count = 0;
    for (const { card, text } of cards) {
      card.hidden = (hideBundled.checked && card.hasAttribute('data-bundled')) || !words.every((word) => text.includes(word));
      if (!card.hidden) count++;
    }
    $('output', search).textContent = count ? `${count} skin${count === 1 ? '' : 's'}` : 'No matches';
    grid.dispatchEvent(new Event('filter'));
  };
  search.addEventListener('input', filter);
  filter();

  leaf(box, grid, {
    load: async (id) => new Skin(await fetched(id)),
    shown(card) {
      const bundled = card.hasAttribute('data-bundled');
      add.href = `gyre://skin/${card.dataset.id}`;
      add.textContent = bundled ? 'Add a copy' : 'Add to Gyre';
      by.textContent = `by ${card.dataset.author}${bundled ? ' · Included in Gyre' : ''}`;
      say();
    },
    say,
    changed: (yes) => say(yes ? 'Copy skin includes your changes. The app link adds the original.' : ''),
  });
}
