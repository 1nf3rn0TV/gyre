float sq(float x) {
    return x * x;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 album = vec3(0.085, 0.098, 0.094);
    vec3 cloth = vec3(0.118, 0.130, 0.122);
    float lamp = 1.0 - smoothstep(0.25, 1.85, r);
    vec3 col = mix(album, cloth, lamp * 0.72);
    float linen_x = sin(p.x * 110.0) * 0.006;
    float linen_y = sin(p.y * 110.0) * 0.006;
    float fleck = (noise(p * 24.0) - 0.5) * 0.018;
    col += vec3(linen_x + linen_y + fleck);
    return clamp(col, 0.0, 1.0);
}

float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) + abs(y) < 0.00001 ? 0.00001 : 0.0));
}

vec2 safe_norm(vec2 v) {
    float l = length(v);
    return l > 0.0001 ? v / l : vec2(0.0, 1.0);
}

float sd_box(vec2 p, vec2 b) {
    vec2 d = abs(p) - b;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0);
}

float sd_stamp_perforated(vec2 q) {
    // Square 2.14 x 2.14 stamp with 16 semicircular perforation bites per side
    float half_s = 1.07;
    float pitch = 0.13375;
    float hole_r = 0.041;
    float d_base = sd_box(q, vec2(half_s, half_s)) - 0.006;

    float hx = (clamp(floor(q.x / pitch) + 0.5, -7.5, 7.5)) * pitch;
    float hy = q.y >= 0.0 ? half_s : -half_s;
    float d_h = length(q - vec2(hx, hy)) - hole_r;

    float vx = q.x >= 0.0 ? half_s : -half_s;
    float vy = (clamp(floor(q.y / pitch) + 0.5, -7.5, 7.5)) * pitch;
    float d_v = length(q - vec2(vx, vy)) - hole_r;

    float d_holes = min(d_h, d_v);
    return max(d_base, -d_holes);
}

