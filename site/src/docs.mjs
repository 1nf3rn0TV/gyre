// Turns docs/*.md into pages with a menu, contents, previous and next, and a search index.

import { readFileSync, readdirSync } from 'node:fs';
import { Marked } from 'marked';
import { picture, sized } from './news.mjs';
import { createHighlighter } from 'shiki';
import { icon, safe } from './pages.mjs';
import { paint } from './code.js';

const GROUPS = [
  ['Start', ['start', 'wheel', 'edit', 'keyboard', 'slices', 'recipes', 'steps', 'formats', 'problems']],
  ['On your PC', ['modules', 'downloads', 'devices', 'agents', 'watched-folders', 'windows', 'settings', 'languages', 'companies', 'uninstall']],
  ['Skins', ['change-a-skin', 'ai', 'skins', 'share']],
  ['Project', ['build', 'signing', 'privacy', 'credits']],
];
const FOLDER = '../docs/';
const place = (id) => (id === 'start' ? 'docs/' : `docs/${id === 'skins' ? 'make-a-skin' : id}/`);

const theme = {
  name: 'gyre', type: 'dark', fg: '#e3e4ea', bg: '#00000000',
  settings: [
    { settings: { foreground: '#e3e4ea' } },
    { scope: ['comment'], settings: { foreground: '#8b8e99' } },
    { scope: ['string', 'punctuation.definition.string'], settings: { foreground: '#ffb3a7' } },
    { scope: ['keyword', 'storage', 'support.function', 'entity.name.function'], settings: { foreground: '#ff6670' } },
    { scope: ['constant', 'variable.parameter'], settings: { foreground: '#ffd2ae' } },
    { scope: ['variable'], settings: { foreground: '#ffffff' } },
  ],
};
const slug = (s) => s.toLowerCase().replace(/<[^>]+>/g, '').replace(/&[a-z#0-9]+;/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
const plain = (html) => html.replace(/<\/?(?:code|em|strong|a|b|span)\b[^>]*>/g, '').replace(/<[^>]+>/g, ' ').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, '&').replace(/\s+/g, ' ').trim();

export async function docsPages() {
  const order = GROUPS.flatMap(([, ids]) => ids);
  const missing = readdirSync(FOLDER).filter((f) => f.endsWith('.md') && !order.includes(f.slice(0, -3)));
  if (missing.length) throw new Error(`not in the docs menu: ${missing}`);
  const light = await createHighlighter({ themes: [theme], langs: ['powershell', 'toml', 'glsl', 'rust'] });
  const code = (text, lang) => (lang ? light.codeToHtml(text, { lang, theme: 'gyre' }).replace(/^[\s\S]*?<code>|<\/code>[\s\S]*$/g, '') : paint(text));

  const all = order.map((id) => {
    const source = readFileSync(`${FOLDER}${id}.md`, 'utf8');
    const heads = [];
    const md = new Marked({
      renderer: {
        heading({ tokens, depth }) {
          const inner = this.parser.parseInline(tokens);
          if (depth === 1) return `<h1>${inner}</h1>`;
          const at = slug(inner);
          if (depth === 2) heads.push([at, plain(inner)]);
          return `<h${depth} id="${at}"><a class="to-here" href="#${at}" aria-label="Link to this part">${icon('link', 18)}</a>${inner}</h${depth}>\n`;
        },
        code({ text, lang }) {
          return `<div class="code"><button type="button" class="soft" data-copy>${icon('copy', 16)}<span class="word">Copy</span></button><pre tabindex="0"><code>${code(text, lang)}</code></pre></div>\n`;
        },
        table(t) {
          const row = (cells, tag) => `<tr>${cells.map((c) => `<${tag}${c.align ? ` style="text-align:${c.align}"` : ''}>${this.parser.parseInline(c.tokens)}</${tag}>`).join('')}</tr>`;
          return `<div class="table" data-lenis-prevent-horizontal><table><thead>${row(t.header, 'th')}</thead><tbody>${t.rows.map((r) => row(r, 'td')).join('')}</tbody></table></div>\n`;
        },
        blockquote({ tokens }) { return `<aside class="note">${icon('info-circle', 22)}<div>${this.parser.parse(tokens)}</div></aside>\n`; },
        // the docs share their pictures with the news
        image({ href, text }) {
          const p = href.replace(/^\.\.\/news\//, '');
          return `<img src="${safe(picture(p))}" alt="${safe(text)}"${sized(p)} loading="lazy">`;
        },
        link({ href, tokens }) {
          const local = /^([a-z-]+)\.md(#.*)?$/.exec(href);
          return `<a href="${safe(local ? `{root}${place(local[1])}${local[2] ?? ''}` : href)}">${this.parser.parseInline(tokens)}</a>`;
        },
      },
    });
    const html = md.parse(source);
    const title = plain(/<h1>([\s\S]*?)<\/h1>/.exec(html)[1]);
    const lead = /<\/h1>\s*<p>([\s\S]*?)<\/p>/.exec(html);
    return { id, title, heads, about: plain(lead[1]).slice(0, 180), lead: lead[1], text: html.slice(html.indexOf('</p>', html.indexOf('</h1>')) + 4) };
  });

  const search = [];
  const pages = all.map((d, i) => {
    const parts = d.text.split(/(?=<h2 )/);
    parts.forEach((p, n) => {
      const h = /<h2 id="([^"]+)"/.exec(p);
      const text = plain(p.replace(/<h2[\s\S]*?<\/h2>/, '').replace(/<button[\s\S]*?<\/button>/g, ''));
      if (n === 0) search.push({ url: place(d.id), page: groupOf(d.id), head: d.title, text: `${plain(d.lead)} ${text}`.trim() });
      else search.push({ url: `${place(d.id)}#${h[1]}`, page: d.title, head: d.heads.find(([at]) => at === h[1])[1], text });
    });
    const near = (n, word, side) => (n ? `<a class="${side}" href="{root}${place(n.id)}"><span>${word}</span><strong>${safe(n.title)}</strong></a>` : '<span></span>');
    return {
      file: `${place(d.id)}index.html`, kind: 'docs', title: `${d.title} | Gyre docs`, about: d.about,
      body: `<div class="docs wrap wide">
<aside class="side">
<div class="search"><span class="field">${icon('search', 18)}<input id="search" type="text" role="combobox" aria-expanded="false" aria-controls="found" aria-label="Search the docs" autocomplete="off" placeholder="Search the docs"></span><div class="found" id="found" role="listbox" data-lenis-prevent></div></div>
<button type="button" class="side-key" aria-expanded="false">${icon('list', 20)}All pages</button>
<nav class="side-list" aria-label="Documentation">${GROUPS.map(([name, ids]) => `<h2>${name}</h2>${ids.map((id) => `<a href="{root}${place(id)}"${id === d.id ? ' aria-current="page"' : ''}>${safe(all.find((x) => x.id === id).title)}</a>`).join('')}`).join('')}</nav>
</aside>
<article class="doc">
<p class="crumbs">${groupOf(d.id)}</p>
<h1>${safe(d.title)}</h1>
<p class="lead">${d.lead}</p>
<div class="text">${d.text}</div>
<nav class="near" aria-label="Next and previous page">${near(all[i - 1], 'Previous', 'before')}${near(all[i + 1], 'Next', 'after')}</nav>
</article>
<aside class="toc">${d.heads.length > 1 ? `<h2>On this page</h2><nav class="toc-list" aria-label="On this page">${d.heads.map(([at, t]) => `<a href="#${at}">${safe(t)}</a>`).join('')}</nav>` : ''}</aside>
</div>`,
    };
  });
  light.dispose();
  return { pages, search };
}
function groupOf(id) { return GROUPS.find(([, ids]) => ids.includes(id))[0]; }
