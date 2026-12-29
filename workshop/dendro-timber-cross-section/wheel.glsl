const float OPEN_TURN = 0.3491;
const float R_CORE = 0.412;

float sq(float x) {
    return x * x;
}

float safe_atan(vec2 q) {
    return atan(q.y, abs(q.x) + abs(q.y) < 0.00001 ? 0.00001 : q.x);
}

vec3 ground(vec2 p) {
    vec3 base = vec3(0.086, 0.067, 0.047);
    float plank = sin(p.y * 55.0 + 1.8 * sin(p.x * 2.4)) * 0.5 + 0.5;
    float grain = (noise(vec2(p.x * 6.0, p.y * 38.0)) - 0.5) * 0.020;
    float seam = 1.0 - smoothstep(0.0, 0.014, abs(fract(p.y * 1.15 + 0.5) - 0.5));
    float vig = smoothstep(0.25, 2.2, length(p));
    vec3 col = base + vec3(0.014, 0.010, 0.006) * plank + vec3(grain);
    col = mix(col, vec3(0.040, 0.029, 0.020), seam * 0.42);
    col *= 1.0 - 0.20 * vig;
    return col;
}

float bark_radius(float ang) {
    if (!organic_bark) {
        return 0.996;
    }
    // Smooth periodic organic trunk contour using integer harmonics (zero branch-cut seam)
    float w = 0.52 * sin(3.0 * ang + 0.45)
        + 0.30 * cos(5.0 * ang - 1.15)
        + 0.18 * sin(8.0 * ang + 2.10);
    return 0.996 + 0.014 * w;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    float appear = smoothstep(0.0, 0.14, open);
    if (r > 1.68 || appear <= 0.0001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);
    float d_div = sin(max(half_w - abs(s.angle), 0.0)) * r;

    float h = clamp(s.heat, 0.0, 1.0);
    float ang = safe_atan(p);
    float ang_rot = ang + turn;
    vec2 dir_rot = vec2(cos(ang_rot), sin(ang_rot));
    vec2 rad_dir = p / max(r, 0.0001);
    vec2 light_dir = normalize(vec2(-0.58, 0.81));

    float r_bark = bark_radius(ang_rot);
    float r_cambium = r_bark - 0.056;

    // Soft studio workbench drop shadow under the timber slice
    vec2 p_sh = p - vec2(0.016, -0.024);
    float r_sh = length(p_sh);
    float ang_sh = safe_atan(p_sh) + turn;
    float d_sh = r_sh - bark_radius(ang_sh);
    float sh_alpha = (1.0 - smoothstep(-0.02, 0.17, d_sh)) * 0.36 * appear * fade_out;
    lay(o, vec3(0.04, 0.028, 0.018), sh_alpha);

    // Full cross-section silhouette (r <= r_bark)
    float log_m = cover(r - r_bark);
    if (log_m > 0.0001) {
        // Continuous organic growth-ring warp (100% periodic, zero s.id seam!)
        float asym = 0.58 * sin(2.0 * ang_rot + 0.65)
            + 0.28 * cos(3.0 * ang_rot - 0.80)
            + 0.14 * sin(5.0 * ang_rot + 1.40);
        float wood_n = fbm(dir_rot * 2.4 + vec2(r * 3.2, r * 1.9)) - 0.5;
        float r_ring = r + (0.015 * asym + 0.011 * wood_n) * smoothstep(0.22, 0.94, r);

        // Asymmetric annual earlywood / latewood growth-ring profile
        float freq = 18.5 * ring_density;
        float ring_coord = r_ring * freq + 0.32 * sin(r_ring * 23.0 + 0.6);
        float rp = fract(ring_coord);
        float latewood = smoothstep(0.68, 0.87, rp) * (1.0 - smoothstep(0.87, 0.98, rp));
        float year_var = 0.5 + 0.5 * sin(floor(ring_coord) * 2.37 + 0.9);
        float ring_strength = latewood * (0.68 + 0.32 * year_var);

        // Silky radial medullary rays (periodic angular frequencies + soft lighting)
        float ray_f1 = pow(max(0.5 + 0.5 * cos(29.0 * ang_rot + 0.3 * wood_n), 0.0), 10.0);
        float ray_f2 = pow(max(0.5 + 0.5 * cos(47.0 * ang_rot - 0.5 * wood_n + 1.2), 0.0), 14.0);
        float ray_f3 = pow(max(0.5 + 0.5 * cos(71.0 * ang_rot + 0.4 * wood_n + 2.4), 0.0), 16.0);
        float ray_mask = (ray_f1 * 0.45 + ray_f2 * 0.35 + ray_f3 * 0.25) * smoothstep(0.38, 0.62, r);
        float ray_cat = (0.45 + 0.55 * abs(dot(rad_dir, light_dir))) * ray_sheen;

        // Fine 800-grit satin sanded wood micro-pores
        float pores = (noise(dir_rot * 28.0 + vec2(r * 45.0, 0.0)) - 0.5) * 0.025;

        // Natural subtle heartwood-to-sapwood warmth gradient
        float heart_t = 1.0 - smoothstep(0.42, 0.84, r);
        vec3 ash_base = mix(wood_col, wood_col * vec3(0.95, 0.90, 0.83), heart_t * 0.55);
        vec3 late_col = wood_col * vec3(0.76, 0.66, 0.52);

        // Sanded pale-ash surface (restrained ring contrast so dark text reads effortlessly)
        vec3 dry_wood = mix(ash_base, late_col, ring_strength * 0.42);
        dry_wood += vec3(0.055, 0.048, 0.036) * ray_mask * ray_cat;
        dry_wood += vec3(pores);
        dry_wood *= 1.0 + 0.035 * dot(rad_dir, light_dir);

        // Warm amber-oiled wood on picked wedge (rich deep oiled honey-walnut for ~8.5:1 white text contrast)
        vec3 oiled_base = mix(accent, accent * vec3(0.74, 0.62, 0.48), 0.22);
        vec3 oiled_late = oiled_base * vec3(0.62, 0.48, 0.34);
        vec3 oiled_wood = mix(oiled_base, oiled_late, ring_strength * 0.58);
        // Satin oil sheen catching medullary rays and radial wood fibers
        float oil_spec = pow(max(0.5 + 0.5 * dot(rad_dir, light_dir), 0.0), 3.0);
        oiled_wood += vec3(0.18, 0.12, 0.05) * ray_mask * ray_cat;
        oiled_wood += vec3(0.075, 0.048, 0.018) * oil_spec;
        oiled_wood += vec3(pores * 0.8);

        // Clean interior wedge mask bounded strictly by cambium and radial dividers
        float sap_m = cover(r - (r_cambium - 0.003)) * cover((R_CORE + 0.005) - r);
        float in_wedge = sap_m * cover(0.0044 - d_div);
        vec3 surf = mix(dry_wood, oiled_wood, h * in_wedge);

        // Subtle laser-scored marquetry divider lines (symmetric, crisp)
        float div_line = (1.0 - smoothstep(0.0014, 0.0038 + px, d_div)) * cover(r - r_cambium) * cover(R_CORE - r);
        vec3 burn_col = mix(bark_col, vec3(0.14, 0.09, 0.05), 0.45);
        surf = mix(surf, burn_col, div_line * 0.72);

        // Inner cambium ring transition between pale sapwood and dark walnut bark
        float camb_line = 1.0 - smoothstep(0.0025, 0.0075 + px, abs(r - r_cambium));
        vec3 camb_col = mix(wood_col * 0.68, bark_col * 1.45, 0.52);
        // Subtle oiled amber catchlight along inner cambium of picked wedge (tapered to 0 at dividers)
        camb_col = mix(camb_col, mix(accent, vec3(0.95, 0.76, 0.42), 0.45), h * edge_taper * 0.65);

        // Clean smooth dark walnut bark outer rind (r_cambium .. r_bark)
        float bark_m = cover(r_cambium - r);
        if (bark_m > 0.0001) {
            float bark_t = clamp((r - r_cambium) / max(r_bark - r_cambium, 0.001), 0.0, 1.0);
            float fissure = sin(ang_rot * 34.0 + 2.6 * wood_n) * 0.5 + 0.5;
            float fissure2 = noise(dir_rot * 16.0 + vec2(bark_t * 5.0, 0.0));
            float bark_bevel = smoothstep(0.0, 0.35, bark_t) * (1.0 - smoothstep(0.72, 1.0, bark_t));
            float bark_lit = dot(rad_dir, light_dir);

            vec3 b_col = mix(bark_col * 0.72, bark_col * 1.24, fissure * 0.45 + fissure2 * 0.55);
            b_col *= 0.88 + 0.22 * bark_bevel;
            b_col += vec3(0.06, 0.044, 0.030) * max(bark_lit, 0.0) * bark_bevel;
            b_col -= vec3(0.035, 0.026, 0.018) * max(-bark_lit, 0.0);

            // Clean outer bevel dark lip for crisp definition on bright desktops
            float rim_edge = 1.0 - smoothstep(0.0, 0.006 + px, r_bark - r);
            b_col = mix(b_col, bark_col * 0.52, rim_edge * 0.75);

            surf = mix(surf, b_col, bark_m);
        }

        surf = mix(surf, camb_col, camb_line * 0.85);
        lay(o, surf, log_m * appear);
    }

    // Center roasted walnut heartwood pith core (0.0 .. R_CORE, 100% opaque for text_center)
    float core_m = cover(r - R_CORE);
    if (core_m > 0.0001) {
        float pith_rings = 0.5 + 0.5 * sin(r * 92.0 + 0.4 * sin(2.0 * ang_rot));
        vec3 pith_dark = mix(bark_col, vec3(0.11, 0.075, 0.048), 0.45);
        vec3 pith_mid = mix(bark_col * 1.32, accent * 0.48, 0.28);
        vec3 core_col = mix(pith_dark, pith_mid, pith_rings * 0.22 * smoothstep(0.14, 0.38, r));
        core_col += vec3(0.028, 0.020, 0.012) * dot(rad_dir, light_dir);

        // Inlaid satin-brass woodworking collar ring at R_CORE - 0.007
        float brass_ring = 1.0 - smoothstep(0.0022, 0.0052 + px, abs(r - (R_CORE - 0.007)));
        float brass_sheen = 0.65 + 0.35 * dot(rad_dir, light_dir);
        vec3 brass_col = vec3(0.84, 0.68, 0.38) * brass_sheen;
        core_col = mix(core_col, brass_col, brass_ring * 0.88);

        // Fine dark bevel recess outside brass ring
        float recess = 1.0 - smoothstep(0.0, 0.0035 + px, abs(r - (R_CORE - 0.001)));
        core_col = mix(core_col, vec3(0.06, 0.04, 0.025), recess * 0.82);

        lay(o, core_col, core_m * appear);
    }

    // Integrated brushed-brass progress arc inlaid cleanly inside the walnut pith collar
    float prog = progress_arc(p, R_CORE - 0.020, 0.014);
    if (prog > 0.0001) {
        vec3 prog_brass = mix(vec3(0.88, 0.72, 0.40), vec3(1.0, 0.90, 0.66), 0.35 + 0.35 * dot(rad_dir, light_dir));
        lay(o, prog_brass, prog * appear);
    }

    return o;
}
