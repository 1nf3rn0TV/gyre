const float GOLDEN_ANGLE = 2.39996322973;

float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 1e-6) ? 1.0 : x);
}

vec3 ground(vec2 p) {
    float r = length(p);
    float vig = 1.0 - smoothstep(0.15, 1.55, r);
    vec3 base = vec3(0.055, 0.075, 0.063);
    vec3 lift = vec3(0.088, 0.114, 0.095);
    float vel = (noise(p * 14.0) - 0.5) * 0.012;
    return mix(base, lift, vig * 0.58) + vec3(vel);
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

    // Exact match to [wheel]: open_turn = 0.6283, twist = 0.0
    float turn = (1.0 - open) * 0.6283;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.16, 1.0 - u);

    float t = time * speed;
    float px = max(1.0 / max(radius, 1.0), 0.0022);
    float fade_out = 1.0 - smoothstep(1.38, 1.65, raw_r);

    // Warm studio dome light tilted smoothly toward mouse
    vec2 lraw = vec2(-0.46, 0.88) + mouse * mouse_on * 0.34;
    vec2 ldir = lraw / max(length(lraw), 0.0001);
    float key_l = dot(dir, ldir);

    // 1. Soft dark botanical drop shadow beneath receptacle
    float sh_r = length(q - vec2(0.014, -0.022));
    float sh_a = (1.0 - smoothstep(0.92, 1.24, sh_r)) * 0.50 * fade_out * appear;
    lay(o, vec3(0.012, 0.018, 0.014), sh_a);

    // 2. Dark velvety botanical receptacle disc (r <= 0.996)
    float d_disc = r - 0.996;
    float disc_cov = cover(d_disc * op_scale);
    if (disc_cov > 0.001) {
        float velvet = (noise(q * 28.0) - 0.5) * 0.032 + (noise(q * 64.0) - 0.5) * 0.018;
        float dish_grad = 0.88 + 0.16 * smoothstep(0.40, 0.72, r) * (1.0 - 0.25 * smoothstep(0.88, 0.98, r));
        vec3 base_col = dish_col * (dish_grad + 0.08 * (0.5 + 0.5 * key_l) + velvet);

        // Warm dark roasted-amber velvet glow in picked sector (keeps text_picked contrast >14:1)
        float in_ring = smoothstep(0.406, 0.422, r) * (1.0 - smoothstep(0.962, 0.976, r));
        vec3 pick_velvet = mix(dish_col * vec3(1.45, 1.12, 0.74), accent * 0.26, 0.54);
        base_col = mix(base_col, pick_velvet, h * edge_taper * in_ring * 0.92);

        // Delicate botanical radial divider hairlines (slice-independent)
        float div_d = (0.5 * s.width - abs(s.angle)) * safe_r;
        float div_m = (1.0 - smoothstep(px * 0.6, px * 2.2 + 0.0024, div_d)) * in_ring;
        base_col = mix(base_col, sage_col * 0.44, div_m * 0.42);

        // 3. Mathematically pure Golden-Angle (137.508 deg) Vogel Phyllotaxis seed field
        if (r > 0.395 && r < 0.985) {
            float c_lat = 0.068;
            float n_est = floor((r * r) / (c_lat * c_lat));
            float rot_sp = turn + t * 0.045 * spiral_turn;

            float best_d = 10.0;
            vec2 best_off = vec2(0.0);
            float best_rad = 0.020;
            float best_n = 40.0;
            float best_h = 0.0;
            float best_quiet = 0.0;
            float best_ao = 0.0;

            for (int i = 0; i < 61; i++) {
                float n = n_est + float(i - 30);
                if (n < 41.0 || n > 201.0) {
                    continue;
                }
                float rn = c_lat * sqrt(n + 0.5);
                if (abs(rn - r) > 0.062) {
                    continue;
                }
                float th = n * GOLDEN_ANGLE + rot_sp;
                vec2 bp = vec2(sin(th), cos(th)) * rn;
                vec2 diff = q - bp;
                float dist = length(diff);
                if (dist > 0.068) {
                    continue;
                }

                // Evaluate hover at the seed bead's OWN center so no bead ever splits on a divider!
                Slice bs = slice_at(bp, turn);
                float bh = clamp(bs.heat, 0.0, 1.0);

                // Smoothly quiet the beads inside the label corridor around label_radius = 0.695
                float lab_q = exp(-sq((rn - 0.695) / 0.102));
                float u_r = clamp((rn - 0.43) / 0.53, 0.0, 1.0);
                float full_r = mix(0.029, 0.037, u_r);
                float bead_r = mix(full_r, 0.0155, lab_q * 0.88);
                // Tactile bloom swell on picked sector and subtle mouse proximity ripple
                float m_prox = exp(-sq(length(bp - mouse) / 0.24)) * mouse_on;
                bead_r *= 1.0 + 0.15 * bh * (1.0 - 0.55 * lab_q) + 0.08 * m_prox;

                // Soft contact shadow directly beneath every spherical bead
                float ao_k = (1.0 - smoothstep(bead_r * 0.85, bead_r * 1.42, dist)) * (1.0 - 0.65 * lab_q);
                best_ao = max(best_ao, ao_k);

                float sd = dist - bead_r;
                if (sd < best_d) {
                    best_d = sd;
                    best_off = diff;
                    best_rad = bead_r;
                    best_n = n;
                    best_h = bh;
                    best_quiet = lab_q;
                }
            }

            // Recessed contact shadow under nearby seed beads
            base_col *= 1.0 - best_ao * 0.36;

            float bead_cov = cover(best_d * op_scale);
            if (bead_cov > 0.001) {
                vec2 uv_b = best_off / max(best_rad, 0.001);
                float r2_b = clamp(dot(uv_b, uv_b), 0.0, 1.0);
                float nz = sqrt(max(1.0 - r2_b, 0.0));
                vec3 norm = normalize(vec3(uv_b.x * bead_relief, uv_b.y * bead_relief, max(nz, 0.18)));
                vec3 lvec = normalize(vec3(ldir.x * 0.62, ldir.y * 0.62, 0.78));
                vec3 hvec = normalize(lvec + vec3(0.0, 0.0, 1.0));

                float diff_l = max(dot(norm, lvec), 0.0);
                float spec_l = pow(max(dot(norm, hvec), 0.0), 14.0);
                float rim_l = sq(1.0 - nz);

                // Harmonious botanical matte-sage & warm-ochre spiral alternation
                float ochre_t = 0.5 + 0.5 * cos(best_n * 0.381966 * TAU);
                vec3 warm_ochre = vec3(0.73, 0.59, 0.36);
                vec3 matte_seed = mix(sage_col, warm_ochre, ochre_t * 0.48);

                // In the label corridor, recede into calm muted velvet-sage pin-beads
                vec3 quiet_seed = mix(dish_col * 1.48, matte_seed * 0.38, 0.42);
                vec3 unpicked_seed = mix(matte_seed, quiet_seed, best_quiet * 0.86);

                // Golden-amber bloom on picked sector (restrained in label corridor for high text contrast)
                vec3 amber_full = mix(accent, vec3(1.0, 0.86, 0.46), 0.25);
                vec3 amber_quiet = mix(dish_col * 1.40, accent * 0.42, 0.50);
                vec3 picked_seed = mix(amber_full, amber_quiet, best_quiet * 0.84);
                vec3 albedo = mix(unpicked_seed, picked_seed, best_h);

                vec3 bcol = albedo * (0.34 + 0.74 * diff_l);
                bcol += mix(vec3(0.95, 0.94, 0.84), vec3(1.0, 0.93, 0.68), best_h)
                      * (spec_l * (0.18 + 0.24 * best_h) + rim_l * (0.14 + 0.22 * best_h))
                      * (1.0 - 0.65 * best_quiet);

                base_col = mix(base_col, bcol, bead_cov);
            }
        }

        // 4. Outer matte dark-bronze rim bevel (r = 0.968 .. 0.996)
        float rim_m = smoothstep(0.964, 0.972, r);
        float u_rim = clamp((r - 0.968) / 0.028, 0.0, 1.0);
        vec3 rim_col = mix(dish_col * 1.45, vec3(0.56, 0.46, 0.29), 0.52)
                     * (0.64 + 0.46 * sin(u_rim * 3.14159265) * (0.72 + 0.36 * key_l));
        // Tapered golden-amber outer crown illumination on picked sector
        rim_col = mix(rim_col, mix(accent, vec3(1.0, 0.94, 0.72), 0.28), h * edge_taper * 0.72);
        base_col = mix(base_col, rim_col, rim_m);

        // Optional subtle concentric botanical guide rings framing label corridor
        if (show_rings) {
            float g_in = 1.0 - smoothstep(0.0, px * 1.8 + 0.0020, abs(r - 0.578));
            float g_out = 1.0 - smoothstep(0.0, px * 1.8 + 0.0020, abs(r - 0.812));
            vec3 g_col = mix(sage_col * 0.52, accent * 0.82, h * edge_taper);
            base_col = mix(base_col, g_col, max(g_in, g_out) * (0.28 + 0.26 * h * edge_taper));
        }

        lay(o, base_col, disc_cov * appear);
    }

    // 5. Serene dark velvety botanical center well (0.0 .. 0.414)
    float d_hub = r - 0.414;
    float hub_cov = cover(d_hub * op_scale);
    if (hub_cov > 0.001) {
        vec3 hub_col = dish_col * 0.80 * (0.94 + 0.10 * smoothstep(0.0, 0.37, r));
        float ring_m = smoothstep(0.392, 0.399, r);
        float u_rg = clamp((r - 0.396) / 0.018, 0.0, 1.0);
        vec3 collar = mix(sage_col * 0.48, accent * 0.84, 0.58)
                    * (0.68 + 0.44 * sin(u_rg * 3.14159265) * (0.74 + 0.34 * key_l));
        float inner_tr = 1.0 - smoothstep(0.0, 0.0055, abs(r - 0.394));
        hub_col = mix(hub_col, dish_col * 0.32, inner_tr * 0.72);
        hub_col = mix(hub_col, collar, ring_m);
        lay(o, hub_col, hub_cov * appear);
    }

    // 6. Integrated golden-amber progress arc seated in center rim
    float pa = progress_arc(q, 0.405, 0.015);
    if (pa > 0.001) {
        lay(o, mix(accent, vec3(1.0, 0.96, 0.80), 0.30), pa * appear);
    }

    // 7. Gentle tapered golden-amber exterior crown bloom on picked sector
    float aura = exp(-sq((r - 1.004) / 0.038)) * h * edge_taper * fade_out * appear;
    o.rgb += accent * aura * 0.24;

    return o;
}
