
vec4 gy_shade(vec2 p) {
  // a closed wheel is not drawn at all, so the background can be drawn alone
  vec4 w = vec4(0.0); if (gy_wheel.z > 0.0) { w = wheel(p); }
  if (gy_misc.y < 0.5) { return w; }
  vec3 g = backdrop(p, 0.0);
  return vec4(g * (1.0 - clamp(w.a, 0.0, 1.0)) + w.rgb, 1.0);
}
void main() {
  radius = gy_wheel.x; time = gy_wheel.y; open = gy_wheel.z; count = gy_wheel.w;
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
