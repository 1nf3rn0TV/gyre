const float OPEN_TURN = 0.5236;

float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, x + (1.0 - step(0.00001, abs(x) + abs(y))) * 0.00001);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

float sd_round_box(vec2 p, vec2 b, float r) {
    vec2 d = abs(p) - b;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

float sd_capsule(vec2 p, vec2 a, vec2 b, float rad) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * h) - rad;
}

vec3 abalone_palette(float t) {
    vec3 a = vec3(0.14, 0.42, 0.46);
    vec3 b = vec3(0.24, 0.34, 0.30);
    vec3 c = vec3(1.0, 1.0, 1.0);
    vec3 d = vec3(0.05, 0.34, 0.62);
    return clamp(a + b * cos(TAU * (c * t + d)), 0.0, 1.0);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.086, 0.055, 0.039);
    float vig = 1.0 - smoothstep(0.25, 1.95, r);
    // Warm dark rosewood luthiery bench grain
    float g = noise(vec2(p.x * 18.0 + sin(p.y * 3.0) * 0.6, p.y * 3.2));
    float pore = noise(vec2(p.x * 46.0, p.y * 7.5));
    vec3 col = base * (0.76 + 0.34 * vig);
    col += vec3(0.022, 0.013, 0.008) * (g - 0.5) + vec3(0.010, 0.006, 0.004) * (pore - 0.5);
    float lamp = exp(-sq(length(p - vec2(-0.35, 0.45))) * 0.9);
    col += vec3(0.055, 0.034, 0.016) * lamp;
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68) {
        return o;
    }

    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return o;
    }

    float open_glow = clamp(open, 0.0, 1.0);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, raw_r);
    float op_scale = mix(0.32, 1.0, open_glow) + max(open - 1.0, 0.0) * 0.07;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    float turn = (1.0 - open) * OPEN_TURN;
    float a = safe_atan(q.x, q.y) - turn;
    vec2 ang_uv = vec2(cos(a), sin(a));
    float aa = max(1.5 / max(radius, 1.0), 0.003);
    float cnt = max(count, 2.0);
    float spd = max(speed, 0.0);
    float t_anim = time * spd;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float u_slice = abs(s.angle) / max(0.5 * s.width, 0.0001);
    float edge_taper = smoothstep(0.0, 1.0, clamp(1.0 - u_slice, 0.0, 1.0));

    // Aggregate picked activity across any count 2..12 for acoustic soundhole pulse
    float pick_energy = 0.0;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        pick_energy = max(pick_energy, clamp(heat(float(i)), 0.0, 1.0));
    }

    vec2 raw_l = mix(vec2(-0.55, 0.83), mouse * 0.65 + vec2(-0.25, 0.72), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    // Subtle guitar-bout outer scallop with tapered hover breathing
    float bout_curve = 0.022 * cos(2.0 * a) - 0.012 * cos(4.0 * a);
    float r_outer = 1.045 + bout_curve + h_pop * edge_taper * 0.032;

    // 1. Soft luthiery drop shadow under soundboard, bridge, and fretboard heel
    float d_body = r - r_outer;
    float d_neck_sh = sd_round_box(q - vec2(0.0, 1.09), vec2(0.285, 0.145), 0.028);
    float d_bridge_sh = sd_round_box(q - vec2(0.0, -1.075), vec2(0.415, 0.088), 0.042);
    float d_sh_all = min(min(d_body, d_neck_sh), d_bridge_sh);
    float sh = (1.0 - smoothstep(-0.02, 0.30, d_sh_all)) * 0.50 * fade_out * vis;
    lay(o, vec3(0.018, 0.010, 0.006), sh);

    // 2. Sculpted tortoiseshell pickguard crescent hugging lower-right rim (outside label zone)
    if (pickguard_on) {
        vec2 pg_p = rot2(q - vec2(0.56, -0.44), 0.58);
        float d_pg_outer = length(pg_p * vec2(0.86, 1.18)) - 0.61;
        float d_pg_cut = 0.895 - r;
        float d_pg_top = q.y - 0.36;
        float d_pg = max(max(d_pg_outer, d_pg_cut), d_pg_top);
        float pg_cov = cover(d_pg);
        if (pg_cov > 0.001) {
            float mottle = fbm(q * 6.5 + vec2(1.4, -0.9));
            float mottle2 = noise(q * 16.0);
            vec3 tort_dark = vec3(0.11, 0.04, 0.02);
            vec3 tort_amber = vec3(0.68, 0.25, 0.05);
            vec3 tort_gold = vec3(0.92, 0.55, 0.14);
            vec3 pg_col = mix(tort_dark, tort_amber, smoothstep(0.32, 0.68, mottle));
            pg_col = mix(pg_col, tort_gold, smoothstep(0.66, 0.86, mottle * 0.7 + mottle2 * 0.3) * 0.72);
            float pg_spec = pow(max(dot(dir, ldir), 0.0), 6.0);
            float pg_bevel = 1.0 - smoothstep(0.0, 0.016, abs(d_pg + 0.006));
            pg_col += vec3(0.95, 0.78, 0.52) * (pg_spec * 0.24 + pg_bevel * 0.28);
            lay(o, pg_col, pg_cov * vis);
        }
    }

    // 3. Rosewood binding bevel & cream-ebony purfling outer collar
    float body_cov = cover(d_body);
    if (body_cov > 0.001) {
        // Bookmatched Sitka spruce soundboard grain (symmetric across center seam q.x = 0)
        float bx = abs(q.x);
        float warp = fbm(vec2(bx * 3.5, q.y * 1.4)) * 0.06;
        float winter_grain = sin((bx + warp) * 145.0) * 0.5 + 0.5;
        float fine_grain = noise(vec2(bx * 95.0, q.y * 5.0));
        // Subtle horizontal medullary silk rays characteristic of quartersawn Sitka spruce
        float silk = noise(vec2(bx * 8.0, q.y * 62.0));
        float bookmatch_shift = smoothstep(-0.008, 0.008, q.x) * 0.045 - 0.022;

        // Warm honey Sitka spruce (kept cleanly bright at label_radius for >9:1 dark text contrast)
        vec3 spruce = spruce_col * (0.94 + 0.12 * winter_grain + 0.05 * (fine_grain - 0.5) + bookmatch_shift);
        spruce += vec3(0.08, 0.065, 0.035) * silk * (0.45 + 0.55 * max(dot(dir, ldir), 0.0));
        // Gentle warm vintage tobacco burst near outer purfling only (stays outside label_radius = 0.72)
        float outer_burst = smoothstep(0.84, 1.01, r);
        spruce = mix(spruce, rosewood_col * 1.25 + vec3(0.14, 0.06, 0.02), outer_burst * 0.58);
        // Glossy French-polish satin sheen
        float satin = pow(max(dot(dir, ldir) * 0.5 + 0.5, 0.0), 3.0);
        spruce *= 0.90 + 0.14 * satin;

        // Picked slice: deep lacquered dark rosewood & peacock abalone inlay (high contrast for light text_picked)
        float irid = clamp(abalone_irid, 0.0, 1.6);
        float nacre_n = noise(ang_uv * 9.0 + vec2(r * 11.0, dot(dir, ldir) * 2.2));
        vec3 nacre_c = abalone_palette(r * 1.8 + nacre_n * 0.65 + dot(dir, ldir) * 0.35 + t_anim * 0.05);
        vec3 picked_col = mix(rosewood_col * 0.58, vec3(0.05, 0.14, 0.13), 0.55);
        picked_col += mix(accent, nacre_c, 0.62) * (0.14 + 0.12 * nacre_n) * clamp(irid, 0.2, 1.4);
        picked_col *= 0.92 + 0.12 * winter_grain;
        // Uniform rich deep backing behind picked text around label_radius = 0.72
        float pick_band = 1.0 - smoothstep(0.05, 0.20, abs(r - 0.72));
        picked_col = mix(picked_col, mix(rosewood_col * 0.45, vec3(0.04, 0.13, 0.12), 0.55), pick_band * 0.55);
        // Gleaming abalone inlay trim along outer and inner rim of picked slice
        float pick_edge_trim = (1.0 - smoothstep(0.0, 0.022, abs(r - 0.935))) + (1.0 - smoothstep(0.0, 0.018, abs(r - 0.535)));
        picked_col = mix(picked_col, mix(accent, nacre_c, 0.45) * 1.25, clamp(pick_edge_trim, 0.0, 1.0) * 0.80);

        vec3 top_col = mix(spruce, picked_col, h);

        // Slice dividers: precision ebony-maple-ebony marquetry purfling seams
        float edge_d = (0.5 * s.width - abs(s.angle)) * safe_r;
        float div_outer = 1.0 - smoothstep(0.005, 0.013, edge_d);
        float div_inner = 1.0 - smoothstep(0.001, 0.0045, edge_d);
        float div_mask = smoothstep(0.515, 0.535, r) * (1.0 - smoothstep(0.955, 0.975, r));
        vec3 purf_dark = rosewood_col * 0.72;
        vec3 purf_cream = mix(vec3(0.95, 0.89, 0.74), accent * 1.15, h * 0.75);
        top_col = mix(top_col, purf_dark, div_outer * div_mask * 0.88);
        top_col = mix(top_col, purf_cream, div_inner * div_mask * 0.78);

        // Outer guitar body binding (r = 0.960 .. r_outer): rosewood + cream/ebony herringbone purfling
        float d_bind_in = r - (r_outer - 0.082);
        if (d_bind_in > -0.01) {
            float bind_m = smoothstep(-0.006, 0.006, d_bind_in);
            float herring_phase = sin(a * 48.0 + (r - 0.98) * 110.0) * sin(a * 48.0 - (r - 0.98) * 110.0);
            float herring_band = smoothstep(0.005, 0.014, d_bind_in) * (1.0 - smoothstep(0.032, 0.042, d_bind_in));
            vec3 bind_c = mix(rosewood_col * 0.95, vec3(0.92, 0.85, 0.70), smoothstep(0.042, 0.052, d_bind_in) * (1.0 - smoothstep(0.064, 0.074, d_bind_in)));
            bind_c = mix(bind_c, vec3(0.90, 0.82, 0.64), smoothstep(-0.1, 0.2, herring_phase) * herring_band * 0.78);
            // Outer rosewood bevel shading
            float rim_hl = 1.0 - smoothstep(0.0, 0.014, abs(d_body + 0.008));
            bind_c *= 0.80 + 0.28 * (0.5 + 0.5 * dot(dir, ldir));
            bind_c += vec3(0.55, 0.36, 0.20) * rim_hl * 0.38;
            top_col = mix(top_col, bind_c, bind_m);
        }

        // 4. Abalone & Herringbone Soundhole Rosette (r = 0.405 .. 0.528)
        float ros_m = smoothstep(0.398, 0.408, r) * (1.0 - smoothstep(0.520, 0.530, r));
        if (ros_m > 0.001) {
            float ur = clamp((r - 0.405) / 0.120, 0.0, 1.0);
            // Concentric ebony & cream maple rings flanking central abalone mosaic
            float black_rings = (1.0 - smoothstep(0.0, 0.07, abs(ur - 0.06)))
                + (1.0 - smoothstep(0.0, 0.07, abs(ur - 0.24)))
                + (1.0 - smoothstep(0.0, 0.07, abs(ur - 0.76)))
                + (1.0 - smoothstep(0.0, 0.07, abs(ur - 0.94)));
            float cream_rings = (1.0 - smoothstep(0.0, 0.06, abs(ur - 0.15)))
                + (1.0 - smoothstep(0.0, 0.06, abs(ur - 0.85)));

            // Central abalone tile inlay (ur = 0.28 .. 0.72) with seamless periodic mosaic
            float ab_band = smoothstep(0.26, 0.31, ur) * (1.0 - smoothstep(0.69, 0.74, ur));
            float tile_phase = mod(a, TAU) * (32.0 / TAU);
            float tile_ang = (floor(tile_phase) + 0.5) * (TAU / 32.0);
            float tile_seam = 1.0 - smoothstep(0.0, 0.09, abs(fract(tile_phase) - 0.5) * 2.0 - 0.88);
            float ab_noise = noise(ang_uv * 11.0 + vec2(r * 24.0, 0.0) + vec2(cos(tile_ang), sin(tile_ang)) * 3.7);
            vec3 ab_col = abalone_palette(ab_noise * 0.85 + dot(dir, ldir) * 0.42 + ur * 0.55 + t_anim * 0.04);
            ab_col = mix(accent * 0.85, ab_col, clamp(irid * 0.78, 0.0, 1.0));
            ab_col *= 0.84 + 0.34 * pow(max(dot(dir, ldir) * 0.5 + 0.5, 0.0), 2.0);
            ab_col *= 1.0 - (1.0 - tile_seam) * 0.28;

            // Fine herringbone chevrons on outer ring
            float chev = sin(a * 64.0 + (ur - 0.85) * 38.0);
            vec3 ros_c = mix(rosewood_col * 0.65, vec3(0.93, 0.86, 0.70), clamp(cream_rings, 0.0, 1.0) * (0.78 + 0.22 * chev));
            ros_c = mix(ros_c, ab_col, ab_band);
            ros_c = mix(ros_c, vec3(0.07, 0.04, 0.03), clamp(black_rings, 0.0, 1.0) * 0.92);
            top_col = mix(top_col, ros_c, ros_m);
        }

        lay(o, top_col, body_cov * vis);
    }

    // 5. Ebony Fretboard Heel Tongue at Top Rim (y = 0.95 .. 1.22)
    float d_neck = sd_round_box(q - vec2(0.0, 1.09), vec2(0.275, 0.135), 0.024);
    float neck_cov = cover(d_neck);
    if (neck_cov > 0.001) {
        float eb_g = noise(vec2(q.x * 50.0, q.y * 8.0));
        vec3 eb = vec3(0.085, 0.068, 0.060) * (0.88 + 0.22 * eb_g);
        // Cream fretboard side binding
        float side_b = 1.0 - smoothstep(0.008, 0.022, abs(abs(q.x) - 0.264));
        eb = mix(eb, vec3(0.90, 0.84, 0.70), side_b * 0.85);
        // Two gleaming nickel-silver frets
        float fret1 = 1.0 - smoothstep(0.003, 0.009, abs(q.y - 1.025));
        float fret2 = 1.0 - smoothstep(0.003, 0.009, abs(q.y - 1.145));
        float fret_m = clamp(fret1 + fret2, 0.0, 1.0) * (1.0 - smoothstep(0.235, 0.255, abs(q.x)));
        vec3 fret_c = vec3(0.84, 0.86, 0.90) * (0.80 + 0.30 * dot(dir, ldir));
        eb = mix(eb, fret_c, fret_m * 0.92);
        // Mother-of-pearl 15th-fret diamond inlay
        float pearl_d = abs(q.x) + abs(q.y - 1.085) - 0.026;
        float pearl_m = cover(pearl_d);
        eb = mix(eb, mix(vec3(0.94, 0.95, 0.92), accent, 0.30), pearl_m * 0.90);
        lay(o, eb, neck_cov * vis);
    }

    // 6. Carved Ebony Bridge, Bone Saddle & 6 Abalone-Inlaid Bridge Pins at Bottom Rim
    vec2 bp = q - vec2(0.0, -1.072);
    float bridge_wing = 0.055 + 0.030 * exp(-sq(bp.x) * 14.0);
    float d_bridge = sd_round_box(bp, vec2(0.39, bridge_wing), 0.030);
    float br_cov = cover(d_bridge);
    if (br_cov > 0.001) {
        vec3 bcol = vec3(0.08, 0.055, 0.045) * (0.82 + 0.28 * (0.5 + 0.5 * dot(dir, ldir)));
        float b_bevel = 1.0 - smoothstep(0.0, 0.015, abs(d_bridge + 0.007));
        bcol += vec3(0.36, 0.24, 0.16) * b_bevel * 0.38;
        // Compensated cream-ivory bone saddle tilted slightly for acoustic intonation
        vec2 sad_p = rot2(bp - vec2(0.0, 0.026), -0.045);
        float sad_m = cover(sd_round_box(sad_p, vec2(0.295, 0.011), 0.005));
        bcol = mix(bcol, vec3(0.95, 0.90, 0.78), sad_m * 0.96);
        // 6 ebony bridge pins with pearl-abalone dots
        for (int i = 0; i < 6; i++) {
            float px_pin = -0.225 + float(i) * 0.090;
            float d_pin = length(bp - vec2(px_pin, -0.022));
            float pin_ring = cover(d_pin - 0.021);
            float pin_dot = cover(d_pin - 0.010);
            bcol = mix(bcol, vec3(0.18, 0.13, 0.10), pin_ring * 0.90);
            bcol = mix(bcol, mix(vec3(0.96, 0.94, 0.88), accent, 0.38), pin_dot * 0.95);
        }
        lay(o, bcol, br_cov * vis);
    }

    // 7. Deep Acoustic Soundhole Chamber (0.0 .. 0.405) - crisp dark backing for text_center
    float hole_cov = cover(r - 0.406);
    if (hole_cov > 0.001) {
        // Dark resonant Spanish-cedar back seen deep inside soundhole
        float inner_grain = noise(vec2(q.x * 32.0, q.y * 5.0));
        vec3 chamber = vec3(0.052, 0.030, 0.020) * (0.88 + 0.20 * inner_grain);
        // Subtle bevel shadow under spruce soundhole rim
        float rim_sh = smoothstep(0.28, 0.406, r);
        chamber *= 1.0 - rim_sh * 0.42;
        // Warm acoustic glow ring around rim when strings or slices resonate
        float res_ring = (1.0 - smoothstep(0.0, 0.032, abs(r - 0.392))) * (0.25 + 0.75 * pick_energy);
        chamber += mix(spruce_col, accent, 0.45) * res_ring * 0.20;
        lay(o, chamber, hole_cov * vis);
    }

    // Soundhole carved wood-lip bevel & inlaid progress arc
    float lip_cov = cover(max(0.396 - r, r - 0.414));
    if (lip_cov > 0.001) {
        vec3 lip_c = mix(spruce_col * 0.72, vec3(0.94, 0.86, 0.70), 0.40 + 0.35 * dot(dir, ldir));
        lay(o, lip_c, lip_cov * vis);
    }

    float prog_cov = progress_arc(p, 0.412 * op_scale, 0.016 * op_scale);
    if (prog_cov > 0.001) {
        vec3 pcol = mix(accent, vec3(1.0, 0.93, 0.72), 0.52);
        lay(o, pcol, prog_cov * vis);
        o.rgb += pcol * prog_cov * 0.34 * open_glow * fade_out;
    }

    // 8. Six Taut Phosphor-Bronze Guitar Strings vibrating when mouse sweeps across
    if (strings_on) {
        float vib_scale = clamp(string_vib, 0.0, 1.8);
        // Acoustic soundhole air ripple when strings vibrate
        float total_pluck = 0.0;
        for (int i = 0; i < 6; i++) {
            float fi = float(i);
            float sx = -0.225 + fi * 0.090;
            // Distance of mouse to string (pluck excitation when mouse sweeps near string)
            float m_near = exp(-sq((mouse.x / max(op_scale, 0.001) - sx) * 9.5)) * mouse_on;
            float m_y_in = 1.0 - smoothstep(0.85, 1.35, abs(mouse.y));
            float pluck_amp = (m_near * m_y_in * 0.022 + pick_energy * 0.0055) * vib_scale;
            total_pluck = max(total_pluck, pluck_amp);

            // Standing-wave transverse vibration pinned at nut (y=+1.22) and saddle (y=-1.045)
            float y_norm = clamp((q.y + 1.045) / 2.265, 0.0, 1.0);
            float mode1 = sin(y_norm * 3.14159265);
            float freq = 26.0 + fi * 9.5;
            float disp = pluck_amp * mode1 * sin(t_anim * freq + fi * 1.9);

            // Gauge tapers from thick wound bass string (i=0) to thin plain steel treble string (i=5)
            float gauge = mix(0.0085, 0.0038, fi / 5.0);
            float dx = abs(q.x - (sx + disp));
            float y_span = smoothstep(-1.055, -1.038, q.y) * (1.0 - smoothstep(1.205, 1.225, q.y));

            if (y_span > 0.001 && dx < 0.045) {
                // Keep strings refined and semi-transparent across center text & label band
                float center_atten = mix(0.32, 1.0, smoothstep(0.28, 0.44, r));
                float label_atten = mix(0.46, 1.0, smoothstep(0.10, 0.24, abs(r - 0.72)));
                float str_alpha = center_atten * label_atten * y_span;

                // Subtle cast string shadow on soundboard
                float sh_dx = abs(q.x - (sx + disp + 0.012));
                float sh_m = (1.0 - smoothstep(gauge, gauge + 0.010, sh_dx)) * 0.24 * str_alpha * smoothstep(0.40, 0.43, r);
                lay(o, vec3(0.03, 0.015, 0.008), sh_m * vis);

                // Motion-blur vibration shimmer envelope when plucked
                float env_w = gauge + pluck_amp * mode1 * 1.15;
                float blur_m = (1.0 - smoothstep(gauge, max(env_w, gauge + 0.003), abs(q.x - sx))) * smoothstep(0.001, 0.012, pluck_amp) * 0.36 * str_alpha;

                // Wound phosphor-bronze texture on lower 4 strings, bright silver steel on upper 2
                float winding = (i < 4) ? (0.86 + 0.14 * sin(q.y * (340.0 + fi * 45.0))) : 1.0;
                vec3 bronze_c = mix(vec3(0.84, 0.62, 0.34), vec3(0.88, 0.90, 0.94), smoothstep(3.0, 4.5, fi));
                float cyl_hl = clamp(1.0 - dx / max(gauge, 0.001), 0.0, 1.0);
                vec3 str_c = bronze_c * (0.58 + 0.56 * cyl_hl) * winding;
                str_c += vec3(0.98, 0.92, 0.76) * pow(max(cyl_hl, 0.0), 3.0) * 0.38;

                float core_m = (1.0 - smoothstep(gauge * 0.65, gauge + aa * 0.85, dx)) * str_alpha;
                lay(o, bronze_c * 1.12, blur_m * vis);
                lay(o, str_c, core_m * 0.92 * vis);

                // Tiny shimmering acoustic glint along plucked string
                o.rgb += bronze_c * blur_m * 0.30 * open_glow * fade_out;
            }
        }

        // Faint golden acoustic wave rings radiating from soundhole when a string is plucked
        if (total_pluck > 0.004) {
            float wave = sin(r * 28.0 - t_anim * 11.0) * 0.5 + 0.5;
            float w_ring = pow(max(wave, 0.0), 5.0) * smoothstep(0.42, 0.55, r) * (1.0 - smoothstep(1.05, 1.48, r));
            o.rgb += mix(spruce_col, accent, 0.45) * w_ring * clamp(total_pluck * 22.0, 0.0, 0.45) * 0.24 * open_glow * fade_out;
        }
    }

    return o;
}
