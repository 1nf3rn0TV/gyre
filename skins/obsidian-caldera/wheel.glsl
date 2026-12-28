float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) < 0.00001 && abs(y) < 0.00001) ? 0.00001 : x);
}

vec3 magma_ramp(float t, vec3 core_col, vec3 acc_col) {
    float x = clamp(t, 0.0, 1.0);
    vec3 dark_crust = vec3(0.18, 0.025, 0.010);
    vec3 molten_red = mix(vec3(0.85, 0.14, 0.02), core_col, 0.65);
    vec3 bright_amb = mix(core_col, acc_col * 1.15, 0.62);
    vec3 white_hot = vec3(1.0, 0.97, 0.84);
    vec3 c = mix(dark_crust, molten_red, smoothstep(0.05, 0.36, x));
    c = mix(c, bright_amb, smoothstep(0.34, 0.72, x));
    c = mix(c, white_hot, smoothstep(0.70, 0.98, x));
    return c;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 basalt = vec3(0.063, 0.039, 0.035);
    vec3 cinder = vec3(0.030, 0.018, 0.016);
    vec3 col = mix(basalt, cinder, smoothstep(0.18, 1.55, r));

    // Faint subsurface magma veins pulsing under cooled volcanic crust
    float f = fbm(p * 3.1 + vec2(0.0, -time * 0.04));
    float crack = 1.0 - smoothstep(0.0, 0.055, abs(f - 0.50));
    float pulse = 0.65 + 0.35 * sin(time * 0.9 + r * 3.0);
    col += vec3(0.32, 0.08, 0.015) * crack * pulse * (1.0 - smoothstep(0.45, 1.62, r));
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

    // Slice field matching [wheel].open_turn = 0.38 and twist = 0.0
    Slice s = slice_at(p, (1.0 - open) * 0.38);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(s.angle / half_w, -1.0, 1.0);
    float abs_u = abs(u);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float arch_env = max(cos(u * 1.5707963), 0.0);

    vec2 rad_dir = p / max(r, 0.0001);
    vec2 tan_dir = vec2(rad_dir.y, -rad_dir.x);

    float turn = (1.0 - open) * 0.38;
    float ct = cos(turn);
    float st = sin(turn);
    vec2 p_rot = vec2(ct * p.x + st * p.y, -st * p.x + ct * p.y) / pop;
    vec2 dir_rot = p_rot / max(length(p_rot), 0.0001);
    float ang_rot = safe_atan(dir_rot.y, dir_rot.x);

    // Shared FBM calls (strictly <= 5 total including ground)
    float t_flow = time * speed;
    float f_lava = fbm(p_rot * 3.6 + vec2(t_flow * 0.14, -t_flow * 0.22));
    float f_crack = fbm(p_rot * 6.8 + vec2(f_lava * 0.85, -f_lava * 0.70));
    float f_glass = fbm(p_rot * 8.5 + vec2(-2.3, 3.7));

    // Fractured angular tectonic caldera outer silhouette (seamless periodic harmonics + tapered hover)
    float crag = 0.044 * cos(4.0 * ang_rot + 0.3)
               + 0.032 * sin(7.0 * ang_rot - 0.8)
               + 0.022 * abs(sin(5.0 * ang_rot + 1.1))
               + (f_glass - 0.5) * 0.042;
    // Angular stepped basalt shelf corners across each plate
    float shelf = 0.034 * (1.0 - smoothstep(0.62, 0.96, abs_u))
                - 0.020 * smoothstep(0.0, 0.45, abs(abs_u - 0.48));
    float caldera_r = 1.045 + crag + shelf + 0.068 * h_pop * arch_env;
    float d_caldera = r_u - caldera_r;

    // 0. Thermal Heat-Shimmer Distortion Halo around glowing caldera rim
    if (heat_shimmer && r_u > 0.88 && r < 1.56) {
        float haze_band = exp(-max(d_caldera, 0.0) * 8.5) * smoothstep(0.88, 1.02, r_u) * outer_fade;
        float wave_y = sin(p.y * 38.0 - t_flow * 7.2 + f_lava * 6.0);
        float wave_x = cos(p.x * 32.0 - t_flow * 5.8 + f_crack * 5.0);
        float shimmer_amp = (0.010 + 0.020 * h_pop * arch_env) * clamp(fissure_glow, 0.2, 2.0);
        vec2 warp = vec2(wave_x, wave_y) * shimmer_amp * haze_band;
        vec3 refr = backdrop(p + warp, 0.02);
        float h_haze = h * arch_env;
        vec3 heat_tint = mix(refr, refr + magma_ramp(0.58 + 0.25 * h_haze, magma_col, accent) * 0.22, haze_band * (0.35 + 0.45 * h_haze));
        lay(o, heat_tint, haze_band * (0.28 + 0.24 * h_haze) * vis);
    }

    // Deep volcanic drop shadow & hot volcanic underglow
    float shad = (1.0 - smoothstep(-0.04, 0.25, d_caldera)) * outer_fade * vis;
    lay(o, vec3(0.022, 0.008, 0.005), shad * (desktop ? 0.72 : 0.52));

    float outer_flare = exp(-max(d_caldera, 0.0) * 11.5) * (0.24 + 0.62 * h_pop * arch_env) * clamp(fissure_glow, 0.2, 2.0);
    o.rgb += magma_ramp(0.55 + 0.35 * h * arch_env, magma_col, accent) * outer_flare * outer_fade * open_glow * 0.52;

    // 1. Continuous Incandescent Molten Magma Ocean Bed (zero s.id -> 100% seamless across every rift!)
    float caldera_cov = cover(d_caldera) * vis;
    if (caldera_cov > 0.0001) {
        float raw_div_d = (half_w - abs(s.angle)) * r_u;
        float pulse = 0.5 + 0.5 * sin(t_flow * 2.2 + f_lava * 7.5 - r_u * 4.5);
        float lava_heat = clamp(0.56 + 0.36 * f_crack + 0.20 * pulse, 0.0, 1.0);
        // Base white-hot rift centerline is symmetric & continuous across every divider;
        // hover surge ramps smoothly off the centerline (0 at raw_div_d == 0 -> zero seam jump!)
        float center_rift = 0.34 * (1.0 - smoothstep(0.0, 0.09, raw_div_d));
        float hover_gulf = 0.48 * h * smoothstep(0.0, 0.020, raw_div_d) * (1.0 - smoothstep(0.025, 0.14, raw_div_d));
        float temp = clamp((lava_heat * 0.74 + center_rift + hover_gulf) * (0.68 + 0.32 * fissure_glow), 0.0, 1.0);
        vec3 magma_bed = magma_ramp(temp, magma_col, accent);

        // 2. Fractured Black Volcanic Obsidian-Basalt Tectonic Plates floating over magma
        // Jagged natural rock fissure offset along slice dividers (uses only continuous f_crack + r_u!)
        float jag = (f_crack - 0.5) * 0.032 * smoothstep(0.40, 0.52, r_u);
        float div_d = raw_div_d + jag;

        // Fissure widens dramatically when hovered; BOTH sides at div_d <= 0 are pure magma -> zero seam!
        float gap_w = 0.022 + 0.028 * h_pop * smoothstep(0.38, 0.55, r_u);
        float plate_inner = 0.418 + 0.016 * h_pop + (f_glass - 0.5) * 0.018;
        float plate_outer = caldera_r - 0.026;

        float d_plate_side = gap_w - div_d;
        float d_plate_in = plate_inner - r_u;
        float d_plate_out = r_u - plate_outer;
        float d_plate = max(d_plate_side, max(d_plate_in, d_plate_out));
        float plate_cov = cover(d_plate);

        vec3 col = magma_bed;

        if (plate_cov > 0.0001) {
            float label_zone = 1.0 - smoothstep(0.11, 0.22, abs(r_u - 0.69));

            // Conchoidal obsidian fracture ridges & volcanic glass cleavage normal
            float conch = sin(r_u * 26.0 + u * 5.2 + f_glass * 7.5);
            float micro_f = (f_glass - 0.5) * 0.65;
            float bevel_side = 1.0 - smoothstep(0.0, 0.048, -d_plate_side);
            float bevel_out = 1.0 - smoothstep(0.0, 0.045, -d_plate_out);
            float bevel_in = 1.0 - smoothstep(0.0, 0.042, -d_plate_in);
            vec2 bevel_dir = tan_dir * (sign(u + 0.0001) * bevel_side * 0.68)
                           + rad_dir * (bevel_out * 0.60 - bevel_in * 0.55);
            vec3 nrm = normalize(vec3(bevel_dir + tan_dir * (conch * 0.16 + micro_f * 0.22) + rad_dir * (micro_f * 0.20), 0.92));

            vec2 lamp = mix(vec2(-0.52, 0.70), mouse, 0.85 * mouse_on);
            vec3 ldir = normalize(vec3(lamp - p, 0.95));
            vec3 vdir = normalize(vec3((mouse - p) * (0.55 * mouse_on), 1.0));
            vec3 hdir = normalize(ldir + vdir);
            float ndl = clamp(dot(nrm, ldir), 0.0, 1.0);
            float spec = pow(max(dot(nrm, hdir), 0.0), 42.0);
            float glass_sheen = pow(max(1.0 - clamp(dot(nrm, vdir), 0.0, 1.0), 0.0), 3.0);

            // Hairline cooling fractures inside the tectonic plate
            float hairline = 1.0 - smoothstep(0.0, 0.036, abs(f_crack - 0.52));

            // Unpicked plate: glossy jet-black volcanic obsidian & dark columnar basalt
            vec3 obs_base = mix(obsidian_col * 0.52, ash_col * 0.72, ndl * 0.68 + conch * 0.12);
            obs_base += vec3(0.45, 0.42, 0.50) * spec * 0.48 * (1.0 - 0.55 * label_zone);
            obs_base += mix(ash_col, magma_col, 0.35) * glass_sheen * 0.22 * (1.0 - 0.5 * label_zone);
            // Red-hot underlit crust bevels hugging the magma fissures
            float hot_rim = clamp(bevel_side + bevel_out * 0.75 + bevel_in * 0.85, 0.0, 1.0);
            obs_base += magma_ramp(0.55 + 0.30 * pulse, magma_col, accent) * sq(hot_rim) * 0.52 * fissure_glow;
            obs_base = mix(obs_base, magma_col * 0.95, hairline * 0.32 * (1.0 - 0.70 * label_zone));
            // Keep label zone deeply obsidian dark for razor-sharp contrast with #fff3e2 text
            obs_base = mix(obs_base, min(obs_base, vec3(0.11, 0.09, 0.11)), label_zone * 0.66);

            // Picked plate: superheated incandescent molten gold-amber caldera crust
            vec3 molten_face = mix(vec3(1.0, 0.88, 0.58), accent * 1.18, 0.42);
            molten_face = mix(molten_face, vec3(1.0, 0.96, 0.82), smoothstep(0.35, 0.85, f_lava) * 0.45);
            molten_face *= (0.86 + 0.16 * ndl);
            // Dark scorched basalt slag islands clinging only to the outer corners (away from label)
            float slag_edge = smoothstep(0.55, 0.92, abs_u) * (1.0 - label_zone) * smoothstep(0.48, 0.76, f_glass);
            molten_face = mix(molten_face, obsidian_col * 0.85, slag_edge * 0.55);
            molten_face += vec3(0.28, 0.20, 0.10) * spec * 0.55;
            // Blazing white-hot edge lip on hovered plate
            molten_face = mix(molten_face, vec3(1.0, 0.97, 0.84), sq(hot_rim) * 0.68);

            vec3 plate_col = mix(obs_base, molten_face, h);
            col = mix(col, plate_col, plate_cov * 0.98);
        }

        lay(o, col, caldera_cov * 0.99);

        // Additive incandescent fissure bloom along widened cracks (0 jump at exact divider centerline!)
        float in_fissure = (1.0 - plate_cov) * smoothstep(0.39, 0.44, r_u);
        float hover_bloom_env = smoothstep(0.0, 0.020, raw_div_d);
        float fissure_bloom = in_fissure * (0.34 + 0.52 * h * hover_bloom_env) * clamp(fissure_glow, 0.2, 2.0) * caldera_cov * outer_fade * open_glow;
        o.rgb += magma_ramp(0.78 + 0.18 * h * hover_bloom_env, magma_col, accent) * fissure_bloom * 0.45;
    }

    // Floating incandescent volcanic embers drifting upward over hovered caldera
    if (heat_shimmer && r < 1.52) {
        vec2 ep = p * 8.5 + vec2(sin(t_flow * 0.8 + p.y * 4.0) * 0.35, -t_flow * 1.45);
        vec2 ec = floor(ep);
        vec2 ef = fract(ep) - 0.5;
        float eh = hash(ec + vec2(3.7, 9.1));
        float er = length(ef - (vec2(hash(ec), eh) - 0.5) * 0.55);
        float spark = step(0.84, eh) * (1.0 - smoothstep(0.03, 0.15, er));
        float ember_zone = smoothstep(0.42, 0.70, r_u) * outer_fade * (0.25 + 0.75 * h_pop * arch_env);
        o.rgb += mix(magma_col, vec3(1.0, 0.94, 0.72), eh) * spark * ember_zone * open_glow * 0.75;
    }

    // 3. Center Cooled Basalt Caldera Plug (0.0 .. 0.392, zero s.id!)
    float d_plug = r_u - 0.392;
    float plug_cov = cover(d_plug) * vis;
    if (plug_cov > 0.0001) {
        float p_rad = smoothstep(0.0, 0.392, r_u);
        vec3 plug_col = mix(vec3(0.062, 0.048, 0.050), vec3(0.095, 0.068, 0.064), p_rad);
        // Subtle basalt grain without compromising center text contrast
        plug_col *= (0.90 + 0.18 * f_glass);
        // Warm molten rim bleed only along the very outer 0.34..0.392 collar
        float vent_bleed = smoothstep(0.32, 0.392, r_u);
        plug_col += magma_col * sq(vent_bleed) * (0.34 + 0.16 * sin(t_flow * 2.4)) * clamp(fissure_glow, 0.2, 2.0);
        lay(o, plug_col, plug_cov * 0.99);
    }

    // Volcanic caldera vent ring & white-hot molten progress_arc
    float vent_ring = (1.0 - smoothstep(0.004, 0.017, abs(d_plug))) * vis;
    lay(o, magma_ramp(0.68, magma_col, accent), vent_ring * 0.92);

    float prog = progress_arc(p, 0.392 * pop, 0.018) * vis;
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.96, 0.80), 0.58);
        lay(o, prog_col, prog * 0.99);
        o.rgb += magma_ramp(0.85, magma_col, accent) * prog * 0.42 * outer_fade * open_glow;
    }

    return o;
}
