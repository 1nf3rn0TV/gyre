// A radar tube. The beam goes round, and everything it passes glows and slowly fades.
float after(vec2 p) {
  float a = mod(time * 0.75 - atan(p.x, p.y), TAU) / TAU;
  return exp(-a * 4.6) + 0.9 * smoothstep(0.012, 0.0, a);
}

// Thin light lines: rings every quarter, spokes every thirty degrees.
float net(vec2 p, float px) {
  float r = length(p);
  float ring = abs(fract(r * 4.0 + 0.5) - 0.5) / 4.0;
  float a = atan(p.x, p.y);
  float spoke = abs(fract(a * 12.0 / TAU + 0.5) - 0.5) * TAU / 12.0 * r;
  float v = smoothstep(1.8 * px, 0.3 * px, ring) + 0.6 * smoothstep(1.8 * px, 0.3 * px, spoke);
  return v;
}

vec3 tube(vec3 c, vec2 p) {
  if (lines) { c *= 0.90 + 0.10 * sin(p.y * radius * 2.1); }
  return c;
}

vec3 ground(vec2 p) {
  float r = length(p);
  float px = 1.0 / radius;
  float b = after(p) * beam;
  vec3 c = accent * (0.030 + 0.030 * exp(-r * 0.6));
  c += accent * net(p * 0.5, px * 0.5) * (0.055 + 0.16 * b) * grid * exp(-r * 0.25);
  c += accent * 0.12 * b * exp(-r * 0.55);
  // echoes: a few places light up when the beam meets them
  for (int i = 0; i < 6; i++) {
    float k = float(i);
    float t = hash(vec2(k, 3.7)) * TAU;
    vec2 q = vec2(sin(t), cos(t)) * (1.25 + 0.95 * hash(vec2(k, 8.1)));
    c += accent * exp(-length(p - q) * 26.0) * after(q) * 0.9 * beam;
  }
  return tube(c, p);
}

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p);
  if (r > 1.6) { return o; }
  float px = 1.0 / radius;
  float o1 = clamp(open, 0.0, 1.0);
  Slice s = slice_at(p, (1.0 - open) * 0.9);
  float h = s.heat;
  float R1 = mix(0.5, 1.0, open) + 0.05 * h;
  float gap = (0.5 * s.width - abs(s.angle)) * r;
  float d = max(max(r - R1, 0.43 - r), 0.014 - gap);
  float R = mix(0.5, 1.0, open);
  lay(o, vec3(0.0), 0.7 * exp(-max(r - R, 0.0) * 6.0) * o1);
  if (desktop) { lay(o, accent * 0.02, 0.86 * cover(r - R - 0.02) * o1); }

  float b = after(p) * beam;
  vec3 c = accent * (0.045 + 0.02 * noise(p * 90.0));
  c += accent * net(p, px) * (0.10 + 0.34 * b) * grid;
  c += accent * 0.26 * b;
  c += accent * 0.16 * exp(-length(p - mouse) * 4.5) * mouse_on;
  // the picked one is locked on: filled, with fine marching stripes
  float march = 0.5 + 0.5 * sin((p.x + p.y) * radius * 0.42 - time * 5.0);
  c = mix(c, accent * (0.80 + 0.12 * march) + 0.06, smoothstep(0.0, 0.9, h));
  float edge = smoothstep(1.9 * px, 0.4 * px, abs(d + 1.4 * px));
  c += accent * edge * (0.42 + 0.55 * b + 0.5 * h);
  lay(o, tube(c, p), cover(d));
  // light that spills out of the picked one
  o.rgb += accent * 0.32 * h * exp(-max(d, 0.0) * 20.0) * step(0.0, d) * o1 * smoothstep(0.0, 0.13, gap) * step(0.5, r);

  // the middle: a small scope of its own
  float m = smoothstep(1.8 * px, 0.4 * px, abs(r - 0.40));
  vec3 k = accent * (0.035 + 0.12 * b) + accent * 0.30 * m;
  lay(o, tube(k, p), 0.94 * cover(r - 0.402) * o1);
  lay(o, accent + 0.1, progress_arc(p, 0.385, 0.010));
  return o;
}
