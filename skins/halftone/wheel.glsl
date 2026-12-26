// The wheel is printed in dots that swell where you point.
const mat2 TILT = mat2(0.927, 0.375, -0.375, 0.927);

float cell() { return max(0.047, 5.2 / radius) * dot; }

// How big the dot at c should be, for the page (k = 0) and for the wheel (k = 1).
float swell(vec2 c, int k) {
  float r = length(c);
  if (k == 0) {
    return (0.40 + 0.22 * sin(r * 9.0 - time * 1.1 + 2.4 * fbm(c * 1.2 + time * 0.08))) * (1.0 - smoothstep(1.02, 1.9, r));
  }
  float spin = (1.0 - open) * 1.2;
  Slice s = slice_at(c, spin);
  float a = atan(c.x, c.y) + spin;
  float R1 = mix(0.5, 1.0, open) + 0.06 * s.heat;
  float band = smoothstep(0.40, 0.47, r) * (1.0 - smoothstep(R1 - 0.05, R1 + 0.02, r));
  float gap = smoothstep(0.012, 0.075, (0.5 * s.width - abs(s.angle)) * r);
  float wave = 0.66 + 0.26 * sin(r * 10.0 - time * 1.7 + a * 2.0) + 0.16 * sin(a * count * 0.5 + time * 0.8);
  // keep dots off the label
  float t = s.id * s.width;
  float half_w = label_half(s.id);
  vec2 q = abs(c - 0.72 * vec2(sin(t), cos(t))) - vec2(half_w + 0.012, 0.026);
  float clear = half_w > 0.0 ? smoothstep(0.0, 0.06, length(max(q, vec2(0.0)))) : 1.0;
  return band * gap * mix(wave * clear, 1.8, smoothstep(0.0, 1.0, s.heat));
}

float dots(vec2 p, int k) {
  float g = cell();
  float m = 9.0;
  vec2 i = floor(TILT * p / g);
  for (int y = 0; y < 3; y++) {
    for (int x = 0; x < 3; x++) {
      vec2 c = (i + vec2(float(x), float(y)) - 0.5) * g * TILT;
      float s = swell(c, k);
      m = min(m, s < 0.03 ? 9.0 : length(p - c) - s * g * 0.5);
    }
  }
  return m;
}

vec3 ground(vec2 p) { return mix(accent, ink, 0.88 * cover(dots(p, 0))); }

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p);
  if (r > 1.6) { return o; }
  float R = mix(0.5, 1.07, open);
  float o1 = clamp(open, 0.0, 1.0);
  if (desktop) { lay(o, vec3(0.0), 0.4 * exp(-max(length(p + vec2(0.0, 0.04)) - R, 0.0) * 9.0) * o1); }
  vec3 c = mix(accent, ink, cover(dots(p, 1)));
  c = mix(c, ink, progress_arc(p, 0.355, 0.017));
  lay(o, c, cover(r - R));
  return o;
}
