vec3 ground(vec2 p) {
    vec3 sky_top = vec3(0.035, 0.014, 0.095);
    vec3 sky_low = vec3(0.115, 0.032, 0.185);
    float hy = clamp(p.y * 0.6 + 0.5, 0.0, 1.0);
    vec3 col = mix(sky_low, sky_top, smoothstep(0.15, 0.95, hy));
    float horizon = exp(-abs(p.y + 0.10) * 9.5);
    col += accent * horizon * 0.22;

    if (p.y < -0.10) {
        float depth = 0.26 / max(-p.y - 0.06, 0.04);
        float gx = abs(fract(p.x * depth * 1.4 + 0.5) - 0.5);
        float gz = abs(fract(depth * 1.1 - time * speed * 0.35) - 0.5);
        float lx = 1.0 - smoothstep(0.015, 0.065, gx);
        float lz = 1.0 - smoothstep(0.015, 0.065, gz);
        float fade = exp(-depth * 0.22) * (1.0 - smoothstep(-0.22, -0.10, p.y));
        col += grid_col * max(lx, lz) * fade * 0.26;
    }

    float sc = 0.5 + 0.5 * sin(p.y * 240.0);
    col *= 1.0 - scanlines * 0.08 * sc;
    return col;
}

float sdBox2(vec2 p, vec2 b) {
    vec2 d = abs(p) - b;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0);
}

float sdCyberShield(vec2 p) {
    vec2 q = vec2(abs(p.x), p.y);
    float taper = mix(1.0, 0.90, 1.0 - smoothstep(-1.05, -0.15, q.y));
    float dx = q.x / max(taper, 0.5) - 1.03;
    float dy_top = q.y - 1.04;
    float dy_bot = -q.y - 1.07;
    float d_diag_top = (q.x * 0.72 + q.y * 0.70) - 1.03;
    float d_diag_bot = (q.x * 0.77 - q.y * 0.64) - 1.01;
    float body = max(max(dx, max(dy_top, dy_bot)), max(d_diag_top, d_diag_bot));

    float wing = sdBox2(vec2(q.x - 1.01, q.y - 0.02), vec2(0.065, 0.24)) - 0.012;
    float wing_cut = (q.x * 0.55 + abs(q.y - 0.02) * 0.85) - 0.80;
    wing = max(wing, wing_cut);

    float crest = sdBox2(vec2(q.x, q.y - 1.03), vec2(0.24, 0.045)) - 0.008;
    float notch = sdBox2(vec2(q.x - 0.32, q.y - 1.03), vec2(0.055, 0.032));
    float d = min(min(body, wing), crest);
    d = max(d, -notch);
    return d;
}

float sdOctCore(vec2 p, float rad) {
    vec2 q = abs(p);
    return max(max(q.x, q.y), (q.x + q.y) * 0.70710678) - rad;
}

vec2 shieldGrad(vec2 p) {
    float e = 0.004;
    float gx = sdCyberShield(p + vec2(e, 0.0)) - sdCyberShield(p - vec2(e, 0.0));
    float gy = sdCyberShield(p + vec2(0.0, e)) - sdCyberShield(p - vec2(0.0, e));
    vec2 g = vec2(gx, gy);
    float len = length(g);
    return len > 0.00001 ? g / len : vec2(0.0, 1.0);
}

vec3 chromeEnv(vec2 n, vec2 p) {
    vec2 m = mouse * mouse_on * 0.28;
    vec3 norm = normalize(vec3(n.x * 0.85, n.y * 0.85, 0.52));
    vec3 view = normalize(vec3(p.x * 0.25 - m.x, p.y * 0.25 - m.y, 1.0));
    vec3 refl = reflect(-view, norm);
    float ry = refl.y + 0.08 * sin(refl.x * 3.0 + time * speed * 0.6);

    vec3 sky_hi = mix(vec3(0.08, 0.14, 0.45), grid_col, 0.55);
    vec3 sky_mid = mix(grid_col, vec3(0.95, 0.99, 1.0), 0.78);
    vec3 gnd_hi = mix(accent, vec3(0.22, 0.05, 0.34), 0.55);
    vec3 gnd_lo = vec3(0.05, 0.015, 0.12);

    vec3 env = vec3(0.0);
    if (ry >= 0.0) {
        env = mix(sky_mid, sky_hi, smoothstep(0.0, 0.58, ry));
    } else {
        env = mix(gnd_hi, gnd_lo, smoothstep(0.0, 0.52, -ry));
    }

    float horizon_flash = exp(-abs(ry) * 28.0);
    env += mix(vec3(1.0, 0.96, 0.85), accent, 0.35) * horizon_flash * 1.15;
    float spec = pow(max(dot(norm, normalize(vec3(-0.35 + m.x, 0.65 + m.y, 0.75))), 0.0001), 22.0);
    env += vec3(1.0, 0.96, 1.0) * spec * 0.75;
    return env * chrome_shine;
}

