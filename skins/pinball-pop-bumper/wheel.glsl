float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) + abs(y) < 0.00001 ? 1.0 : x);
}

vec3 chrome_env(vec3 base_c, vec2 n2, vec2 ldir) {
    float horizon = n2.y * 0.72 + n2.x * 0.28;
    vec3 sky = mix(vec3(0.32, 0.42, 0.62), vec3(0.98, 0.96, 1.0), smoothstep(0.05, 0.75, horizon));
    vec3 neon_band = mix(vec3(0.95, 0.34, 0.18), vec3(1.0, 0.84, 0.35), smoothstep(-0.2, 0.2, n2.x));
    float band_m = 1.0 - smoothstep(0.0, 0.24, abs(horizon - 0.08));
    vec3 dark_floor = vec3(0.10, 0.12, 0.18);
    vec3 env = mix(dark_floor, sky, smoothstep(-0.18, 0.22, horizon));
    env = mix(env, neon_band, band_m * 0.45);
    float spec = pow(max(dot(n2, ldir) * 0.5 + 0.5, 0.0), 10.0);
    return base_c * env * 1.15 + vec3(1.0, 0.98, 0.94) * spec * 0.62;
}

float tungsten_pulse(float phase) {
    float f = fract(phase);
    float rise = smoothstep(0.0, 0.10, f);
    float decay = exp(-max(f - 0.10, 0.0) * 3.8);
    return rise * decay;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.067, 0.039, 0.102);
    float vig = 1.0 - smoothstep(0.22, 1.92, r);
    vec3 col = base * (0.68 + 0.48 * vig);
    float n = fbm(p * 3.2);
    col += vec3(0.020, 0.010, 0.030) * (n - 0.5);
    // Retro arcade playfield starburst chevron lines
    float a = safe_atan(p.x, p.y);
    float rays = smoothstep(0.86, 0.96, cos(a * 16.0)) * smoothstep(1.05, 1.32, r) * (1.0 - smoothstep(1.38, 1.80, r));
    float ring = (1.0 - smoothstep(0.0, 0.012, abs(r - 1.30))) * 0.5;
    col += vec3(0.32, 0.14, 0.26) * clamp(rays * 0.25 + ring * 0.35, 0.0, 1.0);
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

    float op_scale = mix(0.30, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.09;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;
    float turn = (1.0 - open) * 0.5236;
    float a = safe_atan(q.x, q.y) - turn;
    float t = time * speed;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float pop_taper = cos(u * 1.5707963);
    float edge_ang = half_w - abs(s.angle);
    float signed_edge = (s.angle >= 0.0 ? -edge_ang : edge_ang);

    vec2 raw_l = mix(vec2(-0.46, 0.89), mouse * 0.78 + vec2(-0.15, 0.76), mouse_on * 0.58);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, raw_r);
    float open_fade = clamp(open, 0.0, 1.0);

    // Chasing tungsten bulb phase for this slice
    float slice_chase = chase_bulbs ? tungsten_pulse(t * 0.85 - s.id / max(count, 2.0)) : 0.45;
    float electric_flicker = 1.0 + 0.12 * sin(t * 26.0) * h;

    // 1. Electric score flash halo blooming outside hovered pop-bumper
    if (flash_power > 0.01) {
        float halo_sum = 0.0;
        float step_w = TAU / max(count, 2.0);
        for (int i = 0; i < 12; i++) {
            if (float(i) >= count) {
                break;
            }
            float fi = float(i);
            float hi = clamp(heat(fi), 0.0, 1.0);
            float bi = chase_bulbs ? tungsten_pulse(t * 0.85 - fi / max(count, 2.0)) : 0.35;
            float power = hi * 1.15 + bi * 0.28;
            if (power > 0.02) {
                float ca = fi * step_w;
                float da = mod(a - ca + 3.14159265, TAU) - 3.14159265;
                float ang_w = exp(-sq(da / max(step_w * 0.55, 0.24)));
                float rad_w = smoothstep(0.92, 1.12, r) * (1.0 - smoothstep(1.12, 1.58, r));
                halo_sum += power * ang_w * rad_w;
            }
        }
        vec3 flash_c = mix(ruby * 1.4, bulb, 0.62);
        o.rgb += flash_c * halo_sum * flash_power * 0.56 * fade_out * open_fade;
    }

    // 2. Playfield cabinet drop shadow
    float d_sh = length(q + ldir * 0.04) - 1.10;
    float sh_cov = (1.0 - smoothstep(-0.04, 0.32, d_sh)) * 0.50 * fade_out * vis;
    lay(o, vec3(0.02, 0.012, 0.03), sh_cov);

    // 3. Stretched ribbed white arcade rebound rubber ring anchored between chrome posts
    // Subtle bumper kick vibration on hover, tapered strictly to 0 at chrome posts!
    float kick = (0.036 * h_pop + 0.008 * sin(t * 28.0) * h) * pop_taper;
    float rubber_mid = 1.055 + 0.024 * (1.0 - sq(u)) + kick;
    float d_rubber = abs(r - rubber_mid) - 0.042;
    float rubber_cov = cover(d_rubber);
    if (rubber_cov > 0.001) {
        float u_rub = clamp((r - (rubber_mid - 0.042)) / 0.084, 0.0, 1.0);
        float tube_n = sin(u_rub * 3.14159265);
        float grip_ribs = 0.94 + 0.06 * sin(a * 96.0);
        vec3 rub_base = mix(vec3(0.82, 0.79, 0.72), vec3(0.98, 0.95, 0.88), tube_n);
        rub_base *= grip_ribs * (0.72 + 0.32 * (0.5 + 0.5 * dot(dir, ldir)));
        // Red bumper stripe molded into center of white rebound rubber
        float stripe = 1.0 - smoothstep(0.008, 0.015, abs(r - rubber_mid));
        rub_base = mix(rub_base, mix(ruby, accent, h * 0.75), stripe * 0.78);
        // Warm glow bounce from incandescent bulbs onto rubber inner lip
        float inner_bounce = (1.0 - smoothstep(0.0, 0.45, u_rub)) * (0.28 * slice_chase + 0.55 * h);
        rub_base += bulb * inner_bounce * 0.38;
        lay(o, rub_base, rubber_cov * vis);
    }

    // 4. Translucent scalloped ruby/amber starburst plastic skirt (r = 0.435 .. 1.02)
    float scallop_r = 0.995 + 0.030 * cos(u * 3.14159265) + 0.018 * h_pop * pop_taper;
    float d_skirt = max(0.432 - r, r - scallop_r);
    float skirt_cov = cover(d_skirt);
    if (skirt_cov > 0.001) {
        // Radial Fresnel plastic ribs molded under translucent acrylic skirt
        float rib_freq = max(count, 2.0) * 6.0;
        float ribs = 0.5 + 0.5 * sin(s.angle * rib_freq);
        float concentric_flute = 0.5 + 0.5 * sin(r * 72.0);

        // Subtle refracted playfield tint capped strictly to keep label contrast high
        vec3 bg_tint = backdrop(p * 0.96, 0.14);

        // Unpicked: deep backlit ruby translucent plastic (>9:1 contrast for bright #fff6e0 text)
        float label_zone = smoothstep(0.54, 0.62, r) * (1.0 - smoothstep(0.78, 0.87, r));
        vec3 ruby_core = mix(ruby * 0.44, ruby * 0.74, 0.35 + 0.45 * (1.0 - label_zone));
        ruby_core *= 0.88 + 0.14 * ribs;
        // Under-skirt incandescent tungsten glow pulsing subtly with chasing bulbs
        float under_glow = (1.0 - smoothstep(0.43, 0.92, r)) * 0.35 + smoothstep(0.80, 0.99, r) * 0.45;
        ruby_core += mix(ruby, accent, 0.65) * under_glow * (0.22 + 0.42 * slice_chase) * (1.0 - label_zone * 0.65);
        ruby_core = mix(ruby_core, bg_tint * 0.16 + ruby * 0.38, 0.12);

        // Picked: blazing amber-gold electric score flash (>11:1 contrast for #1b0d06 text_picked)
        vec3 amber_flash = mix(accent, bulb, 0.46 + 0.18 * ribs);
        amber_flash *= (0.94 + 0.10 * concentric_flute) * electric_flicker;
        // Keep label band luminous smooth amber-cream when picked
        amber_flash = mix(amber_flash, mix(accent, vec3(1.0, 0.95, 0.76), 0.52), label_zone * 0.55);

        vec3 col = mix(ruby_core, amber_flash, h);

        // Glossy acrylic dome specular sweep from mouse-steered arcade marquee light
        vec2 dome_n = normalize(vec2(dir.x, dir.y) * 0.65 + vec2(0.0, 0.35));
        float acrylic_spec = pow(max(dot(dome_n, ldir), 0.0), 14.0);
        col += vec3(1.0, 0.94, 0.86) * acrylic_spec * (0.26 - 0.12 * label_zone);

        // Molded starburst rim bezel at skirt perimeter
        float rim_edge = 1.0 - smoothstep(0.004, 0.016, abs(r - scallop_r + 0.012));
        col += mix(accent, vec3(1.0, 0.95, 0.82), 0.55) * rim_edge * (0.35 + 0.45 * h);

        // Recessed chrome-ringed incandescent playfield insert bulb per slice (r = 0.905)
        vec2 bulb_p = vec2(s.angle * 0.905, r - 0.905);
        float br = length(bulb_p);
        float b_socket = cover(br - 0.056);
        float b_lens = cover(br - 0.042);
        if (b_socket > 0.001) {
            vec3 sock_col = chrome_env(chrome, normalize(bulb_p + vec2(0.0001, 0.0001)), ldir);
            col = mix(col, sock_col, b_socket);
        }
        if (b_lens > 0.001) {
            float b_on = clamp(0.18 + 0.82 * slice_chase + h * 0.95, 0.0, 1.3);
            float lens_dome = 1.0 - clamp(br / 0.042, 0.0, 1.0);
            // Warm faceted incandescent lens + bright filament core
            float fac = 0.85 + 0.15 * sin(bulb_p.x * 160.0) * sin(bulb_p.y * 160.0);
            vec3 off_glass = mix(accent * 0.32, ruby * 0.45, 0.4);
            vec3 lit_glass = mix(accent * 1.1, bulb * 1.25, sq(lens_dome));
            vec3 lens_col = mix(off_glass, lit_glass, clamp(b_on, 0.0, 1.0)) * fac;
            float fil_core = 1.0 - smoothstep(0.0, 0.018, br);
            lens_col += vec3(1.0, 0.98, 0.88) * fil_core * b_on * 0.85;
            col = mix(col, lens_col, b_lens);
        }

        // Electric score flash spark rays on picked slice
        if (h > 0.02 && flash_power > 0.01) {
            float spark_ring = 1.0 - smoothstep(0.0, 0.022, abs(r - (0.50 + 0.42 * fract(t * 1.4))));
            col += bulb * spark_ring * h * flash_power * 0.28 * (1.0 - label_zone * 0.7);
        }

        lay(o, col, skirt_cov * vis);
    }

    // 5. Chrome wire guide-rail dividers & hexagonal machined bumper posts
    float div_dist = edge_ang * safe_r;
    float in_span = smoothstep(0.422, 0.440, r) * (1.0 - smoothstep(1.035, 1.060, r));
    if (in_span > 0.001) {
        float rail_sh = (1.0 - smoothstep(0.008, 0.028, div_dist)) * in_span;
        lay(o, vec3(0.04, 0.01, 0.02), rail_sh * 0.55 * vis);

        float rail_w = 0.014;
        float rail_cov = cover(div_dist - rail_w) * in_span;
        if (rail_cov > 0.001) {
            float cyl_x = clamp(signed_edge * safe_r / rail_w, -1.0, 1.0);
            float cyl_y = sqrt(max(1.0 - sq(cyl_x), 0.0));
            vec2 rn = normalize(vec2(cyl_x, cyl_y * 0.8 + dir.y * 0.2));
            vec3 rcol = chrome_env(chrome, rn, ldir);
            lay(o, rcol, rail_cov * vis);
        }
    }

    // Machined hexagonal mirror-chrome rebound bumper posts at every slice divider (r = 1.055)
    vec2 post_p = vec2(signed_edge * 1.055, r - 1.055);
    vec2 pa = abs(post_p);
    float d_hex = max(pa.x * 0.866025 + pa.y * 0.5, pa.y) - 0.052;
    float post_cov = cover(d_hex);
    if (post_cov > 0.001) {
        vec2 pn = normalize(post_p + vec2(0.0001, 0.0001));
        vec3 pcol = chrome_env(chrome * 1.06, pn, ldir);
        float cap_r = length(post_p);
        float cap_ring = 1.0 - smoothstep(0.003, 0.008, abs(cap_r - 0.032));
        pcol = mix(pcol, vec3(0.14, 0.16, 0.22), cap_ring * 0.72);
        // Slotted chrome bolt head
        float slot = (1.0 - smoothstep(0.002, 0.006, abs(post_p.x * 0.707 - post_p.y * 0.707))) * (1.0 - smoothstep(0.023, 0.027, cap_r));
        pcol = mix(pcol, vec3(0.08, 0.09, 0.12), slot * 0.85);
        lay(o, pcol, post_cov * vis);
    }

    // 6. Thick fluted mirror-chrome pop-bumper collar & glossy enamel centre cap (r = 0.0 .. 0.452)
    float d_collar = max(0.376 - r, r - 0.452);
    float collar_cov = cover(d_collar);
    if (collar_cov > 0.001) {
        float u_c = clamp((r - 0.376) / 0.076, 0.0, 1.0);
        float dome = sin(u_c * 3.14159265);
        float flute = 0.5 + 0.5 * cos(a * 36.0);
        vec2 cn = normalize(dir * (0.45 + 0.55 * (u_c * 2.0 - 1.0)) + vec2(0.0, 0.35 * dome));
        vec3 ccol = chrome_env(chrome * (0.92 + 0.12 * flute), cn, ldir);
        // Bright chrome crown gleam
        float crown_hi = 1.0 - smoothstep(0.0, 0.012, abs(r - 0.416));
        ccol += vec3(1.0, 0.98, 0.94) * crown_hi * 0.36;
        lay(o, ccol, collar_cov * vis);
    }

    // Electric amber-gold score progress arc inlaid into the chrome pop-bumper ring
    float prog_cov = progress_arc(p, 0.414 * op_scale, 0.020 * op_scale);
    if (prog_cov > 0.001) {
        vec3 pcol = mix(accent, bulb, 0.60);
        lay(o, pcol, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.48 * flash_power * open_fade;
    }

    // Opaque retro midnight-cobalt enamel pop-bumper centre cap (zero s.id, >14:1 contrast)
    float core_cov = cover(r - 0.380);
    if (core_cov > 0.001) {
        vec3 enamel = mix(vec3(0.045, 0.052, 0.125), vec3(0.085, 0.048, 0.140), smoothstep(0.0, 0.38, r));
        // Subtle 12-point vintage chrome-and-ruby bumper star border near outer rim only
        float star_ring = 1.0 - smoothstep(0.003, 0.008, abs(r - 0.348));
        float red_pinstripe = 1.0 - smoothstep(0.003, 0.008, abs(r - 0.326));
        enamel = mix(enamel, chrome * 0.88, star_ring * 0.72);
        enamel = mix(enamel, ruby * 1.15, red_pinstripe * 0.75);
        // Subtle glass-domed specular arc near upper edge away from text_center
        float top_glint = pow(max(dot(dir, ldir), 0.0), 8.0) * smoothstep(0.24, 0.36, r);
        enamel += vec3(0.75, 0.82, 0.96) * top_glint * 0.24;
        lay(o, enamel, core_cov * vis);
    }

    // 7. Additive tungsten bulb sparkle bloom on chasing & picked bulbs
    vec2 b_glow_p = vec2(s.angle * 0.905, r - 0.905);
    float b_bloom = exp(-sq(length(b_glow_p) / 0.075)) * (slice_chase * 0.55 + h * 0.95);
    o.rgb += bulb * b_bloom * 0.34 * flash_power * open_fade * fade_out;

    return o;
}
