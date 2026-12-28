float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

float sd_seg(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.00001), 0.0, 1.0);
    return length(pa - ba * h);
}

float sd_rbox(vec2 p, vec2 b, float r) {
    vec2 d = abs(p) - b + vec2(r);
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.071, 0.039, 0.031);
    float vig = 1.0 - smoothstep(0.25, 1.85, r);
    vec3 col = base * (0.72 + 0.36 * vig);
    float wood = fbm(vec2(p.x * 2.2, p.y * 7.5));
    col += vec3(0.026, 0.014, 0.009) * (wood - 0.5);
    // Faint mid-century Bakelite desk-phone base sheen rings
    float ring1 = 1.0 - smoothstep(0.0, 0.012, abs(r - 1.24));
    float mask = smoothstep(0.95, 1.24, r) * (1.0 - smoothstep(1.36, 1.75, r));
    col += vec3(0.24, 0.14, 0.08) * ring1 * mask * 0.22;
    return col;
}

// Mirror-polished 1950s curved chrome reflection shader
vec3 shade_chrome(vec2 lp, vec2 n2, vec2 ldir) {
    float nz = sqrt(max(1.0 - min(dot(n2, n2), 0.96), 0.04));
    vec3 n = normalize(vec3(n2, nz));
    vec3 l3 = normalize(vec3(ldir, 0.72));
    vec3 rvec = reflect(vec3(0.0, 0.0, -1.0), n);
    // Classic studio-horizon chrome environment map (bright sky band + dark studio horizon + warm floor bounce)
    float hor = smoothstep(-0.18, 0.22, rvec.y);
    vec3 sky_c = mix(chrome_col * 0.85, vec3(0.98, 0.99, 1.0), smoothstep(0.15, 0.75, rvec.y));
    vec3 flr_c = mix(vec3(0.14, 0.11, 0.10), vec3(0.36, 0.26, 0.20), smoothstep(-0.85, -0.12, rvec.y));
    vec3 env = mix(flr_c, sky_c, hor);
    float crisp_band = exp(-sq((rvec.y - 0.04) / 0.08)) * 0.45;
    env = mix(env, vec3(0.09, 0.08, 0.09), crisp_band);
    float spec = pow(max(dot(reflect(-l3, n), vec3(0.0, 0.0, 1.0)), 0.0), 22.0);
    return env + vec3(1.0, 0.98, 0.94) * spec * 0.75;
}

