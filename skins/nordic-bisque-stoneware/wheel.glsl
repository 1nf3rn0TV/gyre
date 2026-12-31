const float OPEN_TURN = 0.3927;
const float R_OUT = 1.000;
const float R_CLAY_IN = 0.854;
const float R_CORE = 0.422;
const float R_WELL = 0.392;

float sq(float x) {
    return x * x;
}

float safe_atan(vec2 q) {
    return atan(q.y, abs(q.x) + abs(q.y) < 0.00001 ? 0.00001 : q.x);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

vec3 ground(vec2 p) {
    vec3 base = vec3(0.102, 0.094, 0.090);
    float plaster = (noise(p * 14.0) - 0.5) * 0.018 + (noise(p * 36.0) - 0.5) * 0.010;
    float vig = smoothstep(0.25, 2.2, length(p));
    vec3 col = base + vec3(plaster);
    col *= 1.0 - 0.18 * vig;
    return col;
}

vec3 terracotta_finish(vec2 p, float r, float ang_rot, vec2 rad_dir, vec2 light_dir, float r0, float r1) {
    float band_t = clamp((r - r0) / max(r1 - r0, 0.001), 0.0, 1.0);
    // Smooth ceramic lip profile curving softly at inner and outer edges
    float slope_lip = (band_t - 0.5) * 1.45;

    // Subtle wheel-thrown concentric potter's finger-grooves (periodic angular wobble)
    float wobble = 0.36 * sin(2.0 * ang_rot + 0.55) + 0.22 * cos(3.0 * ang_rot - 1.10);
    float ph_broad = r * 86.0 + wobble;
    float ph_fine = r * 192.0 + wobble * 1.5;
    float groove_slope = (0.62 * cos(ph_broad) + 0.38 * cos(ph_fine)) * 0.52 * groove_depth;
    float groove_val = (0.62 * sin(ph_broad) + 0.38 * sin(ph_fine)) * 0.5 + 0.5;
    float groove_env = smoothstep(0.03, 0.16, band_t) * (1.0 - smoothstep(0.84, 0.97, band_t));

    // Tactile matte ceramic lighting from upper-left studio light
    float rad_slope = slope_lip + groove_slope * groove_env;
    vec3 n_clay = normalize(vec3(rad_dir * rad_slope, 1.0));
    vec3 l_3d = normalize(vec3(light_dir * 0.72, 0.69));
    float ndl = max(dot(n_clay, l_3d), 0.0);
    float matte = 0.52 + 0.48 * pow(ndl, 0.85);

    // Fine unglazed bisque clay grain
    float grit = (noise(p * 42.0) - 0.5) * 0.036 + (noise(p * 95.0) - 0.5) * 0.020;
    vec3 col = clay_col * matte * (0.94 + 0.09 * groove_val * groove_env) + vec3(grit);

    // Restrained Scandinavian stoneware iron & quartz mineral grog speckles
    if (clay_speckle) {
        float sp_dark = smoothstep(0.89, 0.96, noise(p * 64.0 + vec2(3.7, 9.1)));
        float sp_pale = smoothstep(0.92, 0.98, noise(p * 78.0 + vec2(15.2, 4.4)));
        col = mix(col, clay_col * 0.34, sp_dark * 0.55);
        col = mix(col, vec3(0.92, 0.86, 0.78), sp_pale * 0.28);
    }
    return clamp(col, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    float appear = smoothstep(0.0, 0.14, open);
    if (r > 1.68 || appear <= 0.0001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);
    float d_div = sin(max(half_w - abs(s.angle), 0.0)) * r;

    float h = clamp(s.heat, 0.0, 1.0);
    float ang_rot = safe_atan(p) + turn;
    vec2 p_rot = rot2(-turn) * p;
    vec2 rad_dir = p / max(r, 0.0001);
    vec2 light_dir = normalize(vec2(-0.56, 0.83));
    vec3 l_3d = normalize(vec3(light_dir * 0.70, 0.71));
    vec3 h_vec = normalize(l_3d + vec3(0.0, 0.0, 1.0));

    // Soft grounded ceramic vessel drop shadow
    vec2 p_sh = p - vec2(0.016, -0.026);
    float sh_alpha = (1.0 - smoothstep(-0.02, 0.18, length(p_sh) - R_OUT)) * 0.38 * appear * fade_out;
    lay(o, vec3(0.03, 0.025, 0.022), sh_alpha);

    float wheel_m = cover(r - R_OUT);
    if (wheel_m > 0.0001) {
        // 1. Satin-black iron-glaze interior track (R_CORE .. R_CLAY_IN)
        float track_t = clamp((r - R_CORE) / max(R_CLAY_IN - R_CORE, 0.001), 0.0, 1.0);
        // Subtle concave stoneware dish normal
        float dish_slope = (track_t - 0.5) * -0.42;
        vec3 n_glaze = normalize(vec3(rad_dir * dish_slope, 1.0));
        float ndl_g = max(dot(n_glaze, l_3d), 0.0);
        float sat_spec = pow(max(dot(n_glaze, h_vec), 0.0), 14.0) * 0.16 * glaze_sheen;
        float glaze_micro = (noise(p_rot * 34.0) - 0.5) * 0.014;

        // Subtle dipped-glaze meniscus pooling right at the terracotta boundary
        float meniscus = smoothstep(0.86, 1.0, track_t) + (1.0 - smoothstep(0.0, 0.12, track_t));
        vec3 iron_surf = glaze_col * (0.86 + 0.24 * ndl_g) + vec3(sat_spec * 0.92, sat_spec * 0.95, sat_spec);
        iron_surf += vec3(glaze_micro);
        iron_surf = mix(iron_surf, glaze_col * 0.65, meniscus * 0.28);

        // Warm kiln-glazed ochre highlight on picked segment (cleanly inside incised dividers)
        float kiln_spec = pow(max(dot(n_glaze, h_vec), 0.0), 22.0) * 0.24 * glaze_sheen;
        float edge_pool = (1.0 - smoothstep(0.0, 0.042, d_div)) + smoothstep(0.88, 1.0, track_t) + (1.0 - smoothstep(0.0, 0.10, track_t));
        vec3 ochre_surf = mix(accent, accent * vec3(0.82, 0.68, 0.46), clamp(edge_pool * 0.34, 0.0, 0.42));
        ochre_surf *= 0.92 + 0.14 * ndl_g;
        ochre_surf += vec3(1.0, 0.93, 0.76) * kiln_spec + vec3(glaze_micro * 1.1);

        float in_glaze = cover(r - R_CLAY_IN) * cover(R_CORE - r);
        float in_seg = in_glaze * cover(0.0056 - d_div);
        vec3 surf = mix(iron_surf, ochre_surf, h * in_seg);

        // Crisp kiln-incised radial stoneware divider grooves (symmetric, slice-independent)
        float div_groove = (1.0 - smoothstep(0.0018, 0.0052 + px, d_div)) * in_glaze;
        float div_lip = (1.0 - smoothstep(0.0050, 0.0095 + px, d_div)) * (1.0 - div_groove) * in_glaze;
        vec3 bisque_seam = mix(clay_col * 0.46, glaze_col * 0.55, 0.50);
        surf = mix(surf, bisque_seam, div_groove * 0.88);
        surf += vec3(0.055, 0.052, 0.048) * div_lip * (0.4 + 0.6 * max(dot(rad_dir, light_dir), 0.0));

        // 2. Matte raw terracotta outer stoneware ring (R_CLAY_IN .. R_OUT)
        float clay_m = cover(R_CLAY_IN - r);
        if (clay_m > 0.0001) {
            vec3 terra = terracotta_finish(p_rot, r, ang_rot, rad_dir, light_dir, R_CLAY_IN, R_OUT);

            // Subtle warm kiln-ochre bounce kissing inner raw clay chamfer on hover (edge-tapered)
            float inner_chamf = 1.0 - smoothstep(0.0, 0.022, r - R_CLAY_IN);
            terra = mix(terra, mix(terra, accent, 0.52), inner_chamf * h * edge_taper * 0.65);

            // Crisp dipped glaze-to-bisque raw edge seam + subtle dark outer foot shadow for light desktops
            float dip_seam = 1.0 - smoothstep(0.0, 0.0055 + px, r - R_CLAY_IN);
            terra = mix(terra, clay_col * 0.48, dip_seam * 0.65);
            float outer_edge = 1.0 - smoothstep(0.0, 0.0045 + px, R_OUT - r);
            terra = mix(terra, clay_col * 0.42, outer_edge * 0.78);

            surf = mix(surf, terra, clay_m);
        }

        // Subtle shadow cast by raised terracotta rim onto the dipped iron glaze
        float rim_sh = (1.0 - smoothstep(0.0, 0.022, R_CLAY_IN - r)) * in_glaze;
        surf *= 1.0 - 0.24 * rim_sh * (0.45 + 0.55 * max(-dot(rad_dir, light_dir), 0.0));

        lay(o, surf, wheel_m * appear);
    }

    // Center stoneware collar (R_WELL .. R_CORE) & satin iron-glaze well (0.0 .. R_WELL)
    float core_m = cover(r - R_CORE);
    if (core_m > 0.0001) {
        vec3 well_col = glaze_col * 0.92;
        vec3 n_well = normalize(vec3(rad_dir * (-0.28 * (r / R_WELL)), 1.0));
        float w_ndl = max(dot(n_well, l_3d), 0.0);
        float w_spec = pow(max(dot(n_well, h_vec), 0.0), 18.0) * 0.14 * glaze_sheen;
        well_col = well_col * (0.86 + 0.22 * w_ndl) + vec3(w_spec);

        // Exposed raw unglazed terracotta ceramic collar ring separating center well from track
        float collar_m = cover(R_WELL - r);
        if (collar_m > 0.0001) {
            vec3 collar_clay = terracotta_finish(p_rot, r, ang_rot, rad_dir, light_dir, R_WELL, R_CORE);
            float c_edge = 1.0 - smoothstep(0.0, 0.0038 + px, min(abs(r - R_CORE), abs(r - R_WELL)));
            collar_clay = mix(collar_clay, clay_col * 0.45, c_edge * 0.55);
            well_col = mix(well_col, collar_clay, collar_m);
        }

        // Soft inner collar shadow inside center glaze well
        float well_sh = (1.0 - smoothstep(0.0, 0.020, R_WELL - r)) * cover(r - R_WELL);
        well_col *= 1.0 - 0.22 * well_sh;

        lay(o, well_col, core_m * appear);
    }

    // Integrated kiln-glazed ochre progress arc inset neatly into the raw clay center collar
    float prog = progress_arc(p, 0.5 * (R_WELL + R_CORE), 0.015);
    if (prog > 0.0001) {
        vec3 prog_ochre = mix(accent, vec3(1.0, 0.92, 0.72), 0.22 + 0.18 * max(dot(rad_dir, light_dir), 0.0));
        lay(o, prog_ochre, prog * appear);
    }

    return o;
}
