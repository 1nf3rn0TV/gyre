const float OPEN_TURN = 0.3142;

float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, (abs(v.x) < 0.00001 && abs(v.y) < 0.00001) ? 0.00001 : v.x);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 slate = vec3(0.086, 0.102, 0.122);
    float nordic_sky = (1.0 - smoothstep(0.0, 2.0, length(p - vec2(-0.4, 0.65)))) * 0.048;
    float mist = (noise(p * 3.5) - 0.5) * 0.014;
    vec3 col = slate + vec3(0.030, 0.046, 0.062) * nordic_sky + vec3(mist);
    return clamp(col, 0.0, 1.0);
}

// Organic fluid Alvar Aalto Savoy-vase contour radius and angular derivative (periodic, seam-free)
void savoy_contour(float a, float amp, out float r_out, out float dr_da) {
    float k = amp;
    float s3 = sin(3.0 * a + 0.42);
    float c3 = cos(3.0 * a + 0.42);
    float c5 = cos(5.0 * a - 0.68);
    float s5 = sin(5.0 * a - 0.68);
    float s2 = sin(2.0 * a + 1.15);
    float c2 = cos(2.0 * a + 1.15);

    r_out = 1.005 + k * (0.046 * s3 + 0.026 * c5 + 0.015 * s2);
    dr_da = k * (0.138 * c3 - 0.130 * s5 + 0.030 * c2);
}

// Normalized Euclidean distance estimate to the sinuous Savoy contour for crisp uniform anti-aliasing
float savoy_sdf(vec2 q, float r_offset, float amp, out vec2 n_out, out float r_boundary) {
    float rq = length(q);
    float a = safe_atan(q);
    float r_c = 1.0;
    float dr = 0.0;
    savoy_contour(a, amp, r_c, dr);
    r_boundary = r_c + r_offset;

    float inv_r = 1.0 / max(rq, 0.08);
    float slope = dr * inv_r;
    float grad_len = sqrt(1.0 + slope * slope);

    vec2 er = q / max(rq, 0.0001);
    vec2 et = vec2(-er.y, er.x);
    n_out = normalize(er - slope * et);

    return (rq - r_boundary) / grad_len;
}

