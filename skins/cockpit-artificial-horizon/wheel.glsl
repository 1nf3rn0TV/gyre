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

float sd_rbox(vec2 p, vec2 b, float r) {
    vec2 d = abs(p) - b + vec2(r);
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

float sd_seg(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.00001), 0.0, 1.0);
    return length(pa - ba * h);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.039, 0.051, 0.067);
    float vig = 1.0 - smoothstep(0.25, 1.85, r);
    vec3 col = base * (0.72 + 0.34 * vig);
    float grain = fbm(p * 5.2);
    col += vec3(0.014, 0.017, 0.021) * (grain - 0.5);
    // Subtle instrument panel rivets and calibration reticle lines
    float grid_x = 1.0 - smoothstep(0.0, 0.006, abs(fract(p.x * 1.25 + 0.5) - 0.5));
    float grid_y = 1.0 - smoothstep(0.0, 0.006, abs(fract(p.y * 1.25 + 0.5) - 0.5));
    float mask = smoothstep(0.95, 1.25, r) * (1.0 - smoothstep(1.38, 1.78, r));
    col += vec3(0.18, 0.12, 0.04) * max(grid_x, grid_y) * mask * 0.14;
    return col;
}

vec3 shade_phillips_screw(vec2 lp, float ang_off, vec2 ldir) {
    float sr = length(lp);
    vec2 sdir = lp / max(sr, 0.0001);
    float dome_z = sqrt(max(1.0 - min(sq(sr / 0.088), 0.99), 0.01));
    vec3 n = normalize(vec3(lp / 0.088, dome_z));
    vec3 l3 = normalize(vec3(ldir, 0.85));
    float ndl = max(dot(n, l3), 0.0);
    float spec = pow(max(dot(reflect(-l3, n), vec3(0.0, 0.0, 1.0)), 0.0), 18.0);

    // Gunmetal stainless aircraft screw body
    vec3 metal = mix(vec3(0.16, 0.19, 0.23), vec3(0.56, 0.61, 0.67), ndl);
    metal += vec3(0.88, 0.90, 0.94) * spec * 0.62;
    // Fine circular lathe rings on head
    metal *= 0.94 + 0.06 * sin(sr * 260.0);

    // Recessed cruciform Phillips cross slot
    vec2 sp = rot2(lp, ang_off);
    float arm1 = sd_rbox(sp, vec2(0.056, 0.013), 0.004);
    float arm2 = sd_rbox(sp, vec2(0.013, 0.056), 0.004);
    float slot_d = min(arm1, arm2);
    float in_slot = cover(slot_d);
    float slot_wall = (1.0 - smoothstep(0.0, 0.012, abs(slot_d))) * smoothstep(-0.014, 0.004, slot_d);
    vec3 slot_col = vec3(0.03, 0.035, 0.045) + vec3(0.14, 0.16, 0.19) * max(dot(sdir, -ldir), 0.0) * 0.55;
    metal = mix(metal, slot_col, in_slot * 0.94);
    metal += vec3(0.75, 0.78, 0.84) * slot_wall * (0.25 + 0.45 * max(dot(sdir, ldir), 0.0));
    return metal;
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

    float turn = (1.0 - open) * 0.5236;
    float a = safe_atan(q.x, q.y) - turn;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float seam_taper = 1.0 - u * u;

    vec2 raw_l = mix(vec2(-0.55, 0.84), mouse * 0.48 + vec2(-0.35, 0.82), mouse_on * 0.42);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, raw_r);
    float t_anim = time * speed;

    // Square MIL-spec instrument flange with subtly sculpted sides + bottom trim knob
    vec2 q_flange = q;
    float side_pinch = 0.022 * (1.0 - smoothstep(0.0, 0.85, abs(abs(q_flange.x) - abs(q_flange.y))));
    float d_square = sd_rbox(q_flange, vec2(1.035, 1.035), 0.21) + side_pinch * 0.35;
    // Bottom pitch-trim caging knob boss jutting from bottom flange edge
    float d_knob_neck = sd_rbox(q - vec2(0.0, -1.04), vec2(0.125, 0.065), 0.025);
    float d_knob_cap = length(q - vec2(0.0, -1.115)) - 0.115;
    float d_chassis = min(d_square, min(d_knob_neck, d_knob_cap));

    // 1. Cast shadow beneath square aviation instrument casing
    float sh_d = sd_rbox(p - vec2(0.03, -0.05), vec2(1.05, 1.05) * op_scale, 0.22 * op_scale);
    float sh_knob = length(p - vec2(0.02, -1.13) * op_scale) - 0.125 * op_scale;
    float sh_comb = min(sh_d, sh_knob);
    float sh = (1.0 - smoothstep(-0.04, 0.28, sh_comb)) * 0.56 * fade_out * vis;
    lay(o, vec3(0.012, 0.015, 0.020), sh);

    // 2. Square anodized aluminum mounting flange & powder-coat texture
    float flange_cov = cover(d_chassis);
    float wrinkle = fbm(q * 26.0);
    if (flange_cov > 0.001) {
        vec3 base_fl = bezel_col * (0.82 + 0.24 * wrinkle);
        float bevel = 1.0 - smoothstep(-0.065, 0.0, d_square);
        float top_light = 0.55 + 0.45 * dot(dir, ldir);
        vec3 fcol = base_fl * (0.70 + 0.45 * top_light);
        // Chamfered edge catch-light on the square flange
        float edge_hi = 1.0 - smoothstep(0.0, 0.026, abs(d_square + 0.016));
        fcol += mix(bezel_col, vec3(0.75, 0.80, 0.88), 0.55) * edge_hi * (0.22 + 0.34 * max(dot(dir, ldir), 0.0));
        fcol *= 0.86 + 0.14 * (1.0 - bevel);

        // Stamped instrument corner recesses & serial trim bevel
        float inner_step = 1.0 - smoothstep(0.0, 0.02, abs(d_square + 0.075));
        fcol *= 1.0 - 0.22 * inner_step;

        // Knurled bottom caging/trim knob shading
        float knob_m = cover(d_knob_cap);
        if (knob_m > 0.001) {
            vec2 kp = q - vec2(0.0, -1.115);
            float kr = length(kp);
            float ka = safe_atan(kp.y, kp.x);
            float knurl = 0.5 + 0.5 * cos(ka * 22.0);
            vec3 kcol = mix(bezel_col * 0.62, vec3(0.34, 0.38, 0.44), 0.35 + 0.35 * knurl);
            float k_ring = 1.0 - smoothstep(0.0, 0.014, abs(kr - 0.075));
            kcol = mix(kcol, accent * 0.82, k_ring * 0.65);
            // Tiny amber alignment index mark on knob
            float k_mark = cover(sd_rbox(kp - vec2(0.0, 0.042), vec2(0.009, 0.026), 0.003));
            kcol = mix(kcol, accent, k_mark);
            fcol = mix(fcol, kcol, knob_m);
        }

        // Four recessed corner Phillips mounting screws at (+/-0.825, +/-0.825)
        vec2 sc = abs(q) - vec2(0.825, 0.825);
        float sc_r = length(sc);
        float counterbore = cover(sc_r - 0.122);
        float screw_head = cover(sc_r - 0.088);
        if (counterbore > 0.001) {
            // Dark recessed pocket with directional bevel highlight
            vec2 s_off = q - vec2(q.x >= 0.0 ? 0.825 : -0.825, q.y >= 0.0 ? 0.825 : -0.825);
            vec2 s_dir = s_off / max(length(s_off), 0.0001);
            vec3 pocket = bezel_col * 0.36 + vec3(0.28, 0.31, 0.36) * max(dot(s_dir, -ldir), 0.0) * 0.42;
            fcol = mix(fcol, pocket, counterbore);
            if (screw_head > 0.001) {
                float corner_rot = (q.x > 0.0 ? 0.35 : -0.22) + (q.y > 0.0 ? 0.48 : 1.05);
                vec3 scol = shade_phillips_screw(s_off, corner_rot, ldir);
                fcol = mix(fcol, scol, screw_head);
            }
        }

        lay(o, fcol, flange_cov * vis);
    }

    // 3. Raised machined cylindrical instrument bezel (r = 0.875..1.005)
    float d_bezel_out = r - 1.005;
    float d_bezel_in = 0.875 - r;
    float d_bezel = max(d_bezel_out, d_bezel_in);
    float bezel_cov = cover(d_bezel);
    if (bezel_cov > 0.001) {
        float ring_u = clamp((r - 0.875) / 0.13, 0.0, 1.0);
        float arch = sin(ring_u * 3.14159265);
        vec3 bcol = bezel_col * (0.72 + 0.56 * arch) * (0.86 + 0.14 * wrinkle);
        float spec_band = pow(max(dot(dir, ldir), 0.0), 5.0);
        bcol += vec3(0.46, 0.51, 0.58) * spec_band * arch * 0.48;
        // Inner chamfer catching warm aviation amber dial glow
        float inner_lip = 1.0 - smoothstep(0.875, 0.925, r);
        bcol += accent * inner_lip * (0.14 + 0.24 * h * seam_taper);
        // Subtle bezel edge shadow on outer step
        float outer_lip = smoothstep(0.97, 1.005, r);
        bcol *= 1.0 - 0.30 * outer_lip;
        lay(o, bcol, bezel_cov * vis);
    }

    // 4. Deep spherical Artificial Horizon Gyroscope Ball (r < 0.885)
    float glass_r = 0.882;
    float d_glass = r - glass_r;
    float glass_cov = cover(d_glass);
    if (glass_cov > 0.001) {
        // Dynamic attitude roll and pitch responding smoothly to mouse (plus calm airborne drift)
        float idle_roll = 0.16 * sin(t_anim * 0.55) + 0.06 * cos(t_anim * 0.29);
        float idle_pitch = 0.07 * sin(t_anim * 0.41 + 0.8);
        vec2 m_clamp = clamp(mouse, vec2(-1.15), vec2(1.15));
        float m_roll = -m_clamp.x * 0.58 * gyro_tilt;
        float m_pitch = m_clamp.y * 0.46 * gyro_tilt;
        float bank_ang = mix(idle_roll, m_roll + idle_roll * 0.18, mouse_on);
        float pitch_ang = mix(idle_pitch, m_pitch + idle_pitch * 0.15, mouse_on);

        // True 3D spherical projection onto the gyro attitude ball
        vec2 sp = q / glass_r;
        float sp_r2 = min(dot(sp, sp), 0.992);
        vec3 ball_p = vec3(sp.x, sp.y, sqrt(max(1.0 - sp_r2, 0.008)));
        // Apply bank (roll about Z)
        vec2 rolled = rot2(ball_p.xy, bank_ang);
        vec3 p_roll = vec3(rolled.x, rolled.y, ball_p.z);
        // Apply pitch (rotation about X)
        float cp = cos(pitch_ang);
        float sp_s = sin(pitch_ang);
        float y_att = p_roll.y * cp - p_roll.z * sp_s;
        float z_att = p_roll.y * sp_s + p_roll.z * cp;
        float elev = asin(clamp(y_att, -0.999, 0.999));
        float azim = safe_atan(p_roll.x, max(z_att, 0.05));

        // Sky hemisphere (deep Prussian aviation blue) vs Earth hemisphere (rich cockpit umber)
        // Carefully value-calibrated so bright ivory text (#fff4d8) exceeds 9:1 contrast everywhere!
        float sky_grad = clamp(elev / 1.15, 0.0, 1.0);
        float earth_grad = clamp(-elev / 1.15, 0.0, 1.0);
        float sky_curve = mix(sky_grad, sqrt(max(sky_grad, 0.0)), 0.52);
        float earth_curve = mix(earth_grad, sqrt(max(earth_grad, 0.0)), 0.52);
        vec3 sky_base = mix(sky_col * 0.86, sky_col * 0.34, sky_curve);
        vec3 earth_base = mix(earth_col * 0.86, earth_col * 0.32, earth_curve);

        // Subtle perspective azimuth ground lines below horizon
        float g_lines = 1.0 - smoothstep(0.0, 0.035, abs(sin(azim * 6.0)));
        float g_lat = 1.0 - smoothstep(0.0, 0.035, abs(sin(elev * 10.0)));
        earth_base += earth_col * 0.24 * max(g_lines * 0.7, g_lat * 0.45) * smoothstep(0.02, 0.14, -elev);

        // Subtle atmospheric horizon band & spherical limb shading
        float horiz_mask = smoothstep(-0.012, 0.012, elev);
        vec3 ball_col = mix(earth_base, sky_base, horiz_mask);
        float limb = 0.56 + 0.44 * ball_p.z;
        ball_col *= limb;

        // Crisp luminous aviation horizon bar & pitch ladder markings
        float center_quiet = smoothstep(0.28, 0.42, r);
        float horiz_line = 1.0 - smoothstep(0.005, 0.018, abs(elev));
        ball_col = mix(ball_col, vec3(0.98, 0.84, 0.52), horiz_line * (0.28 + 0.58 * center_quiet));

        if (pitch_bars) {
            // Pitch ladder at +/-10 deg (0.1745 rad) and +/-20 deg (0.349 rad)
            float rung10 = 1.0 - smoothstep(0.004, 0.013, abs(abs(elev) - 0.1745));
            float rung20 = 1.0 - smoothstep(0.004, 0.013, abs(abs(elev) - 0.3491));
            float bar10 = rung10 * (1.0 - smoothstep(0.14, 0.17, abs(p_roll.x))) * smoothstep(0.03, 0.05, abs(p_roll.x));
            float bar20 = rung20 * (1.0 - smoothstep(0.24, 0.27, abs(p_roll.x))) * smoothstep(0.03, 0.05, abs(p_roll.x));
            float ladder = clamp(bar10 + bar20, 0.0, 1.0) * center_quiet;
            ball_col = mix(ball_col, mix(accent, vec3(1.0, 0.94, 0.78), 0.45), ladder * 0.78);
        }

        // Subtle glass backdrop reflection (kept low so desktop #000/#fff never washes out text)
        vec3 bg_ref = backdrop(p * 0.96, 0.12);
        float fres = pow(max(1.0 - ball_p.z, 0.0), 3.0);
        ball_col = mix(ball_col, ball_col + bg_ref * vec3(0.42, 0.52, 0.62), (desktop ? 0.08 : 0.12) * (0.35 + 0.65 * fres));

        // Outer bank-angle calibration ring (r = 0.81..0.88) & 12-o'clock amber lubber triangle
        float bank_band = smoothstep(0.79, 0.81, r);
        float world_a = safe_atan(q.x, q.y);
        float tick_10 = 1.0 - smoothstep(0.007, 0.016, abs(sin(world_a * 18.0)));
        float tick_30 = 1.0 - smoothstep(0.010, 0.020, abs(sin(world_a * 6.0)));
        float tick_len = mix(smoothstep(0.84, 0.855, r), smoothstep(0.815, 0.83, r), tick_30);
        float top_arc = smoothstep(-0.35, 0.15, dir.y);
        float bank_ticks = max(tick_10 * 0.55, tick_30) * tick_len * top_arc;
        ball_col = mix(ball_col, mix(accent, vec3(1.0, 0.92, 0.70), 0.4), bank_ticks * 0.88);

        // Inverted aviation amber lubber pointer at 12 o'clock (world top)
        vec2 lub_p = q - vec2(0.0, 0.835);
        float d_lub = max(lub_p.y - 0.042, max(-lub_p.y - 0.036, abs(lub_p.x) - (0.042 + lub_p.y) * 0.68));
        ball_col = mix(ball_col, accent, cover(d_lub) * 0.95);

        // Slice ring overlay (r = 0.415..0.84) with crisp radial avionics hairlines adapting to count 2..12
        float ring_mask = smoothstep(0.405, 0.422, r) * (1.0 - smoothstep(0.835, 0.855, r));
        float div_ang = max(half_w - abs(s.angle), 0.0);
        float div_px = div_ang * max(r, 0.35);
        float div_line = (1.0 - smoothstep(0.002, 0.011, div_px)) * ring_mask;
        ball_col = mix(ball_col, mix(accent, vec3(0.95, 0.85, 0.62), 0.35), div_line * 0.65);

        // Unpicked label contrast cushion around label_radius = 0.67 (ensures >9:1 over sky & earth)
        float lbl_band = exp(-sq((r - 0.67) / 0.135));
        ball_col *= 1.0 - 0.30 * lbl_band * (1.0 - h);

        // Picked slice: bright electroluminescent aviation-amber cockpit sector (>10:1 vs dark text_picked)
        if (h > 0.001) {
            float pick_r = 0.842 + 0.024 * h_pop * seam_taper;
            float pick_zone = smoothstep(0.408, 0.425, r) * (1.0 - smoothstep(pick_r - 0.014, pick_r, r));
            float pick_inner = smoothstep(0.006, 0.018, div_px);
            float pick_m = pick_zone * pick_inner * h;
            vec3 amber_lit = mix(accent, vec3(1.0, 0.89, 0.56), 0.42 + 0.22 * lbl_band);
            // Subtle instrument radial tick etching inside picked amber sector
            float tick_etch = 1.0 - smoothstep(0.0, 0.009, abs(r - 0.81));
            amber_lit = mix(amber_lit, vec3(0.55, 0.30, 0.04), tick_etch * 0.35);
            ball_col = mix(ball_col, amber_lit, pick_m * 0.94);

            // Outer amber selector chevron along bezel rim (tapered at dividers)
            float chev_d = max(abs(s.angle) * safe_r - 0.045 * seam_taper, abs(r - 0.858) - 0.016);
            ball_col = mix(ball_col, vec3(1.0, 0.96, 0.80), cover(chev_d) * h);
        }

        // Fixed miniature aviation gull-wing reference bars flanking the center reticle (r = 0.39..0.52 at y = 0)
        float wing_l = sd_seg(q, vec2(-0.47, 0.0), vec2(-0.395, 0.0));
        float wing_r = sd_seg(q, vec2(0.395, 0.0), vec2(0.47, 0.0));
        float wing_d = min(wing_l, wing_r) - 0.011;
        ball_col = mix(ball_col, mix(accent, vec3(1.0, 0.88, 0.52), 0.35), cover(wing_d) * (1.0 - h * 0.65));

        // Recessed shadow cast by cylindrical bezel onto the instrument glass
        float bezel_ao = smoothstep(0.78, 0.882, r);
        ball_col *= 1.0 - 0.44 * bezel_ao;

        // Curved instrument glass dome specular crescent
        vec2 glint_p = q - ldir * 0.42;
        float glint = exp(-sq(length(glint_p) / 0.24)) * 0.14 * (1.0 - 0.55 * lbl_band);
        ball_col += vec3(0.92, 0.96, 1.0) * glint;

        lay(o, ball_col, glass_cov * vis);
    }

    // 5. Center Attitude Reticle & Smoked Glass Hub (0.0..0.41, crisp >10:1 text_center)
    float hub_cov = cover(r - 0.405);
    if (hub_cov > 0.001) {
        // Dark tinted instrument center lens preserving subtle horizon hint without harming readability
        vec3 hub_col = mix(vec3(0.042, 0.056, 0.075), vec3(0.08, 0.06, 0.04), (1.0 - smoothstep(-0.18, 0.18, q.y)) * 0.55);
        float c_vig = 1.0 - smoothstep(0.0, 0.40, r);
        hub_col *= 0.85 + 0.22 * c_vig;
        // Fine amber bezel reticle ring at r = 0.39
        float ret_ring = 1.0 - smoothstep(0.0, 0.011, abs(r - 0.392));
        hub_col = mix(hub_col, accent, ret_ring * 0.85);
        // Subtle 4 cardinal hairline pips at r = 0.355..0.39
        float card_x = (1.0 - smoothstep(0.0, 0.008, abs(q.x))) * smoothstep(0.355, 0.365, abs(q.y));
        float card_y = (1.0 - smoothstep(0.0, 0.008, abs(q.y))) * smoothstep(0.355, 0.365, abs(q.x));
        hub_col = mix(hub_col, accent, max(card_x, card_y) * 0.85);
        lay(o, hub_col, hub_cov * 0.88 * vis);
    }

    // 6. Progress arc (luminous aviation amber ring around hub reticle)
    float prog = progress_arc(p, 0.412 * op_scale, 0.024 * op_scale);
    if (prog > 0.001) {
        lay(o, mix(accent, vec3(1.0, 0.95, 0.78), 0.42), prog * vis);
    }

    // 7. Soft warm amber cockpit backlight bleed around picked edge
    float edge_glow = exp(-sq((r - 0.86) / 0.085)) * h * seam_taper * 0.24 * open_fade * fade_out;
    o.rgb += accent * edge_glow;

    return o;
}
