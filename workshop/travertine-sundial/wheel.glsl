float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 1e-6) ? 1.0 : x);
}

// Shortest-arc 2D spherical linear interpolation between unit directions (never cancels at 180 deg)
vec2 slerp_dir(vec2 a, vec2 b, float t) {
    float ca = clamp(dot(a, b), -1.0, 1.0);
    float sa = a.x * b.y - a.y * b.x;
    float ang = (ca < -0.999 && abs(sa) < 0.001) ? 3.14159265 : safe_atan(sa, ca);
    float d = ang * clamp(t, 0.0, 1.0);
    float cd = cos(d);
    float sd = sin(d);
    vec2 res = vec2(a.x * cd - a.y * sd, a.x * sd + a.y * cd);
    return res / max(length(res), 0.0001);
}

vec3 ground(vec2 p) {
    float r = length(p);
    float sun_diag = clamp(dot(p, vec2(-0.55, 0.75)) * 0.35 + 0.5, 0.0, 1.0);
    vec3 warm_hi = vec3(0.935, 0.905, 0.848);
    vec3 warm_lo = vec3(0.878, 0.844, 0.782);
    float strata = (noise(vec2(p.x * 2.2, p.y * 9.5)) - 0.5) * 0.018;
    vec3 col = mix(warm_lo, warm_hi, sun_diag * (1.0 - 0.18 * smoothstep(0.2, 1.5, r)));
    return col + vec3(strata, strata * 0.92, strata * 0.80);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68 || open <= 0.0001) {
        return o;
    }

    float appear = smoothstep(0.0, 0.14, open);
    float open_c = clamp(open, 0.0, 1.0);
    float op_scale = mix(0.38, 1.0, open_c) + max(open - 1.0, 0.0) * 0.05;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.3491, twist = 0.0
    float turn = (1.0 - open) * 0.3491;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.16, 1.0 - u);

    float a = safe_atan(q.x, q.y) - turn;
    float t = time * speed;
    float px = max(1.0 / max(radius, 1.0), 0.0022);
    float fade_out = 1.0 - smoothstep(1.36, 1.65, raw_r);

    // Compute smooth continuous gnomon shadow azimuth (solar drift -> mouse -> picked slice)
    float idle_a = t * 0.24 + 0.55;
    vec2 idle_v = vec2(sin(idle_a), cos(idle_a));
    float m_len = length(mouse);
    vec2 mouse_v = (m_len > 0.03) ? (mouse / m_len) : idle_v;
    float mouse_w = mouse_on * smoothstep(0.03, 0.18, m_len) * 0.92;

    vec2 pick_vec = vec2(0.0);
    float sum_h = 0.0;
    float max_h = 0.0;
    float step_a = TAU / max(count, 1.0);
    for (int i = 0; i < 12; i++) {
        float fi = float(i);
        if (fi >= count) {
            break;
        }
        float hi = clamp(heat(fi), 0.0, 1.0);
        if (hi > 0.001) {
            float ai = fi * step_a + turn;
            pick_vec += vec2(sin(ai), cos(ai)) * hi;
            sum_h += hi;
            max_h = max(max_h, hi);
        }
    }
    vec2 sdir = slerp_dir(idle_v, mouse_v, mouse_w);
    float pick_mag = length(pick_vec);
    if (sum_h > 0.001 && pick_mag > 0.01) {
        vec2 pnorm = pick_vec / pick_mag;
        sdir = slerp_dir(sdir, pnorm, smoothstep(0.04, 0.88, min(max_h, pick_mag)));
    }
    vec2 sperp = vec2(-sdir.y, sdir.x);
    // Sun light comes cleanly from opposite the cast gnomon shadow
    vec2 sun_dir = -sdir;
    float key_l = dot(dir, sun_dir);

    // 1. Grounded architectural limestone drop shadow (anchors light dial on white & black desktops)
    vec2 sh_off = sdir * 0.032 + vec2(0.008, -0.014);
    float sh_r = length(q - sh_off);
    float sh_a = (1.0 - smoothstep(0.95, 1.24, sh_r)) * 0.40 * fade_out * appear;
    lay(o, vec3(0.11, 0.095, 0.078), sh_a);

    // 2. Honed travertine-ivory sundial disc with crisp patinated bronze outer bezel (r <= 0.996)
    float d_disc = r - 0.996;
    float disc_cov = cover(d_disc * op_scale);
    if (disc_cov > 0.001) {
        // Authentic horizontal Roman travertine mineral strata (restrained for ultra-clean legibility)
        float strata1 = fbm(vec2(q.x * 2.1, q.y * 8.2));
        float strata2 = noise(vec2(q.x * 9.5 + strata1 * 0.8, q.y * 34.0));
        float pores = smoothstep(0.78, 0.96, noise(vec2(q.x * 16.0, q.y * 54.0)));
        float vein = ((strata1 - 0.5) * 0.075 + (strata2 - 0.5) * 0.024 - pores * 0.032) * vein_grain;

        vec3 stone = stone_col + vec3(vein, vein * 0.90, vein * 0.74);
        // Gentle solar plane shading across the stone dial
        stone *= 0.97 + 0.055 * key_l;

        // Warm sunlit golden-limestone flush on picked sector (keeps text_picked dark >14:1 contrast)
        float in_dial = smoothstep(0.410, 0.422, r) * (1.0 - smoothstep(0.946, 0.958, r));
        vec3 warm_sun = mix(stone_col * vec3(1.04, 1.01, 0.93), vec3(0.98, 0.92, 0.79), 0.55);
        stone = mix(stone, warm_sun, h * edge_taper * in_dial * 0.86);

        // Whisper-fine engraved solstice/equinox arc across outer dial face
        float eq_arc = 1.0 - smoothstep(0.0, px * 1.6 + 0.0020, abs(r - 0.868));
        stone = mix(stone, bronze_col * 0.95, eq_arc * in_dial * 0.16);

        // Engraved radial hour-ray V-grooves at every slice boundary (slice-independent)
        float edge_ang = 0.5 * s.width - abs(s.angle);
        float div_d = edge_ang * safe_r;
        float signed_side = (s.angle >= 0.0 ? 1.0 : -1.0);
        float ray_band = smoothstep(0.418, 0.432, r) * (1.0 - smoothstep(0.916, 0.928, r));
        float v_groove = (1.0 - smoothstep(px * 0.5, px * 1.8 + 0.0038, div_d)) * ray_band;
        float v_cheek = (1.0 - smoothstep(0.0008, 0.0048, abs(div_d - 0.0052)))
                      * smoothstep(0.0012, 0.0036, div_d) * ray_band;
        float lit_cheek = 0.5 + 0.5 * signed_side * dot(vec2(-dir.y, dir.x), sun_dir);
        stone = mix(stone, bronze_col * 0.78, v_groove * 0.52);
        stone += vec3(0.075, 0.068, 0.052) * v_cheek * lit_cheek * 0.55;

        // Engraved chapter ring (r = 0.922) and count-adaptive precision hour/sub-hour ticks
        float chap_line = 1.0 - smoothstep(0.0, px * 1.6 + 0.0022, abs(r - 0.922));
        stone = mix(stone, bronze_col * 0.92, chap_line * 0.58);
        if (show_ticks) {
            float sub_ticks = smoothstep(0.92, 0.99, cos(a * count * 4.0))
                            * smoothstep(0.922, 0.928, r) * (1.0 - smoothstep(0.946, 0.952, r));
            float main_ticks = smoothstep(0.982, 0.998, cos(a * count))
                             * smoothstep(0.914, 0.920, r) * (1.0 - smoothstep(0.952, 0.956, r));
            stone = mix(stone, bronze_col * 0.85, clamp(sub_ticks * 0.45 + main_ticks * 0.75, 0.0, 0.85));
        }

        // Tapered burnished sun-bronze inlay arc along picked slice chapter ring
        float pick_inlay = smoothstep(0.924, 0.930, r) * (1.0 - smoothstep(0.950, 0.956, r)) * h * edge_taper;
        stone = mix(stone, mix(accent, vec3(0.95, 0.78, 0.42), 0.25), pick_inlay * 0.90);

        // 3. Sharp triangular bronze gnomon cast shadow sweeping across the travertine stone!
        float along = dot(q, sdir);
        float across = abs(dot(q, sperp));
        float sh_t = clamp((along - 0.392) / (0.948 - 0.392), 0.0, 1.0);
        float half_w = mix(0.118, 0.006, sh_t);
        float penumbra = mix(0.0055, 0.022, sh_t);
        float tri_m = (1.0 - smoothstep(half_w - penumbra * 0.35, half_w + penumbra, across))
                    * smoothstep(0.388, 0.412, along)
                    * (1.0 - smoothstep(0.915, 0.952, along));
        float sh_atten = mix(1.0, 0.84, sh_t);
        vec3 shadow_tint = vec3(0.76, 0.73, 0.68);
        stone = mix(stone, stone * shadow_tint, clamp(tri_m * sh_atten * 0.76 * shadow_depth, 0.0, 0.78));

        // 4. Crisp architectural patinated-bronze outer bezel ring (r = 0.956 .. 0.996)
        float bez_m = smoothstep(0.952, 0.960, r);
        float u_bez = clamp((r - 0.956) / 0.040, 0.0, 1.0);
        vec3 bronze_hi = mix(bronze_col * 1.45, accent, 0.42);
        vec3 bez_col = mix(bronze_col * 0.78, bronze_hi, sin(u_bez * 3.14159265) * (0.45 + 0.55 * max(key_l, 0.0)));
        // Tapered golden sun glint on outer bezel of picked slice
        bez_col = mix(bez_col, mix(accent, vec3(0.98, 0.86, 0.58), 0.28), h * edge_taper * 0.52);
        float lip_in = 1.0 - smoothstep(0.0, 0.006, abs(r - 0.958));
        float lip_out = 1.0 - smoothstep(0.0, 0.0055, abs(r - 0.993));
        bez_col += vec3(0.22, 0.18, 0.12) * lip_in * (0.35 + 0.45 * max(key_l, 0.0));
        bez_col = mix(bez_col, bronze_col * 0.55, lip_out * 0.60);
        stone = mix(stone, bez_col, bez_m);

        lay(o, stone, disc_cov * appear);
    }

    // 5. Solid honed travertine center plinth & inlaid bronze collar (0.0 .. 0.414)
    float d_hub = r - 0.414;
    float hub_cov = cover(d_hub * op_scale);
    if (hub_cov > 0.001) {
        float c_strata = (noise(vec2(q.x * 2.4, q.y * 9.0)) - 0.5) * 0.036 * vein_grain;
        vec3 plinth = stone_col + vec3(c_strata, c_strata * 0.90, c_strata * 0.75);
        plinth *= 0.98 + 0.04 * key_l;
        // Recessed shadow ring just inside bronze collar
        float in_sh = 1.0 - smoothstep(0.362, 0.388, r);
        plinth *= 0.96 + 0.04 * in_sh;

        // Inlaid patinated bronze collar (r = 0.388 .. 0.414)
        float col_m = smoothstep(0.384, 0.392, r);
        float u_c = clamp((r - 0.388) / 0.026, 0.0, 1.0);
        vec3 collar = mix(bronze_col * 0.82, mix(bronze_col * 1.4, accent, 0.45),
                          sin(u_c * 3.14159265) * (0.48 + 0.52 * max(key_l, 0.0)));
        plinth = mix(plinth, collar, col_m);
        lay(o, plinth, hub_cov * appear);
    }

    // 6. Integrated burnished sun-bronze progress arc seated in bronze collar
    float pa = progress_arc(q, 0.401, 0.015);
    if (pa > 0.001) {
        lay(o, mix(accent, vec3(0.98, 0.88, 0.60), 0.28), pa * appear);
    }

    // 7. Physical beveled triangular bronze gnomon stile mounted on the collar (r = 0.390 .. 0.476, outside text_center!)
    float g_along = dot(q, sdir);
    float g_signed = dot(q, sperp);
    float g_t = clamp((g_along - 0.390) / 0.086, 0.0, 1.0);
    float g_hw = mix(0.026, 0.002, g_t);
    float d_gnomon = max(abs(g_signed) - g_hw, max(0.390 - g_along, g_along - 0.476));
    float gnom_cov = cover(d_gnomon * op_scale);
    if (gnom_cov > 0.001) {
        // Sharp 3D knife-edge bronze ridge: sunlit facet vs patinated shadow facet
        float facet = smoothstep(-0.003, 0.003, g_signed);
        vec3 fin_lit = mix(accent, vec3(0.96, 0.84, 0.56), 0.42);
        vec3 fin_dark = bronze_col * 0.68;
        vec3 fin_col = mix(fin_dark, fin_lit, facet);
        float ridge = 1.0 - smoothstep(0.0, 0.0045, abs(g_signed));
        fin_col += vec3(0.24, 0.20, 0.12) * ridge;
        lay(o, fin_col, gnom_cov * appear);
    }

    return o;
}
