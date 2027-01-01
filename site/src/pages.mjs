// The pages that are not documentation, and the frame around every page.

import { readFileSync } from 'node:fs';

export const REPO = 'https://github.com/1nf3rn0TV/gyre';
/** Where the website stands. `GYRE_SITE=https://gyre.rip/` builds it for that address. */
export const SITE = process.env.GYRE_SITE ?? 'https://gyre.rip/';
const CARGO = readFileSync(new URL('../../Cargo.toml', import.meta.url), 'utf8');
const VERSION = /\[workspace\.package\][^[]*?^\s*version\s*=\s*"([^"]+)"/m.exec(CARGO)?.[1];
if (!VERSION) throw new Error('Could not read workspace.package version from Cargo.toml');
const FILE = `${REPO}/releases/latest/download/`;
/** `GYRE_ZIP=<path>`: the website carries the program itself, as files/gyre-windows-x64.zip. */
const ZIP = process.env.GYRE_ZIP ? '{root}files/gyre-windows-x64.zip' : '';
/** `get` tells the script that this is the setup: on a PC with an ARM chip it hands out the other one. */
const DOWNLOAD = ZIP || `${FILE}Gyre-Setup-x64.exe`;
const GET = ZIP ? '' : ' get';

const icons = new Map();
export function icon(name, size = 20) {
  const filled = name === 'brand-github';
  if (!icons.has(name)) {
    const svg = readFileSync(new URL(`../node_modules/@tabler/icons/icons/${filled ? 'filled' : 'outline'}/${name}.svg`, import.meta.url), 'utf8');
    icons.set(name, svg.slice(svg.indexOf('>', svg.indexOf('<svg')) + 1, svg.lastIndexOf('</svg>')).replace(/<path stroke="none"[^>]*>/, '').replace(/\s*\n\s*/g, ''));
  }
  const ink = filled ? 'fill="currentColor"' : 'fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"';
  return `<svg class="i" width="${size}" height="${size}" viewBox="0 0 24 24" ${ink} aria-hidden="true">${icons.get(name)}</svg>`;
}
export const safe = (s) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);

const MENU = [['Home', '', 'home'], ['Vectorize', 'vectorize/', 'vectorize'], ['Skins', 'skins/', 'skins'], ['Workshop', 'workshop/', 'workshop'], ['Docs', 'docs/', 'docs'], ['News', 'news/', 'news']];

export function vectorPage() {
  return {
    kind: 'vectorize', title: 'Image to SVG | Gyre',
    about: 'Trace a PNG, JPEG or WebP into editable SVG paths for free in your browser. Compare the result and change colours before saving.',
    body: `<section class="trace wrap">
      <div class="trace-intro"><div><h1>Image to SVG</h1><p>Drop a picture or paste one. Your file stays in this browser.</p></div>
        <input hidden type="file" id="trace-file" accept="image/png,image/webp,image/jpeg">
        <button class="push" id="trace-open">${icon('upload',18)} Open image</button>
      </div>
      <div class="trace-work">
        <div class="trace-left">
          <div class="trace-board">
            <canvas aria-label="Original picture"></canvas><img alt="Traced SVG" hidden>
            <span>Original</span><span>SVG</span><i aria-hidden="true">↔</i>
            <input id="trace-split" aria-label="Compare original and SVG" type="range" min="0" max="100" value="44">
          </div>
          <div class="trace-meta"><span id="trace-name"></span><output id="trace-info" aria-live="polite"></output></div>
        </div>
        <div class="trace-panel">
          <label for="trace-mode">Trace style</label>
          <select id="trace-mode"><option>Auto</option><option>Logo</option><option>Illustration</option><option>Photo</option><option>Single strokes</option><option>Black and white</option></select>
          <label for="trace-detail">Detail <output>60</output></label>
          <input id="trace-detail" type="range" value="60" min="0" max="100">
          <div id="trace-colors"><label for="trace-count">Colours <output>Auto</output></label>
            <input id="trace-count" type="range" min="1" max="32" value="1"></div>
          <div id="trace-palette"></div>
          <div class="trace-bottom"><button id="trace-reset">Reset</button>
            <button class="push" id="trace-save" disabled>${icon('download',18)} Save SVG</button></div>
        </div>
      </div>
      <p class="trace-help">Drag the divider to compare. Pick a colour to change it, or set two swatches to the same colour to merge them. Use Single strokes for dark ink on light paper. Browser tracing uses up to 1,600 pixels on the long side.</p>
    </section>`
  };
}

