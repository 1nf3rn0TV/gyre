const float OPEN_TURN = 0.5236;

float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, x + (1.0 - step(0.00001, abs(x) + abs(y))) * 0.00001);
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Deep vaulted cathedral nave slate-indigo stone with faint candlelight warmth
    vec3 base = vec3(0.051, 0.063, 0.094);
    float vig = 1.0 - smoothstep(0.20, 1.95, r);
    float stone = noise(p * 14.0) * 0.6 + noise(p * 34.0) * 0.4;
    vec3 col = base * (0.74 + 0.34 * vig) + vec3(0.012, 0.014, 0.020) * (stone - 0.5);
    // Faint vaulted Gothic ribbed arch halo in background
    float arch = 1.0 - smoothstep(0.0, 0.04, abs(r - 1.38));
    col += vec3(0.055, 0.042, 0.024) * arch * 0.40;
    float candle = exp(-sq(length(p - vec2(0.0, 0.38))) * 0.85);
    col += vec3(0.052, 0.036, 0.016) * candle;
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

    float open_glow = clamp(open, 0.0, 1.0);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, raw_r);
    float op_scale = mix(0.30, 1.0, open_glow) + max(open - 1.0, 0.0) * 0.07;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    float turn = (1.0 - open) * OPEN_TURN;
    float a = safe_atan(q.x, q.y) - turn;
    vec2 ang_uv = vec2(cos(a), sin(a));
    float aa = max(1.5 / max(radius, 1.0), 0.003);
    float spd = max(speed, 0.0);
    float t_anim = time * spd;
    float relief = clamp(pipe_relief, 0.3, 1.5);
    float shim_s = clamp(shimmer_amt, 0.0, 1.6);

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float u_slice = abs(s.angle) / max(0.5 * s.width, 0.0001);
    float edge_taper = smoothstep(0.0, 1.0, clamp(1.0 - u_slice, 0.0, 1.0));

    vec2 raw_l = mix(vec2(-0.50, 0.86), mouse * 0.68 + vec2(-0.22, 0.72), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    // Tiered radiating organ pipe rank geometry per slice (adapts seamlessly to any count 2..12)
    float n_pipes = clamp(floor(s.width * 5.6 + 0.5), 3.0, 15.0);
    float pipe_u = (s.angle / max(s.width, 0.0001)) + 0.5;
    float pipe_pos = pipe_u * n_pipes;
    float pipe_idx = floor(pipe_pos);
    float pipe_local = fract(pipe_pos) - 0.5;
    float pipe_center_u = abs((pipe_idx + 0.5) / n_pipes - 0.5) * 2.0;

    // Classic cathedral organ crescendo arch: tallest central principal pipe, stepping down cleanly to sides
    float arch_h = cos(clamp(pipe_center_u, 0.0, 1.0) * 1.48);
    float is_center_pipe = 1.0 - smoothstep(0.0, 0.22, pipe_center_u);
    float pipe_len = 1.11 + arch_h * 0.195 + is_center_pipe * 0.030 + h_pop * edge_taper * 0.034;

    // Physical width of each cylindrical pipe (tapering gently into conical foot below r = 0.99)
    float slot_arc = (s.width / n_pipes) * safe_r;
    float foot_taper = mix(0.46, 0.84, smoothstep(0.90, 1.01, r));
    // Slight gilded trumpet flare at the very top of central chamade pipes
    float crown_flare = 1.0 + smoothstep(pipe_len - 0.055, pipe_len, r) * (0.14 + 0.14 * is_center_pipe);
    float half_pipe_w = min(slot_arc * 0.43 * foot_taper * crown_flare, 0.052);
    float dx_pipe = abs(pipe_local) * slot_arc;
    float d_pipe_side = dx_pipe - half_pipe_w;
    float d_pipe_cap = max(0.895 - r, r - pipe_len);
    float d_pipe = max(d_pipe_side, d_pipe_cap);
    // Keep narrow clean gap right at slice divider seams so neighboring pipe towers never shear
    float div_gap = (0.5 * s.width - abs(s.angle)) * safe_r;
    d_pipe = max(d_pipe, 0.009 - div_gap);

    // 1. Cathedral shadow cast behind pipe sunburst & carved windchest
    float d_chest = r - 0.945;
    float d_sh_all = min(d_chest, d_pipe);
    float sh = (1.0 - smoothstep(-0.02, 0.30, d_sh_all)) * 0.54 * fade_out * vis;
    lay(o, vec3(0.010, 0.011, 0.018), sh);

    // 2. Radiating Tiered Spotted Tin-Alloy Organ Pipes ("Trompette en Chamade" Sunburst)
    float pipe_cov = cover(d_pipe);
    if (pipe_cov > 0.001) {
        // Cylindrical cross-section curvature across each organ pipe barrel
        float nx = clamp((pipe_local * slot_arc) / max(half_pipe_w, 0.001), -1.0, 1.0);
        float nz = sqrt(max(1.0 - sq(nx), 0.0));
        vec2 tang = vec2(dir.y, -dir.x);
        float light_cyl = clamp(dot(tang * nx + dir * nz * 0.65, ldir) * 0.5 + 0.55, 0.0, 1.0);
        float spec_cyl = pow(max(nz * (0.65 + 0.35 * dot(dir, ldir)), 0.0), 6.0);

        // Authentic "spotted metal" tin-lead eutectic crystal mottling (continuous via ang_uv & r)
        float spot_n = noise(ang_uv * 28.0 + vec2(r * 42.0, nx * 2.5));
        float spot_m = smoothstep(0.36, 0.68, spot_n);
        vec3 base_metal = mix(tin_col * 0.84, mix(tin_col, vec3(0.94, 0.96, 0.99), 0.35), spot_m);
        // Central principal chamade trumpet pipes burnished warm gilded brass-bronze
        vec3 chamade_brass = mix(accent, vec3(0.96, 0.82, 0.46), 0.42);
        base_metal = mix(base_metal, chamade_brass, is_center_pipe * 0.72);

        vec3 pcol = base_metal * (0.44 + 0.72 * light_cyl * relief) + vec3(0.96, 0.94, 0.86) * spec_cyl * 0.42;

        // Authentic Gothic triangular-beveled organ pipe labium mouth at r = 0.985 .. 1.045
        float m_y = (r - 1.012) / 0.032;
        float mouth_w = max(half_pipe_w * 0.70 * clamp(1.0 - abs(m_y) * 0.55, 0.2, 1.0), 0.005);
        float d_mouth = max(dx_pipe - mouth_w, abs(r - 1.012) - 0.026);
        float mouth_cov = cover(d_mouth);
        float lip_line = (1.0 - smoothstep(0.0, 0.006, abs(r - 1.028))) * (1.0 - smoothstep(mouth_w - 0.004, mouth_w + 0.004, dx_pipe));
        vec3 mouth_dark = mix(vec3(0.06, 0.05, 0.06), shimmer_col * 0.95, h * (0.58 + 0.42 * sin(t_anim * 9.0 + pipe_idx * 1.4) * 0.5 + 0.21));
        pcol = mix(pcol, mouth_dark, mouth_cov * 0.92);
        pcol += mix(accent, vec3(1.0, 0.95, 0.80), 0.5) * lip_line * mouth_cov * 0.45;

        // Mitered gilded crown rim collar at pipe top
        float tip_band = 1.0 - smoothstep(0.008, 0.022, abs(r - (pipe_len - 0.018)));
        pcol = mix(pcol, mix(accent, vec3(1.0, 0.94, 0.76), 0.40), tip_band * 0.82);

        // Acoustic harmonic shimmer traveling up hovered rank pipes
        if (h > 0.01) {
            float harm = sin(r * 34.0 - t_anim * 8.5 + pipe_idx * 0.8) * 0.5 + 0.5;
            pcol += shimmer_col * pow(max(harm, 0.0), 3.0) * h * shim_s * 0.26;
        }

        lay(o, pcol, pipe_cov * vis);
    }

    // 3. Carved Gilded Oak Windchest Slice Ring (r = 0.415 .. 0.950)
    float chest_cov = cover(d_chest);
    if (chest_cov > 0.001) {
        // Continuous carved fumed cathedral oak wood grain (no s.id seam!)
        float oak_g = fbm(vec2(q.x * 7.5 + sin(q.y * 4.0) * 0.35, q.y * 16.0));
        float fine_oak = noise(vec2(q.x * 38.0, q.y * 12.0));
        vec3 oak_base = oak_col * (0.78 + 0.36 * oak_g + 0.10 * (fine_oak - 0.5));
        oak_base *= 0.82 + 0.24 * (0.5 + 0.5 * dot(dir, ldir));

        // Carved Gothic trefoil arch relief along outer oak cornice (r = 0.82 .. 0.94, clear of label_radius = 0.69)
        float arch_x = abs(s.angle) / max(0.5 * s.width, 0.0001);
        float arch_y = 0.855 + 0.055 * sqrt(max(1.0 - sq(arch_x), 0.0));
        float arch_molding = 1.0 - smoothstep(0.004, 0.015, abs(r - arch_y));
        float cornice_band = smoothstep(0.890, 0.910, r);
        vec3 gold_leaf = mix(accent, vec3(0.98, 0.90, 0.62), 0.36 + 0.32 * max(dot(dir, ldir) * 0.5 + 0.5, 0.0));

        // Keep unpicked oak panel deeply rich around label_radius = 0.69 (>13:1 contrast for ivory text)
        vec3 unpicked_c = oak_base;
        unpicked_c = mix(unpicked_c, gold_leaf * 0.82, arch_molding * 0.65);
        unpicked_c = mix(unpicked_c, gold_leaf * 0.88, cornice_band * 0.78);
        // Subtle recessed gilded filigree beading along outer oak rim
        float bead_m = smoothstep(0.75, 0.94, cos(a * 48.0)) * smoothstep(0.916, 0.924, r) * (1.0 - smoothstep(0.936, 0.944, r));
        unpicked_c += vec3(0.42, 0.32, 0.14) * bead_m * 0.45;

        // Picked slice: illuminated cathedral gold-leaf & warm parchment organ-stop cartouche (>13:1 dark text contrast)
        float lab_band = 1.0 - smoothstep(0.05, 0.20, abs(r - 0.69));
        vec3 picked_c = mix(accent, vec3(0.99, 0.93, 0.74), 0.52 + 0.14 * lab_band);
        picked_c *= 0.92 + 0.12 * oak_g;
        float glow_wave = sin(r * 22.0 - t_anim * 5.8) * 0.5 + 0.5;
        picked_c += vec3(0.14, 0.11, 0.05) * pow(max(glow_wave, 0.0), 3.0) * shim_s * 0.35;
        picked_c = mix(picked_c, mix(oak_col * 1.4, accent * 0.65, 0.5), arch_molding * 0.55);

        vec3 wcol = mix(unpicked_c, picked_c, h);

        // Carved fluted gilded-oak pilasters dividing each slice (adapts to any count 2..12)
        float edge_d = (0.5 * s.width - abs(s.angle)) * safe_r;
        float pil_w = 1.0 - smoothstep(0.008, 0.020, edge_d);
        float pil_flute = 1.0 - smoothstep(0.001, 0.006, edge_d);
        float pil_sh = 1.0 - smoothstep(0.018, 0.036, edge_d);
        float pil_mask = smoothstep(0.425, 0.450, r) * (1.0 - smoothstep(0.925, 0.950, r));
        wcol *= 1.0 - pil_sh * pil_mask * 0.44 * (1.0 - h * 0.40);
        wcol = mix(wcol, gold_leaf * 0.76, pil_w * pil_mask * 0.92);
        wcol = mix(wcol, vec3(1.0, 0.95, 0.78), pil_flute * pil_mask * 0.68);

        // Inner & outer molded oak cornice AO
        float chest_ao = smoothstep(0.420, 0.458, r) * (1.0 - smoothstep(0.925, 0.950, r));
        wcol *= mix(0.72, 1.0, chest_ao);

        lay(o, wcol, chest_cov * vis);
    }

    // 4. Carillon Bronze Bell Finials Mounted on Outer Pilaster Capitals (at slice boundaries)
    if (carillon_on) {
        float div_ang = 0.5 * s.width - abs(s.angle);
        vec2 bell_p = vec2(div_ang * safe_r, r - 0.945);
        float d_bell_fin = length(bell_p * vec2(1.15, 0.95)) - 0.036;
        float bf_cov = cover(d_bell_fin);
        if (bf_cov > 0.001) {
            float dome = sqrt(max(1.0 - sq(length(bell_p * vec2(1.15, 0.95)) / 0.036), 0.0));
            vec3 b_bronze = mix(accent * 0.78, vec3(1.0, 0.94, 0.72), dome * 0.65);
            b_bronze *= 0.76 + 0.34 * (0.5 + 0.5 * dot(dir, ldir));
            lay(o, b_bronze, bf_cov * vis);
        }
    }

    // 5. Gilded Carillon Rose Console Collar & Deep Midnight-Oak Center Core (0.0 .. 0.435)
    float collar_cov = cover(max(0.390 - r, r - 0.438));
    if (collar_cov > 0.001) {
        vec3 c_gold = mix(accent * 0.82, vec3(0.98, 0.90, 0.64), 0.45 + 0.32 * dot(dir, ldir));
        float rope_twist = 0.88 + 0.12 * cos(a * 40.0 + r * 90.0);
        lay(o, c_gold * rope_twist, collar_cov * vis);
    }

    // Radiant liturgical gold-leaf progress arc nestled in console collar
    float prog_cov = progress_arc(p, 0.414 * op_scale, 0.017 * op_scale);
    if (prog_cov > 0.001) {
        vec3 pcol = mix(shimmer_col, vec3(1.0, 0.97, 0.85), 0.50);
        lay(o, pcol, prog_cov * vis);
        o.rgb += shimmer_col * prog_cov * 0.40 * open_glow * fade_out;
    }

    // Solid deep cathedral midnight-bronze console core (0.0 .. 0.394) - >17:1 contrast for text_center
    float core_cov = cover(r - 0.394);
    if (core_cov > 0.001) {
        float tex = noise(q * 34.0);
        vec3 core_c = vec3(0.062, 0.070, 0.105) * (0.90 + 0.16 * tex);
        // Delicate Gothic rose-tracery border tucked near perimeter (keeps 0.0..0.33 ultra-clean for text_center)
        float rose_ring = 1.0 - smoothstep(0.0, aa * 1.6, abs(r - 0.364));
        float cusps = smoothstep(0.65, 0.92, cos(a * 16.0)) * smoothstep(0.340, 0.352, r) * (1.0 - smoothstep(0.362, 0.372, r));
        core_c = mix(core_c, accent * 0.84, clamp(rose_ring * 0.65 + cusps * 0.55, 0.0, 1.0));
        core_c *= 0.84 + 0.16 * (1.0 - smoothstep(0.26, 0.394, r));
        lay(o, core_c, core_cov * vis);
    }

    // 6. Golden Harmonic Overtone Shimmer Rays Breathing Out from Picked Organ Pipes
    if (shim_s > 0.01 && h > 0.01) {
        float ray_ang = 0.5 + 0.5 * cos(pipe_local * TAU);
        float breath = 0.72 + 0.28 * sin(t_anim * 6.5 - r * 14.0 + pipe_idx);
        float halo = smoothstep(0.96, 1.06, r) * (1.0 - smoothstep(pipe_len - 0.04, 1.56, r)) * edge_taper;
        o.rgb += shimmer_col * halo * h * (0.55 + 0.45 * ray_ang) * breath * shim_s * 0.28 * open_glow * fade_out;
    }

    return o;
}
