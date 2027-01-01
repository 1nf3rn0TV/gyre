// Starts the site and moves between its pages without reloading, so the background never stops.

import { $, $$, arrive, copy, glider, leave, lenis, root } from './ui.js';
import { background, stage } from './stage.js';

const pages = {
  home: () => import('./home.js'),
  vectorize: () => import('./vectorize.js'),
  skins: () => import('./skins.js'),
  workshop: () => import('./workshop.js'),
  docs: () => import('./docs.js'),
  plain: async () => ({ enter() { stage.rest(0.6); } }),
};
const kind = (from = document) => $('main', from)?.dataset.page;

async function enter(first) {
  const main = $('main');
  arrive(main);
  const at = main.dataset.page;
  const code = await pages[at]();
  if ($('main') === main) code.enter(first);
}

// ----- the menu -----
const nav = $('.nav-links');
const rest = glider(nav, { items: () => $$('a', nav), chosen: () => $('[aria-current]', nav), stays: true });
const menu = $('.menu-key'), sheet = $('.sheet');
function sheetOpen(open) {
  sheet.toggleAttribute('data-open', open);
  sheet.inert = !open;
  menu.setAttribute('aria-expanded', open);
  if (open) lenis.stop(); else lenis.start();
}
sheetOpen(false);
menu.addEventListener('click', () => sheetOpen(!sheet.hasAttribute('data-open')));
addEventListener('keydown', (e) => { if (e.key === 'Escape' && sheet.hasAttribute('data-open')) { sheetOpen(false); menu.focus(); } });

// ----- on a phone, Download explains that Gyre lives on a PC -----
const phone = /Android|iPhone|iPad|iPod/i.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
if (phone) {
  const box = $('.on-pc'), send = $('.on-pc-send', box);
  if (!navigator.share) $('.word', send).textContent = 'Copy the link';
  const close = async () => {
    await box.animate({ opacity: 0, transform: 'translate3d(0,40px,0)' }, { duration: 170, easing: 'cubic-bezier(.4,0,1,1)' }).finished.catch(() => {});
    box.close();
  };
  // before the page's own link handling, which would otherwise follow it
  document.addEventListener('click', (e) => {
    if (!e.target.closest('a[href*="/releases/latest/"], a[href*="files/gyre-"], a[href^="gyre:"]')) return;
    e.preventDefault();
    sheetOpen(false);
    lenis.stop();
    box.showModal();
  }, true);
  box.addEventListener('click', (e) => { if (e.target === box || e.target.closest('.on-pc-close')) close(); });
  box.addEventListener('cancel', (e) => { e.preventDefault(); close(); });
  box.addEventListener('close', () => lenis.start());
  send.addEventListener('click', () => {
    if (navigator.share) navigator.share({ title: 'Gyre', url: root }).catch(() => {}); else copy(root, send);
  });
}

// ----- a PC with an ARM chip gets the setup made for it -----
navigator.userAgentData?.getHighEntropyValues?.(['architecture']).then(({ architecture }) => {
  if (architecture !== 'arm') return;
  const mine = (e) => { const a = e.target.closest?.('a.get'); if (a) a.href = a.href.replace('-x64.', '-arm64.'); };
  for (const on of ['pointerdown', 'click']) document.addEventListener(on, mine, true);
}).catch(() => {});

// ----- pages -----
const kept = new Map();
const fetchPage = (href) => {
  const url = href.split('#')[0];
  if (!kept.has(url)) {
    kept.set(url, fetch(url).then((r) => { if (!r.ok) throw new Error(r.status); return r.text(); }));
    kept.get(url).catch(() => kept.delete(url));
  }
  return kept.get(url);
};
/** The link's address when it is another page of this site. */
function inside(a) {
  if (!a || a.target || a.hasAttribute('download') || !a.href.startsWith(root)) return null;
  const url = new URL(a.href);
  return /(\/|\.html)$/.test(url.pathname) ? url : null;
}
const same = (url) => url.pathname === location.pathname;

