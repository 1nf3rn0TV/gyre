float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

vec2 star4_sdf_facet(vec2 v, float r_base, float r_tip, float half_w) {
    float ax = abs(v.x);
    float ay = abs(v.y);
    float u = max(ax, ay);
    float w = min(ax, ay);
    vec2 n = normalize(vec2(half_w, max(r_tip - r_base, 0.01)));
    float d_edge = dot(vec2(u - r_base, w - half_w), n);
    float d = max(d_edge, r_base - u - 0.06);
    float side = (ax > ay) ? ((v.x * v.y >= 0.0) ? 1.0 : -1.0) : ((v.x * v.y >= 0.0) ? -1.0 : 1.0);
    return vec2(d, side);
}

vec3 shade_brass(vec3 base_c, vec2 dir, vec2 ldir, float r, float a, float pat_amt) {
    float aniso = abs(dot(dir, vec2(-ldir.y, ldir.x)));
    float spec = pow(max(1.0 - aniso, 0.0001), 3.2);
    float lathe = 0.94 + 0.06 * sin(r * 195.0 + sin(a * 6.0) * 0.5);
    float lit = 0.62 + 0.44 * dot(dir, ldir);
    vec3 col = base_c * lathe * lit;
    col = mix(col, patina * 0.85, clamp(pat_amt, 0.0, 0.65));
    col += mix(base_c, vec3(1.0, 0.96, 0.84), 0.65) * spec * 0.48;
    return col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.051, 0.094, 0.141);
    float vig = 1.0 - smoothstep(0.25, 1.9, r);
    vec3 col = base * (0.72 + 0.36 * vig);
    float grain = fbm(p * 3.4);
    col += vec3(0.012, 0.020, 0.028) * (grain - 0.5);
    // Faint nautical chart rhumb lines and meridian circles
    float a = safe_atan(p.x, p.y);
    float rhumb = 1.0 - smoothstep(0.0, 0.012, abs(sin(a * 6.0)) * max(r, 0.1));
    float lat_r = 1.0 - smoothstep(0.0, 0.006, abs(r - 1.34));
    float chart = clamp(rhumb * 0.35 + lat_r * 0.65, 0.0, 1.0) * smoothstep(0.95, 1.25, r) * (1.0 - smoothstep(1.38, 1.80, r));
    col += vec3(0.22, 0.19, 0.12) * chart * 0.35;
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
    float turn = (1.0 - open) * 0.42;
    float a = safe_atan(q.x, q.y) - turn;
    float aa = max(1.5 / max(radius, 1.0), 0.003);

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    vec2 raw_l = mix(vec2(-0.56, 0.83), mouse * 0.72 + vec2(-0.24, 0.76), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);
    float fade_out = 1.0 - smoothstep(1.38, 1.64, raw_r);

    // Rotate star frame with opening unfurl so compass rose settles into North-up alignment
    vec2 qs = rot2(q, turn);

    // 1. Soft drop shadow beneath compass star & sextant limb
    vec2 card_sf = star4_sdf_facet(qs, 0.94, 1.28, 0.165);
    vec2 inter_sf = star4_sdf_facet(rot2(qs, 0.78539816), 0.94, 1.15, 0.125);
    float d_star_union = min(card_sf.x, inter_sf.x);
    float d_silhouette = min(r - 1.035, d_star_union);

    // Sculpted curved brass sextant index arc on lower-right limb (angle ~ 1.86..2.90 rad)
    float limb_a = safe_atan(qs.x, qs.y);
    float d_limb_arc = max(abs(r - 1.105) - 0.042, (abs(limb_a - 2.38) - 0.52) * safe_r);
    // Brass clamping micrometer screw centered on the sextant limb
    vec2 clamp_p = rot2(qs, 2.38) - vec2(0.0, 1.19);
    float d_clamp = max(abs(clamp_p.x) - 0.048, abs(clamp_p.y) - 0.055) - 0.012;
    float d_sextant = min(d_limb_arc, d_clamp);
    float d_all_outer = min(d_silhouette, d_sextant);

    float sh = (1.0 - smoothstep(-0.02, 0.30, d_all_outer)) * 0.45 * fade_out * vis;
    lay(o, vec3(0.02, 0.03, 0.045), sh);

    // 2. Curved brass sextant index limb & micrometer tangent screw (lower-right asymmetry)
    float sext_cov = cover(d_sextant);
    if (sext_cov > 0.001) {
        vec3 scol = shade_brass(accent * 0.88, dir, ldir, r, a, 0.18);
        // Fine engraved vernier graduations along the sextant arc
        float vern = smoothstep(0.84, 0.96, cos(limb_a * 90.0)) * smoothstep(1.075, 1.082, r) * (1.0 - smoothstep(1.128, 1.138, r));
        scol = mix(scol, vec3(0.10, 0.08, 0.05), vern * 0.75);
        // Knurled drum grooves on the clamping screw
        if (cover(d_clamp) > 0.001) {
            float knurl = 0.86 + 0.14 * sin(clamp_p.x * 165.0);
            scol *= knurl;
        }
        float s_hi = 1.0 - smoothstep(0.0, 0.012, abs(d_sextant + 0.008));
        scol += vec3(1.0, 0.95, 0.80) * s_hi * 0.32;
        lay(o, scol, sext_cov * vis);
    }

    // 3. Protruding intercardinal & cardinal faceted 3D brass compass-rose star spires
    float inter_cov = cover(inter_sf.x);
    if (inter_cov > 0.001) {
        vec3 base_i = inter_sf.y > 0.0 ? accent * 0.95 : mix(accent * 0.44, patina * 0.75, 0.42);
        vec3 icol = shade_brass(base_i, dir, ldir, r, a, 0.12);
        float edge_hi = 1.0 - smoothstep(0.0, 0.011, abs(inter_sf.x + 0.006));
        icol += vec3(1.0, 0.95, 0.80) * edge_hi * 0.28;
        lay(o, icol, inter_cov * vis);
    }

    float card_cov = cover(card_sf.x);
    if (card_cov > 0.001) {
        // Bold two-tone cartographic chisel relief: sunlit gilded brass vs oxidized antique verdigris-bronze
        vec3 base_c = card_sf.y > 0.0 ? mix(accent * 1.10, vec3(1.0, 0.93, 0.72), 0.22) : mix(accent * 0.42, patina * 0.72, 0.48);
        vec3 ccol = shade_brass(base_c, dir, ldir, r, a, 0.08);
        float edge_hi = 1.0 - smoothstep(0.0, 0.012, abs(card_sf.x + 0.007));
        ccol += vec3(1.0, 0.96, 0.82) * edge_hi * 0.36;
        // North spire ruby-lacquer cartographic accent near top tip (qs.y > 1.04)
        float is_north = smoothstep(1.04, 1.12, qs.y) * (1.0 - smoothstep(0.06, 0.11, abs(qs.x)));
        ccol = mix(ccol, vec3(0.72, 0.16, 0.14), is_north * 0.55);
        lay(o, ccol, card_cov * vis);
    }

    // 4. Aged antique ivory parchment compass card & royal maritime picked slice (r = 0.41..0.955)
    float card_plate_cov = cover(max(0.405 - r, r - 0.958));
    if (card_plate_cov > 0.001) {
        // Handmade rag parchment texture (2 fbm calls max)
        float f1 = fbm(q * 6.5);
        float f2 = fbm(q * 15.0 + vec2(4.2, 1.7));
        float paper_grain = (f1 - 0.5) * 0.08 + (f2 - 0.5) * 0.04;
        float foxing = smoothstep(0.55, 0.95, r) * 0.16 * clamp(aging, 0.0, 1.2);
        vec3 vellum = parchment * (0.98 + paper_grain * clamp(aging, 0.0, 1.2));
        vellum = mix(vellum, vec3(0.70, 0.56, 0.36), foxing);
        // Subtle sunlit parchment warmth
        vellum *= 0.93 + 0.07 * dot(dir, ldir);

        // Engraved sepia cartographic circles & subtle rhumb rays on parchment
        float ring_in = 1.0 - smoothstep(0.0, aa * 1.5, abs(r - 0.468));
        float ring_out = 1.0 - smoothstep(0.0, aa * 1.5, abs(r - 0.892));
        float ring_out2 = 1.0 - smoothstep(0.0, aa * 1.3, abs(r - 0.916));
        float deg_ticks = smoothstep(0.84, 0.96, cos(a * 72.0)) * smoothstep(0.892, 0.898, r) * (1.0 - smoothstep(0.920, 0.928, r));
        float card_ticks = smoothstep(0.92, 0.98, cos(a * 12.0)) * smoothstep(0.870, 0.876, r) * (1.0 - smoothstep(0.924, 0.930, r));
        float ink_marks = clamp((ring_in + ring_out + ring_out2 * 0.7) * 0.48 + deg_ticks * 0.58 + card_ticks * 0.82, 0.0, 1.0);
        vec3 ink_sepia = vec3(0.15, 0.17, 0.22);
        vellum = mix(vellum, ink_sepia, ink_marks * 0.72);

        // Subtle inner star rose watermark around r = 0.42..0.52
        float rose_rays = 0.5 + 0.5 * cos(a * 16.0);
        float rose_band = smoothstep(0.415, 0.430, r) * (1.0 - smoothstep(0.475, 0.505, r));
        vellum = mix(vellum, mix(vellum * 0.84, accent * 0.78, 0.35), rose_rays * rose_band * 0.45);

        // Picked slice: deep Prussian maritime enamel with gilded cartographic border
        vec3 enam_base = marine_blue * (0.86 + 0.22 * (1.0 - abs(r - 0.70) * 1.6));
        enam_base += vec3(0.03, 0.06, 0.10) * (f1 - 0.5);
        enam_base = mix(enam_base, accent * 1.15, ink_marks * 0.65);

        float edge_ang = 0.5 * s.width - abs(s.angle);
        float edge_d = edge_ang * safe_r;
        float gold_trim = (1.0 - smoothstep(0.008, 0.022, edge_d)) * smoothstep(0.435, 0.460, r) * (1.0 - smoothstep(0.895, 0.920, r));
        enam_base = mix(enam_base, mix(accent, vec3(1.0, 0.95, 0.78), 0.38), gold_trim * 0.85);

        vec3 dial_col = mix(vellum, enam_base, h);

        // Crisp slice divider rhumb lines (works for any count 2..12)
        float div_line = 1.0 - smoothstep(0.003, 0.009, edge_d);
        vec3 div_c = mix(vec3(0.24, 0.21, 0.17), mix(accent, vec3(1.0, 0.92, 0.72), 0.30), h * 0.85);
        dial_col = mix(dial_col, div_c, div_line * 0.82);

        // Recessed inner/outer binnacle bezel shadow on parchment
        float binn_ao = smoothstep(0.410, 0.445, r) * (1.0 - smoothstep(0.922, 0.958, r));
        dial_col *= mix(0.74, 1.0, binn_ao);

        lay(o, dial_col, card_plate_cov * vis);
    }

    // 5. Liquid-damped compass needle tracking mouse (delicate across labels, bold pointer on degree track)
    if (needle_on) {
        float idle_a = 0.09 * sin(time * 1.15) + 0.04 * sin(time * 2.6);
        float target_a = safe_atan(mouse.x, mouse.y);
        float needle_a = mix(idle_a, target_a, smoothstep(0.0, 0.6, mouse_on));
        vec2 np = rot2(q, needle_a);
        // Sculpted diamond pointer tip riding along outer compass track (r = 0.82..0.95) + slender brass shaft
        float tip_u = np.y - 0.83;
        float tip_w = mix(0.038, 0.003, clamp(tip_u / 0.125, 0.0, 1.0));
        float d_north_tip = max(abs(np.x) - tip_w, max(-tip_u, tip_u - 0.125));
        // Tail counterweight arrow on opposite side (np.y in -0.94..-0.83)
        float tail_u = -np.y - 0.83;
        float tail_w = mix(0.026, 0.004, clamp(tail_u / 0.105, 0.0, 1.0));
        float d_south_tail = max(abs(np.x) - tail_w, max(-tail_u, tail_u - 0.105));
        // Hairline gilded shaft spanning inner ring (kept super thin & semi-transparent over label zone)
        float d_shaft = max(abs(np.x) - 0.007, max(0.415 - abs(np.y), abs(np.y) - 0.845));

        // Soft cast shadow on parchment card beneath needle
        vec2 np_sh = rot2(q - vec2(0.012, -0.012), needle_a);
        float sh_tip_u = np_sh.y - 0.83;
        float sh_tip_w = mix(0.038, 0.003, clamp(sh_tip_u / 0.125, 0.0, 1.0));
        float d_sh_n = max(abs(np_sh.x) - sh_tip_w, max(-sh_tip_u, sh_tip_u - 0.125));
        lay(o, vec3(0.05, 0.05, 0.06), cover(d_sh_n - 0.004) * 0.30 * vis);

        float shaft_cov = cover(d_shaft);
        if (shaft_cov > 0.001) {
            // Subtle around label_radius = 0.70 so slice text remains 100% legible
            float clear_label = 1.0 - 0.68 * (1.0 - smoothstep(0.06, 0.16, abs(r - 0.70)));
            lay(o, accent * 0.92, shaft_cov * 0.45 * clear_label * vis);
        }

        float n_cov = cover(d_north_tip);
        if (n_cov > 0.001) {
            vec3 n_col = np.x >= 0.0 ? vec3(0.84, 0.22, 0.16) : vec3(0.56, 0.11, 0.09);
            n_col += vec3(0.25, 0.15, 0.10) * (1.0 - smoothstep(0.0, 0.010, abs(np.x)));
            lay(o, n_col, n_cov * vis);
        }

        float s_cov = cover(d_south_tail);
        if (s_cov > 0.001) {
            vec3 t_col = np.x >= 0.0 ? accent * 1.08 : accent * 0.58;
            lay(o, t_col, s_cov * vis);
        }
    }

    // 6. Floating binnacle fluid bubble opposite mouse near outer bezel (bending backdrop())
    vec2 bub_dir = mouse_on > 0.01 ? -mouse / max(length(mouse), 0.0001) : vec2(-0.55, 0.83);
    vec2 bub_center = bub_dir * 0.855 + vec2(0.018 * sin(time * 1.4), 0.018 * cos(time * 1.1));
    vec2 bp = q - bub_center;
    float br = length(bp);
    float bub_cov = cover(br - 0.044);
    if (bub_cov > 0.001) {
        vec3 bg_bub = backdrop(p - bp * 1.4, 0.03);
        float b_rim = 1.0 - smoothstep(0.028, 0.044, br);
        float b_ring = 1.0 - smoothstep(0.0, 0.009, abs(br - 0.040));
        float b_spec = 1.0 - smoothstep(0.0, 0.016, length(bp - ldir * 0.018));
        vec3 b_col = mix(bg_bub * 0.55 + vec3(0.45, 0.46, 0.42), vec3(0.96, 0.98, 1.0), 0.30);
        b_col = mix(b_col, vec3(0.18, 0.22, 0.24), b_ring * 0.55);
        b_col += vec3(1.0, 0.99, 0.95) * b_spec * 0.85;
        lay(o, b_col, bub_cov * (0.28 + 0.42 * (1.0 - b_rim)) * vis);
    }

    // 7. Heavy turned antique brass compass bezel ring (r = 0.945 .. 1.038)
    float bezel_cov = cover(max(0.945 - r, r - 1.038));
    if (bezel_cov > 0.001) {
        float u_b = clamp((r - 0.945) / 0.093, 0.0, 1.0);
        float pat_groove = (1.0 - smoothstep(0.0, 0.016, abs(r - 0.965))) * 0.52;
        vec3 bcol = shade_brass(accent, dir, ldir, r, a, pat_groove);
        bcol *= 0.70 + 0.42 * sin(u_b * 3.14159265);
        // Inner and outer polished brass chamfers
        float hi_in = 1.0 - smoothstep(0.0, 0.009, abs(r - 0.950));
        float hi_out = 1.0 - smoothstep(0.0, 0.009, abs(r - 1.032));
        bcol += vec3(1.0, 0.96, 0.82) * (hi_in * 0.36 + hi_out * 0.30);

        // Per-slice brass vernier sighting pip centered at s.angle == 0.0 (adapts to any count 2..12)
        vec2 vp = vec2(s.angle * 0.992, r - 0.992);
        float v_r = length(vp);
        float v_cov = cover(v_r - 0.020);
        vec3 v_col = mix(patina * 1.15, vec3(1.0, 0.94, 0.72), h);
        bcol = mix(bcol, v_col, v_cov * 0.92);

        // Highlight picked slice bezel arc
        bcol = mix(bcol, mix(accent, vec3(1.0, 0.95, 0.78), 0.35), h * 0.36);
        lay(o, bcol, bezel_cov * vis);
    }

    // 8. Centre turned brass gimbal collar & opaque maritime navy enamel hub (0.0 .. 0.422)
    float hub_bez_cov = cover(max(0.376 - r, r - 0.422));
    if (hub_bez_cov > 0.001) {
        float u_h = clamp((r - 0.376) / 0.046, 0.0, 1.0);
        vec3 hcol = shade_brass(accent * 1.04, dir, ldir, r, a, 0.14);
        hcol *= 0.70 + 0.42 * sin(u_h * 3.14159265);
        lay(o, hcol, hub_bez_cov * vis);
    }

    // Engraved golden azimuth progress arc on gimbal ring
    float prog_cov = progress_arc(p, 0.399 * op_scale, 0.017 * op_scale);
    if (prog_cov > 0.001) {
        vec3 pcol = mix(accent, vec3(1.0, 0.96, 0.82), 0.55);
        lay(o, pcol, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.34 * vis;
    }

    // Opaque deep Prussian-navy gimbal centre hub (high contrast for text_center on any desktop)
    float core_cov = cover(r - 0.380);
    if (core_cov > 0.001) {
        vec3 core_col = vec3(0.071, 0.137, 0.208);
        float inner_trim = 1.0 - smoothstep(0.0, aa * 1.5, abs(r - 0.352));
        core_col = mix(core_col, accent * 0.85, inner_trim * 0.55);
        core_col *= 0.84 + 0.16 * (1.0 - smoothstep(0.25, 0.380, r));
        lay(o, core_col, core_cov * vis);
    }

    // 9. Soft sunlit brass glint on picked bezel & binnacle dome glass sheen (fades before r = 1.65)
    float pick_aura = exp(-abs(r - 1.035) * 14.0) * h_pop * fade_out * vis;
    o.rgb += accent * pick_aura * 0.22;

    float dome_glare = exp(-abs(dot(q, vec2(0.58, -0.81)) - 0.38) * 9.0) * cover(r - 0.95) * (1.0 - core_cov);
    o.rgb += vec3(1.0, 0.97, 0.90) * dome_glare * 0.055 * vis;

    return o;
}
