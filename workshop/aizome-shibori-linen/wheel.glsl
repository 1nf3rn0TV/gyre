float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 0.0001) ? 0.0001 : x);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

float linen_texture(vec2 q, float px) {
    float aa = 1.0 - smoothstep(0.0035, 0.015, px);
    float warp = 0.5 + 0.5 * sin(q.x * 165.0 + noise(vec2(q.y * 12.0, q.x * 2.5)) * 1.4);
    float weft = 0.5 + 0.5 * sin(q.y * 165.0 + noise(vec2(q.x * 12.0, q.y * 2.5)) * 1.4);
    float slub = (noise(vec2(q.x * 8.0, q.y * 42.0)) - 0.5) * 0.35 + (noise(vec2(q.x * 42.0, q.y * 8.0)) - 0.5) * 0.35;
    return ((warp * 0.5 + weft * 0.5) - 0.5 + slub * 0.45) * aa;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.039, 0.075, 0.141);
    float moon = exp(-sq(length(p - vec2(-0.20, 0.32))) * 0.58);
    vec3 col = base * (0.76 + 0.38 * moon);
    if (linen_weave) {
        float lv = linen_texture(p * 1.15, 0.004);
        col += vec3(0.022, 0.032, 0.052) * lv;
    }
    float vig = 1.0 - smoothstep(0.35, 1.85, r) * 0.25;
    return clamp(col * vig, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float appear = smoothstep(0.0, 0.14, open);
    if (appear <= 0.0001) {
        return o;
    }
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float px = 1.0 / max(radius, 1.0);

    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float d_div = max(half_w - abs(s.angle), 0.0) * r;
    float edge_taper = smoothstep(0.006, 0.024, d_div);
    float heat_s = clamp(s.heat, 0.0, 1.0);

    vec2 q = rot2(-turn) * p;
    vec2 rdir = p / max(r, 0.0001);
    vec2 light_dir = normalize(vec2(-0.46, 0.82));
    float key_l = dot(rdir, light_dir);

    float r_out = 1.004;
    float r_hem = 0.964;
    float r_hub = 0.416;

    // Quiet floating shadow for clean separation on light and dark desktops
    vec2 sp = p - vec2(0.016, -0.028);
    float sh_alpha = (1.0 - smoothstep(0.92, 1.25, length(sp))) * 0.42 * fade_out * appear;
    lay(o, vec3(0.015, 0.028, 0.055), sh_alpha);

    // Delicate pale-indigo outer rim separation on pure-black desktops
    float rim_sep = smoothstep(r_out - 0.018, r_out, r) * (1.0 - smoothstep(r_out - 0.003, r_out + 0.009, r));
    lay(o, vec3(0.28, 0.42, 0.64), rim_sep * 0.36 * fade_out * appear);

    // Main aizome indigo linen disc
    float body_mask = cover(r - r_out);
    if (body_mask > 0.0001) {
        float lv = linen_weave ? linen_texture(q, px) : 0.0;
        float vat_var = (fbm(q * 2.4 + vec2(4.2, 2.7)) - 0.5) * 0.14;
        float zenith = clamp(0.5 + 0.5 * dot(p, light_dir), 0.0, 1.0);

        // Serene hand-dyed solid deep indigo cotton-linen base
        vec3 cloth = indigo_col * (0.86 + 0.22 * zenith + vat_var * 0.55);
        cloth += vec3(0.06, 0.09, 0.14) * lv;

        // Calm solid deep-indigo label track (r = 0.50..0.80) for effortless readability
        float track_calm = exp(-sq((r - 0.675) / 0.14));
        cloth *= mix(1.0, 0.92, track_calm);

        // Luminous moonlit-cobalt picked wedge (strictly inside slice dividers)
        float wedge_zone = smoothstep(r_hub + 0.012, r_hub + 0.030, r) * (1.0 - smoothstep(r_hem - 0.012, r_hem, r));
        float pick_amt = heat_s * edge_taper * wedge_zone;

        float moon_rad = smoothstep(0.42, 0.88, r);
        float center_glow = pow(max(1.0 - u * u, 0.0), 1.4);
        vec3 cobalt = accent * (0.74 + 0.20 * zenith + 0.14 * center_glow * (0.55 + 0.45 * moon_rad));
        cobalt += vec3(0.05, 0.10, 0.19) * lv * 0.85;
        // Soft moonlit inner-arc highlight inside picked wedge
        float inner_crescent = (1.0 - smoothstep(0.003, 0.016, abs(r - (r_hub + 0.024)))) * center_glow;
        cobalt += mix(accent, resist_col, 0.62) * inner_crescent * 0.36;

        vec3 col = mix(cloth, cobalt, pick_amt);

        // Crisp geometric kanoko + arashi shibori resist-dye accents along outer margin ONLY (r = 0.828..0.958)
        float sh_strength = clamp(shibori_amt, 0.0, 1.5);
        if (sh_strength > 0.01 && r > 0.818 && r < 0.966) {
            float a_cw = safe_atan(p.x, p.y) - turn;
            float margin_env = smoothstep(0.822, 0.844, r) * (1.0 - smoothstep(0.946, 0.962, r));

            // Exact integer count-aligned repeat in 20..27 so kanoko diamonds align cleanly with every count 2..12
            float n_kan = max(floor(24.0 / max(count, 1.0) + 0.5), 1.0) * count;
            float ang_per = a_cw * n_kan / TAU;

            // Periodic dye-wicking organic edge variation (zero -PI/+PI seam)
            vec2 p_ring = vec2(cos(a_cw), sin(a_cw));
            float wick = (noise(p_ring * 7.5 + vec2(r * 14.0, 2.3)) - 0.5) * 0.0065;

            // Arashi storm-ripple pleated wave lines framing the margin
            float ripple_wave = 0.0075 * sin(a_cw * n_kan) + 0.0028 * cos(a_cw * n_kan * 2.0);
            float d_rip1 = abs((r + ripple_wave + wick) - 0.848);
            float d_rip2 = abs((r - ripple_wave * 0.85 + wick) - 0.938);
            float arashi = (1.0 - smoothstep(0.0028, 0.0085, d_rip1)) * 0.72
                         + (1.0 - smoothstep(0.0028, 0.0082, d_rip2)) * 0.66;

            // Fine secondary resist ripple echoing between peaks
            float d_rip3 = abs((r + ripple_wave * 0.5 + wick) - 0.866);
            arashi += (1.0 - smoothstep(0.0018, 0.0062, d_rip3)) * 0.30;

            // Crisp kanoko fawn-spot diamond eyelets nestled along r = 0.896 (apex-aligned at 12 o'clock)
            float u_kan = fract(ang_per + 0.5) - 0.5;
            float kx = u_kan * (TAU * 0.896 / n_kan);
            float ky = r - 0.896;
            // Diamond L1 norm softly rounded
            float d_dia = (abs(kx) * 0.92 + abs(ky) * 1.18) + wick * 0.6;
            float kan_ring = (1.0 - smoothstep(0.0035, 0.0095, abs(d_dia - 0.025))) * 0.92;
            float kan_halo = (1.0 - smoothstep(0.006, 0.022, abs(d_dia - 0.025))) * 0.24;

            float resist_mask = clamp((arashi + kan_ring + kan_halo) * margin_env * sh_strength, 0.0, 0.92);
            // Moonlit pearl lift on the picked slice's shibori border
            vec3 res_c = mix(resist_col * 0.86, vec3(0.95, 0.98, 1.0), heat_s * edge_taper * 0.65);
            res_c += vec3(0.04, 0.05, 0.07) * lv;
            col = mix(col, res_c, resist_mask);
        }

        // Delicate sashiko running-stitch slice dividers (symmetric, count-adaptive 2..12)
        float div_zone = smoothstep(r_hub + 0.016, r_hub + 0.032, r) * (1.0 - smoothstep(0.808, 0.826, r));
        float fold_crease = (1.0 - smoothstep(0.0018, 0.0065, d_div)) * div_zone;
        col = mix(col, indigo_col * 0.36, fold_crease * 0.62);

        float dash_phase = fract(r * 26.0) - 0.5;
        float d_sash = length(vec2(d_div, max(abs(dash_phase) - 0.22, 0.0) / 26.0)) - 0.0026;
        float sash_m = cover(d_sash) * div_zone;
        col = mix(col, mix(resist_col, indigo_col, 0.38), sash_m * 0.60);

        // Deep kachi-iro turned linen hem around outer perimeter (r = 0.964..1.004)
        float hem_t = smoothstep(r_hem - 0.003, r_hem + 0.006, r);
        if (hem_t > 0.0001) {
            float ht = clamp((r - r_hem) / max(r_out - r_hem, 0.001), 0.0, 1.0);
            float h_arch = sin(ht * 3.14159265);
            vec3 hem_col = indigo_col * vec3(0.48, 0.52, 0.58) * (0.76 + 0.34 * h_arch * (0.65 + 0.35 * max(key_l, 0.0)));
            hem_col += vec3(0.03, 0.05, 0.08) * lv;

            // Subtle perimeter sashiko hem stitch (48 exact integer dashes -> zero seam)
            float a_cw = safe_atan(p.x, p.y) - turn;
            float u_hs = fract(a_cw * 48.0 / TAU) - 0.5;
            float hsx = u_hs * (TAU * 0.984 / 48.0);
            float hsy = r - 0.984;
            float d_hs = length(vec2(max(abs(hsx) - 0.018, 0.0), hsy)) - 0.0026;
            hem_col = mix(hem_col, mix(resist_col, indigo_col, 0.42), cover(d_hs) * 0.58);

            col = mix(col, hem_col, hem_t);
        }

        // Crisp hem tuck line
        float hem_seam = 1.0 - smoothstep(0.0018, 0.007, abs(r - r_hem));
        col = mix(col, vec3(0.02, 0.04, 0.09), hem_seam * 0.78);

        lay(o, clamp(col, 0.0, 1.0), body_mask * appear);
    }

    // Crisp hand-dyed resist boundary collar around central medallion
    float d_collar = abs(r - r_hub) - 0.0065;
    float collar_m = cover(d_collar);
    if (collar_m > 0.0001) {
        vec3 res_ring = mix(resist_col, indigo_col, 0.28) * (0.86 + 0.16 * max(key_l, 0.0));
        lay(o, res_ring, collar_m * appear);
    }

    // Serene deep kachi-iro indigo central linen hub (r = 0.0..0.410, spotless for text_center)
    float hub_mask = cover(r - (r_hub - 0.005));
    if (hub_mask > 0.0001) {
        float lv_h = linen_weave ? linen_texture(q * 1.1, px) : 0.0;
        float hub_l = clamp(0.5 + 0.5 * dot(p * 1.8, light_dir), 0.0, 1.0);
        vec3 hub_col = indigo_col * vec3(0.56, 0.60, 0.66) * (0.82 + 0.24 * hub_l);
        hub_col += vec3(0.04, 0.06, 0.10) * lv_h * 0.7;

        // Subtle inner double resist hairline at r = 0.390
        float inner_ring = 1.0 - smoothstep(0.0018, 0.0052, abs(r - 0.390));
        hub_col = mix(hub_col, mix(resist_col, indigo_col, 0.48), inner_ring * 0.45);

        float pulse = 0.5 + 0.5 * sin(time * speed * 1.9);
        hub_col += accent * (0.07 * progress * (0.75 + 0.25 * pulse));

        lay(o, clamp(hub_col, 0.0, 1.0), hub_mask * appear);
    }

    // Moonlit-silver progress arc flowing cleanly along the central resist collar
    float arc = progress_arc(p, r_hub, 0.013);
    if (arc > 0.0001) {
        vec3 arc_col = mix(accent, resist_col, 0.68);
        lay(o, arc_col, arc * appear);
        o.rgb += arc_col * (arc * 0.22 * appear * fade_out);
    }

    return o;
}
