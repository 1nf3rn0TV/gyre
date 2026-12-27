// Panes of coloured glass, held by lead. x: distance to the lead, y: which pane.
vec2 panes(vec2 p) {
  vec2 i = floor(p); vec2 f = fract(p);
  float a = 9.0; float b = 9.0; float id = 0.0; vec2 near = vec2(0.0);
  for (int y = 0; y < 3; y++) {
    for (int x = 0; x < 3; x++) {
      vec2 g = vec2(float(x), float(y)) - 1.0;
      vec2 v = g + 0.5 + 0.40 * (vec2(hash(i + g), hash(i + g + 17.3)) * 2.0 - 1.0) - f;
      float d = dot(v, v);
      if (d < a) { b = a; a = d; id = hash(i + g + 5.7); near = v; } else if (d < b) { b = d; }
    }
  }
  return vec2(sqrt(b) - sqrt(a), id);
}

vec3 dye(float k) {
  if (k < 0.40) { return mix(accent, accent * vec3(0.55, 0.75, 1.0), fract(k * 17.0)); }
  if (k < 0.58) { return ruby; }
  if (k < 0.76) { return gold; }
  return k < 0.90 ? green : mix(accent, vec3(0.8, 0.92, 1.0), 0.55);
}

vec3 ground(vec2 p) {
  // a stone floor, and the window's light lying on it
  float r = length(p);
  vec3 c = vec3(0.030, 0.034, 0.048) * (0.8 + 0.6 * fbm(p * 3.0));
  vec2 q = mat2(0.88, 0.47, -0.47, 0.88) * p * 1.25 + vec2(time * 0.02, 0.0);
  vec2 v = panes(q);
  float soft = smoothstep(0.02, 0.34, v.x);
  float shaft = 0.55 + 0.45 * sin(dot(p, vec2(0.8, 0.6)) * 2.2 + 0.6 * fbm(p + time * 0.05));
  c += dye(v.y) * soft * shaft * 0.17 * sun * exp(-r * 0.30);
  return c;
}

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p);
  if (r > 1.7) { return o; }
  float o1 = clamp(open, 0.0, 1.0);
  Slice s = slice_at(p, (1.0 - open) * 0.7);
  float h = s.heat;
  float R1 = mix(0.5, 1.0, open) + 0.045 * h;
  float side = (0.5 * s.width - abs(s.angle)) * r;
  float d = max(r - R1, 0.42 - r);
  lay(o, vec3(0.0), 0.62 * exp(-max(length(p + vec2(0.0, 0.05)) - mix(0.5, 1.0, open), 0.0) * 7.0) * o1);

  // panes in the frame of their own slice, so each one turns with it
  vec2 q = vec2(s.angle * 0.80, s.r - 0.70);
  float nth = mod(s.id + count, count);
  vec2 v = panes(q * 5.2 + vec2(nth * 7.7, nth * 3.1 + 0.4));
  // a round pane for the text
  float t = s.id * s.width;
  float w = label_half(s.id);
  vec2 b = abs(p - 0.735 * vec2(sin(t), cos(t))) - vec2(max(w - 0.02, 0.0), 0.0);
  float plate = length(max(b, vec2(0.0))) - 0.082;
  float has = w > 0.0 ? 1.0 : 0.0;
  float inlay = has * step(plate, 0.0);
  float edge = mix(v.x * 0.10, abs(plate), has * step(abs(plate), v.x * 0.10));
  edge = mix(edge, abs(plate), inlay);
  vec3 g = dye(mix(v.y, 0.12, inlay));
  // hand made glass is never the same twice
  float wave = fbm(mat2(0.8, 0.6, -0.6, 0.8) * p * 5.0 + v.y * 30.0);
  float day = 0.30 + 0.16 * sin(time * 0.35 + p.x * 1.8 + p.y) + 0.34 * exp(-length(p - mouse) * 2.6) * mouse_on;
  day = mix(day, 1.18, h) * sun;
  g = g * (0.62 + 0.62 * wave) * day;
  g = mix(g, g * 0.42 + accent * 0.03, inlay * (1.0 - h));
  g += h * g * g * 0.55 + vec3(1.0, 0.92, 0.75) * h * 0.10 * smoothstep(0.55, 0.9, wave);
  if (desktop) { g += backdrop(p, 0.05) * g * 0.35; }

  // the lead between them, with a little light on its upper side
  float wide = 0.0095 * lead;
  float metal = max(1.0 - smoothstep(wide * 0.75, wide * 1.35, edge), 0.0);
  metal = max(metal, 1.0 - smoothstep(wide * 1.3, wide * 1.9, min(side, min(R1 - r, r - 0.42))));
  float bump = noise(p * 48.0) * 0.5 + 0.5 * smoothstep(wide * 1.4, 0.0, min(edge, side));
  vec3 iron = vec3(0.035, 0.037, 0.046) + vec3(0.11, 0.115, 0.135) * bump * (0.5 + 0.5 * p.y / max(r, 0.01));
  lay(o, mix(g, iron, metal), cover(d));
  // coloured light falls out of the picked one
  o.rgb += dye(v.y) * 0.24 * h * exp(-max(d, 0.0) * 19.0) * step(0.0, d) * o1 * sun * smoothstep(0.0, 0.14, side) * smoothstep(0.0, 0.25, v.x) * step(0.5, r);

  vec3 k = vec3(0.045, 0.050, 0.070) * (0.8 + 0.5 * fbm(p * 5.0));
  float hoop = 1.0 - smoothstep(0.010, 0.014, abs(r - 0.402));
  k = mix(k, vec3(0.10, 0.105, 0.125) * (0.7 + 0.6 * p.y / 0.4), hoop);
  k = mix(k, gold, progress_arc(p, 0.402, 0.009));
  lay(o, k, cover(r - 0.415) * o1);
  return o;
}