let going = 0;
async function go(href, { back = null } = {}) {
  const mine = ++going, url = new URL(href);
  sheetOpen(false);
  const old = $('main'), html = fetchPage(url.href);
  // from one page of the docs to another only the text changes
  const inDocs = kind() === 'docs';
  const part = inDocs ? $('.doc', old) : old;
  const out = part.animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'translate3d(0,-10px,0)' }], { duration: 170, easing: 'cubic-bezier(.4,0,1,1)', fill: 'forwards' });
  let next;
  try {
    next = new DOMParser().parseFromString(await html, 'text/html');
    if (!$('main', next)) throw new Error('not a page');
  } catch { location.href = href; return; }
  await out.finished.catch(() => {});
  if (mine !== going) return;
  if (back === null) {
    history.replaceState({ y: lenis.scroll }, '');
    history.pushState({ y: 0 }, '', url);
  }
  leave();
  document.title = next.title;
  for (const q of ['meta[name=description]', 'link[rel=canonical]']) $(q)?.replaceWith($(q, next));
  const marks = (box) => $$('a', box).forEach((a, i) => { const n = $$('a', $(`.${box.classList[0]}`, next))[i]; if (n?.hasAttribute('aria-current')) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current'); });
  marks(nav);
  // links are written relative to each page, so they are taken from the new one
  for (const q of ['.nav-links', '.nav-end', '.sheet', 'footer']) $$('a', $(q)).forEach((a, i) => { const n = $$('a', $(q, next))[i]; if (n) a.setAttribute('href', n.getAttribute('href')); });
  $('.brand').setAttribute('href', $('.brand', next).getAttribute('href'));
  rest();
  const main = $('main', next);
  if (inDocs && kind(next) === 'docs') {
    $$('.side-list a', old).forEach((a, i) => { const n = $$('.side-list a', main)[i]; a.setAttribute('href', n.getAttribute('href')); if (n.hasAttribute('aria-current')) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current'); });
    $('.doc', old).replaceWith($('.doc', main));
    $('.toc', old).replaceWith($('.toc', main));
    $('.side', old).removeAttribute('data-open');
  } else old.replaceWith(main);
  const target = url.hash && document.getElementById(decodeURIComponent(url.hash.slice(1)));
  lenis.resize();
  lenis.scrollTo(back ?? (target ? target.getBoundingClientRect().top + scrollY - 96 : 0), { immediate: true, force: true });
  if (back === null) { const h = $('h1'); h?.setAttribute('tabindex', '-1'); h?.focus({ preventScroll: true }); }
  enter(false);
}

// written relative to the first page, and still needed on the next ones
for (const l of $$('link[rel*=icon]')) l.href = l.href;
$('.brand img').src = $('.brand img').src;
history.scrollRestoration = 'manual';
document.addEventListener('click', (e) => {
  const b = e.target.closest('[data-copy]');
  if (b) { copy($('code', b.closest('.code')).innerText, b); return; }
  if (e.defaultPrevented || e.button || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
  const url = inside(e.target.closest('a[href]'));
  if (!url) return;
  if (same(url)) {
    if (!url.hash) { e.preventDefault(); sheetOpen(false); lenis.scrollTo(0); }
    return;
  }
  e.preventDefault();
  go(url.href);
});
document.addEventListener('pointerover', (e) => { const url = inside(e.target.closest?.('a[href]')); if (url && !same(url)) fetchPage(url.href).catch(() => {}); }, { passive: true });
let here = location.pathname;
addEventListener('popstate', (e) => { if (location.pathname !== here || kind() === undefined) go(location.href, { back: e.state?.y ?? 0 }); });
new MutationObserver(() => { here = location.pathname; }).observe($('title'), { childList: true });
if (location.hash) requestAnimationFrame(() => { const t = document.getElementById(decodeURIComponent(location.hash.slice(1))); if (t) lenis.scrollTo(t, { immediate: true, offset: -96 }); });
else if (history.state?.y) requestAnimationFrame(() => lenis.scrollTo(history.state.y, { immediate: true }));
addEventListener('pagehide', () => history.replaceState({ y: lenis.scroll }, ''));

enter(true);
// the light starts once the page itself is on screen
const calm = window.requestIdleCallback ?? ((f) => setTimeout(f, 60));
const light = () => calm(() => background(), { timeout: 700 });
if (document.readyState === 'complete') light(); else addEventListener('load', light, { once: true });
