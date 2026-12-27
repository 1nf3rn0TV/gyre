vec3 ground(vec2 p) {
    float r = length(p);
    vec3 walnut = vec3(0.135, 0.102, 0.078);
    float grain_a = sin(p.y * 26.0 + noise(vec2(p.x * 2.5, p.y * 8.0)) * 5.0) * 0.5 + 0.5;
    float grain_b = noise(vec2(p.x * 6.0, p.y * 42.0)) - 0.5;
    float lamp = 1.0 - smoothstep(0.25, 1.85, r);
    vec3 col = walnut + vec3(0.036, 0.026, 0.018) * lamp;
    col += vec3(0.018, 0.013, 0.009) * (grain_a - 0.5) + vec3(0.010) * grain_b;
    return clamp(col, 0.0, 1.0);
}

float safe_atan(float a, float b) {
    return atan(a, b + (abs(a) + abs(b) < 0.00001 ? 0.00001 : 0.0));
}

vec2 safe_norm2(vec2 v) {
    float lv = length(v);
    return (lv > 0.0001) ? (v / lv) : vec2(0.0, 1.0);
}

float sd_round_box(vec2 q, vec2 b, float rad) {
    vec2 d = abs(q) - b + vec2(rad);
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - rad;
}

float linen_texture(vec2 q, float sc_w) {
    float f = 215.0 * sc_w;
    float wx = q.x * f;
    float wy = q.y * f;
    float slub_x = noise(vec2(q.x * 8.0, floor(wy / TAU) * 0.37)) - 0.5;
    float slub_y = noise(vec2(floor(wx / TAU) * 0.37, q.y * 8.0)) - 0.5;
    float warp = sin(wx + slub_y * 0.6);
    float weft = sin(wy + slub_x * 0.6);
    float checker = sin(wx * 0.5) * sin(wy * 0.5);
    float yarn = mix(warp, weft, 0.5 + 0.5 * clamp(checker, -1.0, 1.0));
    float pore = (1.0 - smoothstep(0.25, 0.95, abs(warp) + abs(weft))) * 0.35;
    float raw_slub = (slub_x + slub_y) * 0.038;
    return yarn * 0.024 - pore * 0.055 + raw_slub;
}