// Curved chrome rotary finger-stop bracket jutting out at 4 o'clock (120 deg clockwise from +Y)
// Local bracket coords: +X points along 4 o'clock radial axis, +Y points counter-clockwise toward 3 o'clock
float sd_finger_stop(vec2 q, out vec2 br_local) {
    // Rotate world so 4 o'clock (cos(-30 deg), sin(-30 deg)) aligns with +X
    br_local = rot2(q, 0.52359878);
    // 1. Bolted outer mounting base lug anchored on outer bezel (x = 0.96..1.16)
    float d_base = sd_rbox(br_local - vec2(1.06, -0.025), vec2(0.105, 0.088), 0.036);
    // 2. Curved swept chrome bracket arm jutting outward to x = 1.24 then hooking neatly inward to x = 0.87
    float d_arm1 = sd_seg(br_local, vec2(1.08, 0.015), vec2(1.225, 0.075)) - 0.046;
    float d_arm2 = sd_seg(br_local, vec2(1.225, 0.075), vec2(1.135, 0.205)) - 0.044;
    float d_arm3 = sd_seg(br_local, vec2(1.135, 0.205), vec2(0.955, 0.165)) - 0.040;
    float d_hook = sd_seg(br_local, vec2(0.955, 0.165), vec2(0.865, 0.095)) - 0.036;
    float d_tip = length(br_local - vec2(0.860, 0.092)) - 0.044;
    return min(min(d_base, d_arm1), min(min(d_arm2, d_arm3), min(d_hook, d_tip)));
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

    float op_scale = mix(0.34, 1.0, open_fade) + max(open - 1.0, 0.0) * 0.06;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Classic rotary spring-return open spin (60 deg = 1.0472 rad)
    float turn = (1.0 - open) * 1.0472;
    float a = safe_atan(q.x, q.y) - turn;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float seam_taper = 1.0 - u * u;

    vec2 raw_l = mix(vec2(-0.54, 0.84), mouse * 0.58 + vec2(-0.26, 0.80), mouse_on * 0.52);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    float fade_out = 1.0 - smoothstep(1.40, 1.64, raw_r);
    float gloss = clamp(gloss_amt, 0.0, 1.5);

    // Scalloped Bakelite rotary dial outer silhouette (adapts cleanly to any count 2..12, zero divider seams!)
    float scallop = 0.036 * sq(cos(u * 1.5707963)) * (1.0 + 0.55 * h_pop);
    float dial_outer_r = 1.015 + scallop;
    float d_dial = r - dial_outer_r;

    vec2 br_local = vec2(0.0);
    float d_bracket = sd_finger_stop(q, br_local);

    // 1. Soft vintage desk-phone drop shadow beneath Bakelite wheel & 4 o'clock chrome bracket
    float sh_dial = length(p - vec2(0.025, -0.05)) - 1.045 * op_scale;
    float sh_comb = show_stop ? min(sh_dial, d_bracket * op_scale + 0.02) : sh_dial;
    float sh = (1.0 - smoothstep(-0.04, 0.29, sh_comb)) * 0.56 * fade_out * vis;
    lay(o, vec3(0.020, 0.010, 0.008), sh);

    // 2. Outer Recessed Chrome Telephone Housing Rim (subtle metallic ring peeking beneath scallops)
    float d_case = r - 1.032;
    float case_cov = cover(d_case);
    if (case_cov > 0.001) {
        vec3 case_c = shade_chrome(q, dir * 0.72, ldir) * 0.82;
        lay(o, case_c, case_cov * vis);
    }

    // 3. Vintage Glossy Marbled Bakelite Finger-Wheel & Circular Scalloped Finger-Holes
    float dial_cov = cover(d_dial);
    if (dial_cov > 0.001) {
        // Rich organic tortoiseshell / oxblood Bakelite marbling (world-rotated with turn, zero seams!)
        vec2 mq = rot2(q, turn);
        float warp = fbm(mq * 2.8 + vec2(1.4, -0.9));
        float swirl = fbm(mq * 4.4 + vec2(warp * 2.1, -warp * 1.8));
        float veins = smoothstep(0.36, 0.74, swirl);
        float amber_vein = pow(max(smoothstep(0.54, 0.86, swirl), 0.0), 1.6);

        vec3 bak_base = mix(bakelite_col * 0.58, marble_col * 0.68, veins * 0.65);
        bak_base += mix(marble_col, accent, 0.35) * amber_vein * 0.28;

        // Domed molded resin rim lighting & sharp wet Bakelite clearcoat highlight
        float rim_curve = smoothstep(0.84, dial_outer_r, r);
        float dome_lit = 0.62 + 0.42 * dot(dir, ldir);
        vec3 bcol = bak_base * (0.76 + 0.36 * dome_lit);
        bcol *= 1.0 - 0.28 * sq(rim_curve);

        // Crisp glossy resin specular arcs
        float spec_rim = pow(max(dot(dir, ldir), 0.0), 10.0) * smoothstep(0.80, 0.98, r) * (1.0 - smoothstep(0.98, dial_outer_r, r));
        float spec_broad = exp(-sq(length(q - ldir * 0.52) / 0.34)) * 0.14;
        bcol += vec3(1.0, 0.92, 0.80) * (spec_rim * 0.46 + spec_broad) * gloss;

        // Circular finger-hole centered on every slice at label_radius = 0.70 (adapts cleanly to count 2..12!)
        float hole_center_r = 0.70;
        // Compute local Euclidean offset from this slice's circular finger-hole center
        // Safe for count=2..12 (uses exact chord geometry via sin/cos of s.angle!)
        vec2 hole_p = vec2(sin(s.angle) * r, cos(s.angle) * r - hole_center_r);
        float hole_dist = length(hole_p);
        float max_hole_r = hole_center_r * sin(min(half_w, 1.35)) * 0.72;
        float hole_rad = clamp(min(0.188, max_hole_r), 0.095, 0.188);
        float d_hole = hole_dist - hole_rad;

        // Molded chamfered Bakelite wall lip surrounding each circular finger-hole
        float lip_band = 1.0 - smoothstep(0.0, 0.030, abs(d_hole - 0.012));
        vec2 h_dir = hole_p / max(hole_dist, 0.0001);
        float lip_lit = dot(h_dir, -ldir);
        bcol += vec3(0.95, 0.76, 0.56) * lip_band * max(lip_lit, 0.0) * 0.32 * gloss;
        bcol *= 1.0 - 0.34 * lip_band * max(-lip_lit, 0.0);

        // Inside the recessed circular finger-hole well
        float hole_cov = cover(d_hole);
        if (hole_cov > 0.001) {
            // Deep recessed vintage charcoal-espresso enamel dial plate (guarantees >13:1 vs bright #fff3da text!)
            vec3 well_col = vec3(0.055, 0.032, 0.025);
            // Cast shadow inside the upper-left wall of the thick Bakelite finger-hole
            float wall_sh = smoothstep(hole_rad * 0.52, hole_rad, hole_dist) * (0.45 + 0.55 * max(dot(h_dir, ldir), 0.0));
            well_col *= 1.0 - 0.48 * wall_sh;
            // Subtle warm brass/ivory vintage perimeter eyelet ring inside each finger-hole rim
            float eyelet = 1.0 - smoothstep(0.0, 0.011, abs(hole_dist - (hole_rad - 0.012)));
            well_col = mix(well_col, mix(accent, vec3(0.96, 0.90, 0.76), 0.5), eyelet * 0.75);
            bcol = mix(bcol, well_col, hole_cov);
        }

        // Subtle curved inter-hole Bakelite bridge specular & faint divider crease
        float div_ang = max(half_w - abs(s.angle), 0.0);
        float div_px = div_ang * max(r, 0.38);
        float bridge_sh = (1.0 - smoothstep(0.0, 0.014, div_px)) * smoothstep(0.43, 0.46, r);
        bcol *= 1.0 - 0.24 * bridge_sh;

        // Picked slice: warm backlit vintage ivory-enamel finger-hole & scalloped sector (>14:1 vs dark #170b06 text_picked)
        if (h > 0.001) {
            float pick_zone = smoothstep(0.425, 0.445, r) * (1.0 - smoothstep(dial_outer_r - 0.032, dial_outer_r - 0.014, r));
            float pick_in = smoothstep(0.008, 0.022, div_px);
            // Backlit warm porcelain-cream enamel across the picked sector & finger-hole
            vec3 ivory_lit = mix(vec3(0.95, 0.87, 0.70), vec3(0.99, 0.95, 0.84), 0.35 + 0.45 * hole_cov);
            // Keep finger-hole ring etched cleanly in warm antique bronze on the picked ivory plate
            float pick_ring = 1.0 - smoothstep(0.0, 0.014, abs(d_hole));
            ivory_lit = mix(ivory_lit, vec3(0.58, 0.36, 0.16), pick_ring * 0.65);
            // Subtle glossy highlight over picked Bakelite rim
            ivory_lit += vec3(0.12, 0.10, 0.08) * spec_rim * gloss;
            bcol = mix(bcol, ivory_lit, pick_zone * pick_in * h * 0.95);
        }

        // Cast shadow from the 4 o'clock curved chrome finger-stop onto the Bakelite dial beneath
        if (show_stop) {
            vec2 sh_br_loc = vec2(0.0);
            float d_br_sh = sd_finger_stop(q - vec2(0.025, -0.042), sh_br_loc);
            float br_sh = (1.0 - smoothstep(-0.01, 0.075, d_br_sh)) * 0.55;
            bcol *= 1.0 - br_sh;
        }

        lay(o, bcol, dial_cov * vis);
    }

    // 4. Center Vintage Chrome-Bezel Telephone Exchange Card Medallion (0.0..0.426, >13.5:1 vs text_center)
    float hub_cov = cover(r - 0.426);
    if (hub_cov > 0.001) {
        // Mirror-polished chrome retaining bezel ring (r = 0.382..0.426)
        float is_bezel = smoothstep(0.376, 0.388, r);
        float bez_u = clamp((r - 0.382) / 0.044, 0.0, 1.0);
        vec2 bez_n = dir * ((bez_u - 0.5) * 1.45);
        vec3 bez_c = shade_chrome(q, bez_n, ldir);
        // Two tiny chrome cover-release notches at 3 and 9 o'clock on the chrome ring
        float notch_d = min(length(q - vec2(0.404, 0.0)), length(q - vec2(-0.404, 0.0))) - 0.014;
        bez_c = mix(bez_c, vec3(0.06, 0.05, 0.05), cover(notch_d) * 0.85);

        // Deep vintage obsidian-mahogany printed telephone exchange card under curved clear celluloid
        vec3 card_c = mix(vec3(0.075, 0.045, 0.036), vec3(0.048, 0.028, 0.024), smoothstep(0.0, 0.37, r));
        // Classic delicate brass hairline & dotted-scallop border inside card perimeter (r = 0.34..0.37)
        float card_line = 1.0 - smoothstep(0.0, 0.008, abs(r - 0.358));
        float card_dots = (1.0 - smoothstep(0.0, 0.010, abs(r - 0.338))) * smoothstep(0.35, 0.70, cos(safe_atan(q.x, q.y) * 24.0));
        card_c = mix(card_c, accent * 0.88, max(card_line * 0.72, card_dots * 0.55));
        // Subtle celluloid clearcoat reflection arc across upper-left of center card
        float cell_glint = exp(-sq(length(q - ldir * 0.18) / 0.15)) * 0.10 * gloss;
        card_c += vec3(1.0, 0.96, 0.90) * cell_glint;

        vec3 hcol = mix(card_c, bez_c, is_bezel);
        lay(o, hcol, hub_cov * vis);
    }

    // 5. Progress arc (warm vintage brass-gold arc hugging outer chrome card bezel)
    float prog = progress_arc(p, 0.432 * op_scale, 0.024 * op_scale);
    if (prog > 0.001) {
        lay(o, mix(accent, vec3(1.0, 0.95, 0.80), 0.45), prog * vis);
    }

    // 6. Curved Chrome Finger-Stop Bracket jutting dramatically out at 4 o'clock!
    if (show_stop) {
        float br_cov = cover(d_bracket);
        if (br_cov > 0.001) {
            // Compute smooth rounded metallic surface normal from bracket SDF bevel
            float eps = 0.006;
            vec2 tmp1 = vec2(0.0);
            vec2 tmp2 = vec2(0.0);
            float gx = sd_finger_stop(q + vec2(eps, 0.0), tmp1) - sd_finger_stop(q - vec2(eps, 0.0), tmp2);
            float gy = sd_finger_stop(q + vec2(0.0, eps), tmp1) - sd_finger_stop(q - vec2(0.0, eps), tmp2);
            vec2 grad = vec2(gx, gy) / max(length(vec2(gx, gy)), 0.0001);
            float bevel_f = smoothstep(-0.044, 0.0, d_bracket);
            vec2 br_n = grad * (0.28 + 0.62 * bevel_f);
            vec3 br_col = shade_chrome(q, br_n, ldir);

            // Two machined flathead chrome mounting screws on the outer bracket base lug
            vec2 s1_p = br_local - vec2(1.05, -0.068);
            vec2 s2_p = br_local - vec2(1.05, 0.020);
            float s1_c = cover(length(s1_p) - 0.024);
            float s2_c = cover(length(s2_p) - 0.024);
            float slot1 = cover(sd_rbox(s1_p, vec2(0.019, 0.0045), 0.001));
            float slot2 = cover(sd_rbox(s2_p, vec2(0.019, 0.0045), 0.001));
            br_col = mix(br_col, chrome_col * 0.72, max(s1_c, s2_c) * 0.55);
            br_col = mix(br_col, vec3(0.08, 0.08, 0.09), max(slot1, slot2) * 0.88);

            // Crisp specular edge rim along chrome finger-stop
            float br_hi = 1.0 - smoothstep(0.0, 0.010, abs(d_bracket + 0.005));
            br_col += vec3(1.0, 0.99, 0.96) * br_hi * 0.35;
            lay(o, br_col, br_cov * vis);
        }
    }

    // 7. Gentle warm vintage lamp glow on picked lobe edge
    float lobe_glow = exp(-sq((r - dial_outer_r) / 0.08)) * h * seam_taper * 0.22 * open_fade * fade_out;
    o.rgb += accent * lobe_glow;

    return o;
}
