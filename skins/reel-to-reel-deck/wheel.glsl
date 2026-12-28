const float OPEN_TURN = 0.6283;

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

// Signed distance to the 3 canonical radial NAB flange spoke cutouts (negative inside cutout)
float sd_nab_cutout(float r, float a_reel) {
    float sector = TAU / 3.0;
    float a3 = mod(a_reel + 0.5 * sector, sector) - 0.5 * sector;
    // Authentic rounded trapezoidal NAB cutout between r = 0.495 and r = 0.905
    float half_ang = mix(0.46, 0.54, clamp((r - 0.50) / 0.40, 0.0, 1.0));
    float d_ang = (abs(a3) - half_ang) * max(r, 0.45);
    float d_rad = max(0.505 - r, r - 0.895);
    vec2 d = vec2(d_ang, d_rad);
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - 0.036;
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Matte studio rack brushed slate-black face
    vec3 base = vec3(0.067, 0.075, 0.090);
    float vig = 1.0 - smoothstep(0.24, 1.92, r);
    float brush = noise(vec2(p.x * 6.0, p.y * 92.0));
    vec3 col = base * (0.74 + 0.34 * vig) + vec3(0.011, 0.013, 0.016) * (brush - 0.5);
    float lamp = exp(-sq(length(p - vec2(0.0, 0.55))) * 0.95);
    col += vec3(0.038, 0.028, 0.012) * lamp;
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
    float op_scale = mix(0.30, 1.0, open_glow) + max(open - 1.0, 0.0) * 0.07;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    float turn = (1.0 - open) * OPEN_TURN;
    float a = safe_atan(q.x, q.y) - turn;
    float aa = max(1.5 / max(radius, 1.0), 0.003);
    float spd = max(speed, 0.0);
    float t_anim = time * spd;
    float spin = t_anim * clamp(reel_spin, 0.0, 2.5) * 0.62;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float u_slice = abs(s.angle) / max(0.5 * s.width, 0.0001);
    float edge_taper = smoothstep(0.0, 1.0, clamp(1.0 - u_slice, 0.0, 1.0));

    // Aggregate picked activity across any count 2..12 for deck REC tally LED & VU activity
    float any_pick = 0.0;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        any_pick = max(any_pick, clamp(heat(float(i)), 0.0, 1.0));
    }

    vec2 raw_l = mix(vec2(-0.52, 0.85), mouse * 0.68 + vec2(-0.22, 0.72), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    // 1. Studio deck drop shadow under reel, rollers, and magnetic headblock
    float r_reel = 1.045 + h_pop * edge_taper * 0.026;
    float d_reel = r - r_reel;
    float d_hb = sd_round_box(q - vec2(0.0, -1.115), vec2(0.46, 0.095), 0.032);
    float d_rol_l = length(q - vec2(-0.88, -0.78)) - 0.135;
    float d_rol_r = length(q - vec2(0.88, -0.78)) - 0.135;
    float d_sh_all = deck_heads ? min(min(d_reel, d_hb), min(d_rol_l, d_rol_r)) : d_reel;
    float sh = (1.0 - smoothstep(-0.02, 0.30, d_sh_all)) * 0.52 * fade_out * vis;
    lay(o, vec3(0.012, 0.013, 0.017), sh);

    // 2. Magnetic tape path ribbon, stainless tension rollers, and 3-head studio bridge at bottom
    if (deck_heads) {
        // Glossy 1/4-inch magnetic oxide tape running off reel onto tension rollers & across headblock
        float d_tape1 = sd_capsule(q, vec2(-0.98, -0.26), vec2(-0.96, -0.82), 0.014);
        float d_tape2 = sd_capsule(q, vec2(-0.86, -0.89), vec2(-0.36, -1.04), 0.014);
        float d_tape3 = sd_capsule(q, vec2(0.36, -1.04), vec2(0.86, -0.89), 0.014);
        float d_tape4 = sd_capsule(q, vec2(0.96, -0.82), vec2(0.98, -0.26), 0.014);
        float d_tape_path = min(min(d_tape1, d_tape2), min(d_tape3, d_tape4));
        float tp_cov = cover(d_tape_path);
        if (tp_cov > 0.001) {
            float sheen_t = 0.75 + 0.35 * sin((q.x + q.y) * 28.0 + t_anim * 12.0 * clamp(reel_spin, 0.0, 2.5));
            vec3 tc = tape_col * 1.45 * sheen_t + vec3(0.08, 0.05, 0.03) * max(dot(dir, ldir), 0.0);
            lay(o, tc, tp_cov * vis);
        }

        // Left & right machined stainless-steel tape tension rollers
        for (int i = 0; i < 2; i++) {
            float side = (i == 0) ? -1.0 : 1.0;
            vec2 rp = q - vec2(side * 0.88, -0.78);
            float rr = length(rp);
            float rol_cov = cover(rr - 0.130);
            if (rol_cov > 0.001) {
                vec2 r_rot = rot2(rp, spin * 2.2 * side);
                vec2 rdir = rp / max(rr, 0.0001);
                // Rubber pinch tire + concentric brushed aluminum cap
                vec3 rc = mix(vec3(0.76, 0.79, 0.84), vec3(0.14, 0.15, 0.18), smoothstep(0.072, 0.084, rr) * (1.0 - smoothstep(0.112, 0.122, rr)));
                rc *= 0.72 + 0.36 * dot(rdir, ldir);
                float slot = cover(max(abs(r_rot.x) - 0.009, abs(r_rot.y) - 0.036));
                rc = mix(rc, vec3(0.18, 0.20, 0.24), slot * 0.85);
                lay(o, rc, rol_cov * vis);
            }
        }

        // Brushed aluminum 3-head studio bridge (Erase / Record / Repro heads + tally LED)
        float hb_cov = cover(d_hb);
        if (hb_cov > 0.001) {
            vec2 hp = q - vec2(0.0, -1.115);
            float h_brush = noise(vec2(hp.x * 10.0, hp.y * 120.0));
            vec3 hcol = mix(flange_col * 1.35, vec3(0.58, 0.62, 0.68), 0.42) * (0.82 + 0.24 * dot(dir, ldir));
            hcol += vec3(0.04, 0.04, 0.05) * (h_brush - 0.5);
            // Three recessed chrome permalloy magnetic head stacks with vertical head-gap slits
            for (int i = 0; i < 3; i++) {
                float hx = -0.22 + float(i) * 0.22;
                float d_hd = sd_round_box(hp - vec2(hx, 0.025), vec2(0.064, 0.034), 0.012);
                float hd_m = cover(d_hd);
                float gap = 1.0 - smoothstep(0.002, 0.006, abs(hp.x - hx));
                vec3 chrome = vec3(0.82, 0.85, 0.90) * (0.76 + 0.34 * (1.0 - abs(hp.x - hx) * 10.0));
                chrome = mix(chrome, vec3(0.12, 0.13, 0.15), gap * 0.90);
                hcol = mix(hcol, chrome, hd_m * 0.94);
            }
            // Glowing crimson REC / PLAY studio tally jewel lamp
            float led_d = length(hp - vec2(0.365, -0.020));
            float led_m = cover(led_d - 0.022);
            float led_pulse = 0.68 + 0.32 * sin(t_anim * 5.0) * (0.35 + 0.65 * any_pick);
            vec3 led_c = mix(vu_red * 0.65, mix(vu_red, vec3(1.0, 0.78, 0.55), 0.45), (0.45 + 0.55 * any_pick) * led_pulse);
            hcol = mix(hcol, led_c, led_m);
            float hb_rim = 1.0 - smoothstep(0.0, 0.010, abs(d_hb + 0.005));
            hcol += vec3(0.75, 0.79, 0.86) * hb_rim * 0.34;
            lay(o, hcol, hb_cov * vis);
            o.rgb += vu_red * exp(-led_d * 24.0) * (0.28 + 0.55 * any_pick) * 0.35 * open_glow * fade_out;
        }
    }

    // 3. 10.5-inch NAB Anodized Aluminum Reel Flange & Wound Magnetic Tape Pack (r = 0.41..r_reel)
    float reel_cov = cover(d_reel);
    if (reel_cov > 0.001) {
        float a_reel = a + spin;
        float d_cut = sd_nab_cutout(r, a_reel);
        float in_cut = cover(d_cut);
        // Offset shadow cast by elevated aluminum flange onto recessed magnetic tape pack
        vec2 q_sh = q - ldir * 0.024;
        float a_sh = safe_atan(q_sh.x, q_sh.y) - turn + spin;
        float d_cut_sh = sd_nab_cutout(length(q_sh), a_sh);
        float cut_ao = smoothstep(-0.042, 0.004, d_cut_sh);

        // Layer A: Recessed wound dark ferric-oxide magnetic tape pack (visible inside the 3 NAB cutouts)
        float tape_wind = sin(r * 260.0 + sin(a_reel * 3.0) * 0.5) * 0.5 + 0.5;
        float tape_step = sin(r * 68.0) * 0.5 + 0.5;
        float tape_aniso = pow(max(abs(dot(dir, ldir)), 0.0), 6.0);
        vec3 pack_c = tape_col * (0.72 + 0.26 * tape_wind + 0.10 * tape_step);
        pack_c += vec3(0.24, 0.15, 0.09) * tape_aniso * (0.28 + 0.22 * tape_wind);
        // Slight brass/copper oxide leader band near inner reel hub
        float leader = smoothstep(0.495, 0.535, r) * (1.0 - smoothstep(0.550, 0.575, r));
        pack_c = mix(pack_c, vec3(0.32, 0.20, 0.11), leader * 0.55);
        pack_c *= 1.0 - cut_ao * 0.55;

        // Layer B: Elevated dark-anodized brushed aluminum NAB flange with spun radial anisotropy
        float spun_lobe = pow(max(abs(dot(dir, rot2(ldir, 0.25))), 0.0), 5.5);
        float spun_grain = sin(r * 310.0) * 0.5 + 0.5;
        vec3 al_c = flange_col * (0.78 + 0.22 * (0.5 + 0.5 * dot(dir, ldir)) + 0.08 * spun_grain);
        al_c += vec3(0.20, 0.23, 0.28) * spun_lobe * 0.45;
        // Subtle 3-spoke structural stiffening rib embossing between cutouts
        float a_spoke = mod(a_reel + TAU / 3.0, TAU / 3.0) - TAU / 6.0;
        float rib_line = 1.0 - smoothstep(0.004, 0.015, abs(a_spoke * safe_r));
        al_c += vec3(0.16, 0.18, 0.22) * rib_line * smoothstep(0.48, 0.54, r) * (1.0 - smoothstep(0.90, 0.94, r)) * 0.35;

        // Combine elevated flange and recessed tape pack cleanly
        vec3 unpicked_c = mix(al_c, pack_c, in_cut);

        // Razor-bright diamond-cut silver machined chamfer outlining the 3 NAB spoke cutouts!
        float cut_bevel = 1.0 - smoothstep(0.0, 0.013, abs(d_cut));
        float cut_spec = 0.55 + 0.45 * dot(dir, ldir);
        unpicked_c = mix(unpicked_c, vec3(0.84, 0.87, 0.92) * cut_spec, cut_bevel * 0.85);

        // Outer machined silver aluminum flange lip (r = 0.955 .. r_reel)
        float outer_lip = smoothstep(0.950, 0.968, r);
        if (outer_lip > 0.001) {
            vec3 silver_rim = vec3(0.68, 0.72, 0.78) * (0.68 + 0.36 * dot(dir, ldir) + 0.24 * spun_lobe);
            float rim_step = 1.0 - smoothstep(0.0, 0.012, abs(r - 0.972));
            silver_rim *= 1.0 - rim_step * 0.28;
            // Precision perimeter reel balance notches rotating with reel
            float notch = smoothstep(0.95, 0.99, cos(a_reel * 24.0)) * smoothstep(0.995, 1.020, r);
            silver_rim = mix(silver_rim, vec3(0.18, 0.20, 0.24), notch * 0.55);
            unpicked_c = mix(unpicked_c, silver_rim, outer_lip);
        }

        // Layer C: Picked slice - Warm Backlit Analog VU-Meter Scale & Sweeping Needle!
        vec3 vu_col = vec3(0.0);
        if (h > 0.001) {
            // Warm incandescent cream-amber VU meter dial face (high contrast for dark text_picked)
            float bulb = 1.0 - smoothstep(0.0, 0.38, length(vec2(s.angle * 0.72, r - 0.68)));
            vec3 vu_face = mix(accent, vec3(1.0, 0.94, 0.78), 0.56 + 0.16 * bulb);
            // Keep NAB cutout relief subtly ghosted underneath backlit glass
            vu_face *= mix(0.94, 1.0, 1.0 - in_cut * 0.45);
            vu_face *= 0.95 + 0.05 * spun_grain;

            // Arced VU-meter scale band near outer rim (r = 0.83 .. 0.94, clear of label_radius = 0.71!)
            float u_vu = clamp((s.angle / max(0.5 * s.width, 0.0001)) * 0.5 + 0.5, 0.0, 1.0);
            float red_zone = smoothstep(0.68, 0.72, u_vu);
            vec3 ink_vu = mix(vec3(0.14, 0.09, 0.05), vu_red, red_zone);

            float arc_line = 1.0 - smoothstep(0.002, 0.007, abs(r - 0.872));
            float red_bar = (1.0 - smoothstep(0.004, 0.012, abs(r - 0.876))) * red_zone;
            float tick_phase = abs(fract(u_vu * 10.0) - 0.5) * 2.0;
            float tick_w = 1.0 - smoothstep(0.76, 0.92, 1.0 - tick_phase);
            float tick_m = tick_w * smoothstep(0.870, 0.878, r) * (1.0 - smoothstep(0.916, 0.926, r));
            float scale_mask = smoothstep(0.06, 0.12, u_vu) * (1.0 - smoothstep(0.88, 0.94, u_vu));
            vu_face = mix(vu_face, ink_vu, clamp(arc_line * 0.72 + red_bar * 0.88 + tick_m * 0.82, 0.0, 1.0) * scale_mask);

            // Live responsive analog VU-meter needle sweeping from inner pivot (r = 0.44) toward scale
            float audio_sig = 0.58 + 0.24 * sin(t_anim * 7.8 + s.id * 1.7) + 0.14 * sin(t_anim * 19.3) * clamp(vu_bounce, 0.0, 1.6);
            float m_boost = mouse_on * 0.16 * sin(dot(mouse, vec2(4.5, 3.2)) + t_anim * 4.0);
            float needle_u = clamp(audio_sig + m_boost, 0.14, 0.90);
            float needle_ang = (needle_u * 2.0 - 1.0) * 0.44 * s.width;
            float d_needle = abs(s.angle - needle_ang) * safe_r;
            // Fade needle softly right behind text at label_radius = 0.71 so picked text stays 100% razor-sharp!
            float needle_text_clear = smoothstep(0.05, 0.13, abs(r - 0.71));
            float needle_r_mask = smoothstep(0.45, 0.48, r) * (1.0 - smoothstep(0.91, 0.93, r));
            float needle_m = (1.0 - smoothstep(0.0025, 0.0075, d_needle)) * needle_r_mask * (0.28 + 0.72 * needle_text_clear);
            vu_face = mix(vu_face, vec3(0.10, 0.06, 0.04), needle_m * 0.92);

            // Crisp brushed silver frame rim on outer lip of hovered VU slice
            vu_face = mix(vu_face, mix(accent, vec3(1.0, 0.95, 0.82), 0.45), outer_lip * 0.65);
            vu_col = vu_face;
        }

        // Taper outer silver rim highlight cleanly to 0 at dividers beyond div_mask
        float h_reel = h * mix(1.0, edge_taper, outer_lip);
        vec3 fcol = mix(unpicked_c, vu_col, h_reel);

        // Clean precision radial slice divider grooves (adapts cleanly to any count 2..12)
        float edge_d = (0.5 * s.width - abs(s.angle)) * safe_r;
        float div_line = 1.0 - smoothstep(0.002, 0.008, edge_d);
        float div_trough = 1.0 - smoothstep(0.008, 0.020, edge_d);
        float div_mask = smoothstep(0.42, 0.45, r) * (1.0 - smoothstep(0.958, 0.972, r));
        fcol *= 1.0 - div_trough * div_mask * 0.42 * (1.0 - h_reel * 0.45);
        fcol = mix(fcol, vec3(0.52, 0.56, 0.64), div_line * div_mask * 0.84);

        lay(o, fcol, reel_cov * vis);

        // Warm incandescent VU-meter glass bloom around picked slice (tapered at dividers)
        if (h > 0.01) {
            float vu_glow = smoothstep(0.46, 0.68, r) * (1.0 - smoothstep(0.92, 1.05, r));
            o.rgb += accent * h * edge_taper * vu_glow * 0.14 * open_glow * fade_out;
        }
    }

    // 4. Precision 3-Prong NAB Locking Hub Adapter & Matte Center Core (0.0 .. 0.435)
    float hub_ring = cover(max(0.388 - r, r - 0.436));
    if (hub_ring > 0.001) {
        float a_hub = a + spin;
        vec3 h_metal = vec3(0.72, 0.76, 0.82) * (0.72 + 0.34 * dot(dir, ldir));
        // 3 authentic NAB hub drive-key slots rotating cleanly with reel
        float a3_h = mod(a_hub + TAU / 6.0, TAU / 3.0) - TAU / 6.0;
        float key_d = max(abs(a3_h) * safe_r - 0.024, max(0.394 - r, r - 0.432));
        float key_m = cover(key_d);
        h_metal = mix(h_metal, vec3(0.11, 0.12, 0.15), key_m * 0.90);
        lay(o, h_metal, hub_ring * vis);
    }

    // Glowing amber/redline progress arc embedded into NAB collar
    float prog_cov = progress_arc(p, 0.412 * op_scale, 0.017 * op_scale);
    if (prog_cov > 0.001) {
        vec3 pcol = mix(accent, vu_red, smoothstep(0.72, 0.95, progress));
        lay(o, mix(pcol, vec3(1.0, 0.94, 0.78), 0.38), prog_cov * vis);
        o.rgb += pcol * prog_cov * 0.42 * open_glow * fade_out;
    }

    // Solid anodized black NAB center clamp cap (0.0 .. 0.392) - ultra-crisp contrast for text_center
    float core_cov = cover(r - 0.392);
    if (core_cov > 0.001) {
        float knurl = sin(r * 180.0) * 0.5 + 0.5;
        vec3 cap = vec3(0.072, 0.078, 0.092) * (0.92 + 0.10 * knurl);
        // Subtle brushed aluminum studio trim ring near perimeter (keeps center 0.0..0.34 clean)
        float trim1 = 1.0 - smoothstep(0.0, aa * 1.6, abs(r - 0.364));
        float trim2 = 1.0 - smoothstep(0.0, aa * 1.4, abs(r - 0.342));
        cap = mix(cap, vec3(0.72, 0.76, 0.82), trim1 * 0.62);
        cap = mix(cap, accent * 0.85, trim2 * 0.42);
        cap *= 0.86 + 0.14 * (1.0 - smoothstep(0.26, 0.392, r));
        lay(o, cap, core_cov * vis);
    }

    return o;
}
