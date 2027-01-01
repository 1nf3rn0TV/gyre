import { $, page, root } from './ui.js';
import { stage } from './stage.js';

// A small landscape with flat fills, curves and sharp corners to try immediately.
function example(canvas) {
  canvas.width = 720;
  canvas.height = 504;
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = '#ffe3b5';
  ctx.fillRect(0,0,720,504);
  ctx.fillStyle = '#fc5940';
  ctx.beginPath();
  ctx.arc(405,214,155,0,2*Math.PI);
  ctx.fill();
  const paint = (color,d) => { ctx.fillStyle = color; ctx.fill(new Path2D(d)); };
  paint('#d64839','M0 193L91 151 253 242 335 184 409 226 595 123 720 185V504H0Z');
  paint('#853444','M0 210L127 256 179 226 278 283 337 260 400 299 495 227 559 236 720 135V504H0Z');
  paint('#39243d','M0 237Q118 254 234 332L377 355 483 331Q590 308 720 220V504H0Z');
  paint('#ffa367','M0 360H720V504H0Z');
  paint('#ffe3b5','M300 370H521L389 387H483L362 421H441L268 504H182L358 433H303L411 397H337L444 376Z');
  paint('#231e35','M0 290Q74 356 308 376L161 394 270 404 0 497ZM720 318L508 379 663 390 486 423 589 438 362 504H720Z');
  for (const [x,y,h] of [[45,334,160],[100,360,122],[149,371,79],[608,361,84],[646,354,160],[698,337,189]]) {
    ctx.save(); ctx.translate(x,y); ctx.scale(h/100,h/100);
    paint('#231e35','M-2 0V-12H-23L-9-40H-17L-6-61H-12L0-100 12-61H6L17-40H9L23-12H2V0Z');
    ctx.restore();
  }
  for(const [x,y] of [[155,85],[213,110],[193,57]]) {
    ctx.save(); ctx.translate(x,y);
    paint('#231e35','M0 0Q15 0 23 10Q31 0 46 0Q32 5 23 18Q14 5 0 0'); ctx.restore();
  }
}

export function enter() {
  stage.rest(0.55);
  const { signal } = page;
  const box = $('.trace'), canvas = $('canvas',box), img = $('.trace-board img');
  const get = name => $('#trace-' + name,box);
  const save = get('save'), info = get('info'), mode = get('mode'), detail = get('detail'), count = get('count');
  let fileName = 'sunset', svg = '', url, timer, worker, generation = 0, loading = false;
  const changed = new Map();
  function show() {
    const result = svg.replace(/(fill|stroke)="(#[0-9a-f]{6})"/gi,
      (all,attr,c) => changed.has(c) ? attr+'="'+changed.get(c)+'"' : all);
    const blob = new Blob([result], {type:'image/svg+xml'});
    if (url) URL.revokeObjectURL(url);
    url = URL.createObjectURL(blob);
    img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(result);
    img.hidden = false;
    info.value = (result.match(/<path\b/g) || []).length + ' paths · ' + (blob.size/1024).toFixed(1) + ' KB';
    save.disabled = false;
  }
  function stop() {
    clearTimeout(timer);
    worker?.terminate();
    worker = null;
  }
  function trace() {
    stop();
    changed.clear();
    save.disabled = true;
    get('palette').replaceChildren();
    for (const slider of [detail,count]) slider.style.setProperty('--fill', (slider.value-slider.min)/(slider.max-slider.min));
    get('colors').hidden = mode.selectedIndex > 3;
    count.previousElementSibling.querySelector('output').value = count.value === '1' ? 'Auto' : count.value;
    detail.previousElementSibling.querySelector('output').value = detail.value;
    if (loading || signal.aborted) return;
    info.value = 'Tracing…';
    timer = setTimeout(() => {
      const w = canvas.width, h = canvas.height;
      const pixels = canvas.getContext('2d').getImageData(0,0,w,h).data;
      const task = worker = new Worker(root + 'trace-worker.js', {type:'module'});
      const fail = () => {
        if (worker !== task) return;
        stop(); img.hidden = true;
        info.value = 'Could not trace this image. Try another style or a smaller picture.';
      };
      task.onerror = fail;
      task.onmessage = ({ data }) => {
        if (worker !== task) return;
        if (!data || !data.includes('<path')) return fail();
        stop();
        svg = data;
        show();
        const colors = new Set([...svg.matchAll(/(?:fill|stroke)="(#[0-9a-f]{6})"/gi)].map(m=>m[1]));
        if (colors.size > 32) {
          const hint = document.createElement('small');
          hint.textContent = 'Choose 32 colours or fewer to edit the palette.';
          get('palette').append(hint);
          return;
        }
        for (const c of colors) {
          const swatch = document.createElement('input');
          swatch.type = 'color'; swatch.value = c; swatch.title = 'Replace '+c;
          swatch.setAttribute('aria-label',swatch.title);
          swatch.oninput = () => { changed.set(c,swatch.value); show(); };
          get('palette').append(swatch);
        }
      };
      task.postMessage({pixels,w,h,style:mode.selectedIndex,detail:+detail.value,colors:count.value === '1' || get('colors').hidden ? 0 : +count.value},[pixels.buffer]);
      timer = setTimeout(fail,45000);
    },170);
  }
  function label() {
    get('name').textContent = fileName+' · '+canvas.width+' × '+canvas.height;
  }
  async function load(file) {
    if (!file) return;
    const id = ++generation;
    loading = true;
    stop(); save.disabled = true; img.hidden = true;
    get('palette').replaceChildren();
    info.value = 'Opening…';
    try {
      if (!['image/png','image/jpeg','image/webp'].includes(file.type) || file.size > 32*1024*1024) throw Error();
      const bitmap = await createImageBitmap(file);
      try {
        if (signal.aborted || id !== generation) return;
        const scale = Math.min(1,1600/Math.max(bitmap.width,bitmap.height));
        canvas.width = Math.max(1,Math.round(bitmap.width*scale));
        canvas.height = Math.max(1,Math.round(bitmap.height*scale));
        canvas.getContext('2d').drawImage(bitmap,0,0,canvas.width,canvas.height);
      } finally { bitmap.close(); }
      fileName = file.name.replace(/\.[^.]*$/,'') || 'picture';
      label(); loading = false; trace();
    } catch {
      if (id !== generation) return;
      loading = false;
      info.value = 'Choose a PNG, JPEG or WebP up to 32 MB.';
    }
  }
  get('open').onclick = () => get('file').click();
  get('file').onchange = e => { load(e.target.files[0]); e.target.value = ''; };
  for (const control of [mode,detail,count]) control.oninput = trace;
  get('split').oninput = e => box.style.setProperty('--pos',e.target.value+'%');
  get('reset').onclick = () => {
    mode.selectedIndex = 0; count.value = 1; detail.value = 60;
    get('split').value = 44; box.style.removeProperty('--pos'); trace();
  };
  save.onclick = () => {
    const a = document.createElement('a');
    a.href = url; a.download = fileName+'.svg'; a.click();
  };
  window.addEventListener('dragover',e => e.preventDefault(),{signal});
  window.addEventListener('drop',e => { e.preventDefault(); load(e.dataTransfer.files[0]); },{signal});
  window.addEventListener('paste',e => { if(e.clipboardData.files.length) load(e.clipboardData.files[0]); },{signal});
  signal.addEventListener('abort',()=>{ stop(); if(url) URL.revokeObjectURL(url); },{once:true});
  example(canvas); label(); trace();
}
