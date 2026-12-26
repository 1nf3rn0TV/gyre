// The pages that are not documentation, and the frame around every page.

import { readFileSync } from 'node:fs';

export const REPO = 'https://github.com/1nf3rn0TV/gyre';
export const SITE = 'https://1nf3rn0tv.github.io/gyre/';
const DOWNLOAD = `${REPO}/releases/latest`;

const icons = new Map();
export function icon(name, size = 20) {
  if (!icons.has(name)) {
    const svg = readFileSync(`node_modules/@tabler/icons/icons/outline/${name}.svg`, 'utf8');
    icons.set(name, svg.slice(svg.indexOf('>', svg.indexOf('<svg')) + 1, svg.lastIndexOf('</svg>')).replace(/<path stroke="none"[^>]*>/, '').replace(/\s*\n\s*/g, ''));
  }
  return `<svg class="i" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${icons.get(name)}</svg>`;
}
export const safe = (s) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);

const MENU = [['Home', '', 'home'], ['Skins', 'skins/', 'skins'], ['Docs', 'docs/', 'docs']];

export function shell({ title, about, body, kind, menu = kind, path, root, stamp, hidden, css, scripts }) {
  const links = MENU.map(([name, to, k]) => `<a href="${root}${to}"${k === menu ? ' aria-current="page"' : ''}>${name}</a>`).join('');
  const github = `<a href="${REPO}">GitHub</a>`;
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
<meta property="og:url" content="${SITE}${path}"><meta property="og:image" content="${SITE}media/card.png"><meta name="twitter:card" content="summary_large_image">
${hidden ? '<meta name="robots" content="noindex">' : ''}<link rel="icon" href="${root}media/icon.webp" type="image/webp"><link rel="apple-touch-icon" href="${root}media/icon-192.png">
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
<div class="nav-end"><a class="push push-sm" href="${DOWNLOAD}">${icon('download', 17)}Download</a>
<button class="menu-key" type="button" aria-expanded="false" aria-label="Menu">${icon('menu-2', 22)}${icon('x', 22)}</button></div>
</header>
<div class="sheet" data-lenis-prevent><nav aria-label="Menu">${links}${github}</nav></div>
<main id="main" data-page="${kind}">
${body.replaceAll('{root}', root)}
</main>
<footer class="foot wrap">
<div><a class="brand" href="${root}">Gyre</a><p>Free and open source for Windows. Apache-2.0.</p></div>
<nav aria-label="Footer"><a href="${root}docs/">Docs</a><a href="${root}skins/">Skins</a><a href="${root}docs/signing/">Code signing policy</a><a href="${root}docs/privacy/">Privacy</a><a href="${root}docs/uninstall/">Uninstall</a><a href="${root}docs/credits/">Credits</a><a href="${REPO}">Source code</a></nav>
</footer>
<dialog class="on-pc" aria-labelledby="on-pc-name" data-lenis-prevent>
<button class="on-pc-close" type="button" aria-label="Close">${icon('x', 22)}</button>
<h2 id="on-pc-name">Gyre is for Windows</h2>
<p>Open this page on your PC to download it.</p>
<div class="on-pc-keys"><button class="push push-lg on-pc-send" type="button"><span class="word">Send the link</span></button><a class="push push-lg push-dark" href="${REPO}">${icon('brand-github', 20)}GitHub</a></div>
</dialog>
</body>
</html>
`;
}

/** Words that fall in one after another. A word in *stars* is marbled and underlined by hand. */
function falls(text) {
  return text.split(' ').map((w, i) => {
    const m = /^\*(.+)\*$/.exec(w);
    return `<span class="w" style="--i:${i}">${m ? `<span class="marked"><span class="marble">${m[1]}</span><svg class="scribble" aria-hidden="true" style="--i:${i}"><path pathLength="1"/><path pathLength="1"/></svg></span>` : w}</span>`;
  }).join(' ');
}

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
<div class="shelf" role="group" aria-label="Skins">${skins.map((s, i) => `<button type="button" data-id="${s.id}" aria-pressed="${!i}"><canvas width="144" height="144" aria-hidden="true"></canvas><span>${s.name}</span></button>`).join('')}</div>
</div>`;
}

