vec3 ground(vec2 p) {
    float r = length(p);
    vec3 news = vec3(0.918, 0.886, 0.812);
    float pulp = (noise(p * 72.0) - 0.5) * 0.032;
    float fleck = step(0.965, hash(floor(p * 140.0))) * 0.045;
    float roller = sin(p.y * 190.0) * 0.005;
    vec2 g = abs(fract(p * 3.0 + 0.5) - 0.5);
    float grid_cross = (1.0 - smoothstep(0.0, 0.012, min(g.x, g.y))) * (1.0 - smoothstep(0.04, 0.07, max(g.x, g.y)));
    float vig = smoothstep(0.45, 1.95, r);
    vec3 col = news - vec3(0.035, 0.032, 0.028) * vig + vec3(pulp + roller) - vec3(fleck);
    col = mix(col, vec3(0.55, 0.62, 0.72), grid_cross * 0.14);
    return clamp(col, 0.0, 1.0);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

float sd_box(vec2 q, vec2 b) {
    vec2 d = abs(q) - b;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0);
}

float halftone(vec2 q, float freq, float ang, float density, float px_w) {
    if (density <= 0.001) {
        return 0.0;
    }
    vec2 qr = rot2(ang) * q * freq;
    vec2 f = fract(qr) - 0.5;
    float rad = sqrt(clamp(density, 0.0, 1.0)) * 0.52;
    float edge = max(px_w * freq * 0.85, 0.04);
    return 1.0 - smoothstep(rad - edge, rad + edge, length(f));
}

float reg_target(vec2 q, float px_w) {
    float r_t = length(q);
    float w = 0.006 + px_w * 1.4;
    float ring = 1.0 - smoothstep(0.0, w, abs(r_t - 0.042));
    float bar_x = (1.0 - smoothstep(0.0, w, abs(q.y))) * (1.0 - smoothstep(0.072, 0.082, abs(q.x)));
    float bar_y = (1.0 - smoothstep(0.0, w, abs(q.x))) * (1.0 - smoothstep(0.072, 0.082, abs(q.y)));
    return clamp(max(ring, max(bar_x, bar_y)), 0.0, 1.0);
}

vec3 overprint(vec3 paper_c, vec3 ink_c, float amt) {
    vec3 mult = paper_c * mix(vec3(1.0), ink_c * 1.12, clamp(amt, 0.0, 1.0));
    return mix(paper_c, mult, clamp(amt, 0.0, 1.0));
}

float block_cobalt_sdf(vec2 q) {
    float b1 = sd_box(q - vec2(0.84, 0.34), vec2(0.31, 0.16));
    float b2 = sd_box(q - vec2(0.73, 0.55), vec2(0.19, 0.085));
    return min(b1, b2);
}

float block_yellow_sdf(vec2 q) {
    float b1 = sd_box(q - vec2(-0.88, -0.26), vec2(0.17, 0.42));
    float b2 = sd_box(q - vec2(-0.74, -0.68), vec2(0.24, 0.11));
    return min(b1, b2);
}

