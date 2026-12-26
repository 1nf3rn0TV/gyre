// Curved blades of clear glass with a current of light running under them.
const float TWIST = 1.15;

float spiral(vec2 p, float k) {
  float r = length(p) + 1e-4;
  float s = atan(p.x, p.y) + 2.5 * log(r) - time * 0.14;
  vec2 q = vec2(cos(s), sin(s)) * (0.6 + 1.4 * log(1.0 + r));
  float f = fbm(q * k + time * 0.04);
  return f * 0.55 + 0.6 * fbm(q * k * 1.9 - f * 1.6 + 3.0);
}

vec3 ground(vec2 p) {
  float r = length(p);
  float v = smoothstep(0.38, 0.86, spiral(p, 1.7));
  vec3 c = mix(vec3(0.010, 0.010, 0.014) + accent * 0.016, pow(accent, vec3(1.35)) * 0.42, v * exp(-r * 0.40));
  return c + accent * 0.31 * pow(v, 4.0) * exp(-r * 0.85) * glow;
}

float turn(float r) { return (1.0 - open) * 1.7 + TWIST * (r - 0.7); }

// Distance to the nearest blade edge, negative inside.
float blade(vec2 p) {
  Slice s = slice_at(p, turn(length(p)));
  float r0 = 0.46;
  float r1 = mix(0.5, 1.0, open) + 0.065 * s.heat;
  float da = (abs(s.angle) - 0.5 * s.width) * s.r / sqrt(1.0 + TWIST * TWIST * s.r * s.r);
  float dr = abs(s.r - 0.5 * (r0 + r1)) - 0.5 * (r1 - r0);
  float k = 0.055;
  float m = max(k - abs(da - dr), 0.0) / k;
  return max(da, dr) + m * m * k * 0.25 + 0.012;
}

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p);
  if (r > 1.75) { return o; }
  Slice s = slice_at(p, turn(r));
  float h = s.heat;
  float px = 1.0 / radius;
  float e = 0.005;
  float d = blade(p);
  float o1 = clamp(open, 0.0, 1.0);
  vec2 n = vec2(blade(p + vec2(e, 0.0)) - blade(p - vec2(e, 0.0)), blade(p + vec2(0.0, e)) - blade(p - vec2(0.0, e)));
  n /= length(n) + 1e-5;

  // shadow around the whole wheel, then a frosted disc behind the centre text
  float gap = max(abs(length(p + vec2(0.0, 0.05)) - 0.73) - 0.27 * o1, 0.0);
  lay(o, vec3(0.0), (desktop ? 0.34 : 0.5) * exp(-gap * 8.0) * o1);
  if (desktop) { lay(o, backdrop(p, 0.09) * 0.34 + accent * 0.045, cover(r - 0.40) * o1); }

  // the glass: bent backdrop, tint, moving light
  float b = smoothstep(0.0, 0.09, -d);
  float rim = pow(1.0 - b, 1.7);
  vec3 c = backdrop(p - n * (1.0 - b) * (1.0 - b) * 0.2 * bend, 0.07);
  c = mix(c * 0.42, accent * 0.10 + 0.012, tint) + spiral(p * 1.15, 2.4) * accent * 0.10;
  vec2 ld = mouse - p;
  float q = length(ld);
  vec3 pale = mix(accent, vec3(1.0), 0.36);
  c += rim * (pale * 0.15 + pale * max(dot(n, ld / (q + 1e-4)), 0.0) * 1.25 * exp(-q * 1.25) * mouse_on * glow);
  c += accent * 0.55 * max(-dot(n, ld / (q + 1e-4)), 0.0) * smoothstep(0.0, 0.5, b) * (1.0 - b) * 0.5;

  // the picked blade fills with light
  float fl = smoothstep(0.25, 0.85, spiral(p * 1.2, 3.0));
  c = mix(c, mix(pow(accent, vec3(1.6)) * 0.50, accent, fl), h * (0.55 + 0.4 * b));
  c += h * rim * pale * 0.75 * glow;
  float line = 1.0 - smoothstep(0.4 * px, 2.2 * px, abs(d + 1.4 * px));
  c += line * (0.10 + 0.32 * max(n.y, 0.0) + 0.30 * h);
  lay(o, c, cover(d));

  // progress track and progress
  float track = 1.0 - smoothstep(-px, 1.5 * px, abs(r - 0.40) - 0.004);
  o.rgb += 0.10 * track * o1;
  lay(o, mix(accent, vec3(1.0), 0.08), progress_arc(p, 0.40, 0.012));
  return o;
}
