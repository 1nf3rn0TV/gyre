float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) + abs(y) < 0.00001 ? 1.0 : x);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

float wood_grain_val(vec2 uv, float orient, float strength) {
    vec2 g = rot2(uv, orient);
    float warp = noise(g * vec2(2.4, 7.5)) * 0.65 + noise(g * vec2(5.5, 16.0)) * 0.25;
    float rings = sin((g.x * 26.0 + warp * 5.2) * 3.14159265);
    float fine_fibers = sin(g.x * 115.0 + warp * 9.0) * 0.35;
    float pores = (noise(g * vec2(42.0, 6.0)) - 0.5) * 0.45;
    return clamp(0.5 + (rings * 0.28 + fine_fibers * 0.14 + pores * 0.18) * strength, 0.0, 1.0);
}

vec3 walnut_finish(vec3 base_col, vec2 uv, float orient, vec2 dir, vec2 ldir, float spec_k) {
    float gr = wood_grain_val(uv, orient, wood_grain);
    vec3 dark_vein = base_col * 0.58;
    vec3 warm_heart = base_col * 1.24 + vec3(0.035, 0.016, 0.006);
    vec3 col = mix(dark_vein, warm_heart, gr);
    float ndl = 0.5 + 0.5 * dot(dir, ldir);
    float lacquer = pow(max(ndl, 0.0), 6.0) * spec_k;
    col *= 0.78 + 0.30 * ndl;
    col += vec3(0.95, 0.84, 0.64) * lacquer * 0.22;
    return col;
}

vec3 maple_finish(vec3 base_col, vec2 uv, float orient, vec2 dir, vec2 ldir, float spec_k) {
    float gr = wood_grain_val(uv, orient, wood_grain * 0.85);
    float curl = 0.5 + 0.5 * sin(uv.y * 52.0 + sin(uv.x * 18.0) * 0.8);
    vec3 col = mix(base_col * 0.82, base_col * 1.10, gr);
    col *= 0.94 + 0.06 * curl;
    float ndl = 0.5 + 0.5 * dot(dir, ldir);
    col *= 0.80 + 0.26 * ndl;
    col += vec3(1.0, 0.95, 0.82) * pow(max(ndl, 0.0), 8.0) * spec_k * 0.24;
    return col;
}

vec3 gilded_brass(vec3 base_col, vec2 dir, vec2 ldir, float r, float a) {
    vec2 tang = vec2(-dir.y, dir.x);
    float aniso = abs(dot(tang, ldir));
    float sheen = pow(max(1.0 - aniso, 0.0), 3.0);
    float brush = 0.94 + 0.06 * sin(r * 190.0 + sin(a * 16.0) * 0.5);
    float top_l = 0.62 + 0.38 * dot(dir, ldir);
    vec3 col = base_col * brush * (0.64 + 0.44 * top_l);
    col += mix(base_col, vec3(1.0, 0.96, 0.80), 0.68) * sheen * 0.46;
    return col;
}

