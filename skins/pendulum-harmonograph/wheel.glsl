float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 1e-6) ? 1.0 : x);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

vec3 ground(vec2 p) {
    float r = length(p);
    float vig = 1.0 - smoothstep(0.18, 1.55, r);
    float lathe = sin(r * 160.0) * 0.5 + 0.5;
    vec3 base = vec3(0.043, 0.051, 0.067);
    vec3 center_lift = vec3(0.072, 0.082, 0.102);
    vec3 col = mix(base, center_lift, vig * 0.58);
    col += vec3(0.008, 0.009, 0.011) * lathe * (0.25 + 0.45 * vig);
    return col;
}

// Exact Chebyshev implicit distance to 3:2 Lissajous curve x = cos(3t + phi), y = cos(2t)
float lissajous32_dist(vec2 q, float scale_r, float psi) {
    vec2 u = q / max(scale_r, 0.001);
    float x = u.x;
    float y = u.y;
    float tx = 2.0 * x * x - 1.0;
    float ty = 4.0 * y * y * y - 3.0 * y;
    float dtx = 4.0 * x;
    float dty = 12.0 * y * y - 3.0;
    float cp = cos(psi);
    float sp = sin(psi);
    float f = tx * tx + ty * ty - 2.0 * tx * ty * cp - sp * sp;
    vec2 g = vec2(2.0 * (tx - ty * cp) * dtx, 2.0 * (ty - tx * cp) * dty);
    float glen = max(length(g), 0.18);
    float d = abs(f) / glen * scale_r;
    // Smoothly bound curve outside normalized square [-1, 1]^2
    vec2 out_b = max(abs(u) - vec2(1.0), vec2(0.0));
    float box_out = length(out_b) * scale_r;
    return max(d, box_out);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68 || open <= 0.0001) {
        return o;
    }

    float appear = smoothstep(0.0, 0.14, open);
    float open_c = clamp(open, 0.0, 1.0);
    float op_scale = mix(0.38, 1.0, open_c) + max(open - 1.0, 0.0) * 0.05;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.5236, twist = 0.0
    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.16, 1.0 - u);

    float a = safe_atan(q.x, q.y) - turn;
    float t = time * speed;
    float px = max(1.0 / max(radius, 1.0), 0.0022);
    float fade_out = 1.0 - smoothstep(1.38, 1.65, raw_r);

    // Subtle directional studio key light tilted smoothly by mouse
    vec2 lraw = vec2(-0.52, 0.85) + mouse * mouse_on * 0.28;
    vec2 ldir = lraw / max(length(lraw), 0.0001);
    float key_l = dot(dir, ldir);

    // 1. Soft grounded drop shadow beneath obsidian engraving plate
    float sh_r = length(q - vec2(0.015, -0.024));
    float sh_a = (1.0 - smoothstep(0.92, 1.24, sh_r)) * 0.52 * fade_out * appear;
    lay(o, vec3(0.012, 0.014, 0.020), sh_a);

    // 2. Stepped anodized obsidian outer rim & precision chamfer (r = 0.940 .. 1.000)
    float d_outer = r - 1.000;
    float plate_cov = cover(d_outer * op_scale);
    if (plate_cov > 0.001) {
        // Periodic radial satin brushed-anodized grain (continuous, zero s.id or PI seam)
        vec2 ang_u = vec2(cos(a), sin(a));
        float micro_br = noise(vec2(r * 78.0, dot(ang_u, vec2(11.0, 17.0)))) * 0.5
                       + noise(vec2(r * 145.0, dot(ang_u, vec2(-13.0, 9.0)))) * 0.5;
        float aniso = sq(0.5 + 0.5 * key_l);

        vec3 ob_col = plate_col * (0.90 + 0.14 * aniso + (micro_br - 0.5) * 0.055);
        // Subtle radial vignette giving quiet depth toward center collar and outer step
        float dish_shade = smoothstep(0.41, 0.62, r) * (1.0 - 0.22 * smoothstep(0.84, 0.945, r));
        ob_col *= 0.86 + 0.16 * dish_shade;

        // Warm dark-bronze anodized recess wash on picked slice (high contrast for text_picked)
        vec3 pick_bed = mix(plate_col * vec3(1.18, 1.04, 0.84), accent * 0.24, 0.56);
        float in_bay = smoothstep(0.408, 0.422, r) * (1.0 - smoothstep(0.935, 0.946, r));
        ob_col = mix(ob_col, pick_bed, h * edge_taper * in_bay * 0.92);

        // 3. Continuous multi-shell damped pendulum harmonograph Lissajous engraving
        float phase_base = 1.5708 + 0.52 * sin(t * 0.34 * max(harmonic_drift, 0.15))
                         + (mouse.x * 0.52 - mouse.y * 0.38) * mouse_on * harmonic_drift;
        float precess_base = 0.7854 + t * 0.032 * harmonic_drift + (mouse.x * 0.18 + mouse.y * 0.12) * mouse_on * harmonic_drift;

        float etch_sum = 0.0;
        float etch_core = 0.0;
        float line_w = max(0.0024, px * 1.15);
        for (int i = 0; i < 6; i++) {
            float fi = float(i);
            float damp = exp(-0.078 * fi);
            float r_shell = 0.662 * damp;
            float psi_k = clamp(phase_base + (fi - 2.5) * 0.165, 0.38, 2.76);
            vec2 rq = rot2(q, precess_base + fi * 0.068);
            float d_c = lissajous32_dist(rq, r_shell, psi_k);
            float w_k = (1.0 - smoothstep(line_w * 0.35, line_w * 1.75, d_c)) * (1.0 - fi * 0.10);
            float c_k = (1.0 - smoothstep(0.0, line_w * 0.95, d_c)) * (1.0 - fi * 0.09);
            etch_sum = max(etch_sum, w_k);
            etch_core = max(etch_core, c_k);
        }

        // Whisper-quiet attenuation inside the label band around label_radius = 0.695
        float label_band = exp(-sq((r - 0.695) / 0.118));
        float quiet_unpicked = mix(1.0, 0.21, label_band);
        float quiet_picked = mix(1.0, 0.30, label_band);
        float quiet_env = mix(quiet_unpicked, quiet_picked, h * edge_taper);
        float etch_mask = etch_sum * in_bay * quiet_env * etch_gain;

        // Engraved groove shading: dark micro-recess + crisp silver/champagne or luminous gold wire
        vec3 silver_wire = etch_col * (0.76 + 0.34 * aniso);
        vec3 gold_wire = mix(accent, vec3(1.0, 0.94, 0.72), 0.38) * (0.95 + 0.28 * aniso);
        vec3 wire_col = mix(silver_wire, gold_wire, h * edge_taper);
        float etch_alpha = clamp(etch_mask * (0.58 + 0.38 * h * edge_taper), 0.0, 0.96);
        ob_col = mix(ob_col, wire_col, etch_alpha);
        ob_col += gold_wire * etch_core * in_bay * quiet_picked * h * edge_taper * 0.30 * etch_gain;

        // 4. Precision engraved radial slice divider grooves (slice-independent)
        float div_dist = (0.5 * s.width - abs(s.angle)) * safe_r;
        float div_line = (1.0 - smoothstep(px * 0.6, px * 2.1 + 0.0022, div_dist)) * in_bay;
        float div_bevel = (1.0 - smoothstep(px * 1.4, px * 3.8 + 0.0048, div_dist)) * in_bay;
        ob_col = mix(ob_col, plate_col * 0.38, div_bevel * 0.65);
        ob_col = mix(ob_col, etch_col * 0.62, div_line * 0.55);

        // 5. Stepped outer anodized bezel chamfer (r = 0.940 .. 1.000)
        float bezel_mask = smoothstep(0.938, 0.946, r);
        float u_bez = clamp((r - 0.940) / 0.060, 0.0, 1.0);
        vec3 bez_col = plate_col * (0.76 + 0.34 * sin(u_bez * 3.14159265) * (0.65 + 0.45 * key_l));
        // Subtle machined champagne bevel lip at step (r = 0.942) and outer edge (r = 0.994)
        float inner_step = 1.0 - smoothstep(0.0, 0.0065, abs(r - 0.942));
        float outer_lip = 1.0 - smoothstep(0.0, 0.0068, abs(r - 0.993));
        bez_col += mix(etch_col, accent, 0.25) * inner_step * (0.34 + 0.20 * max(key_l, 0.0));
        bez_col += etch_col * outer_lip * (0.28 + 0.32 * max(key_l, 0.0));

        // Optional precision vernier ticks around outer chamfer (count-adaptive sub-divisions)
        if (show_vernier) {
            float sub_n = count * 6.0;
            float tick_wave = cos(a * sub_n);
            float tick_m = smoothstep(0.93, 0.992, tick_wave)
                         * smoothstep(0.952, 0.958, r) * (1.0 - smoothstep(0.980, 0.986, r));
            float major_wave = cos(a * count);
            float major_m = smoothstep(0.985, 0.998, major_wave)
                          * smoothstep(0.946, 0.952, r) * (1.0 - smoothstep(0.986, 0.991, r));
            vec3 tick_c = mix(etch_col * 0.68, accent, h * edge_taper * 0.85);
            bez_col = mix(bez_col, tick_c, clamp(tick_m * 0.45 + major_m * 0.72, 0.0, 0.90));
        }

        // Tapered luminous gold bevel arc along the picked slice perimeter
        float pick_arc = smoothstep(0.944, 0.952, r) * (1.0 - smoothstep(0.974, 0.984, r)) * h * edge_taper;
        bez_col = mix(bez_col, mix(accent, vec3(1.0, 0.95, 0.76), 0.30), pick_arc * 0.88);
        ob_col = mix(ob_col, bez_col, bezel_mask);

        lay(o, ob_col, plate_cov * appear);
    }

    // 6. Calm solid obsidian center well & gimbal ring (0.0 .. 0.415)
    float d_hub = r - 0.415;
    float hub_cov = cover(d_hub * op_scale);
    if (hub_cov > 0.001) {
        vec3 hub_col = plate_col * 0.82 * (0.94 + 0.12 * smoothstep(0.0, 0.38, r));
        // Subtle recessed inner dish bevel for quiet depth under text_center
        float dish_in = 1.0 - smoothstep(0.32, 0.392, r);
        hub_col *= 0.92 + 0.08 * dish_in;

        // Precision champagne-gold gimbal bezel ring (r = 0.392 .. 0.415)
        float ring_m = smoothstep(0.388, 0.395, r);
        float u_rg = clamp((r - 0.392) / 0.023, 0.0, 1.0);
        vec3 gimbal = mix(etch_col * 0.45, accent * 0.88, 0.55)
                    * (0.68 + 0.48 * sin(u_rg * 3.14159265) * (0.72 + 0.38 * key_l));
        float groove_in = 1.0 - smoothstep(0.0, 0.0055, abs(r - 0.391));
        hub_col = mix(hub_col, plate_col * 0.35, groove_in * 0.75);
        hub_col = mix(hub_col, gimbal, ring_m);

        lay(o, hub_col, hub_cov * appear);
    }

    // 7. Integrated progress arc seated inside the brass gimbal track
    float pa = progress_arc(q, 0.404, 0.015);
    if (pa > 0.001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.96, 0.80), 0.35);
        lay(o, prog_col, pa * appear);
    }

    // 8. Subtle tapered golden edge aura around the picked slice outer perimeter
    float halo_r = exp(-sq((r - 1.006) / 0.036));
    float halo = halo_r * h * edge_taper * fade_out * appear;
    o.rgb += accent * halo * 0.24;

    return o;
}
