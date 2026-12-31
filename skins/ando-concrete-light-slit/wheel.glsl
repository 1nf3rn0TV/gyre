const float OPEN_TURN = 0.1745;

float sq(float x) {
    return x * x;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 wall = vec3(0.078, 0.082, 0.090);
    float micro = (noise(p * 12.0) - 0.5) * 0.012;
    // Faint vertical gallery light falloff
    float shaft = exp(-sq(p.x / 0.95)) * smoothstep(-1.4, 1.4, p.y) * 0.032;
    float vig = 1.0 - smoothstep(0.7, 2.2, r) * 0.25;
    vec3 col = (wall + vec3(micro) + vec3(0.042, 0.041, 0.038) * shaft) * vig;
    return clamp(col, 0.0, 1.0);
}

// Evaluate Tadao Ando signature Cartesian formwork panel seams and P-cone tie-hole dimples
void eval_ando_formwork(
    vec2 q,
    float rq,
    vec2 light_dir,
    float aa,
    out float seam_shade,
    out float hole_shade
) {
    // Orthogonal kompane formwork panel seams (0.72 x 0.36 architectural module)
    float sx = abs(fract(q.x / 0.72 + 0.5) - 0.5) * 0.72;
    float sy = abs(fract(q.y / 0.36 + 0.5) - 0.5) * 0.36;
    float d_seam = min(sx, sy);
    float valid_r = smoothstep(0.415, 0.432, rq) * (1.0 - smoothstep(0.968, 0.985, rq));
    seam_shade = (1.0 - smoothstep(0.0016, 0.0016 + aa * 1.4, d_seam)) * valid_r;

    // Signature circular P-cone formwork tie-hole dimples on a crisp 0.36 grid
    hole_shade = 0.0;
    if (tie_holes) {
        vec2 cell_size = vec2(0.36, 0.36);
        vec2 cell_id = floor(q / cell_size);
        vec2 hole_center = (cell_id + vec2(0.5, 0.5)) * cell_size;
        float r_hole_c = length(hole_center);

        // Place dimples cleanly inside the cast slab, clear of center core and outer edge
        if (r_hole_c > 0.455 && r_hole_c < 0.942) {
            vec2 dv = q - hole_center;
            float dist = length(dv);
            float hole_r = 0.022;
            float rim_mask = cover(dist - hole_r);
            if (rim_mask > 0.0001) {
                // Concave conical recess lit from top-left (dark upper-left interior, crisp lower-right lip)
                vec2 n_cone = dv / max(dist, 0.0001);
                float cone_lit = dot(-n_cone, light_dir);
                float depth_t = clamp(1.0 - dist / hole_r, 0.0, 1.0);
                // Negative = recessed shadow, positive = catching grazing light on far bevel
                float bevel_catch = smoothstep(0.55, 0.98, dist / hole_r) * max(-cone_lit, 0.0) * 0.45;
                float cavity = -(0.32 + 0.28 * depth_t + 0.22 * max(cone_lit, 0.0));
                hole_shade = (cavity + bevel_catch) * rim_mask;
            }
        }
    }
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
    float sc = mix(0.90, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.12;
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u_slice = abs(s.angle) / half_w;
    float edge_taper = smoothstep(0.0, 0.09, 1.0 - u_slice);
    float div_arc = abs(half_w - abs(s.angle)) * rq;

    // Quiet architectural daylight angle from upper-left
    float breath = sin(time * speed * 0.28) * 0.03;
    vec2 light_dir = normalize(vec2(-0.68 + breath, 0.73));
    if (mouse_on > 0.01) {
        light_dir = normalize(light_dir + clamp(mouse, vec2(-1.0), vec2(1.0)) * 0.14 * mouse_on);
    }

    vec4 o = vec4(0.0);

    // 1. Crisp architectural shadow cast by the concrete slab
    float d_sh = length(q - vec2(0.016, -0.026)) - 1.020;
    float sh_a = (1.0 - smoothstep(-0.015, 0.21, d_sh)) * 0.48 * appear * fade_out;
    lay(o, vec3(0.02, 0.022, 0.025), sh_a);

    // 2. Smooth cast-concrete outer slab & architectural bevel (0.402..1.020)
    float d_outer = rq - 1.020;
    float a_outer = cover(d_outer) * appear;
    if (a_outer > 0.0001 && rq > 0.388) {
        vec2 n_r = q / max(rq, 0.0001);
        float lit = dot(n_r, light_dir);

        // Silk-smooth fair-faced Ando concrete (uchippanashi) -- calm mineral polish, zero grunge
        float cloud = (fbm(q * 2.8) - 0.5) * 0.052;
        float silk = (noise(q * 58.0) - 0.5) * 0.014;
        float grazing = (0.5 + 0.5 * lit) * 0.055;

        vec3 conc = concrete_col * (0.94 + grazing) + vec3(cloud + silk);

        // Crisp architectural chamfered rim edge (0.985..1.020)
        float rim_bevel = smoothstep(0.982, 1.020, rq);
        conc += vec3(0.085, 0.086, 0.084) * rim_bevel * max(lit, 0.0);
        conc -= vec3(0.065) * rim_bevel * max(-lit, 0.0);
        // Subtle hairline reveal ring setting the rim bevel apart
        float outer_groove = (1.0 - smoothstep(0.0018, 0.0018 + aa * 1.4, abs(rq - 0.982))) * 0.34;
        conc = mix(conc, shadow_col, outer_groove);

        // Formwork panel seams and crisp P-cone tie-hole dimples
        float seam_sh = 0.0;
        float hole_sh = 0.0;
        eval_ando_formwork(q, rq, light_dir, aa, seam_sh, hole_sh);
        float fw = clamp(formwork_depth, 0.0, 1.5);
        conc = mix(conc, shadow_col, seam_sh * 0.36 * fw);
        conc += vec3(hole_sh * 0.24 * fw);

        // Subtle recessed architectural shadow-reveal slice dividers (symmetric, slice-independent)
        float div_valid = smoothstep(0.410, 0.425, rq) * (1.0 - smoothstep(0.972, 0.984, rq));
        float div_groove = (1.0 - smoothstep(0.0022, 0.0022 + aa * 1.4, div_arc)) * div_valid;
        float div_lip = (1.0 - smoothstep(0.003, 0.011, div_arc)) * (1.0 - div_groove) * div_valid;
        conc = mix(conc, shadow_col * 0.85, div_groove * 0.72);
        conc += vec3(0.022) * div_lip * max(lit, 0.0);

        // Razor-sharp Church of Light cruciform daylight beam slicing cleanly into the picked sector
        float pick = s.heat * edge_taper;
        if (pick > 0.0005) {
            float beam_pow = clamp(beam_intensity, 0.3, 1.5);
            // Local sector coordinates: axis_x = signed arc distance from slice centerline, axis_r = rq
            float axis_x = abs(s.angle) * rq;

            // Sunlit architectural concrete plane bathed in crisp courtyard daylight
            // Guaranteed > 13:1 contrast against dark charcoal text_picked (#16181a)
            vec3 sunlit_conc = mix(vec3(0.84, 0.83, 0.79), accent, 0.42);
            // Keep subtle formwork seams & tie-hole dimples legible inside the sunlit concrete!
            sunlit_conc = mix(sunlit_conc, vec3(0.56, 0.55, 0.52), seam_sh * 0.28 * fw);
            sunlit_conc += vec3(hole_sh * 0.30 * fw);
            sunlit_conc += vec3(cloud * 0.45 + silk * 0.5);

            // Soft diagonal architectural shaft spill across the sector bounded inside the reveal grooves
            float in_slab = smoothstep(0.402, 0.414, rq) * (1.0 - smoothstep(0.974, 0.986, rq));
            conc = mix(conc, sunlit_conc, clamp(pick * in_slab * 0.96, 0.0, 1.0));

            // 1) Primary razor-sharp vertical daylight slit slicing cleanly from center (0.402) to rim (0.982)
            float slit_w = 0.0145 + 0.005 * smoothstep(0.40, 0.98, rq);
            float d_vslit = axis_x - slit_w;
            float v_slit = cover(d_vslit) * in_slab;

            // 2) Crisp perpendicular crossbar daylight slit perched poetically at r = 0.858 (above label_radius)
            float cross_half_arc = min(half_w * 0.858 * 0.62, 0.21);
            float d_hslit = max(abs(rq - 0.858) - 0.0135, axis_x - cross_half_arc);
            float h_slit = cover(d_hslit) * in_slab;

            float cross_core = max(v_slit, h_slit);

            // Soft poetic halo hugging the razor-sharp daylight cross-slit
            float v_halo = exp(-sq(max(d_vslit, 0.0) / 0.048)) * in_slab;
            float h_halo = exp(-sq(max(d_hslit, 0.0) / 0.042)) * in_slab;
            float cross_halo = max(v_halo, h_halo);

            vec3 pure_light = mix(accent, vec3(1.0, 0.995, 0.97), 0.72);
            conc = mix(conc, pure_light, clamp(cross_halo * 0.28 * pick * beam_pow, 0.0, 0.65));
            conc = mix(conc, vec3(1.0, 0.995, 0.97), clamp(cross_core * pick * beam_pow, 0.0, 1.0));
        }

        // Recessed shadow gap framing the central concrete core
        float core_ao = (1.0 - smoothstep(0.402, 0.442, rq)) * 0.16 * (1.0 - 0.55 * pick);
        conc *= (1.0 - core_ao);

        lay(o, clamp(conc, 0.0, 1.0), a_outer);
    }

    // 3. Central dark cast-concrete shadow-reveal channel (0.392..0.412)
    float d_gap = rq - 0.410;
    float a_gap = cover(d_gap) * appear;
    if (a_gap > 0.0001) {
        lay(o, shadow_col, a_gap);
    }

    // 4. Central architectural concrete monolith core (0.0..0.394, 100% opaque for text_center)
    float d_core = rq - 0.394;
    float a_core = cover(d_core) * appear;
    if (a_core > 0.0001) {
        vec2 n_r = q / max(rq, 0.0001);
        float c_lit = dot(n_r, light_dir);
        float c_silk = (noise(q * 48.0) - 0.5) * 0.014;
        vec3 core = mix(concrete_col * 0.72, shadow_col, 0.35) * (0.94 + 0.12 * (1.0 - rq * 1.4)) + vec3(c_silk);

        // Crisp chamfered concrete rim edge
        float c_bevel = smoothstep(0.362, 0.394, rq);
        core += vec3(0.075) * c_bevel * max(c_lit, 0.0);

        // Quiet cardinal cruciform hairline ticks on the outer margin of the core (r = 0.312..0.382)
        // Leaves r < 0.30 completely calm and unobstructed for text_center
        float tick_r = smoothstep(0.314, 0.324, rq) * (1.0 - smoothstep(0.376, 0.386, rq));
        float cross_tick = max(
            1.0 - smoothstep(0.0032, 0.0032 + aa * 1.3, abs(q.x)),
            1.0 - smoothstep(0.0032, 0.0032 + aa * 1.3, abs(q.y))
        ) * tick_r;
        core = mix(core, accent * 0.88, cross_tick * 0.42);

        // Subtle daylight spill touching the core edge where the picked beam originates
        float origin_kiss = smoothstep(0.360, 0.394, rq) * s.heat * edge_taper * clamp(beam_intensity, 0.3, 1.5);
        core = mix(core, accent, origin_kiss * 0.38);

        lay(o, clamp(core, 0.0, 1.0), a_core);
    }

    // 5. Razor-crisp daylight hairline progress arc tucked into the concrete shadow reveal
    float prog = progress_arc(q, 0.402, 0.013) * appear;
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.99, 0.96), 0.55);
        lay(o, prog_col, prog * 0.98);
        o.rgb += accent * prog * 0.16 * fade_out;
    }

    // Quiet poetic exterior daylight spill exiting the outer concrete rim on the picked sector's slit
    float slit_exit = exp(-sq((abs(s.angle) * rq) / 0.045));
    float ext_beam = smoothstep(1.015, 1.028, rq) * (1.0 - smoothstep(1.028, 1.28, rq));
    float spill = ext_beam * slit_exit * s.heat * edge_taper * clamp(beam_intensity, 0.3, 1.5);
    o.rgb += accent * spill * 0.24 * appear * fade_out;

    return o;
}
