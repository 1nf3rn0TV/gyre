#version 450
precision highp float;
layout(location = 0) out vec4 gy_out;
layout(set = 0, binding = 0, std140) uniform GyreFrame {
  vec4 gy_view;
  vec4 gy_wheel;
  vec4 gy_mouse;
  vec4 gy_misc;
  vec4 gy_slice[12];
  vec4 gy_var[16];
};
#define TAU 6.2831853
float time; float open; float count; float radius; float progress; float mouse_on; vec2 mouse; bool desktop;
struct Slice { float id; float angle; float width; float heat; float r; };
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
  vec2 i = floor(p); vec2 f = fract(p); f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
float fbm(vec2 p) {
  float s = 0.0; float a = 0.5;
  for (int i = 0; i < 4; i++) { s += a * noise(p); p = mat2(1.6, 1.2, -1.2, 1.6) * p + 7.3; a *= 0.5; }
  return s;
}
float heat(float i) { return gy_slice[int(mod(i + 0.5, count))].x; }
float label_half(float i) { return gy_slice[int(mod(i + 0.5, count))].y; }
float cover(float d) { return clamp(0.5 - d * radius * 0.7, 0.0, 1.0); }
void lay(inout vec4 o, vec3 c, float a) { o = o * (1.0 - a) + vec4(c * a, a); }
float progress_arc(vec2 p, float r, float w) {
  float a = mod(atan(p.x, p.y) + TAU, TAU) / TAU;
  return clamp(0.5 - (abs(length(p) - r) - w) * radius * 0.7, 0.0, 1.0) * step(a, progress) * step(0.001, progress);
}
Slice slice_at(vec2 p, float turn) {
  Slice s; s.r = length(p); s.width = TAU / count;
  float a = atan(p.x, p.y) + turn; s.id = floor(a / s.width + 0.5);
  s.angle = a - s.id * s.width; s.heat = heat(s.id); return s;
}
vec4 gy_desktop(vec2 uv, float lod) { return vec4(uv, lod, 1.0); }
vec3 gy_screen(vec2 p, float blur) {
  vec2 u = vec2(gy_view.x + p.x * radius, gy_view.y - p.y * radius) / gy_view.zw;
  if (blur < 0.002) { return gy_desktop(u, 0.0).rgb; }
  float q = blur * radius; float l = max(0.0, log2(q * 0.7)); vec3 c = vec3(0.0);
  for (int i = 0; i < 12; i++) {
    float a = float(i) * 2.39996;
    c += gy_desktop(u + vec2(cos(a), sin(a)) * sqrt((float(i) + 0.5) / 12.0) * q / gy_view.zw, l).rgb;
  }
  return c / 12.0;
}
