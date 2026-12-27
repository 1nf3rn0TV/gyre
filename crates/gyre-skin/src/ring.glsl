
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
