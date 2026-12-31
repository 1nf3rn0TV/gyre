const float OPEN_TURN = 0.2618;
const float R_OUT = 1.000;
const float R_T4 = 0.896;
const float R_T3 = 0.788;
const float R_T2 = 0.428;
const float DIV_GAP = 0.0088;

float sq(float x) {
    return x * x;
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

vec3 ground(vec2 p) {
    vec3 base = vec3(0.071, 0.122, 0.200);
    float tooth = (noise(p * 26.0) - 0.5) * 0.016 + (noise(p * 64.0) - 0.5) * 0.008;
    float r = length(p);
    float step1 = 1.0 - smoothstep(0.0, 0.008, abs(r - 1.32));
    float step2 = 1.0 - smoothstep(0.0, 0.008, abs(r - 1.72));
    float vig = smoothstep(0.25, 2.3, r);
    vec3 col = base + vec3(tooth) + vec3(0.032, 0.048, 0.072) * (step1 * 0.45 + step2 * 0.30);
    col *= 1.0 - 0.22 * vig;
    return col;
}

// Smooth architectural tier height field:
// 0.0 = outside shadowbox
// 1.0 = Tier 1 (Deep Navy floor & radial cut channels)
// 2.0 = Tier 2 (Slate unpicked wedge blades)
// 3.0 = Tier 3 (Mist-Blue architectural terrace)
// 4.0 = Tier 4 (Top Ivory shadowbox mat frame & fully lifted picked wedge)
float shadowbox_height(vec2 q, float turn_ang) {
    float rq = length(q);
    if (rq > R_OUT + 0.015) {
        return 0.0;
    }
    float out_m = 1.0 - smoothstep(R_OUT - 0.004, R_OUT + 0.004, rq);
    if (out_m <= 0.0001) {
        return 0.0;
    }

    // Tier 4 outer mat frame (r >= R_T4)
    float t4_frame = smoothstep(R_T4 - 0.004, R_T4 + 0.004, rq);
    // Tier 3 mist-blue terrace (r >= R_T3)
    float t3_ring = smoothstep(R_T3 - 0.004, R_T3 + 0.004, rq);

    // Base recessed concentric tiers
    float h_base = 1.0;
    h_base = mix(h_base, 3.0, t3_ring);
    h_base = mix(h_base, 4.0, t4_frame);

    // Individual die-cut paper wedge blades (R_T2 .. R_T3 unpicked, expanding cleanly to 0.888 when picked)
    if (rq > R_T2 - 0.008 && rq < R_T4 - 0.002) {
        Slice sq_s = slice_at(q, turn_ang);
        float hw = max(0.5 * sq_s.width, 0.0001);
        float dd = sin(max(hw - abs(sq_s.angle), 0.0)) * rq;
        float hq = clamp(sq_s.heat, 0.0, 1.0);

        float wedge_r_out = mix(R_T3, R_T4 - 0.008, hq);
        float blade_m = smoothstep(R_T2 - 0.004, R_T2 + 0.004, rq)
            * (1.0 - smoothstep(wedge_r_out - 0.004, wedge_r_out + 0.004, rq))
            * smoothstep(DIV_GAP - 0.003, DIV_GAP + 0.003, dd);

        float blade_z = 2.0 + 2.0 * hq;
        h_base = mix(h_base, max(h_base, blade_z), blade_m);
    }

    return h_base * out_m;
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
    float d_div = sin(max(half_w - abs(s.angle), 0.0)) * r;
    float h = clamp(s.heat, 0.0, 1.0);

    vec2 rad_dir = p / max(r, 0.0001);
    vec2 light_dir = normalize(vec2(-0.60, 0.80));
    vec2 p_rot = rot2(-turn) * p;

    // Crisp multi-tier gallery drop shadow beneath the entire 4-layer shadowbox
    vec2 p_sh = p - (-light_dir) * 0.036;
    float d_sh_far = length(p_sh) - R_OUT;
    float sh_far = (1.0 - smoothstep(-0.02, 0.19, d_sh_far)) * 0.34 * shadow_depth;
    vec2 p_sh2 = p - (-light_dir) * 0.014;
    float sh_near = (1.0 - smoothstep(-0.01, 0.07, length(p_sh2) - R_OUT)) * 0.22 * shadow_depth;
    lay(o, vec3(0.03, 0.05, 0.09), clamp((sh_far + sh_near) * appear * fade_out, 0.0, 0.72));

    float box_m = cover(r - R_OUT);
    if (box_m > 0.0001) {
        // Fine matte museum cotton cardstock tooth (rotates cleanly with paper layers)
        float n_p1 = noise(p_rot * 34.0) - 0.5;
        float n_p2 = noise(p_rot * 82.0 + vec2(9.4, 5.1)) - 0.5;
        float tooth = (n_p1 * 0.62 + n_p2 * 0.38) * 0.036 * paper_tooth;
        float ambient_grad = 1.0 + 0.028 * dot(rad_dir, light_dir);

        // Evaluate exact razor-crisp anti-aliased layer coverage at p
        float m_t4_frame = cover(R_T4 - r);
        float m_t3_ring = cover(R_T3 - r) * (1.0 - m_t4_frame);

        // Solid opaque die-cut paper wedge blade (expands smoothly from R_T3 to R_T4 - 0.008 on lift)
        float wedge_r_out = mix(R_T3, R_T4 - 0.008, h);
        float m_blade = cover(R_T2 - r) * cover(r - wedge_r_out) * cover(DIV_GAP - d_div);

        // Start from Tier 1: Deep Navy recessed shadowbox floor & radial cut channels
        vec3 col = navy_col * (0.98 + 0.03 * dot(rad_dir, light_dir));

        // Architectural recessed navy center ring detail (subtle inner step at r=0.390, clear of text_center)
        float navy_step = 1.0 - smoothstep(0.0, 0.004 + px, abs(r - 0.390));
        col = mix(col, slate_col * 0.78, navy_step * 0.35);

        // Tier 3: Mist-Blue architectural terrace ring (with subtle concentric scored paper pleat)
        vec3 mist_surf = mist_col * ambient_grad;
        float pleat = 1.0 - smoothstep(0.0, 0.0032 + px, abs(r - 0.842));
        mist_surf = mix(mist_surf, slate_col * 0.85, pleat * 0.18);
        col = mix(col, mist_surf, m_t3_ring);

        // Die-cut wedge blade: solid Slate at Tier 2 when unpicked, lifting cleanly to Top-Tier Ivory on hover
        vec3 blade_col = mix(slate_col, accent, smoothstep(0.0, 0.88, h)) * ambient_grad;
        col = mix(col, blade_col, m_blade);

        // Tier 4: Top Ivory architectural mat frame (always crisp topmost ring)
        vec3 ivory_surf = accent * ambient_grad;
        col = mix(col, ivory_surf, m_t4_frame);

        // Apply subtle matte cotton cardstock tooth uniformly
        col += vec3(tooth);

        // Real physically directional paper-thickness drop shadows cast from higher tiers onto lower tiers
        float z_here = shadowbox_height(p, turn);
        float z_c1 = shadowbox_height(p + light_dir * 0.011, turn);
        float z_c2 = shadowbox_height(p + light_dir * 0.024, turn);
        float z_c3 = shadowbox_height(p + light_dir * 0.040, turn);

        float occ1 = clamp((z_c1 - z_here) * 0.55, 0.0, 1.0);
        float occ2 = clamp((z_c2 - z_here) * 0.48, 0.0, 1.0);
        float occ3 = clamp((z_c3 - z_here) * 0.40, 0.0, 1.0);
        float drop_sh = clamp((occ1 * 0.52 + occ2 * 0.34 + occ3 * 0.22) * shadow_depth, 0.0, 0.78);

        // Cool architectural navy-tinted shadow preserves crisp cardstock color purity
        vec3 shadow_tint = mix(col * 0.36, navy_col * 0.32, 0.42);
        col = mix(col, shadow_tint, drop_sh);

        // Crisp paper-thickness edge catchlight on cut edges facing upper-left gallery light
        if (cut_highlights) {
            float eps = max(0.0032, px * 1.4);
            float z_up = shadowbox_height(p + light_dir * eps, turn);
            float z_dn = shadowbox_height(p - light_dir * eps, turn);
            // Positive when lower step sits on light side -> cut cliff faces light directly!
            float lit_cliff = clamp((z_here - z_up) * 0.85, 0.0, 1.0);
            float dark_cliff = clamp((z_here - z_dn) * 0.60, 0.0, 1.0);
            col += vec3(0.14, 0.14, 0.13) * lit_cliff * (0.45 + 0.55 * smoothstep(1.5, 4.0, z_here));
            col -= vec3(0.045, 0.055, 0.075) * dark_cliff;
        }

        // Crisp cool-slate outer perimeter bevel so Top Ivory mat stays sharp on pure white desktops
        float outer_edge = 1.0 - smoothstep(0.0, 0.0044 + px, R_OUT - r);
        col = mix(col, slate_col * 0.75, outer_edge * 0.72);

        lay(o, clamp(col, 0.0, 1.0), box_m * appear);
    }

    // Integrated architectural ivory paper-ribbon progress arc recessed along the Navy collar
    float prog_sh = progress_arc(p - (-light_dir) * 0.008, 0.408, 0.015);
    if (prog_sh > 0.0001) {
        lay(o, navy_col * 0.30, prog_sh * 0.45 * shadow_depth * appear);
    }
    float prog = progress_arc(p, 0.408, 0.013);
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, mist_col, 0.22);
        lay(o, prog_col, prog * appear);
    }

    return o;
}
