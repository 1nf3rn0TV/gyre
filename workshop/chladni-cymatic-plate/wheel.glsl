const float PI_VAL = 3.14159265359;

float sq(float x) {
    return x * x;
}

float sd_round_box(vec2 p, vec2 b, float rad) {
    vec2 q = abs(p) - b + vec2(rad);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - rad;
}

// Chladni standing-wave mode (m, n) value and analytic gradient on normalized plate u in [-1, 1]^2
vec3 chladni_mode(vec2 u, float m, float n, float sym_sign) {
    float mx = m * PI_VAL * u.x;
    float ny = n * PI_VAL * u.y;
    float nx = n * PI_VAL * u.x;
    float my = m * PI_VAL * u.y;

    float cmx = cos(mx);
    float smx = sin(mx);
    float cny = cos(ny);
    float sny = sin(ny);
    float cnx = cos(nx);
    float snx = sin(nx);
    float cmy = cos(my);
    float smy = sin(my);

    float w = cmx * cny + sym_sign * cnx * cmy;
    float dwx = -m * PI_VAL * smx * cny - sym_sign * n * PI_VAL * snx * cmy;
    float dwy = -n * PI_VAL * cmx * sny - sym_sign * m * PI_VAL * cnx * smy;
    return vec3(w, dwx, dwy);
}

// Pure integer harmonic mode table indexed cleanly across count 2..12
vec3 mode_params(float idx) {
    float k = mod(idx, 8.0);
    if (k < 0.5) { return vec3(1.0, 3.0, -1.0); }
    if (k < 1.5) { return vec3(2.0, 3.0,  1.0); }
    if (k < 2.5) { return vec3(1.0, 4.0, -1.0); }
    if (k < 3.5) { return vec3(2.0, 4.0,  1.0); }
    if (k < 4.5) { return vec3(1.0, 5.0, -1.0); }
    if (k < 5.5) { return vec3(3.0, 4.0, -1.0); }
    if (k < 6.5) { return vec3(2.0, 5.0,  1.0); }
    return vec3(3.0, 5.0, -1.0);
}

