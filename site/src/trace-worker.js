// This worker has no file upload path. Its only request loads the bundled tracer.
const tracer = fetch('./data/checker.wasm').then(r => r.arrayBuffer())
  .then(bytes => WebAssembly.instantiate(bytes)).then(m => m.instance.exports);
onmessage = async ({ data: { pixels, w, h, style, colors, detail } }) => {
  try {
    const api = await tracer;
    const size = pixels.byteLength;
    const ptr = api.gyre_alloc(size);
    new Uint8Array(api.memory.buffer, ptr, size).set(pixels);
    const out = api.gyre_trace_rgba(ptr, size, w, h, style, colors, detail);
    const n = new DataView(api.memory.buffer).getUint32(out, true);
    const svg = new TextDecoder().decode(new Uint8Array(api.memory.buffer, out + 4, n));
    api.gyre_free(out, n + 4);
    postMessage(svg);
  } catch { postMessage(''); }
};
