float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

// Clean cinema bokeh disc with subtle spherical-aberration bright perimeter ring
float bokeh_disc(vec2 p, vec2 c, float rad) {
    float d = length(p - c) / max(rad, 0.001);
    float body = 1.0 - smoothstep(0.76, 1.02, d);
    float rim = smoothstep(0.62, 0.90, d) * (1.0 - smoothstep(0.90, 1.03, d));
    return body * 0.58 + rim * 0.48;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.027, 0.039, 0.078);
    float vig = 1.0 - smoothstep(0.18, 1.85, r);
    vec3 col = base * (0.68 + 0.38 * vig);
    // Subtle horizontal anamorphic theatre haze
    float h_band = exp(-sq(p.y * 2.2)) * vig;
    col += vec3(0.025, 0.068, 0.105) * h_band * 0.30;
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

    // Exact match to [wheel]: open_turn = 0.45, twist = 0.0
    float turn = (1.0 - open) * 0.45;
    Slice s = slice_at(p, turn);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float taper = 1.0 - u * u;
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);

    float t = time * speed;
    float fade_out = 1.0 - smoothstep(1.30, 1.64, raw_r);
    float div_dist = (half_w - abs(s.angle)) * safe_r;

    vec2 ldir = normalize(mix(vec2(-0.55, 0.83), mouse * 0.55 + vec2(-0.28, 0.65), mouse_on * 0.40));
    vec2 parallax = mouse * (0.045 * mouse_on);

    // 1. Soft dark cinema lens drop shadow
    float sh_alpha = (1.0 - smoothstep(-0.04, 0.30, raw_r - 1.05)) * 0.44 * fade_out * vis;
    lay(o, vec3(0.012, 0.016, 0.032), sh_alpha);

    // 2. Matte Anodized Cinema Lens Barrel Rim (r = 0.990 .. 1.036, razor-clean on #fff & #000)
    float bezel_cov = cover(max(0.990 - r, r - 1.036));
    if (bezel_cov > 0.001) {
        float u_b = clamp((r - 0.990) / 0.046, 0.0, 1.0);
        float sheen = 0.55 + 0.45 * pow(max(0.5 + 0.5 * dot(dir, ldir), 0.0), 4.0);
        vec3 bcol = mix(vec3(0.045, 0.055, 0.082), vec3(0.16, 0.19, 0.26), sin(u_b * 3.14159265) * sheen);
        // Fine silver optical chamfer line along inner barrel lip
        float lip = exp(-sq((r - 0.996) / 0.0045));
        bcol += vec3(0.68, 0.78, 0.92) * lip * (0.28 + 0.32 * sheen);
        // Subtle cyan rim reflection on picked slice (tapered cleanly to 0 at dividers)
        bcol += accent * lip * h * taper * 0.46;
        lay(o, bcol, bezel_cov * vis);
    }

    // 3. Velvety Midnight-Indigo Optical Lens Field (r = 0.408 .. 0.994)
    float field_cov = cover(max(0.408 - r, r - 0.994));
    if (field_cov > 0.001) {
        // Silky cinema lens optical falloff (deeper velvety vignette toward barrel edge)
        float opt_vig = 1.0 - smoothstep(0.46, 1.02, r) * 0.38;
        vec3 col = indigo_field * (0.82 + 0.46 * opt_vig);

        // Subtle anti-reflective sapphire-violet multi-coating curve
        float coat = pow(max(0.5 + 0.5 * dot(dir, ldir), 0.0), 3.0) * smoothstep(0.52, 0.98, r);
        col += vec3(0.032, 0.064, 0.145) * coat * 0.48;

        // Clean Soft Circular Bokeh Orbs (100% continuous, zero s.id, subtle parallax with mouse)
        float bk = clamp(bokeh_amount, 0.0, 1.8);
        if (bk > 0.01) {
            vec3 bokeh_acc = vec3(0.0);
            for (int i = 0; i < 14; i++) {
                float fi = float(i);
                float ang0 = fi * 2.3999632 + 0.35 + t * (0.04 + 0.025 * hash(vec2(fi, 3.1)));
                float rad_pos = 0.49 + 0.42 * hash(vec2(fi, 7.3));
                float depth = 0.45 + 0.55 * hash(vec2(fi, 11.7));
                vec2 drift = vec2(cos(t * 0.28 + fi * 1.3), sin(t * 0.24 + fi * 1.9)) * 0.028;
                vec2 orb_c = vec2(cos(ang0), sin(ang0)) * rad_pos + drift + parallax * depth;
                float orb_r = mix(0.052, 0.118, hash(vec2(fi, 5.9)));
                float disc = bokeh_disc(q, orb_c, orb_r);
                if (disc > 0.001) {
                    // Alternate cinema cyan, warm tungsten amber, and deep twilight sapphire bokeh
                    float tone = hash(vec2(fi, 19.3));
                    vec3 ocol = mix(accent, vec3(0.42, 0.56, 0.98), 0.42);
                    if (tone > 0.64) {
                        ocol = mix(amber_flare, vec3(1.0, 0.84, 0.58), 0.30);
                    } else if (tone < 0.30) {
                        ocol = mix(accent, vec3(0.68, 0.94, 1.0), 0.35);
                    }
                    // Restrained cinema-grade intensity so unpicked text stays >11:1 effortlessly
                    float lum_scale = mix(0.065, 0.135, depth);
                    bokeh_acc += ocol * disc * lum_scale;
                }
            }
            // Gently restrain bokeh saturation right behind label track for gallery poise
            float lbl_calm = 1.0 - 0.22 * smoothstep(0.60, 0.70, r) * (1.0 - smoothstep(0.70, 0.82, r));
            col += bokeh_acc * bk * lbl_calm;
        }

        // Refined picked slice optical focus lift (keeps deep velvet richness -> >10:1 contrast for #fffaf0 text_picked!)
        if (h > 0.002) {
            float pick_in = smoothstep(0.004, 0.012, div_dist);
            vec3 focus_tint = mix(indigo_field * 1.45, accent * 0.22 + vec3(0.02, 0.06, 0.12), 0.58);
            col = mix(col, focus_tint, h * pick_in * 0.82);
            // Crisp cinema cyan hairline focus arc right inside outer lens barrel (tapered to 0 at dividers)
            float focus_arc = exp(-sq((r - 0.974) / 0.007)) * h * edge_taper;
            col += mix(accent, vec3(0.88, 0.98, 1.0), 0.45) * focus_arc * 0.65;
        }

        // Inner & outer lens aperture contact shadows
        float lens_ao = smoothstep(0.408, 0.442, r) * (1.0 - smoothstep(0.958, 0.994, r));
        col *= mix(0.74, 1.0, lens_ao);

        lay(o, col, field_cov * 0.96 * vis);
    }

    // 4. Whisper-Clean Hairline Optical Dividers (r = 0.410 .. 0.990, symmetric)
    float div_span = smoothstep(0.408, 0.420, r) * (1.0 - smoothstep(0.982, 0.994, r));
    if (div_span > 0.001) {
        float div_line = (1.0 - smoothstep(0.0015, 0.0048, div_dist)) * div_span;
        lay(o, vec3(0.32, 0.46, 0.68), div_line * 0.34 * vis);
    }

    // 5. Inner Aperture Multi-Coating Collar & Anamorphic Progress Arc (r = 0.388 .. 0.412)
    float hub_rim = cover(max(0.388 - r, r - 0.412));
    if (hub_rim > 0.001) {
        float u_h = clamp((r - 0.388) / 0.024, 0.0, 1.0);
        vec3 hr_col = mix(vec3(0.05, 0.07, 0.12), vec3(0.36, 0.56, 0.78), sin(u_h * 3.14159265) * 0.62);
        lay(o, hr_col, hub_rim * vis);
    }

    // Calm deep midnight optical pupil center (r = 0.0 .. 0.390, zero s.id, >16:1 contrast for text_center)
    float core_cov = cover(r - 0.390);
    if (core_cov > 0.001) {
        vec3 core = indigo_field * (0.72 + 0.28 * smoothstep(0.16, 0.39, r));
        float pupil_rim = smoothstep(0.33, 0.39, r);
        core += mix(accent, vec3(0.45, 0.62, 0.92), 0.55) * pupil_rim * 0.11;
        lay(o, core, core_cov * 0.98 * vis);
    }

    float prog_cov = progress_arc(p, 0.400 * op_scale, 0.014 * op_scale);
    if (prog_cov > 0.001) {
        vec3 prog_col = mix(accent, vec3(0.90, 0.98, 1.0), 0.42);
        lay(o, prog_col, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.40 * open_c * fade_out;
    }

    // 6. Subtle Horizontal Anamorphic Cyan & Warm-Amber Lens-Flare Streaks Sliding Cleanly Across Picked Slice
    // Evaluated globally across count 2..12 -> ZERO divider clipping!
    float fs = clamp(flare_streak, 0.0, 2.0);
    if (fs > 0.01) {
        float s_step = TAU / max(count, 2.0);
        vec3 flare_acc = vec3(0.0);
        // Subtle horizontal lens aperture envelope (softly extends outside barrel then fades cleanly)
        float in_glass = 1.0 - smoothstep(0.96, 1.06, r);
        float out_spill = (1.0 - smoothstep(0.98, 1.56, raw_r)) * fade_out;

        for (int i = 0; i < 12; i++) {
            if (float(i) >= count) {
                break;
            }
            float hi = clamp(heat(float(i)), 0.0, 1.0);
            if (hi > 0.005) {
                float sa_w = float(i) * s_step + turn;
                vec2 s_dir = vec2(sin(sa_w), cos(sa_w));
                // Anchor horizontal anamorphic streak cleanly along the picked slice's focal plane
                vec2 focus_pt = s_dir * 0.70;
                // Subtle silky vertical micro-glide tracking mouse height for tactile cinema feel
                float y_shift = (mouse.y * 0.045) * mouse_on + sin(t * 1.4 + float(i)) * 0.008;
                float dy = q.y - (focus_pt.y + y_shift);
                float dx = q.x - focus_pt.x;

                // Primary Anamorphic Cyan Horizontal Streak (crisp thin core + silky wide bloom)
                float c_core = exp(-sq(dy / 0.014)) * exp(-abs(dx) * 1.45);
                float c_soft = exp(-sq(dy / 0.062)) * exp(-abs(dx) * 1.10);
                // Restrain intensity directly behind label center (>9:1 contrast for #fffaf0 text_picked), gleaming cleanly across lens wings
                float text_zone = length(vec2(dx * 0.72, dy * 1.85));
                float text_guard = mix(0.24, 1.0, smoothstep(0.06, 0.24, text_zone));
                float cyan_env = (c_core * 0.56 + c_soft * 0.20) * text_guard * (0.40 * out_spill + 0.60 * in_glass);

                // Secondary Warm-Amber Anamorphic Counter-Streak (cinema warm-cool counterpoint)
                float dy_a = q.y - (focus_pt.y * 0.86 - 0.055 - y_shift * 0.5);
                float dx_a = q.x - (-focus_pt.x * 0.34);
                float a_core = exp(-sq(dy_a / 0.020)) * exp(-abs(dx_a) * 1.80);
                float a_soft = exp(-sq(dy_a / 0.070)) * exp(-abs(dx_a) * 1.35);
                float amber_env = (a_core * 0.30 + a_soft * 0.13) * text_guard * (0.30 * out_spill + 0.70 * in_glass);

                flare_acc += mix(accent, vec3(0.86, 0.98, 1.0), 0.35) * cyan_env * hi;
                flare_acc += mix(amber_flare, vec3(1.0, 0.90, 0.70), 0.28) * amber_env * hi;

                // Restrained Cinema Optical Counter-Axis Ghosts (soft circular anamorphic reflection)
                if (cinema_ghosts) {
                    vec2 ghost_c = -focus_pt * 0.52;
                    // Slightly vertically oval anamorphic squeeze ratio
                    vec2 g_delta = (q - ghost_c) * vec2(1.18, 0.86);
                    float g_disc = bokeh_disc(g_delta, vec2(0.0), 0.13);
                    float g_mask = smoothstep(0.41, 0.48, r) * in_glass;
                    flare_acc += mix(amber_flare, accent, 0.32) * g_disc * g_mask * 0.14 * hi;
                }
            }
        }

        // Keep center pupil text 0.0..0.35 ultra-calm against accidental streak crossing
        float pupil_calm = mix(0.28, 1.0, smoothstep(0.32, 0.44, r));
        o.rgb += flare_acc * fs * pupil_calm * open_c * fade_out;
    }

    return o;
}
