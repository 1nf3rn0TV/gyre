// Wax in a warm liquid. Where the field is high enough there is wax, and heat raises it.
float drift(vec2 p) {
  vec2 q = p * 1.0 + 0.35 * vec2(noise(p * 1.3 + time * 0.07), noise(p * 1.3 - time * 0.06 + 5.0));
  float a = noise(q * 2.6 + vec2(0.0, -time * 0.16));
  float b = noise(q * 4.6 + vec2(3.0, -time * 0.26));
  return a * 0.68 + b * 0.32;
}

vec3 wax(vec2 p, float depth) {
  vec3 c = mix(second, accent, clamp(0.5 - p.y * 0.42 + 0.25 * depth, 0.0, 1.0));
  return c * (0.62 + 0.55 * depth);
}

vec3 ground(vec2 p) {
  float r = length(p);
  vec3 c = liquid * (0.42 + 0.35 * exp(-r * 0.6)) + second * 0.05 * exp(-length(p - vec2(0.0, -1.6)) * 0.8);
  float f = drift(p * 0.55 + 7.0);
  float on = smoothstep(0.585, 0.625, f);
  float in_ = smoothstep(0.60, 0.80, f);
  c += wax(p * 0.6, in_) * 0.16 * smoothstep(0.42, 0.62, f);
  return mix(c, wax(p * 0.6, in_) * 0.50, on * 0.75);
}

float pocket(vec2 p) {
  Slice s = slice_at(p, (1.0 - open) * 1.5);
  float R1 = mix(0.5, 1.0, open) + 0.055 * s.heat;
  float da = 0.013 - (0.5 * s.width - abs(s.angle)) * s.r;
  float dr = abs(s.r - 0.5 * (0.445 + R1)) - 0.5 * (R1 - 0.445);
  float k = 0.10; float m = max(k - abs(da - dr), 0.0) / k;
  return max(da, dr) + m * m * k * 0.25;
}

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p);
  if (r > 1.6) { return o; }
  float o1 = clamp(open, 0.0, 1.0);
  float px = 1.0 / radius;
  Slice s = slice_at(p, (1.0 - open) * 1.5);
  float h = s.heat;
  float d = pocket(p);
  float R = mix(0.5, 1.0, open);
  lay(o, liquid * 0.10, (desktop ? 0.70 : 0.55) * exp(-max(r - R, 0.0) * 7.0) * o1);

  // the liquid, lit from inside
  float b = clamp(-d * 9.0, 0.0, 1.0);
  vec3 c = mix(liquid * 0.55, liquid * 1.25, b) + second * 0.07 * (1.0 - r);
  if (desktop) { c = mix(c, backdrop(p, 0.08), 0.16); }
  // the wax bends towards the pointer, and rises in the picked slice
  float n1 = mod(s.id + count, count) * 3.1;
  float f = drift(p + n1) + 0.10 * exp(-length(p - mouse) * 5.0) * mouse_on;
  float level = mix(0.60 / max(blobs, 0.4) * 0.5 + 0.30, 0.10, smoothstep(0.0, 1.0, h));
  float e = 0.012;
  float gx = drift(p + n1 + vec2(e, 0.0)) - drift(p + n1 - vec2(e, 0.0));
  float gy = drift(p + n1 + vec2(0.0, e)) - drift(p + n1 - vec2(0.0, e));
  float up = clamp((f - level) * 4.6, 0.0, 1.0);
  c += accent * 0.26 * smoothstep(level - 0.16, level, f) * (1.0 - smoothstep(level, level + 0.03, f));
  vec3 w = wax(p, sqrt(up));
  // a soft light on the upper side of every blob
  vec2 n = -vec2(gx, gy) * 9.0;
  w += vec3(1.0, 0.86, 0.72) * 0.26 * shine * pow(clamp(dot(normalize(vec3(n, 0.9)), normalize(vec3(-0.45, 0.75, 0.6))), 0.0, 1.0), 7.0);
  c = mix(c, w, smoothstep(level - 0.012, level + 0.016, f));
  // darker behind the text, unless this one is picked
  vec2 t = vec2(sin(s.id * s.width), cos(s.id * s.width)) * 0.725;
  float lw = label_half(s.id);
  if (lw > 0.0) { c *= 1.0 - 0.46 * (1.0 - h) * exp(-length(max(abs(p - t) - vec2(lw, 0.015), vec2(0.0))) * 13.0); }

  // thick glass around the pocket
  float rim = exp(d * 30.0) * step(d, 0.0);
  c += rim * mix(second, vec3(1.0, 0.85, 0.8), 0.45) * (0.16 + 0.36 * clamp(p.y / max(r, 0.01), 0.0, 1.0) + 0.34 * h) * shine;
  c += smoothstep(2.0 * px, 0.5 * px, abs(d + 0.022)) * 0.10 * shine;
  lay(o, c, cover(d));
  o.rgb += accent * 0.28 * h * exp(-max(d, 0.0) * 17.0) * step(0.0, d) * o1 * smoothstep(0.0, 0.13, (0.5 * s.width - abs(s.angle)) * r) * step(0.5, r);

  lay(o, mix(liquid * 0.36, liquid * 0.62, smoothstep(-0.4, 0.4, p.y)), 0.95 * cover(r - 0.405) * o1);
  o.rgb += second * 0.22 * smoothstep(2.4 * px, 0.6 * px, abs(r - 0.402)) * o1;
  lay(o, mix(accent, vec3(1.0, 0.9, 0.7), 0.2), progress_arc(p, 0.378, 0.013));
  return o;
}
