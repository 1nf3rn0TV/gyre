// A black disc. There are no drawn slices: the light itself is the selection.
vec3 ground(vec2 p) {
  float v = fbm(p * 0.7 + time * 0.015);
  float r = length(p);
  vec3 c = vec3(0.017, 0.017, 0.023) + vec3(0.040, 0.040, 0.056) * v * exp(-r * 0.25);
  vec2 q = p * 13.0;
  vec2 i = floor(q);
  vec2 f = fract(q) - 0.5;
  float s = hash(i + 3.1);
  float t = 0.6 + 0.4 * sin(time * (0.5 + s) + s * 40.0);
  vec2 o = (vec2(hash(i + 1.7), hash(i + 9.2)) - 0.5) * 0.7;
  return c + step(0.93, s) * (1.0 - smoothstep(0.0, 0.055, length(f - o))) * t * (s - 0.92) * 7.0;
}

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p) + 1e-4;
  float px = 1.0 / radius;
  float R = mix(0.55, 0.955, open);
  float o1 = clamp(open, 0.0, 1.0);
  float x = max(r - R, 0.0);
  if (desktop) { lay(o, vec3(0.0), 0.93 * exp(-x * 2.6) * o1); }

  Slice s = slice_at(p, 0.0);
  float l = abs(s.angle);
  float win = s.heat * (1.0 - smoothstep(0.12 * s.width, 0.5 * s.width, l));
  vec2 dir = p / r;
  float n1 = fbm(dir * 2.6 + vec2(r * 0.8 - time * 0.09, time * 0.05));
  float n2 = fbm(dir * 8.0 + vec2(time * 0.06, -r * 1.1 + time * 0.04));
  float n3 = noise(dir * 34.0 + vec2(-r * 2.0, time * 0.1));
  float ray = smoothstep(0.28, 0.80, n1 * 0.62 + n2 * 0.42) * (0.72 + 0.45 * n3);
  float cor = exp(-x * mix(6.2, 2.5, win)) * (0.22 + 1.05 * ray) * (0.62 + 1.25 * win);
  vec3 lit = corona * cor * 1.15 * flare;
  lit += accent * exp(-x * mix(34.0, 15.0, win)) * (0.16 + 1.7 * win) * smoothstep(0.3, 0.75, n2) * flare;
  float q = length(p - normalize(mouse + 1e-4) * R);
  lit += vec3(1.0, 0.97, 0.94) * mouse_on * (exp(-q * q * 1100.0) * 2.2 + exp(-q * 9.0) * 0.55);
  lit += vec3(0.95, 0.97, 1.0) * exp(-abs(r - R) * 150.0) * (0.55 + 0.9 * win);
  lit = (1.0 - exp(-lit * 1.35)) * o1;
  float la = max(lit.r, max(lit.g, lit.b));
  o = vec4(o.rgb * (1.0 - lit) + lit, 1.0 - (1.0 - o.a) * (1.0 - la));

  vec3 k = vec3(0.013, 0.013, 0.017) + vec3(0.060, 0.062, 0.075) * exp(-length(p - mouse) * 2.3) * mouse_on;
  k += vec3(0.16, 0.165, 0.19) * win * smoothstep(0.42, R, r) * (1.0 - smoothstep(0.2 * s.width, 0.5 * s.width, l));
  float tick = 1.0 - smoothstep(0.2 * px, 1.4 * px, (0.5 * s.width - l) * r);
  tick *= smoothstep(0.835, 0.85, r) * (1.0 - smoothstep(0.89, 0.905, r));
  k += tick * (on_ring ? 0.0 : 0.34) * o1;
  k += lit * exp(-max(R - r, 0.0) * 62.0) * 0.55;
  k = mix(k, vec3(1.0), progress_arc(p, 0.40, 0.009));
  lay(o, k, cover(r - R));
  return o;
}
