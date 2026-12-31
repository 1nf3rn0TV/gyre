float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

// NaN-proof shortest-arc 2D unit-direction slerp (explicit +PI tie-breaker when anti-parallel)
vec2 slerp_dir(vec2 a, vec2 b, float t) {
    float aa = safe_atan(a.x, a.y);
    float ba = safe_atan(b.x, b.y);
    float da = safe_atan(sin(ba - aa), cos(ba - aa));
    if (dot(a, b) < -0.9999) {
        da = 3.14159265;
    }
    float ang = aa + da * clamp(t, 0.0, 1.0);
    return vec2(sin(ang), cos(ang));
}

// Smooth 3-stop architectural dichroic thin-film transmission spectrum: cyan -> magenta -> amber
vec3 dichroic_spectrum(float phase, vec3 c_cyan, vec3 c_mag, vec3 c_amb) {
    float t = clamp(phase, 0.0, 1.0);
    vec3 cm = mix(c_cyan, c_mag, smoothstep(0.0, 0.52, t));
    return mix(cm, c_amb, smoothstep(0.46, 1.0, t));
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.039, 0.051, 0.078);
    float vig = 1.0 - smoothstep(0.18, 1.85, r);
    vec3 col = base * (0.72 + 0.34 * vig);
    // Subtle museum gallery skylight wash
    float sheen = 0.5 + 0.5 * dot(p / max(r, 0.001), vec2(-0.55, 0.83));
    col += vec3(0.015, 0.032, 0.045) * sheen * vig;
    float plinth = 1.0 - smoothstep(0.0, 0.006, abs(r - 1.26));
    col += vec3(0.14, 0.18, 0.24) * plinth * 0.20;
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

    float op_scale = mix(0.35, 1.0, open_c) + max(open - 1.0, 0.0) * 0.06;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.5236, twist = 0.0
    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(p, turn);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);

    float t = time * speed;
    float fade_out = 1.0 - smoothstep(1.34, 1.64, raw_r);

    // Subtle architectural chamfered polygon radius (100% continuous at every vertex for count 2..12)
    float facet_k = prism_bevel ? 0.42 * smoothstep(2.4, 5.5, count) : 0.0;
    float poly_r = r * mix(1.0, cos(s.angle), facet_k);
    float div_dist = (half_w - abs(s.angle)) * safe_r;

    // Continuous viewing-angle driver from mouse (or serene museum gallery orbit when mouse is off)
    vec2 light_pos = mix(vec2(cos(t * 0.36), sin(t * 0.36)) * 0.78, mouse / max(op_scale, 0.001), mouse_on);
    vec2 to_mouse = light_pos - q;
    float m_dist = length(to_mouse);
    vec2 base_l = vec2(-0.52182, 0.85305);
    vec2 m_dir = m_dist > 0.001 ? (to_mouse / max(m_dist, 0.001)) : base_l;
    vec2 light_dir = slerp_dir(base_l, m_dir, mouse_on * 0.60);

    float ds = clamp(dich_shift, 0.0, 2.0);
    // Pure continuous angle-to-mouse thin-film phase (zero -PI/+PI discontinuity!)
    float base_phase = clamp(0.50 + 0.34 * dot(dir, m_dir) * ds + 0.18 * (m_dist - 0.75) * ds, 0.0, 1.0);

    // 1. Calm architectural shadow + subtle dichroic caustic cast onto gallery surface
    float sh_alpha = (1.0 - smoothstep(-0.04, 0.30, raw_r - 1.04)) * 0.42 * fade_out * vis;
    lay(o, vec3(0.014, 0.018, 0.028), sh_alpha);

    // Subtle projected dichroic transmission glow right outside picked prism facet (tapered to 0 at vertices)
    float ext_band = smoothstep(0.98, 1.04, poly_r) * (1.0 - smoothstep(1.04, 1.24, poly_r));
    vec3 ext_dich = dichroic_spectrum(clamp(base_phase + 0.14, 0.0, 1.0), accent, magenta_col, amber_col);
    o.rgb += ext_dich * ext_band * (0.12 + 0.36 * h) * edge_taper * open_c * fade_out;

    // 2. Chamfered Dichroic Optical Glass Prism Ring (r_in = 0.415 .. poly_r = 1.028)
    float r_in = 0.415;
    float r_out = 1.028;
    float d_prism = max(r_in - r, poly_r - r_out);
    float prism_cov = cover(d_prism);

    if (prism_cov > 0.001) {
        // Chamfered 45-degree optical bevel masks along outer facet, inner collar, and radial prism miters
        float bw_out = prism_bevel ? 0.068 : 0.026;
        float bw_in = prism_bevel ? 0.046 : 0.022;
        float bw_div = prism_bevel ? 0.032 : 0.014;

        float out_bev = smoothstep(r_out - bw_out, r_out, poly_r);
        float in_bev = 1.0 - smoothstep(r_in, r_in + bw_in, r);
        float div_bev = 1.0 - smoothstep(0.005, bw_div, div_dist);
        float any_bev = max(max(out_bev, in_bev), div_bev);

        // Compute 3D chamfer facet normal for real thin-film incidence shift + crisp optical specular
        vec2 tang = vec2(-dir.y, dir.x);
        float side_sign = s.angle >= 0.0 ? 1.0 : -1.0;
        vec2 tilt_xy = dir * (out_bev * 0.72 - in_bev * 0.62) + tang * (side_sign * div_bev * 0.58);
        vec3 n_prism = normalize(vec3(tilt_xy, 1.0));

        // Refract backdrop() gently along chamfer slopes (2 backdrop calls total)
        vec3 bg_main = backdrop(p + tilt_xy * 0.085, 0.06);
        vec3 bg_soft = backdrop(p - tilt_xy * 0.045, 0.14);

        // Dichroic incidence phase shifts strongly on each angled chamfer face!
        vec3 view_v = normalize(vec3(to_mouse * 0.75, 1.15));
        float inc_dot = clamp(dot(n_prism, view_v), 0.0, 1.0);
        float face_phase = clamp(base_phase + (1.0 - inc_dot) * 0.52 * ds, 0.0, 1.0);
        float bevel_phase = clamp(1.0 - face_phase * 0.85 + 0.12 * dot(tilt_xy, m_dir) * ds, 0.0, 1.0);

        vec3 dich_face = dichroic_spectrum(face_phase, accent, magenta_col, amber_col);
        vec3 dich_bevel = dichroic_spectrum(bevel_phase, accent, magenta_col, amber_col);

        // Crystal-calm dark frosted backing behind text (r ~ 0.48 .. 0.94)
        // Clamps bright desktop transmission cleanly so #e8effa text maintains >9:1 contrast on #fff AND >15:1 on #000
        vec3 frost_col = mix(frost_base, frost_base * 0.75 + bg_soft * 0.16, 0.52);
        // Whisper-clean frosted dichroic sheen across the calm glass plate
        float plate_calm = 1.0 - any_bev;
        frost_col += dich_face * (0.075 + 0.045 * (1.0 - inc_dot)) * plate_calm;

        // Luminous chamfered optical bevel transmission (vivid cyan -> magenta -> amber prism edges!)
        float bev_spec = pow(max(dot(n_prism, normalize(vec3(light_dir, 1.25))), 0.0), 10.0);
        vec3 bev_col = mix(frost_base * 1.15, dich_bevel * (0.58 + 0.24 * bg_main.g), 0.74);
        bev_col += mix(dich_bevel, vec3(1.0, 1.0, 1.0), 0.62) * bev_spec * 0.55;

        // Crisp specular ridge lines right along the inner shoulder where flat table meets 45-deg chamfer
        float ridge_out = exp(-sq((poly_r - (r_out - bw_out)) / 0.006));
        float ridge_in = exp(-sq((r - (r_in + bw_in)) / 0.005));
        float ridge_div = exp(-sq((div_dist - bw_div) / 0.0055)) * smoothstep(r_in + bw_in * 0.7, r_in + bw_in * 1.4, r) * (1.0 - smoothstep(r_out - bw_out * 1.3, r_out - bw_out * 0.6, poly_r));
        float miter_ridge = max(max(ridge_out, ridge_in), ridge_div);

        vec3 col = mix(frost_col, bev_col, any_bev * 0.90);
        col += mix(dich_bevel, vec3(1.0, 1.0, 1.0), 0.52) * miter_ridge * (0.28 + 0.24 * bev_spec);

        // Crisp dark architectural silhouette edge on outer perimeter (clean contrast on #ffffff desktops)
        float outer_edge = smoothstep(r_out - 0.012, r_out, poly_r);
        col = mix(col, mix(vec3(0.05, 0.07, 0.11), dich_bevel * 0.42, 0.45), outer_edge * 0.70);

        // Refined Picked Prism State: luminous crystal-jewel dichroic transmission with luminance-controlled label bed (>8:1 for #ffffff!)
        if (h > 0.002) {
            float pick_inside = smoothstep(0.004, 0.012, div_dist);
            // Normalize dichroic luminance so cyan, magenta, AND amber keep crisp >8:1 contrast behind #ffffff text_picked
            float d_lum = max(dot(dich_face, vec3(0.2126, 0.7152, 0.0722)), 0.12);
            vec3 norm_dich = dich_face * min(0.32 / d_lum, 0.72);
            vec3 picked_plate = mix(frost_base * 0.70, norm_dich, 0.62);
            // Crisp specular top sheen along upper bevel of picked facet
            vec3 picked_bev = mix(dich_bevel * 0.92, vec3(1.0, 1.0, 1.0), 0.26);
            vec3 picked_col = mix(picked_plate, picked_bev, any_bev * 0.94);
            picked_col += mix(dich_bevel, vec3(1.0, 1.0, 1.0), 0.65) * miter_ridge * 0.58;
            col = mix(col, picked_col, h * pick_inside);
        }

        lay(o, col, prism_cov * 0.95 * vis);
    }

    // 3. Precision Mitered Prism Seam Hairlines (symmetric across every divider)
    float seam_span = smoothstep(0.412, 0.424, r) * (1.0 - smoothstep(r_out - 0.012, r_out + 0.004, poly_r));
    if (seam_span > 0.001) {
        float seam_dark = (1.0 - smoothstep(0.003, 0.009, div_dist)) * seam_span;
        lay(o, vec3(0.03, 0.04, 0.07), seam_dark * 0.62 * vis);

        float seam_glint = exp(-sq(div_dist / 0.0032)) * seam_span;
        vec3 seam_dich = dichroic_spectrum(clamp(base_phase + 0.22, 0.0, 1.0), accent, magenta_col, amber_col);
        lay(o, mix(seam_dich, vec3(1.0, 1.0, 1.0), 0.55), seam_glint * 0.54 * vis);
    }

    // 4. Inner Dichroic Collar & Spectral Progress Arc (r = 0.394 .. 0.420)
    float col_cov = cover(max(0.394 - r, r - 0.420));
    if (col_cov > 0.001) {
        vec3 c_dich = dichroic_spectrum(clamp(base_phase, 0.0, 1.0), accent, magenta_col, amber_col);
        float u_c = clamp((r - 0.394) / 0.026, 0.0, 1.0);
        vec3 collar_col = mix(frost_base, c_dich, 0.32 + 0.48 * sin(u_c * 3.14159265));
        lay(o, collar_col, col_cov * vis);
    }

    float prog_cov = progress_arc(p, 0.407 * op_scale, 0.014 * op_scale);
    if (prog_cov > 0.001) {
        vec3 prog_dich = dichroic_spectrum(clamp(base_phase + 0.10, 0.0, 1.0), accent, magenta_col, amber_col);
        vec3 prog_col = mix(prog_dich, vec3(1.0, 1.0, 1.0), 0.42);
        lay(o, prog_col, prog_cov * vis);
        o.rgb += prog_dich * prog_cov * 0.38 * open_c * fade_out;
    }

    // 5. Crystal-Calm Dark Frosted Center Plinth (r = 0.0 .. 0.396, zero s.id, >15:1 contrast for text_center)
    float core_cov = cover(r - 0.396);
    if (core_cov > 0.001) {
        vec3 core = frost_base * (0.86 + 0.18 * smoothstep(0.14, 0.39, r));
        // Subtle dichroic rim transmission strictly along the perimeter bevel (keeps 0.0..0.32 calm & pure)
        float rim_t = smoothstep(0.31, 0.396, r);
        vec3 rim_dich = dichroic_spectrum(clamp(base_phase + 0.18, 0.0, 1.0), accent, magenta_col, amber_col);
        core += rim_dich * rim_t * 0.16;
        lay(o, core, core_cov * 0.97 * vis);
    }

    return o;
}
