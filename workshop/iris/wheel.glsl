// Fibres run from the pupil outwards, over and under each other. Angles become places on a circle, so there is no seam.
float strands(vec2 p, float k, float seed) {
  float r = length(p) + 1e-4;
  float a = 0.10 * (fbm(p * 3.4 + seed) - 0.5);
  vec2 u = mat2(cos(a), sin(a), -sin(a), cos(a)) * p / r;
  return noise(u * k + vec2(seed, r * 1.7 + seed));
}

float weave(vec2 p) {
  float a = strands(p, 15.0, 1.0);
  float b = strands(p, 31.0, 7.0);
  float c = strands(p, 58.0, 13.0);
  float v = a * 0.42 + b * 0.36 + c * 0.22;
  return pow(clamp((v - 0.26) * 2.0, 0.0, 1.0), 1.35);
}

vec3 ground(vec2 p) {
  float r = length(p);
  vec3 c = mix(rim * 0.55, rim * 0.30, smoothstep(0.6, 2.4, r));
  float f = weave(p * 0.52 + 0.001);
  return c + accent * f * 0.13 * exp(-r * 0.42) + inner * 0.03 * exp(-r * 1.3);
}

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p);
  if (r > 1.6) { return o; }
  float o1 = clamp(open, 0.0, 1.0);
  Slice s = slice_at(p, (1.0 - open) * 0.5);
  float h = s.heat;
  float R1 = mix(0.5, 1.0, open) + 0.045 * h;
  // the pupil breathes, and is not quite round
  float P = 0.418 + 0.006 * sin(time * 0.8) + 0.006 * noise(p / max(r, 0.01) * 5.0 + 3.0);
  float d = max(r - R1, 0.40 - r);
  lay(o, vec3(0.0), 0.62 * exp(-max(length(p + vec2(0.0, 0.04)) - mix(0.5, 1.0, open), 0.0) * 6.5) * o1);

  float k = clamp((r - P) / max(R1 - P, 0.05), 0.0, 1.0);
  float f = weave(p * fibres);
  // warm around the pupil, with a ragged edge, then the colour of the eye
  float rag = k + 0.22 * (strands(p, 9.0, 21.0) - 0.5);
  vec3 tone = mix(inner, accent, smoothstep(0.10, 0.52, rag));
  vec3 c = tone * (0.17 + 1.00 * f);
  c += mix(inner, vec3(1.0, 0.95, 0.85), 0.35) * pow(f, 3.0) * 0.30 * (1.0 - k);
  // rings where the muscle folds
  c *= 0.90 + 0.10 * sin(r * 46.0 + 5.0 * noise(p * 4.0));
  // every slice is a little apart from the next: a dark furrow
  float side = (0.5 * s.width - abs(s.angle)) * r;
  c *= mix(0.16, 1.0, smoothstep(0.004, 0.034, side));
  // light: the pointer, and the picked slice opens up
  c *= 1.0 + (0.9 * exp(-length(p - mouse) * 3.4) * mouse_on);
  c = mix(c, tone * (0.42 + 1.15 * f) + 0.05, 0.85 * h);
  // the dark ring around it all
  c = mix(c, rim * 0.6, smoothstep(0.80, 1.0, k + 0.05 * (f - 0.5)) * mix(0.92, 0.55, h));
  c *= smoothstep(-0.02, 0.10, r - P);
  // calm behind the text
  vec2 t = vec2(sin(s.id * s.width), cos(s.id * s.width)) * 0.735;
  float lw = label_half(s.id);
  if (lw > 0.0) { c *= 1.0 - mix(0.56, 0.38, h) * exp(-length(max(abs(p - t) - vec2(lw, 0.012), vec2(0.0))) * 15.0); }
  lay(o, c, cover(d));

  // the pupil
  lay(o, vec3(0.006, 0.010, 0.010), cover(r - P) * o1);
  // a window mirrored in the wet surface. It moves against the pointer
  if (!on_ring) {
    vec2 q = p - vec2(-0.225, 0.285) + mouse * 0.03 * mouse_on;
    q = mat2(0.96, 0.28, -0.28, 0.96) * q;
    vec2 a = abs(q) - vec2(0.072, 0.050);
    float win = 1.0 - smoothstep(0.0, 0.012, length(max(a, vec2(0.0))) + min(max(a.x, a.y), 0.0));
    win *= smoothstep(0.004, 0.012, abs(q.x)) * smoothstep(0.004, 0.012, abs(q.y));
    lay(o, vec3(0.93, 0.98, 1.0), 0.62 * win * (0.55 + 0.45 * smoothstep(-0.08, 0.08, q.y - q.x)) * gleam * o1);
    float bow = exp(-abs(length(p - vec2(0.0, -0.06)) - 0.86) * 24.0) * smoothstep(0.2, 0.95, -p.y / max(r, 0.01));
    o.rgb += vec3(0.8, 0.95, 0.95) * 0.10 * bow * gleam * o1 * cover(r - R1);
  }
  lay(o, inner * 1.05, progress_arc(p, 0.385, 0.011));
  return o;
}
