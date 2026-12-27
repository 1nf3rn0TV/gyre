
// The outer ring: the skin draws its own wheel again, bent into a fan beside one slice. This finds the place in the
// wheel that is seen at p, and how much of it: 0 is nothing.
float gy_ring(vec2 p, out vec2 q) {
  float r = length(p); float w = TAU / gy_fan.y; q = p;
  if (r < 1.0 || r > 1.95) { return 0.0; }
  q = gy_bend(p); float k = length(q);
  float t = gy_b + gy_shape.x * (min(k, 1.05) - 0.7) + (1.0 - gy_fan.w) * gy_shape.y;
  // past its ends the ring fades out along its last edge, so shadows and light do not stop at a line
  float over = max(t - (gy_fan.z - 0.5) * w, 0.0) - max(-0.5 * w - t, 0.0);
  float past = abs(over) * k;
  if (past > 0.16) { return 0.0; }
  gy_b -= over; q = vec2(sin(gy_b), cos(gy_b)) * k;
  return pow(1.0 - past / 0.16, 3.0) * smoothstep(0.415, 0.45, k) * (1.0 - smoothstep(1.66, 1.95, r));
}
// Everything at p. The wheel and its ring take turns in one loop, so the compiler meets the skin's code only once:
// written out for each it took four times as long to compile.
vec4 gy_shade(vec2 p) {
  vec4 w = vec4(0.0);
  float n = count; float o = open; float g = progress; vec2 m = mouse;
  for (int i = 0; i < 2; i++) {
    vec2 q = p; float keep = 1.0;
    if (i == 0) {
      // a closed wheel is not drawn at all, so the background can be drawn alone
      if (gy_wheel.z <= 0.0) { keep = 0.0; }
    } else {
      keep = 0.0;
      if (gy_fan.w >= 0.02) { keep = gy_ring(p, q); }
      if (keep > 0.0) {
        float b = gy_b; mouse = gy_bend(m); gy_b = b;
        count = gy_fan.y; open = gy_fan.w; progress = 0.0; on_ring = true;
      }
    }
    if (keep > 0.0) { vec4 c = wheel(q) * keep; w = w * (1.0 - clamp(c.a, 0.0, 1.0)) + c; }
  }
  on_ring = false; count = n; open = o; progress = g; mouse = m;
  if (gy_misc.y < 0.5) { return w; }
  vec3 b = backdrop(p, 0.0);
  return vec4(b * (1.0 - clamp(w.a, 0.0, 1.0)) + w.rgb, 1.0);
}
void main() {
  on_ring = false; gy_b = 0.0; radius = gy_wheel.x; time = gy_wheel.y; open = gy_wheel.z; count = gy_wheel.w;
  mouse = gy_mouse.xy; mouse_on = gy_mouse.z; progress = gy_mouse.w; desktop = gy_misc.x > 0.5;
  /*VARS*/
  vec2 f = gl_FragCoord.xy; vec2 p = vec2(f.x - gy_view.x, gy_view.y - f.y) / radius;
  float box = gy_misc.z; float a = 1.0; vec4 c = vec4(0.0);
  int n = 1; float step = 0.0;
  if (box > 0.0) {
    // small pictures: nine looks at every pixel, inside a square with round corners
    vec2 q = abs(f - gy_view.xy) - box * 0.52;
    a = clamp(0.5 - (length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - box * 0.48), 0.0, 1.0);
    n = 9; step = 1.0 / (3.0 * radius);
  } else {
    float r = length(p);
    if (gy_misc.y < 0.5) { float e = 0.5 * min(gy_view.z, gy_view.w) / radius; a = 1.0 - smoothstep(e * 0.80, e * 0.985, r); }
    else { a = smoothstep(0.0, 0.4, gy_misc.w - r); }
  }
  if (a > 0.0) {
    for (int i = 0; i < n; i++) { c += gy_shade(p + (vec2(float(i % 3), float(i / 3)) - 1.0) * step); }
    c /= float(n);
  }
  c.rgb += (hash(f + fract(time) * 61.0) - 0.5) * 0.007 * min(1.0, c.a * 8.0);
  gy_out = clamp(vec4(max(c.rgb, vec3(0.0)), clamp(c.a, 0.0, 1.0)) * a, vec4(0.0), vec4(1.0));
}
