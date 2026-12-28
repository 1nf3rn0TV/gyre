const float OPEN_TURN = 0.7854;
const float TWIST = 0.58;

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

float sd_capsule(vec2 p, vec2 a, vec2 b, float rad) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * h) - rad;
}

float sd_round_box(vec2 p, vec2 b, float r) {
    vec2 d = abs(p) - b;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

vec3 nacre_sheen(float t) {
    return vec3(0.86, 0.88, 0.85) + vec3(0.12, 0.10, 0.14) * cos(TAU * (t + vec3(0.0, 0.34, 0.68)));
}

vec3 brass_env(vec2 dir, vec2 ldir, vec3 base_brass, float polish) {
    float ndl = dot(dir, ldir);
    float spec1 = pow(max(ndl * 0.5 + 0.5, 0.0), 5.0);
    float spec2 = pow(max(abs(dot(dir, vec2(-ldir.y, ldir.x))), 0.0), 7.0);
    float rim_warm = pow(max(1.0 - abs(ndl), 0.0), 2.5);
    vec3 col = base_brass * (0.46 + 0.62 * max(ndl * 0.5 + 0.5, 0.0));
    col += mix(base_brass * 1.45, vec3(1.0, 0.96, 0.82), 0.65) * spec1 * 0.58 * polish;
    col += vec3(0.96, 0.78, 0.42) * spec2 * 0.26 * polish;
    col += vec3(0.65, 0.36, 0.12) * rim_warm * 0.22;
    return col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Deep concert-hall crimson-mahogany velvet case lining
    vec3 base = vec3(0.086, 0.043, 0.051);
    float vig = 1.0 - smoothstep(0.22, 1.95, r);
    float pile = noise(p * 32.0) * 0.55 + noise(p * 74.0) * 0.45;
    vec3 col = base * (0.72 + 0.38 * vig) + vec3(0.018, 0.008, 0.010) * (pile - 0.5);
    float stage_spot = exp(-sq(length(p - vec2(-0.32, 0.48))) * 0.95);
    col += vec3(0.070, 0.044, 0.020) * stage_spot;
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

    // Exact Gyre twisted spiral turn matching [wheel] open_turn = 0.7854 and twist = 0.58
    float turn = (1.0 - open) * OPEN_TURN + TWIST * (raw_r - 0.7);
    float a = safe_atan(q.x, q.y) - (1.0 - open) * OPEN_TURN;
    float a_twist = a - TWIST * (r - 0.7);
    vec2 ang_uv = vec2(cos(a), sin(a));
    vec2 tw_uv = vec2(cos(a_twist), sin(a_twist));
    float aa = max(1.5 / max(radius, 1.0), 0.003);
    float spd = max(speed, 0.0);
    float t_anim = time * spd;
    float polish = clamp(lacquer_shine, 0.2, 1.6);

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float u_slice = abs(s.angle) / max(0.5 * s.width, 0.0001);
    float edge_taper = smoothstep(0.0, 1.0, clamp(1.0 - u_slice, 0.0, 1.0));

    // Aggregate per-valve depression across any count 2..12
    float valve_press0 = 0.0;
    float valve_press1 = 0.0;
    float valve_press2 = 0.0;
    float any_pick = 0.0;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float hi = clamp(heat(float(i)), 0.0, 1.0);
        any_pick = max(any_pick, hi);
        int rem = i - (i / 3) * 3;
        if (rem == 0) {
            valve_press0 = max(valve_press0, hi);
        } else if (rem == 1) {
            valve_press1 = max(valve_press1, hi);
        } else {
            valve_press2 = max(valve_press2, hi);
        }
    }

    vec2 raw_l = mix(vec2(-0.56, 0.82), mouse * 0.70 + vec2(-0.24, 0.70), mouse_on * 0.58);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    // Sculpted asymmetric French horn bell flare protruding smoothly in lower-right quadrant (a ~ 2.15 rad)
    float bell_align = pow(max(0.5 + 0.5 * cos(a - 2.15), 0.0), 4.0);
    float coil_bump = 0.025 * pow(max(0.5 + 0.5 * cos(a + 0.75), 0.0), 3.0);
    float r_bell = 1.035 + bell_align * 0.21 + coil_bump + h_pop * edge_taper * 0.036;

    // 1. Concert case drop shadow under bell, tuning slides, mouthpiece, and valves
    float d_bell = r - r_bell;
    vec2 mp_a = vec2(-0.84, -0.52);
    vec2 mp_b = vec2(-1.17, -0.68);
    float d_mp = sd_capsule(q, mp_a, mp_b, 0.028);
    float d_slide_u = abs(length(q - vec2(0.08, 0.82)) - 0.34) - 0.044;
    float d_slide_mask = 0.85 - q.y;
    float d_slide = max(d_slide_u, d_slide_mask);
    float d_sh = min(min(d_bell, d_mp), d_slide);
    float sh = (1.0 - smoothstep(-0.02, 0.32, d_sh)) * 0.54 * fade_out * vis;
    lay(o, vec3(0.015, 0.007, 0.009), sh);

    // 2. Upper-crest coiled double-horn tuning-slide U-loop & ferrules (protruding cleanly above rim)
    float slide_cov = cover(d_slide);
    if (slide_cov > 0.001) {
        float cyl = clamp(1.0 - (d_slide_u + 0.044) / 0.044, 0.0, 1.0);
        vec3 tube_c = brass_env(dir, ldir, brass_col, polish) * (0.68 + 0.48 * cyl);
        // Nickel-silver tuning slide ferrules
        float fer = 1.0 - smoothstep(0.008, 0.022, abs(q.y - 0.97));
        vec3 nsilver = vec3(0.84, 0.86, 0.89) * (0.76 + 0.34 * dot(dir, ldir));
        tube_c = mix(tube_c, nsilver, fer * 0.86);
        lay(o, tube_c, slide_cov * vis);
    }

    // 3. Curved Brass Leadpipe & Flared Silver Mouthpiece at lower-left (7:30 o'clock)
    vec2 mp_tip = vec2(-1.20, -0.70);
    float d_cup = sd_capsule(q, vec2(-1.11, -0.65), mp_tip, 0.042);
    float d_lead = min(d_mp, d_cup);
    float lead_cov = cover(d_lead);
    if (lead_cov > 0.001) {
        float is_cup = smoothstep(-0.01, 0.01, d_mp - d_cup);
        float cyl = clamp(1.0 - (d_lead + 0.036) / 0.036, 0.0, 1.0);
        vec3 lead_c = brass_env(dir, ldir, brass_col, polish) * (0.72 + 0.42 * cyl);
        vec3 cup_c = vec3(0.88, 0.90, 0.94) * (0.68 + 0.48 * cyl + 0.22 * pow(max(dot(dir, ldir), 0.0), 4.0));
        // Dark hollow mouthpiece cup rim
        float hole_m = cover(length(q - mp_tip) - 0.020);
        cup_c = mix(cup_c, vec3(0.08, 0.06, 0.05), hole_m * 0.88);
        lay(o, mix(lead_c, cup_c, is_cup), lead_cov * vis);
    }

    // 4. Main Coiled Flared Brass Horn Body (r = 0.415 .. r_bell)
    float body_cov = cover(d_bell);
    if (body_cov > 0.001) {
        // Spiraling concentric brass tubing ridges following the twisted horn coils
        float fine_spin = sin(r * 135.0 - a_twist * 2.0) * 0.5 + 0.5;
        float coil_rib = 0.5 + 0.5 * cos(r * 46.0 - a * 2.0);
        // Subtle anisotropic lacquered brass spiral streaks (seamless via tw_uv)
        float sheen_n = noise(tw_uv * 6.0 + vec2(r * 9.0, 1.5));
        float spiral_spec = pow(max(abs(dot(tw_uv, ldir)), 0.0), 4.5);

        // Unpicked slice channel: rich deep burnished antique bronze-brass so luminous text > 11:1 contrast
        vec3 deep_bronze = mix(vec3(0.14, 0.088, 0.034), brass_col * 0.25, 0.45);
        vec3 unpicked_c = deep_bronze * (0.86 + 0.24 * coil_rib + 0.08 * fine_spin);
        unpicked_c += brass_col * spiral_spec * (0.20 + 0.14 * sheen_n) * polish;
        // Keep label_radius = 0.71 cleanly toned for crisp readability on any desktop
        float lab_band = 1.0 - smoothstep(0.05, 0.21, abs(r - 0.71));
        unpicked_c = mix(unpicked_c, deep_bronze * 0.92, lab_band * 0.52);

        // Picked slice: blazing mirror-lacquered sunlit concert gold (high contrast for dark text_picked)
        vec3 lit_gold = mix(accent, vec3(1.0, 0.92, 0.64), 0.48);
        vec3 picked_c = brass_env(dir, ldir, lit_gold, polish * 0.75);
        picked_c = mix(picked_c, mix(accent, vec3(1.0, 0.94, 0.72), 0.56), lab_band * 0.58);
        picked_c *= 0.92 + 0.10 * coil_rib + 0.06 * spiral_spec;
        // Golden harmonic acoustic shimmer pulse traveling outward through the spiral horn
        float horn_wave = sin(r * 24.0 - t_anim * 6.5) * 0.5 + 0.5;
        picked_c += vec3(0.24, 0.19, 0.08) * pow(max(horn_wave, 0.0), 3.0) * clamp(bell_bloom, 0.0, 1.5) * 0.35;

        vec3 horn_c = mix(unpicked_c, picked_c, h);

        // Raised gleaming brass outer coiled tube & flared bell lip (r = 0.91 .. r_bell)
        float outer_tube = smoothstep(0.895, 0.935, r);
        if (outer_tube > 0.001) {
            float u_bell = clamp((r - 0.90) / max(r_bell - 0.90, 0.05), 0.0, 1.0);
            float tube_arch = sin(u_bell * 3.14159265);
            vec3 gleam_brass = brass_env(dir, ldir, mix(brass_col, accent, 0.42 + 0.30 * bell_align), polish);
            gleam_brass *= 0.76 + 0.42 * tube_arch;
            // Engraved nickel-silver kranz garland lip along outer bell flare
            if (garland_on) {
                float kranz = smoothstep(0.68, 0.80, u_bell) * (1.0 - smoothstep(0.93, 0.98, u_bell));
                float scroll = sin(a * 36.0) * cos(u_bell * 28.0);
                vec3 garland_c = vec3(0.84, 0.86, 0.90) * (0.76 + 0.34 * max(dot(dir, ldir) * 0.5 + 0.5, 0.0));
                garland_c *= 0.90 + 0.14 * scroll;
                gleam_brass = mix(gleam_brass, garland_c, kranz * (0.55 + 0.40 * bell_align));
            }
            // Rolled outer bell bead highlight
            float bead_hl = 1.0 - smoothstep(0.0, 0.015, abs(d_bell + 0.010));
            gleam_brass += vec3(1.0, 0.96, 0.84) * bead_hl * 0.48 * polish;
            // Warm glow on hovered slice's bell flare (tapered smoothly at dividers)
            gleam_brass = mix(gleam_brass, mix(accent, vec3(1.0, 0.95, 0.78), 0.50), h * edge_taper * 0.32);
            horn_c = mix(horn_c, gleam_brass, outer_tube);
        }

        // Twisted spiral brass stay-ribs separating slices (adapts cleanly to any count 2..12)
        float edge_d = (0.5 * s.width - abs(s.angle)) * safe_r;
        float rib_body = 1.0 - smoothstep(0.005, 0.016, edge_d);
        float rib_core = 1.0 - smoothstep(0.001, 0.0055, edge_d);
        float rib_sh = 1.0 - smoothstep(0.014, 0.032, edge_d);
        float rib_mask = smoothstep(0.425, 0.455, r) * (1.0 - smoothstep(0.930, 0.946, r));
        horn_c *= 1.0 - rib_sh * rib_mask * 0.38 * (1.0 - h * 0.45);
        vec3 rib_brass = brass_env(dir, ldir, mix(brass_col, accent, 0.48), polish);
        horn_c = mix(horn_c, rib_brass * 0.78, rib_body * rib_mask * 0.92);
        horn_c = mix(horn_c, vec3(1.0, 0.95, 0.78), rib_core * rib_mask * 0.65);

        // Inner tubular collar shadow
        float in_ao = smoothstep(0.415, 0.465, r);
        horn_c *= mix(0.66, 1.0, in_ao);

        lay(o, horn_c, body_cov * vis);
    }

    // 5. Three Mother-of-Pearl Rotary Valve Keys & Linkage Cluster on Left Rim (9:00..10:30 o'clock)
    if (valves_on) {
        // Curved nickel-silver valve guard bracket behind the 3 keys
        vec2 br_p = rot2(q, 1.42) - vec2(0.0, 1.07);
        float d_bar = sd_round_box(br_p, vec2(0.28, 0.040), 0.022);
        float bar_cov = cover(d_bar);
        if (bar_cov > 0.001) {
            vec3 bar_c = vec3(0.74, 0.77, 0.82) * (0.72 + 0.36 * dot(dir, ldir));
            lay(o, bar_c, bar_cov * vis);
        }

        // 3 oval mother-of-pearl spatula touchpieces that depress inward when their valve group is hovered
        for (int i = 0; i < 3; i++) {
            float fi = float(i);
            float v_ang = -1.78 + fi * 0.31;
            float v_press = (i == 0) ? valve_press0 : ((i == 1) ? valve_press1 : valve_press2);
            float v_rad = 1.115 - v_press * 0.036;
            vec2 v_pos = vec2(sin(v_ang), cos(v_ang)) * v_rad;
            vec2 v_stem_in = vec2(sin(v_ang), cos(v_ang)) * 0.95;

            // Nickel-silver spatula lever stem
            float d_stem = sd_capsule(q, v_stem_in, v_pos, 0.017);
            float stem_cov = cover(d_stem);
            if (stem_cov > 0.001) {
                vec3 st_c = vec3(0.80, 0.83, 0.88) * (0.72 + 0.36 * dot(dir, ldir));
                lay(o, st_c, stem_cov * vis);
            }

            // Sculpted mother-of-pearl key button in brass/silver bezel
            vec2 vp = rot2(q - v_pos, v_ang);
            float d_bez = length(vp * vec2(1.0, 1.32)) - 0.088;
            float bez_cov = cover(d_bez);
            if (bez_cov > 0.001) {
                vec3 bez_c = brass_env(dir, ldir, mix(brass_col, accent, 0.45), polish);
                // Luminous iridescent mother-of-pearl cabochon insert
                float d_mop = length(vp * vec2(1.0, 1.32)) - 0.068;
                float mop_cov = cover(d_mop);
                if (mop_cov > 0.001) {
                    float dome = sqrt(max(1.0 - sq(length(vp * vec2(1.0, 1.32)) / 0.068), 0.0));
                    float pn = noise(vp * 24.0 + vec2(fi * 3.1, dot(dir, ldir) * 1.8));
                    vec3 mop = nacre_sheen(pn * 0.65 + dot(vp * 6.0, ldir) + fi * 0.23 + t_anim * 0.04);
                    mop *= 0.72 + 0.36 * dome;
                    vec2 vp_dir = vp / max(length(vp), 0.0001);
                    float spec_p = pow(max(dot(vp_dir, ldir) * 0.5 + 0.5, 0.0), 8.0);
                    mop += vec3(1.0, 0.98, 0.94) * spec_p * 0.35;
                    mop = mix(mop, mix(accent, vec3(1.0, 0.97, 0.86), 0.55), v_press * 0.45);
                    bez_c = mix(bez_c, mop, mop_cov);
                }
                lay(o, bez_c, bez_cov * vis);
                if (v_press > 0.01) {
                    o.rgb += accent * bez_cov * v_press * 0.22 * open_glow * fade_out;
                }
            }
        }
    }

    // 6. Central Rotary Valve Rotor Bezel & Deep Acoustic Bell Throat (0.0 .. 0.435)
    float bezel_cov = cover(max(0.390 - r, r - 0.436));
    if (bezel_cov > 0.001) {
        vec3 bcol = brass_env(dir, ldir, mix(brass_col, accent, 0.45), polish);
        // Fine engraved rotor cap tick grooves around inner brass bezel
        float eng = 0.90 + 0.10 * cos(a * 36.0);
        bcol *= eng;
        lay(o, bcol, bezel_cov * vis);
    }

    // Molten brass progress arc nestled in the rotor bezel channel
    float prog_cov = progress_arc(p, 0.414 * op_scale, 0.018 * op_scale);
    if (prog_cov > 0.001) {
        vec3 pcol = mix(accent, vec3(1.0, 0.96, 0.82), 0.55);
        lay(o, pcol, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.38 * open_glow * fade_out;
    }

    // Solid dark velvet-lined acoustic bell throat (0.0 .. 0.394) - high contrast for text_center
    float core_cov = cover(r - 0.394);
    if (core_cov > 0.001) {
        float vel = noise(q * 42.0);
        vec3 throat = velvet_col * 0.46 * (0.90 + 0.16 * vel);
        // Subtle concentric spun-brass reflection ring near outer edge (clear of central text)
        float inner_ring = 1.0 - smoothstep(0.0, aa * 1.6, abs(r - 0.362));
        throat = mix(throat, accent * 0.78, inner_ring * 0.62);
        // Depth vignette toward rim
        throat *= 0.82 + 0.18 * (1.0 - smoothstep(0.24, 0.394, r));
        lay(o, throat, core_cov * vis);
    }

    // 7. Subtle warm golden brass resonance halo flaring softly off the lower-right bell mouth on hover
    if (bell_bloom > 0.01 && any_pick > 0.01) {
        float bell_halo = exp(-max(d_bell, 0.0) * 5.2) * (0.28 + 0.72 * bell_align) * smoothstep(0.85, 1.05, r);
        float pulse = 0.78 + 0.22 * sin(t_anim * 5.2 - r * 12.0);
        o.rgb += mix(accent, vec3(1.0, 0.86, 0.48), 0.45) * bell_halo * any_pick * pulse * clamp(bell_bloom, 0.0, 1.5) * 0.26 * open_glow * fade_out;
    }

    return o;
}
