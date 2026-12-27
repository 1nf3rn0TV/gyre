vec3 ground(vec2 p) {
    float r = length(p);
    // Matte charcoal toy-building baseplate grid with subtle embossed stud circles
    vec2 cell = fract(p * 6.5) - vec2(0.5);
    float d_dot = length(cell) - 0.22;
    float dot_rim = (1.0 - smoothstep(-0.04, 0.04, abs(d_dot))) * 0.06;
    float dot_fill = (1.0 - smoothstep(-0.02, 0.04, d_dot)) * 0.035;
    vec3 mat_col = vec3(0.075, 0.095, 0.132);
    mat_col += vec3(0.05, 0.06, 0.08) * (dot_rim + dot_fill);
    mat_col *= 1.0 - 0.34 * smoothstep(0.35, 1.58, r);
    return mat_col;
}

float sd_octagon(vec2 p, float rad) {
    vec2 a = abs(p);
    float d1 = max(a.x, a.y) - rad;
    float d2 = (a.x + a.y) * 0.70710678 - rad;
    return max(d1, d2);
}

vec3 apply_stud(vec2 local_xy, float stud_r, vec3 deck_col, vec3 base_col, vec2 local_light, float gloss) {
    // 1. Crisp directional cast shadow on the brick deck
    vec2 sh_off = -local_light * (stud_r * 0.42);
    float d_sh = length(local_xy - sh_off) - stud_r * 1.03;
    float sh_m = (1.0 - smoothstep(-0.008, 0.016, d_sh));

    // 2. Cylindrical base footprint + slight upward parallax on stud cap
    float d_base = length(local_xy) - stud_r;
    vec2 cap_xy = local_xy - local_light * (stud_r * 0.14);
    float d_cap = length(cap_xy) - stud_r * 0.90;

    // Contact AO around stud base applied to deck BEFORE compositing AA stud fringe
    float base_ao = (1.0 - smoothstep(0.0, stud_r * 0.24, abs(d_base))) * smoothstep(-stud_r * 0.08, 0.012, d_base);
    float sh_darken = clamp(max(sh_m * 0.44, base_ao * 0.32), 0.0, 0.55);
    vec3 shadowed_deck = deck_col * (1.0 - sh_darken);

    // Sidewall shading
    float wall_m = cover(d_base);
    float cap_m = cover(d_cap);
    float total_a = max(wall_m, cap_m);
    if (total_a < 0.001) {
        return shadowed_deck;
    }

    vec2 cyl_n = normalize(local_xy + vec2(0.0001, 0.0001));
    float side_diff = max(dot(cyl_n, local_light), 0.0);
    float side_spec = pow(max(dot(cyl_n, normalize(local_light + vec2(0.0, 0.25))), 0.0), 18.0) * gloss;
    vec3 side_col = base_col * (0.48 + 0.62 * side_diff) + vec3(0.95, 0.97, 1.0) * side_spec * 0.38;

    // Glossy beveled top cap of ABS cylindrical stud
    vec3 cap_col = base_col * 1.12;
    float cap_r = length(cap_xy);
    float cap_bevel = smoothstep(stud_r * 0.68, stud_r * 0.90, cap_r);
    vec2 cap_n = normalize(cap_xy + vec2(0.0001, 0.0001));
    float rim_lit = dot(cap_n, local_light);
    cap_col += vec3(1.0, 1.0, 1.0) * max(rim_lit, 0.0) * cap_bevel * 0.45 * gloss;
    cap_col *= 1.0 - max(-rim_lit, 0.0) * cap_bevel * 0.28;

    // Embossed micro-logo mold ring on stud top
    float mold_ring = 1.0 - smoothstep(0.002, 0.008, abs(cap_r - stud_r * 0.46));
    cap_col += (base_col * 0.20 + vec3(0.10)) * mold_ring * (0.4 + 0.6 * max(rim_lit, 0.0));

    // Sharp glossy overhead reflection pill on top cap
    vec2 spec_p = cap_xy - local_light * (stud_r * 0.34);
    float top_glint = (1.0 - smoothstep(stud_r * 0.08, stud_r * 0.34, length(spec_p))) * 0.42 * gloss;
    cap_col += vec3(1.0, 1.0, 1.0) * top_glint;

    vec3 stud_col = mix(side_col, cap_col, cap_m);
    return mix(shadowed_deck, stud_col, total_a);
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

    float turn = (1.0 - open) * 0.2618;
    Slice s = slice_at(wp, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float hw = s.width * 0.5;

    // Local slice coordinates (+x radial along slice center, y tangential)
    vec2 sloc = vec2(r * cos(s.angle), r * sin(s.angle));
    vec2 wall_n = vec2(-sin(hw), cos(hw));
    float d_wall = dot(vec2(sloc.x, abs(sloc.y)), wall_n);

    vec2 rdir = wp / max(r, 0.0001);
    vec2 tdir = vec2(rdir.y, -rdir.x);
    vec2 light_dir = normalize(vec2(-0.55, 0.78) + mouse * 0.45 * mouse_on);

    // Project world light_dir into local stud frame (x = radial, y = tangential)
    float side_sgn = (s.angle >= 0.0) ? 1.0 : -1.0;
    vec2 local_light = normalize(vec2(dot(light_dir, rdir), dot(light_dir, tdir)) + vec2(0.0001, 0.0001));

    // Snappy stepped interlocking brick outer silhouette per slice (not a plain circle!)
    // Center 62% of each brick juts cleanly outward like an interlocking toy lug tab
    float tab_ang = abs(s.angle) / max(hw, 0.001);
    float lug_step = 1.0 - smoothstep(0.56, 0.64, tab_ang);
    float pop_out = h_pop * 0.036 * smoothstep(0.25, 1.0, open);
    float r_brick_out = 1.018 + 0.056 * lug_step + pop_out;
    float r_brick_in = 0.418;

    // Crisp injection-molded brick module SDF with clean seam trenches between slices
    float seam_half = 0.010;
    float d_rad_in = r_brick_in - r;
    float d_rad_out = r - r_brick_out;
    float d_side = d_wall + seam_half;
    // Chamfered blocky outer brick corners with exact rounded fillet
    float d_brick = max(max(d_rad_in, d_rad_out), d_side);
    if (d_rad_out > -0.016 && d_side > -0.016) {
        vec2 corner_q = max(vec2(d_rad_out + 0.016, d_side + 0.016), vec2(0.0));
        d_brick = max(d_brick, length(corner_q) - 0.016);
    }

    // Crisp studio drop shadow underneath interlocking brick ring
    float sh_off_r = dot(vec2(0.032, -0.044) + vec2(0.012, -0.018) * h_pop, rdir);
    float d_sh_out = (r - sh_off_r) - r_brick_out;
    float sh_a = (1.0 - smoothstep(-0.04, 0.16 + 0.06 * h_pop, d_sh_out)) * smoothstep(0.32, 0.55, r) * (0.48 + 0.14 * h) * open_a;
    sh_a *= (1.0 - smoothstep(1.38, 1.64, r_raw));
    lay(o, vec3(0.015, 0.02, 0.035), sh_a);

    // Dark recessed ABS interlocking sub-chassis visible inside brick seam trenches (overlaps under octagon hub)
    float chassis_d = max(0.345 - r, r - 0.995);
    float chassis_m = cover(chassis_d) * open_a;
    if (chassis_m > 0.001) {
        vec3 ch_col = vec3(0.075, 0.088, 0.115);
        lay(o, ch_col, chassis_m);
    }

    // Playful sunny aura behind picked yellow brick
    if (h_pop > 0.02) {
        float pick_glow = (1.0 - smoothstep(0.0, 0.22, d_rad_out)) * smoothstep(-0.06, 0.06, d_rad_out);
        o.rgb += accent * pick_glow * h_pop * 0.34 * open_a * (1.0 - smoothstep(1.40, 1.64, r_raw));
    }

    // 1. Main Glossy Molded ABS Interlocking Bricks
    float brick_m = cover(d_brick) * open_a;
    if (brick_m > 0.001) {
        // Classic primary toy-box ABS palette adapting to ANY count 2..12 with zero seam collisions
        float idx3 = mod(s.id, 3.0);
        if (s.id > count - 1.5 && idx3 < 0.5 && count > 2.5) {
            idx3 = 1.0;
        }
        vec3 base_abs = brick_blue;
        if (multi_color) {
            vec3 c0 = brick_red;
            vec3 c1 = brick_blue;
            vec3 c2 = brick_green;
            base_abs = (idx3 < 0.5) ? c0 : ((idx3 < 1.5) ? c1 : c2);
        }

        // Picked brick snaps into glossy sunshine toy yellow (high contrast with #16181f text_picked!)
        vec3 brick_col = mix(base_abs, accent, h * 0.98);

        // Crisp 45-degree molded plastic bevels along all 4 brick borders
        float bev_w = 0.026;
        float b_out = 1.0 - smoothstep(0.0, bev_w, abs(d_rad_out));
        float b_in = 1.0 - smoothstep(0.0, bev_w, abs(d_rad_in));
        float b_side = 1.0 - smoothstep(0.0, bev_w * 0.85, abs(d_side));

        // Outward bevel normal in world space
        vec2 bev_n = vec2(0.0);
        bev_n += rdir * b_out;
        bev_n -= rdir * b_in;
        bev_n += tdir * side_sgn * b_side;
        float bev_mag = clamp(max(max(b_out, b_in), b_side), 0.0, 1.0);
        vec2 n_xy = (bev_mag > 0.01) ? normalize(bev_n + vec2(0.0001, 0.0001)) : vec2(0.0);

        float bev_lit = dot(n_xy, light_dir);
        // Glossy ABS specular edge highlight
        float abs_spec = pow(max(bev_lit, 0.0), 6.0) * bev_mag * gloss_level;
        brick_col *= 0.90 + 0.16 * (1.0 - bev_mag) + 0.24 * bev_lit * bev_mag;
        brick_col += vec3(1.0, 1.0, 1.0) * abs_spec * 0.42;

        // Subtle recessed smooth-tile channel groove flanking the label track (0.54 .. 0.82)
        float tile_line_in = 1.0 - smoothstep(0.002, 0.009, abs(r - 0.545));
        float tile_line_out = 1.0 - smoothstep(0.002, 0.009, abs(r - 0.818));
        float tile_groove = max(tile_line_in, tile_line_out);
        brick_col *= 1.0 - 0.22 * tile_groove;
        // Micro-gloss sweep across the smooth label tile
        float tile_zone = smoothstep(0.545, 0.565, r) * (1.0 - smoothstep(0.800, 0.820, r));
        float sweep = pow(max(dot(normalize(wp * 0.85 + vec2(0.0001, 0.0001)), light_dir), 0.0), 10.0) * gloss_level;
        brick_col += vec3(1.0, 1.0, 1.0) * sweep * tile_zone * (0.14 + 0.08 * h);

        // 2. Raised Cylindrical ABS Toy-Brick Studs (adaptive to ANY count 2..12!)
        // A) Outer brick stud row at r = 0.918 (cleanly outside label_radius = 0.68)
        vec3 stud_plastic = mix(base_abs, accent, h * 0.98);
        float r_stud_out = 0.918 + pop_out * 0.55;
        float n_studs = max(1.0, floor(s.width * 0.918 / 0.215));
        float cell_w = s.width / n_studs;
        float cell_a = mod(s.angle + hw, cell_w) - cell_w * 0.5;
        vec2 stud_out_xy = vec2(r - r_stud_out, cell_a * r_stud_out);
        brick_col = apply_stud(stud_out_xy, 0.060, brick_col, stud_plastic, local_light, gloss_level);

        // B) Inner alignment micro-stud row at r = 0.478 (cleanly inside label_radius = 0.68)
        float r_stud_in = 0.478;
        float n_in = max(1.0, floor(s.width * 0.478 / 0.165));
        float cell_wi = s.width / n_in;
        float cell_ai = mod(s.angle + hw, cell_wi) - cell_wi * 0.5;
        vec2 stud_in_xy = vec2(r - r_stud_in, cell_ai * r_stud_in);
        brick_col = apply_stud(stud_in_xy, 0.041, brick_col, stud_plastic, local_light, gloss_level);

        // Crisp dark micro-edge AO right along brick outer perimeter
        float edge_dark = smoothstep(-0.008, 0.0, d_brick);
        brick_col *= 1.0 - 0.28 * edge_dark;

        lay(o, brick_col, brick_m);
    }

    // 3. Progress arc snapped into the recessed molded channel around the central hub
    float prog = progress_arc(wp, 0.402, 0.015) * open_a;
    if (prog > 0.001) {
        vec3 pcol = mix(accent, vec3(1.0, 0.94, 0.62), 0.30);
        lay(o, pcol, prog);
        o.rgb += pcol * prog * 0.35;
    }

    // 4. Chunky Chamfered Octagonal Dark-Graphite ABS Center Hub (0.0 .. 0.386)
    // Solid matte-dark backing guarantees >15:1 contrast for text_center on both #000 and #fff desktops!
    float d_hub = sd_octagon(wp, 0.356);
    float hub_sh = (1.0 - smoothstep(-0.01, 0.052, d_hub)) * open_a;
    lay(o, vec3(0.012, 0.016, 0.024), hub_sh * 0.56);

    float hub_m = cover(d_hub) * open_a;
    if (hub_m > 0.001) {
        vec3 hub_col = vec3(0.105, 0.122, 0.160);
        // Chamfered ABS octagon bezel highlight
        float hub_bev = smoothstep(-0.036, 0.0, d_hub);
        float hub_lit = dot(rdir, light_dir);
        hub_col *= 0.88 + 0.22 * hub_lit * hub_bev;
        hub_col += vec3(0.55, 0.62, 0.75) * pow(max(hub_lit, 0.0), 8.0) * hub_bev * 0.32 * gloss_level;
        // Crisp inset brick border groove
        float inset_g = 1.0 - smoothstep(0.002, 0.008, abs(d_hub + 0.038));
        hub_col = mix(hub_col, vec3(0.045, 0.052, 0.072), inset_g * 0.80);
        // Subtle matte ABS sheen on top center tile
        float top_s = pow(max(dot(normalize(wp * 1.6 + vec2(0.0001, 0.0001)), light_dir), 0.0), 10.0);
        hub_col += vec3(0.16, 0.18, 0.24) * top_s * 0.25 * gloss_level;
        lay(o, hub_col, hub_m);
    }

    if (desktop) {
        o.a = max(o.a, cover(d_hub) * open_a);
    }

    return o;
}
