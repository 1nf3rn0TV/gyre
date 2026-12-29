const float OPEN_TURN = 0.2618;
const float R_OUT = 1.000;
const float R_RIM_IN = 0.964;
const float R_LATTICE_IN = 0.822;
const float R_INNER_HOOP = 0.804;
const float R_CORE = 0.420;

float sq(float x) {
    return x * x;
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

float sd_seg(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.00001), 0.0, 1.0);
    return length(pa - ba * h);
}

vec3 ground(vec2 p) {
    vec3 base = vec3(0.106, 0.094, 0.075);
    float tatami = sin(p.y * 190.0) * 0.5 + 0.5;
    vec2 shoji_g = abs(fract(vec2(p.x * 1.4, p.y * 2.2) + 0.5) - 0.5);
    float muntin = 1.0 - smoothstep(0.0, 0.008, min(shoji_g.x, shoji_g.y));
    float vig = smoothstep(0.2, 2.2, length(p));
    vec3 col = base + vec3(0.010, 0.009, 0.006) * tatami;
    col = mix(col, vec3(0.155, 0.138, 0.108), muntin * 0.28);
    col *= 1.0 - 0.20 * vig;
    return col;
}

// Exact Euclidean Asanoha (Japanese hemp-leaf star) lattice distance in world units
// Returns vec2(d_outer_frame_sticks, d_inner_star_ribs)
vec2 asanoha_sdf(vec2 p, float cell_size) {
    float k = 0.86602540378;
    vec2 q = p / max(cell_size, 0.02);
    float gy = q.y / k;
    float gx = q.x - 0.5 * gy;
    vec2 f = fract(vec2(gx, gy));

    vec2 pt = vec2(f.x + 0.5 * f.y, f.y * k);
    vec2 v0;
    vec2 v1;
    vec2 v2;
    vec2 ctr;

    if (f.x + f.y <= 1.0) {
        v0 = vec2(0.0, 0.0);
        v1 = vec2(1.0, 0.0);
        v2 = vec2(0.5, k);
        ctr = vec2(0.5, k * 0.33333333);
    } else {
        v0 = vec2(1.5, k);
        v1 = vec2(1.0, 0.0);
        v2 = vec2(0.5, k);
        ctr = vec2(1.0, k * 0.66666667);
    }

    float d_frame = min(sd_seg(pt, v0, v1), min(sd_seg(pt, v1, v2), sd_seg(pt, v2, v0)));
    float d_ribs = min(sd_seg(pt, ctr, v0), min(sd_seg(pt, ctr, v1), sd_seg(pt, ctr, v2)));
    return vec2(d_frame, d_ribs) * cell_size;
}

