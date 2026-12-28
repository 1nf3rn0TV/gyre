float sq(float x) {
    return x * x;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 night_base = vec3(0.086, 0.066, 0.078);
    vec3 adobe_warm = vec3(0.132, 0.092, 0.082);
    float dusk = clamp(p.y * 0.45 + 0.5, 0.0, 1.0);
    vec3 col = mix(adobe_warm, night_base, dusk);
    float lamp = 1.0 - smoothstep(0.25, 1.90, r);
    col += vec3(0.048, 0.032, 0.022) * lamp;
    float weave = (noise(p * 18.0) - 0.5) * 0.022 + (noise(vec2(p.x * 5.0, p.y * 28.0)) - 0.5) * 0.014;
    col += vec3(weave);
    return clamp(col, 0.0, 1.0);
}

float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) + abs(y) < 0.00001 ? 0.00001 : 0.0));
}

vec2 safe_norm(vec2 v) {
    float l = length(v);
    return l > 0.0001 ? v / l : vec2(0.0, 1.0);
}

float sd_segment(vec2 p, vec2 a, vec2 b, out float h_out) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float denom = max(dot(ba, ba), 0.00001);
    float h = clamp(dot(pa, ba) / denom, 0.0, 1.0);
    h_out = h;
    return length(pa - ba * h);
}

vec3 shade_turquoise(vec2 rel, float rad, vec3 ldir) {
    vec2 u = rel / max(rad, 0.0001);
    float rr = dot(u, u);
    float z = sqrt(max(1.0 - rr, 0.0));
    vec3 n = normalize(vec3(u.x, u.y, max(z, 0.08)));
    float ndl = clamp(dot(n, ldir), 0.0, 1.0);
    vec3 hvec = normalize(ldir + vec3(0.0, 0.0, 1.0));
    float spec = pow(max(dot(n, hvec), 0.0), 26.0);
    float mtx = abs(noise(u * 5.4 + vec2(3.1, 7.4)) - 0.5);
    float vein = 1.0 - smoothstep(0.02, 0.09, mtx);
    vec3 base_t = turquoise * (0.58 + 0.52 * ndl);
    base_t = mix(base_t, vec3(0.16, 0.12, 0.09), vein * 0.55);
    base_t += vec3(0.85, 0.98, 0.98) * spec * 0.85;
    float rim = (1.0 - z) * 0.25;
    base_t = mix(base_t, turquoise * 0.35, rim);
    return clamp(base_t, 0.0, 1.0);
}

