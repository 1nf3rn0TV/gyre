float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 0.0001) ? 0.0001 : x);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

float herringbone_pattern(vec2 q, float scale, float px) {
    float freq = 13.0 * scale;
    float col_x = q.x * freq;
    float zig = abs(fract(col_x) - 0.5) * 2.0;

    // 45-degree balanced 2/2 twill chevron
    float twill = 0.5 + 0.5 * sin(TAU * (q.y * freq * 2.0 + zig));
    // Crisp yarn cross-weave modulation
    float yarn = 0.5 + 0.5 * sin(TAU * (q.y * freq * 4.0 - zig * 2.0));
    float wool_nap = (noise(q * 64.0 * scale) - 0.5) * 0.14;

    // Filter gracefully at small wheel sizes to eliminate moire
    float aa = 1.0 - smoothstep(0.0035, 0.016, px * scale);
    float pat = mix(0.42, twill * 0.78 + yarn * 0.22 + wool_nap, aa);
    return clamp(pat, 0.0, 1.0);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.071, 0.078, 0.094);
    float spot = exp(-sq(length(p - vec2(-0.18, 0.28))) * 0.60);
    float hb = herringbone_pattern(p, 0.85, 0.004);
    vec3 col = base * (0.78 + 0.32 * spot) + vec3(0.018, 0.018, 0.016) * (hb - 0.45);
    float vig = 1.0 - smoothstep(0.40, 1.85, r) * 0.24;
    return clamp(col * vig, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float appear = smoothstep(0.0, 0.14, open);
    if (appear <= 0.0001) {
        return o;
    }
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float px = 1.0 / max(radius, 1.0);

    float turn = (1.0 - open) * 0.3927;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float d_div = max(half_w - abs(s.angle), 0.0) * r;
    float edge_taper = smoothstep(0.006, 0.022, d_div);
    float heat_s = clamp(s.heat, 0.0, 1.0);

    vec2 q = rot2(-turn) * p;
    vec2 rdir = p / max(r, 0.0001);
    vec2 light_dir = normalize(vec2(-0.48, 0.80));
    float key_l = dot(rdir, light_dir);

    float r_out = 1.004;
    float r_pipe_in = 0.946;
    float r_hub = 0.422;

    // Tailored floating drop shadow
    vec2 sp = p - vec2(0.018, -0.032);
    float sh_alpha = (1.0 - smoothstep(0.93, 1.24, length(sp))) * 0.44 * fade_out * appear;
    lay(o, vec3(0.02, 0.022, 0.028), sh_alpha);

    // Whisper-clean satin rim separation for pure-black desktops
    float outer_edge = smoothstep(r_out - 0.016, r_out, r) * (1.0 - smoothstep(r_out - 0.003, r_out + 0.009, r));
    lay(o, vec3(0.26, 0.27, 0.30), outer_edge * 0.38 * fade_out * appear);

    // Main tailored wool body
    float body_mask = cover(r - r_out);
    if (body_mask > 0.0001) {
        float hb = herringbone_pattern(q, weave_scale, px);

        // Keep label track calm and deep for >7:1 readability, crisp architectural cream twill at margins
        float margin_lift = 1.0 - 0.56 * exp(-sq((r - 0.695) / 0.145));
        float weave_mix = hb * (0.28 + 0.64 * margin_lift);

        float studio_l = clamp(0.5 + 0.5 * dot(p, light_dir), 0.0, 1.0);
        vec3 tweed = mix(wool_dark, wool_cream, weave_mix);
        tweed *= (0.82 + 0.24 * studio_l);

        // Subtle tailoring pressing luster on wool
        float wool_grain = (noise(q * 36.0) - 0.5) * 0.024;
        tweed += vec3(wool_grain);

        // Picked slice: bold oxblood-burgundy silk lining flash, strictly inside tailored seams
        float slice_zone = smoothstep(r_hub + 0.012, r_hub + 0.028, r) * (1.0 - smoothstep(r_pipe_in - 0.018, r_pipe_in - 0.003, r));
        float pick_amt = heat_s * edge_taper * slice_zone;

        // Diagonal charmeuse silk twill & sweeping liquid-silk sheen
        float silk_twill = 0.5 + 0.5 * sin(TAU * (q.x * 38.0 + q.y * 38.0));
        float silk_aa = 1.0 - smoothstep(0.003, 0.014, px);
        vec3 silk = accent * (0.74 + 0.34 * studio_l);
        silk *= mix(1.0, 0.94 + 0.10 * silk_twill, silk_aa);

        if (silk_sheen) {
            // Anisotropic diagonal silk fold highlight across the picked wedge
            float fold_coord = s.angle * 1.45 + (r - 0.695) * 1.85;
            float fold_band = exp(-sq(fold_coord - 0.14 * sin(time * speed * 0.8)) * 7.5);
            float crest = pow(max(1.0 - u * u, 0.0), 1.6);
            vec3 sheen_col = mix(accent, vec3(0.98, 0.72, 0.76), 0.45);
            silk += sheen_col * (fold_band * 0.24 + crest * 0.08);
        }

        // Crisp hairline satin-lining inner trim on the picked wedge
        float lining_rim = (1.0 - smoothstep(0.002, 0.008, abs(r - (r_pipe_in - 0.024)))) * edge_taper;
        silk = mix(silk, mix(accent, vec3(0.96, 0.84, 0.78), 0.35), lining_rim * 0.42);

        vec3 col = mix(tweed, silk, pick_amt);

        // Architectural pressed trouser-dart radial seams (symmetric, count-adaptive 2..12)
        float div_zone = smoothstep(r_hub + 0.008, r_hub + 0.022, r) * (1.0 - smoothstep(r_pipe_in - 0.006, r_pipe_in + 0.006, r));
        float seam_ditch = (1.0 - smoothstep(0.0018, 0.0062, d_div)) * div_zone;
        float seam_press = smoothstep(0.0045, 0.010, d_div) * (1.0 - smoothstep(0.010, 0.020, d_div)) * div_zone;
        col = mix(col, wool_dark * 0.30, seam_ditch * 0.90);
        col += vec3(0.14, 0.14, 0.15) * seam_press * (0.26 + 0.24 * max(key_l, 0.0));

        // Refined bespoke AMF pick-stitching along outer lapel margin (r = 0.922, 72 exact integer dots)
        if (r > 0.910 && r < 0.934) {
            float a_cw = safe_atan(p.x, p.y) - turn;
            float n_amf = 72.0;
            float u_amf = fract(a_cw * n_amf / TAU) - 0.5;
            float sx = u_amf * (TAU * 0.922 / n_amf);
            float sy = r - 0.922;
            float d_amf = length(vec2(max(abs(sx) - 0.013, 0.0), sy)) - 0.0028;
            float amf_m = cover(d_amf);
            vec3 amf_col = mix(wool_cream * 0.72, vec3(0.88, 0.76, 0.68), heat_s * edge_taper * 0.55);
            col = mix(col, amf_col, amf_m * 0.55);
        }

        // Sleek dark silk-satin piped outer trim (r = 0.946..1.004)
        float pipe_t = smoothstep(r_pipe_in - 0.004, r_pipe_in + 0.005, r);
        if (pipe_t > 0.0001) {
            float pt = clamp((r - r_pipe_in) / max(r_out - r_pipe_in, 0.001), 0.0, 1.0);
            float tube_z = sqrt(max(1.0 - sq(pt * 2.0 - 1.0), 0.0));
            float tube_tilt = (pt * 2.0 - 1.0);

            // Anisotropic cylindrical satin reflection around the piping cord
            vec3 n_pipe = normalize(vec3(rdir * tube_tilt, max(tube_z, 0.05)));
            vec3 l_vec = normalize(vec3(-0.46, 0.76, 0.46));
            vec3 h_vec = normalize(l_vec + vec3(0.0, 0.0, 1.0));
            float ndl = max(dot(n_pipe, l_vec), 0.0);
            float spec = pow(max(dot(n_pipe, h_vec), 0.0), 18.0);
            float rim_glint = pow(max(1.0 - tube_z, 0.0), 2.2) * (0.4 + 0.6 * max(key_l, 0.0));

            vec3 satin_base = vec3(0.068, 0.072, 0.086);
            vec3 satin = satin_base * (0.65 + 0.55 * ndl) + vec3(0.32, 0.34, 0.39) * spec * (silk_sheen ? 0.95 : 0.45);
            satin += vec3(0.14, 0.15, 0.18) * rim_glint * 0.45;
            col = mix(col, satin, pipe_t);
        }

        // Crisp dark tailored tuck right where wool meets outer piping
        float pipe_tuck = 1.0 - smoothstep(0.002, 0.009, abs(r - r_pipe_in));
        col = mix(col, vec3(0.03, 0.032, 0.04), pipe_tuck * 0.85);

        lay(o, clamp(col, 0.0, 1.0), body_mask * appear);
    }

    // Inner dark satin piping collar framing central medallion
    float d_collar = abs(r - r_hub) - 0.011;
    float collar_m = cover(d_collar);
    if (collar_m > 0.0001) {
        float ct = clamp((r - (r_hub - 0.011)) / 0.022, 0.0, 1.0);
        float cz = sqrt(max(1.0 - sq(ct * 2.0 - 1.0), 0.0));
        vec3 n_col = normalize(vec3(rdir * (ct * 2.0 - 1.0), max(cz, 0.05)));
        vec3 h_vec = normalize(normalize(vec3(-0.46, 0.76, 0.46)) + vec3(0.0, 0.0, 1.0));
        float c_spec = pow(max(dot(n_col, h_vec), 0.0), 16.0);
        vec3 c_col = vec3(0.075, 0.078, 0.092) * (0.72 + 0.38 * cz) + vec3(0.34, 0.36, 0.40) * c_spec * 0.82;
        lay(o, c_col, collar_m * appear);
    }

    // Serene midnight-charcoal tailored centerpiece (r = 0.0..0.411, unobstructed for text_center)
    float hub_mask = cover(r - (r_hub - 0.010));
    if (hub_mask > 0.0001) {
        float hub_l = clamp(0.5 + 0.5 * dot(p * 1.9, light_dir), 0.0, 1.0);
        float hub_hb = herringbone_pattern(q, weave_scale * 1.15, px);
        vec3 hub_col = wool_dark * (0.64 + 0.20 * hub_l) + vec3(0.028, 0.028, 0.026) * (hub_hb - 0.45);

        // Whisper-thin tailor's silver-champagne hairline ring at r = 0.388
        float hairline = 1.0 - smoothstep(0.0018, 0.0052, abs(r - 0.388));
        hub_col = mix(hub_col, vec3(0.46, 0.44, 0.41), hairline * 0.42);

        // Subtle oxblood glow reflection during active progress
        hub_col += accent * (0.06 * progress * (0.75 + 0.25 * sin(time * speed * 2.0)));

        lay(o, clamp(hub_col, 0.0, 1.0), hub_mask * appear);
    }

    // Crisp oxblood-and-champagne silk thread progress arc along the satin collar
    float arc = progress_arc(p, r_hub, 0.0135);
    if (arc > 0.0001) {
        vec3 arc_col = mix(accent, vec3(0.96, 0.80, 0.78), 0.42);
        lay(o, arc_col, arc * appear);
        o.rgb += arc_col * (arc * 0.22 * appear * fade_out);
    }

    return o;
}
