// Builds the website into site/dist: plain files that work from any folder.
// node build.mjs            build once
// node build.mjs --serve    build, serve on http://localhost:4190 and build again on every change

import { build } from 'esbuild';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, watch, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { gzipSync } from 'node:zlib';
import { dirname, extname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { falls, home, notFound, shell, SITE, vectorPage, skinsPage, workshopPage } from './src/pages.mjs';
import { docsPages } from './src/docs.mjs';
import { messages, newsPage, notes } from './src/news.mjs';

const here = dirname(fileURLToPath(import.meta.url));
process.chdir(here);

async function make() {
  if (!existsSync('data/skins.json')) throw new Error('site/data is missing. Run: cargo run -p gyre-web --example site -- site/data');
  rmSync('dist', { recursive: true, force: true });
  mkdirSync('dist/data', { recursive: true });
  cpSync('media', 'dist/media', { recursive: true });

  cpSync('fonts', 'dist/fonts', { recursive: true });
  if (process.env.GYRE_ZIP) {
    const name = 'gyre-windows-x64.zip';
    cpSync(process.env.GYRE_ZIP, `dist/files/${name}`);
    const digest = createHash('sha256').update(readFileSync(`dist/files/${name}`)).digest('hex');
    writeFileSync('dist/files/SHA256SUMS', `${digest}  ${name}\n`);
  }

  const skins = JSON.parse(readFileSync('data/skins.json', 'utf8'));
  const bare = skins.filter((s) => !existsSync(`media/skins/${s.id}.webp`)).map((s) => s.id);
  if (bare.length) throw new Error(`No picture of ${bare.join(', ')}. Run: python tools/previews.py pictures`);
  for (const s of skins) writeFileSync(`dist/data/${s.id}.json`, JSON.stringify(s));
  cpSync('data/prompt.txt', 'dist/data/prompt.txt');
  if (existsSync('data/checker.wasm')) cpSync('data/checker.wasm', 'dist/data/checker.wasm');

  // the app reads these too: the list of the workshop, its skins, and the messages from the maker
  cpSync('data/workshop', 'dist/workshop', { recursive: true });
  const shop = JSON.parse(readFileSync('data/workshop/index.json', 'utf8')).skins;
  const news = notes();
  writeFileSync('dist/news.json', JSON.stringify(messages(news)));
  if (existsSync('../news')) cpSync('../news', 'dist/news', { recursive: true, filter: (f) => !f.endsWith('.md') });

  const { metafile } = await build({
    entryPoints: { 'trace-worker': 'src/trace-worker.js', main: 'src/main.js', style: 'src/style.css' },
    absWorkingDir: here, outdir: 'dist', bundle: true, splitting: true, format: 'esm', minify: true,
    chunkNames: 'js/[name]-[hash]', external: ['fonts/*', 'media/*'],
    target: ['chrome111', 'firefox115', 'safari16.4'], logLevel: 'warning', metafile: true,
  });
  const stamp = createHash('sha256').update(readFileSync('dist/main.js')).update(readFileSync('dist/style.css')).digest('hex').slice(0, 10);

  // the styles travel inside each page, and the page names the scripts it will need, so nothing waits in line
  const css = readFileSync('dist/style.css', 'utf8').trim();
  rmSync('dist/style.css');
  const outs = metafile.outputs;
  const needs = (file, found = new Set()) => {
    for (const i of outs[file].imports) if (i.kind === 'import-statement' && !found.has(i.path)) { found.add(i.path); needs(i.path, found); }
    return found;
  };
  const scriptsFor = (kind) => {
    const own = Object.keys(outs).find((f) => outs[f].entryPoint === `src/${kind}.js`);
    return [...new Set([...needs('dist/main.js'), ...(own ? [own, ...needs(own)] : [])])].map((f) => f.replace('dist/', ''));
  };

  const urls = [];
  const put = (path, page) => {
    const depth = path.split('/').length - 1;
    const root = page.root ?? (depth ? '../'.repeat(depth) : './');
    mkdirSync(dirname(join('dist', path)), { recursive: true });
    writeFileSync(join('dist', path), shell({ ...page, path: path.replace(/index\.html$/, ''), root, stamp, css, scripts: scriptsFor(page.kind) }).replaceAll('https://1nf3rn0tv.github.io/gyre/', SITE));
    if (!page.hidden) urls.push(path.replace(/index\.html$/, ''));
  };
  put('index.html', home(skins, shop));
  put('vectorize/index.html', vectorPage());
  put('skins/index.html', skinsPage(skins));
  put('workshop/index.html', workshopPage(shop));
  put('news/index.html', newsPage(news, falls));
  const { pages, search } = await docsPages();
  for (const p of pages) put(p.file, p);
  put('404.html', notFound());
  writeFileSync('dist/data/search.json', JSON.stringify(search));

  writeFileSync('dist/sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.map((u) => `<url><loc>${SITE}${u}</loc></url>`).join('\n')}\n</urlset>\n`);
  writeFileSync('dist/robots.txt', `User-agent: *\nAllow: /\n\nSitemap: ${SITE}sitemap.xml\n`);
  writeFileSync('dist/.nojekyll', '');

  // Serve the Discord challenge as plain text on the custom domain only.
  if (process.env.GYRE_FORWARD !== '1') {
    cpSync('verification/discord', 'dist/.well-known/discord');
    writeFileSync('dist/_headers', '/.well-known/discord\n  Content-Type: text/plain; charset=utf-8\n  Cache-Control: no-store\n');
  }
  links(pages.length + 5);
  // Only the old GitHub Pages site forwards. Keep JSON, pictures and workshop files for earlier app builds.
  if (process.env.GYRE_FORWARD === '1') {
    if (SITE !== 'https://gyre.rip/') throw new Error('Unexpected forwarding destination');
    for (const file of readdirSync('dist', { recursive: true }).filter((f) => f.endsWith('.html'))) {
      const path = file.replaceAll('\\', '/').replace(/index\.html$/, '');
      const to = SITE + (path === '404.html' ? '' : path);
      writeFileSync(join('dist', file), `<!doctype html><html lang="en"><meta charset="utf-8"><title>Gyre has moved</title>
<link rel="canonical" href="${to}"><script>location.replace("${to}" + location.search + location.hash)</script>
<meta http-equiv="refresh" content="0;url=${to}"><a href="${to}">Continue to Gyre</a></html>`);
    }
  }
}

/** Every link and file a page names has to exist. */
function links(count) {
  const files = readdirSync('dist', { recursive: true }).map((f) => f.replaceAll('\\', '/'));
  const wrong = [];
  for (const f of files.filter((f) => f.endsWith('.html') && f !== '404.html')) {
    const html = readFileSync(join('dist', f), 'utf8');
    for (const [, to] of html.matchAll(/[\s-](?:href|src|poster)="([^"]+)"/g)) {
      if (/^(https?:|mailto:|data:|gyre:)/.test(to)) continue;
      const [path, hash] = to.split('?')[0].split('#');
      const file = path ? join('dist', dirname(f), path) : join('dist', f);
      const real = existsSync(file) && statSync(file).isDirectory() ? join(file, 'index.html') : file;
      if (!existsSync(real)) wrong.push(`${f}: ${to}`);
      else if (hash && real.endsWith('.html') && !new RegExp(`\\s(?:data-)?id="${hash}"`).test(readFileSync(real, 'utf8'))) wrong.push(`${f}: ${to} (no such heading)`);
    }
  }
  if (wrong.length) throw new Error(`links that lead nowhere:\n${[...new Set(wrong)].join('\n')}`);
  console.log(`${count} pages, all links checked`);
}

await make();

if (process.argv.includes('--serve')) {
  const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.wasm': 'application/wasm', '.webp': 'image/webp', '.png': 'image/png', '.jpg': 'image/jpeg', '.svg': 'image/svg+xml', '.mp4': 'video/mp4', '.woff2': 'font/woff2', '.xml': 'application/xml', '.txt': 'text/plain; charset=utf-8' };
  createServer((req, res) => {
    const path = decodeURIComponent(new URL(req.url, 'http://x').pathname).replace(/^\/gyre\//, '/');
    let file = join('dist', path);
    if (!file.startsWith('dist')) { res.writeHead(403).end(); return; }
    if (path.endsWith('/')) file = join(file, 'index.html');
    let code = 200;
    if (!existsSync(file) || statSync(file).isDirectory()) { file = 'dist/404.html'; code = 404; }
    const body = readFileSync(file), head = { 'content-type': types[extname(file)] ?? 'application/octet-stream', 'cache-control': 'max-age=600', 'accept-ranges': 'bytes' };
    const range = /bytes=(\d+)-(\d*)/.exec(req.headers.range ?? '');
    if (range) {
      const from = +range[1], to = range[2] ? +range[2] : body.length - 1;
      res.writeHead(206, { ...head, 'content-range': `bytes ${from}-${to}/${body.length}` }).end(body.subarray(from, to + 1));
    } else if (/text|javascript|json|xml|wasm/.test(head['content-type']) && /gzip/.test(req.headers['accept-encoding'] ?? '')) {
      res.writeHead(code, { ...head, 'content-encoding': 'gzip' }).end(gzipSync(body)); // as GitHub Pages does
    } else res.writeHead(code, head).end(body);
  }).listen(4190, '127.0.0.1', () => console.log('http://localhost:4190/gyre/'));
  let wait = 0;
  const again = () => { clearTimeout(wait); wait = setTimeout(() => spawn(process.execPath, ['build.mjs'], { stdio: 'inherit' }), 200); };
  for (const dir of ['src', '../docs', 'media', '../.github/releases']) watch(dir, again);
}