const slab = (name, words) => `<div class="slab rise"><div class="slab-in"><video muted loop playsinline preload="none" data-poster="{root}media/${name}.webp" width="1280" height="800" aria-label="${words}"><source src="{root}media/${name}.mp4" type="video/mp4"></video></div></div>`;

const chips = (list) => `<ul class="chips">${list.map((l) => `<li>${l}</li>`).join('')}</ul>`;
const tool = (i, name, what) => `<li>${icon(i, 24)}<strong>${name}</strong><span>${what}</span></li>`;

export const home = (skins) => ({
  kind: 'home',
  title: 'Gyre | A wheel for your files',
  about: 'Drag a file, press Shift and drop it on the wheel. Gyre converts, shrinks and moves files on Windows. Free, open source, with skins you can change.',
  body: `
<section class="hero wrap">
<div class="hero-words">
<h1 class="falls">${falls('Drop a file on the *wheel.*')}</h1>
<p class="lead rise" style="--d:.7s">Drag any file, press a key, let go on a slice. Gyre converts it, shrinks it or moves it right there.</p>
<p class="keys-row rise" style="--d:.85s"><a class="push push-lg" href="${DOWNLOAD}">${icon('download', 20)}Download</a><a class="push push-lg push-dark" href="{root}docs/">Read the docs</a></p>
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
<div>${icon('photo', 28)}<h3>Pictures</h3>${chips(['JPG', 'PNG', 'WebP', 'AVIF', 'PDF', 'GIF', 'ICO', 'TIFF', 'BMP'])}</div>
<div>${icon('movie', 28)}<h3>Video</h3>${chips(['MP4', 'WebM', 'GIF', 'MP3', 'MOV', 'MKV', 'WAV', 'AVI', 'M4A'])}</div>
<div>${icon('music', 28)}<h3>Sound</h3>${chips(['MP3', 'WAV', 'FLAC', 'M4A', 'OGG', 'Opus', 'AAC', 'AIFF'])}</div>
</div>
<div class="what-side" role="tabpanel" inert><ul class="what-tools">
${tool('arrows-minimize', 'Compress', 'Smaller, still good')}
${tool('message-circle', 'Under 10 MB', 'A video that fits in a chat')}
${tool('text-scan-2', 'Read text', 'Out of a picture, onto the clipboard')}
${tool('files', 'One PDF', 'From several pictures')}
${tool('player-track-next', '2x faster', 'Video, sound and GIFs')}
${tool('volume-off', 'Mute', 'A video without its sound')}
${tool('waveform', 'Even volume', 'No more quiet parts')}
${tool('map-pin-off', 'Strip info', 'No location, no camera')}
</ul></div>
<div class="what-side" role="tabpanel" inert><ul class="what-tools what-actions">
${tool('link', 'Copy path', 'The full path, as text')}
${tool('clipboard', 'Copy', 'Ready to paste in a chat')}
${tool('copy', 'Copy to', 'Any folder you pick')}
${tool('folder-share', 'Move to', 'With undo in Explorer')}
${tool('file-zip', 'Zip', 'Everything in one file')}
${tool('terminal-2', 'Terminal', 'Opened in that folder')}
</ul></div>
</div>
</div>
</section>

<section class="film wrap">
<h2 class="rise">On your desktop, over anything</h2>
<p class="under rise">The glass bends whatever is behind it. Every frame here was drawn by the app itself.</p>
${slab('gyre', 'A photo is dragged across the desktop. The wheel opens and the photo is dropped on WebP.')}
</section>

<section class="skins-part">
<div class="wrap"><h2 class="rise">Change how it looks</h2>
<p class="under rise">Pick a skin and move the sliders. These are the app's own shaders, running in your browser.</p></div>
<div class="wrap wide rise">${play(skins)}</div>
</section>

<section class="idea wrap">
<h2 class="rise">Describe a skin. An AI writes it.</h2>
<div class="idea-box rise"><label for="idea">Your idea</label>
<div class="idea-row"><span class="field"><input id="idea" type="text" maxlength="400" autocomplete="off" placeholder="A neon jellyfish that opens like an umbrella"></span><button type="button" class="push idea-copy">${icon('copy', 18)}<span class="word">Copy prompt</span></button></div>
<p>The prompt teaches any AI chat how skins work. Paste the answer into Gyre with one button.</p></div>
</section>

<section class="more wrap">
<h2 class="rise">Your files stay yours</h2>
<div class="cells">
<article class="cell cell-pc rise">${icon('cloud-off', 190)}<h3>Nothing leaves your PC</h3><p>No account, no upload, no tracking. Gyre works without the internet.</p></article>
<article class="cell cell-names rise" style="--d:.08s"><h3>Your originals stay</h3><p>Every result is a new file beside the old one.</p><ul><li>Sunset.jpg</li><li>Sunset.webp</li><li>Sunset small.jpg</li></ul></article>
<article class="cell cell-menu rise"><img src="{root}media/mark.webp" width="148" height="148" alt="" loading="lazy"><h3>Right click works too</h3><p>Open in Gyre brings up the same wheel, without dragging.</p></article>
<article class="cell cell-job rise" style="--d:.08s"><h3>Long jobs step aside</h3><p>They move to a card in the corner, so you can keep working.</p><div class="job"><canvas width="160" height="160" aria-hidden="true"></canvas><span><strong>Surfing</strong><em>to MP4, 0%</em></span></div></article>
</div>
</section>

<section class="last wrap">
<h2 class="rise">Free, open source and yours to change</h2>
<p class="keys-row rise"><a class="push push-lg" href="${DOWNLOAD}">${icon('download', 20)}Download</a><a class="push push-lg push-dark" href="${REPO}">${icon('brand-github', 20)}Source code</a></p>
</section>`,
});

