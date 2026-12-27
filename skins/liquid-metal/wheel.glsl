// Droplets of mercury on one ring, pulled together by the cursor.
vec3 ground(vec2 p) {
  float v = fbm(p * 0.55 + vec2(time * 0.03, 0.0));
  float s = smoothstep(-1.6, 1.6, p.y + 0.5 * v);
  return mix(vec3(0.665, 0.685, 0.71), vec3(0.895, 0.91, 0.925), s) * accent - 0.015 * length(p);
}

float smin(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.0) / k;
  return min(a, b) - h * h * k * 0.25;
}

float body(vec2 p) {
  float o = clamp(open, 0.0, 1.2);
  float ring = 0.70 * o;
  float sz = count < 7.0 ? 0.225 : (count < 9.0 ? 0.192 : 0.150);
  float x = length(p) - ring;
  // on the outer ring the drops sit closer and flatter, so they get a thicker band to carry the words
  if (on_ring) { sz = 0.236; }
  float d = sqrt(x * x + 0.0022) - (on_ring ? 0.178 : 0.058) * o;
  for (int i = 0; i < 12; i++) {
    if (float(i) < count) {
      float h = heat(float(i));
      float a = TAU * float(i) / count + (1.0 - o) * 1.5;
      vec2 c = (ring + 0.035 * h) * vec2(sin(a), cos(a));
      c += 0.010 * vec2(sin(time * 1.1 + float(i) * 2.0), cos(time * 0.9 + float(i) * 1.7));
      d = smin(d, length(p - c) - (sz + 0.034 * h), 0.13);
    }
  }
  vec2 m = mouse * min(1.0, 1.12 / (length(mouse) + 1e-4));
  // the drop under the pointer only comes out once it leaves the text in the middle
  float out_there = smoothstep(0.32, 0.56, length(m)) * mouse_on;
  return smin(d, length(p - m) - 0.062 * out_there * stretch + 0.3 * (1.0 - out_there), 0.20 * max(stretch, 0.05));
}

// A studio with a dark horizon and two lamps, seen in the metal.
float studio(vec3 v, vec2 p) {
  float y = v.y + 0.10 * (noise(vec2(v.x * 2.2 + time * 0.12, p.x * 2.0 + p.y)) - 0.5);
  float c = mix(0.10, 0.62, smoothstep(-1.0, -0.52, y));
  c = mix(c, 0.045, smoothstep(-0.60, -0.47, y));
  c = mix(c, 0.95, smoothstep(-0.42, -0.12, y));
  c = mix(c, 0.30, smoothstep(0.40, 0.58, y) * (1.0 - smoothstep(0.74, 0.92, y)) * 0.85);
  c += 0.55 * (1.0 - smoothstep(0.02, 0.10, abs(v.x - 0.62))) * smoothstep(-0.3, 0.2, y);
  return c;
}

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p);
  if (r > 1.7) { return o; }
  float d = body(p);
  float e = 0.006;
  float o1 = clamp(open, 0.0, 1.0);
  vec2 n = vec2(body(p + vec2(e, 0.0)) - body(p - vec2(e, 0.0)), body(p + vec2(0.0, e)) - body(p - vec2(0.0, e))) / (2.0 * e);
  n /= max(1.0, length(n));
  lay(o, vec3(0.0), 0.46 * exp(-max(body(p + vec2(0.0, 0.07)), 0.0) * 10.0) * o1);
  if (desktop) { lay(o, backdrop(p, 0.09) * 0.30 + 0.63 * accent, cover(r - 0.42) * o1); }

  float t = clamp(-d / 0.135, 0.0, 1.0);
  vec2 nt = n * (1.0 - t);
  float z = sqrt(max(0.0, 1.0 - dot(nt, nt)));
  vec3 N = vec3(nt, z);
  vec3 V = reflect(vec3(0.0, 0.0, -1.0), N);
  float env = studio(V, p);
  vec3 c = env * accent;
  if (desktop) { c = mix(c, backdrop(p + N.xy * 0.7, 0.05) * 1.15, 0.26); }

  Slice s = slice_at(p, 0.0);
  float a = s.id * s.width;
  float h = s.heat * (1.0 - smoothstep(0.165, 0.262, length(p - (0.70 + 0.035 * s.heat) * vec2(sin(a), cos(a)))));
  c = mix(c, pow(c, vec3(5.0)) * 0.16 + pow(1.0 - z, 2.0) * env * 0.95 + picked, h);
  vec3 L = normalize(vec3(mouse - p, 0.55));
  c += pow(max(dot(V, L), 0.0), 36.0) * 0.42 * mouse_on;
  c *= mix(0.70, 1.0, smoothstep(0.0, 0.10, t));
  lay(o, c, cover(d));
  lay(o, vec3(0.07, 0.075, 0.08), progress_arc(p, 0.37, 0.011));
  return o;
}
