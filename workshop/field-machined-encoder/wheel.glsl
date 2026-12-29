const float OPEN_TURN = 0.3491;

float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, abs(v.x) < 1e-6 ? 1e-6 : v.x);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.894, 0.906, 0.925);
    float light = clamp(1.0 - 0.09 * length(p - vec2(-0.35, 0.45)), 0.86, 1.04);
    float vig = 1.0 - 0.06 * smoothstep(0.5, 1.9, r);
    // Whisper-fine Stockholm drafting dot grid on studio surface
    vec2 g = fract(p * 8.0) - 0.5;
    float gdot = (1.0 - smoothstep(0.02, 0.045, length(g))) * 0.028;
    return base * light * vig - vec3(gdot);
}

vec3 encoder_color(float id) {
    float m = mod(floor(id + 0.5), 4.0);
    if (m < 0.5) {
        return ochre_col;
    }
    if (m < 1.5) {
        return cobalt_col;
    }
    if (m < 2.5) {
        return accent;
    }
    return vec3(0.42, 0.47, 0.53);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68 || open <= 0.0001) {
        return vec4(0.0);
    }

    float appear = smoothstep(0.0, 0.14, open);
    float sc = mix(0.82, 1.0, clamp(open, 0.0, 1.05));
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = abs(s.angle) / half_w;
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_taper = h * edge_taper;

    vec2 dir = q / max(rq, 0.0001);
    vec2 light_dir = normalize(vec2(-0.55, 0.83));
    float ldot = dot(dir, light_dir);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, r);
    vec4 o = vec4(0.0);

    // Precision 60-flute CNC micro-knurled rim modulation (exact integer -> zero branch seam)
    float ang_q = safe_atan(vec2(q.y, q.x));
    float knurl_phase = (ang_q - turn) * 60.0;
    float knurl_wave = 0.5 + 0.5 * cos(knurl_phase);
    float knurl_slope = sin(knurl_phase);
    float knurl_amp = 0.0075 * clamp(knurl_depth, 0.0, 1.5);
    float r_outer = 1.032 + knurl_amp * (knurl_wave - 0.5);

    // 1. Crisp industrial drop shadow & ambient occlusion ring
    vec2 sh_q = q - vec2(0.020, -0.034);
    float sh_d = length(sh_q) - 1.032;
    float sh_a = (1.0 - smoothstep(-0.02, 0.24, sh_d)) * 0.27 * fade_out * appear;
    lay(o, vec3(0.05, 0.06, 0.08), sh_a);
    float ao_a = (1.0 - smoothstep(0.0, 0.038, rq - r_outer)) * 0.28 * fade_out * appear;
    lay(o, vec3(0.07, 0.08, 0.10), ao_a);

    // 2. Precision CNC micro-chamfered knurled collar (r = 0.955 .. r_outer)
    float collar_m = cover(rq - r_outer) * appear;
    if (collar_m > 0.001) {
        float tang_light = dot(vec2(-dir.y, dir.x), light_dir);
        float flute_lit = clamp(0.84 + 0.22 * ldot + 0.20 * knurl_slope * tang_light * clamp(knurl_depth, 0.0, 1.5), 0.45, 1.25);
        vec3 rim = alu_col * 0.88 * flute_lit;
        // Machined 45-degree bright specular chamfer at r = 0.958 .. 0.974
        float chamf = smoothstep(0.954, 0.964, rq) * (1.0 - smoothstep(0.966, 0.978, rq));
        rim = mix(rim, vec3(0.96, 0.97, 0.99), chamf * (0.32 + 0.46 * max(ldot, 0.0)));
        // Dark machined undercut right at the outer edge for pure-white desktop legibility
        float lip_dark = smoothstep(r_outer - 0.011, r_outer, rq);
        rim = mix(rim, alu_col * 0.38, lip_dark * 0.72);
        lay(o, rim, collar_m);
    }

    // 3. Bead-blasted machined silver aluminum faceplate (r = 0.410 .. 0.958)
    float face_sdf = max(0.410 - rq, rq - 0.958);
    float face_m = cover(face_sdf) * appear;
    if (face_m > 0.001) {
        float satin = 0.94 + 0.07 * dot(q, light_dir);
        vec3 alu = alu_col * satin;

        // Subtle isotropic bead-blasted aluminum micro-texture
        if (bead_grain) {
            float b1 = noise(q * 115.0) - 0.5;
            float b2 = noise(q * 240.0 + vec2(17.3, 9.1)) - 0.5;
            alu += vec3((b1 * 0.65 + b2 * 0.35) * 0.026);
        }

        // Crisp subtle satin lift on picked slice bed (tapered cleanly to 0 at dividers!)
        vec3 picked_alu = mix(alu_col * 1.10, vec3(0.94, 0.955, 0.97), 0.52);
        alu = mix(alu, picked_alu, h_taper * 0.90);

        // Clean recessed CNC shadow rings along outer collar & inner core step
        float outer_step_sh = smoothstep(0.930, 0.958, rq) * (0.14 - 0.06 * ldot);
        float inner_step_sh = (1.0 - smoothstep(0.410, 0.440, rq)) * (0.12 + 0.06 * ldot);
        alu *= 1.0 - max(outer_step_sh, 0.0) - max(inner_step_sh, 0.0);

        // Razor-crisp milled radial channel dividers (completely slice-independent)
        float div_d = abs(half_w - abs(s.angle)) * rq;
        float div_r = smoothstep(0.425, 0.440, rq) * (1.0 - smoothstep(0.934, 0.948, rq));
        float div_dark = cover(div_d - 0.0028) * div_r;
        float div_bright = cover(abs(div_d - 0.0048) - 0.0014) * div_r * (0.35 + 0.45 * max(ldot, 0.0));
        alu = mix(alu, alu_col * 0.62, div_dark * 0.80);
        alu = mix(alu, vec3(0.97, 0.98, 0.99), div_bright * 0.52);

        // Tactile color-coded recessed rotary encoder dimples (r = 0.865, centered per slice)
        vec3 e_col = encoder_color(s.id);
        vec2 sxy = vec2(rq * sin(s.angle), rq * cos(s.angle));
        vec2 dimp_c = vec2(0.0, 0.865);
        float max_rad = 0.24 * 0.865 * s.width;
        float dimp_r = min(0.045, max_rad);
        float d_dimp = length(sxy - dimp_c) - dimp_r;

        // Precision machined chamfer collar around each dimple
        float d_chamf = abs(d_dimp - 0.0055) - 0.0045;
        float chamf_m = cover(d_chamf);
        if (chamf_m > 0.001) {
            vec2 dv = normalize((sxy - dimp_c) + vec2(1e-5, 0.0));
            float cl = 0.5 + 0.5 * dot(dv, normalize(vec2(-0.5, 0.86)));
            vec3 c_rim = mix(alu_col * 0.68, vec3(0.98, 0.99, 1.0), cl);
            // Micro-LED ring illuminates subtly in the encoder's own color when picked
            c_rim = mix(c_rim, e_col * 1.15, h * 0.82);
            alu = mix(alu, c_rim, chamf_m * 0.88);
        }

        // Concave tactile painted dimple interior (depresses cleanly on hover)
        float dimp_m = cover(d_dimp);
        if (dimp_m > 0.001) {
            vec2 dp = (sxy - dimp_c) / max(dimp_r, 0.001);
            float r2 = min(dot(dp, dp), 1.0);
            float bowl_z = sqrt(max(1.0 - r2, 0.0));
            // Concave bowl normal points inward toward center
            vec3 n_bowl = normalize(vec3(-dp * (0.72 + 0.20 * h), bowl_z + 0.38));
            float bowl_lit = clamp(dot(n_bowl, normalize(vec3(-0.45, 0.65, 0.61))), 0.15, 1.0);
            vec3 d_col = e_col * (0.64 + 0.48 * bowl_lit + 0.12 * h);
            // Tiny crisp recessed center tactile dot inside the encoder cap
            float pin_m = cover(length(dp) - 0.22);
            d_col = mix(d_col, d_col * 1.24 + vec3(0.08), pin_m * (0.45 + 0.45 * h));
            alu = mix(alu, d_col, dimp_m);
        }

        // Precision color-coded hairline arc on outer shoulder of picked slice (tapered!)
        float top_arc = cover(abs(rq - 0.942) - 0.006) * smoothstep(0.0, 0.14, 0.86 - u) * h_taper;
        alu = mix(alu, e_col, top_arc * 0.92);

        // Minimalist inner registration tick right above the center collar
        float reg_tick = cover(max(abs(sxy.x) - 0.005, abs(sxy.y - 0.448) - 0.015));
        vec3 tick_col = mix(alu_col * 0.62, e_col, h);
        alu = mix(alu, tick_col, reg_tick * 0.88);

        lay(o, alu, face_m);
    }

    // 4. Precision recessed matte-graphite OLED center well (r = 0.0 .. 0.412)
    float core_m = cover(rq - 0.412) * appear;
    if (core_m > 0.001) {
        vec3 glass = core_col * (0.94 + 0.10 * dot(q, light_dir));
        // Subtle technical radial ring scale outside the center text bed (r = 0.365)
        float scale_r = cover(abs(rq - 0.368) - 0.0018);
        glass = mix(glass, vec3(0.32, 0.36, 0.42), scale_r * 0.55);
        // 4 subtle hairline compass registration marks at 12/3/6/9 o'clock
        float cross_axis = min(abs(q.x), abs(q.y));
        float cross_r = smoothstep(0.355, 0.360, rq) * (1.0 - smoothstep(0.382, 0.387, rq));
        float cross_m = cover(cross_axis - 0.0022) * cross_r;
        glass = mix(glass, vec3(0.55, 0.60, 0.66), cross_m * 0.72);
        // Bright CNC silver chamfer bezel ring framing the OLED well (r = 0.396 .. 0.412)
        float c_bevel = smoothstep(0.392, 0.402, rq);
        vec3 bevel_c = mix(alu_col * 0.52, vec3(0.95, 0.96, 0.98), 0.45 + 0.55 * max(ldot, 0.0));
        glass = mix(glass, bevel_c, c_bevel * 0.88);
        lay(o, glass, core_m);
    }

    // 5. Integrated precision progress arc tucked into the inner machined bevel groove
    float prog = progress_arc(q, 0.418, 0.015) * appear;
    if (prog > 0.001) {
        vec3 p_col = mix(cobalt_col, accent, clamp(progress, 0.0, 1.0));
        lay(o, p_col, prog * 0.96);
    }

    // Subtle crisp metallic sweep reflection along CNC chamfer toward mouse
    if (mouse_on > 0.01) {
        vec2 mdir = mouse / max(length(mouse), 0.0001);
        float m_hl = sq(sq(max(dot(dir, mdir), 0.0)));
        float edge_ring = cover(abs(rq - 0.960) - 0.0045);
        o.rgb += vec3(0.95, 0.97, 1.0) * m_hl * edge_ring * 0.24 * mouse_on * appear;
    }

    return o;
}
