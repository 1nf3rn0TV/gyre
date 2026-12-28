float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

float sd_rbox(vec2 p, vec2 b, float r) {
    vec2 d = abs(p) - b + vec2(r);
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

float sd_hex(vec2 p, float r) {
    vec2 q = abs(p);
    return max(q.x * 0.8660254 + q.y * 0.5, q.y) - r;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.059, 0.047, 0.043);
    float vig = 1.0 - smoothstep(0.25, 1.85, r);
    vec3 col = base * (0.72 + 0.36 * vig);
    float soot = fbm(p * 4.5);
    col += vec3(0.024, 0.017, 0.014) * (soot - 0.5);
    // Faint warm boiler-room radiance from lower ashpan
    float under = (1.0 - smoothstep(-1.25, 0.55, p.y)) * (1.0 - smoothstep(0.9, 1.8, r));
    col += vec3(0.18, 0.05, 0.01) * under * 0.35;
    return col;
}

vec3 shade_cast_iron(vec3 base_c, vec2 p_dir, vec2 ldir, float pit_n, float ember_w) {
    float diff = 0.52 + 0.48 * dot(p_dir, ldir);
    float spec = pow(max(dot(p_dir, ldir), 0.0), 6.0);
    // Sand-cast micro-pitted dark iron finish
    vec3 col = base_c * (0.76 + 0.36 * pit_n) * (0.58 + 0.56 * diff);
    col += vec3(0.55, 0.58, 0.64) * spec * 0.24;
    // Warm upward reflection from the firebox grate below
    float under_face = clamp(-p_dir.y * 0.65 + 0.35, 0.0, 1.0);
    col += ember_col * under_face * ember_w * 0.34;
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
    float open_fade = clamp(open, 0.0, 1.0);

    float op_scale = mix(0.32, 1.0, open_fade) + max(open - 1.0, 0.0) * 0.07;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    float turn = (1.0 - open) * 0.6283;
    float a = safe_atan(q.x, q.y) - turn;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float seam_taper = 1.0 - u * u;

    vec2 raw_l = mix(vec2(-0.50, 0.86), mouse * 0.55 + vec2(-0.26, 0.82), mouse_on * 0.45);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, raw_r);
    float t_anim = time * speed;
    float flicker = 0.86 + 0.14 * sin(t_anim * 5.7) * cos(t_anim * 3.1 + 0.6);
    float fb_w = firebox_on ? flicker : 0.0;

    // 1. Firebox radiant underglow & cast wheel drop shadow
    if (firebox_on) {
        vec2 fb_p = p - vec2(0.0, -0.58 * op_scale);
        float fb_rad = exp(-sq(length(fb_p) / 0.92)) * (1.0 - smoothstep(-0.35, 0.38, p.y));
        float fb_aura = fb_rad * 0.52 * fb_w * fade_out * open_fade;
        o.rgb += mix(ember_col, accent, 0.32) * fb_aura;
    }

    // Silhouette components: stepped railway tire + upper crescent counterweight arc + 6-o'clock crankpin boss
    float cw_ang = clamp(dir.y, -1.0, 1.0);
    float cw_swell = smoothstep(0.28, 0.88, cw_ang) * 0.078;
    float d_tire_outer = r - (1.072 + cw_swell);
    // Forged crankpin boss & coupling-rod journal protruding at 6 o'clock (never overlaps label_radius!)
    vec2 cp_pos = vec2(0.0, -1.045);
    vec2 cp_p = q - cp_pos;
    float d_cp_web = sd_rbox(q - vec2(0.0, -0.985), vec2(0.165, 0.135), 0.075);
    float d_cp_boss = length(cp_p) - 0.165;
    float d_crank_outer = min(d_cp_web, d_cp_boss);

    float d_sh = min(length(p - vec2(0.025, -0.05)) - 1.08 * op_scale, d_crank_outer * op_scale + 0.02);
    float sh = (1.0 - smoothstep(-0.04, 0.28, d_sh)) * 0.58 * fade_out * vis;
    lay(o, vec3(0.018, 0.012, 0.010), sh);

    // 2. Puffing pressurized steam wisps billowing from lower steam-chest vents (r = 0.88..1.62)
    float steam_str = clamp(steam_amt, 0.0, 1.5);
    float iron_pit = fbm(q * 11.0);
    if (steam_str > 0.01) {
        // Two symmetrical billowing exhaust plumes rising gently from lower flanks (zero x=0 seam!)
        vec2 st_uv = vec2((abs(p.x) - 0.82) * 1.65 - t_anim * 0.28, (p.y + 0.45) * 1.45 - t_anim * 0.62);
        float st_n = fbm(st_uv);
        float vent_l = exp(-sq(length((p - vec2(-0.96, -0.22)) * vec2(1.1, 0.82)) / 0.56));
        float vent_r = exp(-sq(length((p - vec2(0.96, -0.22)) * vec2(1.1, 0.82)) / 0.56));
        float plume = clamp(vent_l + vent_r, 0.0, 1.0) * smoothstep(0.18, 0.52, abs(p.x)) * smoothstep(0.32, 0.78, st_n);
        float outside_m = smoothstep(0.86, 1.08, raw_r) * fade_out;
        float steam_a = plume * outside_m * 0.44 * steam_str * open_fade;
        if (steam_a > 0.002) {
            // Steam softly lit underneath by the glowing orange firebox
            vec3 steam_c = mix(vec3(0.74, 0.78, 0.82), mix(ember_col, accent, 0.45), (1.0 - smoothstep(-0.65, 0.35, p.y)) * 0.48 * fb_w);
            lay(o, steam_c, steam_a);
        }
    }

    // 3. Recessed Spoke Bays (dark boiler-soot iron backplate warmed by firebox glow, high >11:1 text contrast!)
    float bay_cov = cover(r - 0.935);
    if (bay_cov > 0.001) {
        float lbl_band = exp(-sq((r - 0.67) / 0.135));
        // Dark soot-blackened furnace recess behind the cast-iron spokes
        vec3 bay_dark = vec3(0.068, 0.052, 0.048) * (0.82 + 0.30 * iron_pit);
        // Subtle flickering firebox ember radiance creeping in near bottom and inner edges
        float ember_zone = (1.0 - smoothstep(-0.82, 0.45, q.y)) * smoothstep(0.38, 0.86, r);
        float ember_guard = 1.0 - 0.55 * lbl_band * (1.0 - h);
        bay_dark += ember_col * ember_zone * 0.28 * fb_w * ember_guard;

        // Subtle heat-forged riveted gusset plates along inner rim
        float inner_step = smoothstep(0.85, 0.93, r);
        bay_dark *= 1.0 - 0.35 * inner_step;

        // Picked slice: blazing furnace-damper molten amber-gold bay (>10.5:1 vs dark text_picked)
        if (h > 0.001) {
            float div_ang_b = max(half_w - abs(s.angle), 0.0);
            float div_px_b = div_ang_b * max(r, 0.36);
            float bay_in = smoothstep(0.022, 0.036, div_px_b) * smoothstep(0.41, 0.435, r) * (1.0 - smoothstep(0.87, 0.90, r));
            vec3 molten = mix(accent, vec3(1.0, 0.90, 0.58), 0.45 + 0.24 * lbl_band);
            molten += vec3(0.18, 0.08, 0.02) * (iron_pit - 0.5);
            bay_dark = mix(bay_dark, molten, bay_in * h * 0.96);
        }

        lay(o, bay_dark, bay_cov * vis);
    }

    // 4. Sculptural Cast-Iron Radial Spokes (adapts cleanly to ANY count 2..12!)
    // Placed right along the slice boundaries with authentic cast-iron hub & rim fillets
    float div_ang = max(half_w - abs(s.angle), 0.0);
    float spoke_w = mix(0.038, 0.025, smoothstep(0.42, 0.88, r));
    // Smooth cast-iron fillet flare at hub (r ~ 0.42) and outer rim (r ~ 0.89)
    float hub_fillet = exp(-sq((r - 0.41) / 0.065)) * 0.032;
    float rim_fillet = exp(-sq((r - 0.90) / 0.065)) * 0.036;
    float spoke_half = min(spoke_w + hub_fillet + rim_fillet, half_w * max(r, 0.38) * 0.34);
    float d_spoke = div_ang * safe_r - spoke_half;
    float spoke_mask = cover(d_spoke) * smoothstep(0.38, 0.41, r) * (1.0 - smoothstep(0.91, 0.93, r));
    if (spoke_mask > 0.001) {
        float spoke_arch = clamp(1.0 - (div_ang * safe_r) / max(spoke_half, 0.001), 0.0, 1.0);
        float arch_z = sqrt(max(1.0 - sq(1.0 - spoke_arch), 0.05));
        vec3 sp_col = shade_cast_iron(iron_col * (0.95 + 0.35 * arch_z), dir, ldir, iron_pit, fb_w);
        // Subtle warm forged-iron edge catchlight when adjacent slice is picked
        float edge_hot = (1.0 - smoothstep(0.0, 0.012, abs(d_spoke + 0.005))) * h;
        sp_col += mix(accent, vec3(1.0, 0.92, 0.72), 0.4) * edge_hot * 0.58;
        lay(o, sp_col, spoke_mask * vis);
    }

    // 5. Heavy Cast-Iron Rim, Sculpted Crescent Counterweight Arc & Burnished Steel Railway Tire
    // Crescent counterweight swells inward subtly on the top arc (r = 0.825..0.96, clear of label_radius = 0.67!)
    float cw_in = 0.895 - smoothstep(0.32, 0.90, dir.y) * 0.072;
    float rim_pop = 0.016 * h_pop * seam_taper;
    float d_rim_ring = max(r - (1.072 + cw_swell + rim_pop), cw_in - r);
    float rim_cov = cover(d_rim_ring);
    if (rim_cov > 0.001) {
        // Outer heat-shrunk burnished steel tire tread (r > 0.995) vs cast-iron wheel center & counterweight
        float is_tire = smoothstep(0.985, 1.005, r - cw_swell * 0.65);
        vec3 cast_c = shade_cast_iron(iron_col * 1.04, dir, ldir, iron_pit, fb_w);

        // Crescent counterweight sculpted cast panel groove & rivets along upper arc
        float cw_panel = smoothstep(0.34, 0.44, dir.y) * (1.0 - is_tire);
        float cw_seam = (1.0 - smoothstep(0.0, 0.012, abs(r - (cw_in + 0.022)))) * cw_panel;
        cast_c *= 1.0 - 0.32 * cw_seam;
        cast_c += vec3(0.22, 0.24, 0.28) * cw_panel * 0.14;
        // Cast counterweight lead-pocket bolts along top arc (exact integer 22-period around TAU)
        float cw_a = safe_atan(q.x, q.y);
        float bolt_step = TAU / 22.0;
        float ba = mod(cw_a + bolt_step * 0.5, bolt_step) - bolt_step * 0.5;
        vec2 cwb_p = vec2(sin(ba) * r, cos(ba) * r - (cw_in + 0.068));
        float cwb_cov = cover(length(cwb_p) - 0.022) * smoothstep(0.45, 0.55, dir.y) * (1.0 - is_tire);
        cast_c = mix(cast_c, steel_trim * 0.65, cwb_cov);

        // Gleaming lathe-turned forged steel railway tire & outer wheel flange
        float aniso = abs(dot(dir, vec2(-ldir.y, ldir.x)));
        float tire_sheen = pow(max(1.0 - aniso, 0.0), 3.0);
        float tire_grain = 0.93 + 0.07 * sin(r * 250.0);
        vec3 tire_c = steel_trim * tire_grain * (0.52 + 0.48 * max(dot(dir, ldir), 0.0) + 0.36 * tire_sheen);
        // Outer flange step line at r = 1.042 + cw_swell
        float fl_step = 1.0 - smoothstep(0.0, 0.013, abs(r - (1.040 + cw_swell * 0.85)));
        tire_c *= 1.0 - 0.30 * fl_step;
        tire_c += ember_col * clamp(-dir.y, 0.0, 1.0) * 0.24 * fb_w;

        vec3 f_rim = mix(cast_c, tire_c, is_tire);
        // Hot orange-gold indicator arc on rim edge for picked slice
        float pick_rim = (1.0 - smoothstep(0.0, 0.018, abs(r - (cw_in + 0.010)))) * h * seam_taper;
        f_rim = mix(f_rim, mix(accent, vec3(1.0, 0.94, 0.72), 0.45), pick_rim * 0.92);

        lay(o, f_rim, rim_cov * vis);
    }

    // 6. Protruding Steel Crankpin Boss & Brass Oil-Cup Journal at 6 o'clock
    float crank_cov = cover(d_crank_outer);
    if (crank_cov > 0.001) {
        vec3 cp_col = shade_cast_iron(iron_col * 1.12, dir, ldir, iron_pit, fb_w);
        float cp_r = length(cp_p);
        vec2 cp_dir = cp_p / max(cp_r, 0.0001);
        // Machined forged steel crankpin journal (r < 0.118)
        float pin_m = cover(cp_r - 0.118);
        if (pin_m > 0.001) {
            float p_lit = 0.52 + 0.48 * dot(cp_dir, ldir);
            float p_aniso = pow(max(1.0 - abs(dot(cp_dir, vec2(-ldir.y, ldir.x))), 0.0), 3.0);
            vec3 j_col = steel_trim * (0.58 + 0.52 * p_lit + 0.42 * p_aniso) * (0.94 + 0.06 * sin(cp_r * 240.0));
            // Slotted bronze retaining castle-nut & center grease cap
            float nut_m = cover(sd_hex(cp_p, 0.062));
            vec3 nut_c = vec3(0.76, 0.56, 0.24) * (0.62 + 0.48 * p_lit);
            j_col = mix(j_col, nut_c, nut_m);
            j_col = mix(j_col, vec3(0.12, 0.10, 0.09), cover(cp_r - 0.022));
            cp_col = mix(cp_col, j_col, pin_m);
        }
        float cp_rim = 1.0 - smoothstep(0.0, 0.014, abs(d_crank_outer + 0.007));
        cp_col += steel_trim * cp_rim * 0.35;
        lay(o, cp_col, crank_cov * vis);
    }

    // 7. Heavy Cast-Iron Driving Axle Hub & 6 Recessed Axle-Cap Bolts (0.0..0.42)
    float hub_cov = cover(r - 0.420);
    if (hub_cov > 0.001) {
        // Forged steel outer collar (0.37..0.42) + deep dark gunmetal axle boss face (0.0..0.37)
        float collar = smoothstep(0.362, 0.382, r);
        vec3 face_c = vec3(0.062, 0.062, 0.068) * (0.85 + 0.25 * iron_pit);
        float c_vig = 1.0 - smoothstep(0.0, 0.36, r);
        face_c *= 0.88 + 0.18 * c_vig;
        vec3 col_c = shade_cast_iron(iron_col * 1.22, dir, ldir, iron_pit, fb_w);
        float col_hi = 1.0 - smoothstep(0.0, 0.015, abs(r - 0.398));
        col_c += steel_trim * col_hi * 0.32;
        vec3 hcol = mix(face_c, col_c, collar);

        // 6 hex axle-cap bolts nestled on the hub collar at r = 0.382
        float ha = safe_atan(q.x, q.y);
        float hseg = TAU / 6.0;
        float hba = mod(ha + hseg * 0.5, hseg) - hseg * 0.5;
        vec2 hbp = vec2(sin(hba) * r, cos(hba) * r - 0.382);
        float hb_cov = cover(sd_hex(hbp, 0.020));
        hcol = mix(hcol, steel_trim * 0.78, hb_cov);

        lay(o, hcol, hub_cov * vis);
    }

    // 8. Progress arc (glowing furnace-ember ring around axle hub collar)
    float prog = progress_arc(p, 0.424 * op_scale, 0.024 * op_scale);
    if (prog > 0.001) {
        lay(o, mix(accent, vec3(1.0, 0.94, 0.72), 0.42), prog * vis);
    }

    // 9. Subtle additive forge glow on picked rim
    float forge_bloom = exp(-sq((r - 0.89) / 0.09)) * h * seam_taper * 0.24 * open_fade * fade_out;
    o.rgb += mix(ember_col, accent, 0.6) * forge_bloom;

    return o;
}
