float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

// Smooth developing-tray liquid ripple height field (continuous world coords, zero seam)
float tray_wave(vec2 q, float t, vec2 mpos, float m_on) {
    float r = length(q);
    // Gentle tray-rocking slosh wave + capillary reflections off circular basin walls
    float slosh = sin(q.x * 5.2 + t * 1.45) * 0.42 + cos(q.y * 4.8 - t * 1.15) * 0.36;
    float radial = sin(r * 22.0 - t * 3.1) * 0.34 + cos(r * 34.0 + t * 2.2) * 0.16;
    // Interactive concentric drop ripple radiating from mouse cursor
    float dm = length(q - mpos);
    float m_ring = sin(dm * 28.0 - t * 5.2) * exp(-dm * 2.4) * m_on * 0.85;
    return (slosh + radial + m_ring) * 0.55;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.067, 0.016, 0.020);
    float vig = 1.0 - smoothstep(0.18, 1.85, r);
    vec3 col = base * (0.68 + 0.42 * vig);
    float tex = fbm(p * 3.6);
    col += vec3(0.022, 0.005, 0.006) * (tex - 0.5);
    // Overhead ruby darkroom safelight wash
    float lamp = exp(-length(p - vec2(0.0, 0.45)) * 1.35);
    col += vec3(0.12, 0.018, 0.015) * lamp;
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

    float op_scale = mix(0.36, 1.0, open_c) + max(open - 1.0, 0.0) * 0.06;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.45, twist = 0.0
    float turn = (1.0 - open) * 0.45;
    Slice s = slice_at(p, turn);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float taper = 1.0 - u * u;

    float a = safe_atan(q.x, q.y) - turn;
    float t = time * speed;
    float aa = max(1.4 / max(radius, 1.0), 0.003);

    vec2 raw_l = mix(vec2(-0.35, 0.93), mouse * 0.78 + vec2(-0.15, 0.65), mouse_on * 0.62);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);
    float fade_out = 1.0 - smoothstep(1.34, 1.64, raw_r);

    // 1. Sculpted cushion-square darkroom developing tray & pouring spout silhouette
    // Smooth 4-corner tray cushion ears + asymmetric chemical pouring spout at 45 deg
    float corner_swell = 0.048 * pow(max(0.5 - 0.5 * cos(a * 4.0), 0.0), 1.6);
    float spout_a = safe_atan(sin(a - 0.78539816), cos(a - 0.78539816));
    float spout_swell = 0.072 * exp(-sq(spout_a * 4.2));
    // Tactile fluted bakelite timer grip ribs around perimeter
    float grip_ribs = 0.008 * smoothstep(-0.2, 0.8, cos(a * 48.0));
    float tray_outer_r = 1.042 + corner_swell + spout_swell + grip_ribs + 0.020 * h_pop * taper;
    float d_tray_outer = r - tray_outer_r;

    // Deep darkroom shadow + warm crimson safelight rim halo under tray
    float sh_alpha = (1.0 - smoothstep(-0.04, 0.34, d_tray_outer)) * 0.52 * fade_out * vis;
    lay(o, vec3(0.03, 0.005, 0.006), sh_alpha);

    float safe_halo = exp(-max(d_tray_outer, 0.0) * 5.2) * (1.0 - smoothstep(1.28, 1.63, raw_r));
    o.rgb += mix(accent, amber_glow, 0.18) * safe_halo * 0.28 * clamp(safe_glow, 0.0, 1.6) * open_c * fade_out;

    // 2. Molded bakelite enlarger timer bezel & developing tray rim (r = 0.935 .. tray_outer_r)
    float d_bezel = max(0.935 - r, d_tray_outer);
    float bezel_cov = cover(d_bezel);
    if (bezel_cov > 0.001) {
        float u_rim = clamp((r - 0.935) / max(tray_outer_r - 0.935, 0.02), 0.0, 1.0);
        float dome = sin(u_rim * 3.14159265);
        vec3 bakelite = enamel * (0.68 + 0.58 * dome) * (0.76 + 0.30 * dot(dir, ldir));

        // Glossy wet-bakelite crimson reflection along the pouring spout channel
        float spout_groove = exp(-sq(spout_a * 7.5)) * smoothstep(0.95, 1.08, r);
        bakelite += mix(accent, vec3(1.0, 0.72, 0.64), 0.35) * spout_groove * 0.34;

        // 60 incandescent enlarger-timer ticks engraved into the bakelite ring
        float major_t = smoothstep(0.90, 0.985, cos(a * 12.0));
        float minor_t = smoothstep(0.86, 0.975, cos(a * 60.0));
        float tick_band = smoothstep(0.954, 0.962, r) * (1.0 - smoothstep(1.012, 1.022, r));
        float minor_band = smoothstep(0.966, 0.974, r) * (1.0 - smoothstep(1.002, 1.010, r));
        float ticks = clamp(major_t * tick_band + minor_t * minor_band * 0.65, 0.0, 1.0);

        // Gently ticking darkroom exposure second-hand incandescent pip
        float sec_a = mod(floor(t * 2.0) * (TAU / 60.0), TAU);
        float pip_d = abs(safe_atan(sin(a - sec_a), cos(a - sec_a)));
        float pip = (1.0 - smoothstep(0.015, 0.045, pip_d)) * tick_band;

        vec3 tick_base = phosphor ? mix(accent, amber_glow, 0.55) : vec3(0.55, 0.25, 0.22);
        bakelite = mix(bakelite, tick_base * (1.05 + 0.35 * h * taper), ticks * 0.90);
        bakelite = mix(bakelite, vec3(1.0, 0.88, 0.68), pip * 0.95);

        // Wet crimson meniscus gleam along inner porcelain basin lip
        float inner_lip = 1.0 - smoothstep(0.0, 0.010, abs(r - 0.942));
        bakelite += mix(accent, vec3(1.0, 0.75, 0.68), 0.4) * inner_lip * (0.40 + 0.35 * h * taper);

        // Outer molded rim specular catchlight
        float outer_lip = 1.0 - smoothstep(0.0, 0.010, abs(d_tray_outer + 0.008));
        bakelite += mix(accent, vec3(1.0, 0.68, 0.58), 0.25) * outer_lip * 0.32;

        lay(o, bakelite, bezel_cov * vis);
        if (phosphor) {
            o.rgb += amber_glow * (ticks * 0.16 + pip * 0.45) * bezel_cov * open_c * fade_out;
        }
    }

    // 3. Silver-Halide Developing Bath Bending backdrop() with Continuous Ripples (r = 0.415 .. 0.942)
    float d_bath = max(0.415 - r, r - 0.942);
    float bath_cov = cover(d_bath);
    if (bath_cov > 0.001) {
        float amp = clamp(ripple_amp, 0.0, 1.8);
        vec2 mpos = clamp(mouse, vec2(-1.1), vec2(1.1));
        float eps = 0.014;
        float w0 = tray_wave(q, t, mpos, mouse_on);
        float wx = tray_wave(q + vec2(eps, 0.0), t, mpos, mouse_on);
        float wy = tray_wave(q + vec2(0.0, eps), t, mpos, mouse_on);
        vec2 grad = vec2(wx - w0, wy - w0) / eps;

        // Bend desktop backdrop() optically through the rippling developer fluid
        vec2 refr_off = grad * 0.045 * amp;
        vec3 bg_refr = backdrop(p + refr_off, 0.12);

        // Ruby-safelight filtered liquid transmission (dark & saturated even over pure #ffffff desktop!)
        vec3 ruby_filter = vec3(0.36, 0.038, 0.042);
        vec3 deep_bath = tray_tint * (0.72 + 0.32 * smoothstep(0.42, 0.94, r));
        vec3 bath_col = mix(deep_bath, bg_refr * ruby_filter + deep_bath * 0.55, 0.36);

        // Subtle developing silver-halide emulsion swirls beneath the liquid surface
        float halide = fbm(q * 4.8 + grad * 0.35 + vec2(t * 0.08, -t * 0.06));
        bath_col += vec3(0.08, 0.018, 0.020) * (halide - 0.45) * (0.6 + 0.4 * amp);

        // Crisp liquid surface specular & silver-halide caustic glints along ripple crests
        vec3 wave_n = normalize(vec3(-grad.x * 0.32 * amp, -grad.y * 0.32 * amp, 1.0));
        vec3 light_3d = normalize(vec3(ldir.x * 0.65, ldir.y * 0.65, 0.78));
        float spec = pow(max(dot(wave_n, light_3d), 0.0), 18.0);
        float caustic = smoothstep(0.32, 0.78, w0) * (0.35 + 0.65 * clamp(length(grad) * 0.35, 0.0, 1.0));
        vec3 silver_glint = mix(accent, vec3(1.0, 0.78, 0.70), 0.55);
        bath_col += silver_glint * (spec * 0.24 + caustic * 0.08) * amp;

        // Basin wall ambient occlusion
        float wall_ao = smoothstep(0.415, 0.465, r) * (1.0 - smoothstep(0.885, 0.940, r));
        bath_col *= mix(0.66, 1.0, wall_ao);

        // Picked slice: bright enlarger-lamp exposure frame shining onto developing print (>10:1 contrast for #210404 text_picked)
        vec3 exp_base = mix(vec3(1.0, 0.84, 0.72), amber_glow, 0.32);
        // Subtle submerged photographic paper grain & gentle ripple shimmer on exposed sector
        vec3 exp_lit = exp_base * (0.94 + 0.08 * halide) + vec3(1.0, 0.92, 0.84) * spec * 0.18 * amp;
        // Crisp print-easel border outline framing the hovered sector
        float edge_ang_e = 0.5 * s.width - abs(s.angle);
        float edge_dist_e = edge_ang_e * safe_r;
        float easel_line = (1.0 - smoothstep(0.008, 0.022, edge_dist_e)) * h;
        exp_lit = mix(exp_lit, vec3(1.0, 0.95, 0.85), easel_line * 0.45);

        vec3 final_bath = mix(bath_col, exp_lit, h);
        lay(o, final_bath, bath_cov * vis);
    }

    // 4. Molded darkroom tray agitation ribs dividing slices (r = 0.422 .. 0.935)
    float edge_ang = 0.5 * s.width - abs(s.angle);
    float div_dist = edge_ang * safe_r;
    float rib_span = smoothstep(0.412, 0.432, r) * (1.0 - smoothstep(0.922, 0.945, r));
    if (rib_span > 0.001) {
        float rib_sh = (1.0 - smoothstep(0.008, 0.026, div_dist)) * rib_span;
        lay(o, vec3(0.02, 0.003, 0.004), rib_sh * 0.55 * vis);

        float rib_w = 0.011;
        float rib_cov = cover(div_dist - rib_w) * rib_span;
        if (rib_cov > 0.001) {
            float ridge = 1.0 - clamp(div_dist / rib_w, 0.0, 1.0);
            vec3 rib_col = mix(enamel * 1.35, mix(accent, amber_glow, 0.35), pow(max(ridge, 0.0), 2.5) * 0.55);
            lay(o, rib_col, rib_cov * vis);
        }
    }

    // 5. Center Enlarger Timer Collar & Opaque Ruby-Bakelite Turret Core (r = 0.0 .. 0.428)
    float d_collar = max(0.386 - r, r - 0.428);
    float collar_cov = cover(d_collar);
    if (collar_cov > 0.001) {
        float u_c = clamp((r - 0.386) / 0.042, 0.0, 1.0);
        vec3 ccol = enamel * (0.85 + 0.65 * sin(u_c * 3.14159265)) * (0.78 + 0.28 * dot(dir, ldir));
        float c_hi = 1.0 - smoothstep(0.0, 0.008, abs(r - 0.408));
        ccol += mix(accent, amber_glow, 0.4) * c_hi * 0.35;
        lay(o, ccol, collar_cov * vis);
    }

    // Glowing incandescent exposure-timer progress arc
    float prog_cov = progress_arc(p, 0.408 * op_scale, 0.018 * op_scale);
    if (prog_cov > 0.001) {
        vec3 prog_col = mix(amber_glow, vec3(1.0, 0.92, 0.76), 0.45);
        lay(o, prog_col, prog_cov * vis);
        o.rgb += mix(accent, amber_glow, 0.5) * prog_cov * 0.45 * open_c * fade_out;
    }

    // Opaque deep darkroom center timer dial (0.0 .. 0.390, zero s.id, >13:1 contrast for #ffe5dc text_center)
    float core_cov = cover(r - 0.390);
    if (core_cov > 0.001) {
        float rings = 0.94 + 0.06 * sin(r * 120.0);
        vec3 core = vec3(0.046, 0.012, 0.015) * rings;
        // Subtle ruby safelight dome reflection kissing the top perimeter of the center dial
        float dome_hi = exp(-length(q - ldir * 0.24) * 5.2) * smoothstep(0.18, 0.38, r);
        core += accent * dome_hi * 0.14;
        // Faint concentric enlarger calibration ring near core perimeter
        float cal_r = 1.0 - smoothstep(0.0, 0.005, abs(r - 0.365));
        core += amber_glow * cal_r * 0.18;
        lay(o, core, core_cov * vis);
    }

    // 6. Soft crimson safelight exposure glow around hovered sector
    float exp_glow = 0.0;
    float s_step = TAU / max(count, 2.0);
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float hi = clamp(heat(float(i)), 0.0, 1.0);
        if (hi > 0.01) {
            float sa = float(i) * s_step + turn;
            vec2 sc = vec2(sin(sa), cos(sa)) * 0.78;
            exp_glow += hi * exp(-length(q - sc) * 3.0) * smoothstep(0.88, 1.08, r);
        }
    }
    o.rgb += mix(accent, amber_glow, 0.40) * exp_glow * 0.42 * clamp(safe_glow, 0.0, 1.6) * open_c * fade_out;

    return o;
}