float block_dot_sdf(vec2 q) {
    return length(q - vec2(0.74, -0.74)) - 0.148;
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

    float sc = max(0.18 + 0.82 * op, 0.01);
    vec2 ps = p / sc;
    float r = length(ps);

    Slice s = slice_at(p, (1.0 - open) * 0.25);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);

    float t = time * speed;
    float hw = max(s.width * 0.5, 0.001);
    float u = s.angle / hw;
    float seam_ang = max(hw - abs(s.angle), 0.0);
    float seam_dist = seam_ang * r;

    float fade_outer = 1.0 - smoothstep(1.28, 1.62, r_raw);

    vec2 m_shift = mouse_on > 0.5 ? clamp(mouse * 0.014, vec2(-0.018), vec2(0.018)) : vec2(0.004 * sin(t * 0.9), 0.004 * cos(t * 0.7));
    vec2 off_c = vec2(-0.016, 0.014) * misreg - m_shift;
    vec2 off_y = vec2(0.017, -0.013) * misreg + m_shift * 0.7;
    vec2 off_m = vec2(0.012, 0.016) * misreg + vec2(-m_shift.y, m_shift.x) * 0.6;

    float parity = step(0.5, fract(s.id * 0.5));
    float tab_win = 1.0 - smoothstep(0.84, 0.96, abs(u));
    float r_step = 0.935 + 0.055 * parity * tab_win + 0.072 * hp * tab_win;
    float d_dial = r - r_step;

    float d_cb = block_cobalt_sdf(ps);
    float d_yl = block_yellow_sdf(ps);
    float d_dt = block_dot_sdf(ps);
    float d_blocks = min(d_cb, min(d_yl, d_dt));
    float d_master = min(d_dial, d_blocks);

    vec3 newsprint = vec3(0.935, 0.906, 0.835);
    float grain_n = (noise(ps * 88.0) - 0.5) * 0.048;
    float grain_f = (fbm(ps * 9.0) - 0.5) * 0.045;
    float speck = step(0.955, hash(floor(ps * 160.0))) * 0.065;
    float ink_dry = 0.92 + 0.08 * noise(ps * 125.0);
    vec3 paper_stock = clamp(newsprint + vec3(grain_n + grain_f) - vec3(speck), 0.0, 1.0);

    vec4 o = vec4(0.0);

    vec2 sh_v = vec2(0.025, -0.032);
    float d_sh = min(length(ps - sh_v) - 0.96, min(block_cobalt_sdf(ps - sh_v), min(block_yellow_sdf(ps - sh_v), block_dot_sdf(ps - sh_v))));
    float drop_sh = exp(-max(d_sh, 0.0) * 16.0) * (1.0 - smoothstep(0.0, 0.20, d_sh));
    drop_sh *= (desktop ? 0.42 : 0.28) * fade_outer * vis;
    lay(o, vec3(0.06, 0.055, 0.050), drop_sh);

    float d_cb_shift = block_cobalt_sdf(ps - off_c);
    float d_yl_shift = block_yellow_sdf(ps - off_y);
    float d_dt_shift = block_dot_sdf(ps - off_m);
    float d_dial_c = length(ps - off_c) - (0.945 + 0.055 * parity * tab_win + 0.072 * hp * tab_win);
    float d_dial_y = length(ps - off_y) - (0.945 + 0.055 * parity * tab_win + 0.072 * hp * tab_win);

    float cov_ghost_y = max(cover(d_yl_shift * sc), cover(d_dial_y * sc) * h) * fade_outer * vis;
    if (cov_ghost_y > 0.001 && misreg > 0.01) {
        float ht_y = mix(0.65, halftone(ps - off_y, 26.0, 0.26, 0.62, px), clamp(dot_screen, 0.0, 1.0));
        lay(o, clamp(yellow_ink * (0.95 + grain_n), 0.0, 1.0), cov_ghost_y * (0.55 + 0.35 * ht_y));
    }

    float cov_ghost_c = max(cover(d_cb_shift * sc), cover(d_dial_c * sc) * h) * fade_outer * vis;
    if (cov_ghost_c > 0.001 && misreg > 0.01) {
        float ht_c = mix(0.60, halftone(ps - off_c, 28.0, 0.52, 0.58, px), clamp(dot_screen, 0.0, 1.0));
        lay(o, clamp(cobalt_ink * (0.95 + grain_n), 0.0, 1.0), cov_ghost_c * (0.52 + 0.34 * ht_c));
    }

    float cov_blocks = cover(d_blocks * sc) * fade_outer * vis;
    if (cov_blocks > 0.001) {
        vec3 bcol = paper_stock;
        float in_cb = cover(d_cb * sc);
        float in_yl = cover(d_yl * sc);
        float in_dt = cover(d_dt * sc);

        if (in_yl > 0.001) {
            float stripe_y = 0.5 + 0.5 * sin((ps.x + ps.y) * 52.0);
            float ht_yl = halftone(ps, 28.0, 0.785, 0.42 * dot_screen, px);
            bcol = overprint(bcol, yellow_ink, 0.90 * ink_dry * in_yl);
            bcol = overprint(bcol, vec3(0.14, 0.12, 0.11), smoothstep(0.65, 0.90, stripe_y) * 0.22 * ht_yl * in_yl);
        }
        if (in_cb > 0.001) {
            float ht_cb = halftone(ps, 26.0, 0.262, 0.48 * dot_screen, px);
            bcol = overprint(bcol, cobalt_ink, (0.86 - 0.14 * ht_cb) * ink_dry * in_cb);
            float notch_bar = 1.0 - smoothstep(0.0, 0.016, abs(ps.y - 0.36));
            bcol = mix(bcol, paper_stock, notch_bar * smoothstep(0.92, 0.98, ps.x) * 0.75 * in_cb);
        }
        if (in_dt > 0.001) {
            float ht_dt = halftone(ps, 30.0, 1.309, 0.55 * dot_screen, px);
            bcol = overprint(bcol, accent, (0.88 - 0.12 * ht_dt) * ink_dry * in_dt);
        }

        float blk_edge = 1.0 - smoothstep(0.0, 0.007 + px * 1.8, abs(d_blocks));
        bcol = mix(bcol, vec3(0.10, 0.09, 0.085), blk_edge * 0.88);
        lay(o, clamp(bcol, 0.0, 1.0), cov_blocks * 0.98);
    }

    float cov_dot_ghost = cover(d_dt_shift * sc) * (1.0 - cover(d_dt * sc)) * fade_outer * vis;
    if (cov_dot_ghost > 0.001 && misreg > 0.01) {
        lay(o, accent, cov_dot_ghost * 0.55);
    }

    float cov_dial = cover(d_dial * sc) * vis;
    if (cov_dial > 0.001) {
        vec3 col = paper_stock;

        float outer_band = smoothstep(0.815, 0.835, r);
        float ht_density = clamp((0.36 + 0.28 * parity) * dot_screen, 0.0, 0.95);
        float ht_rim = halftone(ps, 30.0, parity > 0.5 ? 0.262 : 1.309, ht_density, px);
        vec3 band_ink = parity > 0.5 ? cobalt_ink : yellow_ink;
        col = overprint(col, band_ink, outer_band * (0.28 + 0.54 * ht_rim) * ink_dry * (1.0 - h));

        float inner_band = (1.0 - smoothstep(0.495, 0.515, r)) * smoothstep(0.445, 0.460, r);
        float ht_in = halftone(ps, 34.0, 0.785, 0.45 * dot_screen, px);
        col = overprint(col, parity > 0.5 ? yellow_ink : cobalt_ink, inner_band * (0.30 + 0.45 * ht_in) * (1.0 - h));

        float idx_tick = (1.0 - smoothstep(0.0, 0.014, abs(s.angle) * r)) * smoothstep(0.85, 0.87, r) * (1.0 - smoothstep(0.92, 0.94, r));
        col = mix(col, vec3(0.10, 0.09, 0.085), idx_tick * 0.85 * (1.0 - h));

        if (h > 0.005) {
            vec3 picked_col = overprint(paper_stock, accent, 0.94 * ink_dry);
            picked_col = mix(picked_col, accent * 0.96, 0.65);

            float outer_ht = halftone(ps, 26.0, 0.785, clamp(0.55 * dot_screen, 0.0, 0.95), px);
            float rim_accent = smoothstep(0.84, 0.92, r);
            picked_col = mix(picked_col, picked_col * 0.76, outer_ht * rim_accent * 0.45);

            float mis_strip = (1.0 - smoothstep(0.0, 0.018 * misreg + 0.004, seam_dist)) * smoothstep(0.0, 0.15, u);
            picked_col = mix(picked_col, yellow_ink, mis_strip * 0.65 * clamp(misreg, 0.0, 1.0));

            col = mix(col, picked_col, h);
        }

        float seam_rule = 1.0 - smoothstep(0.0, 0.0075 + px * 1.6, seam_dist);
        float seam_ghost = (1.0 - smoothstep(0.0, 0.008 + px * 1.4, abs(seam_dist - 0.012 * misreg))) * clamp(misreg, 0.0, 1.0);
        col = overprint(col, cobalt_ink, seam_ghost * 0.55 * (1.0 - h));
        col = mix(col, vec3(0.10, 0.09, 0.085), seam_rule * 0.92);

        float mid_ring = 1.0 - smoothstep(0.0, 0.0045 + px * 1.4, abs(r - 0.825));
        col = mix(col, vec3(0.10, 0.09, 0.085), mid_ring * 0.78);

        float dial_edge = 1.0 - smoothstep(0.0, 0.0085 + px * 1.8, abs(d_dial));
        col = mix(col, vec3(0.10, 0.09, 0.085), dial_edge * 0.94);

        lay(o, clamp(col, 0.0, 1.0), cov_dial * 0.995);
    }

    float d_hub = r - 0.402;
    float cov_hub = cover(d_hub * sc) * vis;
    if (cov_hub > 0.001) {
        vec3 key_ink = vec3(0.098, 0.090, 0.086) + vec3(grain_n * 0.45);
        float ht_hub = halftone(ps, 34.0, 0.785, 0.25 * dot_screen, px);
        float edge_ring_fade = smoothstep(0.30, 0.39, r);
        key_ink += vec3(0.035, 0.032, 0.028) * ht_hub * edge_ring_fade;

        float card_x = (1.0 - smoothstep(0.0, 0.006 + px * 1.4, abs(ps.y))) * smoothstep(0.34, 0.36, abs(ps.x));
        float card_y = (1.0 - smoothstep(0.0, 0.006 + px * 1.4, abs(ps.x))) * smoothstep(0.34, 0.36, abs(ps.y));
        key_ink = mix(key_ink, vec3(0.93, 0.89, 0.80), clamp(card_x + card_y, 0.0, 1.0) * 0.75);

        float reg_ring_y = 1.0 - smoothstep(0.0, 0.007 + px * 1.5, abs(length(ps - off_y * 0.45) - 0.394));
        float reg_ring_c = 1.0 - smoothstep(0.0, 0.007 + px * 1.5, abs(length(ps - off_c * 0.45) - 0.394));
        key_ink = mix(key_ink, yellow_ink, reg_ring_y * 0.75 * clamp(misreg, 0.0, 1.0));
        key_ink = mix(key_ink, cobalt_ink, reg_ring_c * 0.75 * clamp(misreg, 0.0, 1.0));

        lay(o, clamp(key_ink, 0.0, 1.0), cov_hub * 0.995);
    }

    float parc = progress_arc(p, 0.436, 0.030) * vis;
    if (parc > 0.001) {
        float ht_arc = halftone(p, 32.0, 0.52, clamp(0.45 * dot_screen, 0.0, 0.95), px);
        vec3 arc_col = mix(yellow_ink, cobalt_ink, ht_arc * 0.35);
        float arc_border = 1.0 - smoothstep(0.0, 0.005 + px * 1.4, abs(abs(r_raw - 0.436) - 0.015));
        arc_col = mix(arc_col, vec3(0.10, 0.09, 0.085), arc_border * 0.85);
        lay(o, clamp(arc_col, 0.0, 1.0), parc * 0.98);
    }

    if (crop_marks) {
        float cm1 = reg_target(ps - vec2(-0.88, 0.86), px);
        float cm2 = reg_target(ps - vec2(0.98, -0.92), px);
        float cm = max(cm1, cm2) * fade_outer * vis;
        if (cm > 0.001) {
            vec3 mark_col = desktop ? vec3(0.88, 0.84, 0.74) : vec3(0.12, 0.11, 0.10);
            float cm_halo = max(reg_target(ps - vec2(-0.88, 0.86) - off_c * 0.4, px),
                                reg_target(ps - vec2(0.98, -0.92) - off_c * 0.4, px)) * fade_outer * vis;
            lay(o, cobalt_ink, cm_halo * 0.55 * clamp(misreg, 0.0, 1.0));
            lay(o, mark_col, cm * 0.92);
        }
    }

    float pop_glow = hp * exp(-max(d_master, 0.0) * 20.0) * (1.0 - smoothstep(1.18, 1.56, r_raw)) * vis;
    o.rgb += accent * pop_glow * 0.14 * (1.0 - cov_dial * 0.75);

    return o;
}
