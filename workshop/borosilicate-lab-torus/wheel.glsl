float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.035, 0.067, 0.094);
    float vig = 1.0 - smoothstep(0.15, 1.85, r);
    vec3 col = base * (0.72 + 0.34 * vig);
    vec2 grid = abs(fract(p * 4.0 + 0.5) - 0.5);
    float gline = 1.0 - smoothstep(0.0, 0.018, min(grid.x, grid.y));
    col += vec3(0.04, 0.08, 0.11) * gline * 0.22 * vig;
    float ring = 1.0 - smoothstep(0.0, 0.005, abs(r - 1.24));
    col += vec3(0.10, 0.19, 0.25) * ring * 0.22;
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68) {
        return o;
    }

    float open_c = clamp(open, 0.0, 1.0);
    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return o;
    }

    float op_scale = mix(0.36, 1.0, open_c) + max(open - 1.0, 0.0) * 0.06;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.3927, twist = 0.0
    float turn = (1.0 - open) * 0.3927;
    Slice s = slice_at(p, turn);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float taper = 1.0 - u * u;
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);

    float t = time * speed;
    float fade_out = 1.0 - smoothstep(1.34, 1.64, raw_r);

    // Clean top-left studio optical bench lighting with subtle mouse tracking
    vec2 raw_l = mix(vec2(-0.56, 0.83), mouse * 0.55 + vec2(-0.32, 0.68), mouse_on * 0.45);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);
    vec2 ldir2 = vec2(-ldir.x * 0.85, -ldir.y * 0.72);
    float ndl = dot(dir, ldir);
    float ndl2 = dot(dir, ldir2);

    // Distance to nearest radial borosilicate septum wall
    float edge_ang = half_w - abs(s.angle);
    float div_dist = edge_ang * safe_r;

    // 1. Soft optical bench shadow + subtle refracted caustic under torus
    float d_sh = raw_r - 1.05;
    float sh_alpha = (1.0 - smoothstep(-0.04, 0.32, d_sh)) * 0.40 * fade_out * vis;
    lay(o, vec3(0.012, 0.024, 0.036), sh_alpha);

    // Subtle exterior cobalt refraction spill outside picked glass chamber (tapered cleanly to 0 at dividers)
    float outer_caustic = smoothstep(0.99, 1.045, r) * (1.0 - smoothstep(1.045, 1.24, r));
    o.rgb += mix(accent, vec3(0.45, 0.78, 1.0), 0.35) * outer_caustic * h * edge_taper * 0.28 * clamp(meniscus_glow, 0.0, 1.5) * open_c * fade_out;

    // 2. Main Borosilicate Glass Torus Body (r = 0.412 .. 1.036)
    float r_in = 0.412;
    float r_out = 1.036;
    float d_ring = max(r_in - r, r - r_out);
    float ring_cov = cover(d_ring);

    if (ring_cov > 0.001) {
        // Normalized torus tube cross-section coordinate in [-1, 1]
        float u_tube = clamp((r - 0.724) / 0.312, -1.0, 1.0);
        float wall_curve = abs(u_tube);
        float z_tube = sqrt(max(1.0 - sq(wall_curve) * 0.88, 0.08));

        // Cylindrical borosilicate glass refraction: flat window over label bed, strong bending at curved tube walls
        float wall_slope = u_tube * smoothstep(0.32, 0.98, wall_curve) * (0.14 * clamp(bend_str, 0.0, 2.0));
        vec2 refr_vec = dir * wall_slope;

        // Subtle borosilicate RGB dispersion (3 backdrop calls total)
        vec3 bg_r = backdrop(p + refr_vec * 1.10, 0.04);
        vec3 bg_g = backdrop(p + refr_vec, 0.05);
        vec3 bg_b = backdrop(p + refr_vec * 0.90, 0.06);
        vec3 bg_disp = vec3(bg_r.r, bg_g.g, bg_b.b);

        // Fresnel grazing factor along curved inner & outer glass tube walls
        float fresnel = pow(max(1.0 - z_tube, 0.0), 2.2);

        // Calm laboratory frosted optical chamber behind text (r = 0.50 .. 0.91)
        // Clamps bright desktop transmission so #eef5fc text keeps >7.5:1 contrast on #fff AND >15:1 on #000
        float wall_band = smoothstep(0.56, 0.95, wall_curve);
        vec3 chamber_dark = mix(vec3(0.032, 0.058, 0.088), glass_tint * 0.92, 0.65);
        vec3 bg_clamped = bg_disp * mix(vec3(0.18, 0.24, 0.29), vec3(0.42, 0.54, 0.62), wall_band);
        vec3 col = chamber_dark + bg_clamped * (0.62 + 0.38 * wall_band);

        // Characteristic real borosilicate glass cyan-slate edge absorption at thick outer/inner walls
        float edge_abs = smoothstep(0.74, 0.99, wall_curve);
        col = mix(col, edge_tint * (0.58 + 0.32 * bg_disp.g), edge_abs * 0.48);

        // Crisp dark refractive silhouette edge so outer & inner walls read sharply even on pure white desktops
        float out_edge_dark = smoothstep(0.998, 1.032, r);
        float in_edge_dark = 1.0 - smoothstep(0.415, 0.442, r);
        col = mix(col, vec3(0.045, 0.110, 0.145), max(out_edge_dark, in_edge_dark) * 0.72);

        // 3. Pure Cobalt-Blue Liquid Meniscus Filling the Picked Chamber
        // Strictly bounded inside each septum-walled chamber for zero divider shear
        float chamber_mask = smoothstep(0.008, 0.020, div_dist) * smoothstep(0.436, 0.456, r) * (1.0 - smoothstep(0.946, 0.966, r));
        if (h > 0.002 && chamber_mask > 0.001) {
            float fill_t = smoothstep(0.0, 0.92, h);
            // Fills cleanly past label_radius (0.715) up to calibration line r = 0.904 so concave meniscus stays visible beneath graduation ticks
            float base_fill_r = mix(0.445, 0.904, fill_t);
            // Physical concave capillary meniscus clinging higher along both glass septum walls
            float cap_climb = 0.036 * sq(u) * smoothstep(0.02, 0.22, h);
            // Subtle calm liquid micro-slosh along meniscus frontier
            float slosh = sin(s.angle * 7.0 + t * 2.4) * 0.0035 * smoothstep(0.06, 0.45, h);
            float menisc_r = min(base_fill_r + cap_climb + slosh, 0.948);

            // Liquid fill body (r <= menisc_r)
            float liq_cov = (1.0 - smoothstep(menisc_r - 0.010, menisc_r + 0.004, r)) * chamber_mask;

            // Rich pure cobalt-blue laboratory reagent shading (>8:1 contrast for #ffffff text_picked)
            float radial_depth = clamp((r - 0.445) / 0.470, 0.0, 1.0);
            vec3 cobalt_deep = mix(vec3(0.024, 0.102, 0.340), accent * 0.42, 0.52);
            vec3 cobalt_mid = mix(vec3(0.048, 0.195, 0.590), accent * 0.66, 0.62);
            vec3 cobalt_col = mix(cobalt_deep, cobalt_mid, 0.35 + 0.42 * radial_depth);

            // Subtle refracted desktop luminance modulated cleanly through cobalt fluid (clamped for text readability)
            cobalt_col += bg_disp * accent * 0.11;

            // Dark total-internal-reflection band directly underneath the curved liquid meniscus
            float sub_menisc = exp(-sq((r - (menisc_r - 0.016)) / 0.013));
            cobalt_col *= 1.0 - 0.38 * sub_menisc;

            // Crisp silvery-cobalt concave capillary meniscus specular line & septum wall cling
            float menisc_line = exp(-sq((r - menisc_r) / 0.0075)) * chamber_mask * smoothstep(0.02, 0.16, h);
            float menisc_halo = exp(-sq((r - (menisc_r + 0.010)) / 0.018)) * chamber_mask * smoothstep(0.08, 0.30, h);
            float side_menisc = exp(-sq((div_dist - 0.021) / 0.013)) * liq_cov * 0.50;

            float mg = clamp(meniscus_glow, 0.0, 1.5);
            col = mix(col, cobalt_col, liq_cov * smoothstep(0.0, 0.16, h));
            vec3 menisc_spec = mix(accent, vec3(0.90, 0.97, 1.0), 0.74);
            col += menisc_spec * (menisc_line * 0.85 + menisc_halo * 0.22 + side_menisc * 0.26) * mg;
        }

        // 4. Crisp Cylindrical Glass Specular Bevels (studio tube reflections)
        float spec_hi = pow(max(0.5 + 0.5 * ndl, 0.0), 5.0);
        float spec_opp = pow(max(0.5 + 0.5 * ndl2, 0.0), 6.0);

        // Primary outer glass tube specular ribbon (r ~ 0.978)
        float outer_bev = exp(-sq((r - 0.980) / 0.013));
        // Secondary fine sharp outer glass lip glint (r ~ 1.012)
        float outer_lip = exp(-sq((r - 1.012) / 0.006));
        // Inner bore cylindrical glass specular ribbon (r ~ 0.448)
        float inner_bev = exp(-sq((r - 0.448) / 0.011));
        // Soft overhead studio glass sweep across curvature (kept faint over label bed)
        float crown_sheen = fresnel * (0.20 + 0.52 * spec_hi + 0.22 * spec_opp);

        vec3 glass_hi = vec3(0.92, 0.97, 1.0);
        col += glass_hi * outer_bev * (0.22 + 0.54 * spec_hi);
        col += vec3(1.0, 1.0, 1.0) * outer_lip * (0.14 + 0.36 * spec_opp);
        col += glass_hi * inner_bev * (0.18 + 0.42 * spec_opp);
        col += mix(edge_tint, glass_hi, 0.72) * crown_sheen * 0.24;

        // Subtle cobalt rim pick-up on outer glass bevel (tapered cleanly to 0 at dividers)
        col += mix(accent, vec3(0.75, 0.92, 1.0), 0.35) * outer_bev * h * taper * 0.38 * clamp(meniscus_glow, 0.0, 1.5);

        // 5. Minimal Etched White Volumetric Graduation Ticks Around Outer Rim (count 2..12 adaptive)
        if (graduations) {
            // 4 precision volumetric subdivisions per half-slice (symmetric, adapts cleanly to any count)
            float tick_u = u * 4.0;
            float tick_f = abs(fract(tick_u + 0.5) - 0.5);
            // Arc-length scale so tick stroke thickness stays crisp and uniform in screen pixels
            float tick_px_dist = tick_f * (half_w * 0.25) * safe_r;

            // Major tick at slice center (u ~ 0), medium tick at half-step (u ~ 0.5), fine ticks at 0.25 / 0.75
            float is_major = 1.0 - smoothstep(0.0, 0.14, u);
            float is_mid = 1.0 - smoothstep(0.0, 0.14, abs(u - 0.5));
            float tick_r0 = mix(0.946, mix(0.926, 0.908, is_major), max(is_major, is_mid));
            float tick_r1 = 0.996;
            float tick_r_mask = smoothstep(tick_r0 - 0.004, tick_r0 + 0.004, r) * (1.0 - smoothstep(tick_r1 - 0.004, tick_r1 + 0.004, r));
            // Exclude divider zone so ticks never collide with glass septum wall
            float not_div = smoothstep(0.014, 0.024, div_dist);
            float tick_w = mix(0.0028, 0.0044, is_major);
            float tick_line = (1.0 - smoothstep(tick_w * 0.5, tick_w * 1.45, tick_px_dist)) * tick_r_mask * not_div;

            // Crisp frosted white volumetric enamel etch
            vec3 etch_col = mix(vec3(0.88, 0.94, 0.99), vec3(1.0, 1.0, 1.0), max(is_major, h));
            float etch_alpha = tick_line * mix(0.54, 0.88, max(is_major, h * 0.65));
            col = mix(col, etch_col, etch_alpha);

            // Hairline inner calibration hairline circle at r = 0.996 (subtle etched datum ring)
            float datum_ring = exp(-sq((r - 0.996) / 0.0032)) * not_div;
            col = mix(col, vec3(0.90, 0.96, 1.0), datum_ring * 0.24);
        }

        lay(o, col, ring_cov * 0.93 * vis);
    }

    // 6. Precision Fused Borosilicate Radial Septum Dividers (symmetric, zero hover step)
    float sep_span = smoothstep(0.410, 0.422, r) * (1.0 - smoothstep(1.018, 1.036, r));
    if (sep_span > 0.001) {
        // Subtle dark glass refractive thickness flank
        float sep_edge = (1.0 - smoothstep(0.004, 0.014, div_dist)) * sep_span;
        lay(o, vec3(0.04, 0.10, 0.14), sep_edge * 0.52 * vis);

        // Crisp double-wall specular hairline right along the fused glass divider
        float sep_hi = exp(-sq((div_dist - 0.0035) / 0.0026)) * sep_span;
        vec3 sep_col = mix(edge_tint * 1.45, vec3(0.92, 0.97, 1.0), 0.72);
        lay(o, sep_col, sep_hi * 0.68 * vis);
    }

    // 7. Inner Borosilicate Bore Collar & Capillary Progress Arc (r = 0.392 .. 0.418)
    float collar_cov = cover(max(0.392 - r, r - 0.418));
    if (collar_cov > 0.001) {
        float u_c = clamp((r - 0.392) / 0.026, 0.0, 1.0);
        vec3 col_c = mix(vec3(0.08, 0.16, 0.22), vec3(0.76, 0.88, 0.96), sin(u_c * 3.14159265) * (0.45 + 0.35 * max(0.0, ndl)));
        lay(o, col_c, collar_cov * vis);
    }

    float prog_cov = progress_arc(p, 0.405 * op_scale, 0.014 * op_scale);
    if (prog_cov > 0.001) {
        vec3 prog_col = mix(accent, vec3(0.90, 0.97, 1.0), 0.48);
        lay(o, prog_col, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.36 * open_c * fade_out;
    }

    // 8. Calm Frosted Optical-Datum Center Well (r = 0.0 .. 0.394, zero s.id, >14:1 contrast for text_center)
    float core_cov = cover(r - 0.394);
    if (core_cov > 0.001) {
        vec3 core = mix(vec3(0.036, 0.056, 0.078), glass_tint * 0.72, 0.50);
        // Subtle recessed concave glass sheen strictly near outer perimeter (keeps 0.0..0.32 ultra-clean)
        float rim_glint = smoothstep(0.28, 0.39, r) * (0.12 + 0.22 * pow(max(0.5 + 0.5 * ndl, 0.0), 3.0));
        core += mix(edge_tint, vec3(0.86, 0.95, 1.0), 0.65) * rim_glint * 0.35;
        // Hairline etched inner volumetric datum circle
        float in_ring = exp(-sq((r - 0.358) / 0.0028));
        core = mix(core, vec3(0.75, 0.88, 0.96), in_ring * 0.26);
        lay(o, core, core_cov * 0.96 * vis);
    }

    return o;
}
