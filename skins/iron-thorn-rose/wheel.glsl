float safe_atan(float y, float x) {
    return (abs(x) + abs(y) < 0.00001) ? 0.0 : atan(y, x + 0.000001);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, s, -s, c);
}

float sd_taper_seg(vec2 p, vec2 a, vec2 b, float ra, float rb) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.00001), 0.0, 1.0);
    return length(pa - ba * h) - mix(ra, rb, h);
}

vec3 ground(vec2 p) {
    float r = length(p);
    float stone = noise(p * 11.0) * 0.6 + noise(p * 27.0) * 0.4;
    vec3 obsidian = vec3(0.055, 0.028, 0.040);
    vec3 hearth = mix(velvet * 0.28, candle * 0.14, 0.35);
    float flick = 0.92 + 0.08 * sin(time * 5.2 + 0.6 * sin(time * 11.3));
    vec3 col = obsidian * (0.85 + 0.30 * stone);
    col += hearth * exp(-r * r * 1.15) * flick;
    return col;
}

float gothic_arch_r(float u, float hp) {
    float point_arch = pow(max(1.0 - u, 0.0), 1.38);
    float ogee = 0.018 * sin(u * 3.14159);
    return 0.875 + 0.162 * point_arch + ogee + 0.030 * hp * (1.0 - u * u);
}

