float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) < 0.00001 && abs(y) < 0.00001) ? 0.00001 : x);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 cave = vec3(0.055, 0.043, 0.078);
    vec3 deep = vec3(0.025, 0.019, 0.038);
    vec3 col = mix(cave, deep, smoothstep(0.15, 1.55, r));

    // Subtle volcanic mineral grain and amethyst dust glint
    float g = fbm(p * 3.4 + vec2(1.7, -0.9));
    col += vec3(0.032, 0.020, 0.052) * smoothstep(0.42, 0.78, g) * (1.0 - smoothstep(0.55, 1.65, r));
    return col;
}

float geode_outline(vec2 dir, float rock_f) {
    // Seamless periodic fractured volcanic basalt rind (no -PI/+PI cut)
    float a = safe_atan(dir.y, dir.x);
    float lobes = 0.052 * cos(3.0 * a + 0.45)
                + 0.036 * sin(5.0 * a - 1.15)
                + 0.024 * cos(7.0 * a + 2.10)
                + 0.016 * sin(11.0 * a - 0.60);
    float chip = (rock_f - 0.5) * 0.078;
    // Angular rock cleavage flats
    float facet = 0.015 * abs(sin(6.0 * a + rock_f * 1.4));
    return 1.075 + lobes + chip - facet;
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
    float outer_fade = 1.0 - smoothstep(1.42, 1.65, r);

    // Slice field matching [wheel].open_turn = 0.45 and twist = 0.0
    Slice s = slice_at(p, (1.0 - open) * 0.45);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(s.angle / half_w, -1.0, 1.0);
    float abs_u = abs(u);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float hover_taper = max(cos(u * 1.5707963), 0.0);

    vec2 rad_dir = p / max(r, 0.0001);
    vec2 tan_dir = vec2(rad_dir.y, -rad_dir.x);

    // Seamless periodic rock coordinate for basalt & agate strata
    float turn = (1.0 - open) * 0.45;
    float ct = cos(turn);
    float st = sin(turn);
    vec2 p_rot = vec2(ct * p.x + st * p.y, -st * p.x + ct * p.y) / pop;
    vec2 dir_rot = p_rot / max(length(p_rot), 0.0001);

    // Shared FBM evaluations (strictly <= 5 total including ground)
    float f_rock = fbm(dir_rot * 2.6 + vec2(3.1, -1.8));
    float f_grain = fbm(p_rot * 5.2 + vec2(-2.4, 4.1));
    float f_crystal = fbm(p_rot * 10.5 + vec2(1.2, 2.7));

    // Fractured basalt outer contour with tapered hover heave
    float outer_r = geode_outline(dir_rot, f_rock) + 0.056 * h_pop * hover_taper;
    float d_outer = r_u - outer_r;

    // Inward-pointing trigonal amethyst crystal teeth lining the central cavity
    // Tooth count adapts smoothly to any slice count (2..12)
    float teeth_n = max(3.0, floor(s.width * 5.8 + 0.5));
    float tooth_phase = (u * 0.5 + 0.5) * teeth_n;
    float tooth_id = floor(tooth_phase);
    float tf = fract(tooth_phase) * 2.0 - 1.0; // -1..+1 across each crystal prism
    float tooth_jitter = hash(vec2(s.id * 13.7 + tooth_id, 4.3));
    float tooth_len = 0.055 + 0.048 * tooth_jitter + 0.022 * h_pop * hover_taper;
    // Sharp triangular/rhombohedral crystal tip pointing inward toward center
    float tip_profile = 1.0 - abs(tf);
    float inner_crystal_r = 0.488 - tooth_len * pow(max(tip_profile, 0.0), 1.35);
    // Keep 0.0..0.385 completely open for cavity center text
    inner_crystal_r = max(inner_crystal_r, 0.392);

    // Soft volcanic drop shadow beneath jagged basalt geode
    float shad = (1.0 - smoothstep(-0.04, 0.24, d_outer)) * outer_fade * vis;
    lay(o, vec3(0.014, 0.009, 0.022), shad * (desktop ? 0.68 : 0.50));

    // Violet crystal resonance halo outside hovered basalt lobe
    if (h_pop > 0.01) {
        float aura = exp(-max(d_outer, 0.0) * 14.0) * h_pop * hover_taper * outer_fade * open_glow;
        o.rgb += mix(amethyst_col * 1.45, accent, 0.55) * aura * 0.38;
    }

    // 1. Hollow Dark Druzy Geode Cavity Core (0.0 .. 0.49, underneath inward crystal tips)
    // Purely continuous in p_rot (zero s.id!) so center medallion has zero seams
    float d_cavity_bg = r_u - 0.51;
    float cav_cov = cover(d_cavity_bg) * vis;
    if (cav_cov > 0.0001) {
        float cav_depth = smoothstep(0.0, 0.44, r_u);
        vec3 void_center = vec3(0.048, 0.028, 0.072);
        vec3 void_wall = mix(vec3(0.095, 0.048, 0.148), amethyst_col * 0.32, 0.5);
        vec3 cav_col = mix(void_center, void_wall, cav_depth);

        // Micro-druzy quartz pinpoints twinkling near outer cavity rim (0.29..0.46)
        vec2 druzy_cell = floor(p_rot * 34.0);
        vec2 druzy_f = fract(p_rot * 34.0) - 0.5;
        float dh = hash(druzy_cell + vec2(7.1, 2.3));
        float d_pt = 1.0 - smoothstep(0.08, 0.32, length(druzy_f));
        float twinkle = 0.5 + 0.5 * sin(time * (1.8 * speed + 0.6) + dh * 31.4 + dot(mouse, druzy_cell) * 0.25);
        float druzy_ring = smoothstep(0.28, 0.42, r_u);
        float druzy_glint = step(0.80, dh) * d_pt * sq(twinkle) * druzy_ring * sparkle;
        cav_col += mix(accent, vec3(1.0, 0.96, 1.0), 0.55) * druzy_glint * 0.48;

        // Subtle dark vignette keeping 0.0..0.34 high-contrast for text_center (#fcf5ff)
        cav_col *= mix(0.88, 1.0, smoothstep(0.22, 0.42, r_u));
        lay(o, cav_col, cav_cov * 0.99);
    }

    // 2. Stratified Geode Body: Basalt Rind -> Chalcedony Agate -> Faceted Amethyst Teeth
    float d_ring = max(d_outer, inner_crystal_r - r_u);
    float geode_cov = cover(d_ring) * vis;
    if (geode_cov > 0.0001) {
        float edge_in = max(outer_r - r_u, 0.0);
        float crust_w = 0.115 + 0.018 * (f_grain - 0.5);
        float agate_w = agate_bands ? (0.118 + 0.016 * sin(f_rock * 9.0 + f_grain * 4.0)) : 0.026;
        float crystal_start = crust_w + agate_w;

        // Mouse-driven jeweler studio light
        vec2 lamp = mix(vec2(-0.58, 0.72), mouse, 0.82 * mouse_on);
        vec3 ldir = normalize(vec3(lamp - p, 0.95));
        vec3 vdir = normalize(vec3((mouse - p) * (0.55 * mouse_on), 1.0));
        vec3 hdir = normalize(ldir + vdir);

        // --- Zone A: Faceted Amethyst Crystal Bed & Inward Pointing Teeth ---
        float label_zone = 1.0 - smoothstep(0.10, 0.22, abs(r_u - 0.68));
        float dist_from_tip = max(r_u - inner_crystal_r, 0.0);

        // Three-plane rhombohedral crystal facet normal per tooth
        float facet_side = sign(tf + 0.0001);
        float ridge_sharp = smoothstep(0.0, 0.08, abs(tf));
        float pyramid_zone = 1.0 - smoothstep(0.03, 0.16, dist_from_tip);
        float facet_tilt_t = facet_side * mix(0.46, 0.72, pyramid_zone) * ridge_sharp;
        float facet_tilt_r = mix(-0.18, -0.58, pyramid_zone) + (tooth_jitter - 0.5) * 0.28;
        vec3 crys_nrm = normalize(vec3(tan_dir * facet_tilt_t + rad_dir * facet_tilt_r, 0.85));

        float c_ndl = clamp(dot(crys_nrm, ldir), 0.0, 1.0);
        float c_spec = pow(max(dot(crys_nrm, hdir), 0.0), 34.0);
        float c_spark = pow(max(dot(crys_nrm, hdir), 0.0), 72.0);
        float c_fres = pow(max(1.0 - clamp(dot(crys_nrm, vdir), 0.0, 1.0), 0.0), 2.5);

        // Phantom amethyst chevron color zoning inside each crystal prism
        float chevron = 0.5 + 0.5 * sin((dist_from_tip * 34.0 + abs(tf) * 5.2 + tooth_jitter * 6.283));
        float prism_seam = 1.0 - smoothstep(0.0, 0.14, 1.0 - abs(tf));
        float apex_edge = (1.0 - smoothstep(0.0, 0.09, abs(tf))) * pyramid_zone;

        // Unpicked amethyst: deep velvety royal violet with luminous crystal tips & facet glints
        vec3 deep_am = mix(vec3(0.085, 0.034, 0.165), amethyst_col * 0.52, 0.52 + 0.48 * c_ndl);
        vec3 mid_am = mix(amethyst_col * 0.65, accent * 0.68, chevron * 0.42);
        vec3 unpicked_crys = mix(deep_am, mid_am, 0.35 * (1.0 - 0.55 * label_zone) + 0.42 * pyramid_zone);
        // Facet shadow grooves between adjacent crystal teeth
        unpicked_crys *= (0.72 + 0.28 * (1.0 - prism_seam * 0.65));
        // Sharp specular facet edge flashes & inward tooth tip gleam
        unpicked_crys += mix(accent, vec3(1.0, 0.95, 1.0), 0.58) * (c_spec * 0.55 + c_spark * 0.95) * sparkle * (1.0 - 0.52 * label_zone);
        unpicked_crys += accent * (apex_edge * 0.36 + c_fres * 0.22) * (1.0 - 0.50 * label_zone);
        // Lock deep rich contrast behind ivory text (#f8f1ff) at label_radius
        unpicked_crys = mix(unpicked_crys, min(unpicked_crys, vec3(0.16, 0.075, 0.26)), label_zone * 0.62);

        // Picked amethyst: sunlit backlit cathedral amethyst-lilac crystal glow
        vec3 lit_base = mix(vec3(0.93, 0.85, 0.99), accent * 1.12, 0.38);
        vec3 picked_crys = mix(lit_base * 0.86, lit_base * 1.06, 0.45 + 0.55 * c_ndl);
        picked_crys = mix(picked_crys, mix(vec3(0.99, 0.94, 1.0), amethyst_col * 1.35, 0.28), chevron * 0.22 * (1.0 - 0.45 * label_zone));
        picked_crys *= (0.88 + 0.12 * (1.0 - prism_seam * 0.5));
        picked_crys += vec3(0.24, 0.19, 0.28) * (c_spec * 0.6 + apex_edge * 0.45) * sparkle;

        vec3 col = mix(unpicked_crys, picked_crys, h);

        // Natural crystal cleavage divider vein between sectors
        float div_d = (half_w - abs(s.angle)) * r_u;
        float div_vein = (1.0 - smoothstep(0.004, 0.020, div_d)) * smoothstep(inner_crystal_r + 0.01, inner_crystal_r + 0.05, r_u);
        vec3 vein_col = mix(vec3(0.05, 0.02, 0.09), mix(accent, vec3(1.0, 0.94, 1.0), 0.5), h * smoothstep(0.0, 0.014, div_d) * 0.72 + 0.12);
        col = mix(col, vein_col, div_vein * 0.72);

        // --- Zone B: Concentric Banded Chalcedony Agate Fortification Rings ---
        float agate_t = clamp((edge_in - crust_w) / max(agate_w, 0.001), 0.0, 1.0);
        float in_agate = smoothstep(crust_w - 0.012, crust_w + 0.010, edge_in)
                       * (1.0 - smoothstep(crystal_start - 0.014, crystal_start + 0.012, edge_in));
        if (agate_bands && in_agate > 0.001) {
            float band_coord = agate_t * 19.0 + f_grain * 2.2 + f_crystal * 0.85;
            float b1 = 0.5 + 0.5 * sin(band_coord * 2.1);
            float b2 = 0.5 + 0.5 * cos(band_coord * 4.7 + 1.1);
            float milky_line = smoothstep(0.80, 0.96, 0.5 + 0.5 * sin(band_coord * 3.4 - 0.5));

            vec3 ag_dark = mix(vec3(0.22, 0.26, 0.34), amethyst_col * 0.55, 0.35);
            vec3 ag_mid = mix(agate_col * 0.88, vec3(0.76, 0.82, 0.88), b1 * 0.55);
            vec3 ag_col = mix(ag_dark, ag_mid, 0.35 + 0.65 * b2);
            ag_col = mix(ag_col, vec3(0.94, 0.92, 0.97), milky_line * 0.78);
            // Waxy chalcedony sheen
            vec3 ag_nrm = normalize(vec3(rad_dir * (0.35 * sin(band_coord * 2.1)), 1.0));
            float ag_ndl = clamp(dot(ag_nrm, ldir), 0.0, 1.0);
            float ag_spec = pow(max(dot(ag_nrm, hdir), 0.0), 18.0);
            ag_col *= (0.74 + 0.34 * ag_ndl);
            ag_col += vec3(0.22, 0.24, 0.28) * ag_spec;
            ag_col = mix(ag_col, mix(ag_col, accent * 1.15, 0.36), h * hover_taper);

            // Crisp mineral transition groove between agate & amethyst crystals
            float inner_seam = 1.0 - smoothstep(0.0, 0.014, abs(edge_in - crystal_start));
            col = mix(col, vec3(0.88, 0.84, 0.94), inner_seam * 0.55);
            col = mix(col, ag_col, in_agate * 0.96);
        }

        // --- Zone C: Jagged Dark Volcanic Basalt Rind ---
        float in_crust = 1.0 - smoothstep(crust_w - 0.014, crust_w + 0.012, edge_in);
        if (in_crust > 0.001) {
            // Vesicular rough volcanic stone texture & green celadonite rim trace
            float pits = smoothstep(0.62, 0.82, f_crystal);
            float slope = (f_grain - 0.5) * 1.15 + (f_crystal - 0.5) * 0.65;
            vec3 rock_nrm = normalize(vec3(rad_dir * (0.48 - edge_in * 3.0) + tan_dir * slope, 0.86));
            float r_ndl = clamp(dot(rock_nrm, ldir), 0.0, 1.0);

            vec3 rock = mix(basalt_col * 0.58, basalt_col * 1.25, r_ndl);
            rock *= (1.0 - pits * 0.38);
            // Subtle olive-celadonite volcanic alteration lining the inner basalt edge
            float celad = smoothstep(crust_w * 0.55, crust_w, edge_in) * smoothstep(0.35, 0.72, f_grain);
            rock = mix(rock, vec3(0.20, 0.32, 0.26), celad * 0.52);
            // Chipped outer rock lip rim highlight
            float chip_lip = (1.0 - smoothstep(0.0, 0.024, edge_in)) * (0.55 + 0.45 * r_ndl);
            rock += mix(vec3(0.22, 0.20, 0.25), accent * 0.45, h * hover_taper) * chip_lip * 0.55;

            col = mix(col, rock, in_crust * 0.98);
        }

        // Crisp crystalline highlight rim along every inward-pointing amethyst tooth tip
        float tooth_rim = (1.0 - smoothstep(0.0, max(px * 2.6, 0.010), dist_from_tip)) * (0.65 + 0.35 * tip_profile);
        col = mix(col, mix(accent * 1.15, vec3(1.0, 0.97, 1.0), 0.62), tooth_rim * (0.65 + 0.30 * h * hover_taper));

        lay(o, col, geode_cov * 0.98);

        // Additive amethyst crystal glint on picked tooth crowns & facets
        if (h > 0.01) {
            float crown_spark = (tooth_rim * 0.65 + c_spark * sparkle * 0.85) * h * hover_taper * geode_cov * outer_fade * open_glow;
            o.rgb += mix(accent, vec3(1.0, 0.94, 1.0), 0.55) * crown_spark * 0.34;
        }
    }

    // Crisp outer fractured basalt contour edge definition
    float rim_edge = (1.0 - smoothstep(0.0, max(px * 2.5, 0.008), abs(d_outer))) * vis * outer_fade;
    lay(o, mix(basalt_col * 1.65, accent * 0.85, h * hover_taper * 0.65), rim_edge * 0.78);

    // Subtle inner geode cavity rim & glowing crystal progress_arc
    float cav_bezel = (1.0 - smoothstep(0.004, 0.015, abs(r_u - 0.392))) * vis;
    lay(o, mix(amethyst_col * 0.9, accent, 0.48), cav_bezel * 0.62);

    float prog = progress_arc(p, 0.392 * pop, 0.016) * vis;
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.96, 1.0), 0.42);
        lay(o, prog_col, prog * 0.98);
        o.rgb += accent * prog * 0.32 * outer_fade * open_glow;
    }

    return o;
}
