vec3 ground(vec2 p) {
    float r = length(p);
    vec3 slate = vec3(0.105, 0.094, 0.090);
    float weave_h = noise(vec2(p.x * 16.0, p.y * 120.0));
    float weave_v = noise(vec2(p.x * 95.0, p.y * 12.0));
    float mat_tex = (weave_h * 0.65 + weave_v * 0.35) - 0.5;
    float vig = 1.0 - smoothstep(0.35, 1.85, r);
    vec3 col = slate + vec3(0.024, 0.020, 0.017) * vig;
    col += vec3(0.014, 0.012, 0.010) * mat_tex;
    return clamp(col, 0.0, 1.0);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

float sd_line_signed(vec2 q, vec2 a, vec2 b) {
    vec2 e = b - a;
    float len_e = max(length(e), 0.0001);
    vec2 n = vec2(-e.y, e.x) / len_e;
    return dot(q - a, n);
}

float sd_segment(vec2 q, vec2 a, vec2 b) {
    vec2 pa = q - a;
    vec2 ba = b - a;
    float denom = max(dot(ba, ba), 0.0001);
    float h = clamp(dot(pa, ba) / denom, 0.0, 1.0);
    return length(pa - ba * h);
}

float sd_box(vec2 q, vec2 b) {
    vec2 d = abs(q) - b;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0);
}

float washi_fibers(vec2 q, float amt) {
    vec2 q1 = rot2(0.42) * q;
    vec2 q2 = rot2(-1.08) * q;
    float tooth = noise(q * 48.0) - 0.5;
    float strand_a = smoothstep(0.62, 0.90, noise(vec2(q1.x * 9.0, q1.y * 58.0)));
    float strand_b = smoothstep(0.66, 0.92, noise(vec2(q2.x * 11.0, q2.y * 64.0)));
    float pulp = fbm(q * 6.5) - 0.5;
    return (tooth * 0.045 + pulp * 0.055 + (strand_a + strand_b) * 0.038) * amt;
}

float kinpaku_fleck(vec2 q, float seed, float amt) {
    if (amt <= 0.001) {
        return 0.0;
    }
    vec2 g = floor(q * 22.0);
    vec2 f = fract(q * 22.0) - 0.5;
    float h1 = hash(g + vec2(seed * 3.17, 1.91));
    float h2 = hash(g + vec2(7.31, seed * 5.23));
    float active_cell = step(0.935 - amt * 0.035, h1);
    vec2 offs = (vec2(h1, h2) - 0.5) * 0.55;
    vec2 d = rot2(h2 * TAU) * (f - offs);
    float chip = 1.0 - smoothstep(0.06, 0.16, max(abs(d.x) * 1.4, abs(d.y) * 0.85));
    return active_cell * chip * amt;
}

vec2 safe_norm2(vec2 v) {
    float len_v = length(v);
    return (len_v > 0.0001) ? (v / len_v) : vec2(0.0, 1.0);
}

float hanko_glyph(vec2 q, float id_seed) {
    float outer = sd_box(q, vec2(0.044, 0.044));
    float inner = sd_box(q, vec2(0.033, 0.033));
    float border = max(outer, -inner);
    float bar_h = sd_box(q - vec2(0.0, 0.011), vec2(0.024, 0.0045));
    float bar_v = sd_box(q - vec2(0.0, -0.004), vec2(0.0045, 0.022));
    float cross_a = sd_box(q - vec2(-0.012, -0.014), vec2(0.011, 0.0045));
    float cross_b = sd_box(q - vec2(0.013, -0.010 + fract(id_seed * 0.37) * 0.006), vec2(0.009, 0.0045));
    float glyph = min(border, min(min(bar_h, bar_v), min(cross_a, cross_b)));
    float ink_dry = noise(q * 190.0 + vec2(id_seed * 7.1, 2.3));
    return (1.0 - smoothstep(-0.002, 0.006, glyph)) * smoothstep(0.18, 0.58, ink_dry);
}