export const skinsPage = (skins) => ({
  kind: 'skins',
  title: 'Skins | Gyre',
  about: 'Try every Gyre skin in your browser, change its colours and sizes, or edit its shader and see the wheel follow.',
  body: `
<section class="page-head wrap wide"><h1 class="falls">${falls('Skins')}</h1><p class="lead rise" style="--d:.25s">Change anything here, then copy the skin and paste it into Gyre.</p></section>
<section class="wrap wide rise" style="--d:.35s">${play(skins, { code: true })}</section>
<section class="film wrap"><h2 class="rise">The same studio is in the app</h2>
<p class="under rise">With every font on your PC, and your own desktop behind the wheel.</p>
${slab('studio', 'The skin studio in Gyre. All five skins are tried and the accent colour is changed.')}</section>
<section class="ways wrap">
<a class="way rise" href="{root}docs/ai/">${icon('message-circle', 30)}<h3>Let an AI write one</h3><p>One button copies everything an AI chat needs to know.</p></a>
<a class="way rise" style="--d:.07s" href="{root}docs/make-a-skin/">${icon('code', 30)}<h3>Write one yourself</h3><p>A few settings and one GLSL function. The guide has an example that works.</p></a>
<a class="way rise" style="--d:.14s" href="{root}docs/share/">${icon('users', 30)}<h3>Share it</h3><p>A skin is one piece of text. A free community workshop is in development.</p></a>
</section>`,
});

export const notFound = () => ({
  kind: 'plain', menu: '', hidden: true, root: '/gyre/',
  title: 'Page not found | Gyre', about: 'This page does not exist.',
  body: `<section class="last wrap lost"><h1 class="falls">${falls('This page is not here')}</h1><p class="under rise" style="--d:.8s">The link may be old, or it was typed wrong.</p><p class="keys-row rise" style="--d:.9s"><a class="push push-lg" href="{root}">Go home</a><a class="push push-lg push-dark" href="{root}docs/">Read the docs</a></p></section>`,
});
