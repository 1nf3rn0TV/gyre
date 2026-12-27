vec3 ground(vec2 p) {
    float r = length(p);
    vec3 vellum = vec3(0.898, 0.843, 0.737);
    float skin_mottle = (fbm(p * 3.8) - 0.5) * 0.065;
    float fine_grain = (noise(p * 48.0) - 0.5) * 0.022;
    float line_y = abs(fract(p.y * 6.0 + 0.5) - 0.5);
    float rubric_rule = (1.0 - smoothstep(0.0, 0.018, line_y)) * 0.11;
    float margin_x = (1.0 - smoothstep(0.0, 0.008, abs(abs(p.x) - 1.32))) * 0.14;
    float candle_vig = smoothstep(0.35, 1.90, r);
    vec3 col = vellum + vec3(skin_mottle + fine_grain) - vec3(0.075, 0.065, 0.055) * candle_vig;
    col = mix(col, vec3(0.66, 0.25, 0.22), max(rubric_rule, margin_x));
    return clamp(col, 0.0, 1.0);
}

float safe_atan(float a, float b) {
    return atan(a, b + (abs(a) + abs(b) < 0.00001 ? 0.00001 : 0.0));
}

float gothic_finial(vec2 q_local, float width_scale, float px_w) {
    vec2 g = vec2(q_local.x / max(width_scale, 0.45), q_local.y);
    float stem = length(vec2(g.x * 2.2, clamp(g.y, -0.025, 0.025) - g.y)) - 0.007;
    float bud_c = length(g - vec2(0.0, 0.024)) - 0.011;
    float bud_l = length(g - vec2(-0.016, 0.008)) - 0.009;
    float bud_r = length(g - vec2(0.016, 0.008)) - 0.009;
    float d = min(min(stem, bud_c), min(bud_l, bud_r));
    return 1.0 - smoothstep(0.0, 0.005 + px_w * 1.4, d);
}

vec2 safe_norm2(vec2 v) {
    float lv = length(v);
    return (lv > 0.0001) ? (v / lv) : vec2(0.0, 1.0);
}

float wax_outer_radius(float ang, float u, float hp, float drip_amt) {
    float pour = 0.042 * cos(ang * 3.0 + 0.55)
               + 0.030 * sin(ang * 5.0 - 1.15)
               + 0.020 * cos(ang * 7.0 + 2.10)
               + 0.011 * sin(ang * 11.0 - 0.40);
    float d1 = sin((ang - 2.35) * 0.5);
    float d2 = sin((ang + 0.98) * 0.5);
    float d3 = sin((ang - 0.35) * 0.5);
    float drips = exp(-d1 * d1 * 26.0) * 0.115
                + exp(-d2 * d2 * 32.0) * 0.088
                + exp(-d3 * d3 * 40.0) * 0.055;
    float scallop = 0.024 * cos(u * 3.14159);
    float hover_swell = 0.032 * hp * cos(u * 1.57079);
    return 1.035 + (pour + drips) * drip_amt + scallop + hover_swell;
}

