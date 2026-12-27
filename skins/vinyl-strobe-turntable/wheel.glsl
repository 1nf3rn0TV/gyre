float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

float sd_capsule(vec2 p, vec2 a, vec2 b, float rad) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float denom = max(dot(ba, ba), 0.00001);
    float h = clamp(dot(pa, ba) / denom, 0.0, 1.0);
    return length(pa - ba * h) - rad;
}

float sd_round_box(vec2 p, vec2 b, float r) {
    vec2 d = abs(p) - b;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

vec3 rainbow_spectrum(float t) {
    return 0.5 + 0.5 * cos(TAU * (t + vec3(0.0, 0.33, 0.67)));
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.071, 0.075, 0.094);
    float vig = 1.0 - smoothstep(0.25, 1.9, r);
    vec3 col = base * (0.72 + 0.36 * vig);
    // Fine horizontal brushed audiophile aluminum plinth grain
    float grain = noise(vec2(p.x * 5.0, p.y * 85.0));
    col += vec3(0.012, 0.013, 0.016) * (grain - 0.5);
    float ring_sub = 1.0 - smoothstep(0.0, 0.008, abs(r - 1.24));
    col += vec3(0.10, 0.11, 0.14) * ring_sub * 0.35;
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
    float turn = (1.0 - open) * 0.6283;
    float a = safe_atan(q.x, q.y) - turn;
    float aa = max(1.5 / max(radius, 1.0), 0.003);
    float cnt = max(count, 2.0);

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    vec2 raw_l = mix(vec2(-0.58, 0.81), mouse * 0.72 + vec2(-0.28, 0.74), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);
    float fade_out = 1.0 - smoothstep(1.38, 1.64, raw_r);

    // 33.3 RPM platter rotation phase
    float spin = time * 1.05;

    // Compute smooth picked-slice direction vector across any count 2..12 for tonearm swing
    vec2 pick_vec = vec2(0.0);
    float pick_sum = 0.0;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float fi = float(i);
        float hi = max(heat(fi), 0.0);
        float sa = (fi / cnt) * TAU + turn;
        pick_vec += vec2(sin(sa), cos(sa)) * hi;
        pick_sum += hi;
    }
    float has_pick = smoothstep(0.02, 0.35, pick_sum);
    vec2 pick_dir = length(pick_vec) > 0.001 ? (pick_vec / max(length(pick_vec), 0.001)) : vec2(0.707, 0.707);

    // 1. Platter drop shadow
    float d_platter = r - 1.095;
    float sh = (1.0 - smoothstep(-0.02, 0.32, d_platter)) * 0.52 * fade_out * vis;
    lay(o, vec3(0.015, 0.016, 0.022), sh);

    // 2. Neon pitch-strobe prism lamp housing at lower-left platter rim (angle = -2.25 rad)
    vec2 lp = rot2(q, -2.25) - vec2(0.0, 1.125);
    float d_lamp = sd_round_box(lp, vec2(0.075, 0.055), 0.018);
    float lamp_cov = cover(d_lamp);
    if (lamp_cov > 0.001) {
        vec3 housing = vec3(0.14, 0.15, 0.18) * (0.72 + 0.35 * dot(dir, ldir));
        float lens = cover(sd_round_box(lp - vec2(0.0, -0.028), vec2(0.048, 0.016), 0.008));
        float strobe_flicker = 0.90 + 0.10 * sin(time * 36.0);
        vec3 glow_c = mix(strobe_col, vec3(1.0, 0.82, 0.55), 0.38) * strobe_flicker;
        housing = mix(housing, glow_c, lens);
        float lh = 1.0 - smoothstep(0.0, 0.010, abs(d_lamp + 0.006));
        housing += vec3(0.45, 0.48, 0.54) * lh * 0.35;
        lay(o, housing, lamp_cov * vis);
    }

    // 3. Cast aluminum beveled strobe turntable platter rim (r = 0.960 .. 1.095)
    float rim_cov = cover(max(0.958 - r, r - 1.095));
    if (rim_cov > 0.001) {
        float u_rim = clamp((r - 0.958) / 0.137, 0.0, 1.0);
        // Dark gunmetal strobe skirt framed by machined silver aluminum lips
        vec3 rim_base = mix(vec3(0.54, 0.57, 0.62), vec3(0.11, 0.12, 0.15), smoothstep(0.08, 0.22, u_rim) * (1.0 - smoothstep(0.84, 0.94, u_rim)));
        float aniso_r = pow(max(1.0 - abs(dot(dir, vec2(-ldir.y, ldir.x))), 0.0001), 3.0);
        vec3 rcol = rim_base * (0.68 + 0.36 * dot(dir, ldir)) + vec3(0.55, 0.58, 0.65) * aniso_r * 0.25;

        // 3 staggered concentric rows of precision pitch-strobe dots rotating with platter
        float a_rot = a + spin * 0.65;
        // Center large strobe dots (36 around platter)
        float cell_m = mod(a_rot * 36.0 / TAU + 0.5, 1.0) - 0.5;
        vec2 dot_m = vec2(cell_m * (TAU / 36.0) * 1.028, r - 1.028);
        float d_mid = cover(length(dot_m) - 0.017);
        // Inner and outer fine strobe dots (72 around platter, offset by half step)
        float cell_s = mod(a_rot * 72.0 / TAU, 1.0) - 0.5;
        vec2 dot_in = vec2(cell_s * (TAU / 72.0) * 0.996, r - 0.996);
        vec2 dot_out = vec2(cell_s * (TAU / 72.0) * 1.058, r - 1.058);
        float d_fine = max(cover(length(dot_in) - 0.0095), cover(length(dot_out) - 0.0095));
        float dots = max(d_mid, d_fine);

        // Warm neon strobe lamp pool illuminating nearby chrome dots near angle = -2.25
        float lamp_pos_d = length(q - vec2(sin(-2.25), cos(-2.25)) * 1.06);
        float strobe_pool = exp(-lamp_pos_d * 3.8);
        vec3 dot_col = mix(vec3(0.76, 0.80, 0.86), mix(strobe_col, vec3(1.0, 0.84, 0.60), 0.42), strobe_pool * 0.85);
        dot_col = mix(dot_col, mix(accent, vec3(1.0, 0.96, 0.86), 0.38), h * 0.65);
        rcol = mix(rcol, dot_col, dots * 0.92);
        rcol += strobe_col * strobe_pool * 0.22;

        // Machined silver chamfers at inner and outer platter steps
        float lip_in = 1.0 - smoothstep(0.0, 0.009, abs(r - 0.964));
        float lip_out = 1.0 - smoothstep(0.0, 0.010, abs(r - 1.088));
        rcol += vec3(0.90, 0.93, 0.98) * (lip_in * 0.40 + lip_out * 0.35);

        // Picked slice arc highlight along the inner machined aluminum bezel
        float pick_rim = (1.0 - smoothstep(0.0, 0.020, abs(r - 0.972))) * h;
        rcol = mix(rcol, mix(accent, vec3(1.0, 0.96, 0.85), 0.45), pick_rim * 0.85);

        lay(o, rcol, rim_cov * vis);
    }

    // 4. 180g Micro-grooved iridescent black vinyl record (r = 0.41..0.962)
    float vinyl_cov = cover(max(0.405 - r, r - 0.962));
    if (vinyl_cov > 0.001) {
        float gd = max(groove_dens, 0.3);
        // Fine concentric micro-grooves + rotating subtle vinyl spiral modulation
        float g1 = sin(r * 235.0 * gd - a * 1.0 - spin * 4.5);
        float g2 = sin(r * 490.0 * gd + sin(a * 2.0 + spin) * 1.4);
        float grooves = 0.5 + 0.32 * g1 + 0.18 * g2;

        // Distinct glossy silent track-gap bands at r = 0.53 and r = 0.865
        float gap1 = 1.0 - smoothstep(0.004, 0.016, abs(r - 0.535));
        float gap2 = 1.0 - smoothstep(0.004, 0.015, abs(r - 0.868));
        float track_gap = clamp(gap1 + gap2, 0.0, 1.0);
        grooves = mix(grooves, 0.18, track_gap * 0.85);

        // Physical anisotropic butterfly specular lobes across concentric grooves
        float align_l = abs(dot(dir, ldir));
        float lobe1 = pow(max(align_l, 0.0001), 7.5);
        float lobe2 = pow(max(abs(dot(dir, rot2(ldir, 0.34))), 0.0001), 14.0);
        float butterfly = lobe1 * 0.85 + lobe2 * 0.45;

        // Spectral thin-film rainbow diffraction across micro-grooves (integer 2 cycles over TAU -> seamless)
        vec3 spec_col = rainbow_spectrum(r * 3.4 * gd + (a / TAU) * 2.0 + spin * 0.08 + dot(dir, ldir) * 0.4);
        float irid = clamp(iridescence, 0.0, 1.6);

        // Unpicked vinyl: deep jet-black audiophile vinyl (ultra-clean contrast for silver-white text)
        vec3 black_vinyl = vec3(0.042, 0.046, 0.058) + vec3(0.022, 0.025, 0.032) * grooves;
        // Subtle anisotropic sheen + rainbow diffraction glint (kept refined so text stays >12:1 contrast)
        vec3 sheen_unpicked = mix(vec3(0.24, 0.27, 0.34), spec_col * 0.55 + vec3(0.18, 0.20, 0.26), clamp(irid * 0.65, 0.0, 1.0));
        black_vinyl += sheen_unpicked * butterfly * (0.28 + 0.24 * grooves) * (0.45 + 0.55 * (1.0 - track_gap * 0.4));
        black_vinyl += vec3(0.04, 0.045, 0.055) * track_gap;

        // Picked slice: luminous holographic champagne-silver picture-disc highlight (high contrast for dark text_picked)
        vec3 picked_base = mix(accent, vec3(0.95, 0.92, 0.84), 0.54);
        vec3 picked_irid = mix(picked_base, mix(picked_base, spec_col * 0.48 + vec3(0.62, 0.60, 0.56), 0.36 * clamp(irid, 0.0, 1.2)), 0.45 + 0.55 * butterfly);
        picked_irid *= 0.90 + 0.12 * grooves;
        // Ensure bright uniform readability right at label_radius = 0.70
        float lab_band = 1.0 - smoothstep(0.05, 0.22, abs(r - 0.70));
        picked_irid = mix(picked_irid, mix(accent, vec3(0.97, 0.94, 0.86), 0.60), lab_band * 0.42);

        vec3 vcol = mix(black_vinyl, picked_irid, h);

        // Sleek radial laser-etched slice divider track markers (adapts to any count 2..12)
        float edge_ang = 0.5 * s.width - abs(s.angle);
        float edge_d = edge_ang * safe_r;
        float div_line = 1.0 - smoothstep(0.002, 0.008, edge_d);
        float div_trough = 1.0 - smoothstep(0.007, 0.018, edge_d);
        vcol *= 1.0 - div_trough * 0.45 * (1.0 - h * 0.5);
        vec3 div_c = mix(vec3(0.38, 0.42, 0.50), vec3(0.18, 0.16, 0.14), h);
        vcol = mix(vcol, div_c, div_line * 0.82);

        // Inner & outer lead-in / lead-out groove rim bevel shading
        float vinyl_ao = smoothstep(0.41, 0.44, r) * (1.0 - smoothstep(0.935, 0.962, r));
        vcol *= mix(0.72, 1.0, vinyl_ao);

        lay(o, vcol, vinyl_cov * vis);
    }

    // 5. Centre vintage printed record label & brushed spindle collar (0.0 .. 0.415)
    float collar_cov = cover(max(0.388 - r, r - 0.415));
    if (collar_cov > 0.001) {
        vec3 al_col = vec3(0.68, 0.71, 0.76) * (0.70 + 0.35 * dot(dir, ldir));
        lay(o, al_col, collar_cov * vis);
    }

    // Glowing strobe pitch-meter progress arc integrated around record label rim
    float prog_cov = progress_arc(p, 0.402 * op_scale, 0.016 * op_scale);
    if (prog_cov > 0.001) {
        vec3 p_col = mix(strobe_col, vec3(1.0, 0.86, 0.62), 0.52);
        lay(o, p_col, prog_cov * vis);
        o.rgb += strobe_col * prog_cov * 0.40 * vis;
    }

    // Solid matte vintage vinyl center label (high contrast for text_center on any desktop)
    float core_cov = cover(r - 0.390);
    if (core_cov > 0.001) {
        // Subtle matte paper label grain
        float pap = noise(q * 38.0);
        vec3 lcol = label_col * (0.94 + 0.08 * pap);
        // Classic concentric audiophile record label border rings near outer edge (clear of center text)
        float lr1 = 1.0 - smoothstep(0.0, aa * 1.5, abs(r - 0.362));
        float lr2 = 1.0 - smoothstep(0.0, aa * 1.4, abs(r - 0.340));
        float l_ticks = smoothstep(0.88, 0.97, cos((a + spin * 0.25) * 24.0)) * smoothstep(0.342, 0.348, r) * (1.0 - smoothstep(0.358, 0.364, r));
        lcol = mix(lcol, accent * 0.92, clamp(lr1 * 0.65 + lr2 * 0.35 + l_ticks * 0.45, 0.0, 1.0));
        // Soft edge shadow
        lcol *= 0.86 + 0.14 * (1.0 - smoothstep(0.28, 0.390, r));
        lay(o, lcol, core_cov * vis);
    }

    // 6. Sculpted brushed-aluminum gimbal tonearm assembly swinging toward the picked slice
    if (tonearm_on) {
        vec2 pivot = vec2(1.04, 0.78);
        // Compute swing angle bias from picked slice (and subtle mouse tracking) while keeping stylus on outer groove track
        float pick_bias = dot(pick_dir, vec2(-0.62, -0.78)) * has_pick;
        float mouse_bias = clamp(dot(mouse, vec2(-0.35, -0.55)), -0.6, 0.6) * mouse_on * (1.0 - has_pick * 0.65);
        float swing = -0.14 + (pick_bias * 0.16 + mouse_bias * 0.08);
        // Unfurl tonearm gracefully from parked outward angle as wheel opens
        swing -= (1.0 - clamp(open, 0.0, 1.0)) * 0.32;

        // Arm coordinate frame centered at gimbal pivot
        vec2 ap = rot2(q - pivot, swing);
        // Curved S-tube wand segments extending down-left onto the outer vinyl lead-in track (stays outside label_radius!)
        vec2 p_cw = vec2(0.06, 0.20);
        vec2 p_mid = vec2(-0.05, -0.42);
        vec2 p_head = vec2(-0.18, -0.76);
        vec2 p_tip = vec2(-0.26, -0.88);

        float d_cw_shaft = sd_capsule(ap, vec2(0.0, 0.0), p_cw, 0.024);
        float d_cw_drum = sd_capsule(ap, vec2(0.03, 0.11), vec2(0.055, 0.195), 0.058);
        float d_wand1 = sd_capsule(ap, vec2(0.0, 0.0), p_mid, 0.022);
        float d_wand2 = sd_capsule(ap, p_mid, p_head, 0.020);
        float d_arm_tube = min(min(d_cw_shaft, d_wand1), d_wand2);

        // Angled headshell cartridge & aluminum finger-lift tab (angled inward tangent to vinyl grooves)
        vec2 hp = rot2(ap - p_head, 0.48);
        float d_shell = sd_round_box(hp - vec2(0.0, -0.075), vec2(0.040, 0.078), 0.014);
        float d_lift = sd_capsule(hp, vec2(0.035, -0.05), vec2(0.092, -0.02), 0.009);
        float d_gimbal = length(q - pivot) - 0.145;

        // Cast shadow of tonearm & gimbal onto platter/plinth
        vec2 ap_sh = rot2((q - vec2(0.025, -0.028)) - pivot, swing);
        float d_sh_arm = min(sd_capsule(ap_sh, vec2(0.0, 0.0), p_mid, 0.024), sd_capsule(ap_sh, p_mid, p_tip, 0.030));
        float d_sh_all = min(d_sh_arm, length(q - vec2(0.025, -0.028) - pivot) - 0.148);
        lay(o, vec3(0.015, 0.016, 0.022), (1.0 - smoothstep(-0.01, 0.06, d_sh_all)) * 0.42 * fade_out * vis);

        // Counterweight cylinder
        float cw_cov = cover(d_cw_drum);
        if (cw_cov > 0.001) {
            vec3 cw_c = vec3(0.30, 0.32, 0.36) * (0.72 + 0.38 * dot(dir, ldir));
            float knurl_cw = 0.90 + 0.10 * sin(ap.y * 190.0);
            lay(o, cw_c * knurl_cw, cw_cov * vis);
        }

        // Brushed aluminum S-curve tonearm tube & finger lift
        float tube_cov = cover(min(d_arm_tube, d_lift));
        if (tube_cov > 0.001) {
            float cyl = clamp(1.0 - (min(d_arm_tube, d_lift) + 0.022) / 0.022, 0.0, 1.0);
            vec3 al_tube = mix(vec3(0.46, 0.49, 0.54), vec3(0.92, 0.95, 0.99), smoothstep(0.15, 0.85, cyl));
            al_tube *= 0.78 + 0.26 * dot(dir, ldir);
            lay(o, al_tube, tube_cov * vis);
        }

        // Matte anodized black headshell with glowing diamond stylus cue dot
        float shell_cov = cover(d_shell);
        if (shell_cov > 0.001) {
            vec3 sh_col = vec3(0.11, 0.12, 0.15) * (0.75 + 0.35 * dot(dir, ldir));
            // Machined weight holes on headshell top
            float hole1 = cover(length(hp - vec2(0.0, -0.045)) - 0.013);
            float hole2 = cover(length(hp - vec2(0.0, -0.095)) - 0.013);
            sh_col = mix(sh_col, vec3(0.65, 0.68, 0.74), max(hole1, hole2) * 0.75);
            // Tiny glowing orange/gold stylus indicator bar at front of headshell
            float cue_bar = cover(sd_round_box(hp - vec2(0.0, -0.142), vec2(0.024, 0.007), 0.003));
            vec3 cue_c = mix(accent, strobe_col, 0.45) * (0.75 + 0.45 * has_pick);
            sh_col = mix(sh_col, cue_c, cue_bar);
            float sh_rim = 1.0 - smoothstep(0.0, 0.008, abs(d_shell + 0.005));
            sh_col += vec3(0.50, 0.54, 0.60) * sh_rim * 0.35;
            lay(o, sh_col, shell_cov * vis);
        }

        // Gimbal pivot base pod (concentric machined brushed-aluminum rings)
        float gim_cov = cover(d_gimbal);
        if (gim_cov > 0.001) {
            vec2 gp = q - pivot;
            float gr = length(gp);
            vec3 gcol = vec3(0.24, 0.26, 0.30);
            float ring_a = cover(abs(gr - 0.118) - 0.014);
            float ring_b = cover(gr - 0.068);
            gcol = mix(gcol, vec3(0.76, 0.80, 0.86), ring_a * 0.85);
            gcol = mix(gcol, vec3(0.16, 0.18, 0.22), ring_b);
            float cap = cover(gr - 0.036);
            gcol = mix(gcol, vec3(0.84, 0.87, 0.92), cap);
            gcol *= 0.72 + 0.36 * dot(gp / max(gr, 0.0001), ldir);
            lay(o, gcol, gim_cov * vis);
        }
    }

    // 7. Subtle warm strobe lamp bloom & picked rim shimmer (fades cleanly before r = 1.65)
    float strobe_bloom = exp(-length(q - vec2(sin(-2.25), cos(-2.25)) * 1.12) * 10.0) * fade_out * vis;
    o.rgb += strobe_col * strobe_bloom * 0.24;

    float pick_bloom = exp(-abs(r - 1.08) * 14.0) * h_pop * fade_out * vis;
    o.rgb += accent * pick_bloom * 0.18;

    return o;
}