vec4 draw_feather(vec2 q, vec2 anchor, float f_len, float f_wid, float sway_ang, float phase, vec3 ldir, float px) {
    vec2 rel = q - anchor;
    float c = cos(sway_ang);
    float s = sin(sway_ang);
    vec2 fl = vec2(c * rel.x - s * rel.y, s * rel.x + c * rel.y);
    float y_down = -fl.y;
    if (y_down < -0.05 || y_down > f_len + 0.06 || abs(fl.x) > f_wid + 0.05) {
        return vec4(0.0);
    }

    float t = clamp(y_down / max(f_len, 0.001), 0.0, 1.0);
    float curve_x = sin(t * 3.14159) * 0.018 * sin(phase * 2.3);
    float fx = fl.x - curve_x;

    // Sculpted feather vane envelope with natural side notches
    float env = sin(pow(max(t, 0.0), 0.72) * 3.14159) * smoothstep(0.04, 0.16, t);
    float notch1 = exp(-sq((t - 0.38) / 0.028)) * 0.36;
    float notch2 = exp(-sq((t - 0.66) / 0.024)) * 0.28;
    float half_w = max(f_wid * env * (1.0 - notch1 - notch2), 0.002);
    float barb_dir = fx >= 0.0 ? 1.0 : -1.0;
    float barb_phase = y_down * 155.0 - abs(fx) * 85.0;
    float barb_serr = (0.5 + 0.5 * sin(barb_phase)) * 0.006 * env;

    float d_vane = abs(fx) - (half_w + barb_serr);
    float d_ends = max(-y_down + 0.02, y_down - f_len);
    float d_feath = max(d_vane, d_ends);
    float cov_vane = 1.0 - smoothstep(-px * 1.4, px * 1.6, d_feath);

    // Central quill shaft (rachis)
    float quill_w = mix(0.0085, 0.0028, t);
    float d_quill = max(abs(fx) - quill_w, max(-y_down - 0.025, y_down - f_len * 0.94));
    float cov_quill = 1.0 - smoothstep(-px * 1.2, px * 1.4, d_quill);

    float cov_all = max(cov_vane, cov_quill);
    if (cov_all <= 0.001) {
        return vec4(0.0);
    }

    // Painted bands: warm cream base, painted terracotta band, turquoise dip-tip, dark indigo quill-bar
    float barbs = 0.86 + 0.14 * sin(barb_phase + noise(vec2(t * 14.0, phase)) * 1.5);
    vec3 cream = vec3(0.92, 0.86, 0.75);
    vec3 tip_dark = vec3(0.14, 0.12, 0.18);
    vec3 col = cream;
    col = mix(col, feather_col, smoothstep(0.28, 0.44, t) * (1.0 - smoothstep(0.68, 0.80, t)));
    col = mix(col, tip_dark, smoothstep(0.66, 0.78, t));
    col = mix(col, turquoise * 0.92, smoothstep(0.82, 0.93, t));

    // Painted geometric V-chevron bar across mid vane
    float chev = 1.0 - smoothstep(0.012, 0.024, abs((t - 0.50) - abs(fx) * 0.95));
    col = mix(col, accent, chev * 0.82);

    float side_shade = 0.82 + 0.18 * clamp(barb_dir * ldir.x * 0.7 + 0.5, 0.0, 1.0);
    col *= barbs * side_shade;

    // Crisp warm umber outline so feathers stay crisp on white and black desktops
    float edge_line = 1.0 - smoothstep(0.0, 0.0065 + px * 1.5, abs(d_feath));
    col = mix(col, vec3(0.16, 0.10, 0.07), edge_line * 0.62);

    vec3 quill_col = vec3(0.94, 0.89, 0.78) * (0.78 + 0.22 * clamp(1.0 - abs(fx) / max(quill_w, 0.001), 0.0, 1.0));
    col = mix(col, quill_col, cov_quill);

    return vec4(clamp(col, 0.0, 1.0), cov_all);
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

    float sc = max(0.22 + 0.78 * op, 0.01);
    vec2 q = p / sc;
    float r = length(q);
    float ang = safe_atan(q.x, q.y);
    vec2 ang_dir = vec2(cos(ang), sin(ang));

    Slice s = slice_at(p, (1.0 - open) * 0.35);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float taper = 1.0 - sq(u);

    float t = time * speed;
    float fade_outer = 1.0 - smoothstep(1.40, 1.65, r_raw);
    float fade_solid = 1.0 - smoothstep(1.56, 1.65, r_raw);

    vec2 m_dir = mouse_on > 0.5 ? safe_norm(mouse) : vec2(-0.45, 0.82);
    vec3 ldir = normalize(vec3(m_dir.x * 0.58, m_dir.y * 0.58, 0.80));
    float mouse_breeze = mouse_on > 0.5 ? clamp(mouse.x * 0.16, -0.22, 0.22) : 0.0;

    // Organic hand-bent willow hoop profile (periodic in ang -> zero branch cut)
    float hoop_wobble = 0.007 * sin(ang * 2.0 + 0.7) + 0.004 * cos(ang * 3.0 - 0.5);
    float hover_swell = 0.018 * hp * taper;
    float r_hoop_in = 0.935 + hoop_wobble;
    float r_hoop_out = 1.052 + hoop_wobble + hover_swell;

    // Top braided rawhide suspension loop
    vec2 loop_c = vec2(0.0, 1.135);
    float d_loop_ring = abs(length((q - loop_c) * vec2(1.42, 1.0)) - 0.072) - 0.016;
    float d_loop = max(d_loop_ring, 1.035 - q.y);

    float d_hoop = max(r - r_hoop_out, r_hoop_in - r);
    float d_outer_sil = min(r - r_hoop_out, d_loop);

    vec4 o = vec4(0.0);

    // Soft grounded drop shadow behind hoop and loop (guarantees pop over white desktops)
    vec2 q_sh = q - vec2(0.022, -0.032);
    float d_sh_hoop = length(q_sh) - 1.062;
    float drop_sh = exp(-max(d_sh_hoop, 0.0) * 12.5) * (1.0 - smoothstep(0.0, 0.26, d_sh_hoop));
    drop_sh *= (desktop ? 0.58 : 0.42) * fade_outer * vis;
    lay(o, vec3(0.04, 0.025, 0.02), drop_sh);

    // Dangling sinew cords, beads, and painted feathers at bottom
    if (feathers_on) {
        for (int i = 0; i < 3; i++) {
            float fi = float(i) - 1.0;
            float base_ang = fi * 0.34;
            vec2 cord_top = vec2(sin(base_ang), -cos(base_ang)) * 1.01;
            float cord_len = (i == 1) ? 0.140 : 0.115;
            float sway_ph = t * 1.45 + fi * 1.7;
            float sway = (sin(sway_ph) * 0.095 + sin(sway_ph * 2.1 + 0.6) * 0.028) * breeze_sway + mouse_breeze * (0.75 + 0.25 * abs(fi));
            vec2 cord_dir = vec2(sin(sway * 0.85 + fi * 0.12), -cos(sway * 0.85 + fi * 0.12));
            vec2 bead_pos = cord_top + cord_dir * cord_len;

            // Cord shadow and rawhide sinew thread
            float seg_t = 0.0;
            float d_cord = sd_segment(q, cord_top, bead_pos, seg_t) - 0.0085;
            float d_cord_sh = sd_segment(q - vec2(0.015, -0.020), cord_top, bead_pos, seg_t) - 0.011;
            float cov_csh = (1.0 - smoothstep(0.0, 0.035, d_cord_sh)) * 0.35 * fade_outer * vis;
            lay(o, vec3(0.04, 0.025, 0.02), cov_csh);

            float cov_cord = cover(d_cord * sc) * fade_solid * vis;
            if (cov_cord > 0.001) {
                float twist_c = 0.84 + 0.16 * sin(seg_t * 48.0);
                vec3 cord_col = mix(vec3(0.76, 0.65, 0.48), suede_col, 0.35) * twist_c;
                lay(o, cord_col, cov_cord * 0.98);
            }

            // Feather painted vane + shadow
            float f_len = (i == 1) ? 0.295 : 0.245;
            float f_wid = (i == 1) ? 0.086 : 0.070;
            float f_sway = sway * 1.25 + fi * 0.14;
            vec4 fsh = draw_feather(q - vec2(0.016, -0.022), bead_pos, f_len, f_wid, f_sway, fi + 2.0, ldir, px);
            lay(o, vec3(0.04, 0.025, 0.02), fsh.a * 0.30 * fade_outer * vis);

            vec4 fcol = draw_feather(q, bead_pos, f_len, f_wid, f_sway, fi + 2.0, ldir, px);
            if (fcol.a > 0.001) {
                lay(o, fcol.rgb, fcol.a * fade_solid * vis * 0.985);
            }

            // Turquoise + copper barrel bead clamping feather quill
            vec2 b_rel = q - bead_pos;
            float d_bead = length(b_rel * vec2(1.12, 0.92)) - 0.030;
            float cov_bead = cover(d_bead * sc) * fade_solid * vis;
            if (cov_bead > 0.001) {
                vec3 bcol = shade_turquoise(b_rel, 0.032, ldir);
                float wrap_ring = 1.0 - smoothstep(0.003, 0.009, abs(b_rel.y));
                bcol = mix(bcol, accent * 0.85, wrap_ring * 0.65);
                lay(o, bcol, cov_bead * 0.995);
            }
        }
    }

    // Interior Dream-Veil & Adaptive Woven Radial Sinew Web (adapts to ANY count 2..12)
    float cov_disc = cover((r - (r_hoop_in + 0.008)) * sc) * vis;
    if (cov_disc > 0.001) {
        float veil_grain = (fbm(q * 5.2 + vec2(1.4, -2.2)) - 0.5) * 0.065;
        float rim_ao = 1.0 - 0.34 * smoothstep(0.80, r_hoop_in, r);
        vec3 dusk_unpicked = mix(vec3(0.095, 0.072, 0.108), vec3(0.145, 0.098, 0.115), smoothstep(0.40, 0.94, r));
        dusk_unpicked = (dusk_unpicked + vec3(veil_grain * 0.55)) * rim_ao;

        // Warm sunlit buckskin-gold glow for picked slice (>10:1 contrast with dark text_picked)
        vec3 picked_bg = mix(vec3(0.95, 0.86, 0.68), mix(accent, vec3(0.98, 0.93, 0.82), 0.58), 0.55);
        picked_bg += vec3(veil_grain * 0.35);
        picked_bg *= 0.92 + 0.08 * taper;

        vec3 col = mix(dusk_unpicked, picked_bg, h);

        // Adaptive dreamcatcher radial sinew web: 4 alternating catenary rings across EVERY slice
        float sag_scale = clamp(half_w * 0.42, 0.055, 0.24) * web_tension;
        float web_mask = 0.0;
        float knot_mask = 0.0;

        float r_band_mask = smoothstep(0.405, 0.425, r) * (1.0 - smoothstep(r_hoop_in - 0.005, r_hoop_in + 0.01, r));
        float r0 = 0.928;
        float r1 = 0.785;
        float r2 = 0.642;
        float r3 = 0.518;
        float r4 = 0.426;

        // Even rings knot at slice dividers (u = 1), odd rings knot at slice centers (u = 0)
        float u_inv = 1.0 - u;
        float c0 = r0 - sag_scale * 0.38 * (1.0 - sq(u));
        float c1 = r1 - sag_scale * 0.34 * (1.0 - sq(u_inv));
        float c2 = r2 - sag_scale * 0.28 * (1.0 - sq(u));
        float c3 = r3 - sag_scale * 0.22 * (1.0 - sq(u_inv));

        float w_strand = 0.0052 + px * 1.45;
        float label_soft = 1.0 - 0.42 * exp(-sq((r - 0.70) / 0.11));

        web_mask = max(web_mask, (1.0 - smoothstep(0.0, w_strand, abs(r - c0))) * 0.92);
        web_mask = max(web_mask, (1.0 - smoothstep(0.0, w_strand, abs(r - c1))) * 0.82 * label_soft);
        web_mask = max(web_mask, (1.0 - smoothstep(0.0, w_strand, abs(r - c2))) * 0.82 * label_soft);
        web_mask = max(web_mask, (1.0 - smoothstep(0.0, w_strand, abs(r - c3))) * 0.88);

        // Diagonal diamond lacing chords connecting ring knots cleanly for ANY count
        float diag_a = abs((r - r2) / max(r1 - r2, 0.01) - u);
        float diag_b = abs((r - r3) / max(r2 - r3, 0.01) - u_inv);
        float diag_c = abs((r - r1) / max(r0 - r1, 0.01) - u_inv);
        float diag_d = abs((r - r4) / max(r3 - r4, 0.01) - u);
        float diag_scale = max(half_w * r * 0.55, 0.045);

        float in_01 = smoothstep(r1 - 0.01, r1 + 0.01, r) * (1.0 - smoothstep(r0 - 0.01, r0 + 0.01, r));
        float in_12 = smoothstep(r2 - 0.01, r2 + 0.01, r) * (1.0 - smoothstep(r1 - 0.01, r1 + 0.01, r));
        float in_23 = smoothstep(r3 - 0.01, r3 + 0.01, r) * (1.0 - smoothstep(r2 - 0.01, r2 + 0.01, r));
        float in_34 = smoothstep(r4 - 0.01, r4 + 0.01, r) * (1.0 - smoothstep(r3 - 0.01, r3 + 0.01, r));

        web_mask = max(web_mask, (1.0 - smoothstep(0.0, w_strand * 1.15, diag_c * diag_scale)) * in_01 * 0.72);
        web_mask = max(web_mask, (1.0 - smoothstep(0.0, w_strand * 1.15, diag_a * diag_scale)) * in_12 * 0.56 * label_soft);
        web_mask = max(web_mask, (1.0 - smoothstep(0.0, w_strand * 1.15, diag_b * diag_scale)) * in_23 * 0.60 * label_soft);
        web_mask = max(web_mask, (1.0 - smoothstep(0.0, w_strand * 1.15, diag_d * diag_scale)) * in_34 * 0.76);

        // Radial divider sinew spoke between slices (scales naturally for count 2..12)
        float div_dist = max(half_w - abs(s.angle), 0.0) * max(r, 0.35);
        float div_strand = 1.0 - smoothstep(0.0, 0.0062 + px * 1.5, div_dist);
        web_mask = max(web_mask, div_strand * 0.94);

        // Sinew knot beads at outer and inner spoke anchors
        float k_out = length(vec2(div_dist, r - r0));
        float k_mid = length(vec2(abs(s.angle) * r, r - r1));
        float k_in = length(vec2(div_dist, r - r3));
        knot_mask = max(1.0 - smoothstep(0.008, 0.014, k_out),
                        max(1.0 - smoothstep(0.006, 0.011, k_mid),
                            1.0 - smoothstep(0.007, 0.013, k_in)));

        float strand_tw = 0.86 + 0.14 * sin(r * 130.0 + abs(s.angle) * 45.0);
        vec3 sinew_unpicked = mix(vec3(0.76, 0.67, 0.52), accent, 0.22) * strand_tw;
        vec3 sinew_picked = mix(vec3(0.42, 0.25, 0.12), suede_col * 0.75, 0.5) * strand_tw;
        vec3 sinew_col = mix(sinew_unpicked, sinew_picked, h);

        col = mix(col, sinew_col, clamp(web_mask * r_band_mask * 0.85, 0.0, 0.88));
        col = mix(col, mix(sinew_col * 1.15, accent, 0.35), knot_mask * r_band_mask * 0.85);

        // Turquoise spoke beads woven directly onto the radial dividers at r = 0.855 and r = 0.52
        vec2 bead_outer_rel = vec2(div_dist * (s.angle >= 0.0 ? -1.0 : 1.0), r - 0.855);
        float d_tb1 = length(bead_outer_rel) - 0.024;
        float cov_tb1 = 1.0 - smoothstep(-px * 1.3, px * 1.5, d_tb1);
        if (cov_tb1 > 0.001) {
            vec3 tb_col = shade_turquoise(bead_outer_rel, 0.025, ldir);
            col = mix(col, tb_col, cov_tb1);
        }

        vec2 bead_inner_rel = vec2(div_dist * (s.angle >= 0.0 ? -1.0 : 1.0), r - 0.515);
        float d_tb2 = length(bead_inner_rel) - 0.019;
        float cov_tb2 = 1.0 - smoothstep(-px * 1.3, px * 1.5, d_tb2);
        if (cov_tb2 > 0.001) {
            vec3 tb2_col = shade_turquoise(bead_inner_rel, 0.020, ldir);
            col = mix(col, tb2_col, cov_tb2);
        }

        lay(o, clamp(col, 0.0, 1.0), cov_disc * 0.95);
    }

    // Top braided rawhide loop
    float cov_loop = cover(d_loop * sc) * fade_outer * vis;
    if (cov_loop > 0.001) {
        float braid = 0.78 + 0.22 * sin(q.x * 110.0 + q.y * 95.0);
        vec3 loop_col = suede_col * braid * 0.95;
        float loop_edge = 1.0 - smoothstep(0.0, 0.005 + px * 1.5, abs(d_loop));
        loop_col = mix(loop_col, suede_col * 0.35, loop_edge * 0.65);
        lay(o, clamp(loop_col, 0.0, 1.0), cov_loop * 0.99);
    }

    // Wrapped-suede willow hoop with spiral buckskin lace ridges & micro-nap
    float cov_hoop = cover(d_hoop * sc) * vis;
    if (cov_hoop > 0.001) {
        float hoop_t = clamp((r - r_hoop_in) / max(r_hoop_out - r_hoop_in, 0.001), 0.0, 1.0);
        float tube_z = sqrt(max(1.0 - sq(hoop_t * 2.0 - 1.0), 0.0));
        vec2 rdir = safe_norm(q);
        float tube_slope = (hoop_t * 2.0 - 1.0) * 1.15;

        // Spiral wrapped leather bands (integer angular frequency -> zero branch cut)
        float wrap_phase = ang * 34.0 + hoop_t * 5.2;
        float wrap_groove = sin(wrap_phase);
        float wrap_ridge = 0.5 + 0.5 * wrap_groove;
        float wrap_seam = 1.0 - smoothstep(0.0, 0.14, abs(wrap_groove + 0.88));

        vec3 n_hoop = normalize(vec3(
            rdir.x * tube_slope - rdir.y * wrap_groove * 0.18,
            rdir.y * tube_slope + rdir.x * wrap_groove * 0.18,
            max(tube_z, 0.25)
        ));
        float ndl = clamp(dot(n_hoop, ldir), 0.0, 1.0);
        float suede_nap = (noise(ang_dir * 38.0 + q * 48.0) - 0.5) * 0.11;
        float soft_sheen = pow(max(1.0 - tube_z, 0.0), 2.2) * 0.16;

        vec3 h_col = suede_col * (0.56 + 0.52 * ndl + 0.14 * wrap_ridge);
        h_col += vec3(suede_nap) + vec3(0.24, 0.16, 0.10) * soft_sheen;
        h_col = mix(h_col, suede_col * 0.34, wrap_seam * 0.72);
        h_col = mix(h_col, mix(suede_col, accent, 0.45), h * 0.38 * taper);

        // Crisp dark outline on hoop perimeter for razor visibility on white desktops
        float h_edge = 1.0 - smoothstep(0.0, 0.0055 + px * 1.6, abs(d_hoop));
        h_col = mix(h_col, suede_col * 0.26, h_edge * 0.70);

        lay(o, clamp(h_col, 0.0, 1.0), cov_hoop * 0.995);
    }

    // Crown turquoise bead knotted at top of hoop
    vec2 crown_rel = q - vec2(0.0, 1.045);
    float d_crown_b = length(crown_rel) - 0.036;
    float cov_cb = cover(d_crown_b * sc) * fade_outer * vis;
    if (cov_cb > 0.001) {
        vec3 cb_col = shade_turquoise(crown_rel, 0.037, ldir);
        float cb_rim = 1.0 - smoothstep(0.0, 0.005 + px * 1.5, abs(d_crown_b));
        cb_col = mix(cb_col, vec3(0.12, 0.08, 0.06), cb_rim * 0.55);
        lay(o, cb_col, cov_cb * 0.995);
    }

    // Central Dream-Eye Medallion (0.0..0.405) - spotless dark backing for text_center (zero s.id)
    float d_hub = r - 0.405;
    float hub_sh = exp(-max(d_hub, 0.0) * 38.0) * (1.0 - smoothstep(0.0, 0.075, d_hub)) * 0.34 * vis;
    lay(o, vec3(0.03, 0.02, 0.02), hub_sh);

    float cov_hub = cover(d_hub * sc) * vis;
    if (cov_hub > 0.001) {
        float leather_tex = (noise(q * 36.0) - 0.5) * 0.024;
        float inner_glow = exp(-sq((r - 0.365) / 0.048));
        vec3 hub_col = vec3(0.092, 0.066, 0.096) + vec3(leather_tex);
        hub_col += mix(turquoise, accent, 0.45) * inner_glow * 0.14;

        // Sinew-wrapped stitched collar ring right along r = 0.394
        float whip_st = 0.5 + 0.5 * sin(ang * 44.0);
        float collar = 1.0 - smoothstep(0.0, 0.009 + px * 1.6, abs(r - 0.394));
        hub_col = mix(hub_col, mix(suede_col * 0.85, accent, whip_st * 0.55), collar * 0.90);

        lay(o, clamp(hub_col, 0.0, 1.0), cov_hub * 0.985);
    }

    // Progress arc braided as a luminous turquoise-and-gold ring around the central eye
    float prog = progress_arc(q, 0.418, 0.016) * vis;
    if (prog > 0.001) {
        float bead_pulse = 0.84 + 0.16 * sin(ang * 60.0);
        vec3 p_col = mix(turquoise, accent, 0.32) * bead_pulse;
        lay(o, clamp(p_col, 0.0, 1.0), prog * 0.98);
        o.rgb += turquoise * prog * 0.32 * op01 * fade_outer;
    }

    // Warm dreamlight halo around picked sector edge
    float rim_aura = exp(-max(d_outer_sil, 0.0) * 16.0) * (1.0 - smoothstep(0.0, 0.25, d_outer_sil));
    o.rgb += mix(accent, turquoise, 0.38) * rim_aura * (0.10 + 0.32 * hp * taper) * op01 * fade_outer * (1.0 - cov_hoop);

    return o;
}
