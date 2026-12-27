// What's new: the notes of every version and the messages from the maker, as a page and as the list the app reads.

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { Marked } from 'marked';
import { REPO, icon, safe } from './pages.mjs';

const RELEASES = '../.github/releases', NEWS = '../news';
const read = (f) => readFileSync(f, 'utf8').replaceAll('\r\n', '\n');

/** The lines on top of a note, and its text. The app reads them the same way in notes.rs. */
function open(raw) {
  const m = /^---\n([\s\S]*?)\n---\n?([\s\S]*)$/.exec(raw);
  const head = Object.fromEntries((m?.[1] ?? '').split('\n').filter((l) => l.includes(':')).map((l) => [l.slice(0, l.indexOf(':')).trim(), l.slice(l.indexOf(':') + 1).trim()]));
  // what only matters on the download page
  const text = (m ? m[2] : raw).split(/\n(?=## )/).filter((p) => !/^## (Install|Code signing policy)\n/.test(p)).join('\n').trim();
  return { ...head, text };
}
const tagged = (v) => { try { return execFileSync('git', ['log', '-1', '--format=%cs', `v${v}`], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { return ''; } };

export function notes() {
  const today = new Date().toISOString().slice(0, 10);
  const versions = readdirSync(RELEASES).filter((f) => /^v\d+\.\d+\.\d+\.md$/.test(f)).map((f) => {
    const id = f.slice(1, -3), raw = read(`${RELEASES}/${f}`), n = open(raw);
    return { id, release: true, raw, date: n.date || tagged(id) || today, title: n.title || `Gyre ${id}`, ...n };
  });
  const messages = (existsSync(NEWS) ? readdirSync(NEWS) : []).filter((f) => f.endsWith('.md')).map((f) => {
    const id = f.slice(0, -3), raw = read(`${NEWS}/${f}`), n = open(raw);
    if (!/^\d{4}-\d\d-\d\d-[a-z0-9-]+$/.test(id)) throw new Error(`news/${f} needs a name such as 2027-01-31-hello.md`);
    return { id, release: false, raw, date: n.date || id.slice(0, 10), title: n.title || 'A message from Gyre', ...n };
  });
  const parts = (v) => v.split('.').map(Number);
  const later = (a, b) => b.date.localeCompare(a.date) || (a.release && b.release ? parts(b.id).reduce((s, n, i) => s || n - parts(a.id)[i], 0) : 0);
  return [...versions, ...messages].sort(later);
}

/** What the app asks for at `news.json`. Versions come with the update itself. */
export const messages = (all) => all.filter((n) => !n.release).map((n) => ({ id: n.id, date: n.date, text: n.raw }));

const picture = (p) => (p.startsWith('https://') ? p : `{root}news/${p}`);
const md = new Marked({
  renderer: {
    heading({ tokens }) { return `<h3>${this.parser.parseInline(tokens)}</h3>\n`; },
    image({ href, text }) { return `<img src="${safe(picture(href))}" alt="${safe(text)}" loading="lazy">`; },
    link({ href, tokens }) { return `<a href="${safe(href)}">${this.parser.parseInline(tokens)}</a>`; },
  },
});
const day = (d) => new Date(`${d}T12:00:00Z`).toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });

export const newsPage = (all, falls) => ({
  kind: 'plain', menu: 'news',
  title: 'What\'s new | Gyre',
  about: 'What changed in every version of Gyre, and messages from its maker.',
  body: `
<section class="page-head wrap"><h1 class="falls">${falls('What\'s new')}</h1><p class="lead rise" style="--d:.35s">Gyre updates itself and shows you the same words.</p></section>
<section class="news wrap">
${all.map((n) => {
    const [label, to] = (n.button ?? '').split('|').map((s) => s.trim());
    return `<article class="new rise" id="${n.release ? `v${n.id}` : n.id}">
<div class="new-when"><time datetime="${n.date}">${day(n.date)}</time>${n.release ? `<a href="${REPO}/releases/tag/v${n.id}">Gyre ${n.id}</a>` : '<span>A message</span>'}</div>
<div class="new-what"><h2>${safe(n.title)}</h2>${n.picture ? `<img class="new-picture" src="${safe(picture(n.picture))}" alt="" loading="lazy">` : ''}<div class="text">${md.parse(n.text)}</div>${label && /^https:\/\//.test(to ?? '') ? `<p class="keys-row"><a class="push" href="${safe(to)}">${safe(label)}</a></p>` : ''}</div>
</article>`;
  }).join('\n')}
</section>`,
});
