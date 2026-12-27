vec3 ground(vec2 p) {
    float r = length(p);
    // Subtle woven tatami rush-mat pattern
    float reed = sin(p.y * 92.0) * 0.5 + 0.5;
    float weave = sin(p.x * 24.0 + floor(p.y * 46.0) * 1.4) * 0.5 + 0.5;
    float grain = noise(p * vec2(12.0, 28.0));
    vec3 tatami_a = vec3(0.082, 0.098, 0.080);
    vec3 tatami_b = vec3(0.110, 0.126, 0.098);
    vec3 col = mix(tatami_a, tatami_b, 0.45 * reed + 0.30 * weave + 0.25 * grain);
    col *= 1.0 - 0.36 * smoothstep(0.3, 1.55, r);
    return col;
}

float sd_round_box(vec2 p, vec2 b, float rad) {
    vec2 q = abs(p) - b + vec2(rad, rad);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - rad;
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

vec3 hinoki_timber(vec2 uv, float along_x) {
    vec2 gcoord = (along_x > 0.5) ? vec2(uv.x * 4.5, uv.y * 38.0) : vec2(uv.y * 4.5, uv.x * 38.0);
    float warp = fbm(gcoord * vec2(0.75, 0.35)) * 2.4;
    float rings = sin(gcoord.y * 1.35 + warp * 2.2) * 0.5 + 0.5;
    float fine = noise(gcoord * vec2(2.8, 3.2));
    vec3 light_c = hinoki_wood * 1.08 + vec3(0.04, 0.03, 0.01);
    vec3 dark_c = hinoki_wood * 0.72 - vec3(0.02, 0.03, 0.04);
    float g_mix = mix(0.5, 0.30 * rings + 0.45 * fine + 0.25 * smoothstep(0.25, 0.85, rings), clamp(wood_grain, 0.0, 1.5));
    return mix(dark_c, light_c, clamp(g_mix, 0.0, 1.0));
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

    // Subtle settling turn matching [wheel].open_turn
    float turn = (1.0 - open) * 0.2618;
    vec2 bp = rot2(wp, -turn);

    Slice s = slice_at(wp, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float hw = s.width * 0.5;

    // Local slice coordinates (+x radially outward along slice center)
    vec2 sloc = vec2(r * cos(s.angle), r * sin(s.angle));
    vec2 wall_n = vec2(-sin(hw), cos(hw));
    float d_wall = dot(vec2(sloc.x, abs(sloc.y)), wall_n);

    vec2 light_dir = normalize(vec2(-0.52, 0.76) + mouse * 0.40 * mouse_on);

    // Square Hinoki bento box silhouette
    float d_outer = sd_round_box(bp, vec2(1.01, 1.01), 0.11);
    float d_inner_lip = sd_round_box(bp, vec2(0.885, 0.885), 0.075);
    float d_cavity = sd_round_box(bp, vec2(0.855, 0.855), 0.068);
    float d_coaster = sd_round_box(bp, vec2(0.325, 0.325), 0.135);

    // Soft grounded shadow under square wooden bento tray
    float d_sh = sd_round_box(bp - vec2(0.032, -0.045), vec2(1.02, 1.02), 0.12);
    float sh_a = (1.0 - smoothstep(-0.04, 0.24, d_sh)) * 0.52 * open_a;
    sh_a *= (1.0 - smoothstep(1.38, 1.64, r_raw));
    lay(o, vec3(0.02, 0.022, 0.018), sh_a);

    // Subtle warm lantern glow on picked corner / side
    if (h_pop > 0.02) {
        float pick_halo = (1.0 - smoothstep(0.0, 0.24, d_outer)) * smoothstep(-0.08, 0.05, d_outer);
        o.rgb += accent * pick_halo * h_pop * 0.38 * open_a * (1.0 - smoothstep(1.38, 1.64, r_raw));
    }

    // 1. Outer slatted Hinoki cypress wooden box frame
    float frame_m = cover(d_outer) * open_a;
    if (frame_m > 0.001) {
        // Mitered 45-degree corner wood grain orientation
        float horiz_rail = step(abs(bp.x), abs(bp.y));
        vec3 wood = hinoki_timber(bp, horiz_rail);

        // Finger-jointed / miter corner accent seams at 45 degrees
        float miter = abs(abs(bp.x) - abs(bp.y));
        float corner_zone = smoothstep(0.76, 0.90, max(abs(bp.x), abs(bp.y)));
        float joint_line = (1.0 - smoothstep(0.002, 0.010, miter)) * corner_zone;
        wood *= 1.0 - 0.26 * joint_line;

        // Slatted timber frame grooves along outer edge
        if (slat_frame) {
            float rim_t = clamp((d_outer + 0.125) / 0.125, 0.0, 1.0);
            float slat_coord = (horiz_rail > 0.5) ? bp.x : bp.y;
            float slat_notch = abs(fract(slat_coord * 7.0 + 0.5) - 0.5);
            float slat_groove = (1.0 - smoothstep(0.02, 0.09, slat_notch)) * smoothstep(0.28, 0.62, rim_t);
            wood *= 1.0 - 0.22 * slat_groove;
            // Longitudinal double-slat score line
            float score_l = 1.0 - smoothstep(0.003, 0.012, abs(d_outer + 0.048));
            wood *= 1.0 - 0.18 * score_l;
        }

        // Crisp 3D bevel shading along outer and inner timber walls
        vec2 box_n = normalize(vec2(
            sign(bp.x) * smoothstep(0.84, 1.01, abs(bp.x)),
            sign(bp.y) * smoothstep(0.84, 1.01, abs(bp.y))
        ) + vec2(0.0001, 0.0001));
        float outer_bevel = smoothstep(-0.045, 0.0, d_outer);
        float inner_bevel = (1.0 - smoothstep(0.0, 0.032, abs(d_inner_lip))) * 0.65;
        float light_b = dot(box_n, light_dir);
        wood *= 0.90 + 0.22 * light_b * outer_bevel;
        wood += vec3(0.18, 0.14, 0.09) * max(light_b, 0.0) * inner_bevel;

        // Warm recessed corner shadow inside frame lip
        float inner_drop = 1.0 - smoothstep(-0.015, 0.04, d_inner_lip);
        wood *= 0.84 + 0.16 * (1.0 - inner_drop * 0.45);

        lay(o, wood, frame_m);
    }

    // 2. Dark Urushi recessed lacquer tray bed inside frame
    float bed_m = cover(d_inner_lip) * open_a;
    if (bed_m > 0.001) {
        vec3 urushi = vec3(0.072, 0.078, 0.072);
        // Deep AO cast by the tall wooden walls onto the lacquer tray bed
        float wall_ao = 1.0 - smoothstep(-0.07, 0.0, d_inner_lip);
        urushi *= 0.55 + 0.45 * wall_ao;
        // Subtle glossy lacquer sheen
        float sheen = pow(max(dot(normalize(bp * 0.4 + vec2(0.0001, 0.0001)), light_dir), 0.0), 8.0);
        urushi += vec3(0.06, 0.07, 0.06) * sheen;
        lay(o, urushi, bed_m);
    }

    // 3. Sculpted ceramic matcha glaze wells per slice (adapts cleanly to count 2..12)
    float divider_half = 0.013;
    float d_well_outer = d_cavity + 0.012;
    float d_well_inner = 0.435 - r;
    float d_well = max(max(d_well_outer, d_well_inner), d_wall + divider_half);
    float well_m = cover(d_well) * open_a;

    if (well_m > 0.001) {
        // Concave glazed stoneware bowl curvature
        float edge_dist = max(-d_well, 0.0);
        float bowl_rim = 1.0 - smoothstep(0.0, 0.055, edge_dist);
        float bowl_depth = smoothstep(0.0, 0.14, edge_dist);

        // Kiln stoneware iron-fleck and hand-whisked matcha micro-texture
        float glaze_n = fbm(wp * 7.5 + vec2(s.id * 1.9, s.id * 2.7));
        float whisk = sin(r * 46.0 + s.angle * 4.0 + glaze_n * 3.8) * 0.5 + 0.5;
        float iron_speck = smoothstep(0.84, 0.94, noise(wp * 48.0));

        // Unpicked well: deep Oribe / Uji matcha glaze (dark & rich for #f6eedb text!)
        vec3 glaze_deep = matcha_glaze * (0.72 + 0.34 * bowl_depth);
        vec3 glaze_pool = matcha_glaze * 1.38 + vec3(0.04, 0.08, 0.02);
        vec3 ceramic = mix(glaze_deep, glaze_pool, 0.28 * glaze_n + 0.12 * whisk * bowl_rim);
        // Subtle stoneware clay rim peek right at the lip of each ceramic dish
        vec3 clay_lip = vec3(0.32, 0.25, 0.19);
        ceramic = mix(ceramic, clay_lip, bowl_rim * 0.38);
        // Tiny kiln iron-oxide flecks
        ceramic = mix(ceramic, vec3(0.07, 0.05, 0.04), iron_speck * 0.42);

        // Picked well: radiant lacquered coral-persimmon wagashi dish (contrasts with #1c0b07 text_picked!)
        vec3 coral_core = mix(accent, vec3(0.99, 0.72, 0.58), 0.32 + 0.26 * glaze_n);
        vec3 coral_rim = mix(accent * 0.78, vec3(0.95, 0.44, 0.28), 0.45);
        vec3 picked_ceramic = mix(coral_core, coral_rim, bowl_rim * 0.55);
        // Subtle delicate wagashi blossom ripple shimmer on picked dish
        float wagashi_ripple = sin(r * 28.0 - time * speed * 1.8) * 0.5 + 0.5;
        picked_ceramic += vec3(0.14, 0.08, 0.05) * wagashi_ripple * bowl_rim * 0.45;

        ceramic = mix(ceramic, picked_ceramic, h * 0.96);

        // Gold-leaf (kinpaku) dusting & toasted sesame along outer ceramic bowl crescent
        // Kept outside label_radius = 0.65 (at r > 0.75) so labels stay completely pristine!
        float dust_zone = smoothstep(0.73, 0.86, r) * (1.0 - smoothstep(-0.005, 0.02, d_well));
        if (gold_leaf > 0.01 && dust_zone > 0.005) {
            float flk_n = noise(wp * 34.0 + vec2(2.3, 6.1));
            float flk_hi = noise(wp * 72.0 - vec2(1.7, 4.4));
            float flake = smoothstep(0.77 - 0.06 * gold_leaf, 0.87 - 0.04 * gold_leaf, flk_n * 0.65 + flk_hi * 0.35);
            float sesame = smoothstep(0.89, 0.96, noise(wp * 58.0 + vec2(9.1, 3.3)));
            float glint = 0.75 + 0.45 * sin(time * speed * 2.2 + wp.x * 16.0 - wp.y * 12.0);
            vec3 kinpaku = vec3(0.97, 0.81, 0.38) * glint;
            ceramic = mix(ceramic, kinpaku, clamp(flake * dust_zone * gold_leaf, 0.0, 0.92));
            vec3 sesame_c = mix(vec3(0.08, 0.07, 0.06), vec3(0.92, 0.84, 0.68), step(0.5, noise(wp * 19.0)));
            ceramic = mix(ceramic, sesame_c, sesame * dust_zone * 0.75);
        }

        // Glossy vitreous kiln specular highlight tracking mouse
        vec2 bowl_n = normalize((wp / max(r, 0.0001)) * (bowl_rim * 0.75 - 0.25) + vec2(0.0001, 0.0001));
        float glaze_spec = pow(max(dot(bowl_n, light_dir), 0.0), 14.0);
        ceramic += vec3(0.98, 0.95, 0.86) * glaze_spec * (0.20 + 0.16 * h + 0.22 * bowl_rim);

        // Soft top-left shadow from recessed rim
        ceramic *= 0.84 + 0.16 * bowl_depth;

        lay(o, ceramic, well_m);
    }

    // 4. Slender aromatic Hinoki shikirigaki (wooden bento dividers) between every slice
    float div_band = cover(abs(d_wall) - 0.010) * cover(d_cavity) * smoothstep(0.41, 0.44, r) * open_a;
    if (div_band > 0.001) {
        vec3 div_wood = hinoki_wood * (0.86 + 0.18 * noise(sloc * vec2(14.0, 40.0)));
        float ridge = 1.0 - smoothstep(0.0, 0.010, abs(d_wall));
        div_wood += vec3(0.14, 0.11, 0.06) * ridge;
        // Picked slice divider catches warm gold-coral edge light
        div_wood = mix(div_wood, mix(hinoki_wood, accent, 0.45), h * 0.45);
        lay(o, div_wood, div_band);
    }

    // 5. Progress arc as inlaid liquid-gold kinpaku ring orbiting the inner tea coaster
    float prog = progress_arc(wp, 0.416, 0.011) * open_a;
    if (prog > 0.001) {
        vec3 gold_c = vec3(0.95, 0.79, 0.39);
        lay(o, gold_c, prog);
        o.rgb += gold_c * prog * 0.36;
    }

    // 6. Center square-rounded Urushi black-lacquer tea coaster (0.0 .. ~0.40)
    // Solid dark charcoal backing keeps text_center >15:1 contrast over #000 and #fff desktops!
    float co_sh = (1.0 - smoothstep(-0.01, 0.055, d_coaster)) * open_a;
    lay(o, vec3(0.015, 0.018, 0.015), co_sh * 0.55);

    float co_m = cover(d_coaster) * open_a;
    if (co_m > 0.001) {
        vec3 urushi_hub = vec3(0.075, 0.084, 0.076);
        // Fine urushi lacquer polish gradient tracking mouse
        float lacq = pow(max(dot(normalize(bp * 1.4 + vec2(0.0001, 0.0001)), light_dir), 0.0), 10.0);
        urushi_hub += vec3(0.12, 0.14, 0.11) * lacq * 0.35;
        // Delicate gold-leaf square inlay frame inside coaster edge
        float inlay_d = abs(d_coaster + 0.028) - 0.0055;
        float inlay_m = cover(inlay_d);
        vec3 inlay_gold = mix(vec3(0.86, 0.69, 0.34), accent, 0.22);
        urushi_hub = mix(urushi_hub, inlay_gold, inlay_m * 0.88);
        // Subtle bevel lip on Urushi coaster
        float lip = smoothstep(-0.02, 0.0, d_coaster);
        urushi_hub += vec3(0.14, 0.13, 0.10) * lip * 0.35;
        lay(o, urushi_hub, co_m);
    }

    if (desktop) {
        o.a = max(o.a, cover(d_coaster) * open_a);
    }

    return o;
}
