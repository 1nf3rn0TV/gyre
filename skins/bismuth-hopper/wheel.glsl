float sq(float x) {
    return x * x;
}

vec3 bismuth_oxide(float phase) {
    // Bi2O3 thin-film metallic interference: molten gold -> magenta -> electric violet -> cobalt -> cyan -> lime-gold
    vec3 a = vec3(0.54, 0.52, 0.58);
    vec3 b = vec3(0.46, 0.45, 0.42);
    vec3 c = vec3(1.00, 1.00, 1.00);
    vec3 d = vec3(0.04, 0.34, 0.66);
    vec3 col = a + b * cos(TAU * (c * phase + d));
    // Boost chromatic metallic punch
    float luma = dot(col, vec3(0.299, 0.587, 0.114));
    return clamp(mix(vec3(luma), col, 1.32), 0.0, 1.0);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 slate = vec3(0.039, 0.051, 0.086);
    vec3 deep = vec3(0.018, 0.023, 0.042);
    vec3 col = mix(slate, deep, smoothstep(0.15, 1.55, r));

    // Faint rectilinear stepped mineral grid reflection on dark lab slate
    vec2 g = abs(fract(p * 4.5) - 0.5);
    float grid = 1.0 - smoothstep(0.46, 0.495, max(g.x, g.y));
    float f = fbm(p * 2.4 + vec2(0.7, -1.2));
    col += bismuth_oxide(r * 0.45 + f * 0.35 + 0.18) * grid * 0.055 * (1.0 - smoothstep(0.45, 1.62, r));
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.0001) {
        return o;
    }

    float pop = max(open, 0.001);
    float open_glow = clamp(open, 0.0, 1.0);
    float r_u = r / pop;
    float px = 1.0 / max(radius, 1.0);
    float outer_fade = 1.0 - smoothstep(1.38, 1.65, r);

    // Slice field matching [wheel].open_turn = 0.5236 and twist = 0.0
    Slice s = slice_at(p, (1.0 - open) * 0.5236);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(s.angle / half_w, -1.0, 1.0);
    float abs_u = abs(u);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    // Strictly zero at slice dividers so architectural cubic turrets never shear on hover
    float hover_taper = 1.0 - smoothstep(0.70, 0.92, abs_u);

    vec2 rad_dir = p / max(r, 0.0001);
    vec2 tan_dir = vec2(rad_dir.y, -rad_dir.x);

    // Local rectilinear crystal coordinates aligned cleanly to each slice
    float ca = cos(s.angle);
    float sa = sin(s.angle);
    vec2 lp = vec2(r_u * sa, r_u * ca);

    // Continuous rotated coordinates for center core & shared grain (zero s.id)
    float turn = (1.0 - open) * 0.5236;
    float ct = cos(turn);
    float st = sin(turn);
    vec2 p_rot = vec2(ct * p.x + st * p.y, -st * p.x + ct * p.y) / pop;

    float f_ox = fbm(p_rot * 3.8 + vec2(1.4, -2.1));

    // Crisp architectural Bismuth hopper-crystal stepped cubic-terrace silhouette
    // Hopper growth builds taller flanking corner bastions & stepped inner crowns
    float step_outer = 0.056 * (1.0 - smoothstep(0.74, 0.78, abs_u));
    float step_flank = 0.052 * (smoothstep(0.28, 0.32, abs_u) * (1.0 - smoothstep(0.68, 0.72, abs_u)));
    float step_crown = 0.028 * (1.0 - smoothstep(0.14, 0.18, abs_u));
    float flat_rect = mix(0.0, 0.038 * (1.0 / max(ca, 0.65) - 1.0), 1.0 - smoothstep(0.70, 0.90, abs_u));
    float terrace_h = 0.968 + step_outer + step_flank + step_crown + flat_rect;
    float hover_lift = 0.068 * h_pop * hover_taper;
    float outer_r = terrace_h + hover_lift;
    float d_outer = r_u - outer_r;

    // Crisp geometric drop shadow
    float shad = (1.0 - smoothstep(-0.03, 0.22, d_outer)) * outer_fade * vis;
    lay(o, vec3(0.010, 0.012, 0.024), shad * (desktop ? 0.68 : 0.50));

    // Oxidized rainbow prism aura outside hovered cubic bastion
    if (h_pop > 0.01) {
        float aura = exp(-max(d_outer, 0.0) * 14.0) * h_pop * hover_taper * outer_fade * open_glow;
        vec3 aura_col = bismuth_oxide(oxide_shift + 0.18 + time * 0.08 * speed + abs_u * 0.25);
        o.rgb += aura_col * aura * 0.42;
    }

    // 1. Stepped Bismuth Hopper-Crystal Labyrinth Ring (0.40 .. outer_r)
    float inner_r = 0.402;
    float d_ring = max(d_outer, inner_r - r_u);
    float ring_cov = cover(d_ring) * vis;
    if (ring_cov > 0.0001) {
        float label_zone = 1.0 - smoothstep(0.10, 0.21, abs(r_u - 0.69));

        // Normalized rectilinear hopper-cavity box coordinates inside each sector
        float r_span = max(outer_r - inner_r, 0.01);
        float rn = clamp((r_u - inner_r) / r_span, 0.0, 1.0);
        // Box Chebyshev metric in sector space creates crisp nested rectangular hopper terraces!
        vec2 box_p = vec2(u * 1.06, (rn - 0.50) * 2.02);
        float box_d = max(abs(box_p.x), abs(box_p.y));

        // Quantized architectural hopper staircase (5 discrete stepped terraces!)
        float step_count = terrace_steps ? 5.0 : 3.0;
        float stair_coord = box_d * step_count;
        float step_idx = floor(stair_coord);
        float step_f = fract(stair_coord);

        // Crisp 90-degree architectural risers & flat terrace decks
        float riser_wall = 1.0 - smoothstep(0.0, 0.19, step_f);
        float step_shadow = (1.0 - smoothstep(0.16, 0.34, step_f)) * smoothstep(0.06, 0.18, step_f);
        float rim_bevel = 1.0 - smoothstep(0.84, 0.99, step_f);

        // Secondary interlocking labyrinth cross-ribs on outer & inner terrace walls
        vec2 lab_uv = vec2(lp.x * 9.0, (lp.y - 0.69) * 9.0);
        float lab_x = abs(fract(lab_uv.x) - 0.5);
        float lab_y = abs(fract(lab_uv.y) - 0.5);
        float lab_line = (1.0 - smoothstep(0.41, 0.48, max(lab_x, lab_y))) * smoothstep(0.48, 0.72, box_d);

        // Determine crisp architectural facet normal (orthogonal walls along X or Y!)
        float is_x_wall = step(abs(box_p.y), abs(box_p.x));
        vec2 wall_axis = mix(rad_dir * sign(box_p.y + 0.0001), tan_dir * sign(box_p.x + 0.0001), is_x_wall);
        float tilt = (riser_wall * 0.78 - rim_bevel * 0.34) * (terrace_steps ? 1.0 : 0.65);
        vec3 nrm = normalize(vec3(wall_axis * tilt, 0.88));

        // Mouse-interactive studio directional lighting & viewing Fresnel
        vec2 lamp = mix(vec2(-0.56, 0.72), mouse, 0.85 * mouse_on);
        vec3 ldir = normalize(vec3(lamp - p, 1.05));
        vec3 vdir = normalize(vec3((mouse - p) * (0.70 * mouse_on), 1.0));
        vec3 hdir = normalize(ldir + vdir);
        float ndl = clamp(dot(nrm, ldir), 0.0, 1.0);
        float ndv = clamp(dot(nrm, vdir), 0.0, 1.0);
        float spec = pow(max(dot(nrm, hdir), 0.0), 36.0);

        // Hyper-vivid Bi2O3 thin-film interference phase shifted by terrace depth, angle, and mouse!
        float film_phase = oxide_shift
                         + step_idx * 0.165
                         + (1.0 - ndv) * 0.62
                         + (lp.x * 0.24 + lp.y * 0.28)
                         + f_ox * 0.18
                         + 0.06 * sin(time * 0.55 * speed + step_idx * 1.1);
        vec3 rainbow = bismuth_oxide(film_phase);
        vec3 edge_rainbow = bismuth_oxide(film_phase + 0.26);
        float irid = clamp(iridescence, 0.0, 1.8);

        // Unpicked sector: dark oxidized metallic bismuth floor with blazing rainbow terrace risers!
        float terrace_shade = 0.72 + 0.28 * (step_idx / max(step_count, 1.0));
        vec3 dark_deck = mix(metal_col * 0.45, metal_col * 0.88, ndl) * terrace_shade;
        // Blend metallic rainbow sheen softly onto decks, blazing at 100% on risers & corners
        float deck_irid = clamp(0.24 * irid, 0.0, 0.46) * (1.0 - 0.58 * label_zone);
        vec3 unpicked = mix(dark_deck, rainbow * mix(vec3(0.45), vec3(0.88), ndl), deck_irid);
        unpicked *= (1.0 - step_shadow * 0.52);
        // Blazing oxidized iridescent bevels on every architectural hopper riser!
        float wall_boost = clamp(riser_wall * 0.86 + rim_bevel * 0.55 + lab_line * 0.42, 0.0, 1.0);
        unpicked = mix(unpicked, mix(edge_rainbow, accent, 0.22) * (0.72 + 0.42 * ndl), wall_boost * clamp(irid * 0.68, 0.0, 0.90) * (1.0 - 0.52 * label_zone));
        unpicked += mix(rainbow, vec3(1.0), 0.42) * spec * (0.48 + 0.52 * wall_boost) * (1.0 - 0.55 * label_zone);
        // Enforce crisp dark metallic floor behind #f5f8ff label text
        unpicked = mix(unpicked, min(unpicked, vec3(0.11, 0.14, 0.22)), label_zone * 0.66);

        // Picked sector: luminous iridescent champagne-cyan-gold metallic hopper terrace!
        vec3 light_prism = mix(vec3(0.90, 0.95, 1.0), rainbow, clamp(0.44 * irid, 0.0, 0.62));
        vec3 picked = mix(light_prism * 0.86, light_prism * 1.08, 0.45 + 0.55 * ndl);
        picked *= (1.0 - step_shadow * 0.26);
        picked = mix(picked, mix(edge_rainbow, vec3(1.0, 0.98, 0.92), 0.48), wall_boost * 0.48);
        picked += mix(accent, step_glow, 0.4) * spec * 0.36;

        vec3 col = mix(unpicked, picked, h);

        // Stepped rectilinear divider trench separating adjacent hopper chambers
        float div_d = (half_w - abs(s.angle)) * r_u;
        float div_trench = 1.0 - smoothstep(0.004, 0.018, div_d);
        float div_lip = (1.0 - smoothstep(0.014, 0.030, div_d)) * (1.0 - div_trench);
        col = mix(col, vec3(0.035, 0.045, 0.085), div_trench * 0.90);
        col = mix(col, mix(edge_rainbow, accent, 0.35), div_lip * (0.58 + 0.35 * h));

        lay(o, col, ring_cov * 0.99);

        // Sharp prism corner gleam on hovered architectural terrace edges
        if (h > 0.01) {
            float edge_gleam = (riser_wall * 0.55 + spec * 0.75) * h * ring_cov * outer_fade * open_glow;
            o.rgb += mix(edge_rainbow, vec3(1.0), 0.35) * edge_gleam * 0.26;
        }
    }

    // Razor-crisp oxidized rainbow metallic rim tracing the stepped cubic outer silhouette
    float rim_px = (1.0 - smoothstep(0.0, max(px * 2.8, 0.010), abs(d_outer))) * vis * outer_fade;
    vec3 rim_col = bismuth_oxide(oxide_shift + 0.42 + (p_rot.x - p_rot.y) * 0.32 + time * 0.06 * speed);
    lay(o, mix(rim_col, vec3(1.0, 0.98, 1.0), 0.30 + 0.30 * h * hover_taper), rim_px * 0.94);

    // 2. Center Stepped Octagonal Bismuth Hopper Well (0.0 .. 0.402, zero s.id!)
    float d_core = r_u - inner_r;
    float core_cov = cover(d_core) * vis;
    if (core_cov > 0.0001) {
        // Continuous octagonal Chebyshev stepped hopper geometry in p_rot
        vec2 ap = abs(p_rot);
        float oct_r = max(max(ap.x, ap.y), (ap.x + ap.y) * 0.7071068);
        float c_stair = oct_r * 16.0;
        float c_f = fract(c_stair);
        float c_riser = (1.0 - smoothstep(0.0, 0.20, c_f)) * smoothstep(0.26, 0.39, r_u);

        vec3 core_col = mix(vec3(0.044, 0.056, 0.098), vec3(0.072, 0.092, 0.152), smoothstep(0.0, inner_r, r_u));
        vec3 core_irid = bismuth_oxide(oxide_shift + floor(c_stair) * 0.18 + (p_rot.x + p_rot.y) * 0.4);
        core_col = mix(core_col, core_irid * 0.78, c_riser * 0.62 * clamp(iridescence, 0.0, 1.4));
        lay(o, core_col, core_cov * 0.99);
    }

    // Crisp metallic inner hopper bezel & iridescent progress_arc
    float inner_bezel = (1.0 - smoothstep(0.004, 0.015, abs(d_core))) * vis;
    lay(o, mix(accent, step_glow, 0.38), inner_bezel * 0.88);

    float prog = progress_arc(p, 0.402 * pop, 0.017) * vis;
    if (prog > 0.0001) {
        vec3 prog_col = mix(bismuth_oxide(oxide_shift + 0.15 + time * 0.12 * speed), vec3(1.0, 0.98, 1.0), 0.35);
        lay(o, prog_col, prog * 0.99);
        o.rgb += accent * prog * 0.34 * outer_fade * open_glow;
    }

    return o;
}
