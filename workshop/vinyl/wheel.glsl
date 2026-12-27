// A record. The tracks are slices, and light lies across the grooves the way it does on a real one.
vec3 ground(vec2 p) {
  float r = length(p);
  // the deck: brushed, with a soft light from above
  float brush = noise(vec2(p.x * 3.0 + p.y * 0.4, p.y * 160.0)) - 0.5;
  vec3 c = deck * (0.62 + 0.55 * exp(-length(p - vec2(-0.9, 1.1)) * 0.75)) + deck * brush * 0.07;
  // the platter's edge, with its row of dots
  float a = atan(p.x, p.y) + time * 0.22;
  float ring = exp(-abs(r - 1.62) * 26.0);
  vec2 q = vec2((fract(a * 96.0 / TAU) - 0.5) * TAU / 96.0 * r, r - 1.62);
  c += mix(deck, vec3(1.0), 0.5) * (0.10 * ring + 0.34 * smoothstep(0.020, 0.008, length(q)));
  return c;
}

float sheen(float a, float at, float k) { return pow(abs(cos(a - at)), k); }

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p);
  if (r > 1.6) { return o; }
  float o1 = clamp(open, 0.0, 1.0);
  Slice s = slice_at(p, (1.0 - open) * 2.4);
  float h = s.heat;
  float R1 = mix(0.5, 1.0, open) + 0.055 * h;
  float gap = (0.5 * s.width - abs(s.angle)) * r;
  float d = max(max(r - R1, 0.425 - r), 0.007 - gap);
  lay(o, vec3(0.0), 0.62 * exp(-max(length(p + vec2(0.0, 0.05)) - mix(0.5, 1.0, open), 0.0) * 7.5) * o1);
  lay(o, record * 0.45, cover(r - R1 + 0.004) * step(0.40, r));

  // grooves, louder and quieter from one track to the next
  float a = atan(p.x, p.y);
  float loud = noise(vec2(r * 34.0, mod(s.id + count, count) * 5.3 + 2.0));
  float line = 0.5 + 0.5 * sin(r * radius * 1.95);
  float cut = (0.35 + 0.65 * loud) * grooves;
  vec3 body = mix(record + 0.012, accent * 0.86, h);
  vec3 c = body * (1.0 - 0.34 * line * cut) + 0.012 * line * cut;

  // two bands of light, and one that follows the pointer
  float wob = 0.10 * sin(time * 0.5) + 0.02 * sin(r * 40.0 + time);
  float l = 0.95 * sheen(a, 0.72 + wob, 22.0) + 0.50 * sheen(a, 2.05 - wob, 50.0) + 0.24 * sheen(a, 0.95 + wob, 4.0);
  float m = max(cos(a - atan(mouse.x, mouse.y)), 0.0);
  l += (0.30 * pow(m, 40.0) + 0.10 * pow(m, 6.0)) * mouse_on;
  l *= (0.30 + 0.80 * line * (0.25 + 0.75 * loud)) * shine;
  c += l * mix(mix(vec3(0.62, 0.70, 0.82), accent, 0.18), vec3(1.0, 0.9, 0.8), h) * mix(0.62, 0.42, h);

  // smooth vinyl where the text is
  vec2 t = vec2(sin(s.id * s.width), cos(s.id * s.width)) * 0.72;
  float w = label_half(s.id);
  float quiet = w > 0.0 ? exp(-max(length(max(abs(p - t) - vec2(w, 0.02), vec2(0.0))), 0.0) * 22.0) : 0.0;
  c = mix(c, body * 0.92, 0.80 * quiet);
  c += (0.10 + 0.30 * h) * smoothstep(0.016, 0.0, abs(r - R1 + 0.010));
  lay(o, c, cover(d));

  // the paper label in the middle
  float L = 0.405;
  vec3 k = accent * (0.93 + 0.07 * noise(p * 60.0)) + 0.05 * exp(-length(p - vec2(-0.2, 0.28)) * 4.0);
  k = mix(k, accent * 0.55, 0.55 * (1.0 - smoothstep(0.003, 0.008, abs(r - 0.372))));
  k = mix(k, record, progress_arc(p, 0.372, 0.011));
  lay(o, k, cover(r - L) * o1);
  return o;
}
