// The entry point for web pages. There is no desktop to look through and no icon size: a page draws bigger and
// shrinks the picture. Both cost most of the time a browser needs to prepare a skin.
void main() {
  on_ring = false; gy_b = 0.0; radius = gy_wheel.x; time = gy_wheel.y; open = gy_wheel.z; count = gy_wheel.w;
  mouse = gy_mouse.xy; mouse_on = gy_mouse.z; progress = gy_mouse.w; desktop = false;
  /*VARS*/
  vec2 f = gl_FragCoord.xy; vec2 p = vec2(f.x - gy_view.x, gy_view.y - f.y) / radius;
  float a = smoothstep(0.0, 0.4, gy_misc.w - length(p)); vec3 c = vec3(0.0);
  if (a > 0.0) {
    c = ground(p);
    if (open > 0.0) { vec4 w = wheel(p); c = c * (1.0 - clamp(w.a, 0.0, 1.0)) + w.rgb; }
  }
  c += (hash(f + fract(time) * 61.0) - 0.5) * 0.007;
  gy_out = clamp(vec4(max(c, vec3(0.0)), 1.0) * a, vec4(0.0), vec4(1.0));
}