float sunsetBars(vec2 p, float cy, float rad) {
    float d_sun = length(p - vec2(0.0, cy)) - rad;
    float sun_mask = 1.0 - smoothstep(-0.006, 0.006, d_sun);
    float rel_y = clamp((cy + rad - p.y) / max(2.0 * rad, 0.001), 0.0, 1.0);
    float freq = 13.0;
    float stripe = fract(rel_y * freq - time * speed * 0.18);
    float gap = smoothstep(0.18, 0.88, rel_y) * 0.64;
    float bar = smoothstep(gap, gap + 0.08, stripe);
    float upper_solid = 1.0 - smoothstep(0.24, 0.34, rel_y);
    return sun_mask * max(bar, upper_solid);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float open_clamped = clamp(open, 0.0, 1.0);
    float spring = max(open - 1.0, 0.0);
    float sc = max(0.001, mix(0.24, 1.0, smoothstep(0.0, 1.0, open_clamped)) + spring * 0.18);
    float fade_open = smoothstep(0.0, 0.22, open);
    float edge_fade = 1.0 - smoothstep(1.30, 1.64, r);

    vec2 q = p / sc;
    float rq = length(q);
    float turn = (1.0 - open) * 0.3927;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    float d_shield = sdCyberShield(q);
    float d_cavity = d_shield + 0.082;
    float d_core = sdOctCore(q, 0.402);

    // Outer ambient synthwave shadow and neon halo
    float drop_a = (1.0 - smoothstep(0.0, 0.24, d_shield)) * 0.52 * fade_open * edge_fade;
    lay(o, vec3(0.02, 0.006, 0.06), drop_a);

    float halo_glow = exp(-max(d_shield, 0.0) * 10.5) * edge_fade * fade_open;
    float halo_mix = 0.5 + 0.5 * sin(atan(q.y, q.x + 0.00001) * 2.0 - time * speed * 1.1);
    o.rgb += mix(accent, grid_col, halo_mix) * halo_glow * 0.34;

    // Floating vector wireframe reticle outside the shield
    float d_wire = abs(d_shield - 0.068) - 0.0045;
    float ang = atan(q.y, q.x + 0.00001);
    float dash = smoothstep(0.18, 0.26, abs(sin(ang * 6.0 + 0.35)));
    float wire_cov = cover(d_wire * sc) * dash * fade_open * edge_fade;
    lay(o, mix(grid_col, accent, 0.35), wire_cov * 0.72);
    o.rgb += grid_col * exp(-abs(d_shield - 0.068) * 38.0) * dash * 0.26 * fade_open * edge_fade;

    // Sculpted chrome shield outer chassis
    float shield_cov = cover(d_shield * sc) * fade_open;
    if (shield_cov > 0.001) {
        vec2 n = shieldGrad(q);
        float bevel_t = smoothstep(-0.082, 0.0, d_shield);
        vec2 bevel_n = n * mix(0.25, 1.0, bevel_t);
        vec3 chrome = chromeEnv(bevel_n, q);
        float ridge = 1.0 - smoothstep(0.0, 0.022, abs(d_shield + 0.036));
        chrome += vec3(0.95, 0.98, 1.0) * ridge * 0.32 * chrome_shine;
        lay(o, chrome, shield_cov);

        // Outer neon rim pinstripe on bevel lip
        float outer_rim = cover((abs(d_shield + 0.008) - 0.0045) * sc) * fade_open;
        lay(o, mix(accent, vec3(1.0, 0.85, 0.96), 0.35), outer_rim * 0.92);
    }

    // Interior synthwave cavity (slice zone)
    float cav_cov = cover(max(d_cavity, -d_core) * sc) * fade_open;
    if (cav_cov > 0.001) {
        // Hover glitch horizontal tear offset
        float g_shift = 0.0;
        float g_band = 0.0;
        if (glitch_fx && h > 0.01) {
            float row_id = floor(q.y * 34.0 + floor(time * speed * 14.0) * 3.7);
            float rnd = hash(vec2(row_id, s.id + 1.3));
            g_band = smoothstep(0.68, 0.96, rnd) * h;
            g_shift = (rnd - 0.82) * 0.14 * g_band;
        }
        vec2 gp = vec2(q.x + g_shift, q.y);

        // Deep nocturnal synthwave cavity background (high contrast for light text)
        float sky_grad = clamp(gp.y * 0.55 + 0.55, 0.0, 1.0);
        vec3 cav_col = mix(vec3(0.095, 0.028, 0.18), vec3(0.035, 0.015, 0.115), smoothstep(0.15, 0.92, sky_grad));
        float hor_band = exp(-abs(gp.y + 0.04) * 14.0);
        cav_col += accent * hor_band * 0.24;

        // Perspective Outrun laser grid in lower cavity
        if (gp.y < -0.02) {
            float depth = 0.22 / max(-gp.y - 0.005, 0.042);
            float gx = abs(fract(gp.x * depth * 1.9 + 0.5) - 0.5);
            float gz = abs(fract(depth * 1.25 - time * speed * 0.95) - 0.5);
            float lx = 1.0 - smoothstep(0.018, 0.068, gx);
            float lz = 1.0 - smoothstep(0.018, 0.068, gz);
            float g_fade = exp(-depth * 0.24) * (1.0 - smoothstep(-0.14, -0.02, gp.y));
            cav_col += grid_col * max(lx, lz) * g_fade * 0.34;
        } else {
            // Crisp twilight synth stars in upper cavity
            vec2 star_cell = floor(gp * 26.0);
            vec2 star_f = fract(gp * 26.0) - 0.5;
            float sh = hash(star_cell);
            float star = step(0.92, sh) * (1.0 - smoothstep(0.04, 0.18, length(star_f)));
            float tw = 0.65 + 0.35 * sin(time * speed * 4.0 + sh * 40.0);
            cav_col += vec3(0.85, 0.95, 1.0) * star * tw * 0.35;
        }

        // Ambient retro sunset bars subtly glowing behind upper cavity
        float sun_bg = sunsetBars(gp, 0.22, 0.58);
        vec3 sun_grad = mix(accent, sunset_col, clamp((gp.y + 0.32) * 1.1, 0.0, 1.0));
        cav_col += sun_grad * sun_bg * 0.20;

        // Slice-local geometry (count 2..12 safe)
        float d_div = sin(max(s.width * 0.5 - abs(s.angle), 0.0)) * rq;
        float label_zone = 1.0 - smoothstep(0.11, 0.24, abs(rq - 0.71));

        // Picked slice transformation: luminous cyber-sunset chrome visor + glitch pulses
        if (h > 0.001) {
            float bar_wave = sunsetBars(vec2(gp.x * 0.55, gp.y), 0.12, 0.95);
            vec3 visor_lo = mix(grid_col, vec3(0.84, 0.98, 1.0), 0.62);
            vec3 visor_hi = mix(sunset_col, vec3(1.0, 0.92, 0.68), 0.58);
            float v_t = clamp((gp.y + 0.85) * 0.55, 0.0, 1.0);
            vec3 picked_col = mix(visor_lo, visor_hi, v_t);

            // Subtle sunset Venetian-bar stripes along top/bottom while keeping label zone ultra-clean
            vec3 bar_tint = mix(accent, sunset_col, v_t);
            picked_col = mix(picked_col, mix(picked_col, bar_tint, 0.42), (1.0 - bar_wave) * (1.0 - label_zone * 0.78));

            // Metallic horizontal chrome sheen sweep across picked slice
            float sheen_d = (rq - 0.71 + sin(time * speed * 2.2) * 0.06) * 5.2;
            float sheen = exp(-sheen_d * sheen_d);
            picked_col += vec3(0.14, 0.16, 0.18) * sheen;

            // Chromatic RGB glitch flash streaks on hover
            if (glitch_fx) {
                vec3 rgb_split = vec3(
                    smoothstep(0.1, 0.9, g_band) * 0.28,
                    0.0,
                    smoothstep(0.1, 0.9, g_band) * 0.24
                );
                picked_col = clamp(picked_col + rgb_split * vec3(1.0, 0.4, 1.0), 0.0, 1.0);
            }

            cav_col = mix(cav_col, picked_col, h);
        }

        // Subtle CRT scanlines across the cavity
        float scan_phase = 0.5 + 0.5 * sin(p.y * radius * 1.45);
        float scan_depth = mix(0.17, 0.07, h) * scanlines;
        cav_col *= 1.0 - scan_depth * scan_phase;

        // Inner cavity bevel shadow near chrome rim and core
        float inner_ao = smoothstep(0.0, 0.055, -d_cavity) * smoothstep(0.0, 0.045, d_core);
        cav_col *= mix(0.68, 1.0, inner_ao);

        float cav_alpha = desktop ? 0.97 : 0.95;
        lay(o, cav_col, cav_cov * cav_alpha);

        // Neon laser slice dividers (adapts seamlessly to any count 2..12)
        float div_line = cover((d_div - 0.0055) * sc) * cav_cov;
        float div_glow = exp(-d_div * 44.0) * cav_cov;
        vec3 div_col = mix(grid_col, accent, 0.35 + 0.35 * h);
        lay(o, mix(div_col, vec3(0.95, 0.99, 1.0), 0.42), div_line * 0.92);
        o.rgb += div_col * div_glow * (0.28 + 0.38 * h_pop) * edge_fade;

        // Picked slice glowing perimeter neon frame
        if (h > 0.01) {
            float d_inner_edge = min(min(d_div, -d_cavity), d_core);
            float rim_hi = cover((abs(d_inner_edge - 0.012) - 0.0055) * sc) * cav_cov;
            lay(o, mix(accent, vec3(1.0, 0.98, 1.0), 0.5), rim_hi * h);
            o.rgb += mix(accent, grid_col, 0.45) * exp(-max(d_inner_edge, 0.0) * 28.0) * h_pop * 0.42 * cav_cov * edge_fade;
        }
    }

    // Inner cyan laser collar separating cavity and chrome frame
    float inner_collar = cover((abs(d_cavity) - 0.005) * sc) * fade_open;
    lay(o, mix(grid_col, vec3(0.92, 0.99, 1.0), 0.45), inner_collar * 0.94);
    o.rgb += grid_col * exp(-abs(d_cavity) * 42.0) * 0.32 * fade_open * edge_fade;

    // Chamfered octagonal cyber-core center hub (opaque high-contrast backing for text_center)
    float core_cov = cover(d_core * sc) * fade_open;
    if (core_cov > 0.001) {
        vec3 core_col = mix(vec3(0.042, 0.016, 0.115), vec3(0.085, 0.032, 0.195), 1.0 - smoothstep(0.0, 0.40, rq));
        float ch_x = 1.0 - smoothstep(0.002, 0.006, abs(q.x));
        float ch_y = 1.0 - smoothstep(0.002, 0.006, abs(q.y));
        float ch_ring = smoothstep(0.24, 0.30, rq) * (1.0 - smoothstep(0.34, 0.38, rq));
        core_col += grid_col * max(ch_x, ch_y) * ch_ring * 0.25;
        float core_scan = 0.5 + 0.5 * sin(p.y * radius * 1.45);
        core_col *= 1.0 - scanlines * 0.10 * core_scan;
        lay(o, core_col, core_cov);

        // Beveled chrome core frame ring
        float core_bevel = cover((abs(d_core + 0.015) - 0.015) * sc) * core_cov;
        vec2 cn = rq > 0.0001 ? q / rq : vec2(0.0, 1.0);
        lay(o, chromeEnv(cn, q), core_bevel * 0.92);
        float core_rim = cover((abs(d_core + 0.004) - 0.0045) * sc) * fade_open;
        lay(o, accent, core_rim * 0.90);
    }

    // Laser progress arc integrated around the cyber-core collar
    float prog = progress_arc(p, 0.365 * sc, 0.015 * sc) * fade_open;
    vec3 prog_col = mix(accent, grid_col, 0.5 + 0.5 * sin(time * speed * 2.5 + ang));
    lay(o, mix(prog_col, vec3(1.0), 0.35), prog);
    o.rgb += prog_col * prog * 0.55 * edge_fade;

    return o;
}
