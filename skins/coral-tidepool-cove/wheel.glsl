float safe_atan(float y, float x) {
    return (abs(x) + abs(y) < 0.00001) ? 0.0 : atan(y, x + 0.000001);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, s, -s, c);
}

float caustic_layer(vec2 uv, float t) {
    vec2 a = rot2(0.42) * uv * 5.4 + vec2(t * 0.52, -t * 0.36);
    vec2 b = rot2(1.58) * uv * 6.1 + vec2(-t * 0.44, t * 0.49);
    a += 0.58 * vec2(sin(b.y + t * 0.35), cos(b.x - t * 0.28));
    b += 0.54 * vec2(cos(a.y - t * 0.31), sin(a.x + t * 0.39));
    float w1 = 1.0 - abs(sin(a.x) * cos(a.y));
    float w2 = 1.0 - abs(cos(b.x) * sin(b.y));
    return pow(clamp(w1, 0.0, 1.0), 4.2) * 0.55 + pow(clamp(w2, 0.0, 1.0), 4.5) * 0.55;
}

vec3 ground(vec2 p) {
    float r = length(p);
    float sand_wave = sin(p.x * 11.0 + p.y * 4.5 + noise(p * 3.2) * 3.5);
    vec3 abyss = vec3(0.027, 0.118, 0.149);
    vec3 seabed = mix(abyss, vec3(0.085, 0.225, 0.255), 0.35 + 0.25 * sand_wave);
    float cweb = caustic_layer(p * 0.85, time * 0.55);
    vec3 col = seabed + mix(lagoon, accent, 0.55) * cweb * 0.16 * (1.0 - smoothstep(0.6, 1.8, r));
    return col;
}

