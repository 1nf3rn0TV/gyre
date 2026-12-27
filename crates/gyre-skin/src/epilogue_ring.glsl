// The outer ring alone, for web pages: they lay it over a finished wheel. A page needs it only once someone rests on a
// slice with more choices, so it is a program of its own and the wheel is ready sooner.
void main() {
  gy_b = 0.0; radius = gy_wheel.x; time = gy_wheel.y; mouse_on = gy_mouse.z; desktop = false;
  /*VARS*/
  vec2 f = gl_FragCoord.xy; vec2 p = vec2(f.x - gy_view.x, gy_view.y - f.y) / radius;
  vec2 q = p; vec4 c = vec4(0.0); float keep = gy_ring(p, q);
  if (keep > 0.0) {
    float b = gy_b; mouse = gy_bend(gy_mouse.xy); gy_b = b;
    count = gy_fan.y; open = gy_fan.w; progress = 0.0; on_ring = true;
    c = wheel(q) * keep;
  }
  gy_out = clamp(c, vec4(0.0), vec4(1.0));
}
