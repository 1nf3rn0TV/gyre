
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
  // the ground behind a window swells a little where the pointer is
  if (gy_shape.z > 0.0) { vec2 d = p - m; p -= d * 0.40 * gy_shape.z * exp(-dot(d, d) * 3.2); }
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
    a = clamp(0.5 - (length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - box * 0.48), 0.0, 1.0) * (1.0 - gy_misc.w);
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
