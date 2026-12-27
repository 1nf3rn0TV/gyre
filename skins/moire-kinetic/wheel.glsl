float safe_atan(float y, float x) {
    return (abs(x) + abs(y) < 0.00001) ? 0.0 : atan(y, x + 0.000001);
}

vec3 ground(vec2 p) {
    vec3 paper_c = vec3(0.937, 0.918, 0.878);
    vec2 g = abs(fract(p * 6.0 + 0.5) - 0.5);
    float line = 1.0 - smoothstep(0.0, 0.018, min(g.x, g.y));
    float r = length(p);
    float ring = 1.0 - smoothstep(0.0, 0.006, abs(fract(r * 3.0) - 0.5));
    // Faint Vasarely diagonal drafting guidelines in gallery margin
    float diag = 1.0 - smoothstep(0.0, 0.015, abs(fract((p.x + p.y) * 3.0 + 0.5) - 0.5));
    float tooth = (hash(floor(p * 240.0)) - 0.5) * 0.016;
    vec3 col = mix(paper_c, paper_c * 0.942, max(max(line * 0.40, ring * 0.26), diag * 0.16));
    col *= (1.0 - 0.045 * clamp(r * r * 0.25, 0.0, 1.0));
    return clamp(col + vec3(tooth), vec3(0.0), vec3(1.0));
}

float op_checker(float u, float v, float aa) {
    float su = sin(u * 3.14159265);
    float sv = sin(v * 3.14159265);
    return smoothstep(-aa, aa, su * sv);
}