float guilloche_pattern(vec2 q, float r, float ang) {
    // Banknote rose-engine interlocking lathe curves (pure integer angular multiples -> seamless)
    float w1 = sin(ang * 16.0 + sin(r * 52.0) * 1.45);
    float w2 = sin(ang * 16.0 - sin(r * 52.0) * 1.45);
    float w3 = sin(ang * 32.0 + r * 38.0);
    float w4 = sin(ang * 32.0 - r * 38.0);
    float braid_a = 1.0 - smoothstep(0.0, 0.24, abs(w1));
    float braid_b = 1.0 - smoothstep(0.0, 0.24, abs(w2));
    float fine_lace = (1.0 - smoothstep(0.0, 0.22, abs(w3))) * 0.45
                    + (1.0 - smoothstep(0.0, 0.22, abs(w4))) * 0.45;
    float box_wave = 1.0 - smoothstep(0.0, 0.28, abs(sin((q.x + q.y) * 42.0 + sin((q.x - q.y) * 18.0) * 1.3)));
    return clamp(max(max(braid_a, braid_b), fine_lace * 0.72) + box_wave * 0.18, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float op = clamp(open, 0.0, 1.35);
    float op01 = clamp(open, 0.0, 1.0);
    float vis = smoothstep(0.0, 0.22, op01);
    if (vis <= 0.001) {
        return vec4(0.0);
    }

    float sc = max(0.22 + 0.78 * op, 0.01);
    vec2 q = p / sc;
    float r = length(q);
    float ang = safe_atan(q.x, q.y);

    Slice s = slice_at(p, (1.0 - open) * 0.24);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float taper = 1.0 - sq(u);

    float t = time * speed;
    float fade_outer = 1.0 - smoothstep(1.42, 1.65, r_raw);

    vec2 m_dir = mouse_on > 0.5 ? safe_norm(mouse) : vec2(-0.52, 0.76);
    vec3 ldir = normalize(vec3(m_dir.x * 0.55, m_dir.y * 0.55, 0.82));

    // Slightly deckled cotton-rag paper micro-edge on perforated stamp silhouette
    float deckle = (noise(q * 65.0) - 0.5) * 0.0045;
    float d_stamp = sd_stamp_perforated(q) + deckle;

    vec4 o = vec4(0.0);

    // Crisp elevated paper drop-shadow (keeps cream stamp unmistakable on pure white desktops)
    float d_sh = sd_stamp_perforated(q - vec2(0.022, -0.028));
    float drop_sh = exp(-max(d_sh, 0.0) * 18.0) * (1.0 - smoothstep(0.0, 0.18, d_sh));
    drop_sh *= (desktop ? 0.56 : 0.42) * fade_outer * vis;
    lay(o, vec3(0.04, 0.036, 0.032), drop_sh);

    float cov_stamp = cover(d_stamp * sc) * vis;
    if (cov_stamp > 0.001) {
        // Cotton-rag archive paper base with fine fiber grain and aged vignette
        float fib_a = (fbm(q * 11.0 + vec2(2.3, -1.7)) - 0.5) * 0.055;
        float fib_b = (noise(q * 88.0) - 0.5) * 0.028;
        float paper_age = smoothstep(0.55, 1.32, r) * 0.065;
        vec3 paper = paper_col + vec3(fib_a + fib_b) - vec3(0.07, 0.08, 0.10) * paper_age;

        // Subtle deckle edge bevel and tooth-notch shading
        float edge_ao = 1.0 - smoothstep(0.0, 0.022, -d_stamp);
        paper *= 1.0 - edge_ao * 0.24;
        float crisp_rim = 1.0 - smoothstep(0.0, 0.005 + px * 1.6, abs(d_stamp));
        paper = mix(paper, paper_col * 0.44, crisp_rim * 0.72);

        vec3 col = paper;

        // Engraved outer rectangular banknote border frame (0.945 outer, 0.895 inner)
        float d_frame_out = sd_box(q, vec2(0.945, 0.945));
        float d_frame_in = sd_box(q, vec2(0.892, 0.892));
        float in_border = (1.0 - smoothstep(-0.004, 0.004, d_frame_out)) * smoothstep(-0.004, 0.004, d_frame_in);

        // Double steel-engraved rules
        float rule_outer = 1.0 - smoothstep(0.0, 0.008 + px * 1.4, abs(d_frame_out));
        float rule_mid = 1.0 - smoothstep(0.0, 0.0045 + px * 1.3, abs(d_frame_out + 0.018));
        float rule_inner = 1.0 - smoothstep(0.0, 0.007 + px * 1.4, abs(d_frame_in));

        // Banknote guilloche along the square border ribbon
        float border_wave = sin((q.x * 38.0 + sin(q.y * 24.0) * 1.6)) * sin((q.y * 38.0 + sin(q.x * 24.0) * 1.6));
        float border_lathe = (1.0 - smoothstep(0.0, 0.35, abs(border_wave))) * guilloche;
        vec3 deep_ink = ink_col * 0.86;
        vec3 border_ink = mix(deep_ink, mix(ink_col, paper_col, 0.48), border_lathe * 0.55);

        col = mix(col, border_ink, in_border * 0.92);
        col = mix(col, deep_ink * 0.72, max(rule_outer, max(rule_mid, rule_inner)) * 0.95);

        // Engraved spandrel field inside the square frame (r > 0.892 inside box)
        float in_field = 1.0 - smoothstep(-0.003, 0.003, d_frame_in);
        if (in_field > 0.001) {
            // Fine horizontal copperplate burin sky lines in spandrels
            float burin_h = 0.5 + 0.5 * sin(q.y * 195.0);
            float burin_v = 0.5 + 0.5 * sin(q.x * 195.0);
            float spandrel_g = guilloche_pattern(q, r, ang) * guilloche;
            vec3 spandrel_col = mix(paper * 0.96, mix(ink_col, paper, 0.52), (0.30 + 0.25 * burin_h + 0.22 * spandrel_g));

            // Four corner denomination starburst medallions at (+-0.755, +-0.755)
            vec2 corner_q = abs(q) - vec2(0.755, 0.755);
            float cr = length(corner_q);
            float ca = safe_atan(corner_q.x, corner_q.y);
            float star_rays = 0.5 + 0.5 * sin(ca * 12.0);
            float c_disc = 1.0 - smoothstep(0.095, 0.103, cr);
            float c_ring = 1.0 - smoothstep(0.0, 0.008 + px * 1.4, abs(cr - 0.100));
            float c_inner = 1.0 - smoothstep(0.052, 0.058, cr);
            vec3 corner_med = mix(deep_ink, mix(paper, accent, 0.22), star_rays * 0.45 * (1.0 - c_inner));
            corner_med = mix(corner_med, accent * 0.92, c_inner * 0.88);
            float c_dot = 1.0 - smoothstep(0.016, 0.022, cr);
            corner_med = mix(corner_med, paper_col, c_dot);
            spandrel_col = mix(spandrel_col, corner_med, c_disc * 0.92);
            spandrel_col = mix(spandrel_col, deep_ink * 0.75, c_ring * 0.92);

            col = mix(col, spandrel_col, in_field);

            // Outer circular guilloche lathe wreath framing the radial stamp wheel (r = 0.835..0.908)
            float r_wreath_out = 0.896 + 0.014 * hp * taper;
            float r_wreath_in = 0.832;
            float in_wreath = (1.0 - smoothstep(-0.004, 0.004, r - r_wreath_out)) * smoothstep(-0.004, 0.004, r - r_wreath_in);
            if (in_wreath > 0.001) {
                float wg = guilloche_pattern(q, r, ang) * guilloche;
                float scallops = 0.5 + 0.5 * sin(ang * 24.0 + r * 20.0);
                vec3 w_col = mix(deep_ink, paper_col, clamp(wg * 0.58 + scallops * 0.14, 0.0, 0.82));
                w_col = mix(w_col, mix(accent, paper_col, 0.35), h * taper * 0.48);
                col = mix(col, w_col, in_wreath * 0.96);
            }

            // Crisp twin circular engraved borders around the wheel plate
            float circ_out = 1.0 - smoothstep(0.0, 0.0065 + px * 1.4, abs(r - r_wreath_out));
            float circ_in = 1.0 - smoothstep(0.0, 0.0065 + px * 1.4, abs(r - r_wreath_in));
            col = mix(col, deep_ink * 0.65, max(circ_out, circ_in) * 0.95);

            // Main Engraved Radial Stamp Wheel (r = 0.405..0.832, adapts cleanly to count 2..12)
            float in_wheel = (1.0 - smoothstep(-0.003, 0.003, r - r_wreath_in)) * smoothstep(-0.003, 0.003, r - 0.405);
            if (in_wheel > 0.001) {
                // Fine intaglio engraving lines radiating cleanly
                float burin_rad = 0.5 + 0.5 * sin(r * 175.0 + sin(ang * 12.0) * 0.4);
                float burin_cross = 0.5 + 0.5 * sin(abs(s.angle) * 140.0 * max(r, 0.4));
                float label_calm = exp(-sq((r - 0.68) / 0.115));
                float g_sub = guilloche_pattern(q * 1.15, r, ang) * guilloche * (0.24 - 0.14 * label_calm);

                // Unpicked: deep engraved Treasury Ink ensuring >10:1 contrast with ivory text
                vec3 unpicked = mix(ink_col * 0.66, ink_col * 0.94, 0.35 + 0.32 * burin_rad + 0.18 * burin_cross);
                unpicked += vec3(0.05, 0.06, 0.05) * g_sub;

                // Picked: inverted collector's proof plate in embossed ivory paper + vermilion filigree (>11:1 with text_picked)
                vec3 picked = mix(paper_col, vec3(0.98, 0.94, 0.84), 0.35);
                picked -= vec3(0.07, 0.06, 0.05) * (1.0 - burin_rad) * (0.55 - 0.30 * label_calm);
                picked = mix(picked, mix(accent, paper_col, 0.68), g_sub * 0.75);

                // Raised intaglio ink specular sheen driven by mouse raking light
                float relief_grad = (burin_rad - 0.5) * 0.6 + (g_sub - 0.12) * 0.8;
                vec3 n_ink = normalize(vec3(cos(ang) * relief_grad * ink_relief, sin(ang) * relief_grad * ink_relief, 1.0));
                float raking = pow(max(dot(n_ink, normalize(ldir + vec3(0.0, 0.0, 1.0))), 0.0), 18.0) * ink_relief;
                unpicked += vec3(0.10, 0.15, 0.13) * raking * (1.0 - 0.55 * label_calm);
                picked += vec3(0.12, 0.10, 0.06) * raking * 0.5;

                vec3 w_fill = mix(unpicked, picked, h);

                // Picked sector inner vermilion engraved border frame (tapered seamlessly)
                float div_d = max(half_w - abs(s.angle), 0.0) * max(r, 0.35);
                float inner_frame = 1.0 - smoothstep(0.008, 0.017, div_d);
                float r_frame = max(1.0 - smoothstep(0.006, 0.016, r - 0.415),
                                    1.0 - smoothstep(0.006, 0.016, r_wreath_in - r));
                w_fill = mix(w_fill, accent, max(inner_frame, r_frame) * h * 0.88);

                // Crisp engraved slice divider rules with cream reserve line
                float div_paper = 1.0 - smoothstep(0.0, 0.0095 + px * 1.5, div_d);
                float div_hair = 1.0 - smoothstep(0.0, 0.0032 + px * 1.2, abs(div_d - 0.010));
                w_fill = mix(w_fill, paper_col * 0.94, div_paper * 0.92);
                w_fill = mix(w_fill, deep_ink * 0.68, div_hair * 0.88);

                // Engraved diamond bead at outer end of every divider
                float d_diam = abs(div_d) + abs(r - 0.812);
                float cov_diam = 1.0 - smoothstep(0.012, 0.018, d_diam);
                w_fill = mix(w_fill, mix(accent, paper_col, 0.25), cov_diam * 0.92);

                col = mix(col, w_fill, in_wheel);
            }
        }

        // Subtle wavy postmark cancellation lines + circular date ring on upper-right flank
        if (postmark_on) {
            float ink_mottle = 0.62 + 0.38 * noise(q * 28.0 + vec2(4.2, 1.9));
            float pm_mask = 0.0;

            // 5 parallel wavy cancellation bands sweeping from right edge inward
            float wave_y = q.y - 0.42 - 0.042 * sin(q.x * 13.5 + 0.6 + sin(t * 0.25) * 0.15);
            float band_x = smoothstep(0.08, 0.26, q.x) * (1.0 - smoothstep(0.98, 1.06, q.x));
            for (int i = 0; i < 5; i++) {
                float oy = (float(i) - 2.0) * 0.072;
                float d_line = abs(wave_y - oy);
                float l_cov = (1.0 - smoothstep(0.005, 0.0115 + px * 1.4, d_line)) * band_x;
                pm_mask = max(pm_mask, l_cov);
            }

            // Circular town-date cancellation ring overlapping top-right corner
            vec2 pm_c = vec2(0.56, 0.56);
            float pm_r = length(q - pm_c);
            float pm_ang = safe_atan(q.x - pm_c.x, q.y - pm_c.y);
            float pm_outer = 1.0 - smoothstep(0.005, 0.012 + px * 1.4, abs(pm_r - 0.32));
            float pm_inner = 1.0 - smoothstep(0.004, 0.010 + px * 1.4, abs(pm_r - 0.22));
            float pm_ticks = (1.0 - smoothstep(0.008, 0.018, abs(pm_r - 0.27)))
                           * smoothstep(0.35, 0.65, 0.5 + 0.5 * sin(pm_ang * 18.0));
            pm_mask = max(pm_mask, max(max(pm_outer, pm_inner), pm_ticks * 0.75));

            // Keep cancellation authentic yet gentle over the label zone so text stays crisp
            float pm_label_guard = 1.0 - 0.55 * exp(-sq((r - 0.68) / 0.11));
            float pm_alpha = pm_mask * ink_mottle * pm_label_guard * 0.58;
            col = mix(col, cancel_col, pm_alpha);
        }

        // Gentle studio paper curvature sheen
        float paper_sheen = clamp(dot(normalize(vec3(q.x * 0.14, q.y * 0.14, 1.0)), ldir), 0.0, 1.0);
        col *= 0.91 + 0.12 * paper_sheen;

        lay(o, clamp(col, 0.0, 1.0), cov_stamp * 0.995);
    }

    // Center Engraved Portrait Cartouche (0.0..0.405) - spotless deep treasury ink (zero s.id)
    float d_hub = r - 0.405;
    float cov_hub = cover(d_hub * sc) * vis;
    if (cov_hub > 0.001) {
        float fine_lathe = 0.5 + 0.5 * sin(r * 165.0);
        float edge_guil = guilloche_pattern(q * 1.3, r, ang) * smoothstep(0.28, 0.39, r) * guilloche;
        vec3 hub_col = mix(ink_col * 0.58, ink_col * 0.74, fine_lathe * 0.35);
        hub_col = mix(hub_col, mix(paper_col, ink_col, 0.45), edge_guil * 0.48);

        // Cream reserve collar + beaded lathe dots along r = 0.394
        float h_collar = 1.0 - smoothstep(0.0, 0.010 + px * 1.5, abs(r - 0.394));
        float h_beads = (1.0 - smoothstep(0.005, 0.011, abs(r - 0.376)))
                      * smoothstep(0.45, 0.75, 0.5 + 0.5 * sin(ang * 36.0));
        hub_col = mix(hub_col, paper_col * 0.94, h_collar * 0.92);
        hub_col = mix(hub_col, mix(paper_col, accent, 0.32), h_beads * 0.85);

        lay(o, clamp(hub_col, 0.0, 1.0), cov_hub * 0.995);
    }

    // Progress arc stamped in rich sealing vermilion ink around the central cartouche
    float prog = progress_arc(q, 0.417, 0.016) * vis;
    if (prog > 0.001) {
        float ink_grain = 0.88 + 0.12 * sin(ang * 72.0);
        lay(o, clamp(accent * ink_grain, 0.0, 1.0), prog * 0.98);
        o.rgb += accent * prog * 0.24 * op01 * fade_outer;
    }

    // Delicate warm highlight aura around hovered stamp edge
    float edge_glow = exp(-max(d_stamp, 0.0) * 20.0) * (1.0 - smoothstep(0.0, 0.18, d_stamp));
    o.rgb += mix(accent, paper_col, 0.45) * edge_glow * hp * taper * 0.22 * op01 * fade_outer * (1.0 - cov_stamp);

    return o;
}