float sd_diamond(vec2 p, vec2 b) {
    vec2 q = abs(p) / max(b, vec2(0.0001));
    return (q.x + q.y - 1.0) * min(b.x, b.y) * 0.7071;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.086, 0.067, 0.055);
    float vig = 1.0 - smoothstep(0.25, 1.90, r);
    vec3 col = base * (0.68 + 0.42 * vig);
    vec2 plank = vec2(p.x * 2.2, p.y * 2.2);
    float diag_cell = floor(plank.x + plank.y);
    float cross_cell = floor(plank.x - plank.y);
    float parq = mod(diag_cell + cross_cell, 2.0);
    float seam = 1.0 - smoothstep(0.0, 0.035, min(abs(fract(plank.x + plank.y) - 0.5), abs(fract(plank.x - plank.y) - 0.5)));
    float n = fbm(p * 3.4);
    col += vec3(0.016, 0.011, 0.007) * (parq * 0.7 + (n - 0.5));
    col *= 1.0 - seam * 0.14;
    float halo = (1.0 - smoothstep(0.0, 1.35, r)) * 0.08;
    col += vec3(0.22, 0.14, 0.06) * halo;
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

    float op_scale = mix(0.34, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.07;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;
    float turn = (1.0 - open) * 0.3927;
    float a = safe_atan(q.x, q.y) - turn;
    float t = time * speed;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float pop_taper = cos(u * 1.5707963);
    float edge_ang = half_w - abs(s.angle);
    float signed_edge = (s.angle >= 0.0 ? -edge_ang : edge_ang);

    float flicker = torchlight ? (1.0 + 0.045 * sin(t * 5.7) + 0.03 * sin(t * 13.3 + 1.4)) : 1.0;
    vec2 raw_l = mix(vec2(-0.52, 0.85), mouse * 0.70 + vec2(-0.20, 0.78), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, raw_r);
    float open_fade = clamp(open, 0.0, 1.0);

    // 1. Grounded architectural fortress drop shadow
    vec2 sh_p = q + ldir * 0.045;
    float sh_r = length(sh_p);
    float sh_cov = (1.0 - smoothstep(0.94, 1.38, sh_r)) * 0.50 * fade_out * vis;
    lay(o, vec3(0.03, 0.02, 0.015), sh_cov);

    // 2. Crenellated castle-battlement parapet ring (merlons & embrasures adapting to any count)
    float merlon_cycles = max(2.0, floor(s.width * 3.2 + 0.5));
    float merlon_phase = cos(u * merlon_cycles * 3.14159265);
    float merlon_step = smoothstep(-0.18, 0.22, merlon_phase);
    float parapet_r = 1.028 + 0.078 * merlon_step + 0.032 * h_pop * pop_taper;
    float d_parapet = max(0.935 - r, r - parapet_r);
    float parapet_cov = cover(d_parapet);
    if (parapet_cov > 0.001) {
        float merlon_parity = mod(s.id + floor(u * merlon_cycles + 0.5), 2.0);
        vec2 wuv = vec2(s.angle * 1.4, r * 1.6);
        vec3 w_dark = walnut_finish(walnut * 1.12, wuv, 0.45, dir, ldir, 0.65);
        vec3 w_light = maple_finish(maple * 0.94, wuv, -0.45, dir, ldir, 0.70);
        vec3 bat_col = mix(w_dark, w_light, merlon_parity * 0.85);
        // Darkened wall mortar notch inside embrasures
        float wall_depth = smoothstep(0.955, 1.06, r);
        bat_col *= 0.80 + 0.26 * wall_depth;
        // Stone/brass cap coping bevel along top of every merlon
        float cap_hi = 1.0 - smoothstep(0.0, 0.018, abs(r - parapet_r + 0.010));
        bat_col = mix(bat_col, gilded_brass(accent, dir, ldir, r, a), cap_hi * (0.48 + 0.42 * h));
        // Torchlight warm rim on picked battlement
        vec3 torch_c = vec3(1.0, 0.64, 0.26) * flicker;
        bat_col = mix(bat_col, mix(crimson * 1.25, torch_c, 0.35), h * 0.28 * pop_taper);
        lay(o, bat_col, parapet_cov * vis);
    }

    // 3. Octagonal corner watchtower turret bastions anchored on every slice divider
    vec2 tur_p = vec2(signed_edge * 1.045, r - 1.045);
    vec2 ta = abs(tur_p);
    float d_tur = max(max(ta.x, ta.y), (ta.x + ta.y) * 0.7071) - 0.092;
    float tur_cov = cover(d_tur);
    if (tur_cov > 0.001) {
        vec3 tur_col = walnut_finish(walnut * 1.18, tur_p * 6.0, 0.785, dir, ldir, 0.85);
        // Octagonal chamfered brass coping lip
        float tur_rim = 1.0 - smoothstep(0.0, 0.014, abs(d_tur + 0.012));
        vec3 br = gilded_brass(accent, dir, ldir, r, a);
        tur_col = mix(tur_col, br, tur_rim * 0.85);
        // Recessed maple octagon roof cap
        float cap_m = cover(d_tur + 0.028);
        vec3 cap_col = maple_finish(maple * 0.96, tur_p * 8.0, -0.785, dir, ldir, 0.75);
        tur_col = mix(tur_col, cap_col, cap_m * 0.88);
        // Miniature brass roof finial boss & arrow-slit detail
        float boss = cover(length(tur_p) - 0.022);
        tur_col = mix(tur_col, br * 1.15, boss);
        float slit = cover(max(abs(tur_p.x) - 0.006, abs(tur_p.y - 0.042) - 0.018));
        tur_col = mix(tur_col, vec3(0.06, 0.04, 0.03), slit * 0.85);
        lay(o, tur_col, tur_cov * vis);
    }

    // 4. Main inlaid walnut-and-maple chessboard parquetry ring (r = 0.425 .. 0.962)
    float d_board = max(0.422 - r, r - 0.965);
    float board_cov = cover(d_board);
    if (board_cov > 0.001) {
        vec3 br_col = gilded_brass(accent, dir, ldir, r, a);
        float sub_col = step(0.0, s.angle);
        float square_parity = mod(s.id + sub_col, 2.0);
        float miter_orient = (square_parity > 0.5) ? 0.65 : -0.65;
        vec2 wuv = vec2(s.angle * 1.85, r * 2.1);

        // Outer chessboard rank (r = 0.845 .. 0.955): bold alternating walnut & honey maple squares
        vec3 outer_walnut = walnut_finish(walnut * 1.05, wuv, 0.52, dir, ldir, 0.68);
        vec3 outer_maple = maple_finish(maple, wuv, -0.52, dir, ldir, 0.72);
        vec3 outer_rank_col = mix(outer_walnut, outer_maple, square_parity);

        // Inner chessboard rank (r = 0.435 .. 0.538): offset checkerboard parity
        vec3 inner_rank_col = mix(outer_maple * 0.94, outer_walnut * 1.05, square_parity);

        // Center label rank (r = 0.538 .. 0.845, label_radius = 0.70):
        // Deep inlaid smoked-walnut & dark rosewood parquetry ensuring >11:1 contrast for ivory text
        vec3 dark_sq_a = walnut_finish(walnut * 0.78, wuv, miter_orient, dir, ldir, 0.35);
        vec3 dark_sq_b = walnut_finish(walnut * 1.04 + vec3(0.03, 0.01, 0.005), wuv, -miter_orient, dir, ldir, 0.42);
        // Subtle 2-column herringbone parquetry split inside label field
        float sub_rank = step(0.70, r);
        float label_par = mod(s.id + sub_col + sub_rank, 2.0);
        vec3 unpicked_mid = mix(dark_sq_a, dark_sq_b, label_par);

        // Picked slice: lush royal crimson velvet-lacquer chessboard square (>9:1 contrast with #fff4d4)
        float velvet_sheen = 0.82 + 0.24 * (0.5 + 0.5 * dot(dir, ldir));
        float weave = 0.95 + 0.05 * sin(r * 170.0) * sin(s.angle * max(count, 2.0) * 24.0);
        vec3 crim_dark = crimson * 0.76 * velvet_sheen * weave;
        vec3 crim_rich = crimson * 1.02 * velvet_sheen * weave;
        vec3 picked_mid = mix(crim_dark, crim_rich, label_par * 0.45);
        // Warm crimson glow on outer & inner maple squares when picked
        vec3 picked_outer = mix(outer_rank_col, crimson * 1.15, 0.58);
        vec3 picked_inner = mix(inner_rank_col, crimson * 1.10, 0.52);

        float in_outer = smoothstep(0.842, 0.850, r);
        float in_inner = 1.0 - smoothstep(0.534, 0.542, r);
        vec3 col = mix(unpicked_mid, picked_mid, h);
        col = mix(col, mix(outer_rank_col, picked_outer, h), in_outer);
        col = mix(col, mix(inner_rank_col, picked_inner, h), in_inner);

        // Crisp marquetry saw-kerf joint along the central half-slice checkerboard meridian
        float mid_kerf = (1.0 - smoothstep(0.0, 0.004, abs(s.angle) * safe_r)) * (in_outer + in_inner);
        col = mix(col, vec3(0.06, 0.035, 0.02), clamp(mid_kerf, 0.0, 1.0) * 0.65);

        // Gilded brass horizontal rank fillets framing the label plaque (r = 0.538, 0.846, 0.954)
        float fillet_in = 1.0 - smoothstep(0.002, 0.007, abs(r - 0.538));
        float fillet_out = 1.0 - smoothstep(0.002, 0.007, abs(r - 0.846));
        float fillet_rim = 1.0 - smoothstep(0.004, 0.011, abs(r - 0.954));
        float brass_lines = clamp(fillet_in * 0.85 + fillet_out * 0.85 + fillet_rim * 0.95, 0.0, 1.0);
        col = mix(col, br_col * (0.95 + 0.25 * h), brass_lines);

        // Gilded brass corner diamond inlays tucked inside all 4 corners of each slice plaque
        float corner_ang = max(half_w - 0.065 / max(0.70, 0.3), half_w * 0.55);
        vec2 c_out_p = vec2((abs(s.angle) - corner_ang) * 0.81, r - 0.812);
        vec2 c_in_p = vec2((abs(s.angle) - corner_ang) * 0.57, r - 0.572);
        float d_inlay = min(sd_diamond(c_out_p, vec2(0.022, 0.022)), sd_diamond(c_in_p, vec2(0.018, 0.018)));
        float inlay_m = cover(d_inlay);
        float inlay_cut = cover(d_inlay + 0.008);
        col = mix(col, br_col * (1.05 + 0.22 * h), inlay_m * 0.92);
        col = mix(col, mix(walnut * 0.6, crimson * 0.8, h), inlay_cut * 0.55);

        // Inner bevel shadow near borders for carved parquet depth
        float bevel_ao = smoothstep(0.426, 0.452, r) * (1.0 - smoothstep(0.930, 0.962, r));
        col *= 0.82 + 0.18 * bevel_ao;

        // Warm torchlight bounce across picked royal crimson square
        if (torchlight) {
            float glow_edge = (1.0 - smoothstep(0.010, 0.055, edge_ang * safe_r)) * h;
            col += vec3(0.45, 0.22, 0.08) * glow_edge * 0.35 * flicker;
        }

        lay(o, col, board_cov * vis);
    }

    // 5. Inlaid gilded-brass radial divider stringing between slices
    float div_dist = edge_ang * safe_r;
    float in_span = smoothstep(0.412, 0.428, r) * (1.0 - smoothstep(0.952, 0.974, r));
    if (in_span > 0.001) {
        float div_sh = (1.0 - smoothstep(0.007, 0.024, div_dist)) * in_span;
        lay(o, vec3(0.04, 0.022, 0.014), div_sh * 0.55 * vis);

        float strip_w = 0.012;
        float strip_cov = cover(div_dist - strip_w) * in_span;
        if (strip_cov > 0.001) {
            float ridge = 1.0 - clamp(div_dist / strip_w, 0.0, 1.0);
            vec3 sp_col = gilded_brass(mix(accent * 0.85, accent * 1.18, ridge), dir, ldir, r, a);
            sp_col += vec3(1.0, 0.94, 0.76) * pow(max(ridge, 0.0), 3.0) * 0.28;
            lay(o, sp_col, strip_cov * vis);
        }
    }

    // Gilded brass fleur-rivet rosettes at divider intersections (r = 0.538 and r = 0.846)
    vec2 riv_in = vec2(signed_edge * 0.538, r - 0.538);
    vec2 riv_out = vec2(signed_edge * 0.846, r - 0.846);
    float d_riv = min(sd_diamond(riv_in, vec2(0.024, 0.024)), sd_diamond(riv_out, vec2(0.026, 0.026)));
    float riv_cov = cover(d_riv);
    if (riv_cov > 0.001) {
        vec3 rcol = gilded_brass(accent * 1.15, dir, ldir, r, a);
        float center_dot = cover(min(length(riv_in), length(riv_out)) - 0.008);
        rcol = mix(rcol, crimson * 1.2, center_dot * 0.85);
        lay(o, rcol, riv_cov * vis);
    }

    // 6. Central castle keep collar & opaque smoked-walnut heraldic medallion (r = 0.0 .. 0.432)
    float d_collar = max(0.382 - r, r - 0.432);
    float collar_cov = cover(d_collar);
    if (collar_cov > 0.001) {
        float u_c = clamp((r - 0.382) / 0.050, 0.0, 1.0);
        vec3 ccol = gilded_brass(accent, dir, ldir, r, a);
        ccol *= 0.74 + 0.38 * sin(u_c * 3.14159265);
        // Subtle engraved battlement fret pattern around brass collar (continuous, no s.id)
        float fret = smoothstep(0.15, 0.45, cos(a * 24.0)) * smoothstep(0.394, 0.402, r) * (1.0 - smoothstep(0.414, 0.422, r));
        ccol = mix(ccol, walnut * 0.75, fret * 0.48);
        lay(o, ccol, collar_cov * vis);
    }

    // Progress arc integrated along the gilded brass inner keep collar
    float prog_cov = progress_arc(p, 0.408 * op_scale, 0.019 * op_scale);
    if (prog_cov > 0.001) {
        vec3 pcol = mix(accent, vec3(1.0, 0.94, 0.76), 0.52);
        lay(o, pcol, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.36 * open_fade;
    }

    // Opaque deep smoked-walnut center keep medallion (zero s.id, >14:1 contrast for text_center)
    float core_cov = cover(r - 0.385);
    if (core_cov > 0.001) {
        vec2 c_uv = vec2(cos(a), sin(a)) * r * 1.6;
        vec3 core_col = walnut_finish(walnut * 0.56, c_uv, 0.35, dir, ldir, 0.25);
        // Subtle heraldic gold compass-hairline well outside centre text
        float ring_hair = 1.0 - smoothstep(0.002, 0.006, abs(r - 0.352));
        float ticks = smoothstep(0.86, 0.96, cos(a * 16.0)) * smoothstep(0.335, 0.344, r) * (1.0 - smoothstep(0.354, 0.362, r));
        vec3 br = gilded_brass(accent * 0.90, dir, ldir, r, a);
        core_col = mix(core_col, br, clamp(ring_hair * 0.65 + ticks * 0.72, 0.0, 1.0));
        // Gentle vignette toward brass bezel lip
        core_col *= 0.85 + 0.15 * (1.0 - smoothstep(0.28, 0.385, r));
        lay(o, core_col, core_cov * vis);
    }

    // 7. Subtle warm torchlight aura blooming softly behind picked battlement
    if (torchlight) {
        float aura_band = smoothstep(0.95, 1.12, r) * (1.0 - smoothstep(1.12, 1.54, r));
        float aura_strength = aura_band * h * pop_taper * fade_out * open_fade * flicker;
        o.rgb += mix(crimson, vec3(1.0, 0.68, 0.24), 0.62) * aura_strength * 0.34;
    }

    return o;
}