vec3 hammered_gold(vec2 q, vec3 n_surf, vec3 ldir, float t) {
    vec3 hvec = normalize(ldir + vec3(0.0, 0.0, 1.0));
    float ndl = clamp(dot(n_surf, ldir), 0.0, 1.0);
    float spec = pow(max(dot(n_surf, hvec), 0.0001), 20.0);
    float dimple = (noise(q * 36.0) - 0.5) * 0.10;
    float micro = (noise(q * 115.0) - 0.5) * 0.05;
    float candle = 0.95 + 0.05 * sin(t * 3.6 + q.x * 5.0 + q.y * 4.0);
    vec3 g_shadow = accent * 0.72;
    vec3 g_mid = accent * (0.98 + dimple + micro);
    vec3 g_bright = mix(accent, vec3(1.0, 0.94, 0.68), 0.72);
    vec3 col = mix(g_shadow, g_mid, 0.32 + 0.68 * ndl);
    col = mix(col, g_bright, clamp(spec * 0.52, 0.0, 0.52));
    return clamp(col * candle, 0.0, 1.0);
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

    Slice s = slice_at(p, (1.0 - open) * 0.30);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);

    float t = time * speed;
    float hw = max(s.width * 0.5, 0.001);
    float u = clamp(s.angle / hw, -1.0, 1.0);
    float ang = safe_atan(ps.x, ps.y);

    float r_wax = wax_outer_radius(ang, u, hp, drip_organic);
    float d_wax = r - r_wax;
    float fade_outer = 1.0 - smoothstep(1.26, 1.62, r_raw);

    float flicker = 0.03 * sin(t * 4.3) + 0.02 * cos(t * 7.1);
    vec2 m_dir = mouse_on > 0.5 ? safe_norm2(mouse) : vec2(-0.42 + flicker, 0.76 - flicker * 0.5);
    vec3 light_dir = normalize(vec3(m_dir.x * 0.62, m_dir.y * 0.62, 0.76));

    vec4 o = vec4(0.0);

    vec2 sh_off = vec2(0.028, -0.040);
    float d_sh = d_wax + dot(safe_norm2(ps), sh_off) * 0.75;
    float drop_sh = exp(-max(d_sh, 0.0) * 14.0) * (1.0 - smoothstep(0.0, 0.25, d_sh));
    drop_sh *= (desktop ? 0.52 : 0.40) * fade_outer * vis;
    lay(o, vec3(0.08, 0.02, 0.02), drop_sh);

    float cov_wax = cover(d_wax * sc) * vis;
    if (cov_wax > 0.001) {
        float basin_r = 0.885;
        float lip_w = max(r_wax - basin_r, 0.04);
        float lip_t = clamp((r - basin_r) / lip_w, 0.0, 1.0);
        float in_lip = smoothstep(basin_r - 0.025, basin_r + 0.015, r);

        float lip_slope = cos(lip_t * 3.14159) * 1.45;
        float eps_a = 0.035;
        float r_wax_a = wax_outer_radius(ang + eps_a, u, hp, drip_organic);
        float ang_slope = (r_wax_a - r_wax) / eps_a;

        vec2 rdir = safe_norm2(ps);
        vec2 tdir = vec2(-rdir.y, rdir.x);

        float ray_val = 0.0;
        float ray_grad = 0.0;
        if (sunburst) {
            float ray_wave = sin(r * 22.0) * 0.42;
            float ray_ph = u * 9.42477 + ray_wave;
            ray_val = sin(ray_ph) * smoothstep(0.44, 0.52, r) * (1.0 - smoothstep(0.82, 0.88, r));
            ray_grad = cos(ray_ph) * 0.35 * smoothstep(0.44, 0.52, r) * (1.0 - smoothstep(0.82, 0.88, r));
        }

        float label_calm = 1.0 - smoothstep(0.10, 0.20, abs(r - 0.68));
        float relief_scale = mix(1.0, 0.32, label_calm);

        vec2 grad_xy = rdir * (lip_slope * in_lip) + tdir * (ang_slope * 1.8 * in_lip + ray_grad * (1.0 - in_lip) * relief_scale);
        float ledge_slope = -1.2 * (1.0 - smoothstep(0.0, 0.026, abs(r - basin_r)));
        grad_xy += rdir * ledge_slope;

        vec3 n_wax = normalize(vec3(grad_xy.x * 0.65, grad_xy.y * 0.65, 1.0));
        vec3 hvec = normalize(light_dir + vec3(0.0, 0.0, 1.0));
        float ndl = clamp(dot(n_wax, light_dir), 0.0, 1.0);
        float spec = pow(max(dot(n_wax, hvec), 0.0001), 30.0) * wax_gloss;

        float marble = fbm(ps * 4.8 + vec2(1.7, -2.3));
        float sss = sin(lip_t * 3.14159) * in_lip * (0.45 + 0.55 * ndl);

        vec3 wax_dark = wax_col * 0.58;
        vec3 wax_mid = wax_col * (0.92 + 0.22 * marble);
        vec3 wax_sss = mix(wax_col, vec3(0.88, 0.18, 0.16), 0.45);
        vec3 col_wax = mix(wax_dark, wax_mid, 0.32 + 0.68 * ndl);
        col_wax = mix(col_wax, wax_sss, sss * 0.42);
        col_wax *= 1.0 + ray_val * 0.12 * relief_scale;
        col_wax += vec3(1.0, 0.88, 0.78) * spec * (0.14 + 0.52 * in_lip) * mix(1.0, 0.35, label_calm);

        float basin_ao = 1.0 - 0.32 * (1.0 - smoothstep(0.0, 0.045, abs(r - (basin_r - 0.015)))) * (1.0 - in_lip);
        col_wax *= basin_ao;

        vec3 col_gold = hammered_gold(ps, n_wax, light_dir, t);
        col_gold *= 1.0 + ray_val * 0.09 * relief_scale;

        float in_basin = 1.0 - in_lip;
        vec3 col = mix(col_wax, col_gold, h * in_basin);
        col = mix(col, mix(col_wax, col_gold * 0.92, 0.32), h * in_lip);

        float seam_ang = max(hw - abs(s.angle), 0.0);
        float seam_dist = seam_ang * r;
        float seam_rib = (1.0 - smoothstep(0.0, 0.009 + px * 1.6, seam_dist)) * in_basin * smoothstep(0.43, 0.46, r);

        float cusp_r = 0.835 - 0.032 * abs(u) + 0.016 * cos(u * 9.42477);
        float cusp_line = (1.0 - smoothstep(0.0, 0.0075 + px * 1.6, abs(r - cusp_r))) * in_basin;

        float inner_arch_r = 0.492 + 0.018 * cos(u * 3.14159);
        float inner_arch = (1.0 - smoothstep(0.0, 0.006 + px * 1.5, abs(r - inner_arch_r))) * in_basin;

        float slice_arc_w = s.width * 0.84;
        float fin_ok = smoothstep(0.14, 0.28, slice_arc_w);
        vec2 q_fin = vec2(s.angle * r, r - 0.842);
        float finial = gothic_finial(q_fin, clamp(slice_arc_w * 1.8, 0.5, 1.15), px) * fin_ok * in_basin;

        float bead_ph = fract(ang * 48.0 / TAU) - 0.5;
        float bead_d = length(vec2(bead_ph * (TAU * basin_r / 48.0), r - basin_r));
        float bead_ring = 1.0 - smoothstep(0.011, 0.017 + px * 1.4, bead_d);

        float crackle = smoothstep(0.68, 0.86, noise(ps * 28.0 + vec2(3.1, 5.7))) * in_lip * (1.0 - smoothstep(0.0, 0.075, abs(r - (basin_r + 0.04))));

        float filigree_a = max(seam_rib * 0.92, max(cusp_line * 0.80, inner_arch * 0.72));
        float filigree_b = max(bead_ring * 0.96, max(finial * 0.92, crackle * 0.45));
        float filigree_mask = clamp(max(filigree_a, filigree_b) * clamp(gold_leaf, 0.0, 1.2), 0.0, 1.0);
        vec3 fili_col = mix(hammered_gold(ps * 1.3, n_wax, light_dir, t), vec3(0.45, 0.07, 0.08), h * (1.0 - bead_ring) * 0.78);
        col = mix(col, fili_col, filigree_mask);

        float outer_rim_dark = 1.0 - smoothstep(0.0, 0.016 + px * 2.0, abs(d_wax));
        col = mix(col, wax_col * 0.42, outer_rim_dark * 0.75);

        lay(o, clamp(col, 0.0, 1.0), cov_wax * 0.995);
    }

    float d_hub = r - 0.405;
    float hub_sh = exp(-max(d_hub, 0.0) * 38.0) * (1.0 - smoothstep(0.0, 0.07, d_hub)) * 0.38 * vis;
    lay(o, vec3(0.10, 0.02, 0.02), hub_sh);

    float cov_hub = cover(d_hub * sc) * vis;
    if (cov_hub > 0.001) {
        float vel_tex = (noise(ps * 46.0) - 0.5) * 0.032;
        float dish = 1.0 - smoothstep(0.24, 0.40, r) * 0.08;
        vec3 vellum_hub = (vec3(0.953, 0.902, 0.796) + vec3(vel_tex)) * dish;

        float gold_bezel = 1.0 - smoothstep(0.0, 0.014 + px * 1.6, abs(r - 0.398));
        vec3 bezel_col = hammered_gold(ps, normalize(vec3(ps.x, ps.y, 1.0)), light_dir, t);
        vellum_hub = mix(vellum_hub, bezel_col, gold_bezel * 0.95);

        float rub_ring = 1.0 - smoothstep(0.0, 0.005 + px * 1.4, abs(r - 0.376));
        vellum_hub = mix(vellum_hub, wax_col * 1.15, rub_ring * 0.80);

        vec2 p4 = abs(ps);
        float corner_dot = 1.0 - smoothstep(0.010, 0.016, length(p4 - vec2(0.245, 0.245)));
        vellum_hub = mix(vellum_hub, bezel_col, corner_dot * clamp(gold_leaf, 0.0, 1.0) * 0.85);

        lay(o, clamp(vellum_hub, 0.0, 1.0), cov_hub * 0.995);
    }

    float parc = progress_arc(p, 0.436, 0.023) * vis;
    if (parc > 0.001) {
        float arc_flick = 0.92 + 0.08 * sin(t * 4.0 + p.x * 12.0 - p.y * 12.0);
        vec3 arc_col = mix(accent * 1.12, vec3(1.0, 0.90, 0.55), 0.32) * arc_flick;
        lay(o, clamp(arc_col, 0.0, 1.0), parc * 0.98);
    }

    float wax_glow = hp * exp(-max(d_wax, 0.0) * 16.0) * (1.0 - smoothstep(1.18, 1.56, r_raw)) * vis;
    o.rgb += accent * wax_glow * 0.22 * (1.0 - cov_wax * 0.65);

    return o;
}
