// Exercise the exact worker and WASM shipped to visitors without a browser dependency.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { runInNewContext } from 'node:vm';
const js = await readFile(new URL('./dist/trace-worker.js', import.meta.url), 'utf8');
const wasm = await readFile(new URL('./dist/data/checker.wasm', import.meta.url));
const scope = {
  onmessage: null, TextDecoder, WebAssembly,
  fetch: async path => {
    assert.equal(path, './data/checker.wasm');
    return { arrayBuffer: async () => wasm };
  }
};
runInNewContext(js,scope);
for (const style of [0,1,2,3,4,5]) {
  const pixels = new Uint8ClampedArray(128*64*4).fill(255);
  for (let x=10; x<118; x++) {
    const i = (32*128+x)*4;
    pixels.fill(0,i,i+3);
  }
  let svg;
  scope.postMessage = value => { svg = value; };
  await scope.onmessage({data:{pixels,w:128,h:64,style,colors:0,detail:65}});
  assert.match(svg, /<svg /);
  assert.doesNotMatch(svg, /<image/);
  if (style === 4 || style === 0) assert.match(svg, /stroke-width/);
}
console.log('All six browser tracing modes passed.');