vec3 brass_shading(vec2 q, vec2 center_pt, float groove, vec3 ldir) {
    vec2 rel = q - center_pt;
    vec3 n = normalize(vec3(rel.x * 4.5, rel.y * 4.5 + groove * 0.45, 1.0));
    vec3 hvec = normalize(ldir + vec3(0.0, 0.0, 1.0));
    float ndl = clamp(dot(n, ldir), 0.0, 1.0);
    float spec = pow(max(dot(n, hvec), 0.0001), 24.0);
    float brush = (noise(vec2(q.x * 160.0, q.y * 18.0)) - 0.5) * 0.07;
    vec3 brass_dark = vec3(0.42, 0.30, 0.11);
    vec3 brass_mid = vec3(0.80, 0.63, 0.25);
    vec3 brass_hi = vec3(0.99, 0.91, 0.62);
    vec3 col = mix(brass_dark, brass_mid, 0.30 + 0.70 * ndl) + vec3(brush);
    col = mix(col, brass_hi, clamp(spec * 0.85, 0.0, 0.85));
    col *= 1.0 + groove * 0.16;
    return clamp(col, 0.0, 1.0);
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

    float sc = max(0.16 + 0.84 * op, 0.01);
    vec2 ps = p / sc;
    float r = length(ps);

    Slice s = slice_at(p, (1.0 - open) * 0.20);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);

    float t = time * speed;
    float hw = max(s.width * 0.5, 0.001);
    vec2 q = vec2(r * sin(s.angle), r * cos(s.angle));

    vec2 m_dir = mouse_on > 0.5 ? safe_norm2(mouse) : vec2(-0.42, 0.78);
    vec3 light_dir = normalize(vec3(m_dir.x * 0.62, m_dir.y * 0.62, 0.76));
    float fade_outer = 1.0 - smoothstep(1.26, 1.62, r_raw);

    float d_hoop_outer = r - 1.072;
    float d_hoop_inner = 0.946 - r;
    float d_clasp_all = 10.0;
    float d_lug_l = 10.0;
    float d_lug_r = 10.0;
    float d_rod = 10.0;
    float d_cap = 10.0;
    float d_nut = 10.0;

    if (brass_clasp) {
        d_lug_l = sd_round_box(ps - vec2(-0.064, 1.148), vec2(0.028, 0.098), 0.013);
        d_lug_r = sd_round_box(ps - vec2(0.064, 1.148), vec2(0.028, 0.098), 0.013);
        d_rod = sd_round_box(ps - vec2(0.018, 1.186), vec2(0.165, 0.024), 0.008);
        d_cap = sd_round_box(ps - vec2(-0.145, 1.186), vec2(0.022, 0.044), 0.014);
        d_nut = sd_round_box(ps - vec2(0.206, 1.186), vec2(0.044, 0.064), 0.015);
        d_clasp_all = min(min(d_lug_l, d_lug_r), min(d_rod, min(d_cap, d_nut)));
    }

    float d_sil = min(d_hoop_outer, d_clasp_all);
    vec4 o = vec4(0.0);

    vec2 sh_vec = vec2(0.024, -0.036);
    float d_sh_hoop = length(ps - sh_vec) - 1.072;
    float d_sh_clasp = 10.0;
    if (brass_clasp) {
        vec2 psh = ps - sh_vec;
        d_sh_clasp = min(
            sd_round_box(psh - vec2(0.018, 1.186), vec2(0.18, 0.055), 0.018),
            sd_round_box(psh - vec2(0.0, 1.148), vec2(0.095, 0.098), 0.016)
        );
    }
    float d_sh = min(d_sh_hoop, d_sh_clasp);
    float drop_sh = exp(-max(d_sh, 0.0) * 14.0) * (1.0 - smoothstep(0.0, 0.25, d_sh));
    drop_sh *= (desktop ? 0.48 : 0.38) * fade_outer * vis;
    lay(o, vec3(0.035, 0.025, 0.018), drop_sh);

    float cov_fabric = cover((r - 0.954) * sc) * vis;
    if (cov_fabric > 0.001) {
        float tex_l = linen_texture(ps, weave_scale);
        float cloth_fold = (fbm(ps * 4.0) - 0.5) * 0.04;
        float rim_ao = 1.0 - 0.24 * smoothstep(0.84, 0.955, r);
        vec3 col = (linen_col + vec3(tex_l + cloth_fold)) * rim_ao;

        float seam_ang = max(hw - abs(s.angle), 0.0);
        float seam_dist = seam_ang * r;
        float stitch_band = smoothstep(0.44, 0.48, r) * (1.0 - smoothstep(0.90, 0.93, r));
        float dash_phase = fract(r * 26.0);
        float dash_seg = smoothstep(0.12, 0.22, dash_phase) * (1.0 - smoothstep(0.72, 0.82, dash_phase));
        float stitch_w = 0.0075 + px * 1.4;
        float running_st = (1.0 - smoothstep(0.0, stitch_w, seam_dist)) * dash_seg * stitch_band;
        float stitch_hole = (1.0 - smoothstep(0.0, 0.006, seam_dist)) * (1.0 - dash_seg) * stitch_band * 0.35;
        vec3 thread_unpicked = mix(vec3(0.46, 0.34, 0.22), accent * 0.72, 0.35);
        col = mix(col, vec3(0.32, 0.26, 0.20), stitch_hole);
        col = mix(col, thread_unpicked, running_st * 0.85);

        float eyelet_a = abs(s.angle) * r;
        float d_knot = length(vec2(eyelet_a, r - 0.875)) - 0.015;
        float d_leaf_l = length(vec2((eyelet_a - 0.028) * 0.85, (r - 0.878) * 1.8)) - 0.016;
        float leaf_ok = smoothstep(0.06, 0.14, s.width * 0.875);
        float motif = max(1.0 - smoothstep(0.0, 0.005 + px * 1.5, d_knot),
                          (1.0 - smoothstep(0.0, 0.005 + px * 1.5, d_leaf_l)) * leaf_ok);
        vec3 motif_col = mix(vec3(0.55, 0.20, 0.18), accent * 0.88, 0.45);
        col = mix(col, motif_col, motif * 0.82 * (1.0 - h));

        float pad_r_in = 0.456;
        float pad_r_out = 0.918 + 0.012 * hp;
        float pad_seam = seam_dist - 0.020;
        float d_patch_r = max(pad_r_in - r, r - pad_r_out);
        float d_patch = max(d_patch_r, -pad_seam);

        if (h > 0.005) {
            float patch_sh = exp(-max(d_patch - 0.004, 0.0) * 65.0) * (1.0 - smoothstep(0.0, 0.045, d_patch));
            col *= 1.0 - patch_sh * 0.34 * h;

            float cov_patch = (1.0 - smoothstep(-0.003, 0.004 + px * 1.5, d_patch)) * h;
            if (cov_patch > 0.001) {
                float thread_coord = q.y * 168.0 + sin(q.x * 18.0) * 0.5;
                float thread_id = floor(thread_coord / TAU);
                float thread_jit = hash(vec2(thread_id, s.id + 3.1));
                float strand = sin(thread_coord + thread_jit * 1.2);
                float ridge = 0.5 + 0.5 * strand;

                float slice_ang = s.id * s.width - (1.0 - open) * 0.20;
                vec2 tang_2d = vec2(cos(slice_ang), -sin(slice_ang));
                vec3 tang_3d = normalize(vec3(tang_2d.x, tang_2d.y, 0.15));
                vec3 hvec = normalize(light_dir + vec3(0.0, 0.0, 1.0));
                float t_dot_h = dot(tang_3d, hvec);
                float aniso = pow(max(1.0 - abs(t_dot_h), 0.0001), 3.6);
                float band_wave = 0.82 + 0.18 * sin(q.x * 16.0 - t * 1.4 + s.id);

                float label_soft = 1.0 - smoothstep(0.11, 0.22, abs(r - 0.70));
                float sheen_val = aniso * stitch_sheen * mix(0.42, 0.20, label_soft) * band_wave;

                vec3 gold_base = accent * (0.86 + 0.16 * ridge + 0.06 * (thread_jit - 0.5));
                vec3 gold_silk = gold_base + vec3(0.32, 0.27, 0.12) * sheen_val;

                float bevel_edge = 1.0 - smoothstep(0.0, 0.022, abs(d_patch));
                float cord_twist = 0.5 + 0.5 * sin((q.x + q.y) * 95.0);
                vec3 cord_col = mix(accent * 0.70, vec3(0.98, 0.87, 0.48), cord_twist * 0.72);
                gold_silk = mix(gold_silk, cord_col, bevel_edge * 0.78);

                float inner_outline = 1.0 - smoothstep(0.0, 0.005 + px * 1.4, abs(d_patch + 0.002));
                gold_silk = mix(gold_silk, vec3(0.34, 0.22, 0.06), inner_outline * 0.55);

                col = mix(col, clamp(gold_silk, 0.0, 1.0), cov_patch);
            }
        }

        lay(o, clamp(col, 0.0, 1.0), cov_fabric * 0.99);
    }

    float d_wood = max(d_hoop_outer, d_hoop_inner);
    float cov_wood = cover(d_wood * sc) * vis;
    if (cov_wood > 0.001) {
        float ang = safe_atan(ps.x, ps.y);
        float hoop_t = clamp((r - 0.946) / 0.126, 0.0, 1.0);
        float profile_curve = sin(hoop_t * 3.14159);
        float radial_slope = (hoop_t - 0.5) * 1.5;
        vec2 rdir = safe_norm2(ps);
        vec3 n_wood = normalize(vec3(rdir.x * radial_slope, rdir.y * radial_slope, 0.85));
        float ndl = clamp(dot(n_wood, light_dir), 0.0, 1.0);
        float spec = pow(max(dot(n_wood, normalize(light_dir + vec3(0.0, 0.0, 1.0))), 0.0001), 16.0);

        float grain = sin(r * 135.0 + sin(ang * 4.0) * 2.2 + noise(vec2(ang * 3.0, r * 25.0)) * 4.0) * 0.5 + 0.5;
        float fine_pore = (noise(vec2(ang * 24.0, r * 90.0)) - 0.5) * 0.08;
        vec3 w_col = wood_col * (0.74 + 0.34 * ndl + 0.14 * profile_curve);
        w_col *= 0.90 + 0.16 * grain;
        w_col += vec3(fine_pore) + vec3(0.26, 0.20, 0.12) * spec * 0.35;

        float split_seam = 1.0 - smoothstep(0.0, 0.007 + px * 1.6, abs(r - 0.998));
        w_col = mix(w_col, wood_col * 0.34, split_seam * 0.88);

        if (brass_clasp) {
            float top_gap = (1.0 - smoothstep(0.022, 0.036, abs(ps.x))) * smoothstep(0.992, 1.008, ps.y);
            w_col = mix(w_col, vec3(0.09, 0.07, 0.05), top_gap * 0.92);
        }

        float edge_dark = 1.0 - smoothstep(0.0, px * 2.0 + 0.005, abs(d_wood));
        w_col = mix(w_col, wood_col * 0.42, edge_dark * 0.65);

        lay(o, clamp(w_col, 0.0, 1.0), cov_wood * 0.995);
    }

    if (brass_clasp) {
        float cov_rod = cover(d_rod * sc) * fade_outer * vis;
        if (cov_rod > 0.001) {
            float threads = sin(ps.x * 235.0 + ps.y * 42.0);
            vec3 rod_col = brass_shading(ps, vec2(ps.x, 1.186), threads * 0.85, light_dir);
            float rod_edge = 1.0 - smoothstep(0.0, px * 1.8 + 0.004, abs(d_rod));
            rod_col = mix(rod_col, vec3(0.24, 0.17, 0.06), rod_edge * 0.65);
            lay(o, rod_col, cov_rod * 0.995);
        }

        float d_lugs = min(d_lug_l, d_lug_r);
        float cov_lugs = cover(d_lugs * sc) * fade_outer * vis;
        if (cov_lugs > 0.001) {
            vec2 lug_c = vec2(ps.x < 0.0 ? -0.064 : 0.064, 1.148);
            vec3 lug_col = brass_shading(ps, lug_c, 0.0, light_dir);
            float rivet = 1.0 - smoothstep(0.008, 0.014, length(ps - vec2(lug_c.x, 1.095)));
            lug_col = mix(lug_col, vec3(0.45, 0.34, 0.14), rivet * 0.55);
            float lug_edge = 1.0 - smoothstep(0.0, px * 1.8 + 0.004, abs(d_lugs));
            lug_col = mix(lug_col, vec3(0.24, 0.16, 0.06), lug_edge * 0.65);
            lay(o, lug_col, cov_lugs * 0.995);
        }

        float cov_cap = cover(d_cap * sc) * fade_outer * vis;
        if (cov_cap > 0.001) {
            vec3 cap_col = brass_shading(ps, vec2(-0.145, 1.186), 0.0, light_dir);
            lay(o, cap_col, cov_cap * 0.995);
        }

        float cov_nut = cover(d_nut * sc) * fade_outer * vis;
        if (cov_nut > 0.001) {
            float knurl = sin(ps.y * 195.0) * 0.75;
            vec3 nut_col = brass_shading(ps, vec2(0.206, 1.186), knurl, light_dir);
            float nut_edge = 1.0 - smoothstep(0.0, px * 1.8 + 0.004, abs(d_nut));
            nut_col = mix(nut_col, vec3(0.24, 0.16, 0.06), nut_edge * 0.65);
            lay(o, nut_col, cov_nut * 0.995);
        }
    }

    float d_hub = r - 0.406;
    float hub_sh = exp(-max(d_hub, 0.0) * 42.0) * (1.0 - smoothstep(0.0, 0.065, d_hub)) * 0.28 * vis;
    lay(o, vec3(0.14, 0.10, 0.07), hub_sh);

    float cov_hub = cover(d_hub * sc) * vis;
    if (cov_hub > 0.001) {
        float h_tex = linen_texture(ps * 1.05 + vec2(0.4, -0.3), weave_scale);
        float pillow = 1.0 - smoothstep(0.24, 0.405, r) * 0.10;
        vec3 hub_col = (mix(linen_col, vec3(0.98, 0.95, 0.89), 0.30) + vec3(h_tex)) * pillow;

        float ang_h = safe_atan(ps.x, ps.y);
        float chain = 0.5 + 0.5 * sin(ang_h * 42.0);
        float chain_ring = 1.0 - smoothstep(0.0, 0.0085 + px * 1.6, abs(r - 0.394));
        vec3 chain_col = mix(wood_col * 0.68, accent * 0.92, chain * 0.65);
        hub_col = mix(hub_col, chain_col, chain_ring * 0.90);

        float inner_st = 1.0 - smoothstep(0.0, 0.004 + px * 1.4, abs(r - 0.372));
        float inner_dash = smoothstep(0.25, 0.45, 0.5 + 0.5 * sin(ang_h * 36.0));
        hub_col = mix(hub_col, vec3(0.55, 0.22, 0.18), inner_st * inner_dash * 0.62);

        lay(o, clamp(hub_col, 0.0, 1.0), cov_hub * 0.995);
    }

    float parc = progress_arc(p, 0.432, 0.022) * vis;
    if (parc > 0.001) {
        float ang_p = safe_atan(p.x, p.y);
        float whip = 0.82 + 0.18 * sin(ang_p * 72.0 + r_raw * 35.0);
        vec3 arc_col = mix(vec3(0.68, 0.18, 0.16), accent, 0.38) * whip;
        lay(o, clamp(arc_col, 0.0, 1.0), parc * 0.98);
    }

    float pick_aura = hp * exp(-max(d_sil, 0.0) * 18.0) * (1.0 - smoothstep(1.08, 1.48, r_raw)) * vis;
    o.rgb += accent * pick_aura * 0.16 * (1.0 - cov_wood);

    return o;
}