// Kinetic Vasarely tumbling-diamond optical-illusion facet pattern
float op_diamond_stripe(float u, float v, float aa) {
    float cell_u = fract(u) - 0.5;
    float cell_v = fract(v) - 0.5;
    float dia = abs(cell_u) + abs(cell_v);
    float inner = 1.0 - smoothstep(0.24 - aa, 0.24 + aa, dia);
    float outer = 1.0 - smoothstep(0.46 - aa, 0.46 + aa, dia);
    return clamp(outer - inner * 0.85, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }
    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float sc = mix(0.32, 1.0, smoothstep(0.0, 1.0, open)) + max(open - 1.0, 0.0) * 0.35;
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);
    float env = (1.0 - smoothstep(1.32, 1.63, r)) * vis;

    float turn = (1.0 - open) * 0.6283;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = 0.5 * max(s.width, 0.001);
    float su = clamp(s.angle / half_w, -1.0, 1.0);
    float asu = abs(su);

    // 3D Vasarely Vega spherical lens warp tracking mouse (or gentle kinetic orbit when idle)
    vec2 idle_pt = vec2(cos(time * 0.48), sin(time * 0.37)) * 0.38;
    vec2 m_pt = clamp(mouse, vec2(-1.15), vec2(1.15)) * 0.65;
    vec2 warp_c = mix(idle_pt, m_pt, mouse_on);
    vec2 dv = q - warp_c;
    float d2 = dot(dv, dv);
    float bulge = exp(-d2 * 1.90) * warp_power;
    // Secondary hyperbolic pinch wave for kinetic depth oscillation
    float wave_bulge = bulge + 0.12 * warp_power * sin(rq * 9.0 - time * 1.1) * exp(-d2 * 1.2);
    vec2 qw = q - dv * (0.28 * bulge) + vec2(-dv.y, dv.x) * (0.045 * bulge * sin(time * 0.6));
    float rw = length(qw);
    float ang_w = safe_atan(qw.x, qw.y) - turn;
    float ang_q = safe_atan(q.x, q.y) - turn;

    // 3D dome surface normal & crisp studio gallery key light
    vec3 n_dome = normalize(vec3(dv * (2.5 * bulge), 1.0));
    vec3 ldir = normalize(vec3(-0.35 + warp_c.x * 0.55, 0.55 + warp_c.y * 0.55, 0.85));
    float ndl = clamp(dot(n_dome, ldir), 0.0, 1.0);
    float dome_shade = 0.72 + 0.35 * ndl + 0.14 * clamp(wave_bulge, -0.3, 1.2);

    // Faceted stepped Vasarely kinetic silhouette per slice (adapts to any count 2..12)
    float step1 = smoothstep(0.35, 0.41, asu);
    float step2 = smoothstep(0.71, 0.77, asu);
    float r_outer = 1.14 - 0.065 * asu - 0.044 * step1 - 0.036 * step2 + 0.074 * hp * (1.0 - asu * asu);
    float d_outer = rq - r_outer;

    vec4 o = vec4(0.0);

    // Crisp architectural gallery cast shadow beneath kinetic relief
    vec2 p_sh = q - vec2(0.030, -0.038) - warp_c * 0.035;
    float d_sh = length(p_sh) - (r_outer - 0.012);
    float sh_m = exp(-max(d_sh, 0.0) * 6.4) * (desktop ? 0.48 : 0.34) * env;
    lay(o, ink_col * 0.5, sh_m);

    // Outer floating concentric Moire kinetic vernier ring (1.20 .. 1.29) with mouse parallax
    float halo_r = 1.245 + 0.024 * bulge;
    float d_halo_ring = abs(rq - halo_r) - 0.034;
    if (d_halo_ring < 0.03) {
        float halo_m = cover(d_halo_ring) * env;
        float tick_freq = max(count, 2.0) * 6.0;
        float grating_a = sin(ang_q * tick_freq + time * 0.65);
        float grating_b = sin(ang_w * (tick_freq + 4.0) - time * 0.45);
        float tick_mask = smoothstep(-0.14, 0.14, grating_a);
        float moire_beat = moire_on ? (0.5 + 0.5 * grating_a * grating_b) : 0.5;
        vec3 h_col = mix(ink_col, bone_col, tick_mask);
        h_col = mix(h_col, accent, smoothstep(0.76, 0.95, moire_beat) * (0.48 + 0.52 * h));
        // Sharp vermilion registration notches aligned with every slice boundary
        float slice_notch = smoothstep(0.90, 0.96, asu);
        h_col = mix(h_col, accent, slice_notch * 0.88);
        // Fine hairline rules bounding the floating vernier arc
        float halo_edge = 1.0 - smoothstep(0.0, px * 2.5, abs(abs(rq - halo_r) - 0.032));
        h_col = mix(h_col, ink_col, halo_edge * 0.72);
        lay(o, h_col, halo_m * (0.72 + 0.24 * h));
    }

    // Main kinetic stepped Op-Art wheel body (0.39 .. r_outer)
    float body_m = cover(d_outer) * (1.0 - cover(rq - 0.39)) * vis;
    if (body_m > 0.001) {
        float seam_arc = (half_w - abs(s.angle)) * rq;

        // Warped radial chevron + checker coordinates aligned to each slice
        float chev_u = rw * band_freq + asu * 1.68 - 0.48 * bulge - time * (0.18 + 0.55 * h);
        float chev_v = su * 2.0 + sin(rw * band_freq * 0.95 + time * 0.42) * (0.20 * bulge);
        float aa_k = clamp(px * band_freq * 3.8, 0.03, 0.22);
        float chk = op_checker(chev_u, chev_v, aa_k);

        // Counter-phase Vasarely tumbling diamond motif in outer kinetic stepped crown (0.85 .. r_outer)
        float dia_pat = op_diamond_stripe(rw * (band_freq * 0.55) - time * 0.14, su * 1.5 + 0.5 * bulge, 0.045);
        float in_outer_crown = smoothstep(0.84, 0.87, rq);
        float in_inner_vortex = 1.0 - smoothstep(0.52, 0.55, rq);

        // Secondary counter-phase Moire interference grating
        float m_wave1 = sin(rw * band_freq * 4.6 + asu * 6.2831853);
        float m_wave2 = sin(rq * (band_freq * 4.42) - dot(q, warp_c) * 10.2 - time * 0.72);
        float moire_int = moire_on ? smoothstep(-0.24, 0.24, m_wave1 * m_wave2) : chk;

        // Inner hypnotic vortex uses faster counter-pitched radial chevrons
        float inner_chev = op_checker(rw * (band_freq * 1.35) - asu * 2.2 + time * 0.32, su * 3.0, aa_k);
        float pat_mix = mix(chk, moire_int, 0.26);
        pat_mix = mix(pat_mix, mix(chk, dia_pat, 0.42), in_outer_crown);
        pat_mix = mix(pat_mix, inner_chev, in_inner_vortex * 0.75);

        // Unpicked Op-Art alternating bone-white & obsidian with electric vermilion crest darts
        vec3 pat_unpicked = mix(ink_col, bone_col, pat_mix);
        float crest_accent = smoothstep(0.95, 1.09, rq) * (1.0 - smoothstep(0.18, 0.36, asu));
        pat_unpicked = mix(pat_unpicked, accent, crest_accent * (1.0 - chk) * 0.95);

        // Picked slice explodes into electric vermilion, bone-white & obsidian kinetic chevrons
        vec3 verm_hi = min(accent * 1.12 + vec3(0.08, 0.04, 0.0), vec3(1.0));
        vec3 pat_picked = mix(ink_col, verm_hi, pat_mix);
        float picked_bone_edge = smoothstep(0.96, 1.07, rq) * dia_pat;
        pat_picked = mix(pat_picked, bone_col, picked_bone_edge * 0.65);

        vec3 surf = mix(pat_unpicked, pat_picked, h);

        // Crisp 3D Vasarely spherical shading + subtle optical glass reflection (1 backdrop call)
        surf *= dome_shade;
        vec3 env_c = backdrop(p + dv * 0.08, 0.35);
        float sheen = pow(clamp(bulge * 0.85, 0.0, 1.0), 2.0) * 0.09;
        surf += env_c * sheen;

        // Architectural typographic gallery lane (0.555 .. 0.835, centered on label_radius = 0.695)
        float in_lane = smoothstep(0.545, 0.562, rq) * (1.0 - smoothstep(0.828, 0.845, rq));
        float lane_border = (1.0 - smoothstep(0.0, 0.009, abs(rq - 0.555)))
                          + (1.0 - smoothstep(0.0, 0.009, abs(rq - 0.835)));
        lane_border = clamp(lane_border, 0.0, 1.0);

        // Unpicked lane: deep matte obsidian with embossed charcoal Op-Art micro-chevrons (>15:1 vs bone text!)
        float micro_chev = op_checker(rw * band_freq * 1.45 + asu * 2.1, su * 3.0, 0.14);
        vec3 lane_unpicked = mix(ink_col, ink_col + vec3(0.055, 0.058, 0.072), micro_chev * 0.70);
        lane_unpicked *= (0.92 + 0.12 * ndl);

        // Picked lane: blazing luminous electric vermilion kinetic plate (>6.8:1 vs obsidian text_picked!)
        vec3 lane_p_lo = min(accent * 1.04 + vec3(0.06, 0.05, 0.01), vec3(1.0));
        vec3 lane_p_hi = min(accent * 1.18 + vec3(0.14, 0.10, 0.04), vec3(1.0));
        vec3 lane_picked = mix(lane_p_lo, lane_p_hi, micro_chev * 0.45);
        lane_picked *= (0.94 + 0.10 * ndl);

        vec3 lane_col = mix(lane_unpicked, lane_picked, h);
        surf = mix(surf, lane_col, in_lane * 0.96);

        // Crisp double-ruled Swiss Op-Art border hairlines framing the label lane
        vec3 rule_col = mix(bone_col, ink_col, h * 0.88);
        surf = mix(surf, rule_col, lane_border * 0.94);

        // Razor-sharp radial slice divider bars with kinetic step notches
        float div_outer = 1.0 - smoothstep(0.0, 0.015, seam_arc);
        float div_core = 1.0 - smoothstep(0.0, 0.0055, seam_arc);
        surf = mix(surf, ink_col, div_outer * 0.88);
        surf = mix(surf, mix(bone_col, accent, h * 0.65 + 0.25 * step1), div_core * 0.94);

        // Crisp outer rim contour bevel
        float rim_line = 1.0 - smoothstep(0.0, px * 3.4, abs(d_outer + 0.006));
        surf = mix(surf, mix(ink_col, bone_col, h * 0.90), rim_line * 0.94);

        // Geometric Vasarely diamond markers on outer kinetic crest & inner vortex
        float d_dia_out = (abs(s.angle * rq) + abs(rq - 0.935)) - 0.032;
        float d_dia_in = (abs(s.angle * rq) + abs(rq - 0.475)) - 0.020;
        surf = mix(surf, mix(accent, bone_col, h), cover(d_dia_out));
        surf = mix(surf, mix(bone_col, accent, h), cover(d_dia_in) * 0.90);

        lay(o, surf, body_m * (desktop ? 0.99 : 0.98));

        // Electric vermilion kinetic glow along picked stepped blade edges
        float edge_glow = exp(-abs(d_outer) * 24.0) * hp * env;
        o.rgb += accent * edge_glow * 0.44;
    }

    // Center Vasarely inverted bullseye oculus (0.0 .. 0.40) for razor-sharp center text
    float d_hub = rq - 0.395;
    float hub_m = cover(d_hub) * vis;
    if (hub_m > 0.001) {
        vec2 hub_p = q - warp_c * 0.048;
        float rh = length(hub_p);
        float ring_wave = 0.5 + 0.5 * sin(rh * 52.0 - time * 0.9);
        float ring_fade = smoothstep(0.20, 0.36, rq);
        vec3 hub_c = mix(ink_col, ink_col + vec3(0.055, 0.058, 0.075), ring_wave * ring_fade * 0.68);

        // Four electric-vermilion cardinal diamond pips hugging the outer collar margin
        vec2 qa = abs(q);
        float pip_d = min(qa.x + abs(qa.y - 0.348), abs(qa.x - 0.348) + qa.y) - 0.018;
        hub_c = mix(hub_c, accent, cover(pip_d));

        lay(o, hub_c, hub_m * (desktop ? 0.995 : 0.98));
    }

    // Crisp bone-white stepped collar separating hub and Op-Art vortex ring
    float d_collar = abs(rq - 0.395) - 0.012;
    lay(o, bone_col, cover(d_collar) * vis * 0.96);

    // Kinetic vermilion progress arc riding directly on the white collar
    float prog_m = progress_arc(p, 0.395 * sc, 0.015 * sc) * vis;
    lay(o, accent, prog_m);
    o.rgb += accent * prog_m * 0.32;

    o.a = clamp(o.a, 0.0, 1.0);
    return o;
}
