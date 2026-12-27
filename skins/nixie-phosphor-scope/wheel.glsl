float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

float sd_squircle(vec2 v, float rad, float p_exp) {
    vec2 av = max(abs(v), vec2(0.0001));
    float lp = pow(pow(av.x, p_exp) + pow(av.y, p_exp), 1.0 / p_exp);
    return lp - rad;
}

float sd_round_box(vec2 v, vec2 b, float r) {
    vec2 d = abs(v) - b;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

float hex_wire(vec2 uv) {
    vec2 s = vec2(1.0, 1.7320508);
    vec2 a = mod(uv, s) - 0.5 * s;
    vec2 b = mod(uv - 0.5 * s, s) - 0.5 * s;
    vec2 g = dot(a, a) < dot(b, b) ? a : b;
    vec2 ag = abs(g);
    float d = max(dot(ag, normalize(vec2(1.0, 1.7320508))), ag.x);
    return 0.5 - d;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.067, 0.075, 0.082);
    float vig = 1.0 - smoothstep(0.25, 1.9, r);
    vec3 col = base * (0.72 + 0.34 * vig);
    float grain = fbm(p * 4.5);
    col += vec3(0.012, 0.014, 0.016) * (grain - 0.5);
    // Faint oscilloscope bench calibration grid
    vec2 gp = abs(fract(p * 3.5 + 0.5) - 0.5);
    float grid = 1.0 - smoothstep(0.0, 0.025, min(gp.x, gp.y));
    col += vec3(0.03, 0.07, 0.05) * grid * (1.0 - smoothstep(0.5, 1.75, r)) * 0.45;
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

    float op_scale = mix(0.30, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.08;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;
    float turn = (1.0 - open) * 0.35;
    float a = safe_atan(q.x, q.y) - turn;
    float aa = max(1.5 / max(radius, 1.0), 0.003);

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float cnt = max(count, 2.0);

    vec2 raw_l = mix(vec2(-0.55, 0.83), mouse * 0.65 + vec2(-0.30, 0.72), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);
    float fade_out = 1.0 - smoothstep(1.38, 1.64, raw_r);

    // 1. Instrument bezel geometry: rounded Tektronix squircle + top/bottom grip ridges
    float d_chassis = sd_squircle(q, 1.065, 4.2);
    float d_grip_tb = sd_round_box(vec2(q.x, abs(q.y) - 1.055), vec2(0.34, 0.045), 0.022);
    float d_body = min(d_chassis, d_grip_tb);

    // Drop shadow beneath chassis
    float sh = (1.0 - smoothstep(-0.02, 0.32, d_body)) * 0.52 * fade_out * vis;
    lay(o, vec3(0.015, 0.018, 0.022), sh);

    // 2. Brushed gunmetal & Bakelite oscilloscope chassis bezel
    float body_cov = cover(d_body);
    if (body_cov > 0.001) {
        // Horizontal brushed aluminum finish + molded Bakelite chamfer
        float brush = 0.94 + 0.06 * noise(vec2(q.x * 6.0, q.y * 95.0));
        float bevel_n = clamp(-d_chassis / 0.085, 0.0, 1.0);
        float top_light = 0.58 + 0.42 * dot(dir, ldir);
        vec3 ccol = bezel_col * brush * (0.62 + 0.50 * top_light);
        // Sculpted step ridge near outer edge
        float edge_lip = 1.0 - smoothstep(0.0, 0.016, abs(d_chassis + 0.022));
        ccol += vec3(0.28, 0.30, 0.34) * edge_lip * (0.35 + 0.55 * max(dot(dir, ldir), 0.0));
        ccol *= 0.76 + 0.28 * smoothstep(0.0, 0.65, bevel_n);

        // Cooling vent slots on top and bottom grip tabs
        float in_grip = cover(d_grip_tb) * (1.0 - cover(d_chassis));
        if (in_grip > 0.001) {
            float ribs = smoothstep(0.25, 0.75, sin(q.x * 58.0));
            ccol = mix(ccol * 0.75, ccol * 1.18, ribs * 0.65);
        }

        // Recessed inner CRT hood collar around r = 0.945..1.015
        float hood_slope = smoothstep(0.935, 1.015, r);
        ccol *= mix(0.45, 1.0, hood_slope);
        float hood_ring = 1.0 - smoothstep(0.0, 0.012, abs(r - 0.985));
        ccol += vec3(0.32, 0.34, 0.38) * hood_ring * 0.42;

        // 4 corner recessed chassis mounting bolts
        vec2 corner_p = abs(q) - vec2(0.845, 0.845);
        float bolt_r = length(corner_p);
        float bolt_well = cover(bolt_r - 0.068);
        float bolt_head = cover(bolt_r - 0.048);
        ccol = mix(ccol, bezel_col * 0.38, bolt_well * 0.85);
        if (bolt_head > 0.001) {
            float bd = sqrt(max(1.0 - clamp(bolt_r / 0.048, 0.0, 1.0) * clamp(bolt_r / 0.048, 0.0, 1.0), 0.0));
            vec3 bmetal = mix(bezel_col * 1.5, vec3(0.55, 0.58, 0.62), 0.45) * (0.60 + 0.48 * bd);
            float bslot = 1.0 - smoothstep(0.004, 0.009, abs(corner_p.x - corner_p.y * 0.6));
            bmetal = mix(bmetal, vec3(0.06, 0.07, 0.08), bslot * 0.9);
            ccol = mix(ccol, bmetal, bolt_head);
        }

        // Tiny glowing green power pilot jewel in upper-left chassis corner (-0.70, 0.93)
        float pilot_d = length(q - vec2(-0.70, 0.935));
        float pilot_bez = cover(pilot_d - 0.036);
        float pilot_led = cover(pilot_d - 0.022);
        ccol = mix(ccol, vec3(0.10, 0.11, 0.12), pilot_bez);
        float pulse = 0.85 + 0.15 * sin(time * 3.5);
        ccol = mix(ccol, mix(phosphor, vec3(0.85, 1.0, 0.92), 0.45) * pulse, pilot_led);

        // Tiny amber calibration trim screw in upper-right corner (0.70, 0.935)
        float trim_d = length(q - vec2(0.70, 0.935));
        float trim_cov = cover(trim_d - 0.032);
        ccol = mix(ccol, mix(accent * 0.72, vec3(0.78, 0.56, 0.25), 0.4), trim_cov * 0.85);

        lay(o, ccol, body_cov * vis);
    }

    // 3. Curved blown-glass CRT & Nixie vacuum chamber (r <= 0.955)
    float d_glass = r - 0.955;
    float glass_cov = cover(d_glass);
    if (glass_cov > 0.001) {
        float dome_r = clamp(r / 0.955, 0.0, 1.0);
        float dome_z = sqrt(max(1.0 - dome_r * dome_r * 0.82, 0.05));
        vec3 dome_n = normalize(vec3(dir * dome_r * 0.90, dome_z));

        // Spherical glass lens refraction bending backdrop() around curved CRT dome
        float bend_pow = dome_r * dome_r * dome_r;
        vec2 refr_p = p - dir * bend_pow * glass_bend;
        vec3 bg_inner = backdrop(refr_p, 0.06);
        vec3 bg_edge = backdrop(refr_p * 1.045, 0.16);
        // Chromatic lens dispersion at outer thick curved glass meniscus
        vec3 bg_disp = vec3(bg_edge.r, bg_inner.g, bg_edge.b * 1.08);

        // Smoked dark vacuum-tube glass cavity base (high contrast over BOTH black & white desktops)
        float fresnel = pow(max(1.0 - dome_z, 0.0001), 2.4);
        float bg_weight = mix(0.08, 0.34, fresnel) * (desktop ? 0.65 : 1.0);
        vec3 vac = vec3(0.055, 0.036, 0.025) * (0.72 + 0.35 * (1.0 - dome_r * 0.55));
        vac = mix(vac, bg_disp * vec3(0.72, 0.76, 0.84) + vec3(0.03, 0.02, 0.015), bg_weight);

        // Etched oscilloscope Cartesian graticule & concentric calibration rings
        vec2 grat_uv = abs(fract(q * 6.0 + 0.5) - 0.5);
        float grat_line = 1.0 - smoothstep(0.0, 0.022, min(grat_uv.x, grat_uv.y));
        float grat_r1 = 1.0 - smoothstep(0.0, aa * 1.6, abs(r - 0.50));
        float grat_r2 = 1.0 - smoothstep(0.0, aa * 1.6, abs(r - 0.88));
        float grat_ticks = smoothstep(0.84, 0.96, cos(a * 60.0)) * smoothstep(0.865, 0.875, r) * (1.0 - smoothstep(0.905, 0.918, r));
        float grat = clamp(grat_line * 0.24 + (grat_r1 + grat_r2) * 0.35 + grat_ticks * 0.55, 0.0, 1.0);
        vac += mix(phosphor, accent, 0.45) * grat * 0.24;

        // Sweeping emerald phosphor persistence radar beam
        float sweep_a = mod(a + time * 1.35, TAU);
        float trail = exp(-sweep_a * 2.4) * smoothstep(0.40, 0.46, r) * (1.0 - smoothstep(0.89, 0.94, r));
        float head_beam = (1.0 - smoothstep(0.0, 0.045, sweep_a)) * smoothstep(0.40, 0.44, r) * (1.0 - smoothstep(0.90, 0.94, r));
        vac += phosphor * (trail * 0.14 + head_beam * 0.42);

        // Live harmonic CRT oscilloscope trace around outer vacuum ring (mouse-reactive)
        float m_dist = length(q - mouse * (1.0 / max(op_scale, 0.001)));
        float m_warp = mouse_on * exp(-m_dist * 3.5) * 0.045;
        float wave_r = 0.845 + (0.026 + m_warp) * sin(a * cnt * 2.0 - time * 5.2) * cos(a * 3.0 + time * 2.1);
        float trace_d = abs(r - wave_r);
        float trace_core = 1.0 - smoothstep(0.002, 0.008, trace_d);
        float trace_halo = exp(-trace_d * 34.0);
        float trace_mask = smoothstep(0.42, 0.46, r) * (1.0 - smoothstep(0.91, 0.95, r));
        vac += phosphor * (trace_halo * 0.28 + trace_core * 0.85) * trace_mask;
        vac += vec3(0.85, 1.0, 0.92) * trace_core * 0.55 * trace_mask;

        // Hexagonal Nixie tube anode wire mesh
        float hw = hex_wire(q * 21.0);
        float wire_m = (1.0 - smoothstep(0.035, 0.085, hw)) * clamp(mesh_vis, 0.0, 1.5);
        vec3 wire_col = mix(vec3(0.16, 0.11, 0.08), mix(accent, vec3(1.0, 0.85, 0.55), 0.35), 0.18 + 0.65 * h);
        vac = mix(vac, wire_col, clamp(wire_m * (0.28 + 0.22 * h), 0.0, 0.62));

        // Slice cathode compartments (r = 0.42..0.91)
        float in_ring = smoothstep(0.415, 0.432, r) * (1.0 - smoothstep(0.905, 0.925, r));
        float edge_ang = 0.5 * s.width - abs(s.angle);
        float edge_d = edge_ang * safe_r;

        // Picked slice: blazing Nixie neon-plasma ignition contrasting cleanly with dark text_picked
        if (h > 0.001 && in_ring > 0.001) {
            float pad_mask = smoothstep(0.016, 0.036, edge_d) * smoothstep(0.435, 0.465, r) * (1.0 - smoothstep(0.875, 0.905, r));
            vec3 plasma_core = mix(accent, vec3(1.0, 0.85, 0.50), 0.48);
            vec3 plasma_edge = mix(accent * 1.15, vec3(1.0, 0.56, 0.14), 0.40);
            float center_hot = 1.0 - smoothstep(0.0, 0.24, abs(r - 0.69));
            vec3 nixie_lit = mix(plasma_edge, plasma_core, 0.42 + 0.58 * center_hot);
            // Subtle incandescent filament flicker
            nixie_lit *= 0.96 + 0.04 * sin(time * 28.0 + s.id * 2.1);
            // Overlay fine dark anode wire silhouette over the glowing plasma for authentic Nixie look
            nixie_lit *= 1.0 - clamp(wire_m * 0.14, 0.0, 0.18);
            vac = mix(vac, nixie_lit, h * pad_mask * 0.94);

            // White-hot glowing cathode outline wire framing the picked slice
            float border_r = min(abs(r - 0.445), abs(r - 0.892));
            float border_d = min(abs(edge_d - 0.022), border_r);
            float filament = (1.0 - smoothstep(0.002, 0.010, border_d)) * in_ring;
            vac = mix(vac, vec3(1.0, 0.96, 0.84), filament * h * 0.85);
        }

        // Unpicked radial cathode divider filaments (adapts to any count 2..12)
        float div_wire = (1.0 - smoothstep(0.004, 0.011, edge_d)) * in_ring;
        float div_glow = exp(-edge_d * 42.0) * in_ring;
        vec3 div_col = mix(vec3(0.45, 0.25, 0.12), vec3(1.0, 0.88, 0.62), h * 0.85);
        vac = mix(vac, div_col, div_wire * 0.82);
        vac += accent * div_glow * (0.14 + 0.35 * h);

        // Per-slice outer cathode calibration jewel dot at r = 0.922
        vec2 pip_p = vec2(s.angle * 0.922, r - 0.922);
        float pip_r = length(pip_p);
        float pip_cov = cover(pip_r - 0.016);
        vec3 pip_col = mix(accent * 0.42, vec3(1.0, 0.94, 0.72), h);
        vac = mix(vac, pip_col, pip_cov * 0.92);

        // Optional CRT horizontal phosphor scanlines
        if (scanlines) {
            float scan = 0.93 + 0.07 * sin(q.y * 230.0);
            vac *= scan;
        }

        // Thick curved glass inner bevel rim shadow & caustic edge sheen
        float inner_rim_sh = smoothstep(0.89, 0.955, r);
        vac *= 1.0 - inner_rim_sh * 0.42;
        float glass_rim_hi = (1.0 - smoothstep(0.0, 0.022, abs(r - 0.932))) * (0.28 + 0.72 * max(dot(dir, ldir), 0.0));
        vac += vec3(0.75, 0.86, 0.92) * glass_rim_hi * 0.36;

        // Curved studio window specular reflection gliding over convex dome
        vec3 view_d = vec3(0.0, 0.0, 1.0);
        vec3 light3 = normalize(vec3(ldir * 0.75, 0.85));
        vec3 half_v = normalize(light3 + view_d);
        float spec = pow(max(dot(dome_n, half_v), 0.0001), 28.0);
        float arc_glint = smoothstep(0.72, 0.92, dot(dome_n, normalize(vec3(-0.48, 0.72, 0.50)))) * smoothstep(0.45, 0.88, dome_r);
        vac += vec3(0.88, 0.94, 1.0) * (spec * 0.16 + arc_glint * 0.14) * (1.0 - h * 0.45);

        lay(o, vac, glass_cov * vis);
    }

    // 4. Centre smoked-glass CRT reticle housing (0.0 .. 0.415)
    float hub_ring = cover(max(0.376 - r, r - 0.416));
    if (hub_ring > 0.001) {
        float u_hr = clamp((r - 0.376) / 0.040, 0.0, 1.0);
        vec3 copper = mix(vec3(0.28, 0.17, 0.10), accent * 0.88, 0.45);
        copper *= 0.65 + 0.48 * sin(u_hr * 3.14159265);
        copper += vec3(1.0, 0.84, 0.56) * (1.0 - smoothstep(0.0, 0.008, abs(r - 0.396))) * 0.32;
        lay(o, copper, hub_ring * vis);
    }

    // Glowing phosphor progress arc integrated around the cathode hub ring
    float prog_cov = progress_arc(p, 0.396 * op_scale, 0.017 * op_scale);
    if (prog_cov > 0.001) {
        vec3 p_col = mix(phosphor, vec3(0.90, 1.0, 0.94), 0.45);
        lay(o, p_col, prog_cov * vis);
        o.rgb += phosphor * prog_cov * 0.42 * vis;
    }

    // Solid deep smoked-obsidian centre dial (high contrast for text_center over any desktop)
    float core_cov = cover(r - 0.380);
    if (core_cov > 0.001) {
        vec3 core_col = vec3(0.042, 0.028, 0.020);
        // Subtle perimeter calibration ring well clear of central typography
        float c_ring = 1.0 - smoothstep(0.0, aa * 1.5, abs(r - 0.352));
        float c_ticks = smoothstep(0.88, 0.97, cos(a * 24.0)) * smoothstep(0.335, 0.342, r) * (1.0 - smoothstep(0.362, 0.370, r));
        core_col += accent * (c_ring * 0.28 + c_ticks * 0.42);
        // Soft inner edge vignette
        core_col *= 0.82 + 0.18 * (1.0 - smoothstep(0.26, 0.380, r));
        lay(o, core_col, core_cov * vis);
    }

    // 5. Warm Nixie neon bloom spilling subtly around picked slice & chassis edge (fades before r = 1.65)
    float outer_bloom = exp(-max(d_glass, 0.0) * 11.0) * h_pop * fade_out * vis;
    o.rgb += accent * outer_bloom * 0.22;

    float pilot_bloom = exp(-length(q - vec2(-0.70, 0.935)) * 14.0) * fade_out * vis;
    o.rgb += phosphor * pilot_bloom * 0.16;

    return o;
}
