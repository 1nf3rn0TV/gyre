import { stage } from './stage.js';
import { $, $$, caret, everyFrame, glider, lenis, page, root } from './ui.js';

let index = null;

export function enter() {
  stage.rest(0.72);
  const { signal } = page;

  const side = $('.side');
  if (side) glider($('.side-list', side), { items: () => $$('a', side), chosen: () => $('[aria-current]', side) });

  // the page's own contents follow along while reading
  const toc = $('.toc-list');
  if (toc) {
    const links = $$('a', toc), heads = links.map((a) => document.getElementById(decodeURIComponent(a.hash.slice(1))));
    let now = links[0];
    const rest = glider(toc, { items: () => links, chosen: () => now });
    let was = -1;
    everyFrame(() => {
      const y = lenis.scroll;
      if (y === was) return;
      was = y;
      const end = y + innerHeight >= document.documentElement.scrollHeight - 4;
      let i = heads.findLastIndex((h) => h.getBoundingClientRect().top < 160);
      if (end) i = links.length - 1;
      const next = links[Math.max(i, 0)];
      if (next !== now) { now.removeAttribute('data-now'); now = next; now.dataset.now = ''; rest(); }
    });
    now.dataset.now = '';
  }

  // search
  const field = $('#search'), list = $('.found');
  if (field) {
    caret(field);
    let at = 0;
    const ready = () => (index ??= fetch(`${root}data/search.json`).then((r) => r.json()));
    field.addEventListener('focus', ready, { signal });
    const close = () => { list.removeAttribute('data-open'); field.setAttribute('aria-expanded', 'false'); };
    const safe = (s) => s.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
    const mark = (s, words) => s.split(new RegExp(`(${words.map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})`, 'gi')).map((part, i) => (i % 2 ? `<mark>${safe(part)}</mark>` : safe(part))).join('');
    const find = async () => {
      const words = field.value.toLowerCase().split(/\s+/).filter(Boolean);
      if (!words.length) return close();
      const hits = (await ready()).map((d) => {
        let score = 0;
        for (const w of words) {
          const inHead = d.head.toLowerCase().includes(w), inPage = d.page.toLowerCase().includes(w), i = d.text.toLowerCase().indexOf(w);
          if (!inHead && !inPage && i < 0) return null;
          score += (inHead ? 10 : 0) + (inPage ? 5 : 0) + (i >= 0 ? 2 : 0) + (d.head.toLowerCase().startsWith(w) ? 4 : 0);
        }
        const i = Math.max(0, d.text.toLowerCase().indexOf(words[0]) - 36);
        return { ...d, score, bit: (i ? '...' : '') + d.text.slice(i, i + 110) };
      }).filter(Boolean).sort((a, b) => b.score - a.score).slice(0, 7);
      at = 0;
      list.innerHTML = hits.length
        ? hits.map((h, i) => `<a href="${root}${h.url}" role="option" id="hit-${i}" aria-selected="${!i}"><strong>${mark(h.head, words)}</strong><em>${safe(h.page)}</em><span>${mark(h.bit, words)}</span></a>`).join('')
        : `<p>Nothing found for "${safe(field.value)}".</p>`;
      list.dataset.open = '';
      field.setAttribute('aria-expanded', 'true');
    };
    field.addEventListener('input', find, { signal });
    close();
    field.value = '';
    const move = (by) => {
      const a = $$('a', list);
      if (!a.length) return;
      at = (at + by + a.length) % a.length;
      a.forEach((x, i) => x.setAttribute('aria-selected', i === at));
      a[at].scrollIntoView({ block: 'nearest' });
    };
    field.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowDown') { e.preventDefault(); move(1); } else if (e.key === 'ArrowUp') { e.preventDefault(); move(-1); } else if (e.key === 'Enter') $$('a', list)[at]?.click(); else if (e.key === 'Escape') { close(); field.blur(); }
    }, { signal });
    document.addEventListener('pointerdown', (e) => { if (!e.target.closest('.search')) close(); }, { signal });
    addEventListener('keydown', (e) => { if (e.key === '/' && !/INPUT|TEXTAREA/.test(document.activeElement?.tagName)) { e.preventDefault(); field.focus(); } }, { signal });
  }

  // on small screens the list of pages folds away
  $('.side-key')?.addEventListener('click', (e) => { const open = side.toggleAttribute('data-open'); e.currentTarget.setAttribute('aria-expanded', open); }, { signal });
}
