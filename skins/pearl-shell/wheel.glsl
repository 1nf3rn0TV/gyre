// One smooth ring, thin film colour that moves with the light.
vec3 ground(vec2 p) {
  float t = time * 0.05;
  float a = fbm(p * 1.1 + vec2(t, -t));
  float b = fbm(p * 1.7 + a * 1.6 + vec2(-t * 1.4, t));
  float ca = pow(1.0 - abs(2.0 * b - 1.0), 7.0);
  return mix(accent * 0.42, accent, smoothstep(0.2, 0.8, a)) + (accent + 0.06) * ca * 0.24;
}

// Distance inside the ring, positive inside. y and z return the gap to the next cut and the heat.
vec3 edge(vec2 p) {
  Slice s = slice_at(p, (1.0 - open) * 0.8);
  float g = (0.5 * s.width - abs(s.angle)) * s.r;
  float r1 = mix(0.5, 0.985, open) + 0.045 * s.heat * smoothstep(0.0, 0.17, g);
  float r0 = 0.43;
  return vec3(0.5 * (r1 - r0) - abs(s.r - 0.5 * (r1 + r0)), g, s.heat);
}

float height(vec2 p) {
  vec3 e = edge(p);
  float t = clamp(e.x / 0.075, 0.0, 1.0);
  float k = sqrt(max(0.0, 1.0 - (1.0 - t) * (1.0 - t)));
  return k * (0.70 + 0.30 * smoothstep(0.0, 0.030, e.y) + 0.20 * e.z * smoothstep(0.0, 0.06, e.y));
}

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  float r = length(p);
  if (r > 1.6) { return o; }
  vec3 ed = edge(p);
  float d = ed.x; float g = ed.y; float h = ed.z;
  float e = 0.005;
  float k = height(p);
  float o1 = clamp(open, 0.0, 1.0);
  lay(o, accent * 0.05, 0.6 * smoothstep(-0.17, 0.05, edge(p + vec2(0.0, 0.06)).x) * o1);
  if (desktop) { lay(o, backdrop(p, 0.09) * 0.30 + accent * 0.28, cover(r - 0.44) * o1); }

  vec2 slope = vec2(height(p + vec2(e, 0.0)) - height(p - vec2(e, 0.0)), height(p + vec2(0.0, e)) - height(p - vec2(0.0, e)));
  vec3 n = normalize(vec3(-slope / (2.0 * e) * 0.060, 1.0));
  vec3 L = normalize(vec3(mix(vec2(-0.4, 0.8), mouse - p, 0.75 * mouse_on), 0.75));

  // growth layers: a warped field read as film thickness
  vec2 q = p * 0.62 + vec2(time * 0.03, -time * 0.022);
  float f1 = noise(q * 1.3);
  float f2 = noise(q * 1.9 + vec2(f1 * 1.9, -f1 * 1.4) + 4.0);
  float layers = noise(vec2(r * 26.0 + f2 * 9.0, 0.0) + p / (r + 1e-4) * 1.1 + f1 * 3.0);
  float t = 0.30 + 1.05 * f2 + 0.05 * layers + 0.30 * dot(p, mouse) * mouse_on + 0.42 * n.x + 0.30 * n.y + 0.22 * h + hue;
  vec3 film = 0.5 + 0.5 * cos(TAU * (t * vec3(1.0, 1.02, 1.06) + vec3(0.02, 0.20, 0.44)));
  vec3 c = mix(shell, mix(vec3(0.72, 0.71, 0.75), vec3(1.0), film) * (0.35 + 0.65 * shell), rainbow + (1.0 - rainbow) * h);
  c *= 0.955 + 0.075 * layers;
  c *= 0.70 + 0.36 * max(dot(n, L), 0.0);
  c += pow(max(reflect(-L, n).z, 0.0), 70.0) * 0.22;
  c *= mix(0.55, 1.0, smoothstep(0.0, 0.8, k));
  c = mix(c * vec3(0.38, 0.52, 0.50), c, smoothstep(0.004, 0.016, g));
  c *= 1.0 + 0.05 * h;
  lay(o, c, cover(-d));
  lay(o, vec3(0.96, 0.93, 0.87), progress_arc(p, 0.37, 0.011));
  return o;
}
