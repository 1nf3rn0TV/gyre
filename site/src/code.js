// Colours for skin code in the editor: settings (TOML) and shader (GLSL) in one text.

const PARTS = /(\/\/[^\n]*|#(?![0-9a-fA-F]{6}\b)[^\n"]*)|("(?:[^"\n\\]|\\.)*")|(===.*===)|(^\s*\[[a-z]+\])|\b(vec2|vec3|vec4|float|int|bool|mat2|void|Slice|return|for|if|else|const|inout|true|false)\b|\b(\d+\.?\d*(?:e-?\d+)?)\b|\b([a-z_]\w*)(?=\()/gm;
const NAMES = ['note', 'string', 'line', 'head', 'word', 'number', 'call'];
const safe = (s) => s.replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);

export function paint(source) {
  let out = '', at = 0;
  for (const m of source.matchAll(PARTS)) {
    const i = m.slice(1).findIndex((g) => g !== undefined);
    out += safe(source.slice(at, m.index)) + `<b class="t-${NAMES[i]}">${safe(m[0])}</b>`;
    at = m.index + m[0].length;
  }
  return out + safe(source.slice(at));
}