export function shell({ title, about, body, kind, menu = kind, path, root, stamp, hidden, css, scripts, ld }) {
  const links = MENU.map(([name, to, k]) => `<a href="${root}${to}"${k === menu ? ' aria-current="page"' : ''}>${name}</a>`).join('');
  const github = `<a class="github" href="${REPO}" aria-label="Gyre on GitHub" title="Gyre on GitHub">${icon('brand-github', 23)}</a>`;
  return `<!doctype html>
<html lang="en" data-root="${root}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title>${safe(title)}</title>
<meta name="description" content="${safe(about)}">
<link rel="canonical" href="${SITE}${path}">
<meta http-equiv="Content-Security-Policy" content="default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; base-uri 'none'; form-action 'none'; object-src 'none'">
<meta name="theme-color" content="#060608">
<meta name="color-scheme" content="dark">
<meta property="og:type" content="website"><meta property="og:site_name" content="Gyre">
<meta property="og:title" content="${safe(title)}"><meta property="og:description" content="${safe(about)}">
<meta property="og:url" content="${SITE}${path}"><meta property="og:image" content="${SITE}media/card.png">
<meta name="twitter:card" content="summary_large_image"><meta name="twitter:title" content="${safe(title)}"><meta name="twitter:description" content="${safe(about)}"><meta name="twitter:image" content="${SITE}media/card.png">
${ld ? `<script type="application/ld+json">${JSON.stringify(ld).replace(/</g, '\\u003c')}</script>\n` : ''}${hidden ? '<meta name="robots" content="noindex">' : ''}<link rel="icon" href="${root}media/icon.webp" type="image/webp"><link rel="apple-touch-icon" href="${root}media/icon-192.png">
<link rel="preload" href="${root}fonts/unbounded.woff2" as="font" type="font/woff2" crossorigin>
<link rel="preload" href="${root}fonts/outfit.woff2" as="font" type="font/woff2" crossorigin>
<style>${css.replaceAll('url(fonts/', `url(${root}fonts/`).replaceAll('url(media/', `url(${root}media/`)}</style>
${scripts.map((f) => `<link rel="modulepreload" href="${root}${f}">`).join('')}<script type="module" src="${root}main.js?v=${stamp}"></script>
</head>
<body>
<a class="skip" href="#main">Skip to content</a>
<canvas class="stage" aria-hidden="true"></canvas>
<header class="bar">
<a class="brand" href="${root}"><img src="${root}media/icon.webp" width="30" height="30" alt="">Gyre</a>
<nav class="nav-links" aria-label="Main">${links}${github}</nav>
<div class="nav-end"><a class="push push-sm${GET}" href="${DOWNLOAD.replace('{root}', root)}">${icon('download', 17)}Download</a>
<button class="menu-key" type="button" aria-expanded="false" aria-label="Menu">${icon('menu-2', 22)}${icon('x', 22)}</button></div>
</header>
<div class="sheet" data-lenis-prevent><nav aria-label="Menu">${links}${github}</nav></div>
<main id="main" data-page="${kind}">
${body.replaceAll('{root}', root)}
</main>
<footer class="foot wrap">
<div><a class="brand" href="${root}">Gyre</a><p>Free and open source for Windows. Apache-2.0.</p></div>
<nav aria-label="Footer"><a href="${root}docs/">Docs</a><a href="${root}skins/">Skins</a><a href="${root}workshop/">Workshop</a><a href="${root}news/">What's new</a><a href="${root}docs/signing/">Code signing policy</a><a href="${root}docs/privacy/">Privacy</a><a href="${root}docs/uninstall/">Uninstall</a><a href="${root}docs/credits/">Credits</a><a href="${REPO}">Source code</a></nav>
</footer>
<dialog class="on-pc" aria-labelledby="on-pc-name" data-lenis-prevent>
<button class="on-pc-close" type="button" aria-label="Close">${icon('x', 22)}</button>
<h2 id="on-pc-name">Gyre is for Windows</h2>
<p>Open this page on your PC to download it.</p>
<div class="on-pc-keys"><button class="push push-lg on-pc-send" type="button"><span class="word">Send the link</span></button><a class="push push-lg push-dark github" href="${REPO}" aria-label="Gyre on GitHub" title="Gyre on GitHub">${icon('brand-github', 24)}</a></div>
</dialog>
</body>
</html>
`;
}

/** Words that fall in one after another. A word in *stars* is marbled and underlined by hand. */
export function falls(text) {
  return text.split(' ').map((w, i) => {
    const m = /^\*(.+)\*$/.exec(w);
    return `<span class="w" style="--i:${i}">${m ? `<span class="marked"><span class="marble">${m[1]}</span><svg class="scribble" aria-hidden="true" style="--i:${i}"><path pathLength="1"/><path pathLength="1"/></svg></span>` : w}</span>`;
  }).join(' ');
}

/** The keys on either side of a live wheel. */
const STEPS = `<button type="button" class="step" data-by="-1" aria-label="The skin before">${icon('chevron-left', 26)}</button><button type="button" class="step" data-by="1" aria-label="The next skin">${icon('chevron-right', 26)}</button>`;

const file = (kind, name, picture) => `<div class="file" role="button" tabindex="0" data-kind="${kind}" data-name="${name}" aria-label="${name}. Press Enter to convert it.">${picture}<span class="file-name">${name}</span></div>`;

function play(skins, { code = false } = {}) {
  return `<div class="play${code ? ' play-tall' : ''}">
<canvas class="play-view" aria-hidden="true"></canvas>
<div class="play-wheel" aria-hidden="true"><img class="still" src="{root}media/wheel.webp" srcset="{root}media/wheel-480.webp 480w, {root}media/wheel-680.webp 680w, {root}media/wheel.webp 860w" sizes="(max-width: 980px) min(92vw, 520px), 560px" width="860" height="860" alt=""${code ? '' : ' loading="lazy"'}></div>
<div class="play-side">
<div class="play-head"><${code ? 'h2' : 'h3'} class="play-name">${skins[0].name}</${code ? 'h2' : 'h3'}><p class="play-about">${skins[0].about}</p></div>
${code ? `<div class="play-tabs segments" role="tablist"><button type="button" role="tab" data-tab="settings" aria-selected="true">Settings</button><button type="button" role="tab" data-tab="code" aria-selected="false">Code</button></div>` : ''}
<div class="play-tab" data-tab="settings" data-show><div class="play-vars" data-lenis-prevent></div></div>
${code ? `<div class="play-tab" data-tab="code"><div class="play-code" data-lenis-prevent><pre aria-hidden="true"></pre><textarea spellcheck="false" autocapitalize="off" autocomplete="off" wrap="off" aria-label="The code of this skin"></textarea></div>
<div class="code-foot"><p class="code-note" role="status"></p><button type="button" class="soft copy-fix"><span class="word">Copy fix prompt</span></button></div></div>` : ''}
<div class="play-keys"><button type="button" class="solid copy-skin"><span class="word">Copy skin</span></button><button type="button" class="soft copy-prompt"><span class="word">Copy AI prompt</span></button><button type="button" class="soft play-reset"><span class="word">Reset</span></button></div>
</div>
${code ? `<img class="play-still" width="480" height="300" alt="" hidden>${STEPS}` : `<div class="shelf" role="group" aria-label="Skins">${skins.map((s, i) => `<button type="button" data-id="${s.id}" aria-pressed="${!i}"><canvas width="144" height="144" aria-hidden="true"></canvas><span>${s.name}</span></button>`).join('')}</div>`}
</div>`;
}

const slab = (name, words) => `<div class="slab rise"><div class="slab-in"><video muted loop playsinline preload="none" data-poster="{root}media/${name}.webp" width="1280" height="800" aria-label="${words}"><source src="{root}media/${name}.mp4" type="video/mp4"></video></div></div>`;

const chips = (list) => `<ul class="chips">${list.map((l) => `<li>${l}</li>`).join('')}</ul>`;
const tool = (i, name, what) => `<li>${icon(i, 24)}<strong>${name}</strong><span>${what}</span></li>`;

const COMPARE = [
  { name: 'Background', before: 'cup.webp', after: 'cup-cut.webp', clear: true, says: 'A cup of coffee on a wooden table, and the same cup cut out', was: 'The photo', is: 'Cut out, with nothing behind it' },
  { name: 'Upscale', before: 'cat.webp', after: 'cat-large.webp', says: 'A small photo of a cat, and the same photo four times larger', was: '300 x 200 pixels', is: '1200 x 800 pixels' },
  { name: 'Smooth motion', film: 'smooth.mp4', says: 'A film with 12 pictures a second, and the same film with 60', was: '12 pictures a second', is: '60 pictures a second' },
];

const HOME_ABOUT = 'Free, open-source offline file converter and radial menu for Windows built in Rust. Convert and compress images, video, audio and PDFs with customizable skins.';

export const home = (skins, shop) => ({
  kind: 'home',
  title: 'Gyre — Free Offline File Converter & Radial Menu for Windows',
  about: HOME_ABOUT,
  ld: {
    '@context': 'https://schema.org',
    '@type': 'SoftwareApplication',
    name: 'Gyre',
    description: HOME_ABOUT,
    operatingSystem: 'Windows 10, Windows 11',
    applicationCategory: 'UtilitiesApplication',
    softwareVersion: VERSION,
    license: 'https://www.apache.org/licenses/LICENSE-2.0',
    url: SITE,
    downloadUrl: `${REPO}/releases/latest`,
    codeRepository: REPO,
    image: `${SITE}media/card.png`,
    offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
    author: { '@type': 'Person', name: '1nf3rn0TV', url: 'https://github.com/1nf3rn0TV' },
  },
  body: `
<section class="hero wrap">
<div class="hero-words">
<h1 class="falls">${falls('Drop a file on the *wheel.*')}</h1>
<p class="lead rise" style="--d:.7s">Drag any file, press a key, let go on a slice. Gyre converts it, edits it or moves it right there.</p>
<p class="keys-row rise" style="--d:.85s"><a class="push push-lg${GET}" href="${DOWNLOAD}">${icon('download', 20)}Download</a><a class="push push-lg push-dark push-star" href="${REPO}">${icon('star', 19)}Star on GitHub</a><a class="push push-lg push-dark" href="{root}docs/">Read the docs</a></p>
<div class="files rise" style="--d:1.05s">
${file('image', 'Sunset.jpg', '<img src="{root}media/thumb.webp" width="44" height="44" alt="" draggable="false">')}
${file('video', 'Surfing.mov', `<span class="file-icon">${icon('movie', 24)}</span>`)}
${file('audio', 'Demo take.wav', `<span class="file-icon">${icon('music', 24)}</span>`)}
</div>
</div>
<div class="hero-wheel"><div class="wheel-slot" role="img" aria-label="The Gyre wheel, live. Drag a file onto it."><img class="still" src="{root}media/wheel.webp" srcset="{root}media/wheel-480.webp 480w, {root}media/wheel-680.webp 680w, {root}media/wheel.webp 860w" sizes="(max-width: 980px) min(92vw, 520px), 560px" width="860" height="860" alt="" fetchpriority="high" draggable="false"></div>
<div class="hero-keys" role="group" aria-label="Wheels"><button type="button" class="key" data-kind="0" aria-pressed="true"><kbd>Shift</kbd>Convert</button><button type="button" class="key" data-kind="1" aria-pressed="false"><kbd>Ctrl</kbd>Tools</button><button type="button" class="key" data-kind="2" aria-pressed="false"><kbd>Alt</kbd>Actions</button></div></div>
</section>

<section class="what wrap">
<h2 class="rise">Three keys, three wheels</h2>
<div class="what-in rise">
<div class="what-keys" role="tablist" aria-orientation="vertical">
<button type="button" class="what-key" role="tab" aria-selected="true"><kbd>Shift</kbd><span>Convert</span></button>
<button type="button" class="what-key" role="tab" aria-selected="false" tabindex="-1"><kbd>Ctrl</kbd><span>Tools</span></button>
<button type="button" class="what-key" role="tab" aria-selected="false" tabindex="-1"><kbd>Alt</kbd><span>Actions</span></button>
</div>
<div class="what-sides">
<div class="what-side what-formats" role="tabpanel" data-show>
<div>${icon('photo', 28)}<h3>Pictures</h3>${chips(['JPG', 'PNG', 'WebP', 'AVIF', 'HEIC', 'SVG', 'PDF', 'ICO', 'RAW'])}</div>
<div>${icon('movie', 28)}<h3>Video</h3>${chips(['MP4', 'MOV', 'MKV', 'WebM', 'GIF', 'ProRes', 'AV1', 'MP3'])}</div>
<div>${icon('music', 28)}<h3>Sound</h3>${chips(['MP3', 'WAV', 'FLAC', 'M4A', 'Opus', 'OGG', 'MIDI'])}</div>
<div>${icon('file-text', 28)}<h3>Papers</h3>${chips(['PDF', 'Word', 'Excel', 'PowerPoint', 'Markdown', 'EPUB', 'HTML'])}</div>
<div>${icon('package', 28)}<h3>The rest</h3>${chips(['ZIP', '7Z', 'RAR', 'SRT', 'JSON', 'YAML', 'CSV', 'WOFF2'])}</div>
</div>
<div class="what-side" role="tabpanel" inert><ul class="what-tools">
${tool('background', 'Remove the background', 'Cut out, even around hair')}
${tool('maximize', 'Upscale', 'Four times the size, still sharp')}
${tool('wave-sine', 'Smooth', '60 fps and slow motion')}
${tool('arrows-minimize', 'Compress', 'Down to the size a chat allows')}
${tool('frame', 'Frame', 'Soft edges around a screenshot')}
${tool('mood-smile', 'Meme', 'Text on pictures, GIFs and films')}
${tool('subtitles', 'Subtitles', 'Written from what is said')}
${tool('text-scan-2', 'Read text', 'Out of a picture, ready to paste')}
${tool('eye-off', 'Hide', 'Faces, names, card numbers')}
${tool('file-type-pdf', 'PDF pages', 'Split, join, sign and lock')}
</ul></div>
<div class="what-side" role="tabpanel" inert><ul class="what-tools what-actions">
${tool('clipboard', 'Copy', 'The file, its path or its picture')}
${tool('folder-share', 'Move to', 'Any folder, with undo')}
${tool('file-zip', 'Zip', 'Or 7Z, with a password')}
${tool('device-mobile-share', 'Phone', 'Scan a code and it is there')}
${tool('stack-2', 'Shelf', 'Collect files, drop them together')}
${tool('pinned', 'Float', 'A picture or film that stays on top')}
${tool('share', 'Share', 'With the apps Windows knows')}
${tool('folder-open', 'Open', 'Its folder, a terminal, another app')}
</ul></div>
</div>
</div>
<p class="what-all rise"><a href="{root}docs/slices/">Every slice of every wheel</a></p>
</section>

<section class="film wrap">
<h2 class="rise">On your desktop, over anything</h2>
<p class="under rise">The glass bends whatever is behind it. Every frame here was drawn by the app itself.</p>
${slab('gyre', 'A photo is dragged across the desktop. The wheel opens and the photo is dropped on WebP.')}
</section>

<section class="compare wrap">
<div class="compare-head"><div><h2 class="rise">Heavy work, on your own PC</h2>
<p class="under rise">Tick these modules in the setup. They run on your graphics card, with CUDA on NVIDIA.</p></div>
<div class="segments compare-tabs rise" role="tablist" aria-label="Examples">${COMPARE.map((c, i) => `<button type="button" role="tab" aria-selected="${!i}">${c.name}</button>`).join('')}</div></div>
<div class="compare-box rise" tabindex="0" role="slider" aria-label="Before and after" aria-valuemin="0" aria-valuemax="100" aria-valuenow="50">
${COMPARE.map((c, i) => `<div class="compare-pair"${i ? '' : ' data-show'}>${c.film ? `<canvas width="900" height="600" role="img" aria-label="${c.says}"></canvas><video muted loop playsinline preload="none" data-src="{root}media/${c.film}"></video>` : `<img src="{root}media/${c.before}" width="1080" height="720" alt="${c.says}" loading="lazy" draggable="false"><img class="compare-after${c.clear ? ' compare-clear' : ''}" src="{root}media/${c.after}" width="1080" height="720" alt="" loading="lazy" draggable="false">`}</div>`).join('\n')}
<span class="compare-line" aria-hidden="true"><i>${icon('arrows-horizontal', 24)}</i></span>
</div>
<div class="compare-says" aria-live="polite">${COMPARE.map((c, i) => `<p${i ? '' : ' data-show'}><span>${c.was}</span><span>${c.is}</span></p>`).join('')}</div>
</section>

<section class="skins-part">
<div class="wrap"><h2 class="rise">Change how it looks</h2>
<p class="under rise">Pick a skin and move the sliders. These are the app's own shaders, running in your browser.</p></div>
<div class="wrap wide rise">${play(skins.slice(0, 5))}</div>
<p class="keys-row wrap rise"><a class="push push-dark" href="{root}skins/">See all ${skins.length} skins</a></p>
</section>

<section class="shop wrap wide">
<h2 class="rise">Skins from everyone</h2>
<p class="under rise">Browse ${shop.length} free skins. Try one here, then open it in Gyre.</p>
<div class="mosaic rise">${shop.slice(0, 7).map((s) => `<a href="{root}workshop/#${s.id}" aria-label="${safe(s.name)} by ${safe(s.author)}"><img src="{root}workshop/${s.id}/preview.jpg" width="960" height="600" alt="" loading="lazy"></a>`).join('')}</div>
<p class="keys-row rise"><a class="push push-lg push-dark" href="{root}workshop/">Open the workshop</a></p>
</section>

<section class="idea wrap">
<h2 class="rise">Describe a skin. An AI writes it.</h2>
<div class="idea-box rise"><label for="idea">Your idea</label>
<div class="idea-row"><span class="field"><input id="idea" type="text" maxlength="400" autocomplete="off" placeholder="A neon jellyfish that opens like an umbrella"></span><button type="button" class="push idea-copy">${icon('copy', 18)}<span class="word">Copy prompt</span></button></div>
<p>The prompt teaches any AI chat how skins work. Paste the answer into Gyre with one button.</p></div>
</section>

<section class="agents wrap" id="agents" aria-labelledby="agents-title">
<div class="rise">
<h2 id="agents-title">Give your AI the wheel</h2>
<p class="under">Ask for a smaller photo, subtitles or a searchable PDF. Gyre does the work on your PC. Your AI app can see what it reads.</p>
<p class="under">Open <strong>Settings → AI agents</strong> and click <strong>Add</strong> next to Claude, Codex, Cursor, Antigravity or another supported app.</p>
<div class="keys-row"><a class="push" href="{root}docs/agents/">Set up MCP</a><button type="button" class="push push-dark agent-copy" aria-live="polite">${icon('copy', 18)}<span class="word">Copy setup prompt</span></button></div>
</div>
<figure class="agent-demo rise" style="--d:.12s">
<blockquote>“Warm up this photo, round the corners and save it as WebP.”</blockquote>
<img loading="lazy" src="{root}news/agents-dog.webp" width="1600" height="534" alt="A black puppy on a wooden floor, before and after the edit">
<figcaption><span>dog.jpg</span><span>dog for the site.webp</span></figcaption>
</figure>
</section>

<section class="more wrap">
<h2 class="rise">Good to know</h2>
<div class="cells">
<article class="cell cell-pc rise">${icon('cloud-off', 190)}<h3>Convert on your PC</h3><p>No account needed for conversion. See <a href="{root}docs/privacy/">what goes online</a> for updates, downloads and sharing.</p></article>
<article class="cell cell-names rise" style="--d:.08s"><h3>Your originals stay</h3><p>Every result is a new file beside the old one, unless you choose otherwise.</p><ul><li>Sunset.jpg</li><li>Sunset.webp</li><li>Sunset small.jpg</li></ul></article>
<article class="cell cell-menu rise"><img src="{root}media/mark.webp" width="148" height="148" alt="" loading="lazy"><h3>Right click works too</h3><p>Open in Gyre brings up the same wheel, without dragging.</p></article>
<article class="cell cell-job rise" style="--d:.08s"><h3>Long jobs step aside</h3><p>They move to a card in the corner, so you can keep working.</p><div class="job"><canvas width="160" height="160" aria-hidden="true"></canvas><span><strong>Surfing</strong><em>to MP4, 0%</em></span></div></article>
<article class="cell cell-update rise"><div><h3>New versions arrive by themselves</h3><p>Gyre fetches them from GitHub, starts again when you are not using it and shows you what changed. If you prefer, it asks first.</p></div><img src="{root}media/new.webp" width="1160" height="800" alt="The window in Gyre that says what is new" loading="lazy"></article>
</div>
</section>

<section class="last wrap">
<h2 class="rise">Free, open source and yours to change</h2>
<p class="keys-row rise"><a class="push push-lg${GET}" href="${DOWNLOAD}">${icon('download', 20)}Download</a><a class="push push-lg push-dark push-star" href="${REPO}">${icon('star', 19)}Star on GitHub</a></p>
<p class="last-more rise">${ZIP ? 'Unsigned x64 preview for Windows 10 and 11. Unpack the zip and start gyre.exe. <a href="{root}files/SHA256SUMS">SHA-256</a>' : `For Windows 10 and 11. Also <a href="${FILE}Gyre-Setup-arm64.exe">for ARM</a>, <a href="${FILE}Gyre-x64.msi">as MSI</a> or <a href="${FILE}gyre-windows-x64.zip">without installing</a>.`}</p>
</section>`,
});

export const skinsPage = (skins) => ({
  kind: 'skins',
  title: 'Customizable Shader Skins | Gyre',
  about: 'Try every Gyre GLSL shader skin live in your browser, customize its colours and sizes, or edit its shader code and see the wheel follow.',
  body: `
<section class="page-head wrap wide"><h1 class="falls">${falls('Skins')}</h1><p class="lead rise" style="--d:.25s">Change anything here, then copy the skin and paste it into Gyre.</p></section>
<section class="wrap wide rise" style="--d:.35s">${play(skins, { code: true })}</section>
<section class="wrap wide all-skins"><h2 class="rise">All ${skins.length} come with Gyre</h2>
<p class="under rise">Click one to try it.<span class="with-keys"> The arrow keys work too.</span></p>
<div class="gallery gallery-small rise" role="group" aria-label="All skins">
${skins.map((s, i) => `<button type="button" data-id="${s.id}" data-name="${safe(s.name)}" data-about="${safe(s.about)}" aria-pressed="${!i}"><img src="{root}media/skins/${s.id}.webp" width="480" height="300" alt="" loading="lazy"><strong>${safe(s.name)}</strong></button>`).join('\n')}
<a href="{root}workshop/">${icon('users', 34)}<strong>More in the workshop</strong></a>
</div></section>
<section class="film wrap"><h2 class="rise">The same studio is in the app</h2>
<p class="under rise">With every font on your PC, and your own desktop behind the wheel.</p>
${slab('studio', 'The skin studio in Gyre. Skins are tried one after another and the accent colour is changed.')}</section>
<section class="ways wrap">
<a class="way rise" href="{root}docs/ai/">${icon('message-circle', 30)}<h3>Let an AI write one</h3><p>One button copies everything an AI chat needs to know.</p></a>
<a class="way rise" style="--d:.07s" href="{root}docs/make-a-skin/">${icon('code', 30)}<h3>Write one yourself</h3><p>A few settings and one GLSL function. The guide has an example that works.</p></a>
<a class="way rise" style="--d:.14s" href="{root}docs/share/">${icon('users', 30)}<h3>Share it</h3><p>Put it in the workshop, where everyone can get it for free.</p></a>
</section>`,
});

export const workshopPage = (shop) => ({
  kind: 'workshop',
  title: 'Workshop | Gyre',
  about: 'Search free wheel skins by name, author or style. Preview them live in your browser and open one in Gyre.',
  body: `
<section class="page-head wrap wide"><h1 class="falls">${falls('Skins from everyone')}</h1><p class="lead rise" style="--d:.4s">Try a skin here, then open it in Gyre. All ${shop.length} are free.</p></section>
<section class="wrap wide rise" style="--d:.5s"><div class="play play-one">
<img class="play-still" src="{root}workshop/${shop[0].id}/preview.jpg" width="960" height="600" alt="" fetchpriority="high">
<canvas class="play-view" aria-hidden="true"></canvas>
<div class="play-wheel" aria-hidden="true"></div>${STEPS}
<div class="play-side">
<div class="play-head"><h2 class="play-name">${safe(shop[0].name)}</h2><p class="play-by">by ${safe(shop[0].author)}</p><p class="play-about">${safe(shop[0].about)}</p></div>
<div class="play-tab" data-show><div class="play-vars" data-lenis-prevent></div></div>
<div class="play-foot"><p class="play-note" role="status"></p><div class="play-keys"><a class="solid add-skin" href="gyre://skin/${shop[0].id}">${shop[0].bundled ? 'Open in Gyre' : 'Add to Gyre'}</a><button type="button" class="soft copy-skin"><span class="word">Copy skin</span></button><button type="button" class="soft play-reset"><span class="word">Reset</span></button></div></div>
</div></div></section>
<section class="wrap wide">
<div class="shop-search rise" role="search">
<input type="search" aria-label="Search skins" placeholder="Search by name, author or style" autocomplete="off">
<label><input type="checkbox"> Hide bundled skins</label>
<output>${shop.length} skins</output>
</div>
<div class="gallery rise" role="group" aria-label="Workshop skins">
${shop.map((s, i) => `<button type="button" data-id="${s.id}" data-name="${safe(s.name)}" data-author="${safe(s.author)}"${s.bundled ? ' data-bundled' : ''} data-about="${safe(s.about)}" aria-pressed="${!i}"><img src="{root}workshop/${s.id}/preview.jpg" width="960" height="600" alt="" loading="lazy"><strong>${safe(s.name)}</strong><span>by ${safe(s.author)}${s.bundled ? ' · Bundled' : ''}</span></button>`).join('\n')}
<a href="{root}docs/share/">${icon('upload', 40)}<strong>Your skin here</strong><span>How to publish one</span></a>
</div></section>`,
});

export const notFound = () => ({
  kind: 'plain', menu: '', hidden: true, root: new URL(SITE).pathname,
  title: 'Page not found | Gyre', about: 'This page does not exist.',
  body: `<section class="last wrap lost"><h1 class="falls">${falls('This page is not here')}</h1><p class="under rise" style="--d:.8s">The link may be old, or it was typed wrong.</p><p class="keys-row rise" style="--d:.9s"><a class="push push-lg" href="{root}">Go home</a><a class="push push-lg push-dark" href="{root}docs/">Read the docs</a></p></section>`,
});