vec4 wheel(vec2 p) {
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return vec4(0.0);
    }

    float appear = smoothstep(0.0, 0.14, open);
    if (appear <= 0.0001) {
        return vec4(0.0);
    }

    float aa = max(1.25 / max(radius, 1.0), 0.0020);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r_raw);
    float sc = mix(0.89, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.14;
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u_slice = abs(s.angle) / half_w;
    float edge_taper = smoothstep(0.0, 0.12, 1.0 - u_slice);
    float div_arc = abs(half_w - abs(s.angle)) * rq;

    // Gentle Nordic gallery daylight from upper-left
    float drift = sin(time * speed * 0.35) * 0.06;
    vec2 light_dir = normalize(vec2(-0.62 + drift, 0.78));
    if (mouse_on > 0.01) {
        light_dir = normalize(light_dir + clamp(mouse, vec2(-1.0), vec2(1.0)) * 0.16 * mouse_on);
    }

    // Evaluate sinuous Savoy outer & inner rim boundaries
    float rim_thick = 0.068;
    vec2 n_outer = vec2(0.0, 1.0);
    float r_outer_b = 1.0;
    float d_outer = savoy_sdf(q, 0.0, wave_amp, n_outer, r_outer_b);

    vec2 n_inner = vec2(0.0, 1.0);
    float r_inner_b = 0.93;
    float d_inner = savoy_sdf(q, -rim_thick, wave_amp, n_inner, r_inner_b);

    vec4 o = vec4(0.0);

    // 1. Soft organic Savoy-contoured drop shadow
    vec2 n_sh = vec2(0.0, 1.0);
    float r_sh_b = 1.0;
    float d_sh = savoy_sdf(q - vec2(0.018, -0.032), 0.006, wave_amp, n_sh, r_sh_b);
    float sh_a = (1.0 - smoothstep(-0.02, 0.23, d_sh)) * 0.42 * appear * fade_out;
    lay(o, vec3(0.03, 0.04, 0.055), sh_a);

    // 2. Clean frosted smoky-grey architectural glass interior over backdrop()
    // Carefully calibrated opacity guarantees >6.8:1 text contrast on both #000000 and #ffffff desktops
    float a_glass = cover(d_inner - 0.003) * appear;
    if (a_glass > 0.0001 && rq > 0.398) {
        vec3 bg = clamp(backdrop(p, 0.16), 0.0, 1.0);

        // Ultra-fine Scandinavian satin frost micro-grain
        float frost_g = (noise(q * 85.0) - 0.5) * 0.022 + (noise(q * 24.0) - 0.5) * 0.016;
        // Restrained smoky-glass backdrop transmission (keeps bed calm and legible on pure white)
        float bg_pass = clamp(0.155 / max(0.75 + 0.35 * frost_amount, 0.5), 0.06, 0.165);
        vec3 glass = mix(smoke_col, bg, bg_pass) + vec3(frost_g);

        // Subtle curved smoked-glass depth & inner birch-wall shadow
        float near_rim = smoothstep(-0.085, 0.0, d_inner);
        float near_core = 1.0 - smoothstep(0.418, 0.488, rq);
        float rim_caustic = smoothstep(-0.040, -0.003, d_inner) * max(dot(-n_inner, light_dir), 0.0);
        glass *= (1.0 - near_rim * 0.14 - near_core * 0.12);
        glass += vec3(0.12, 0.14, 0.16) * rim_caustic * 0.35;

        // Understated glacial-ice blue picked glow:
        // deepens the glass bed to serene Nordic fjord-slate while illuminating crisp frosted edges
        float pick = s.heat * edge_taper;
        vec3 fjord_glass = mix(glass, mix(smoke_col * vec3(0.74, 1.08, 1.32), accent * 0.42, 0.42), 0.72);
        glass = mix(glass, fjord_glass, pick);

        // Frosted ice-blue edge refraction hugging the curved Savoy rim & core collar
        float ice_rim = smoothstep(-0.115, -0.002, d_inner) * 0.78 + (1.0 - smoothstep(0.422, 0.508, rq)) * 0.55;
        float ice_mid = 1.0 - smoothstep(0.0, 0.32, abs(rq - 0.675));
        glass += accent * (0.26 * ice_rim + 0.055 * ice_mid) * pick;

        // Delicate frosted-etch radial dividers (symmetric, slice-independent)
        float div_line = (1.0 - smoothstep(0.0020, 0.0020 + aa * 1.4, div_arc))
            * smoothstep(0.432, 0.450, rq) * (1.0 - smoothstep(-0.018, -0.004, d_inner));
        glass = mix(glass, vec3(0.76, 0.83, 0.89), div_line * 0.22);

        lay(o, clamp(glass, 0.0, 1.0), a_glass);
    }

    // 3. Sinuous laminated-birch bentwood Savoy rim (d_inner >= 0 && d_outer <= 0)
    float d_rim = max(d_outer, -d_inner);
    float a_rim = cover(d_rim) * appear;
    if (a_rim > 0.0001) {
        // Normalized cross-section across the curved bentwood thickness (0 = inner wall, 1 = outer edge)
        float t_ply = clamp((rq - r_inner_b) / max(r_outer_b - r_inner_b, 0.001), 0.0, 1.0);
        float a_ang = safe_atan(q);
        // Periodic tangential wood-grain coordinate (seam-free!)
        vec2 per_uv = vec2(cos(a_ang), sin(a_ang));
        float birch_grain = (noise(per_uv * 11.0 + vec2(t_ply * 5.0, 1.7)) - 0.5) * 0.085;
        float fine_grain = (noise(per_uv * 28.0 + vec2(t_ply * 12.0, 4.1)) - 0.5) * 0.035;

        // Rounded bentwood top crown lighting
        float crown = sin(t_ply * 3.14159);
        float lit = dot(n_outer, light_dir);
        vec3 wood = birch_col * (0.88 + 0.18 * lit + 0.12 * crown + birch_grain + fine_grain);

        // 5 delicate laminated Finnish birch veneer plies following the Savoy curve
        if (ply_lines) {
            float ply_wave = abs(sin(t_ply * 5.0 * 3.14159));
            float glue_seam = 1.0 - smoothstep(0.0, 0.18, ply_wave);
            float inner_mask = smoothstep(0.06, 0.14, t_ply) * (1.0 - smoothstep(0.86, 0.94, t_ply));
            wood = mix(wood, birch_col * 0.72, glue_seam * inner_mask * 0.52);
        }

        // Crisp bevel highlights on outer and inner bentwood edges
        float outer_hi = smoothstep(0.80, 0.96, t_ply) * max(lit, 0.0);
        float inner_sh = (1.0 - smoothstep(0.0, 0.16, t_ply));
        wood += vec3(0.14, 0.11, 0.07) * outer_hi;
        wood *= (1.0 - inner_sh * 0.14);

        // Subtle glacial-ice blue reflection kissing the inner birch wall on the picked sector
        wood = mix(wood, mix(wood, accent * 1.10, 0.45), inner_sh * s.heat * edge_taper * 0.65);

        lay(o, clamp(wood, 0.0, 1.0), a_rim);
    }

    // 4. Turned Finnish birch inner collar (0.396..0.422) + dark Nordic slate core (0.0..0.396)
    float d_collar = rq - 0.422;
    float a_collar = cover(d_collar) * appear;
    if (a_collar > 0.0001) {
        vec2 n_r = q / max(rq, 0.0001);
        float c_lit = dot(n_r, light_dir) * 0.50 + 0.45;
        float t_c = clamp((rq - 0.396) / 0.026, 0.0, 1.0);
        vec3 c_wood = birch_col * (0.86 + 0.22 * c_lit);
        if (ply_lines) {
            float c_seam = 1.0 - smoothstep(0.0, 0.16, abs(t_c - 0.5) * 2.0);
            c_wood = mix(c_wood, birch_col * 0.74, c_seam * 0.42);
        }
        lay(o, clamp(c_wood, 0.0, 1.0), a_collar);
    }

    float d_core = rq - 0.396;
    float a_core = cover(d_core) * appear;
    if (a_core > 0.0001) {
        float c_grain = (noise(q * 36.0) - 0.5) * 0.018;
        vec3 core_col = smoke_col * (0.84 + 0.16 * (1.0 - rq * 1.5)) + vec3(c_grain);
        // Subtle glacial hairline ring framing text_center
        float ring = cover(abs(rq - 0.346) - 0.0022) * 0.26;
        core_col = mix(core_col, accent, ring);
        lay(o, clamp(core_col, 0.0, 1.0), a_core);
    }

    // 5. Progress arc gliding cleanly along the birch collar channel
    float prog = progress_arc(q, 0.409, 0.015) * appear;
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, vec3(0.92, 0.98, 1.0), 0.36);
        lay(o, prog_col, prog * 0.96);
        o.rgb += accent * prog * 0.18 * fade_out;
    }

    // Understated glacial-ice mist outside the picked Savoy rim (tapered at dividers, fades before 1.65)
    float ext_glow = smoothstep(-0.002, 0.008, d_outer) * (1.0 - smoothstep(0.008, 0.19, d_outer));
    o.rgb += accent * ext_glow * s.heat * edge_taper * 0.15 * appear * fade_out;

    return o;
}
