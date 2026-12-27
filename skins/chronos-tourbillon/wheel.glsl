float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

float escapement_tick(float t, float rate) {
    float r = max(rate, 1.0);
    float u = t * r;
    float idx = floor(u);
    float f = fract(u);
    float step_curve = smoothstep(0.0, 0.24, f);
    float recoil = 0.075 * sin(f * 20.0) * exp(-f * 7.5);
    return (idx + step_curve + recoil) / r;
}

float sd_gear_ring(float r, float a, float base_r, float teeth, float depth) {
    float wave = clamp(cos(a * teeth) * 2.35, -1.0, 1.0);
    float tooth_r = base_r + depth * (0.5 + 0.5 * wave);
    return r - tooth_r;
}

vec3 brush_metal(vec3 base_col, vec2 dir, vec2 ldir, float r, float a, float spec_str) {
    float aniso = abs(dot(dir, vec2(-ldir.y, ldir.x)));
    float sheen = pow(max(1.0 - aniso, 0.0001), 3.0);
    float grain = 0.94 + 0.06 * sin(r * 210.0 + sin(a * 12.0) * 0.4);
    float top_l = 0.65 + 0.35 * dot(dir, ldir);
    vec3 col = base_col * grain * (0.58 + 0.52 * top_l);
    col += mix(base_col, vec3(1.0, 0.96, 0.85), 0.65) * sheen * spec_str;
    return col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.051, 0.067, 0.090);
    float vignette = 1.0 - smoothstep(0.25, 1.85, r);
    vec3 col = base * (0.72 + 0.34 * vignette);
    float tex = fbm(p * 3.8);
    col += vec3(0.014, 0.018, 0.024) * (tex - 0.5);
    float ring1 = 1.0 - smoothstep(0.0, 0.008, abs(r - 1.24));
    float ring2 = 1.0 - smoothstep(0.0, 0.006, abs(r - 1.44));
    float cross_hair = (1.0 - smoothstep(0.0, 0.005, abs(p.x))) + (1.0 - smoothstep(0.0, 0.005, abs(p.y)));
    float guide = clamp((ring1 + ring2 * 0.6 + cross_hair * 0.35) * smoothstep(0.95, 1.25, r) * (1.0 - smoothstep(1.35, 1.75, r)), 0.0, 1.0);
    col += vec3(0.18, 0.14, 0.07) * guide * 0.28;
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

    float op_scale = mix(0.32, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.08;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;
    float turn = (1.0 - open) * 0.5236;
    float a = safe_atan(q.x, q.y) - turn;
    float aa = max(1.5 / max(radius, 1.0), 0.003);

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    vec2 raw_l = mix(vec2(-0.52, 0.85), mouse * 0.72 + vec2(-0.22, 0.78), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    float fade_out = 1.0 - smoothstep(1.36, 1.64, raw_r);

    // 1. Soft architectural drop shadow beneath the gear silhouette
    float d_shadow = raw_r - 1.12;
    float sh = (1.0 - smoothstep(-0.04, 0.34, d_shadow)) * 0.46 * fade_out * vis;
    lay(o, vec3(0.02, 0.025, 0.035), sh);

    // 2. Rotating outer escapement gear wheel (48 machined involute teeth)
    float tick_t = escapement_tick(time, tick_rate);
    float gear_a = a - tick_t * (TAU / 48.0) - (1.0 - open) * 0.85;
    float d_gear = sd_gear_ring(r, gear_a, 1.032, 48.0, 0.068);
    float gear_cov = cover(d_gear) * smoothstep(0.90, 0.93, r);
    if (gear_cov > 0.001) {
        float tooth_slope = sin(gear_a * 48.0);
        vec3 antique_brass = mix(brass * 0.62, brass * 1.08, 0.5 + 0.5 * clamp(tooth_slope * 0.85, -1.0, 1.0));
        vec3 gcol = brush_metal(antique_brass, dir, ldir, r, gear_a, 0.42);
        float root_ao = smoothstep(1.01, 1.06, r);
        gcol *= 0.68 + 0.32 * root_ao;
        float rim_hi = 1.0 - smoothstep(0.0, 0.014, abs(d_gear + 0.006));
        gcol += vec3(0.95, 0.86, 0.62) * rim_hi * 0.25;
        lay(o, gcol, gear_cov * vis);
    }

    // 3. Per-slice protruding astrolabe crown lugs (adapts to any count 2..12)
    float lug_hw = min(0.115, s.width * 0.23);
    float lug_reach = 1.135 + h_pop * 0.045;
    float lug_taper = mix(lug_hw, lug_hw * 0.56, smoothstep(0.98, lug_reach, r));
    float d_lug_a = (abs(s.angle) - lug_taper) * safe_r;
    float d_lug_r = max(0.96 - r, r - lug_reach);
    float d_lug = max(d_lug_a, d_lug_r) - 0.012;
    float lug_cov = cover(d_lug);
    if (lug_cov > 0.001) {
        vec3 lug_base = mix(brass * 0.94, mix(accent, vec3(1.0, 0.92, 0.70), 0.32), h);
        vec3 lug_col = brush_metal(lug_base, dir, ldir, r, a, 0.55);
        float bevel = 1.0 - smoothstep(-0.022, 0.0, d_lug);
        lug_col *= 0.78 + 0.26 * bevel;
        float lug_edge = 1.0 - smoothstep(0.0, 0.012, abs(d_lug + 0.008));
        lug_col += vec3(1.0, 0.93, 0.74) * lug_edge * (0.28 + 0.35 * h);

        // Sighting jewel stud embedded in each crown lug
        vec2 lug_p = vec2(s.angle * 1.07, r - (1.072 + h_pop * 0.022));
        float stud_r = length(lug_p);
        float stud_bezel = cover(stud_r - 0.028);
        float stud_gem = cover(stud_r - 0.017);
        lug_col = mix(lug_col, brass * 0.55, stud_bezel * 0.75);
        vec3 gem_c = mix(jewel * 0.72, mix(jewel, vec3(1.0, 0.75, 0.80), 0.45), h);
        float gem_glint = 1.0 - smoothstep(0.0, 0.010, length(lug_p - vec2(-0.005, 0.005)));
        lug_col = mix(lug_col, gem_c + vec3(1.0, 0.92, 0.94) * gem_glint * 0.7, stud_gem);

        lay(o, lug_col, lug_cov * vis);
    }

    // 4. Recessed skeleton balance wheel chamber (visible inside inner aperture r=0.42..0.52)
    float d_dial_outer = r - 1.028;
    float outer_cov = cover(d_dial_outer);

    // Main blued-steel / burnished-gold slice field (r = 0.42 .. 0.955)
    float d_plate = max(0.415 - r, r - 0.958);
    float plate_cov = cover(d_plate);
    if (plate_cov > 0.001) {
        // Fine guilloche wave texture on the sector dial
        float guil = sin(r * 135.0 + sin(a * max(count, 2.0) * 4.0) * 1.15);
        float radial_grad = smoothstep(0.42, 0.95, r);

        // Unpicked: deep heat-blued steel with high contrast against ivory text
        vec3 steel_base = mix(steel * 0.72, steel * 1.16, 0.35 + 0.45 * radial_grad);
        vec3 steel_lit = brush_metal(steel_base, dir, ldir, r, a, 0.16);
        steel_lit *= 0.95 + 0.05 * guil;

        // Picked: warm burnished champagne-brass plate contrasting strongly with dark text_picked
        vec3 gold_base = mix(brass, vec3(0.97, 0.87, 0.60), 0.48);
        vec3 gold_lit = brush_metal(gold_base, dir, ldir, r, a, 0.36);
        gold_lit *= 0.96 + 0.04 * guil;
        // Ensure bright, uniform high-contrast surface around label_radius = 0.72 when picked
        gold_lit = mix(gold_lit, mix(accent, vec3(0.98, 0.91, 0.70), 0.46), 0.38);

        vec3 plate_col = mix(steel_lit, gold_lit, h);

        // Inner open-skeleton balance wheel & coiled hairspring band (r = 0.42..0.515)
        if (skeleton) {
            float ap_mask = (1.0 - smoothstep(0.500, 0.525, r)) * smoothstep(0.415, 0.432, r);
            if (ap_mask > 0.001) {
                vec3 cavity = vec3(0.035, 0.042, 0.058);
                // Faint crystal backdrop tint inside mechanical aperture
                vec3 bg_ref = backdrop(p * 0.95, 0.08);
                cavity = mix(cavity, bg_ref * 0.14 + vec3(0.03, 0.04, 0.055), 0.25);

                // Oscillating balance wheel rim & spokes
                float osc = 0.65 * sin(time * 4.2);
                float bal_a = a + osc;
                float bal_rim = 1.0 - smoothstep(0.006, 0.006 + aa * 2.0, abs(r - 0.478));
                float bal_spokes = 1.0 - smoothstep(0.010, 0.010 + aa * 2.2, abs(sin(bal_a * 3.0)) * r);
                float wheel_m = clamp(bal_rim + bal_spokes * smoothstep(0.42, 0.48, r) * (1.0 - smoothstep(0.475, 0.49, r)), 0.0, 1.0);

                // Coiled blued hairspring spiral
                float spiral = 1.0 - smoothstep(0.0, 0.007, abs(fract((r - 0.42) * 34.0 + a / TAU + osc * 0.35) - 0.5) * 0.029);
                vec3 spring_col = vec3(0.32, 0.56, 0.88) * spiral * 0.55;
                vec3 bal_col = brush_metal(accent, dir, ldir, r, bal_a, 0.55);

                vec3 mech = cavity + spring_col;
                mech = mix(mech, bal_col, wheel_m * 0.92);

                // Brass aperture lip frame
                float ap_lip = 1.0 - smoothstep(0.003, 0.011, abs(r - 0.514));
                mech = mix(mech, brass * 1.15, ap_lip);

                plate_col = mix(plate_col, mech, ap_mask * (1.0 - h * 0.45));
            }
        }

        // Subtle recessed inner/outer track vignette for 3D depth
        float track_ao = smoothstep(0.42, 0.46, r) * (1.0 - smoothstep(0.91, 0.955, r));
        plate_col *= mix(0.76, 1.0, track_ao);

        // Engraved concentric calibration track at r = 0.895
        float sub_ring = 1.0 - smoothstep(0.002, 0.006, abs(r - 0.895));
        float fine_ticks = smoothstep(0.78, 0.95, cos(a * 60.0)) * smoothstep(0.878, 0.885, r) * (1.0 - smoothstep(0.912, 0.922, r));
        vec3 tick_c = mix(brass * 1.15, vec3(0.24, 0.17, 0.07), h);
        plate_col = mix(plate_col, tick_c, clamp(sub_ring * 0.55 + fine_ticks * 0.72, 0.0, 1.0));

        // Inner glow highlight rim on picked slice
        float edge_ang = 0.5 * s.width - abs(s.angle);
        float edge_dist = edge_ang * safe_r;
        float inner_pick = (1.0 - smoothstep(0.014, 0.048, edge_dist)) * h;
        plate_col += vec3(0.32, 0.24, 0.10) * inner_pick * 0.35;

        lay(o, plate_col, plate_cov * vis);
    }

    // 5. Stepped outer brushed-brass astrolabe bezel (r = 0.945 .. 1.032)
    float d_bezel = max(0.945 - r, r - 1.032);
    float bezel_cov = cover(d_bezel);
    if (bezel_cov > 0.001) {
        vec3 bcol = brush_metal(brass, dir, ldir, r, a, 0.58);
        // Sculpted domed profile across the bezel width
        float u_bez = clamp((r - 0.945) / 0.087, 0.0, 1.0);
        float dome = sin(u_bez * 3.14159265);
        bcol *= 0.70 + 0.42 * dome;
        // Crisp 60-division vernier ticks engraved into bezel
        float major_tick = smoothstep(0.90, 0.98, cos(a * 12.0));
        float minor_tick = smoothstep(0.86, 0.97, cos(a * 60.0));
        float tick_band = smoothstep(0.956, 0.964, r) * (1.0 - smoothstep(1.008, 1.018, r));
        float ticks = clamp(major_tick * 0.9 + minor_tick * 0.55, 0.0, 1.0) * tick_band;
        bcol = mix(bcol, vec3(0.11, 0.09, 0.06), ticks * 0.72);
        // Inner and outer chamfer gleams
        float inner_lip = 1.0 - smoothstep(0.0, 0.009, abs(r - 0.950));
        float outer_lip = 1.0 - smoothstep(0.0, 0.009, abs(r - 1.026));
        bcol += vec3(1.0, 0.95, 0.78) * (inner_lip * 0.38 + outer_lip * 0.28);
        // Highlight outer bezel arc of picked slice
        bcol = mix(bcol, mix(accent, vec3(1.0, 0.95, 0.78), 0.35), h * 0.38);
        lay(o, bcol, bezel_cov * vis);
    }

    // 6. Sculpted brass bridge dividers & jeweled chaton bearings between every slice
    float edge_ang_d = 0.5 * s.width - abs(s.angle);
    float div_dist = edge_ang_d * safe_r;
    float in_span = smoothstep(0.405, 0.425, r) * (1.0 - smoothstep(0.955, 0.985, r));
    if (in_span > 0.001) {
        // Bridge drop shadow on dial
        float div_sh = (1.0 - smoothstep(0.008, 0.028, div_dist)) * in_span;
        lay(o, vec3(0.03, 0.04, 0.06), div_sh * 0.55 * vis);

        // Tapered beveled brass bridge spoke
        float spoke_w = mix(0.015, 0.011, smoothstep(0.42, 0.95, r));
        float spoke_cov = cover(div_dist - spoke_w) * in_span;
        if (spoke_cov > 0.001) {
            float ridge = 1.0 - clamp(div_dist / max(spoke_w, 0.001), 0.0, 1.0);
            vec3 sp_col = brush_metal(mix(brass * 0.85, accent * 1.15, ridge), dir, ldir, r, a, 0.62);
            sp_col += vec3(1.0, 0.94, 0.76) * pow(max(ridge, 0.0001), 3.0) * 0.32;
            lay(o, sp_col, spoke_cov * vis);
        }
    }

    // Signed angular offset across each slice divider so circular jewels & screw slots never fold
    float signed_edge = (s.angle >= 0.0 ? -edge_ang_d : edge_ang_d);

    // Jeweled sapphire/ruby chaton bearings mounted on every divider at r = 0.515
    vec2 chaton_p = vec2(signed_edge * 0.515, r - 0.515);
    float chaton_r = length(chaton_p);
    float chaton_outer = cover(chaton_r - 0.036);
    if (chaton_outer > 0.001) {
        vec3 ch_col = brush_metal(brass * 1.12, dir, ldir, r, a, 0.65);
        float ring_groove = 1.0 - smoothstep(0.0, 0.006, abs(chaton_r - 0.028));
        ch_col = mix(ch_col, vec3(0.18, 0.13, 0.05), ring_groove * 0.65);
        float gem_m = cover(chaton_r - 0.023);
        if (gem_m > 0.001) {
            vec2 gp = chaton_p / 0.023;
            float gr = length(gp);
            vec2 l_loc = vec2(dot(ldir, vec2(dir.y, -dir.x)), dot(ldir, dir));
            float caustic = smoothstep(0.15, 0.85, dot(gp, -l_loc)) * (1.0 - smoothstep(0.55, 1.0, gr));
            float spec_dot = 1.0 - smoothstep(0.0, 0.36, length(gp - l_loc * 0.42));
            vec3 g_core = jewel * (0.42 + 0.58 * (1.0 - gr * 0.6));
            g_core += mix(jewel, vec3(1.0, 0.85, 0.90), 0.55) * caustic * 0.85;
            g_core += vec3(1.0, 0.96, 0.98) * spec_dot * 0.90;
            ch_col = mix(ch_col, g_core, gem_m);
        }
        lay(o, ch_col, chaton_outer * vis);
    }

    // Miniature watchmaker slotted brass screws on outer bezel at each divider (r = 0.988)
    vec2 screw_p = vec2(signed_edge * 0.988, r - 0.988);
    float screw_r = length(screw_p);
    float screw_cov = cover(screw_r - 0.022);
    if (screw_cov > 0.001) {
        vec3 sc_col = mix(vec3(0.78, 0.82, 0.88), brass * 1.25, 0.65);
        float dome_s = sqrt(max(1.0 - clamp(screw_r / 0.022, 0.0, 1.0) * clamp(screw_r / 0.022, 0.0, 1.0), 0.0));
        sc_col *= 0.65 + 0.45 * dome_s;
        float slot = 1.0 - smoothstep(0.002, 0.005, abs(screw_p.x * 0.707 + screw_p.y * 0.707));
        sc_col = mix(sc_col, vec3(0.08, 0.07, 0.06), slot * 0.88);
        lay(o, sc_col, screw_cov * vis);
    }

    // 7. Stepped brass centre bezel & opaque obsidian enameled centre subdial (0.0 .. 0.425)
    float d_hub_bezel = max(0.382 - r, r - 0.426);
    float hub_bez_cov = cover(d_hub_bezel);
    if (hub_bez_cov > 0.001) {
        float u_hb = clamp((r - 0.382) / 0.044, 0.0, 1.0);
        vec3 hb_col = brush_metal(brass * 1.05, dir, ldir, r, a, 0.62);
        hb_col *= 0.72 + 0.40 * sin(u_hb * 3.14159265);
        float hi = 1.0 - smoothstep(0.0, 0.008, abs(r - 0.404));
        hb_col += vec3(1.0, 0.95, 0.80) * hi * 0.28;
        lay(o, hb_col, hub_bez_cov * vis);
    }

    // Progress arc seamlessly integrated into the golden centre bezel collar
    float prog_cov = progress_arc(p, 0.404 * op_scale, 0.018 * op_scale);
    if (prog_cov > 0.001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.96, 0.82), 0.55);
        lay(o, prog_col, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.35 * vis;
    }

    // Opaque deep obsidian subdial core (guarantees crisp text_center on any desktop)
    float core_cov = cover(r - 0.386);
    if (core_cov > 0.001) {
        float rosette = sin(r * 92.0) * sin(a * 16.0);
        vec3 core_col = vec3(0.048, 0.068, 0.102);
        core_col += vec3(0.012, 0.018, 0.028) * (0.5 + 0.5 * rosette);
        // Subtle inner golden hairline ring near bezel edge, well outside centre text
        float hairline = 1.0 - smoothstep(0.002, 0.006, abs(r - 0.358));
        core_col = mix(core_col, brass * 0.75, hairline * 0.55);
        // Subtle radial shadow at edge of subdial
        core_col *= 0.84 + 0.16 * (1.0 - smoothstep(0.28, 0.386, r));
        lay(o, core_col, core_cov * vis);
    }

    // 8. Soft additive golden shimmer around picked slice lug (fades cleanly before r = 1.65)
    float aura = exp(-max(d_lug, 0.0) * 14.0) * h_pop * fade_out * vis;
    o.rgb += mix(accent, vec3(1.0, 0.90, 0.62), 0.35) * aura * 0.24;

    // Gentle crystal specular glance along bezel chamfer
    float glare_band = exp(-abs(dot(q, vec2(0.62, -0.78)) - 0.32) * 10.0) * outer_cov * (1.0 - core_cov);
    o.rgb += vec3(0.95, 0.92, 0.84) * glare_band * 0.045 * vis;

    return o;
}