float thorn_crown_sdf(vec2 q, float qr, Slice s, float hp) {
    float half_w = max(0.5 * s.width, 0.001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float r_arch = gothic_arch_r(u, hp);
    float d_arch = qr - r_arch;

    float arc_x = s.angle * qr;
    float tip_len = (0.175 + 0.032 * hp) * thorn_len;
    float r_base = gothic_arch_r(0.0, hp) - 0.035;
    float d_crest = sd_taper_seg(
        vec2(arc_x, qr),
        vec2(0.0, r_base),
        vec2(0.0, r_base + tip_len),
        0.040,
        0.0025
    );

    float d_barb_side = sd_taper_seg(
        vec2(abs(arc_x), qr),
        vec2(0.038, r_base + 0.010),
        vec2(0.092 + 0.025 * thorn_len, r_base + 0.068 * thorn_len),
        0.020,
        0.002
    );

    float div_arc = max(half_w - abs(s.angle), 0.0) * qr;
    float r_div = gothic_arch_r(1.0, hp);
    float d_div_thorn = sd_taper_seg(
        vec2(div_arc, qr),
        vec2(0.0, r_div - 0.025),
        vec2(0.0, r_div + 0.115 * thorn_len),
        0.026,
        0.0025
    );

    float d_hook = sd_taper_seg(
        vec2(div_arc, qr),
        vec2(0.015, r_div + 0.010),
        vec2(0.072 * thorn_len, r_div + 0.062 * thorn_len),
        0.016,
        0.002
    );

    float d_iron_ext = min(min(d_crest, d_barb_side), min(d_div_thorn, d_hook));
    return min(d_arch, d_iron_ext);
}

vec3 forged_iron_shade(vec2 q, float ridge, vec3 ldir3, vec3 candle_col, float flick, float heat_glow) {
    float hammer = noise(q * 34.0) * 0.65 + noise(q * 74.0) * 0.35;
    float pit = smoothstep(0.28, 0.72, hammer);
    vec3 n_iron = normalize(vec3(
        (noise(q * 34.0 + vec2(0.15, 0.0)) - hammer) * 1.4,
        (noise(q * 34.0 + vec2(0.0, 0.15)) - hammer) * 1.4,
        1.0
    ));
    float ndl = max(dot(n_iron, ldir3), 0.0);
    float spec = pow(max(dot(reflect(-ldir3, n_iron), vec3(0.0, 0.0, 1.0)), 0.0), 18.0);

    vec3 metal = iron * (0.42 + 0.42 * pit + 0.36 * ndl);
    metal += mix(iron, vec3(0.78, 0.80, 0.88), 0.65) * (spec * 0.38 + ridge * 0.32);
    metal += candle_col * (0.14 + 0.32 * heat_glow) * ridge * flick;
    return metal;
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
    float turn = (1.0 - open) * 0.42;
    vec2 q = rot2(turn) * (p / sc);
    float qr = length(q);
    float ang = safe_atan(q.x, q.y);

    Slice s = slice_at(p, (1.0 - open) * 0.42);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);

    float flick = 0.89 + 0.065 * sin(time * 6.8 + 0.4) + 0.045 * sin(time * 13.4 + 2.1);
    vec2 m_loc = rot2(turn) * (mouse / sc);
    vec2 lpos = mix(vec2(-0.32, 0.68), m_loc * 0.85, mouse_on * 0.70);
    vec2 l2 = lpos - q;
    vec3 ldir3 = normalize(vec3(l2 / max(length(l2), 0.0001) * 0.82, 0.68));

    float d_crown = thorn_crown_sdf(q, qr, s, hp);
    float r_arch = gothic_arch_r(u, hp);
    float d_arch = qr - r_arch;

    float edge_fade = 1.0 - smoothstep(1.28, 1.64, r_raw);
    float shadow_a = (1.0 - smoothstep(-0.04, 0.24, d_crown + 0.02)) * 0.58 * fade_open * edge_fade;
    lay(o, vec3(0.02, 0.008, 0.012), shadow_a);

    float body_mask = cover(d_crown * sc) * fade_open;
    vec3 light_add = vec3(0.0);

    if (body_mask > 0.001) {
        float crush1 = fbm(q * 3.9 + vec2(0.35, -0.62));
        float crush2 = fbm(q * 7.6 + vec2(crush1 * 1.35, -crush1 * 1.15));
        float fold_grad_x = (crush2 - crush1) * 1.45;
        float fold_grad_y = sin(qr * 12.0 - crush1 * 5.0) * 0.35;

        float petal_curve = (1.0 - u * u) * 0.32;
        vec3 n_vel = normalize(vec3(
            fold_grad_x + sin(ang) * 0.16,
            fold_grad_y + cos(ang) * 0.16,
            max(0.65 + petal_curve, 0.25)
        ));

        vec3 v3 = vec3(0.0, 0.0, 1.0);
        float ndl = max(dot(n_vel, ldir3), 0.0);
        float grazing = pow(max(1.0 - max(dot(n_vel, v3), 0.0), 0.0), 2.15);
        float nap_sheen = pow(max(dot(n_vel, normalize(ldir3 + v3)), 0.0), 4.5);

        vec3 vel_deep = velvet * 0.22;
        vec3 vel_mid = velvet * 0.78;
        vec3 vel_rim = mix(velvet * 1.45, accent * 1.15, 0.42);
        vec3 vel_col = mix(vel_deep, vel_mid, 0.28 + 0.52 * ndl + 0.20 * crush2);
        vel_col += vel_rim * (grazing * 0.65 + nap_sheen * 0.24) * flick;

        float inner_arch_d = r_arch - 0.056 - qr;
        float velvet_depth = smoothstep(0.0, 0.08, inner_arch_d);
        vel_col *= (0.68 + 0.32 * velvet_depth);

        if (h > 0.001) {
            float candle_wash = exp(-abs(qr - 0.68) * 2.2) * (0.55 + 0.45 * (1.0 - u));
            vec3 ruby_lit = mix(velvet * 1.15, accent * 0.88, 0.52) * (0.65 + 0.45 * ndl + 0.22 * crush2);
            ruby_lit += mix(accent, candle, 0.42) * (grazing * 0.72 + candle_wash * 0.26) * flick;
            vel_col = mix(vel_col, ruby_lit, h * 0.94);
        }

        float dist_div_arc = max(half_w - abs(s.angle), 0.0) * qr;
        float iron_outer = smoothstep(-0.054, -0.042, d_arch);
        float iron_div = (1.0 - smoothstep(0.015, 0.028, dist_div_arc)) * smoothstep(0.42, 0.46, qr);

        float lancet_r = gothic_arch_r(u, hp) - 0.088;
        float lancet_bar = (1.0 - smoothstep(0.006, 0.014, abs(qr - lancet_r))) * smoothstep(0.48, 0.56, qr);
        float trefoil_y = qr - (gothic_arch_r(0.0, hp) - 0.135);
        float trefoil_x = s.angle * qr;
        float d_cusp = abs(length(vec2(abs(trefoil_x) - 0.036, trefoil_y)) - 0.038);
        float cusp_bar = (1.0 - smoothstep(0.005, 0.012, d_cusp)) * (1.0 - smoothstep(0.45, 0.68, u));

        float iron_mask = clamp(max(max(iron_outer, iron_div), max(lancet_bar * 0.85, cusp_bar * 0.82)), 0.0, 1.0);
        float iron_ridge = (1.0 - smoothstep(0.0, 0.022, abs(d_crown + 0.018)))
            + (1.0 - smoothstep(0.0, 0.012, abs(dist_div_arc - 0.014))) * iron_div;
        iron_ridge = clamp(iron_ridge, 0.0, 1.0);

        vec3 iron_col = forged_iron_shade(q, iron_ridge, ldir3, candle, flick, h);
        vec3 col = mix(vel_col, iron_col, iron_mask);

        float glow_seam = (1.0 - smoothstep(0.003, 0.024, abs(qr - (r_arch - 0.052))))
            + (1.0 - smoothstep(0.003, 0.020, abs(dist_div_arc - 0.024))) * smoothstep(0.45, 0.85, qr);
        float sanctum_glow = clamp(glow_seam, 0.0, 1.0) * (0.12 + 0.88 * hp) * flick;
        light_add += mix(accent, candle, 0.48) * sanctum_glow * 0.55 * body_mask;

        float crest_heat = exp(-length(vec2(s.angle * qr, qr - r_arch)) * 12.0) * hp * flick;
        light_add += mix(candle, accent, 0.35) * crest_heat * 0.62 * body_mask;

        float collar = smoothstep(0.390, 0.404, qr) * (1.0 - smoothstep(0.438, 0.454, qr));
        float rivet_n = max(count * 2.0, 12.0);
        float riv_a = fract((ang / TAU + 0.5) * rivet_n) - 0.5;
        float riv_d = length(vec2(riv_a * (TAU * 0.422 / rivet_n), qr - 0.422)) - 0.013;
        float riv_m = 1.0 - smoothstep(-0.003, 0.006, riv_d);
        vec3 collar_iron = forged_iron_shade(q, clamp(1.0 - abs(qr - 0.422) * 32.0, 0.0, 1.0), ldir3, candle, flick, 0.25);
        collar_iron += vec3(0.45, 0.42, 0.48) * riv_m * 0.5;
        col = mix(col, collar_iron, collar * 0.96);

        float hub_mask = 1.0 - smoothstep(0.394, 0.412, qr);
        if (hub_mask > 0.001) {
            float spiral = sin(qr * 28.0 - ang * 3.0 + crush1 * 2.8);
            float spiral2 = sin(qr * 18.0 + ang * 2.0 - crush2 * 2.2);
            float rose_pet = smoothstep(-0.4, 0.8, spiral * 0.6 + spiral2 * 0.4);
            vec3 rose_dark = mix(vec3(0.065, 0.012, 0.022), velvet * 0.32, rose_pet);
            rose_dark += velvet * 0.22 * smoothstep(0.18, 0.39, qr) * flick;
            col = mix(col, rose_dark, hub_mask);
        }

        lay(o, col, body_mask * (desktop ? 0.995 : 0.99));
    }

    float prog_track = smoothstep(0.408, 0.415, qr) * (1.0 - smoothstep(0.429, 0.436, qr)) * fade_open;
    lay(o, vec3(0.04, 0.015, 0.022), prog_track * 0.80);

    float prog = progress_arc(p, 0.422 * sc, 0.012 * sc) * fade_open;
    if (prog > 0.001) {
        vec3 molten = mix(accent, candle, 0.55) * 1.18;
        lay(o, mix(molten, vec3(1.0, 0.92, 0.80), 0.28), prog);
        light_add += molten * prog * 0.72 * flick;
    }

    if (embers) {
        for (int i = 0; i < 14; i++) {
            float fi = float(i);
            float seed = hash(vec2(fi * 3.71, fi * 7.13 + 1.3));
            float life = fract(time * (0.16 + 0.14 * seed) + seed * 11.0);
            float start_a = fi * 0.4488 + seed * 1.8;
            float base_r = 0.86 + 0.22 * hash(vec2(fi, 4.2));
            vec2 epos = vec2(sin(start_a), cos(start_a)) * base_r;
            epos.y += life * 0.52;
            epos.x += sin(time * 2.3 + fi * 2.9 + life * 5.0) * 0.075;

            float er = length(epos);
            float dist_e = length(q - epos);
            float life_fade = sin(life * 3.14159) * (1.0 - smoothstep(1.22, 1.56, er));
            float core = exp(-dist_e * 95.0);
            float halo = exp(-dist_e * 24.0) * 0.42;
            vec3 ecol = mix(accent, candle, 0.55 + 0.45 * sin(time * 8.0 + fi * 4.0));
            light_add += (ecol * halo + vec3(1.0, 0.92, 0.72) * core) * life_fade * 0.85 * fade_open;
        }
    }

    o.rgb += light_add * edge_fade * fade_open;
    return o;
}
