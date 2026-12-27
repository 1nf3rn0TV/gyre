
// The outer ring: the skin draws its own wheel again, bent into a fan beside one slice.
vec4 gy_ring(vec2 p) {
  float r = length(p); float w = TAU / gy_fan.y;
  if (gy_fan.w < 0.02 || r < 1.0 || r > 1.95) { return vec4(0.0); }
  vec2 q = gy_bend(p); float k = length(q);
  float t = gy_b + gy_shape.x * (min(k, 1.05) - 0.7) + (1.0 - gy_fan.w) * gy_shape.y;
  // past its ends the ring fades out along its last edge, so shadows and light do not stop at a line
  float over = max(t - (gy_fan.z - 0.5) * w, 0.0) - max(-0.5 * w - t, 0.0);
  float past = abs(over) * k;
  if (past > 0.16) { return vec4(0.0); }
  gy_b -= over; q = vec2(sin(gy_b), cos(gy_b)) * k;
  float n = count; float o = open; float g = progress; vec2 m = mouse; float b = gy_b;
  mouse = gy_bend(mouse); gy_b = b; count = gy_fan.y; open = gy_fan.w; progress = 0.0; on_ring = true;
  vec4 c = wheel(q);
  on_ring = false; count = n; open = o; progress = g; mouse = m;
  return c * pow(1.0 - past / 0.16, 3.0) * smoothstep(0.415, 0.45, k) * (1.0 - smoothstep(1.66, 1.95, r));
}
vec4 gy_shade(vec2 p) {
  // a closed wheel is not drawn at all, so the background can be drawn alone
  vec4 w = vec4(0.0); if (gy_wheel.z > 0.0) { w = wheel(p); }
  if (gy_fan.w > 0.0) { vec4 s = gy_ring(p); w = w * (1.0 - clamp(s.a, 0.0, 1.0)) + s; }
  if (gy_misc.y < 0.5) { return w; }
  vec3 g = backdrop(p, 0.0);
  return vec4(g * (1.0 - clamp(w.a, 0.0, 1.0)) + w.rgb, 1.0);
}
void main() {
  on_ring = false; gy_b = 0.0; radius = gy_wheel.x; time = gy_wheel.y; open = gy_wheel.z; count = gy_wheel.w;
  mouse = gy_mouse.xy; mouse_on = gy_mouse.z; progress = gy_mouse.w; desktop = gy_misc.x > 0.5;
  /*VARS*/
  vec2 f = gl_FragCoord.xy; vec2 p = vec2(f.x - gy_view.x, gy_view.y - f.y) / radius;
  float box = gy_misc.z; float a = 1.0; vec4 c = vec4(0.0);
  if (box > 0.0) {
    vec2 q = abs(f - gy_view.xy) - box * 0.52;
    a = clamp(0.5 - (length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - box * 0.48), 0.0, 1.0);
    if (a > 0.0) {
      for (int i = 0; i < 9; i++) { c += gy_shade(p + (vec2(float(i % 3), float(i / 3)) - 1.0) / (3.0 * radius)); }
      c /= 9.0;
    }
  } else {
    float r = length(p);
    if (gy_misc.y < 0.5) { float e = 0.5 * min(gy_view.z, gy_view.w) / radius; a = 1.0 - smoothstep(e * 0.80, e * 0.985, r); }
    else { a = smoothstep(0.0, 0.4, gy_misc.w - r); }
    if (a > 0.0) { c = gy_shade(p); }
  }
  c.rgb += (hash(f + fract(time) * 61.0) - 0.5) * 0.007 * min(1.0, c.a * 8.0);
  gy_out = clamp(vec4(max(c.rgb, vec3(0.0)), clamp(c.a, 0.0, 1.0)) * a, vec4(0.0), vec4(1.0));
}
