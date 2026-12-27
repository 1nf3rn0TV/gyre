// Paper. There is no light source to see, only edges and the shadows they throw.
const vec2 SUN = vec2(-0.55, 0.83);

float fibre(vec2 p) { return 0.965 + 0.05 * noise(p * vec2(150.0, 60.0)) + 0.03 * noise(p * 14.0); }

// How high the hills of the background are here.
float hills(vec2 p) {
  return length(p) * 0.62 + 0.42 * (fbm(p * 0.85 + vec2(time * 0.012, 4.0)) - 0.5) + 0.05 * sin(atan(p.x, p.y) * 5.0 + time * 0.10);
}

vec3 ground(vec2 p) {
  vec3 c = back * 1.02;
  for (int i = 0; i < 5; i++) {
    float k = float(i);
    float at = 0.62 + 0.20 * k;
    // every sheet has a hole. Inside the hole is the sheet below, in the shadow of the edge
    float here = hills(p) - at;
    float above = hills(p + SUN * 0.055 * height) - at;
    float on = smoothstep(0.0, 0.006, here);
    float shade = (1.0 - on) * smoothstep(-0.055, 0.045, above);
    c *= 1.0 - 0.20 * shade;
    vec3 sheet = mix(back, second, 0.13 + 0.16 * k) * (1.0 - 0.035 * k);
    c = mix(c, sheet + 0.05 * smoothstep(0.016, 0.0, here) * on, on);
  }
  return c * fibre(p);
}

float leaf(vec2 p) {
  Slice s = slice_at(p, (1.0 - open) * 0.8);
  float n = mod(s.id + count, count);
  float lift = 0.055 * s.heat;
  float w = s.angle / s.width;
  // each sheet ends in a soft bow, cut by hand
  float R1 = mix(0.5, 1.0, open) + lift - 0.16 * w * w + 0.006 * sin(s.angle * 31.0 + n * 4.0);
  float side = 0.010 - (0.5 * s.width - abs(s.angle)) * s.r + 0.003 * sin(s.r * 26.0 + n * 7.0);
  float dr = max(s.r - R1, 0.44 - s.r);
  float k = 0.045; float m = max(k - abs(side - dr), 0.0) / k;
  return max(side, dr) + m * m * k * 0.25;
}

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p);
  if (r > 1.6) { return o; }
  float o1 = clamp(open, 0.0, 1.0);
  Slice s = slice_at(p, (1.0 - open) * 0.8);
  float h = s.heat;
  float R = mix(0.5, 1.0, open);
  if (desktop) { lay(o, vec3(0.06, 0.05, 0.09), 0.42 * exp(-max(length(p + vec2(-0.03, 0.06)) - R, 0.0) * 8.0) * o1); }
  // the sheet that all of them lie on
  float base = r - R * 0.965 - 0.008 * sin(atan(p.x, p.y) * 9.0);
  vec3 under = mix(back, vec3(0.10, 0.09, 0.20), 0.62) * fibre(p + 2.0);
  lay(o, under, cover(base));

  // shadows of the sheets, longer for the lifted one
  Slice t = slice_at(p + SUN * 0.075 * height, (1.0 - open) * 0.8);
  float far = mix(0.022, 0.080, t.heat) * height;
  float sh = smoothstep(0.012 + 0.050 * t.heat, -0.030, leaf(p + SUN * far));
  lay(o, vec3(0.05, 0.04, 0.11), 0.50 * sh * cover(r - R - 0.10) * o1);

  float d = leaf(p);
  float at = count > 1.0 ? mod(s.id + count, count) / (count - 1.0) : 0.0;
  vec3 c = mix(first, second, at);
  c = mix(c, accent, smoothstep(0.0, 0.7, h));
  // a fold down the middle: one half looks a little darker
  c *= 1.0 - 0.055 * smoothstep(-0.004, 0.004, s.angle * r) * (1.0 - h * 0.6);
  c *= fibre(p * 1.3 + mod(s.id + count, count));
  // the cut edge is white on the side the light comes from
  float e = smoothstep(0.013, 0.003, abs(d + 0.005));
  float n = leaf(p + SUN * 0.01) - leaf(p - SUN * 0.01);
  c += e * (0.20 * max(n, 0.0) * 50.0 * 0.6 - 0.05 * max(-n, 0.0) * 50.0);
  lay(o, c, cover(d));

  // the round sheet in the middle lies on top of everything
  float mid = 0.415 + 0.004 * sin(atan(p.x, p.y) * 13.0);
  lay(o, vec3(0.05, 0.04, 0.11), 0.42 * smoothstep(0.045, -0.02, length(p + SUN * 0.030 * height) - mid) * o1);
  vec3 k = mix(accent, back, 0.10) * fibre(p * 0.9 + 5.0) + 0.05 * smoothstep(0.012, 0.0, mid - r);
  k = mix(k, second, progress_arc(p, 0.375, 0.013));
  lay(o, k, cover(r - mid) * o1);
  return o;
}