vec3 ground(vec2 p) {
    float r = length(p);
    float vig = 1.0 - smoothstep(0.15, 1.58, r);
    vec3 base = vec3(0.067, 0.078, 0.098);
    vec3 lift = vec3(0.104, 0.122, 0.150);
    float brush = (noise(vec2(p.x * 4.5, p.y * 56.0)) - 0.5) * 0.014;
    return mix(base, lift, vig * 0.55) + vec3(brush);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68 || open <= 0.0001) {
        return o;
    }

    float appear = smoothstep(0.0, 0.14, open);
    float open_c = clamp(open, 0.0, 1.0);
    float op_scale = mix(0.40, 1.0, open_c) + max(open - 1.0, 0.0) * 0.05;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.2618, twist = 0.0
    float turn = (1.0 - open) * 0.2618;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float u_sl = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.16, 1.0 - u_sl);

    float t = time * speed;
    float px = max(1.0 / max(radius, 1.0), 0.0022);
    float fade_out = 1.0 - smoothstep(1.36, 1.65, raw_r);

    // Directional acoustic lab light
    vec2 lraw = vec2(-0.52, 0.85) + mouse * mouse_on * 0.26;
    vec2 ldir = lraw / max(length(lraw), 0.0001);
    float key_l = dot(dir, ldir);

    // Smoothly aggregate global resonant lock across all active slices (zero divider seam!)
    float sum_h = 0.0;
    float max_h = 0.0;
    vec3 lock_w = vec3(0.0);
    vec2 plate_u = q / 0.945;
    for (int i = 0; i < 12; i++) {
        float fi = float(i);
        if (fi >= count) {
            break;
        }
        float hi = clamp(heat(fi), 0.0, 1.0);
        if (hi > 0.001) {
            vec3 mp = mode_params(fi);
            vec3 cm = chladni_mode(plate_u, mp.x, mp.y, mp.z);
            lock_w += cm * hi;
            sum_h += hi;
            max_h = max(max_h, hi);
        }
    }
    vec3 locked_field = (sum_h > 0.001) ? (lock_w / sum_h) : chladni_mode(plate_u, 1.0, 3.0, -1.0);

    // Unhovered smooth morphing Chladni wave driven by mouse and calm acoustic drift
    float morph_a = clamp(0.5 + 0.36 * sin(t * 0.36) + mouse.x * 0.44 * mouse_on * mode_morph, 0.0, 1.0);
    float morph_b = clamp(0.5 + 0.36 * cos(t * 0.29) + mouse.y * 0.44 * mouse_on * mode_morph, 0.0, 1.0);
    vec3 m13 = chladni_mode(plate_u, 1.0, 3.0, -1.0);
    vec3 m23 = chladni_mode(plate_u, 2.0, 3.0,  1.0);
    vec3 m14 = chladni_mode(plate_u, 1.0, 4.0, -1.0);
    vec3 m25 = chladni_mode(plate_u, 2.0, 5.0,  1.0);
    vec3 free_field = mix(mix(m13, m23, morph_a), mix(m14, m25, morph_a), morph_b);

    float lock_t = smoothstep(0.05, 0.92, max_h);
    vec3 field = mix(free_field, locked_field, lock_t);

    // Rounded-square Chladni acoustic resonance plate geometry
    vec2 plate_b = vec2(0.955, 0.955);
    float corner_r = 0.165;
    float d_plate = sd_round_box(q, plate_b, corner_r);

    // 1. Soft architectural studio shadow under rounded-square plate
    float d_sh = sd_round_box(q - vec2(0.016, -0.024), plate_b + vec2(0.012), corner_r + 0.012);
    float sh_a = (1.0 - smoothstep(-0.04, 0.24, d_sh)) * 0.50 * fade_out * appear;
    lay(o, vec3(0.014, 0.018, 0.026), sh_a);

    // 2. Brushed stainless-gunmetal Chladni plate & standing-wave silica sand
    float plate_cov = cover(d_plate * op_scale);
    if (plate_cov > 0.001) {
        // Horizontal brushed steel micro-grain + subtle metallic sheen
        float brush1 = noise(vec2(q.x * 5.0, q.y * 88.0));
        float brush2 = noise(vec2(q.x * 11.0, q.y * 165.0));
        float brush_tex = (brush1 * 0.62 + brush2 * 0.38 - 0.5) * 0.095;
        float sheen = 0.88 + 0.22 * sq(0.5 + 0.5 * key_l);

        vec3 scol = steel_col * (sheen + brush_tex);
        // Subtle bevel depth near the plate perimeter
        float inner_plate = smoothstep(0.022, 0.055, -d_plate);
        scol *= 0.88 + 0.14 * inner_plate;

        // Deep resonant cobalt-steel sector highlight on picked slice (high contrast for text_picked)
        float in_sec = smoothstep(0.405, 0.422, r) * smoothstep(0.016, 0.032, -d_plate);
        vec3 pick_steel = mix(steel_col * vec3(0.92, 1.32, 1.66), accent * 0.25, 0.32);
        scol = mix(scol, pick_steel, h * edge_taper * in_sec * 0.88);

        // Gradient-normalized distance to standing-wave nodal lines (uniform crisp thickness!)
        float g_mag = max(length(field.yz), 2.1);
        float d_node = abs(field.x) / g_mag;

        // Subtle fine silica sand grain micro-sparkle (tightens cleanly into razor lock on pick)
        float sand_gr = noise(q * 115.0) * 0.6 + noise(q * 210.0) * 0.4;
        float scatter = mix(0.012, 0.0028, lock_t);
        float line_w = mix(0.0145, 0.0082, lock_t);
        float sand_band = 1.0 - smoothstep(line_w * 0.30, line_w + scatter * (0.4 + 0.6 * sand_gr), d_node);
        float sand_core = 1.0 - smoothstep(0.0, line_w * 0.58, d_node);
        float grains = smoothstep(0.18, 0.84, sand_gr + sand_core * 0.68);
        float sand_m = clamp(sand_band * (0.58 + 0.42 * grains) + sand_core * 0.48, 0.0, 1.0);

        // Keep the label corridor around label_radius = 0.675 calm and readable
        float lab_band = exp(-sq((r - 0.675) / 0.106));
        float quiet_env = mix(1.0, 0.28 + 0.10 * h * edge_taper, lab_band);
        float sand_vis = sand_m * in_sec * quiet_env * sand_gain;

        vec3 unpicked_sand = sand_col * (0.86 + 0.22 * sand_gr);
        vec3 picked_sand = mix(sand_col, accent, 0.62) * (1.02 + 0.18 * sand_gr);
        vec3 s_final = mix(unpicked_sand, picked_sand, h * edge_taper);

        scol = mix(scol, s_final, clamp(sand_vis * (0.78 + 0.20 * lock_t), 0.0, 0.96));
        scol += accent * sand_core * in_sec * quiet_env * h * edge_taper * 0.28 * sand_gain;

        // Crisp etched steel radial sector hairlines (slice-independent)
        float div_d = (0.5 * s.width - abs(s.angle)) * safe_r;
        float div_l = (1.0 - smoothstep(px * 0.6, px * 2.0 + 0.0022, div_d)) * in_sec;
        scol = mix(scol, steel_col * 0.42, div_l * 0.60);
        scol = mix(scol, sand_col * 0.54, div_l * 0.28);

        // Optional precision acoustic corner calibration fiducials & label-band hairline ring
        if (show_guides) {
            vec2 corner_p = abs(q) - vec2(0.805, 0.805);
            float dot_m = cover((length(corner_p) - 0.015) * op_scale);
            float ring_c = 1.0 - smoothstep(0.0, 0.005, abs(length(corner_p) - 0.032));
            scol = mix(scol, mix(sand_col * 0.58, accent, lock_t * 0.55), clamp(dot_m * 0.65 + ring_c * 0.35, 0.0, 0.80));
        }

        // Machined silver-steel chamfered outer bevel around rounded-square perimeter
        float bevel_m = 1.0 - smoothstep(0.004, 0.022, -d_plate);
        float edge_hl = 1.0 - smoothstep(0.0, 0.0075, abs(d_plate + 0.006));
        vec3 steel_rim = mix(steel_col * 1.55, sand_col * 0.78, 0.42 + 0.32 * max(key_l, 0.0));
        // Tapered resonant accent bevel glow on picked sector edge
        steel_rim = mix(steel_rim, mix(accent, vec3(0.92, 0.99, 1.0), 0.30), h * edge_taper * 0.76);
        scol = mix(scol, steel_rim, bevel_m * 0.88);
        scol += mix(sand_col, accent, h * edge_taper * 0.75) * edge_hl * 0.32;

        lay(o, scol, plate_cov * appear);
    }

    // 3. Central clamped acoustic transducer boss (0.0 .. 0.405)
    float d_hub = r - 0.405;
    float hub_cov = cover(d_hub * op_scale);
    if (hub_cov > 0.001) {
        vec3 hub_col = steel_col * 0.74 * (0.94 + 0.10 * smoothstep(0.0, 0.36, r));
        float lathe = sin(r * 190.0) * 0.014;
        hub_col += vec3(lathe) * smoothstep(0.32, 0.38, r);

        // Machined steel clamping collar (r = 0.380 .. 0.405)
        float col_m = smoothstep(0.376, 0.383, r);
        float u_c = clamp((r - 0.380) / 0.025, 0.0, 1.0);
        vec3 clamp_ring = mix(steel_col * 1.48, sand_col * 0.72, 0.42)
                        * (0.66 + 0.44 * sin(u_c * PI_VAL) * (0.74 + 0.34 * key_l));
        float tr_in = 1.0 - smoothstep(0.0, 0.0055, abs(r - 0.379));
        hub_col = mix(hub_col, steel_col * 0.28, tr_in * 0.78);
        hub_col = mix(hub_col, clamp_ring, col_m);

        lay(o, hub_col, hub_cov * appear);
    }

    // 4. Integrated resonant progress arc seated on transducer collar
    float pa = progress_arc(q, 0.393, 0.015);
    if (pa > 0.001) {
        lay(o, mix(accent, vec3(0.92, 0.99, 1.0), 0.30), pa * appear);
    }

    // 5. Tapered exterior resonant halo hugging the picked sector's plate edge
    float edge_glow = exp(-sq(max(d_plate, 0.0) / 0.036)) * smoothstep(-0.005, 0.005, d_plate);
    o.rgb += accent * edge_glow * h * edge_taper * 0.28 * fade_out * appear;

    return o;
}
