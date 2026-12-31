const float OPEN_TURN = 0.3142;

float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, abs(v.x) < 1e-6 ? 1e-6 : v.x);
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
    vec3 base = vec3(0.067, 0.071, 0.082);
    float light = clamp(1.0 - 0.14 * length(p - vec2(-0.3, 0.4)), 0.72, 1.06);
    float vig = 1.0 - 0.22 * smoothstep(0.4, 1.9, r);
    float leather = (noise(p * 34.0) - 0.5) * 0.012;
    return max(base * light * vig + vec3(leather), vec3(0.02));
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68 || open <= 0.0001) {
        return vec4(0.0);
    }

    float appear = smoothstep(0.0, 0.14, open);
    float sc = mix(0.83, 1.0, clamp(open, 0.0, 1.05));
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = abs(s.angle) / half_w;
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_taper = h * edge_taper;

    vec2 dir = q / max(rq, 0.0001);
    vec2 light_dir = normalize(vec2(-0.55, 0.83));
    float ldot = dot(dir, light_dir);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, r);
    vec4 o = vec4(0.0);

    // Ergonomic Leica M-lens focusing tab silhouette at 6 o'clock
    vec2 tab_q = q - vec2(0.0, -1.045);
    float d_tab_outer = sd_rbox(tab_q, vec2(0.145, 0.068), 0.032);
    // Subtle ergonomic concave finger scoop on the bottom face of the focus tab
    float d_scoop = -(length(q - vec2(0.0, -1.165)) - 0.075);
    float d_tab = max(d_tab_outer, d_scoop);
    float d_sil = smin(rq - 1.036, d_tab, 0.030);

    // 1. Deep soft lens-barrel shadow + warm subtle brass edge lift on dark desktops
    vec2 sh_q = q - vec2(0.022, -0.036);
    float d_sh_tab = sd_rbox(sh_q - vec2(0.0, -1.045), vec2(0.145, 0.068), 0.032);
    float d_sh = smin(length(sh_q) - 1.036, d_sh_tab, 0.030);
    float sh_a = (1.0 - smoothstep(-0.02, 0.25, d_sh)) * 0.34 * fade_out * appear;
    lay(o, vec3(0.01, 0.01, 0.015), sh_a);

    // 2. Outer matte-black focusing barrel + 6 o'clock focus tab + diamond-knurled ring
    float sil_m = cover(d_sil) * appear;
    if (sil_m > 0.001) {
        vec3 col = barrel_col * (0.90 + 0.18 * ldot);
        float wear = clamp(brass_wear, 0.0, 1.5);

        // Periodic organic brass patina modulation (zero -PI/+PI seam!)
        vec2 p_ang = vec2(dir.x, dir.y);
        float patina = 0.55 + 0.45 * noise(p_ang * 3.8 + vec2(2.4, 5.1));
        float brass_lit = 0.72 + 0.46 * max(ldot, 0.0) + 0.20 * sq(max(ldot, 0.0));
        vec3 brass_c = brass_col * brass_lit;

        // Subtle brassing reveal along the crisp outer silhouette chamfer & focus-tab ridge
        float outer_chamf = smoothstep(-0.016, -0.004, d_sil) * (1.0 - smoothstep(-0.003, 0.002, d_sil));
        float tab_edge = smoothstep(-0.020, -0.005, d_tab) * smoothstep(0.99, 1.04, rq);
        col = mix(col, brass_c, clamp((outer_chamf * 0.52 + tab_edge * 0.35) * patina * wear, 0.0, 0.88));

        // Precision diamond-knurled outer grip band (r = 0.946 .. 1.026)
        float knurl_band = cover(max(0.946 - rq, rq - 1.026));
        if (knurl_band > 0.001) {
            float ang = safe_atan(vec2(q.y, q.x));
            // 48 exact integer diamond columns around TAU (zero branch-cut seam)
            float col_k = (ang / TAU) * 48.0;
            float row_k = (rq - 0.946) / 0.080 * 2.4;
            float u1 = fract(col_k + row_k) - 0.5;
            float u2 = fract(col_k - row_k) - 0.5;
            float p1 = 1.0 - 2.0 * abs(u1);
            float p2 = 1.0 - 2.0 * abs(u2);
            float pyr = clamp(min(p1, p2), 0.0, 1.0);
            // Sharp directional space-filling diamond pyramid facet normals
            float face_sel = step(p1, p2);
            float facet_slope = mix(sign(u2), sign(u1), face_sel);
            float f_lit = clamp(0.68 + 0.34 * facet_slope + 0.28 * ldot, 0.28, 1.25);
            vec3 knurl_c = barrel_col * (0.64 + 0.72 * pyr * f_lit);
            // Authentic micro-brass peek on worn diamond pyramid peaks!
            float peak_brass = smoothstep(0.66, 0.96, pyr) * patina * wear * (0.35 + 0.55 * max(ldot, 0.0));
            knurl_c = mix(knurl_c, brass_c, clamp(peak_brass * 0.58, 0.0, 0.74));
            col = mix(col, knurl_c, knurl_band);
        }

        // Iconic crisp glossy Leica red index dot at 12 o'clock on the outer barrel shoulder
        vec2 dot_q = q - vec2(0.0, 0.986);
        float d_rdot = length(dot_q) - 0.026;
        float rdot_rim = cover(d_rdot - 0.005) * (1.0 - cover(d_rdot));
        float rdot_m = cover(d_rdot);
        if (rdot_rim > 0.001 || rdot_m > 0.001) {
            col = mix(col, mix(barrel_col * 0.5, brass_c, 0.35 * wear), rdot_rim * 0.85);
            vec2 dp = dot_q / 0.026;
            float dz = sqrt(max(1.0 - dot(dp, dp), 0.0));
            float spec = sq(sq(max(dot(normalize(vec3(dp, dz + 0.3)), normalize(vec3(-0.42, 0.58, 0.70))), 0.0)));
            vec3 red_dom = accent * (0.86 + 0.26 * dz) + vec3(0.42, 0.30, 0.28) * spec;
            col = mix(col, red_dom, rdot_m);
        }

        // Crisp machined brass-reveal inner shoulder step at r = 0.942 .. 0.950
        float step_ring = cover(abs(rq - 0.946) - 0.0042);
        col = mix(col, mix(barrel_col * 1.9, brass_c, 0.72 * clamp(wear, 0.0, 1.2)), step_ring * (0.45 + 0.45 * max(ldot, 0.0)));

        lay(o, col, sil_m);
    }

    // 3. Matte-black anodized lens scale faceplate (r = 0.415 .. 0.944)
    float plate_sdf = max(0.415 - rq, rq - 0.944);
    float plate_m = cover(plate_sdf) * appear;
    if (plate_m > 0.001) {
        float wear = clamp(brass_wear, 0.0, 1.5);
        vec3 base = barrel_col * (0.94 + 0.10 * dot(q, light_dir));
        // Subtle optical lathe-turned matte micro-grooves
        float lathe = sin(rq * 250.0) * 0.007;
        base += vec3(lathe);

        // Subtle satin charcoal elevation on picked slice bed (tapered cleanly at dividers!)
        vec3 picked_bed = barrel_col * 1.48 + vec3(0.015, 0.013, 0.008);
        base = mix(base, picked_bed, h_taper * 0.88);

        // Crisp engraved hairline radial slice dividers (slice-independent)
        float div_d = abs(half_w - abs(s.angle)) * rq;
        float div_r = smoothstep(0.432, 0.448, rq) * (1.0 - smoothstep(0.916, 0.930, rq));
        float div_m = cover(div_d - 0.0018) * div_r;
        base = mix(base, mix(barrel_col * 2.1, brass_col * 0.65, 0.25 * clamp(wear, 0.0, 1.0)), div_m * 0.65);

        // Clean white engraved depth-of-field & aperture tick scale (r = 0.850 .. 0.922, count 2..12 adaptive!)
        if (rq > 0.835 && rq < 0.932) {
            // Major center index tick per slice
            vec2 sxy = vec2(rq * sin(s.angle), rq * cos(s.angle));
            float d_maj = sd_rbox(sxy - vec2(0.0, 0.886), vec2(0.0055, 0.032), 0.0008);

            // Fine symmetric sub-ticks per slice (clean margins away from dividers)
            float half_t = floor(clamp(20.0 / max(count, 2.0), 1.0, 7.0));
            float n_t = 2.0 * half_t + 1.0;
            float span = s.width * 0.78;
            float step_t = span / max(n_t - 1.0, 1.0);
            float tk = clamp(floor(s.angle / step_t + 0.5), -half_t, half_t);
            float da_t = s.angle - tk * step_t;
            vec2 txy = vec2(rq * sin(da_t), rq * cos(da_t));
            float d_sub = sd_rbox(txy - vec2(0.0, 0.902), vec2(0.0028, 0.017), 0.0005);

            float tick_m = cover(min(d_maj, d_sub));
            vec3 t_col = mix(scale_col * 0.82, mix(scale_col, brass_col * 1.25, 0.45), h_taper);
            base = mix(base, t_col, tick_m * 0.92);
        }

        // Warm brass chamfer highlight arc along picked sector outer & inner shoulder (tapered!)
        float pick_arc_out = cover(abs(rq - 0.934) - 0.0055) * smoothstep(0.0, 0.14, 0.88 - u) * h_taper;
        base = mix(base, brass_col * 1.15, pick_arc_out * 0.94);

        // Precision crimson aperture index pip at inner collar of picked slice (r = 0.472)
        vec2 pxy = vec2(rq * sin(s.angle), rq * cos(s.angle));
        float d_ipip = length(pxy - vec2(0.0, 0.472)) - mix(0.012, 0.017, h);
        float ipip_m = cover(d_ipip);
        if (ipip_m > 0.001) {
            vec3 ip_col = mix(scale_col * 0.42, accent * 1.12, h);
            base = mix(base, ip_col, ipip_m * (0.65 + 0.35 * h));
        }

        lay(o, base, plate_m);
    }

    // 4. Deep matte obsidian rangefinder optical hub (r = 0.0 .. 0.418)
    float hub_m = cover(rq - 0.418) * appear;
    if (hub_m > 0.001) {
        float wear = clamp(brass_wear, 0.0, 1.5);
        vec3 hub = barrel_col * 0.72 * (0.94 + 0.10 * dot(q, light_dir));

        // Subtle luminous Leica M 3:2 rangefinder bright-line frameline corners (outside core text)
        if (framelines) {
            vec2 aq = abs(q);
            float f_box = abs(sd_rbox(q, vec2(0.268, 0.205), 0.008)) - 0.0022;
            // Corner L-brackets only (open midpoints along X and Y axes!)
            float corner_mask = smoothstep(0.175, 0.195, aq.x) * smoothstep(0.125, 0.145, aq.y);
            float fl_m = cover(f_box) * corner_mask;
            hub = mix(hub, scale_col * 0.78, fl_m * 0.55);
        }

        // Machined brass-reveal inner bevel collar framing the center optical chamber
        float b_ring = smoothstep(0.398, 0.409, rq) * (1.0 - smoothstep(0.415, 0.420, rq));
        float patina_in = 0.60 + 0.40 * noise(dir * 4.5 + vec2(7.1, 1.8));
        vec3 b_col = mix(barrel_col * 2.2, brass_col * (0.82 + 0.38 * max(ldot, 0.0)), clamp(wear * patina_in * 0.85, 0.0, 1.0));
        hub = mix(hub, b_col, b_ring * 0.90);

        lay(o, hub, hub_m);
    }

    // 5. Integrated precision exposure progress arc in warm brass/crimson groove
    float prog = progress_arc(q, 0.426, 0.015) * appear;
    if (prog > 0.001) {
        vec3 p_col = mix(brass_col * 1.1, accent, clamp(progress, 0.0, 1.0));
        lay(o, p_col, prog * 0.96);
    }

    // Subtle crisp metallic sweep glint along the brass shoulder chamfer toward mouse
    if (mouse_on > 0.01) {
        vec2 mdir = mouse / max(length(mouse), 0.0001);
        float m_hl = sq(sq(max(dot(dir, mdir), 0.0)));
        float glint = cover(abs(rq - 0.946) - 0.0045) * m_hl * 0.28 * mouse_on * appear;
        o.rgb += brass_col * glint;
    }

    return o;
}