vec4 wheel(vec2 p) {
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float op = clamp(open, 0.0, 1.35);
    float op01 = clamp(open, 0.0, 1.0);
    float vis = smoothstep(0.0, 0.22, op01);
    if (vis <= 0.001) {
        return vec4(0.0);
    }

    float sc = max(0.14 + 0.86 * op, 0.01);
    vec2 ps = p / sc;
    float r = length(ps);

    float turn = (1.0 - open) * 0.35;
    Slice s = slice_at(p, (1.0 - open) * 0.35);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);

    float hw = max(s.width * 0.5, 0.001);
    float u = s.angle / hw;
    vec2 q = vec2(r * sin(s.angle), r * cos(s.angle));

    float skew_fac = 0.24 * smoothstep(1.6, 5.2, count);
    float r_valley = 0.88;
    float r_tip = 1.11 + 0.075 * hp;
    float tip_ang = skew_fac * hw;

    vec2 pt_a = r_valley * vec2(sin(-hw), cos(-hw));
    vec2 pt_b = r_tip * vec2(sin(tip_ang), cos(tip_ang));
    vec2 pt_c = r_valley * vec2(sin(hw), cos(hw));

    float d_ab = sd_line_signed(q, pt_a, pt_b);
    float d_bc = sd_line_signed(q, pt_b, pt_c);
    float d_blade = max(d_ab, d_bc);

    float back_ang = -0.30 * hw * smoothstep(1.5, 4.5, count);
    float r_back_tip = 0.99 + 0.04 * hp;
    vec2 pt_ba = 0.82 * vec2(sin(-hw), cos(-hw));
    vec2 pt_bb = r_back_tip * vec2(sin(back_ang), cos(back_ang));
    vec2 pt_bc = 0.82 * vec2(sin(hw), cos(hw));
    float d_under = max(sd_line_signed(q, pt_ba, pt_bb), sd_line_signed(q, pt_bb, pt_bc));

    float d_star = min(d_blade, d_under);
    float fade_outer = 1.0 - smoothstep(1.22, 1.62, r_raw);

    float t = time * speed;
    vec2 m_dir = mouse_on > 0.5 ? (mouse / max(length(mouse), 0.35)) : vec2(-0.45, 0.72);
    vec3 light_dir = normalize(vec3(m_dir.x * 0.55 - 0.25, m_dir.y * 0.55 + 0.45, 0.82));

    vec4 o = vec4(0.0);

    vec2 sh_off = vec2(0.026, -0.036);
    float sh_star = d_star + dot(safe_norm2(ps), sh_off) * 0.65;
    float drop_sh = exp(-max(sh_star, 0.0) * 14.0) * (1.0 - smoothstep(0.0, 0.22, sh_star));
    drop_sh *= (desktop ? 0.46 : 0.36) * fade_outer * vis;
    lay(o, vec3(0.03, 0.025, 0.022), drop_sh * (1.0 - smoothstep(0.0, 0.04, r_raw - 1.38)));

    float cov_under = cover(d_under * sc) * vis;
    if (cov_under > 0.001) {
        float fib_u = washi_fibers(ps * 1.15 + vec2(3.1, 1.7), fiber_grain);
        vec3 under_base = mix(paper_tone * 0.80, accent * 0.76, h * 0.85);
        float ao_from_top = 1.0 - 0.48 * fold_depth * exp(-max(d_blade, 0.0) * 26.0);
        float under_edge = smoothstep(-0.025, 0.0, d_under);
        vec3 under_col = under_base * ao_from_top + vec3(fib_u);
        under_col = mix(under_col, under_col * 1.12, under_edge * 0.45);
        lay(o, clamp(under_col, 0.0, 1.0), cov_under * 0.98);
    }

    float cov_blade = cover(d_blade * sc) * vis;
    if (cov_blade > 0.001) {
        vec2 hub_pt = vec2(0.0, 0.40);
        vec2 spine_dir = normalize(pt_b - hub_pt);
        vec2 spine_n = vec2(-spine_dir.y, spine_dir.x);
        float spine_signed = dot(q - hub_pt, spine_n);
        float spine_dist = abs(spine_signed);

        float facet_side = smoothstep(-0.012, 0.012, spine_signed);
        float slope = 0.22 * fold_depth;
        vec3 n_left = normalize(vec3(-spine_n.x * slope, -spine_n.y * slope, 1.0));
        vec3 n_right = normalize(vec3(spine_n.x * slope, spine_n.y * slope, 1.0));
        vec3 n_local = normalize(mix(n_left, n_right, facet_side));

        float slice_world_ang = s.id * s.width - turn;
        vec2 n_xy = rot2(slice_world_ang) * n_local.xy;
        vec3 n_world = normalize(vec3(n_xy.x, n_xy.y, n_local.z));

        float ndl = clamp(dot(n_world, light_dir), 0.0, 1.0);
        float facet_lit = mix(0.84, 1.05, ndl);

        float seam_ang = max(hw - abs(s.angle), 0.0);
        float seam_dist = seam_ang * r;
        float overlap_side = smoothstep(-0.08, 0.08, u);
        float seam_ao = 1.0 - (0.36 * fold_depth) * exp(-seam_dist * 34.0) * (0.45 + 0.55 * overlap_side);

        float tuck_r = 0.455 + 0.025 * u;
        float tuck_dist = abs(r - tuck_r);
        float tuck_ao = 1.0 - (0.30 * fold_depth) * exp(-tuck_dist * 42.0) * smoothstep(0.39, 0.46, r);
        float tuck_hi = (1.0 - smoothstep(0.0, 0.010, abs(r - (tuck_r + 0.008)))) * 0.14 * fold_depth;

        float spine_hi = (1.0 - smoothstep(0.0, 0.014, spine_dist)) * 0.14 * fold_depth;
        float spine_crease = (1.0 - smoothstep(0.0, 0.006, spine_dist)) * 0.06 * fold_depth;
        float diag_fold_d = sd_segment(q, vec2(0.0, 0.43), pt_a);
        float diag_crease = (1.0 - smoothstep(0.0, 0.012, diag_fold_d)) * 0.16 * fold_depth;

        float fib = washi_fibers(ps, fiber_grain);
        float fleck = kinpaku_fleck(ps, s.id, gold_fleck);
        float shimmer = 0.85 + 0.15 * sin(t * 1.4 + s.id * 1.7 + ps.x * 7.5);

        vec3 base_unpicked = paper_tone;
        vec3 base_picked = accent * (0.94 + 0.08 * sin(t * 2.2 + s.id));
        vec3 mat_col = mix(base_unpicked, base_picked, h);

        float label_zone = 1.0 - smoothstep(0.14, 0.24, abs(r - 0.71));
        float effective_lit = mix(facet_lit, mix(0.92, 1.03, ndl), label_zone * 0.45);
        vec3 col = mat_col * effective_lit * seam_ao * tuck_ao;
        col += vec3(fib) * mix(1.0, 0.45, h);
        col += vec3(0.09, 0.08, 0.06) * (spine_hi + tuck_hi) * mix(1.0, 0.55, h);
        col -= vec3(0.08, 0.07, 0.06) * (spine_crease + diag_crease * 0.65) * (1.0 - h * 0.55);

        vec3 gold_col = vec3(0.88, 0.72, 0.34) * shimmer;
        col = mix(col, gold_col, clamp(fleck * (0.32 + 0.50 * h), 0.0, 0.72));

        float paper_edge = 1.0 - smoothstep(0.0, px * 2.8 + 0.006, abs(d_blade));
        vec3 edge_tint = mix(paper_tone * 1.08, vec3(0.96, 0.78, 0.42), h);
        col = mix(col, edge_tint, paper_edge * (0.50 + 0.35 * h));

        float seam_line = 1.0 - smoothstep(0.0, px * 1.8 + 0.003, seam_dist);
        col = mix(col, mix(vec3(0.30, 0.25, 0.21), vec3(0.50, 0.11, 0.07), h), seam_line * 0.55);

        if (hanko_stamp) {
            vec2 stamp_pos = pt_b * 0.80 - vec2(0.01, 0.02);
            float stamp_ok = smoothstep(0.84, 0.90, length(stamp_pos));
            float stamp = hanko_glyph(q - stamp_pos, s.id + 1.0) * stamp_ok;
            vec3 stamp_col = mix(accent * 1.05, vec3(0.95, 0.82, 0.44), h);
            col = mix(col, stamp_col, stamp * (0.72 + 0.22 * h));
        }

        lay(o, clamp(col, 0.0, 1.0), cov_blade * 0.99);
    }

    float d_hub_oct = 0.0;
    vec2 ph = abs(ps);
    float d_sq1 = max(ph.x, ph.y) - 0.402;
    vec2 pr45 = abs(rot2(0.785398) * ps);
    float d_sq2 = max(pr45.x, pr45.y) - 0.402;
    d_hub_oct = max(d_sq1, d_sq2);
    float d_hub = mix(d_hub_oct, r - 0.405, 0.22);

    float hub_sh = exp(-max(d_hub, 0.0) * 32.0) * (1.0 - smoothstep(0.0, 0.08, d_hub)) * 0.34 * vis;
    lay(o, vec3(0.06, 0.05, 0.04), hub_sh);

    float cov_hub = cover(d_hub * sc) * vis;
    if (cov_hub > 0.001) {
        vec3 hub_base = mix(paper_tone, vec3(0.98, 0.96, 0.91), 0.32);
        float hub_fib = washi_fibers(ps * 1.25 + vec2(4.2, -2.1), fiber_grain * 0.55);
        float cross_fold = min(abs(ps.x), abs(ps.y));
        float diag_fold = min(abs(pr45.x), abs(pr45.y));
        float crease_subtle = (1.0 - smoothstep(0.0, 0.016, min(cross_fold, diag_fold))) * smoothstep(0.18, 0.36, r);
        float bevel = smoothstep(0.32, 0.40, r);
        vec3 hub_col = hub_base + vec3(hub_fib) - vec3(0.05, 0.045, 0.04) * crease_subtle * fold_depth;
        hub_col -= vec3(0.06, 0.05, 0.04) * bevel;

        float double_rule = 1.0 - smoothstep(0.0, px * 1.6 + 0.003, abs(d_hub + 0.022));
        hub_col = mix(hub_col, vec3(0.24, 0.19, 0.16), double_rule * 0.55);

        if (hanko_stamp) {
            float seal_c = hanko_glyph((ps - vec2(0.23, -0.22)) * 1.25, 9.0);
            hub_col = mix(hub_col, accent * 1.05, seal_c * 0.85);
        }

        float edge_ring = 1.0 - smoothstep(0.0, px * 2.2 + 0.004, abs(d_hub));
        hub_col = mix(hub_col, vec3(0.20, 0.16, 0.14), edge_ring * 0.72);
        lay(o, clamp(hub_col, 0.0, 1.0), cov_hub * 0.995);
    }

    float parc = progress_arc(p, 0.432, 0.019) * vis;
    if (parc > 0.001) {
        float brush_tex = 0.85 + 0.15 * noise(p * 42.0);
        vec3 arc_col = mix(accent * 1.15, vec3(0.92, 0.76, 0.38), 0.22 * gold_fleck) * brush_tex;
        lay(o, clamp(arc_col, 0.0, 1.0), parc * 0.96);
    }

    float picked_glow = hp * exp(-max(d_blade, 0.0) * 18.0) * (1.0 - smoothstep(1.12, 1.54, r_raw)) * vis;
    o.rgb += accent * picked_glow * 0.22 * (1.0 - cov_blade * 0.65);

    return o;
}
