float safe_atan(float y, float x) {
    return (abs(x) + abs(y) < 0.00001) ? 0.0 : atan(y, x + 0.000001);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, s, -s, c);
}

vec3 prism_spectrum(float t) {
    return 0.52 + 0.48 * cos(TAU * (t + prism_shift + vec3(0.0, 0.333, 0.667)));
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec2 g = rot2(0.7854) * p * 18.0;
    float micro = (1.0 - smoothstep(0.0, 0.08, abs(fract(g.x) - 0.5)))
        * (1.0 - smoothstep(0.0, 0.08, abs(fract(g.y) - 0.5)));
    vec3 velvet_slate = vec3(0.047, 0.055, 0.086);
    vec3 col = mix(velvet_slate, foil_base * 0.52, smoothstep(0.0, 1.5, 1.35 - r) * 0.55);
    col += prism_spectrum(p.x * 0.35 - p.y * 0.28 + time * 0.05) * (0.025 + 0.055 * micro) * exp(-r * r * 0.9);
    return col;
}

float star_outer_r(float u, float hp) {
    float r_tip = 1.165 + 0.048 * hp;
    float r_sh = 0.962 + 0.022 * hp;
    float r_val = 0.872;
    float r_sub = 0.985;

    float r_out = r_val;
    if (u < 0.44) {
        r_out = mix(r_tip, r_sh, u / 0.44);
    } else if (u < 0.78) {
        r_out = mix(r_sh, r_val, (u - 0.44) / 0.34);
    } else {
        r_out = mix(r_val, r_sub, (u - 0.78) / 0.22);
    }
    return r_out;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return o;
    }

    float fade_open = smoothstep(0.0, 0.22, open);
    if (fade_open <= 0.001) {
        return o;
    }

    float sc = max(open, 0.001);
    float turn = (1.0 - open) * 0.3927;
    vec2 q = rot2(turn) * (p / sc);
    float qr = length(q);
    float ang = safe_atan(q.x, q.y);

    Slice s = slice_at(p, (1.0 - open) * 0.3927);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float side = (s.angle >= 0.0) ? 1.0 : -1.0;

    vec2 m_loc = rot2(turn) * (mouse / sc);
    vec2 tilt = mix(
        vec2(0.45 * cos(time * 0.55), 0.45 * sin(time * 0.43)),
        clamp(m_loc, vec2(-1.35), vec2(1.35)),
        mouse_on * 0.85
    );
    vec2 l2 = tilt - q * 0.45;
    vec3 ldir3 = normalize(vec3(l2 / max(length(l2), 0.0001) * 0.84, 0.74));
    vec3 v3 = vec3(0.0, 0.0, 1.0);

    float r_star = star_outer_r(u, hp);
    float d_star = qr - r_star;
    float edge_fade = 1.0 - smoothstep(1.28, 1.64, r_raw);

    float shad_a = (1.0 - smoothstep(-0.04, 0.24, d_star + 0.025)) * 0.52 * fade_open * edge_fade;
    lay(o, vec3(0.015, 0.018, 0.032), shad_a);

    float halo_d = max(d_star, 0.0);
    vec3 halo_prism = prism_spectrum(ang / TAU * 2.0 + dot(q, tilt) * 0.38 + time * 0.12);
    vec3 light_add = halo_prism * exp(-halo_d * 17.0) * (0.14 + 0.34 * hp) * diffraction * fade_open * edge_fade;

    float body_mask = cover(d_star * sc) * fade_open;
    if (body_mask > 0.001) {
        float slice_center_a = ang - s.angle;
        vec2 ray_dir = vec2(sin(slice_center_a), cos(slice_center_a));
        vec2 ray_perp = vec2(ray_dir.y, -ray_dir.x);

        float r_break = 0.835 - 0.065 * u + 0.018 * hp * (1.0 - u);
        float is_outer_blade = smoothstep(r_break - 0.010, r_break + 0.010, qr);
        float is_sub_facet = smoothstep(0.76, 0.80, u) * smoothstep(0.74, 0.82, qr);

        float lateral_tilt = mix(0.24, 0.56, is_outer_blade) * side;
        lateral_tilt = mix(lateral_tilt, -0.48 * side, is_sub_facet);
        float radial_tilt = mix(0.10, 0.42, is_outer_blade) + 0.14 * is_sub_facet;

        vec2 f_xy = ray_perp * lateral_tilt + ray_dir * radial_tilt;
        vec3 n_facet = normalize(vec3(f_xy, 0.86));

        float g_harm = max(count, 5.0) * 2.0;
        float gw1 = sin(qr * 74.0 + sin(ang * g_harm) * 2.25 + cos(ang * (g_harm * 0.5)) * 0.85);
        float gw2 = sin(qr * 74.0 - sin(ang * g_harm + 0.42) * 2.25);
        float gw3 = sin(qr * 118.0 + sin(ang * g_harm * 1.5) * 1.45);
        float line1 = 1.0 - smoothstep(0.0, 0.24, abs(gw1));
        float line2 = 1.0 - smoothstep(0.0, 0.24, abs(gw2));
        float line3 = 1.0 - smoothstep(0.0, 0.20, abs(gw3));
        float etch = clamp(max(line1, line2) * 0.85 + line3 * 0.40, 0.0, 1.0)
            * smoothstep(0.435, 0.475, qr)
            * (1.0 - smoothstep(r_break - 0.02, r_break + 0.04, qr))
            * guilloche;

        vec2 grate_dir = mix(ray_perp + ray_dir * 0.5, ray_dir - ray_perp * 0.5, step(0.0, s.angle));
        float micro_grate = 0.5 + 0.5 * sin(dot(q, grate_dir) * 185.0 + qr * 32.0);

        float view_phase = dot(n_facet.xy, tilt * 0.92 + q * 0.35)
            + (s.id / max(count, 1.0)) * 0.35
            + qr * 0.58
            + is_outer_blade * 0.22
            + is_sub_facet * 0.31
            + time * 0.09;
        vec3 holo_col = prism_spectrum(view_phase);
        vec3 holo_comp = prism_spectrum(view_phase + 0.28 + 0.14 * micro_grate);

        float ndl = max(dot(n_facet, ldir3), 0.0);
        float half_spec = max(dot(n_facet, normalize(ldir3 + v3)), 0.0);
        float spec_sharp = pow(half_spec, 24.0);
        float spec_broad = pow(half_spec, 5.0);

        float lbl_calm = smoothstep(0.06, 0.17, abs(qr - 0.665));
        float holo_amt = (0.16 + 0.22 * lbl_calm + 0.48 * is_outer_blade + 0.34 * is_sub_facet) * diffraction;

        vec3 unpicked = foil_base * (0.58 + 0.42 * ndl);
        unpicked = mix(unpicked, mix(foil_base * 1.4, holo_col, 0.72), clamp(holo_amt * (0.45 + 0.55 * spec_broad), 0.0, 0.82));
        unpicked += holo_comp * etch * (0.20 + 0.30 * spec_broad) * (0.45 + 0.55 * lbl_calm);
        unpicked += mix(vec3(1.0), holo_col, 0.45) * spec_sharp * (0.25 + 0.55 * is_outer_blade);

        vec3 picked_silver = mix(vec3(0.88, 0.91, 0.97), mix(holo_col, accent, 0.22), 0.34 * clamp(diffraction, 0.0, 1.3));
        picked_silver *= (0.86 + 0.18 * ndl);
        picked_silver = mix(picked_silver, mix(vec3(0.55, 0.62, 0.78), holo_comp * 0.75, 0.5), etch * 0.22);
        picked_silver += mix(vec3(1.0), holo_comp, 0.35) * spec_sharp * (0.22 + 0.45 * is_outer_blade);

        float dist_div_arc = max(half_w - abs(s.angle), 0.0) * qr;
        float slice_fill = smoothstep(0.422, 0.450, qr) * smoothstep(0.008, 0.022, dist_div_arc);
        vec3 col = mix(unpicked, picked_silver, h * slice_fill * 0.96);

        float spine_d = abs(s.angle) * qr;
        float spine_line = (1.0 - smoothstep(0.002, 0.011, spine_d)) * smoothstep(0.445, 0.50, qr);
        float break_line = (1.0 - smoothstep(0.002, 0.012, abs(qr - r_break))) * smoothstep(0.45, 0.60, qr);
        float div_line = (1.0 - smoothstep(0.003, 0.014, dist_div_arc)) * smoothstep(0.43, 0.47, qr);
        float outer_bevel = 1.0 - smoothstep(0.002, 0.022, -d_star);
        float sub_ridge = (1.0 - smoothstep(0.004, 0.014, abs(u - 0.78) * qr * half_w)) * smoothstep(0.72, 0.80, qr);

        float facet_edge = clamp(
            max(max(spine_line * (0.25 + 0.75 * is_outer_blade), break_line), max(outer_bevel, sub_ridge)),
            0.0,
            1.0
        );
        vec3 edge_glint = mix(vec3(0.95, 0.98, 1.0), holo_comp * 1.15, 0.52);
        col = mix(col, edge_glint, facet_edge * (0.55 + 0.40 * h));
        col = mix(col, mix(vec3(0.04, 0.05, 0.08), holo_col * 0.45, 0.35 + 0.35 * h), div_line * 0.88);

        light_add += holo_col * (outer_bevel * (0.22 + 0.52 * hp) + break_line * 0.25 * hp) * diffraction * body_mask;

        if (sparkle_foil) {
            vec2 sp_grid = floor(q * 48.0);
            float sh = hash(sp_grid);
            float twinkle = pow(max(sin(time * 4.2 + sh * 53.0 + dot(tilt, sp_grid) * 0.25), 0.0), 14.0);
            float glint_pt = step(0.925, sh) * twinkle * (0.35 + 0.65 * is_outer_blade + 0.45 * h) * (0.35 + 0.65 * lbl_calm);
            vec3 sp_col = mix(vec3(1.0), holo_comp, 0.55);
            col += sp_col * glint_pt * 0.95;
            light_add += sp_col * glint_pt * 0.45 * body_mask;
        }

        float milled_ring = smoothstep(0.388, 0.402, qr) * (1.0 - smoothstep(0.440, 0.456, qr));
        if (milled_ring > 0.001) {
            float knurl_n = max(count * 6.0, 48.0);
            float knurl = 0.5 + 0.5 * cos(ang * knurl_n);
            vec3 seal_metal = mix(vec3(0.24, 0.27, 0.36), mix(vec3(0.88, 0.92, 0.98), holo_col, 0.42), 0.35 + 0.55 * knurl);
            col = mix(col, seal_metal, milled_ring * 0.96);
        }

        float hub_mask = 1.0 - smoothstep(0.394, 0.412, qr);
        if (hub_mask > 0.001) {
            float seal_ring1 = 1.0 - smoothstep(0.002, 0.008, abs(qr - 0.362));
            float seal_ring2 = 1.0 - smoothstep(0.002, 0.007, abs(qr - 0.338));
            float micro_rosette = 1.0 - smoothstep(0.0, 0.22, abs(sin(qr * 92.0 + sin(ang * max(count, 4.0) * 3.0) * 1.4)));
            float rim_band = smoothstep(0.26, 0.38, qr);
            vec3 seal_core = mix(vec3(0.055, 0.064, 0.102), foil_base * 0.72, 0.45 + 0.35 * ndl);
            seal_core += mix(vec3(0.75, 0.82, 0.95), holo_col, 0.55)
                * ((seal_ring1 + seal_ring2 * 0.7) * 0.48 + micro_rosette * rim_band * 0.16 * guilloche);
            col = mix(col, seal_core, hub_mask);
        }

        lay(o, col, body_mask * (desktop ? 0.995 : 0.99));
    }

    float prog_track = smoothstep(0.409, 0.415, qr) * (1.0 - smoothstep(0.429, 0.435, qr)) * fade_open;
    lay(o, vec3(0.04, 0.05, 0.08), prog_track * 0.82);

    float prog = progress_arc(p, 0.422 * sc, 0.012 * sc) * fade_open;
    if (prog > 0.001) {
        vec3 beam = mix(prism_spectrum(ang / TAU + time * 0.35), accent, 0.30);
        lay(o, mix(beam, vec3(1.0), 0.30), prog);
        light_add += beam * prog * 0.72 * diffraction;
    }

    if (sparkle_foil) {
        float c_safe = max(count, 2.0);
        float step_a = TAU / c_safe;
        for (int i = 0; i < 12; i++) {
            if (float(i) >= count) {
                break;
            }
            float fi = float(i);
            float hi = clamp(heat(fi), 0.0, 1.3);
            float ta = fi * step_a;
            float tip_r = 1.155 + 0.048 * hi;
            vec2 tip_p = vec2(sin(ta), cos(ta)) * tip_r;
            vec2 dp = rot2(ta) * (q - tip_p);

            float prox = exp(-length(m_loc - tip_p) * 2.2) * mouse_on;
            float pulse = 0.45 + 0.55 * sin(time * 2.6 + fi * 1.85);
            float flare_amp = (0.18 * pulse + 0.55 * prox + 0.85 * hi) * diffraction;

            float cross_x = exp(-abs(dp.x) * 42.0 - abs(dp.y) * 9.5);
            float cross_y = exp(-abs(dp.y) * 42.0 - abs(dp.x) * 9.5);
            float core_dot = exp(-length(dp) * 26.0);
            vec3 tip_prism = prism_spectrum(fi / c_safe + dot(tilt, tip_p) * 0.35 + time * 0.14);
            vec3 ray_col = mix(vec3(1.0), tip_prism, 0.55);
            light_add += ray_col * ((cross_x + cross_y) * 0.48 + core_dot * 0.65) * flare_amp * fade_open * edge_fade;
        }
    }

    o.rgb += light_add * edge_fade * fade_open;
    return o;
}