float reef_outer_radius(float ang, Slice s, float hp) {
    float half_w = max(0.5 * s.width, 0.001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float cove_org = 0.036 * sin(ang * 3.0 + 0.65) + 0.022 * cos(ang * 5.0 - 0.90);
    float promontory = 0.048 * pow(u, 2.2);
    float fan_scallop = 0.022 * cos(u * 3.14159);
    float polyp_n = max(count * 4.0, 22.0);
    float polyps = 0.015 * sin(ang * polyp_n + 0.4 * sin(ang * 7.0));
    return 0.975 + cove_org + promontory + fan_scallop + polyps + 0.032 * hp * (1.0 - u * u);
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
    float turn = (1.0 - open) * 0.30;
    vec2 q = rot2(turn) * (p / sc);
    float qr = length(q);
    float ang = safe_atan(q.x, q.y);

    Slice s = slice_at(p, (1.0 - open) * 0.30);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.001);

    vec2 m_loc = rot2(turn) * (mouse / sc);
    vec2 lpos = mix(vec2(-0.48, 0.80), m_loc * 0.82, mouse_on * 0.62);
    vec2 l2 = lpos - q;
    vec3 ldir3 = normalize(vec3(l2 / max(length(l2), 0.0001) * 0.78, 0.78));

    float r_outer = reef_outer_radius(ang, s, hp);
    float d_reef = qr - r_outer;
    float edge_fade = 1.0 - smoothstep(1.26, 1.64, r_raw);

    float tide_shad = (1.0 - smoothstep(-0.04, 0.25, d_reef + 0.022)) * 0.46 * fade_open * edge_fade;
    lay(o, vec3(0.015, 0.068, 0.090), tide_shad);

    float sea_halo = exp(-max(d_reef, 0.0) * 14.0) * (0.14 + 0.20 * hp) * fade_open * edge_fade;
    vec3 light_add = accent * sea_halo * 0.45;

    float d_mouse = length(q - m_loc);
    vec2 m_dir = (q - m_loc) / max(d_mouse, 0.0001);
    float m_ring = cos(d_mouse * 34.0 - time * 5.4) * exp(-d_mouse * 3.8) * mouse_on;

    vec2 swell = vec2(
        cos(q.x * 9.5 + q.y * 5.2 + time * 1.45),
        sin(q.y * 8.8 - q.x * 6.0 + time * 1.25)
    );
    vec2 w_grad = swell * 0.42 + m_dir * m_ring * 0.85;
    vec2 ref_off = w_grad * 0.052 * ripple_bend;

    vec3 bg_sharp = backdrop(p + ref_off, 0.032);
    vec3 bg_soft = backdrop(p + ref_off * 1.55, 0.135);

    float body_mask = cover(d_reef * sc) * fade_open;
    if (body_mask > 0.001) {
        float reef_fbm = fbm(q * 6.2 + vec2(0.7, -0.4));
        float r_basin = r_outer - (0.118 + 0.024 * reef_fbm);
        float basin_t = clamp((r_basin - qr) / 0.18, 0.0, 1.0);

        float sand_rip = 0.5 + 0.5 * sin(q.x * 19.0 + q.y * 7.5 + reef_fbm * 5.0);
        vec3 sand_col = mix(vec3(0.24, 0.29, 0.25), vec3(0.42, 0.46, 0.36), sand_rip);
        vec3 deep_water = mix(lagoon * 0.30, lagoon * 0.68, 0.35 + 0.35 * (1.0 - basin_t));
        vec3 bed_under = mix(deep_water, mix(lagoon * 0.62, sand_col * 0.48, 0.45), (1.0 - basin_t) * 0.62);

        vec3 bg_refract = mix(bg_sharp, bg_soft, 0.38);
        vec3 bg_absorbed = bg_refract * mix(vec3(0.14, 0.38, 0.44), vec3(0.24, 0.52, 0.56), 1.0 - basin_t);
        vec3 water_col = mix(bg_absorbed, bed_under, desktop ? 0.78 : 0.66);

        float c1 = caustic_layer(q + w_grad * 0.045, time * 0.85);
        float c2 = caustic_layer(q * 1.38 - w_grad * 0.035 + vec2(1.7, -0.9), -time * 0.62);
        float cweb = clamp(c1 * 0.68 + c2 * 0.48, 0.0, 1.35);

        float lbl_calm = smoothstep(0.06, 0.17, abs(qr - 0.665));
        float caust_vis = (0.34 + 0.66 * lbl_calm) * caustics;
        vec3 caust_col = mix(accent, vec3(0.76, 1.0, 0.96), 0.45);
        water_col += caust_col * cweb * 0.24 * caust_vis;

        vec3 n_water = normalize(vec3(w_grad * 0.28, 1.0));
        float w_spec = pow(max(dot(reflect(-ldir3, n_water), vec3(0.0, 0.0, 1.0)), 0.0), 34.0);
        water_col += vec3(0.88, 1.0, 0.99) * w_spec * 0.22 * (0.35 + 0.65 * lbl_calm);

        float dist_div_arc = max(half_w - abs(s.angle), 0.0) * qr;
        float spur_mask = (1.0 - smoothstep(0.012, 0.032, dist_div_arc)) * smoothstep(0.43, 0.48, qr);
        float foam_dot = smoothstep(0.56, 0.82, noise(q * 28.0 + vec2(time * 0.5, -time * 0.4)));
        vec3 spur_col = mix(vec3(0.07, 0.26, 0.31), mix(coral_rim * 0.62, vec3(0.78, 0.96, 0.95), foam_dot * 0.65), 0.48);
        water_col = mix(water_col, spur_col, spur_mask * 0.82);

        float shore_foam = (1.0 - smoothstep(0.0, 0.042, abs(qr - r_basin)))
            * (0.55 + 0.45 * sin(ang * 24.0 + time * 2.2 + reef_fbm * 6.0));
        water_col = mix(water_col, vec3(0.72, 0.97, 0.96), clamp(shore_foam, 0.0, 1.0) * 0.42);

        if (h > 0.001) {
            float slice_inner = smoothstep(0.016, 0.040, dist_div_arc) * smoothstep(0.425, 0.460, qr)
                * (1.0 - smoothstep(r_basin - 0.03, r_basin + 0.01, qr));
            vec3 sun_aqua = mix(accent, vec3(0.78, 0.99, 0.96), 0.48);
            vec3 picked_pool = mix(sun_aqua * 0.88, vec3(0.86, 1.0, 0.98), cweb * 0.24 * caustics * (0.30 + 0.70 * lbl_calm));
            picked_pool += bg_refract * vec3(0.06, 0.14, 0.14) * 0.35;
            water_col = mix(water_col, picked_pool, h * slice_inner * 0.94);
            light_add += caust_col * cweb * h * slice_inner * 0.22 * lbl_calm * caustics * body_mask;
        }

        float rim_mask = smoothstep(r_basin - 0.018, r_basin + 0.018, qr);
        if (rim_mask > 0.001) {
            float brain = sin(q.x * 26.0 + reef_fbm * 7.2) * cos(q.y * 26.0 - reef_fbm * 6.5);
            float ridge = smoothstep(-0.35, 0.55, brain);
            float rim_t = clamp((qr - r_basin) / max(r_outer - r_basin, 0.01), 0.0, 1.0);
            float rim_dome = sin(rim_t * 3.14159);
            vec3 n_coral = normalize(vec3(
                (q / max(qr, 0.0001)) * (rim_t - 0.45) * 1.15 + vec2(brain, -brain) * 0.28,
                max(rim_dome, 0.30)
            ));
            float c_ndl = max(dot(n_coral, ldir3), 0.0);
            float wet_glaze = pow(max(dot(reflect(-ldir3, n_coral), vec3(0.0, 0.0, 1.0)), 0.0), 22.0);

            vec3 limestone = vec3(0.46, 0.42, 0.38) * (0.65 + 0.45 * c_ndl);
            vec3 coral_base = mix(coral_rim * 0.52, mix(coral_rim, vec3(1.0, 0.72, 0.56), 0.32), ridge);
            coral_base *= (0.60 + 0.52 * c_ndl);
            float polyp_patch = smoothstep(0.28, 0.68, reef_fbm + 0.25 * sin(ang * max(count, 4.0) * 2.0));
            float rim_h = h * smoothstep(0.012, 0.045, dist_div_arc);
            vec3 rim_col = mix(limestone, coral_base, 0.48 + 0.46 * polyp_patch);
            rim_col = mix(rim_col, mix(coral_rim, vec3(1.0, 0.82, 0.66), 0.45) * 1.15, rim_h * 0.45);
            rim_col += vec3(0.88, 0.98, 0.97) * wet_glaze * 0.38;

            water_col = mix(water_col, rim_col, rim_mask);
            light_add += coral_rim * rim_h * rim_mask * (0.20 + 0.25 * ridge) * body_mask;
        }

        float shell_ring = smoothstep(0.388, 0.402, qr) * (1.0 - smoothstep(0.438, 0.454, qr));
        if (shell_ring > 0.001) {
            float flute_n = max(count * 3.0, 24.0);
            float flute = 0.5 + 0.5 * cos(ang * flute_n);
            vec3 shell_col = mix(vec3(0.14, 0.34, 0.39), vec3(0.68, 0.84, 0.84), 0.35 + 0.45 * flute);
            water_col = mix(water_col, shell_col, shell_ring * 0.94);
        }

        float pearl_mask = 1.0 - smoothstep(0.394, 0.412, qr);
        if (pearl_mask > 0.001) {
            float pr = clamp(qr / 0.41, 0.0, 1.0);
            float pz = sqrt(max(1.0 - pr * pr, 0.04));
            vec3 n_pearl = normalize(vec3(q / 0.41 * 0.85, pz));
            float p_ndl = max(dot(n_pearl, ldir3), 0.0);
            float p_fres = pow(max(1.0 - pz, 0.0), 2.1);
            float p_spec = pow(max(dot(n_pearl, normalize(ldir3 + vec3(0.0, 0.0, 1.0))), 0.0), 18.0);

            vec3 pearl_col = mix(vec3(0.84, 0.93, 0.94), vec3(0.985, 0.996, 0.995), 0.45 + 0.45 * p_ndl);
            if (pearlescence) {
                float nacre_phase = p_fres * 0.85 + dot(n_pearl.xy, ldir3.xy) * 0.32 + time * 0.07;
                vec3 nacre = 0.5 + 0.5 * cos(TAU * (nacre_phase + vec3(0.0, 0.33, 0.67)));
                vec3 soft_nacre = mix(vec3(0.95, 0.98, 0.98), nacre, 0.42);
                pearl_col = mix(pearl_col, soft_nacre, p_fres * 0.55);
            }
            pearl_col += vec3(1.0, 1.0, 0.99) * p_spec * 0.24 * smoothstep(0.18, 0.38, qr);
            water_col = mix(water_col, pearl_col, pearl_mask);
        }

        lay(o, water_col, body_mask * (desktop ? 0.992 : 0.985));
    }

    float prog = progress_arc(p, 0.422 * sc, 0.014 * sc) * fade_open;
    if (prog > 0.001) {
        vec3 tide_glow = mix(accent, vec3(0.82, 1.0, 0.97), 0.32);
        lay(o, tide_glow, prog);
        light_add += accent * prog * 0.55;
    }

    float c_safe = max(count, 2.0);
    float step_a = TAU / c_safe;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float fi = float(i);
        float hi = clamp(heat(fi), 0.0, 1.0);
        float ba = (fi + 0.5) * step_a;
        float sway = 0.025 * sin(time * 2.0 + fi * 1.7);
        vec2 bud_pos = vec2(sin(ba + sway), cos(ba + sway)) * (0.995 + 0.025 * sin(ba * 3.0 + 0.65));
        float d_bud = length(q - bud_pos) - (0.036 + 0.012 * hi);
        float bud_m = cover(d_bud * sc) * fade_open * edge_fade;
        if (bud_m > 0.001) {
            float b_dome = clamp(-d_bud / 0.042, 0.0, 1.0);
            vec3 bud_col = mix(coral_rim * 0.72, mix(coral_rim, vec3(1.0, 0.85, 0.68), 0.55), b_dome);
            bud_col = mix(bud_col, mix(accent, vec3(1.0, 0.92, 0.78), 0.45), hi * 0.45);
            lay(o, bud_col, bud_m * 0.96);
        }

        float bub_life = fract(time * (0.22 + 0.04 * mod(fi, 3.0)) + fi * 0.31);
        float bub_a = fi * step_a + 0.14 * sin(time * 1.9 + fi * 2.4);
        float bub_r = mix(0.46, 0.88, bub_life);
        vec2 bub_p = vec2(sin(bub_a), cos(bub_a)) * bub_r;
        float d_bub = length(q - bub_p) - (0.011 + 0.007 * sin(bub_life * 3.14159));
        float bub_ring = (1.0 - smoothstep(0.001, 0.006, abs(d_bub))) * sin(bub_life * 3.14159);
        float bub_glint = exp(-length(q - (bub_p + vec2(-0.004, 0.004))) * 140.0) * sin(bub_life * 3.14159);
        light_add += vec3(0.75, 0.99, 0.98) * (bub_ring * 0.28 + bub_glint * 0.55) * (0.55 + 0.45 * hi) * fade_open * edge_fade;
    }

    o.rgb += light_add * edge_fade * fade_open;
    return o;
}
