vec3 ground(vec2 p) {
    float r = length(p);
    // Deep charcoal tailor's wool-felt bench mat with subtle crosshatch weave
    float wx = sin(p.x * 84.0) * 0.5 + 0.5;
    float wy = sin(p.y * 84.0) * 0.5 + 0.5;
    float wool = noise(p * 26.0);
    vec3 mat_a = vec3(0.062, 0.078, 0.115);
    vec3 mat_b = vec3(0.088, 0.106, 0.148);
    vec3 col = mix(mat_a, mat_b, 0.35 * wx + 0.35 * wy + 0.30 * wool);
    col *= 1.0 - 0.36 * smoothstep(0.32, 1.58, r);
    return col;
}

float sd_round_box(vec2 p, vec2 b, float rad) {
    vec2 q = abs(p) - b + vec2(rad, rad);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - rad;
}

vec3 denim_fabric(vec2 p, float depth) {
    // Authentic 3x1 diagonal selvedge denim twill weave with cotton slub fibers
    vec2 tw = vec2(p.x + p.y, p.y - p.x) * 0.70710678;
    float rib = sin(tw.x * 168.0) * 0.5 + 0.5;
    float weft = sin(tw.y * 108.0 + rib * 1.4) * 0.5 + 0.5;
    float slub_a = noise(vec2(tw.x * 16.0, tw.y * 58.0));
    float slub_b = noise(vec2(tw.x * 52.0, tw.y * 14.0));
    float f_grain = fbm(p * 6.5);

    vec3 indigo_deep = denim_col * 0.68;
    vec3 indigo_mid = denim_col * 1.12;
    vec3 ecru_weft = mix(denim_col * 1.45, vec3(0.56, 0.60, 0.68), 0.38);

    float weave_t = mix(0.45, 0.55 * rib + 0.25 * weft + 0.20 * slub_a, clamp(depth, 0.0, 1.5));
    vec3 col = mix(indigo_deep, indigo_mid, clamp(weave_t, 0.0, 1.0));
    col = mix(col, ecru_weft, smoothstep(0.72, 0.94, slub_b * weft) * 0.30 * clamp(depth, 0.0, 1.4));
    // Soft washed denim fade patina
    col *= 0.88 + 0.22 * f_grain;
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return o;
    }

    float sc = max(open, 0.001);
    vec2 wp = p / sc;
    float r = length(wp);
    float open_a = smoothstep(0.02, 0.30, open);

    float turn = (1.0 - open) * 0.3491;
    Slice s = slice_at(wp, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float hw = s.width * 0.5;

    // Local slice coordinates (+x radially outward along slice center, y tangential)
    vec2 sloc = vec2(r * cos(s.angle), r * sin(s.angle));
    vec2 wall_n = vec2(-sin(hw), cos(hw));
    float d_wall = dot(vec2(sloc.x, abs(sloc.y)), wall_n);

    vec2 rdir = wp / max(r, 0.0001);
    vec2 tdir = vec2(rdir.y, -rdir.x);
    vec2 light_dir = normalize(vec2(-0.54, 0.78) + mouse * 0.44 * mouse_on);
    float world_ang = atan(wp.y, wp.x + 0.00001);

    // Wavy scalloped merrowed-edge embroidered border silhouette!
    float scallop_w = sin(world_ang * 18.0 + turn * 6.0) * 0.015;
    float coil_wave = sin(world_ang * 72.0) * 0.0065;
    float r_rim_out = merrow_rim ? (1.088 + scallop_w + coil_wave) : (1.045 + noise(rdir * 24.0) * 0.018);
    float r_rim_in = 1.008 + scallop_w * 0.75;

    // Soft quilted drop shadow underneath patch cushion
    float sh_d = length(wp - vec2(0.028, -0.042)) - (r_rim_out + 0.008);
    float sh_a = (1.0 - smoothstep(-0.04, 0.22, sh_d)) * 0.54 * open_a;
    sh_a *= (1.0 - smoothstep(1.38, 1.64, r_raw));
    lay(o, vec3(0.015, 0.018, 0.028), sh_a);

    // Subtle warm golden pin-glint halo on picked slice edge
    if (h_pop > 0.02) {
        float halo = (1.0 - smoothstep(0.98, 1.44, r_raw)) * smoothstep(0.84, 1.08, r_raw);
        o.rgb += accent * halo * h_pop * 0.30 * open_a * (1.0 - smoothstep(1.40, 1.64, r_raw));
    }

    // 1. Puffy Stitched Dark-Denim Patch Cushion Body (0.39 .. r_rim_in)
    float cushion_m = cover(r - (r_rim_in + 0.006)) * open_a;
    if (cushion_m > 0.001) {
        vec3 fabric = denim_fabric(wp, twill_depth);

        // Quilted pillow cushion normal curvature across the ring (0.39 .. 1.01)
        float mid_t = clamp((r - 0.39) / 0.62, 0.0, 1.0);
        float mt_s = mid_t * 2.0 - 1.0;
        float pillow_dome = sqrt(max(1.0 - mt_s * mt_s * 0.72, 0.05));
        float pillow_slope = -mt_s * 0.55;
        vec3 n_pad = normalize(vec3(rdir * pillow_slope, pillow_dome));
        vec3 l3 = normalize(vec3(light_dir * 0.68, 0.74));
        float pad_lit = max(dot(n_pad, l3), 0.0);
        fabric *= 0.66 + 0.48 * pad_lit;

        // Soft quilted seam puckering shadow along each slice divider
        float seam_tuck = 1.0 - smoothstep(0.0, 0.042, abs(d_wall));
        fabric *= 1.0 - 0.24 * seam_tuck;

        // Subtle warm highlight washing the picked denim quadrant behind its pin
        fabric += mix(denim_col, stitch_col, 0.45) * h * 0.16;

        // Contrast amber-gold dashed saddle-stitching inside border & along every slice seam!
        // A) Outer circular dashed saddle-stitch at r = 0.962 + scallop_w * 0.65
        float r_st_ring = 0.962 + scallop_w * 0.65;
        float d_st_ring = abs(r - r_st_ring);
        float dash_circ = sin(world_ang * 68.0);
        float st_ring_m = (1.0 - smoothstep(0.004, 0.009, d_st_ring)) * smoothstep(0.05, 0.32, dash_circ);
        // Tiny needle puncture holes at stitch ends
        float hole_circ = (1.0 - smoothstep(0.003, 0.009, d_st_ring)) * (1.0 - smoothstep(0.0, 0.18, abs(dash_circ)));
        fabric *= 1.0 - 0.48 * hole_circ;

        // B) Radial dashed saddle-stitch seams between slices (adapts cleanly to count 2..12)
        float dash_rad = sin(r * 105.0);
        float rad_zone = smoothstep(0.42, 0.45, r) * (1.0 - smoothstep(0.93, 0.96, r));
        float st_rad_m = (1.0 - smoothstep(0.0035, 0.0085, abs(d_wall))) * smoothstep(0.05, 0.35, dash_rad) * rad_zone;
        float hole_rad = (1.0 - smoothstep(0.003, 0.008, abs(d_wall))) * (1.0 - smoothstep(0.0, 0.18, abs(dash_rad))) * rad_zone;
        fabric *= 1.0 - 0.46 * hole_rad;

        float thread_m = max(st_ring_m, st_rad_m);
        if (thread_m > 0.001) {
            float twist_hi = 0.78 + 0.26 * sin(r * 220.0 + world_ang * 140.0);
            vec3 th_col = stitch_col * twist_hi;
            fabric = mix(fabric, th_col, thread_m * 0.94);
        }

        // Recessed shadow right underneath the thick merrowed embroidery cord
        float rim_ao = smoothstep(r_rim_in - 0.045, r_rim_in, r);
        fabric *= 1.0 - 0.38 * rim_ao;

        lay(o, fabric, cushion_m);
    }

    // 2. Wavy Merrowed Overlocked Embroidered Border (r_rim_in .. r_rim_out)
    float rim_d = max(r_rim_in - r, r - r_rim_out);
    float rim_m = cover(rim_d) * open_a;
    if (rim_m > 0.001) {
        float rt = clamp((r - r_rim_in) / max(r_rim_out - r_rim_in, 0.01), 0.0, 1.0);
        float rt_s = rt * 2.0 - 1.0;
        float cord_dome = sqrt(max(1.0 - rt_s * rt_s, 0.01));
        float cord_slope = -rt_s;

        if (merrow_rim) {
            // Dense diagonal wrapped embroidery thread coils
            float thread_phase = world_ang * 72.0 + rt * 3.8;
            float strand = sin(thread_phase) * 0.5 + 0.5;
            float strand_sharp = smoothstep(0.12, 0.88, strand);
            float micro_ply = sin(thread_phase * 3.0 + r * 90.0) * 0.08;

            vec3 n_cord = normalize(vec3(rdir * (cord_slope * 0.75) + tdir * ((strand - 0.5) * 0.65), max(cord_dome, 0.25)));
            vec3 l3 = normalize(vec3(light_dir * 0.72, 0.70));
            float cord_diff = max(dot(n_cord, l3), 0.0);
            // Silk-embroidery anisotropic thread sheen
            float silk_spec = pow(max(dot(n_cord, normalize(l3 + vec3(0.0, 0.0, 1.0))), 0.0), 14.0);

            vec3 thread_lo = stitch_col * 0.56;
            vec3 thread_hi = mix(stitch_col * 1.18, accent, 0.35);
            vec3 merrow_c = mix(thread_lo, thread_hi, 0.22 + 0.78 * cord_diff * (0.65 + 0.35 * strand_sharp)) + micro_ply;
            merrow_c += vec3(1.0, 0.94, 0.78) * silk_spec * 0.42;
            // Subtle warm gold pulse on the picked slice's merrow arc
            merrow_c += accent * h * 0.22 * cord_dome;
            lay(o, merrow_c, rim_m);
        } else {
            // Raw frayed selvedge indigo fringe alternative (seamless world coords)
            float fray = noise(rdir * 28.0 + wp * 18.0);
            vec3 fringe_c = mix(denim_col * 0.85, vec3(0.76, 0.79, 0.84), smoothstep(0.45, 0.85, fray) * rt);
            lay(o, fringe_c, rim_m);
        }
    }

    // 3. Glossy Hard-Enamel Lapel Pin Badges with Raised Gold Metal Outlines per Slice!
    // Sized dynamically for ANY count 2..12 around label_radius = 0.68
    float avail_w = 0.68 * sin(min(hw * 0.86, 1.12));
    float pin_hw = clamp(avail_w - 0.030, 0.095, 0.255);
    float pin_hh = 0.148;
    float pin_rad = min(pin_hh, pin_hw) * 0.54;

    float pin_scale = 1.0 + 0.072 * h_pop;
    vec2 pin_center = vec2(0.68, 0.0);
    vec2 pq = (sloc - pin_center) / pin_scale;
    float d_pin = sd_round_box(pq, vec2(pin_hh, pin_hw), pin_rad) * pin_scale;

    // Cast drop shadow from lapel pin onto denim fabric (expands as picked pin pops upward!)
    float sh_dist = 0.018 + 0.016 * h_pop;
    float sh_r = dot(-light_dir, rdir) * sh_dist;
    float sh_t = dot(-light_dir, tdir) * sh_dist;
    vec2 pq_sh = (sloc - pin_center - vec2(sh_r, sh_t)) / pin_scale;
    float d_pin_sh = sd_round_box(pq_sh, vec2(pin_hh, pin_hw), pin_rad) * pin_scale;
    float pin_sh_a = (1.0 - smoothstep(-0.008, 0.032 + 0.018 * h_pop, d_pin_sh)) * (0.48 + 0.14 * h) * open_a;
    lay(o, vec3(0.012, 0.016, 0.028), pin_sh_a);

    float pin_m = cover(d_pin) * open_a;
    if (pin_m > 0.001) {
        // Raised polished gold cloisonne outline bezel (outer 0.022 wall)
        float bezel_w = 0.022;
        float d_enamel = d_pin + bezel_w;
        float enamel_m = cover(d_enamel);

        // Anisotropic polished gold metal shading tracking mouse
        float glint_wave = sin((wp.x * light_dir.x + wp.y * light_dir.y) * 9.5 + time * speed * 1.4 * h);
        float metal_aniso = 0.50 + 0.50 * pow(abs(dot(normalize(pq + vec2(0.0001, 0.0001)), normalize(vec2(dot(light_dir, rdir), dot(light_dir, tdir)) + vec2(0.0001, 0.0001)))), 1.4);
        vec3 gold_lo = vec3(0.50, 0.35, 0.13);
        vec3 gold_hi = mix(accent * 1.24, vec3(1.0, 0.96, 0.80), 0.35 + 0.25 * h);
        vec3 gold_col = mix(gold_lo, gold_hi, clamp(0.30 + 0.58 * metal_aniso + 0.20 * glint_wave, 0.0, 1.0));
        // Rounded dome profile across the raised gold bezel wire
        float wire_t = clamp(-d_pin / bezel_w, 0.0, 1.0);
        float wt_s = wire_t * 2.0 - 1.0;
        float wire_arch = sqrt(max(1.0 - wt_s * wt_s, 0.05));
        gold_col *= 0.72 + 0.38 * wire_arch;
        gold_col += vec3(0.32, 0.26, 0.14) * pow(wire_arch, 4.0) * (0.5 + 0.5 * h);

        // Collector's vitreous hard-enamel jewel color cycling smoothly per slice with zero seam collisions
        float idx4 = mod(s.id, 4.0);
        if (s.id > count - 1.5 && idx4 < 0.5 && count > 2.5) {
            idx4 = 1.0;
        }
        vec3 e0 = enamel_col;
        vec3 e1 = mix(enamel_col, vec3(0.34, 0.09, 0.16), 0.72);
        vec3 e2 = mix(enamel_col, vec3(0.10, 0.28, 0.20), 0.72);
        vec3 e3 = mix(enamel_col, vec3(0.11, 0.19, 0.38), 0.72);
        vec3 pin_enamel = (idx4 < 0.5) ? e0 : ((idx4 < 1.5) ? e1 : ((idx4 < 2.5) ? e2 : e3));

        // Subtle recessed meniscus curvature inside the hard-enamel cell
        float meniscus = 1.0 - smoothstep(0.0, 0.032, max(-d_enamel, 0.0));
        pin_enamel *= 0.88 + 0.16 * (1.0 - meniscus);

        // Picked lapel pin shifts into luminous pearl-ivory collector enamel (contrasts sharply with #141d30 text_picked!)
        vec3 picked_enamel = mix(vec3(0.97, 0.93, 0.83), mix(accent, vec3(1.0, 0.97, 0.90), 0.65), 0.45);
        picked_enamel *= 0.93 + 0.07 * (1.0 - meniscus);
        pin_enamel = mix(pin_enamel, picked_enamel, h * 0.96);

        // Glossy glass-baked enamel curved reflection band tracking mouse
        vec2 loc_l = normalize(vec2(dot(light_dir, rdir), dot(light_dir, tdir)) + vec2(0.0001, 0.0001));
        vec2 en_n = normalize(pq * vec2(2.6, 2.2) + vec2(0.0001, 0.0001));
        float en_spec = pow(max(dot(en_n, loc_l), 0.0), 14.0);
        // Diagonal glossy studio sheen bar across enamel face
        float bar_d = abs(dot(pq, normalize(vec2(0.75, 0.66))) - 0.055 * dot(loc_l, vec2(0.75, 0.66)));
        float gloss_bar = (1.0 - smoothstep(0.015, 0.058, bar_d)) * 0.14;
        pin_enamel += vec3(1.0, 0.98, 0.93) * (en_spec * 0.26 + gloss_bar * (0.7 + 0.4 * h));

        // Tiny raised gold cloisonne decorative accent beads at outer & inner pin poles (clear of center text!)
        float dot_r = 0.012;
        float d_dot_out = length(pq - vec2(pin_hh - 0.044, 0.0)) - dot_r;
        float d_dot_in = length(pq - vec2(-(pin_hh - 0.044), 0.0)) - dot_r;
        float dots_m = cover(min(d_dot_out, d_dot_in));

        // Combine gold metal outline, glossy enamel interior, and gold accent dots
        vec3 pin_col = mix(gold_col, pin_enamel, enamel_m);
        // Crisp dark micro-crevice right where enamel meets raised gold wire
        float crevice = 1.0 - smoothstep(0.0, 0.008, abs(d_enamel));
        pin_col *= 1.0 - 0.28 * crevice;
        pin_col = mix(pin_col, gold_col * 1.08, dots_m * enamel_m);

        lay(o, pin_col, pin_m);
    }

    // 4. Progress arc as glowing spun-gold satin-stitch embroidery ring
    float prog = progress_arc(wp, 0.404, 0.013) * open_a;
    if (prog > 0.001) {
        float st_tex = 0.84 + 0.16 * sin(world_ang * 96.0);
        vec3 pg_col = mix(stitch_col, accent, 0.60) * st_tex;
        lay(o, pg_col, prog);
        o.rgb += accent * prog * 0.34;
    }

    // 5. Center Embroidered Dark-Navy Patch Medallion (0.0 .. 0.39)
    // Solid dark raw-indigo backing keeps text_center >15:1 contrast over #000 and #fff desktops!
    float d_hub = r - 0.388;
    float hub_sh = (1.0 - smoothstep(-0.01, 0.050, d_hub)) * open_a;
    lay(o, vec3(0.01, 0.014, 0.022), hub_sh * 0.56);

    float hub_m = cover(d_hub) * open_a;
    if (hub_m > 0.001) {
        vec3 hub_denim = denim_fabric(wp * 1.15, twill_depth * 0.85) * 0.58;
        // Subtle center medallion dome light
        float hr = r / 0.388;
        float hd = sqrt(max(1.0 - hr * hr * 0.45, 0.05));
        float hlit = max(dot(normalize(vec3(wp * 0.8, hd)), normalize(vec3(light_dir * 0.5, 0.86))), 0.0);
        hub_denim *= 0.72 + 0.36 * hlit;
        // Embroidered gold-thread chain-stitch collar inside hub edge (r = 0.362)
        float collar_d = abs(r - 0.362) - 0.011;
        float collar_m = cover(collar_d);
        float chain = 0.72 + 0.28 * sin(world_ang * 44.0);
        vec3 chain_c = mix(stitch_col, accent, 0.50) * chain;
        hub_denim = mix(hub_denim, chain_c, collar_m * 0.92);
        // Dark merrowed tuck edge at 0.388
        hub_denim *= 1.0 - 0.32 * smoothstep(0.372, 0.388, r);
        lay(o, hub_denim, hub_m);
    }

    if (desktop) {
        o.a = max(o.a, cover(d_hub) * open_a);
    }

    return o;
}
