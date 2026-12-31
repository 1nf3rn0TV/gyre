float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

// Analytical circular capillary wave packet: returns vec3(height, dH/dx, dH/dy)
vec3 ripple_packet(vec2 q, vec2 origin, float phase, float max_r, float freq, float amp) {
    vec2 d = q - origin;
    float dist = length(d);
    vec2 nd = d / max(dist, 0.0001);

    // Smooth lifecycle fade at birth (phase -> 0) and dissipation (phase -> 1)
    float life = smoothstep(0.0, 0.14, phase) * (1.0 - smoothstep(0.62, 1.0, phase));
    if (life <= 0.001 || amp <= 0.001) {
        return vec3(0.0);
    }

    float wave_r = phase * max_r;
    float sigma = mix(0.042, 0.135, phase);
    float delta = dist - wave_r;
    float env = exp(-sq(delta / max(sigma, 0.001)));
    float decay = 1.0 / (1.0 + dist * 2.4);
    float env_a = env * decay * life * amp;

    float k = freq;
    float ph = delta * k;
    float c = cos(ph);
    float sn = sin(ph);

    // Exact radial derivative of Gaussian-windowed capillary ripple
    float h_val = env_a * c;
    float dh_dr = env_a * (-k * sn - (2.0 * delta / max(sq(sigma), 0.0001)) * c);
    return vec3(h_val, nd * dh_dr);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.022, 0.030, 0.044);
    float vig = 1.0 - smoothstep(0.18, 1.85, r);
    vec3 col = base * (0.70 + 0.34 * vig);
    // Faint moonlit pond mist reflection
    float haze = exp(-sq((r - 0.96) * 2.8)) * 0.028;
    col += vec3(0.32, 0.48, 0.65) * haze;
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68) {
        return o;
    }

    float open_c = clamp(open, 0.0, 1.0);
    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return o;
    }

    float op_scale = mix(0.35, 1.0, open_c) + max(open - 1.0, 0.0) * 0.06;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.3927, twist = 0.0
    float turn = (1.0 - open) * 0.3927;
    Slice s = slice_at(p, turn);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);

    float t = time * speed;
    float fade_out = 1.0 - smoothstep(1.32, 1.64, raw_r);
    float div_dist = (half_w - abs(s.angle)) * safe_r;

    // Serene moonlit overhead lighting vector
    vec2 ldir = normalize(vec2(-0.46, 0.89));

    // 1. Soft dark basalt basin ground shadow
    float sh_alpha = (1.0 - smoothstep(-0.04, 0.30, raw_r - 1.05)) * 0.44 * fade_out * vis;
    lay(o, vec3(0.010, 0.015, 0.024), sh_alpha);

    // 2. Honed Black-Basalt Architectural Pond Coping Rim (r = 0.984 .. 1.036, razor-clean on #fff & #000)
    float rim_cov = cover(max(0.984 - r, r - 1.036));
    if (rim_cov > 0.001) {
        float u_r = clamp((r - 0.984) / 0.052, 0.0, 1.0);
        float stone_light = 0.68 + 0.32 * dot(dir, ldir);
        // Subtle honed stone micro-grain (100% periodic / continuous, zero s.id)
        float grain = 0.94 + 0.06 * noise(q * 36.0);
        vec3 rcol = slate_rim * stone_light * grain * (0.78 + 0.28 * sin(u_r * 3.14159265));
        // Wet water meniscus sheen along inner coping lip (r ~ 0.988)
        float wet_lip = exp(-sq((r - 0.988) / 0.0055));
        rcol += mix(accent, vec3(0.90, 0.96, 1.0), 0.55) * wet_lip * (0.24 + 0.24 * max(0.0, dot(dir, ldir)));
        // Subtle moonlit highlight along picked rim sector (tapered cleanly to 0 at dividers)
        rcol += mix(accent, vec3(1.0, 1.0, 1.0), 0.35) * wet_lip * h * edge_taper * 0.45;
        lay(o, rcol, rim_cov * vis);
    }

    // 3. Mirror-Calm Pitch-Dark Reflective Slate Water (r = 0.398 .. 0.988)
    float water_cov = cover(max(0.398 - r, r - 0.988));
    if (water_cov > 0.001) {
        // Accumulate seamless concentric circular raindrop ripples across entire water basin (ZERO s.id!)
        vec3 wave = vec3(0.0);

        // (a) Soft concentric raindrop ripples emanating directly from mouse position
        if (mouse_on > 0.01) {
            vec2 mq = mouse / max(op_scale, 0.001);
            float mr = length(mq);
            // Keep drop center gently within water basin when pointer approaches
            vec2 m_origin = mr > 0.95 ? mq * (0.95 / max(mr, 0.0001)) : mq;
            float m_in = 1.0 - smoothstep(1.10, 1.48, mr);
            for (int k = 0; k < 2; k++) {
                float ph = fract(t * 0.42 + float(k) * 0.50);
                wave += ripple_packet(q, m_origin, ph, 0.72, 46.0, 0.55 * mouse_on * m_in);
            }
        }

        // (b) Crisp concentric ripples expanding cleanly from the picked slice center (Global loop over count 2..12)
        float s_step = TAU / max(count, 2.0);
        for (int i = 0; i < 12; i++) {
            if (float(i) >= count) {
                break;
            }
            float hi = clamp(heat(float(i)), 0.0, 1.0);
            if (hi > 0.01) {
                float sa_w = float(i) * s_step + turn;
                vec2 drop_c = vec2(sin(sa_w), cos(sa_w)) * 0.70;
                // Two staggered expanding circular wave trains emanating cleanly across the pond
                float ph1 = fract(t * 0.48 + float(i) * 0.17);
                float ph2 = fract(ph1 + 0.50);
                wave += ripple_packet(q, drop_c, ph1, 0.92, 42.0, 0.85 * hi);
                wave += ripple_packet(q, drop_c, ph2, 0.92, 42.0, 0.62 * hi);
            }
        }

        // (c) Tranquil periodic ambient raindrop keeping the mirror pond quietly alive
        if (ambient_drops) {
            float cyc = floor(t * 0.28);
            float ph_a = fract(t * 0.28);
            float ang_a = hash(vec2(cyc, 2.7)) * TAU;
            float rad_a = mix(0.52, 0.88, hash(vec2(cyc, 8.3)));
            vec2 amb_o = vec2(cos(ang_a), sin(ang_a)) * rad_a;
            wave += ripple_packet(q, amb_o, ph_a, 0.84, 38.0, 0.46);
        }

        float rd = clamp(ripple_depth, 0.0, 2.0);
        vec2 grad = wave.yz * (0.042 * rd);
        // Clamp slope cleanly so reflections never blow out
        float g_len = length(grad);
        if (g_len > 0.85) {
            grad *= 0.85 / g_len;
        }
        vec3 n_water = normalize(vec3(-grad.x, -grad.y, 1.0));

        // Subtle mirror reflection of desktop backdrop() bent cleanly by ripple slopes (1 backdrop call)
        float rm = clamp(reflect_mix, 0.0, 1.5);
        vec3 bg_ref = backdrop(p + grad * 0.18, 0.03);

        // Mirror-calm pitch-dark obsidian slate water base (clamped reflection -> >9.5:1 contrast on #fff AND >16:1 on #000!)
        float basin_depth = smoothstep(0.40, 0.68, r) * (1.0 - smoothstep(0.84, 0.988, r));
        vec3 water_col = mix(obsidian_col * 0.85, slate_rim * 0.68, 0.34 * (1.0 - basin_depth));

        // Subtle Fresnel dark-water sky/desktop reflection
        float fresnel = 0.20 + 0.32 * clamp(g_len * 1.4, 0.0, 1.0);
        vec3 ref_clamped = bg_ref * vec3(0.17, 0.21, 0.26) * rm;
        water_col += ref_clamped * fresnel;

        // Whisper-subtle submerged basalt division lines beneath the calm water (symmetric, zero seam)
        float sub_div = (1.0 - smoothstep(0.0018, 0.0058, div_dist)) * smoothstep(0.404, 0.422, r) * (1.0 - smoothstep(0.968, 0.986, r));
        water_col = mix(water_col, slate_rim * 1.45 + accent * 0.12, sub_div * 0.38);

        // Subtle luminous slate pool lift inside picked slice (keeps deep mirror-dark contrast >9:1 for #ffffff text_picked)
        if (h > 0.002) {
            float pick_in = smoothstep(0.004, 0.014, div_dist);
            vec3 pick_water = mix(obsidian_col, slate_rim * 0.95 + accent * 0.14, 0.68);
            water_col = mix(water_col, pick_water, h * pick_in * 0.78);
            // Crisp moonlit capillary focus arc right inside outer coping edge (tapered cleanly to 0 at dividers)
            float pool_arc = exp(-sq((r - 0.972) / 0.007)) * h * edge_taper;
            water_col += mix(accent, vec3(0.94, 0.98, 1.0), 0.45) * pool_arc * 0.56;
        }

        // Crisp Moonlit Ripple Crest Specular & Subtle Wave Trough Shading
        vec3 l_vec = normalize(vec3(ldir.x * 0.55, ldir.y * 0.55, 1.0));
        vec3 h_vec = normalize(l_vec + vec3(0.0, 0.0, 1.0));
        float spec_main = pow(max(dot(n_water, h_vec), 0.0), 36.0);
        float spec_broad = pow(max(dot(n_water, l_vec), 0.0), 6.0);

        // Directional slope lighting: lit forward crest + crisp dark shadow trough
        float slope_lit = dot(n_water.xy, ldir);
        float crest_line = clamp(slope_lit * 1.35, 0.0, 1.0);
        float trough_sh = clamp(-slope_lit * 1.15, 0.0, 1.0);

        water_col *= 1.0 - 0.34 * trough_sh;
        vec3 crest_col = mix(accent, vec3(0.92, 0.97, 1.0), 0.58);
        water_col += crest_col * (crest_line * 0.38 + spec_main * 0.72 * clamp(g_len * 2.6, 0.0, 1.0));
        water_col += accent * spec_broad * clamp(g_len * 0.45, 0.0, 0.25) * 0.22;

        // Subtle inner & outer basin meniscus shading
        float basin_ao = smoothstep(0.398, 0.428, r) * (1.0 - smoothstep(0.955, 0.988, r));
        water_col *= mix(0.76, 1.0, basin_ao);

        lay(o, water_col, water_cov * 0.96 * vis);
    }

    // 4. Honed Basalt Inner Stepping-Stone Collar & Moonlit Progress Ring (r = 0.388 .. 0.404)
    float in_collar = cover(max(0.388 - r, r - 0.404));
    if (in_collar > 0.001) {
        float u_ic = clamp((r - 0.388) / 0.016, 0.0, 1.0);
        vec3 ic_col = mix(slate_rim * 0.90, mix(accent, vec3(0.88, 0.95, 1.0), 0.5), sin(u_ic * 3.14159265) * 0.48);
        lay(o, ic_col, in_collar * vis);
    }

    // Pitch-dark honed obsidian center stone (r = 0.0 .. 0.390, zero s.id, >16:1 contrast for text_center)
    float core_cov = cover(r - 0.390);
    if (core_cov > 0.001) {
        float c_grain = 0.95 + 0.05 * noise(q * 34.0);
        vec3 core = obsidian_col * (0.86 + 0.24 * smoothstep(0.15, 0.39, r)) * c_grain;
        // Subtle wet capillary sheen strictly along stone perimeter
        float wet_rim = smoothstep(0.335, 0.390, r);
        core += mix(slate_rim, accent, 0.38) * wet_rim * 0.16;
        lay(o, core, core_cov * 0.98 * vis);
    }

    // Crisp moonlit-silver progress arc gliding seamlessly around the inner basin stone
    float prog_cov = progress_arc(p, 0.396 * op_scale, 0.014 * op_scale);
    if (prog_cov > 0.001) {
        vec3 prog_col = mix(accent, vec3(0.92, 0.97, 1.0), 0.50);
        lay(o, prog_col, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.36 * open_c * fade_out;
    }

    return o;
}
