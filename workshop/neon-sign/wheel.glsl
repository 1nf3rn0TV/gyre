// Neon tubes in front of bricks. The light on the wall is the light of the tubes.
float buzz() { return flicker ? 0.94 + 0.06 * noise(vec2(time * 13.0, 2.0)) - 0.22 * step(0.985, noise(vec2(time * 3.1, 9.0))) : 1.0; }

vec3 bricks(vec2 p, vec3 light) {
  vec2 q = p * vec2(3.1, 7.4);
  float row = floor(q.y);
  q.x += 0.5 * mod(row, 2.0) + 0.07 * hash(vec2(row, 1.0));
  vec2 i = vec2(floor(q.x), row); vec2 f = fract(q);
  vec2 e = min(f, 1.0 - f) / vec2(3.1, 7.4) * 1.0;
  float inside = smoothstep(0.006, 0.020, min(e.x, e.y) + 0.006 * (noise(p * 40.0) - 0.5));
  float tone = 0.72 + 0.5 * hash(i) + 0.35 * (fbm(p * 9.0) - 0.5);
  // the upper edge of every brick catches a little more light
  float lip = smoothstep(0.035, 0.0, abs(e.y - 0.020)) * step(0.5, f.y);
  vec3 c = mix(wall * 0.42, wall * tone, inside) * (1.0 + 0.5 * lip * inside);
  return c * light;
}

vec3 ground(vec2 p) {
  float r = length(p);
  vec3 l = vec3(0.22) + (second * 0.75 * exp(-abs(r - 0.95) * 1.7) + accent * 1.1 * exp(-length(p - mouse * 0.95) * 1.5) * mouse_on) * glow * buzz();
  return bricks(p, l * exp(-max(r - 1.0, 0.0) * 0.35));
}

// Distance to the outline of a slice with round corners. Negative inside.
float sign_at(vec2 p) {
  Slice s = slice_at(p, 1.0 - open);
  float R1 = mix(0.5, 0.985, open) + 0.045 * s.heat;
  float da = 0.030 - (0.5 * s.width - abs(s.angle)) * s.r;
  float dr = abs(s.r - 0.5 * (0.475 + R1)) - 0.5 * (R1 - 0.475);
  float k = 0.07;
  float m = max(k - abs(da - dr), 0.0) / k;
  return max(da, dr) + m * m * k * 0.25;
}

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p);
  if (r > 1.75) { return o; }
  float o1 = clamp(open, 0.0, 1.0);
  Slice s = slice_at(p, 1.0 - open);
  float h = s.heat;
  float d = sign_at(p);
  float R = mix(0.5, 1.0, open);
  if (desktop) { lay(o, vec3(0.012, 0.008, 0.014), 0.80 * exp(-max(r - R, 0.0) * 4.5) * o1); }
  // a dark back plate, so the tubes and the text stand out
  lay(o, vec3(0.020, 0.012, 0.020) + backdrop(p, 0.05) * 0.16, 0.90 * cover(d - 0.012) * o1);
  // its shadow falls down on the wall
  float b = buzz();
  vec3 tube = mix(second * 0.62, accent, h);
  float t = abs(d + 0.012);
  float on = mix(0.34, 1.0, h) * mix(1.0, b, h);
  vec3 lit = tube * (exp(-t * 62.0) * 0.95 + exp(-t * 15.0) * 0.34 * (0.35 + 0.65 * h) + exp(-t * 7.0) * 0.18 * h * (1.0 - smoothstep(0.08, 0.42, t))) * glow * on;
  // no light crosses over into the next slice in one hard line
  lit *= mix(1.0, smoothstep(0.0, 0.14, (0.5 * s.width - abs(s.angle)) * r) * smoothstep(0.42, 0.50, r), smoothstep(0.0, 0.03, d));
  // the gas in the middle of the tube is almost white
  float core = smoothstep(0.0105, 0.0045, t);
  lit += mix(tube * 0.7, vec3(1.0, 0.94, 0.97), 0.25 + 0.65 * h) * core * mix(0.62, 1.0, h);
  // a clip of black glass where every tube ends
  float clip = smoothstep(0.012, 0.006, abs(s.angle) * r) * smoothstep(0.024, 0.016, t) * step(r, 0.6);
  lit *= (1.0 - 0.9 * clip) * o1;
  lit = 1.0 - exp(-lit * 1.25);
  o = vec4(o.rgb * (1.0 - lit) + lit, 1.0 - (1.0 - o.a) * (1.0 - max(lit.r, max(lit.g, lit.b))));

  // one ring around the middle fills up while Gyre works
  float q = abs(r - 0.405);
  float fill = progress_arc(p, 0.405, 0.0055);
  vec3 ring = accent * exp(-q * 70.0) * (0.10 + 0.75 * fill) + mix(accent * 0.30, vec3(1.0, 0.95, 0.97), fill) * smoothstep(0.0075, 0.0030, q) * (0.35 + 0.65 * fill);
  ring *= o1 * b;
  o = vec4(o.rgb * (1.0 - min(ring, vec3(1.0))) + ring, max(o.a, min(max(ring.r, max(ring.g, ring.b)), 1.0)));
  return o;
}
