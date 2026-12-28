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
  // the site is English, and that part comes first
  const text = (m ? m[2] : raw).split(/\n<!-- \w\w -->\n/)[0].split(/\n(?=## )/).filter((p) => !/^## (Install|Code signing policy)\n/.test(p)).join('\n').trim();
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

export const picture = (p) => (p.startsWith('https://') ? p : `{root}news/${p}`);
/** Width and height of a picture in `news/`, so the page keeps its place while it loads. */
export function sized(p) {
  const file = `${NEWS}/${p}`;
  if (p.startsWith('https://') || !existsSync(file)) return '';
  const b = readFileSync(file), at = b.indexOf('VP8');
  let size = null;
  if (b.toString('latin1', 1, 4) === 'PNG') size = [b.readUInt32BE(16), b.readUInt32BE(20)];
  else if (b.toString('latin1', 0, 3) === 'GIF') size = [b.readUInt16LE(6), b.readUInt16LE(8)];
  else if (at === 12 && b[15] === 0x58) size = [1 + b.readUIntLE(24, 3), 1 + b.readUIntLE(27, 3)];
  else if (at === 12 && b[15] === 0x4c) { const n = b.readUInt32LE(21); size = [1 + (n & 0x3fff), 1 + ((n >> 14) & 0x3fff)]; }
  else if (at === 12) size = [b.readUInt16LE(26) & 0x3fff, b.readUInt16LE(28) & 0x3fff];
  else if (b[0] === 0xff && b[1] === 0xd8) {
    // a JPG names its size in the first "start of frame" part
    for (let i = 2; i < b.length - 9; i += 2 + b.readUInt16BE(i + 2)) if (b[i + 1] >= 0xc0 && b[i + 1] <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(b[i + 1])) { size = [b.readUInt16BE(i + 7), b.readUInt16BE(i + 5)]; break; }
  }
  return size ? ` width="${size[0]}" height="${size[1]}"` : '';
}
const md = new Marked({
  renderer: {
    heading({ tokens }) { return `<h3>${this.parser.parseInline(tokens)}</h3>\n`; },
    image({ href, text }) { return `<img src="${safe(picture(href))}" alt="${safe(text)}"${sized(href)} loading="lazy">`; },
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
${all.map((n, i) => {
    const [label, to] = (n.button ?? '').split('|').map((s) => s.trim());
    return `<article class="new rise" id="${n.release ? `v${n.id}` : n.id}">
<div class="new-when"><time datetime="${n.date}">${day(n.date)}</time>${n.release ? `<a href="${REPO}/releases/tag/v${n.id}">Gyre ${n.id}</a>` : '<span>A message</span>'}</div>
<div class="new-what"><h2>${safe(n.title)}</h2>${n.picture ? `<img class="new-picture" src="${safe(picture(n.picture))}" alt=""${sized(n.picture)}${i ? ' loading="lazy"' : ''}>` : ''}<div class="text">${md.parse(n.text)}</div>${label && /^https:\/\//.test(to ?? '') ? `<p class="keys-row"><a class="push" href="${safe(to)}">${safe(label)}</a></p>` : ''}</div>
</article>`;
  }).join('\n')}
</section>`,
});
