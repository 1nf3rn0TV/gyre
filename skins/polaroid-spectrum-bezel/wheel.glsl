const float OPEN_TURN = 0.2618;

float sq(float x) {
    return x * x;
}

float sd_rbox(vec2 q, vec2 b, float rad) {
    vec2 d = abs(q) - b + vec2(rad);
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - rad;
}

float smin(float a, float b, float k) {
    float h = clamp(0.5 + 0.5 * (b - a) / max(k, 1e-5), 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.910, 0.886, 0.835);
    float light = clamp(1.0 - 0.09 * length(p - vec2(-0.35, 0.45)), 0.85, 1.04);
    float vig = 1.0 - 0.06 * smoothstep(0.45, 1.85, r);
    float paper_g = (noise(p * 48.0) - 0.5) * 0.010;
    return base * light * vig + vec3(paper_g);
}

vec3 saturate_col(vec3 c, float sat) {
    float luma = dot(c, vec3(0.2126, 0.7152, 0.0722));
    return clamp(mix(vec3(luma), c, sat), vec3(0.0), vec3(1.0));
}

vec3 spectrum_band(float t) {
    // Authentic mid-century Polaroid 5-stripe spectrum: blue, green, yellow, orange, red
    vec3 c0 = vec3(0.118, 0.510, 0.784);
    vec3 c1 = vec3(0.180, 0.639, 0.329);
    vec3 c2 = vec3(0.941, 0.769, 0.098);
    vec3 c3 = accent;
    vec3 c4 = vec3(0.851, 0.169, 0.196);
    float x = clamp(t, 0.0, 1.0) * 5.0;
    vec3 col = c0;
    col = mix(col, c1, smoothstep(0.94, 1.06, x));
    col = mix(col, c2, smoothstep(1.94, 2.06, x));
    col = mix(col, c3, smoothstep(2.94, 3.06, x));
    col = mix(col, c4, smoothstep(3.94, 4.06, x));
    return saturate_col(col, spectrum_sat);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68 || open <= 0.0001) {
        return vec4(0.0);
    }

    float appear = smoothstep(0.0, 0.14, open);
    float sc = mix(0.84, 1.0, clamp(open, 0.0, 1.05));
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = abs(s.angle) / half_w;
    float edge_taper = smoothstep(0.0, 0.15, 1.0 - u);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_taper = h * edge_taper;

    vec2 dir = q / max(rq, 0.0001);
    vec2 light_dir = normalize(vec2(-0.54, 0.84));
    float ldot = dot(dir, light_dir);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, r);
    vec4 o = vec4(0.0);

    // Camera bezel + geometric upper-right corner viewfinder tab silhouette
    vec2 vf_c = vec2(0.755, 0.775);
    float d_vf_tab = sd_rbox(q - vf_c, vec2(0.245, 0.175), 0.062);
    float d_body = smin(rq - 1.032, d_vf_tab, 0.075);

    // 1. Soft tactile camera drop shadow (clean contrast on both black & white desktops)
    vec2 sh_q = q - vec2(0.024, -0.038);
    float d_sh_tab = sd_rbox(sh_q - vf_c, vec2(0.245, 0.175), 0.062);
    float d_sh = smin(length(sh_q) - 1.032, d_sh_tab, 0.075);
    float sh_a = (1.0 - smoothstep(-0.02, 0.25, d_sh)) * 0.27 * fade_out * appear;
    lay(o, vec3(0.05, 0.045, 0.04), sh_a);
    float ao_a = (1.0 - smoothstep(0.0, 0.045, d_body)) * 0.24 * fade_out * appear;
    lay(o, vec3(0.06, 0.055, 0.05), ao_a);

    // 2. Molded warm-ivory ABS camera bezel + dark rubberized outer trim lip
    float body_m = cover(d_body) * appear;
    if (body_m > 0.001) {
        // Dark outer perimeter rubber grip trim (r ~ 1.008 .. 1.032 & tab rim)
        float trim_zone = smoothstep(-0.028, -0.016, d_body);
        vec3 trim_c = trim_col * (0.86 + 0.20 * ldot);
        // Matte molded warm ivory body with soft ABS micro-grain
        float abs_grain = (noise(q * 95.0) - 0.5) * 0.012;
        float molded_light = 0.96 + 0.05 * dot(q, light_dir);
        vec3 ivory = ivory_col * molded_light + vec3(abs_grain);

        // Soft molded inner shoulder bevel just inside the trim edge
        float shoulder_hl = smoothstep(-0.058, -0.036, d_body) * (1.0 - trim_zone);
        ivory += vec3(0.04, 0.038, 0.032) * shoulder_hl * max(ldot, 0.0);
        ivory -= vec3(0.06, 0.058, 0.052) * shoulder_hl * max(-ldot, 0.0);

        // Clean recessed viewfinder window on the upper-right geometric corner tab
        vec2 vf_win_q = q - vec2(0.822, 0.815);
        float d_vf_bezel = sd_rbox(vf_win_q, vec2(0.118, 0.088), 0.026);
        float d_vf_glass = sd_rbox(vf_win_q, vec2(0.096, 0.068), 0.018);
        float vf_bez_m = cover(d_vf_bezel);
        float vf_gl_m = cover(d_vf_glass);
        if (vf_bez_m > 0.001) {
            vec3 vfb = trim_col * (0.95 + 0.16 * dot(normalize(vf_win_q + vec2(1e-5, 0.0)), light_dir));
            ivory = mix(ivory, vfb, vf_bez_m);
        }
        if (vf_gl_m > 0.001) {
            vec3 vfg = lens_col * (0.95 + 0.25 * smoothstep(-0.08, 0.08, vf_win_q.y - vf_win_q.x));
            // Crisp diagonal viewfinder specular catchlight
            float vf_spec = exp(-sq((vf_win_q.y - vf_win_q.x * 0.7 - 0.025) * 28.0));
            vfg += vec3(0.26, 0.34, 0.42) * vf_spec * 0.55;
            // Subtle optical viewfinder bright framing rect inside glass
            float vf_frame = cover(abs(sd_rbox(vf_win_q, vec2(0.062, 0.042), 0.008)) - 0.003);
            vfg = mix(vfg, vec3(0.75, 0.78, 0.82), vf_frame * 0.32);
            ivory = mix(ivory, vfg, vf_gl_m);
        }

        // Miniature signature 5-color Polaroid badge inlaid neatly along tab shoulder (visible at rest!)
        vec2 badge_q = q - vec2(0.840, 0.678);
        float d_badge = sd_rbox(badge_q, vec2(0.088, 0.020), 0.005);
        float badge_m = cover(d_badge);
        if (badge_m > 0.001) {
            float bt = clamp((badge_q.x + 0.088) / 0.176, 0.0, 1.0);
            ivory = mix(ivory, spectrum_band(bt), badge_m * 0.94);
        }

        // Blend ivory body with crisp outer rubberized trim
        vec3 col = mix(ivory, trim_c, trim_zone);

        // 3. Main circular dial faceplate interior (r = 0.420 .. 0.975)
        float dial_m = cover(max(0.420 - rq, rq - 0.975));
        if (dial_m > 0.001) {
            vec3 face = ivory;
            // Subtle clean elevation on picked slice bed (tapered cleanly at dividers!)
            vec3 picked_ivory = mix(ivory_col * 1.05, vec3(0.992, 0.984, 0.964), 0.55);
            face = mix(face, picked_ivory, h_taper * 0.92);

            // Clean quiet molded radial divider grooves (slice-independent)
            float div_d = abs(half_w - abs(s.angle)) * rq;
            float div_r = smoothstep(0.440, 0.456, rq) * (1.0 - smoothstep(0.945, 0.960, rq));
            float div_line = cover(div_d - 0.0024) * div_r;
            face = mix(face, ivory_col * 0.80, div_line * 0.78);

            // Recessed outer spectrum channel track (r = 0.865 .. 0.955)
            float chan_r = max(0.865 - rq, rq - 0.955);
            float chan_u = smoothstep(0.0, 0.09, 0.89 - u);
            float chan_m = cover(chan_r) * chan_u;
            if (chan_m > 0.001) {
                // Restrained matte stone recessed slot when unpicked
                vec3 slot_idle = ivory_col * 0.925;
                float slot_sh = smoothstep(0.865, 0.880, rq) * (1.0 - smoothstep(0.940, 0.955, rq));
                slot_idle *= 0.96 + 0.04 * slot_sh;

                // Iconic 5-color Polaroid spectrum bar illuminating cleanly along picked sector!
                float band_t = clamp((rq - 0.865) / 0.090, 0.0, 1.0);
                vec3 spec_col = spectrum_band(band_t);
                // Crisp subtle satin sheen across the 5 enamel spectrum stripes
                spec_col *= 0.96 + 0.08 * ldot;
                // Smooth sweep activation from slice centerline outward on hover
                float sweep_vis = smoothstep(0.0, 0.22, h * 1.15 - u * 0.55) * edge_taper;
                // Keep a whisper-subtle muted spectrum hint (8%) at rest so the track feels intentional
                float bar_mix = clamp(0.08 + 0.92 * sweep_vis, 0.0, 1.0);
                vec3 track_col = mix(slot_idle, spec_col, bar_mix);
                face = mix(face, track_col, chan_m);
            }

            // Crisp recessed circular channel border hairlines
            float ch_rim = cover(min(abs(rq - 0.865), abs(rq - 0.955)) - 0.0020) * chan_u;
            face = mix(face, ivory_col * 0.76, ch_rim * 0.65);

            // Soft contact shadow around the dark lens barrel collar
            float collar_ao = (1.0 - smoothstep(0.420, 0.458, rq)) * (0.14 + 0.06 * ldot);
            face *= 1.0 - max(collar_ao, 0.0);

            col = mix(col, face, dial_m);
        }

        lay(o, col, body_m);
    }

    // 4. Black anodized camera lens barrel collar (r = 0.382 .. 0.424)
    float barrel_m = cover(rq - 0.424) * appear;
    if (barrel_m > 0.001) {
        vec3 b_col = trim_col * (0.85 + 0.22 * ldot);
        // Subtle metallic rim catchlight on the lens barrel lip
        float lip_hl = cover(abs(rq - 0.415) - 0.004) * (0.35 + 0.55 * max(ldot, 0.0));
        b_col = mix(b_col, vec3(0.55, 0.54, 0.52), lip_hl * 0.55);
        lay(o, b_col, barrel_m);
    }

    // 5. Multi-coated smoked-glass center camera lens (r = 0.0 .. 0.386)
    float lens_m = cover(rq - 0.386) * appear;
    if (lens_m > 0.001) {
        // Subtle optical backdrop blend capped strictly to 0.10 so center text keeps >12:1 contrast on #ffffff!
        vec3 bg_ref = backdrop(p * 0.90, 0.35);
        vec3 deep_glass = mix(lens_col * 0.82, bg_ref * 0.32, 0.10);

        // Concave optical multi-element depth rings outside center text core
        float elem1 = cover(abs(rq - 0.348) - 0.003);
        float elem2 = cover(abs(rq - 0.305) - 0.002);
        deep_glass = mix(deep_glass, vec3(0.28, 0.32, 0.40), elem1 * 0.45 + elem2 * 0.25);

        // Authentic emerald/magenta optical anti-reflective lens coating glints on lens periphery
        if (lens_coat) {
            float periph = smoothstep(0.18, 0.37, rq);
            float glint_tl = exp(-sq(length(q - vec2(-0.19, 0.22)) * 5.8)) * periph;
            float glint_br = exp(-sq(length(q - vec2(0.17, -0.20)) * 6.5)) * periph;
            deep_glass += vec3(0.14, 0.42, 0.36) * glint_tl * 0.45;
            deep_glass += vec3(0.36, 0.16, 0.38) * glint_br * 0.35;
        }

        // Crisp dark inner lens bezel vignette
        float lens_vig = smoothstep(0.32, 0.386, rq) * 0.35;
        deep_glass *= 1.0 - lens_vig;

        lay(o, deep_glass, lens_m);
    }

    // 6. Integrated precision exposure progress arc along lens barrel outer groove
    float prog = progress_arc(q, 0.432, 0.015) * appear;
    if (prog > 0.001) {
        vec3 p_col = spectrum_band(clamp(progress, 0.0, 1.0));
        lay(o, p_col, prog * 0.96);
    }

    return o;
}
