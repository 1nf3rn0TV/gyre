float sq(float x) {
    return x * x;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = mix(vec3(0.032, 0.072, 0.104), vec3(0.018, 0.036, 0.058), smoothstep(0.0, 1.65, r));
    float ring = 0.5 + 0.5 * sin(r * 22.0 - time * 1.1);
    float ring_mask = (1.0 - smoothstep(0.3, 1.9, r)) * 0.06;
    col += mix(accent, cherenkov, 0.5) * sq(sq(ring)) * ring_mask;

    float cross_hair = (1.0 - smoothstep(0.003, 0.010, min(abs(p.x), abs(p.y)))) * (1.0 - smoothstep(0.2, 1.7, r));
    col += accent * cross_hair * 0.06;
    return col;
}

float q_ang(vec2 v) {
    float l = length(v);
    vec2 u = l < 0.0001 ? vec2(0.0, 1.0) : v;
    return atan(u.x, u.y + 0.000001);
}

vec3 spectral_palette(float phase) {
    return 0.5 + 0.5 * cos(phase + vec3(0.0, 2.0944, 4.1888));
}

float cyclotron_track(vec2 q, vec2 center, float rad, float a_start, float a_len, float dir_s, float spiral_k, float phase) {
    vec2 v = q - center;
    float vr = length(v);
    if (vr < 0.02 || vr > rad + 0.09) {
        return 0.0;
    }
    float av = q_ang(v);
    float da = mod((av - a_start) * dir_s + TAU * 4.0, TAU);
    float prog = fract(phase);
    float span = max(a_len * smoothstep(0.0, 0.55, prog), 0.001);
    float fade_life = 1.0 - smoothstep(0.58, 0.98, prog);
    if (da > span) {
        return 0.0;
    }
    float r_curve = max(rad - spiral_k * da, 0.035);
    float d_trail = abs(vr - r_curve);
    float age = clamp(1.0 - da / span, 0.0, 1.0);
    float trail_w = mix(0.0045, 0.016, age * age);
    float vapor = exp(-sq(d_trail / trail_w));
    float beads = 0.58 + 0.42 * sin(da * 46.0 + phase * 18.0);
    float head_dot = exp(-sq(length(vec2(d_trail, (span - da) * r_curve)) / 0.018)) * smoothstep(0.0, 0.08, prog) * (1.0 - smoothstep(0.55, 0.72, prog));
    float tail_fade = smoothstep(0.0, 0.14, da / max(a_len, 0.01));
    return (vapor * beads * (0.45 + 0.55 * (1.0 - age)) * tail_fade + head_dot * 1.35) * fade_life;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float fade_in = smoothstep(0.0, 0.25, open);
    float outer_fade = 1.0 - smoothstep(1.26, 1.64, r);
    float sc = mix(0.42, 1.0, open);
    vec2 q = p / max(sc, 0.001);
    float qr = length(q);
    float ang = q_ang(q);
    float t_q = time * speed;

    Slice s = slice_at(p, (1.0 - open) * 0.48);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    vec2 lp = vec2(qr * sin(s.angle), qr * cos(s.angle));

    float inner_r = 0.408;
    float glass_r = 0.955;
    float bezel_r = 1.028;

    // Protruding Helmholtz magnetic-coil sensor blocks at each slice center (breaks circle!)
    vec2 sens_p = lp - vec2(0.0, 1.062 + 0.032 * h_pop);
    float sens_w = 0.082 - 0.016 * clamp((sens_p.y + 0.05) / 0.12, 0.0, 1.0);
    float d_sens = max(abs(sens_p.x) - sens_w, abs(sens_p.y) - 0.068) - 0.012;
    float sens_mask = cover(d_sens) * smoothstep(0.98, 1.015, qr);

    // Chamfered divider vernier mounting ears around the cryo-titanium outer bezel
    float t_ear = clamp((u - 0.80) / 0.20, 0.0, 1.0);
    float ear_bump = (t_ear > 0.0 ? pow(t_ear, 1.8) : 0.0) * 0.052;
    float rim_r = bezel_r + ear_bump;
    float d_bezel = qr - rim_r;
    float d_shell = min(d_bezel, d_sens);

    // Ambient dark cryo housing shadow (keeps bezel crisp over pure white desktops)
    float housing_sh = (1.0 - smoothstep(0.0, 0.14, d_shell)) * smoothstep(0.28, 0.46, qr);
    lay(o, vec3(0.015, 0.032, 0.048), housing_sh * (desktop ? 0.70 : 0.45) * fade_in * outer_fade);

    // Render Helmholtz Sensor Blocks protruding at each slice center
    if (sens_mask > 0.001) {
        float coil_grad = 1.0 - clamp(abs(sens_p.x) / max(sens_w, 0.01), 0.0, 1.0);
        vec3 ti_dark = vec3(0.11, 0.16, 0.21) * (0.68 + 0.45 * coil_grad);
        float led_slit = cover(max(abs(sens_p.x) - 0.044, abs(sens_p.y - 0.016) - 0.012));
        float sens_bevel = cover(abs(d_sens + 0.008) - max(0.006, px * 1.4));
        vec3 led_col = mix(cherenkov * 0.65, mix(accent, vec3(0.95, 1.0, 0.98), 0.55), h);
        vec3 sens_col = mix(ti_dark, vec3(0.45, 0.62, 0.72), sens_bevel * 0.55);
        sens_col = mix(sens_col, led_col, led_slit * (0.65 + 0.35 * h));
        lay(o, sens_col, sens_mask * 0.97 * fade_in * outer_fade);
        o.rgb += mix(cherenkov, accent, 0.5) * led_slit * (0.20 + 0.55 * h_pop) * fade_in * outer_fade;
    }

    // Subtle refracted optical viewport backdrop sample (1 backdrop call total)
    vec3 bg_opt = backdrop(p * 0.96, 0.18);

    // Supersaturated alcohol-vapor cloud-chamber mist (1 fbm call total)
    float mist = fbm(q * 3.8 + vec2(t_q * 0.12, -t_q * 0.16));

    // Coherent multi-source quantum wave-interference field
    vec2 probe = vec2(sin(t_q * 0.42), cos(t_q * 0.42)) * 0.60;
    if (mouse_on > 0.5) {
        float ml = length(mouse);
        vec2 m_clamped = ml > 0.92 ? mouse * (0.92 / max(ml, 0.0001)) : mouse;
        probe = mix(probe, m_clamped, 0.85);
    }
    float k_w = 24.0 * wavelength;
    float d_p1 = length(q - probe);
    float d_p2 = length(q + probe * 0.85);

    float w_cen = sin(qr * k_w - t_q * 3.2);
    float w_p1 = sin(d_p1 * k_w - t_q * 3.2);
    float w_p2 = sin(d_p2 * k_w * 0.94 - t_q * 2.9);

    float psi = w_cen * 0.46 + w_p1 * 0.36 + w_p2 * 0.18;
    float standing = psi * psi;
    float fine_rings = pow(max(0.5 + 0.5 * w_cen, 0.0001), 3.0);

    // Spectral diffraction fringe dispersion along constructive path-difference bands
    vec3 diff_col = mix(accent, cherenkov, 0.5);
    if (diffraction) {
        float path_diff = (qr - d_p1) * k_w * 0.36 + (qr - d_p2) * k_w * 0.14;
        vec3 spec = spectral_palette(path_diff + 1.2);
        diff_col = mix(mix(accent, cherenkov, 0.5), spec, 0.62);
    }

    // Curving Lorentz-force subatomic particle tracks (pair-production spirals + magnetic arcs)
    float tracks = 0.0;
    if (track_flux > 0.01) {
        // Positron-electron twin spirals diverging from a shared gamma-conversion vertex
        float pair_t = t_q * 0.19;
        tracks += cyclotron_track(q, vec2(0.32, 0.44), 0.31, -1.85, 4.4, 1.0, 0.048, pair_t) * 1.15;
        tracks += cyclotron_track(q, vec2(-0.14, 0.56), 0.25, 1.25, 4.1, -1.0, 0.044, pair_t + 0.03) * 1.10;

        // 4 additional staggered magnetic particle arcs orbiting the cloud chamber (plain literal N=4 loop)
        for (int i = 0; i < 4; i++) {
            float fi = float(i);
            float base_a = fi * (TAU * 0.25) + 0.55;
            vec2 tc = vec2(sin(base_a), cos(base_a)) * (0.48 + 0.10 * mod(fi, 2.0));
            float tr = 0.38 + 0.14 * fract(fi * 0.37);
            float dir_s = mod(fi, 2.0) < 0.5 ? 1.0 : -1.0;
            tracks += cyclotron_track(q, tc, tr, base_a + 1.4, 3.3, dir_s, 0.034, t_q * (0.14 + 0.03 * fi) + fi * 0.27) * 0.88;
        }
        tracks = clamp(tracks * track_flux, 0.0, 1.8);
    }

    // Precision optical reticle rings & slice-aligned measurement hairlines (adapts to count 2..12)
    float w_hair = max(0.0045, px * 1.3);
    float ret_r1 = cover(abs(qr - 0.525) - w_hair) * step(0.25, fract(ang * 24.0 / TAU));
    float ret_r2 = cover(abs(qr - 0.865) - w_hair);
    float div_ang = max(half_w - abs(s.angle), 0.0);
    float div_d = div_ang * max(qr, 0.35);
    float div_line = 1.0 - smoothstep(0.0015, 0.0085, div_d);
    // Tiny perpendicular vernier calibration hash marks along slice dividers
    float div_hash = (1.0 - smoothstep(0.002, 0.007, abs(fract(qr * 18.0) - 0.5) / 18.0)) * (1.0 - smoothstep(0.012, 0.026, div_d));

    // Readability protection band around label_radius = 0.695
    float label_band = exp(-sq((qr - 0.695) / 0.12));

    // Unpicked cloud chamber: deep cryo-teal viewport with standing waves & curving particle tracks
    float chamber_mask = cover(max(qr - glass_r, inner_r - qr));
    vec3 ch_base = mix(chamber, chamber * 0.62 + bg_opt * 0.20, desktop ? 0.18 : 0.32);
    ch_base += mix(cherenkov, accent, 0.4) * mist * 0.06;

    vec3 wave_vis = diff_col * (standing * 0.36 + fine_rings * 0.12) * (1.0 - 0.46 * label_band);
    vec3 track_vis = mix(vec3(0.84, 0.98, 1.0), cherenkov, 0.32) * tracks * (0.72 - 0.24 * label_band);
    vec3 unpicked_ch = ch_base + wave_vis + track_vis;
    unpicked_ch = mix(unpicked_ch, mix(accent, cherenkov, 0.45), clamp(ret_r1 * 0.35 + ret_r2 * 0.45 + div_line * 0.42 + div_hash * 0.35, 0.0, 1.0));

    // Picked slice: bright coherent Cherenkov wavefunction-collapse resonance field (dark text_picked >12:1!)
    vec3 picked_ch = mix(vec3(0.70, 0.98, 0.96), vec3(0.92, 1.0, 0.98), 0.46 + 0.32 * label_band);
    picked_ch = mix(picked_ch, mix(diff_col, vec3(0.88, 1.0, 0.98), 0.55), standing * (0.45 - 0.25 * label_band));
    picked_ch -= cherenkov * 0.16 * (1.0 - label_band) * clamp(ret_r2 + div_line, 0.0, 1.0);
    picked_ch += vec3(0.10, 0.12, 0.12) * clamp(tracks, 0.0, 1.0) * (1.0 - 0.5 * label_band);

    vec3 ch_final = mix(unpicked_ch, picked_ch, h);
    // Crisp resonant inner border along picked wedge
    float picked_edge = (1.0 - smoothstep(0.002, 0.014, div_d)) * h;
    ch_final = mix(ch_final, vec3(0.95, 1.0, 0.99), picked_edge * 0.72);

    lay(o, ch_final, chamber_mask * 0.96 * fade_in);

    // Machined brushed cryo-titanium outer reticle bezel (qr = 0.955 .. rim_r)
    float bezel_mask = cover(max(d_bezel, glass_r - qr));
    vec2 light_d = normalize(vec2(-0.5, 0.86));
    if (mouse_on > 0.5 && length(mouse) > 0.05) {
        light_d = normalize(mix(light_d, normalize(mouse), 0.52));
    }
    vec2 rdir = q / max(qr, 0.0001);
    float ti_lit = clamp(dot(rdir, light_d) * 0.45 + 0.55, 0.0, 1.0);
    float brushed = 0.90 + 0.10 * sin(qr * 210.0 + mist * 3.0);
    vec3 bezel_col = mix(vec3(0.08, 0.13, 0.18), vec3(0.24, 0.34, 0.42), ti_lit) * brushed;

    // Fine 60-division vernier degree ticks around optical bezel
    float tick_phase = fract(ang * 60.0 / TAU);
    float tick_d = abs(tick_phase - 0.5) * (TAU / 60.0) * max(qr, 0.5);
    float minor_tick = (1.0 - smoothstep(0.002, 0.007, tick_d)) * smoothstep(0.962, 0.972, qr) * (1.0 - smoothstep(0.996, 1.006, qr));
    float major_tick = (1.0 - smoothstep(0.003, 0.010, div_d)) * smoothstep(0.958, 0.966, qr) * (1.0 - smoothstep(1.015, 1.028, qr));
    bezel_col = mix(bezel_col, mix(accent, cherenkov, 0.45), max(minor_tick * 0.58, major_tick * 0.92));
    bezel_col = mix(bezel_col, mix(accent, vec3(0.92, 1.0, 0.98), 0.5), h * smoothstep(0.955, 1.00, qr) * 0.35);

    float rim_outer_line = cover(abs(d_bezel + 0.008) - max(0.007, px * 1.5));
    float rim_inner_line = cover(abs(qr - glass_r) - max(0.007, px * 1.5));
    bezel_col = mix(bezel_col, mix(vec3(0.58, 0.78, 0.88), accent, 0.42 + 0.4 * h), max(rim_outer_line * 0.72, rim_inner_line * 0.85));

    lay(o, bezel_col, bezel_mask * 0.97 * fade_in);

    // Subtle additive Cherenkov glow on interference crests, particle tracks, and active wedge
    o.rgb += diff_col * chamber_mask * (standing * 0.12 + tracks * 0.36) * (1.0 - 0.60 * label_band) * fade_in * outer_fade;
    o.rgb += mix(cherenkov, accent, 0.5) * chamber_mask * h_pop * 0.16 * (1.0 - 0.55 * label_band) * fade_in * outer_fade;

    // Center Beam-Pipe Aperture (0.0..0.408) - solid dark reticle core for crisp centre text
    float cen_mask = cover(qr - inner_r);
    float cen_sub_ring = cover(abs(qr - 0.365) - w_hair);
    float cen_cross = (1.0 - smoothstep(0.002, 0.007, min(abs(q.x), abs(q.y)))) * smoothstep(0.305, 0.345, qr) * (1.0 - smoothstep(0.388, 0.404, qr));
    vec3 cen_col = chamber * (0.72 + 0.15 * mist);
    cen_col = mix(cen_col, mix(accent, cherenkov, 0.45), max(cen_sub_ring * 0.52, cen_cross * 0.78));
    lay(o, cen_col, cen_mask * 0.98 * fade_in);

    // Precision metallic collar around central beam-pipe aperture
    float cen_rim = cover(abs(qr - inner_r) - max(0.0085, px * 1.8));
    lay(o, mix(cherenkov, vec3(0.86, 0.99, 1.0), 0.48), cen_rim * 0.94 * fade_in);

    // Progress arc integrated as precision phase-meter sweep around central beam aperture
    float prog = progress_arc(q, inner_r, 0.014);
    lay(o, mix(accent, vec3(0.92, 1.0, 0.98), 0.42), prog * fade_in);
    o.rgb += mix(accent, cherenkov, 0.45) * prog * 0.55 * fade_in * outer_fade;

    return o;
}