vec3 hinoki_shade(vec2 p_rot, vec2 rad_dir, vec2 light_dir, float bevel_h) {
    float grain = sin(p_rot.x * 75.0 + 1.4 * sin(p_rot.y * 12.0)) * 0.5 + 0.5;
    float fine = (noise(p_rot * vec2(32.0, 8.0)) - 0.5) * 0.035;
    float lit = dot(rad_dir, light_dir);
    vec3 wood = cypress_col * (0.94 + 0.08 * grain) + vec3(fine);
    wood *= 0.90 + 0.14 * bevel_h;
    wood += vec3(0.065, 0.055, 0.036) * max(lit, 0.0);
    wood -= vec3(0.048, 0.040, 0.028) * max(-lit, 0.0);
    return clamp(wood, 0.0, 1.0);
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
    vec2 rad_dir = p / max(r, 0.0001);
    vec2 light_dir = normalize(vec2(-0.55, 0.84));
    vec2 p_rot = rot2(-turn) * p;
    vec2 light_rot = rot2(-turn) * light_dir;

    // Soft shoji-frame drop shadow lifting cleanly off light and dark desktops
    vec2 p_sh = p - vec2(0.014, -0.022);
    float sh_alpha = (1.0 - smoothstep(-0.02, 0.16, length(p_sh) - R_OUT)) * 0.34 * appear * fade_out;
    lay(o, vec3(0.04, 0.034, 0.024), sh_alpha);

    // Subtle translucent backdrop hint sampled once for shoji lattice paper depth
    vec3 bg_soft = backdrop(p, 0.06);

    float wheel_m = cover(r - R_OUT);
    if (wheel_m > 0.0001) {
        // Calm matte shoji washi fiber texture
        float fiber = 0.0;
        if (shoji_fibers) {
            float f1 = noise(p_rot * vec2(26.0, 9.0)) - 0.5;
            float f2 = noise(p_rot * vec2(10.0, 30.0) + vec2(7.1, 3.3)) - 0.5;
            fiber = (f1 * 0.55 + f2 * 0.45) * 0.038;
        }

        // 1. Calm solid shoji washi label track (R_CORE .. R_INNER_HOOP)
        float sun_angle = 0.5 + 0.5 * dot(rad_dir, light_dir);
        vec3 washi_calm = washi_col + vec3(fiber * 1.0, fiber * 0.94, fiber * 0.82);
        washi_calm *= 0.97 + 0.04 * sun_angle;

        // Golden tatami sun wash on picked slice (high-contrast bright gold for deep sumi text_picked)
        float sun_slat = 0.94 + 0.06 * sin(dot(p_rot, vec2(0.75, 0.66)) * 24.0);
        vec3 tatami_gold = mix(washi_col, accent, clamp(0.84 * sun_warmth, 0.0, 0.96));
        tatami_gold = mix(tatami_gold, vec3(0.99, 0.86, 0.52), 0.14 * sun_angle) * sun_slat + vec3(fiber * 0.6);

        float in_track = cover(r - R_INNER_HOOP) * cover((R_CORE + 0.004) - r);
        float in_wedge = in_track * cover(0.0085 - d_div);
        vec3 surf = mix(washi_calm, tatami_gold, h * in_wedge);

        // Crisp hinoki radial muntin dividers across the label track (symmetric, slice-independent)
        float muntin_w = 0.0078;
        float muntin_m = cover(d_div - muntin_w) * in_track;
        float muntin_sh = (1.0 - smoothstep(muntin_w, muntin_w + 0.009, d_div)) * (1.0 - muntin_m) * in_track;
        surf = mix(surf, vec3(0.18, 0.13, 0.08), muntin_sh * 0.24);
        if (muntin_m > 0.0001) {
            float m_bevel = clamp(1.0 - d_div / muntin_w, 0.0, 1.0);
            vec3 m_col = hinoki_shade(p_rot, rad_dir, light_dir, 0.5 + 0.5 * m_bevel);
            surf = mix(surf, m_col, muntin_m);
        }

        // 2. Outer Asanoha hemp-leaf star kumiko gallery (R_LATTICE_IN .. R_RIM_IN)
        float lat_band = cover(r - R_RIM_IN) * cover(R_LATTICE_IN - r);
        if (lat_band > 0.0001) {
            // Backlit shoji window behind lattice, warmed by golden tatami sun on hover (edge-tapered)
            vec3 shoji_lat = mix(washi_calm * 0.96, bg_soft, desktop ? 0.06 : 0.02);
            vec3 lat_sun = mix(accent, vec3(1.0, 0.89, 0.56), 0.36) * (0.94 + 0.12 * sun_angle);
            vec3 lat_bg = mix(shoji_lat, lat_sun, h * edge_taper * clamp(0.92 * sun_warmth, 0.0, 1.0));

            // Precision Asanoha kumiko joinery
            float cell_s = 0.134 / clamp(lattice_scale, 0.7, 1.4);
            vec2 d_asa = asanoha_sdf(p_rot, cell_s);
            float w_outer = 0.0076;
            float w_rib = 0.0056;

            float d_stick = min(d_asa.x - w_outer, d_asa.y - w_rib);
            float stick_m = cover(d_stick);

            // Directional shadow of kumiko sticks onto the shoji washi behind them
            vec2 d_asa_sh = asanoha_sdf(p_rot + light_rot * 0.0065, cell_s);
            float d_stick_sh = min(d_asa_sh.x - w_outer, d_asa_sh.y - w_rib);
            float stick_sh = (1.0 - smoothstep(-0.002, 0.007, d_stick_sh)) * (1.0 - stick_m);
            lat_bg = mix(lat_bg, vec3(0.24, 0.17, 0.09), stick_sh * 0.28);

            // Beveled hinoki wood finish on each precision-fitted kumiko stick
            float ridge_h = clamp(-d_stick / w_outer, 0.0, 1.0);
            vec3 stick_col = hinoki_shade(p_rot, rad_dir, light_dir, 0.35 + 0.65 * ridge_h);
            // Warm sunlit rim bounce on sticks over hovered slice (edge-tapered)
            stick_col = mix(stick_col, stick_col + vec3(0.11, 0.075, 0.02), h * edge_taper * 0.55);

            vec3 lat_out = mix(lat_bg, stick_col, stick_m);
            surf = mix(surf, lat_out, lat_band);
        }

        // 3. Milled hinoki cypress inner gallery hoop (R_INNER_HOOP .. R_LATTICE_IN)
        float hoop_in = cover(r - R_LATTICE_IN) * cover(R_INNER_HOOP - r);
        float hoop_in_sh = (1.0 - smoothstep(0.0, 0.012, R_INNER_HOOP - r)) * cover(r - R_INNER_HOOP);
        surf = mix(surf, vec3(0.16, 0.12, 0.07), hoop_in_sh * 0.20);
        if (hoop_in > 0.0001) {
            float hb = 1.0 - abs((r - 0.5 * (R_INNER_HOOP + R_LATTICE_IN)) / (0.5 * (R_LATTICE_IN - R_INNER_HOOP)));
            vec3 h_col = hinoki_shade(p_rot, rad_dir, light_dir, 0.45 + 0.55 * hb);
            float h_groove = 1.0 - smoothstep(0.0, 0.0028 + px, abs(r - R_INNER_HOOP));
            h_col = mix(h_col, vec3(0.28, 0.20, 0.12), h_groove * 0.55);
            surf = mix(surf, h_col, hoop_in);
        }

        // 4. Precision outer hinoki cypress frame hoop (R_RIM_IN .. R_OUT)
        float hoop_out = cover(R_RIM_IN - r);
        if (hoop_out > 0.0001) {
            float ot = clamp((r - R_RIM_IN) / max(R_OUT - R_RIM_IN, 0.001), 0.0, 1.0);
            float ob = sin(ot * 3.14159265);
            vec3 o_col = hinoki_shade(p_rot, rad_dir, light_dir, 0.35 + 0.65 * ob);
            // Crisp golden highlight along inner bevel of outer frame for picked slice (tapered to 0 at dividers)
            float in_lip = 1.0 - smoothstep(0.0, 0.009, r - R_RIM_IN);
            o_col = mix(o_col, mix(accent, vec3(1.0, 0.90, 0.58), 0.35), in_lip * h * edge_taper * 0.72);
            // Crisp dark sumi wood-edge contour so frame stays razor-clean on white desktops
            float outer_line = 1.0 - smoothstep(0.0, 0.0046 + px, R_OUT - r);
            o_col = mix(o_col, vec3(0.18, 0.14, 0.10), outer_line * 0.85);
            surf = mix(surf, o_col, hoop_out);
        }

        lay(o, surf, wheel_m * appear);
    }

    // Center charred yakisugi cypress core (0.0 .. R_CORE, 100% opaque for text_center)
    float core_m = cover(r - R_CORE);
    if (core_m > 0.0001) {
        vec3 yaki_base = vec3(0.129, 0.110, 0.086);
        float y_grain = sin(p_rot.x * 65.0 + 1.2 * sin(p_rot.y * 9.0)) * 0.5 + 0.5;
        vec3 core_col = yaki_base * (0.94 + 0.10 * y_grain);
        core_col += vec3(0.025, 0.020, 0.014) * dot(rad_dir, light_dir);

        // Precision pale hinoki collar framing center medallion (0.398 .. R_CORE)
        float collar_m = cover(0.398 - r);
        if (collar_m > 0.0001) {
            float cb = sin(clamp((r - 0.398) / (R_CORE - 0.398), 0.0, 1.0) * 3.14159265);
            vec3 c_wood = hinoki_shade(p_rot, rad_dir, light_dir, 0.4 + 0.6 * cb);
            float c_line = 1.0 - smoothstep(0.0, 0.0032 + px, abs(r - (R_CORE - 0.001)));
            c_wood = mix(c_wood, vec3(0.22, 0.17, 0.11), c_line * 0.72);
            core_col = mix(core_col, c_wood, collar_m);
        }

        lay(o, core_col, core_m * appear);
    }

    // Integrated golden tatami progress arc nested cleanly along the inner cypress collar
    float prog = progress_arc(p, 0.409, 0.013);
    if (prog > 0.0001) {
        vec3 prog_gold = mix(accent, vec3(1.0, 0.92, 0.64), 0.32);
        lay(o, prog_gold, prog * appear);
    }

    return o;
}
