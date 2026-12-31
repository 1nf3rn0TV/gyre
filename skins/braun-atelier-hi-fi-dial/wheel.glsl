const float OPEN_TURN = 0.2618;

float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, abs(v.x) < 1e-6 ? 1e-6 : v.x);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.925, 0.914, 0.886);
    float light = clamp(1.0 - 0.10 * length(p - vec2(-0.35, 0.45)), 0.84, 1.04);
    float vig = 1.0 - 0.05 * smoothstep(0.4, 1.8, r);
    float grain = (noise(p * 42.0) - 0.5) * 0.008;
    return base * light * vig + vec3(grain);
}

float braun_grille(float s_angle, float s_width, float r, float half_n, float r_ring, float dot_rad, bool staggered) {
    float n_dots = 2.0 * half_n + 1.0;
    float slot_span = s_width * 0.78;
    float step_a = slot_span / max(n_dots - 1.0, 1.0);
    float da = 0.0;
    if (staggered) {
        float k = clamp(floor((s_angle - 0.5 * step_a) / step_a + 0.5), -half_n, half_n - 1.0);
        da = s_angle - (k + 0.5) * step_a;
    } else {
        float k = clamp(floor(s_angle / step_a + 0.5), -half_n, half_n);
        da = s_angle - k * step_a;
    }
    vec2 xy = vec2(r * sin(da), r * cos(da));
    return length(xy - vec2(0.0, r_ring)) - dot_rad;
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
    vec2 light_dir = normalize(vec2(-0.55, 0.83));
    float ldot = dot(dir, light_dir);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, r);
    vec4 o = vec4(0.0);

    // 1. Soft architectural studio drop shadow (visible on light & dark desktops)
    vec2 sh_p = q - vec2(0.022, -0.036);
    float sh_d = length(sh_p) - 1.032;
    float sh_alpha = (1.0 - smoothstep(-0.02, 0.24, sh_d)) * 0.28 * fade_out * appear;
    lay(o, vec3(0.04, 0.045, 0.052), sh_alpha);
    float rim_ao = (1.0 - smoothstep(0.0, 0.045, rq - 1.032)) * 0.26 * fade_out * appear;
    lay(o, vec3(0.05, 0.055, 0.062), rim_ao);

    // 2. Crisp dark anodized outer chamfered bezel (r = 0.948 .. 1.035)
    float outer_mask = cover(rq - 1.035) * appear;
    if (outer_mask > 0.001) {
        float bevel_out = smoothstep(0.995, 1.035, rq);
        float bevel_in = 1.0 - smoothstep(0.948, 0.972, rq);
        vec3 bez = bezel_col * (0.90 + 0.16 * ldot);
        // Subtle 45-degree specular machined aluminum chamfer along top-left
        float spec_out = sq(max(ldot, 0.0)) * smoothstep(0.998, 1.022, rq) * (1.0 - smoothstep(1.022, 1.036, rq));
        float spec_in = sq(max(-ldot, 0.0)) * bevel_in;
        bez += vec3(0.28, 0.275, 0.265) * spec_out;
        bez += vec3(0.16, 0.155, 0.150) * spec_in;
        // Crisp dark outer rim stroke for stark definition on pure white desktops
        float edge_dark = smoothstep(1.026, 1.035, rq);
        bez = mix(bez, bezel_col * 0.55, edge_dark * 0.65);
        lay(o, bez, outer_mask);
    }

    // 3. Main anodized warm off-white aluminum faceplate (r = 0.402 .. 0.952)
    float plate_sdf = max(0.402 - rq, rq - 0.952);
    float plate_mask = cover(plate_sdf) * appear;
    if (plate_mask > 0.001) {
        // Gentle studio directional sheen across flat machined aluminum
        float flat_light = 0.965 + 0.045 * dot(q, light_dir);
        vec3 alu = plate_col * flat_light;

        // Subtle horizontal/concentric brushed grain (periodic, zero branch cut)
        if (brushed) {
            float g_lin = (noise(vec2(q.x * 16.0, q.y * 150.0)) - 0.5) * 0.018;
            float g_rad = (noise(vec2(rq * 110.0, 2.0 + 1.5 * dir.x + 1.5 * dir.y)) - 0.5) * 0.010;
            alu += vec3(g_lin + g_rad);
        }

        // Subtle recessed step elevation on picked slice (cleanly tapered at dividers!)
        vec3 picked_bed = mix(plate_col * 1.055, vec3(0.985, 0.978, 0.960), 0.48);
        alu = mix(alu, picked_bed, h_taper * 0.85);

        // Soft inner bezel contact shadow right next to outer dark bezel
        float inner_sh = smoothstep(0.915, 0.952, rq) * (0.14 - 0.07 * ldot);
        alu *= 1.0 - max(inner_sh, 0.0);

        // Subtle chamfer shadow near center knob wall
        float hub_ao = (1.0 - smoothstep(0.402, 0.440, rq)) * (0.12 + 0.06 * ldot);
        alu *= 1.0 - max(hub_ao, 0.0);

        // Precision machined radial divider grooves (completely slice-independent!)
        float div_arc_d = abs(half_w - abs(s.angle)) * rq;
        float div_r_mask = smoothstep(0.422, 0.436, rq) * (1.0 - smoothstep(0.928, 0.942, rq));
        float div_groove = cover(div_arc_d - 0.0026) * div_r_mask;
        float div_hl = cover(abs(div_arc_d - 0.0042) - 0.0014) * div_r_mask * (0.45 + 0.35 * max(ldot, 0.0));
        alu = mix(alu, plate_col * 0.72, div_groove * 0.78);
        alu = mix(alu, vec3(0.99, 0.985, 0.975), div_hl * 0.45);

        // Iconic Dieter Rams micro-perforated speaker-grille dot arc (r = 0.845 .. 0.915)
        if (grille_depth > 0.01 && rq > 0.82 && rq < 0.935) {
            float half_n = floor(clamp(22.0 / max(count, 2.0), 1.0, 9.0));
            float dot_r = mix(0.0095, 0.0115, clamp(grille_depth, 0.0, 1.5) / 1.5);
            float d_g1 = braun_grille(s.angle, s.width, rq, half_n, 0.858, dot_r, false);
            float d_g2 = braun_grille(s.angle, s.width, rq, half_n, 0.896, dot_r, true);
            float d_g = min(d_g1, d_g2);

            float hole_m = cover(d_g);
            // Offset rim highlight for tactile punched-aluminum micro-bevel
            vec2 q_off = q - light_dir * 0.0032;
            float r_off = length(q_off);
            float da_off = -dot(vec2(dir.y, -dir.x), light_dir) * 0.0032 / max(rq, 0.1);
            float d_g1_o = braun_grille(s.angle + da_off, s.width, r_off, half_n, 0.858, dot_r, false);
            float d_g2_o = braun_grille(s.angle + da_off, s.width, r_off, half_n, 0.896, dot_r, true);
            float rim_m = max(0.0, cover(min(d_g1_o, d_g2_o)) - hole_m);

            vec3 hole_col = mix(bezel_col * 1.15, bezel_col * 0.65, clamp(grille_depth, 0.0, 1.5) * 0.67);
            // Subtle warm tone hint inside picked slice's acoustic grille
            hole_col = mix(hole_col, mix(bezel_col, accent, 0.28), h_taper * 0.45);
            alu = mix(alu, vec3(0.99, 0.985, 0.975), rim_m * 0.48 * clamp(grille_depth, 0.0, 1.2));
            alu = mix(alu, hole_col, hole_m * clamp(grille_depth, 0.0, 1.2));
        }

        // Crisp hairline signal-orange arc inside outer shoulder on picked slice (tapered!)
        float pick_bar_r = abs(rq - 0.934) - 0.0075;
        float pick_bar_a = smoothstep(0.0, 0.12, 0.84 - u);
        float pick_bar = cover(pick_bar_r) * pick_bar_a * h_taper;
        alu = mix(alu, accent, pick_bar * 0.92);

        // Iconic single physical indicator pip at inner shoulder of each slice (r = 0.486)
        vec2 sxy = vec2(rq * sin(s.angle), rq * cos(s.angle));
        vec2 pip_c = vec2(0.0, 0.486);
        float pip_rad = mix(0.0155, 0.0205, h);
        float d_pip = length(sxy - pip_c) - pip_rad;
        float pip_bevel = cover(d_pip - 0.0055) * (1.0 - cover(d_pip));
        float pip_fill = cover(d_pip);
        if (pip_bevel > 0.001 || pip_fill > 0.001) {
            vec2 dp = (sxy - pip_c) / max(pip_rad, 0.001);
            float dome = sqrt(max(1.0 - dot(dp, dp), 0.0));
            float pip_spec = sq(max(dot(normalize(vec3(dp, dome + 0.4)), normalize(vec3(-0.4, 0.55, 0.73))), 0.0));
            // Unpicked: flush matte graphite tactile dimple; Picked: iconic signal orange pip
            vec3 dimple_col = mix(plate_col * 0.68, bezel_col * 1.35, 0.55);
            vec3 lit_pip = accent * (0.86 + 0.28 * dome) + vec3(0.28, 0.22, 0.18) * sq(pip_spec);
            vec3 pip_col = mix(dimple_col, lit_pip, h);
            alu = mix(alu, plate_col * 0.78, pip_bevel * 0.65);
            alu = mix(alu, pip_col, pip_fill);
        }

        lay(o, alu, plate_mask);
    }

    // 4. Recessed matte dark anodized center control hub (r = 0.0 .. 0.405)
    float hub_mask = cover(rq - 0.405) * appear;
    if (hub_mask > 0.001) {
        vec3 hub = bezel_col * (0.86 + 0.12 * dot(q, light_dir));
        // Subtle radial lathe-turned metallic micro-rings
        if (brushed) {
            float lathe = sin(rq * 240.0) * 0.008;
            hub += vec3(lathe);
        }
        // Crisp machined metallic chamfer collar at r = 0.392 .. 0.405
        float collar = smoothstep(0.386, 0.398, rq) * (1.0 - smoothstep(0.402, 0.406, rq));
        float collar_hl = 0.5 + 0.5 * ldot;
        vec3 collar_col = mix(bezel_col * 0.75, vec3(0.58, 0.57, 0.55), collar_hl * 0.65);
        hub = mix(hub, collar_col, collar * 0.72);

        // Minimalist Atelier mint standby status pip at 12 o'clock on hub shoulder (r = 0.362)
        float led_d = length(q - vec2(0.0, 0.362)) - 0.011;
        float led_m = cover(led_d);
        float led_pulse = 0.88 + 0.12 * sin(time * max(speed, 0.0) * 2.2);
        vec3 led_col = mint_col * (1.12 * led_pulse);
        hub = mix(hub, led_col, led_m * 0.92);
        // Subtle mint status aura confined strictly to the pip perimeter
        float led_glow = exp(-max(led_d, 0.0) * 34.0) * 0.18 * led_pulse;
        hub += mint_col * led_glow * smoothstep(0.30, 0.34, rq);

        lay(o, hub, hub_mask);
    }

    // 5. Integrated precision progress arc tucked in the hub-to-plate bevel channel
    float prog = progress_arc(q, 0.414, 0.015) * appear;
    if (prog > 0.001) {
        vec3 p_col = mix(mint_col, accent, clamp(progress, 0.0, 1.0));
        lay(o, p_col, prog * 0.95);
    }

    // Gentle crisp specular glint on outer chamfer edge following mouse
    if (mouse_on > 0.01) {
        vec2 mdir = mouse / max(length(mouse), 0.0001);
        float m_align = max(dot(dir, mdir), 0.0);
        float glint = sq(sq(m_align)) * cover(abs(rq - 0.954) - 0.004) * 0.22 * mouse_on * appear;
        o.rgb += vec3(1.0, 0.98, 0.94) * glint;
    }

    return o;
}
