const float OPEN_TURN = 0.3927;

float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? 0.00001 : x);
}

// Count-adaptive rounded annular sector SDF (clean for count 2..12)
float sd_sector_tile(float r, float ang, float half_w, float r_in, float r_out, float gap, float cr) {
    float div_ang = max(half_w - abs(ang), 0.0);
    float d_div = r * sin(div_ang);
    float max_cr = max(0.004, min(0.42 * max(r_in * sin(min(half_w, 1.25)) - gap, 0.008), 0.45 * (r_out - r_in)));
    float rad = min(cr, max_cr);
    float dr = max((r_in + rad) - r, r - (r_out - rad));
    float dw = (gap + rad) - d_div;
    vec2 q = vec2(dr, dw);
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
}

// Curved pill/capsule SDF for a Glyph LED strip along a slice arc
float sd_glyph_bar(float r, float ang, float r_mid, float half_thick, float half_span) {
    float ang_clamp = clamp(abs(ang), 0.0, half_span);
    vec2 p_loc = vec2(r * sin(abs(ang)), r * cos(abs(ang)));
    vec2 c_loc = vec2(r_mid * sin(ang_clamp), r_mid * cos(ang_clamp));
    return length(p_loc - c_loc) - half_thick;
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Minimalist Nothing OS dark dot-matrix engineering grid
    vec2 grid = fract(p * 11.0) - 0.5;
    float dot_d = length(grid);
    float dot_m = (1.0 - smoothstep(0.038, 0.058, dot_d)) * 0.075;
    float vig = smoothstep(0.25, 1.75, r);
    vec3 base = mix(vec3(0.068, 0.074, 0.088), vec3(0.042, 0.045, 0.055), vig);
    base += vec3(0.55, 0.58, 0.65) * dot_m * (1.0 - 0.45 * vig);
    return clamp(base, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float appear = smoothstep(0.0, 0.14, open);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);

    float inv_scale = 1.0 / max(mix(0.84, 1.0, clamp(open, 0.0, 1.0)), 0.01);
    vec2 q = p * inv_scale;
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(q, turn);
    float half_w = max(0.5 * s.width, 0.001);
    float h = clamp(s.heat, 0.0, 1.0);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);

    // Global slice hover energy + continuous polycarbonate LED bleed across dividers
    float any_pick = 0.0;
    float poly_bloom = 0.0;
    float slice_step = TAU / max(count, 2.0);
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float hi = clamp(heat(float(i)), 0.0, 1.0);
        any_pick = max(any_pick, hi);
        if (hi > 0.005) {
            float sa = float(i) * slice_step + turn;
            vec2 bar_pt = vec2(sin(sa), cos(sa)) * 0.892;
            float d_bar_pt = length(q - bar_pt);
            poly_bloom += hi * exp(-sq(d_bar_pt * 4.2));
        }
    }

    // Continuous studio lighting direction (subtly tilted by mouse)
    vec2 ldir_def = normalize(vec2(-0.55, 0.83));
    vec2 m_dir = mouse / max(length(mouse), 0.001);
    vec2 ldir = normalize(mix(ldir_def, mix(ldir_def, m_dir, 0.35), mouse_on * 0.7));

    vec4 o = vec4(0.0);

    // 1. Soft dark chassis contact shadow (gives crisp edge over #ffffff desktops)
    float outer_r = 1.014;
    float sh_r = length(q - vec2(0.0, -0.018));
    float sh_a = (1.0 - smoothstep(outer_r - 0.02, outer_r + 0.14, sh_r)) * 0.30 * fade_out;
    lay(o, vec3(0.02, 0.025, 0.035), sh_a * appear);

    // 2. Frosted smoked transparent polycarbonate main housing (r = 0.0..1.014)
    float housing_cov = cover(rq - outer_r);
    if (housing_cov > 0.001) {
        vec2 n_q = q / max(rq, 0.0001);
        // Subtle optical refraction near the molded polycarbonate perimeter bevel
        float bevel_band = smoothstep(0.925, outer_r, rq);
        vec2 refr_off = n_q * bevel_band * 0.028 * frost_amt;
        vec3 bg_frost = backdrop(p + refr_off, 0.24 * frost_amt);
        float bg_lum = dot(bg_frost, vec3(0.2126, 0.7152, 0.0722));

        // Adaptive smoked polycarbonate absorption: transparent feel yet guaranteed >10:1 label contrast
        float smoke_op = mix(0.76, 0.88, bg_lum);
        vec3 poly = mix(bg_frost * 0.34, chassis_col, smoke_op);

        // Micro-frosted polycarbonate surface grain (continuous in q)
        float grain_n = (noise(q * 110.0) - 0.5) * 0.016 * frost_amt;
        poly += vec3(grain_n);

        // Internal molded industrial design architecture under the frosted shell
        // Subtle outer flange step (r = 0.948..1.014)
        float flange = smoothstep(0.946, 0.954, rq);
        poly = mix(poly, poly * 1.18 + vec3(0.028, 0.032, 0.040), flange * 0.55);

        // Crisp concentric molded polycarbonate structural ribs (zero clutter near label_radius)
        float rib_outer = 1.0 - smoothstep(0.0, 1.35 * px, abs(rq - 0.948));
        float rib_glyph = 1.0 - smoothstep(0.0, 1.25 * px, abs(rq - 0.840));
        float rib_inner = 1.0 - smoothstep(0.0, 1.30 * px, abs(rq - 0.434));
        poly += vec3(0.16, 0.17, 0.20) * (rib_outer * 0.42 + rib_glyph * 0.18 + rib_inner * 0.30);

        // Clean symmetric divider channels etched inside the frosted shell (r = 0.440..0.942)
        float div_ang = max(half_w - abs(s.angle), 0.0);
        float d_div = rq * sin(div_ang);
        float in_ring = smoothstep(0.438, 0.448, rq) * (1.0 - smoothstep(0.936, 0.946, rq));
        float seam_groove = (1.0 - smoothstep(0.0, 0.008, d_div)) * in_ring;
        float seam_edge = (1.0 - smoothstep(0.0, 1.2 * px, abs(d_div - 0.006))) * in_ring;
        poly *= (1.0 - seam_groove * 0.34);
        poly += vec3(0.12, 0.13, 0.16) * seam_edge * 0.28;

        // Exposed precision Torx micro-screw bosses at slice dividers on the outer flange (slice-independent!)
        float screw_r = abs(rq - 0.978);
        float d_screw = length(vec2(screw_r, d_div));
        float screw_ring = (1.0 - smoothstep(0.011, 0.011 + 1.2 * px, d_screw)) -
            (1.0 - smoothstep(0.006, 0.006 + 1.2 * px, d_screw));
        float screw_core = 1.0 - smoothstep(0.005, 0.005 + 1.2 * px, d_screw);
        poly = mix(poly, vec3(0.28, 0.30, 0.34), clamp(screw_ring, 0.0, 1.0) * 0.65);
        poly = mix(poly, vec3(0.05, 0.055, 0.065), screw_core * 0.72);

        // Recessed calm label-bay polycarbonate shroud (r = 0.452..0.822)
        float d_bay = sd_sector_tile(rq, s.angle, half_w, 0.452, 0.822, 0.016, 0.030);
        float bay_cov = cover(d_bay);
        if (bay_cov > 0.001) {
            // Ultra-clean dark matte inner bay guarantees >12:1 contrast for text & text_picked
            vec3 bay_col = mix(poly, chassis_col * 0.86 + vec3(0.014, 0.016, 0.022), 0.72);
            // Crisp subtle frosted border illuminating cleanly on picked slice
            float bay_rim = (1.0 - smoothstep(0.0, 1.6 * px, abs(d_bay + 0.005))) * smoothstep(0.0, 0.004, -d_bay);
            bay_col += led_col * bay_rim * (0.07 + 0.34 * h);
            // Delicate internal lift from picked Glyph bar (kept dark enough for pure white text_picked!)
            bay_col += led_col * (0.032 * h) * smoothstep(0.55, 0.82, rq);
            poly = mix(poly, bay_col, bay_cov);
        }

        // Continuous internal frosted polycarbonate LED scatter from lit Glyph bar(s)
        poly += led_col * poly_bloom * 0.16 * glyph_glow * smoothstep(0.68, 0.96, rq);

        // Crisp specular polycarbonate rim highlight around the outer chamfer
        float rim_fresnel = smoothstep(0.972, outer_r, rq);
        float rim_spec = pow(max(dot(n_q, ldir) * 0.5 + 0.5, 0.0), 3.0);
        poly += vec3(0.65, 0.70, 0.80) * rim_fresnel * (0.14 + 0.38 * rim_spec);
        // Razor outer graphite border line so translucent housing stands crisp over #ffffff
        float outer_edge = smoothstep(outer_r - 2.0 * px, outer_r, rq);
        poly = mix(poly, vec3(0.26, 0.28, 0.32), outer_edge * 0.55);

        lay(o, clamp(poly, 0.0, 1.0), housing_cov * appear);
    }

    // 3. Inlaid Segmented Pure-White LED Glyph Light-Bars (r = 0.892, count-adaptive!)
    float bar_r = 0.892;
    float bar_thick = 0.021;
    // Adapt bar angular span cleanly from count=2 (refined architectural arc) to count=12 (crisp pill)
    float max_arc_half = min(half_w - 0.075, 0.58);
    float bar_span = max(max_arc_half, 0.045);
    float d_bar = sd_glyph_bar(rq, s.angle, bar_r, bar_thick, bar_span);

    // Recessed dark polycarbonate channel groove around each Glyph capsule
    float groove_cov = cover(d_bar - 0.009) * (1.0 - cover(d_bar - 0.001));
    if (groove_cov > 0.001) {
        lay(o, vec3(0.04, 0.045, 0.055), groove_cov * 0.78 * appear);
    }

    float bar_cov = cover(d_bar);
    if (bar_cov > 0.001) {
        // Unlit milky opal-grey diffuser vs razor-crisp pure-white ignited LED strip
        vec3 unlit_diffuser = vec3(0.24, 0.26, 0.30);
        float core_prof = smoothstep(0.0, bar_thick, -d_bar);
        unlit_diffuser *= (0.84 + 0.22 * core_prof);

        // Clean LED dot-matrix micro-segmentation inside the curved Glyph bar
        float seg_mask = 1.0;
        float ignite_sweep = h;
        if (dot_matrix) {
            float arc_pos = abs(s.angle) / max(bar_span, 0.01);
            float n_segs = max(floor(bar_span * 15.0), 3.0);
            float seg_coord = fract(abs(s.angle) / max(bar_span, 0.01) * n_segs);
            float seg_gap = smoothstep(0.07, 0.16, seg_coord) * (1.0 - smoothstep(0.84, 0.93, seg_coord));
            seg_mask = mix(0.68, 1.08, seg_gap);
            // Crisp center-outward LED cell ignition wave on pick
            ignite_sweep = smoothstep(arc_pos * 0.55 - 0.08, arc_pos * 0.55 + 0.18, h * 1.15);
        }

        float lit = ignite_sweep * h;
        vec3 bar_col = mix(unlit_diffuser, led_col * (0.94 + 0.16 * core_prof), lit);
        bar_col *= mix(1.0, seg_mask, 0.42 + 0.35 * lit);
        lay(o, clamp(bar_col, 0.0, 1.0), bar_cov * appear);

        // Pure-white luminous LED core overdrive when picked
        if (lit > 0.005) {
            o.rgb += led_col * lit * (0.36 + 0.22 * core_prof) * bar_cov * glyph_glow * appear * fade_out;
        }
    }

    // 4. Center Smoked Polycarbonate Core (r = 0.0..0.402, serene dark bed for text_center)
    float hub_r = 0.402;
    float hub_cov = cover(rq - hub_r);
    if (hub_cov > 0.001) {
        vec3 hub = chassis_col * 0.92 + vec3(0.012, 0.014, 0.018);
        // Subtle matte internal coil outline ring near hub perimeter (keeps center 0.0..0.32 pure)
        float coil_ring = 1.0 - smoothstep(0.0, 1.2 * px, abs(rq - 0.382));
        float hub_edge = 1.0 - smoothstep(0.0, 1.4 * px, abs(rq - (hub_r - 0.003)));
        hub += vec3(0.18, 0.20, 0.24) * (coil_ring * 0.22 + hub_edge * 0.48);
        lay(o, clamp(hub, 0.0, 1.0), hub_cov * appear);
    }

    // 5. The Iconic Single Nothing Red Dot (12 o'clock on inner hub bezel, unobstructed!)
    vec2 red_pos = vec2(0.0, 0.336);
    float d_red = length(q - red_pos);
    float red_r = 0.025;
    float red_bezel = cover(d_red - (red_r + 0.007));
    if (red_bezel > 0.001) {
        lay(o, vec3(0.04, 0.045, 0.055), red_bezel * 0.90 * appear);
    }
    float red_cov = cover(d_red - red_r);
    if (red_cov > 0.001) {
        // Tactile domed matte-gloss Nothing Red dot with subtle specular pip
        vec2 n_red = (q - red_pos) / max(red_r, 0.001);
        float dome = sqrt(max(1.0 - dot(n_red, n_red), 0.0));
        float spec = pow(max(dot(normalize(vec3(n_red, dome)), normalize(vec3(-0.45, 0.55, 0.70))), 0.0), 14.0);
        float pulse = 0.90 + 0.10 * sin(time * 2.4 * speed) * (0.4 + 0.6 * any_pick);
        vec3 rcol = accent * (0.86 + 0.24 * dome) * pulse + vec3(0.55) * spec * 0.45;
        lay(o, clamp(rcol, 0.0, 1.0), red_cov * appear);
    }
    // Delicate crimson halo around the single red dot
    float red_halo = exp(-sq(d_red * 15.0)) * (0.14 + 0.22 * any_pick) * glyph_glow;
    o.rgb += accent * red_halo * appear * fade_out;

    // 6. Segmented Glyph LED Progress Arc in the precision channel (r = 0.418)
    float prog_r = 0.418;
    float prog_track = 1.0 - smoothstep(0.006, 0.006 + 1.3 * px, abs(rq - prog_r));
    lay(o, vec3(0.20, 0.22, 0.26), prog_track * 0.45 * appear);

    float pa = progress_arc(q, prog_r, 0.015);
    if (pa > 0.001) {
        float ang_p = safe_atan(q.x, q.y);
        float dash = 1.0;
        if (dot_matrix) {
            float cell = fract((ang_p / TAU) * 48.0);
            dash = smoothstep(0.10, 0.22, cell) * (1.0 - smoothstep(0.78, 0.90, cell));
            dash = mix(0.35, 1.0, dash);
        }
        lay(o, led_col, pa * dash * 0.95 * appear);
        o.rgb += led_col * pa * dash * 0.28 * glyph_glow * appear * fade_out;
    }

    // 7. Continuous external frosted polycarbonate LED bloom (zero divider seam!)
    float ext_bloom = poly_bloom * smoothstep(0.82, 1.02, rq) * (1.0 - smoothstep(1.02, 1.34, rq));
    o.rgb += led_col * ext_bloom * 0.26 * glyph_glow * appear * fade_out;

    // Tapered tight specular rim highlight right outside lit Glyph bar
    float edge_taper = smoothstep(0.0, 0.22, 1.0 - u);
    float rim_catch = exp(-sq((rq - outer_r) * 32.0)) * h * edge_taper * 0.26 * glyph_glow;
    o.rgb += led_col * rim_catch * appear * fade_out;

    return o;
}
