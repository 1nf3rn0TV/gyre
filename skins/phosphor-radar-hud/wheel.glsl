vec3 ground(vec2 p) {
    vec3 base = vec3(0.012, 0.045, 0.022);
    float rad = length(p);
    vec3 col = mix(base * 1.35, base * 0.65, smoothstep(0.15, 1.50, rad));

    // Faint tactical oscilloscope graticule grid
    vec2 g = abs(fract(p * 6.0 + 0.5) - 0.5);
    float grid_l = 1.0 - smoothstep(0.008, 0.022, min(g.x, g.y));
    col += accent * grid_l * 0.055;

    // Subtle concentric range circles on scope backdrop
    float rc = abs(fract(rad * 2.5) - 0.5);
    float ring_l = 1.0 - smoothstep(0.010, 0.025, rc);
    col += accent * ring_l * 0.045 * (1.0 - smoothstep(0.8, 1.8, rad));

    float sc = 0.5 + 0.5 * sin(p.y * 220.0);
    col *= 1.0 - scan_grid * 0.08 * sc;
    return col;
}

float angleDiff(float a, float b) {
    float d = mod(a - b + 3.14159265, TAU) - 3.14159265;
    return abs(d);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float open_clamped = clamp(open, 0.0, 1.0);
    float spring = max(open - 1.0, 0.0);
    float sc = max(0.001, mix(0.28, 1.0, smoothstep(0.0, 1.0, open_clamped)) + spring * 0.14);
    float fade_open = smoothstep(0.0, 0.22, open);
    float edge_fade = 1.0 - smoothstep(1.30, 1.64, r);

    vec2 q = p / sc;
    float rq = length(q);
    float turn = (1.0 - open) * 0.7854;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    // Clockwise angle from +Y axis (0..TAU)
    float ang_cw = mod(atan(q.x, q.y + 0.00001), TAU);
    vec2 sp = vec2(sin(s.angle), cos(s.angle)) * rq;

    // Radar sweep beam and phosphor persistence trail
    float sweep_glow = 0.0;
    float sweep_ray = 0.0;
    if (sweep_on) {
        float scan_ang = mod(time * speed * 1.15, TAU);
        float lag = mod(scan_ang - ang_cw, TAU);
        float in_range = smoothstep(0.38, 0.46, rq) * (1.0 - smoothstep(0.96, 1.12, rq));
        sweep_glow = exp(-lag * 3.6) * in_range;
        sweep_ray = (1.0 - smoothstep(0.0, 0.032, lag)) * in_range;
        // Faint translucent radar cone (strictly open, never an opaque ring)
        lay(o, accent, sweep_glow * 0.11 * fade_open * edge_fade);
        o.rgb += accent * (sweep_glow * 0.18 + sweep_ray * 0.65) * bloom_amt * fade_open * edge_fade;
    }

    // Synthetic tactical radar contact blips excited as the sweep passes
    if (sweep_on) {
        float scan_ang = mod(time * speed * 1.15, TAU);
        for (int i = 0; i < 6; i++) {
            float fi = float(i);
            float b_ang = hash(vec2(fi, 4.7)) * TAU;
            float b_rad = 0.96 + hash(vec2(fi, 9.2)) * 0.14;
            vec2 bp = vec2(sin(b_ang), cos(b_ang)) * b_rad;
            float d_blip = length(q - bp);
            float b_lag = mod(scan_ang - b_ang, TAU);
            float b_vis = exp(-b_lag * 1.45);
            float blip_dot = cover((d_blip - 0.014) * sc) * b_vis * fade_open * edge_fade;
            lay(o, mix(accent, vec3(0.92, 1.0, 0.95), 0.55), blip_dot * 0.90);
            o.rgb += accent * exp(-d_blip * 28.0) * b_vis * 0.42 * bloom_amt * fade_open * edge_fade;
        }
    }

    // Open rotating dashed reticles & compass ticks (NO solid outer ring!)
    float ret_emit = 0.0;

    // 1. Inner dotted range ring at r = 0.445 (rotating clockwise)
    float d_ret1 = abs(rq - 0.445) - 0.004;
    float dash1 = smoothstep(0.15, 0.30, sin(ang_cw * 24.0 - time * speed * 0.75));
    float cov1 = cover(d_ret1 * sc) * dash1 * fade_open * edge_fade;
    lay(o, accent, cov1 * 0.78);
    ret_emit += exp(-abs(rq - 0.445) * 55.0) * dash1 * 0.28;

    // 2. Mid dashed tactical reticle at r = 0.925 (counter-rotating)
    float d_ret2 = abs(rq - 0.925) - 0.0045;
    float dash2 = smoothstep(0.05, 0.22, sin(ang_cw * 16.0 + time * speed * 0.52));
    float cov2 = cover(d_ret2 * sc) * dash2 * fade_open * edge_fade;
    lay(o, mix(accent, vec3(0.85, 1.0, 0.90), 0.25), cov2 * 0.85);
    ret_emit += exp(-abs(rq - 0.925) * 48.0) * dash2 * 0.34;

    // 3. Outer sparse floating quadrant telemetry arcs at r = 1.075 (open air between arcs!)
    float d_ret3 = abs(rq - 1.075) - 0.0055;
    float quad_arc = smoothstep(0.55, 0.65, abs(sin(ang_cw * 2.0 - time * speed * 0.24)));
    float cov3 = cover(d_ret3 * sc) * quad_arc * fade_open * edge_fade;
    lay(o, accent, cov3 * 0.82);
    ret_emit += exp(-abs(rq - 1.075) * 42.0) * quad_arc * 0.32;

    // 4. Azimuth degree compass ticks around r = 0.985..1.045 (major ticks at 90 deg)
    float tick_grid = mod(ang_cw + 0.087266, 0.1745329) - 0.087266;
    float d_tick_line = abs(tick_grid) * rq;
    float is_major = 1.0 - smoothstep(0.02, 0.05, abs(mod(ang_cw + 0.785398, 1.570796) - 0.785398));
    float tick_r_lo = mix(0.995, 0.955, is_major);
    float tick_r_hi = mix(1.035, 1.125, is_major);
    float tick_mask = smoothstep(tick_r_lo - 0.006, tick_r_lo, rq) * (1.0 - smoothstep(tick_r_hi, tick_r_hi + 0.006, rq));
    float tick_cov = cover((d_tick_line - mix(0.0035, 0.006, is_major)) * sc) * tick_mask * fade_open * edge_fade;
    lay(o, mix(accent, vec3(0.90, 1.0, 0.94), is_major * 0.45), tick_cov * 0.88);
    ret_emit += exp(-d_tick_line * 65.0) * tick_mask * mix(0.18, 0.45, is_major);

    // 5. Mouse-reactive bearing rangefinder pointer on outer compass ring
    if (mouse_on > 0.5 && length(mouse) > 0.12) {
        float m_ang = mod(atan(mouse.x, mouse.y + 0.00001), TAU);
        float dm = angleDiff(ang_cw, m_ang) * rq;
        float ptr_r = smoothstep(0.94, 0.955, rq) * (1.0 - smoothstep(1.14, 1.16, rq));
        float ptr_cov = cover((dm - 0.006) * sc) * ptr_r * fade_open * edge_fade;
        lay(o, mix(warn_col, vec3(1.0), 0.4), ptr_cov * 0.95);
        ret_emit += exp(-dm * 42.0) * ptr_r * 0.55;
    }

    // Floating per-slice tactical HUD backing pad & corner brackets (NO solid ring; count 2..12 safe!)
    float max_a = min(s.width * 0.5, 0.72);
    float gap = mix(0.036, 0.026, h);
    float d_side = 0.0;
    if (abs(s.angle) <= max_a) {
        float d_ang_edge = sin(max(max_a - abs(s.angle), 0.0)) * rq;
        d_side = gap - d_ang_edge;
    } else {
        d_side = gap + sin(min(abs(s.angle) - max_a, 1.5707)) * rq;
    }
    float r_lo = mix(0.525, 0.505, h);
    float r_hi = mix(0.865, 0.885, h);
    float d_rad = max(r_lo - rq, rq - r_hi);
    float d_pad = max(d_rad, d_side);

    // Clean readable dark phosphor-glass backing behind each slice label
    float pad_cov = cover(d_pad * sc) * fade_open * edge_fade;
    if (pad_cov > 0.001) {
        vec3 pad_col = hud_tint;
        // Subtle sweep excitation glint inside the HUD card
        pad_col += accent * sweep_glow * 0.14;

        // Delicate technical crosshair micro-dot near inner edge of card
        float pip = 1.0 - smoothstep(0.006, 0.012, length(sp - vec2(0.0, 0.555)));
        pad_col += accent * pip * 0.45;

        // Picked slice: bright phosphor target-lock illumination (high contrast for dark text_picked)
        if (h > 0.001) {
            vec3 lock_col = mix(accent, warn_col, 0.55);
            float scan_pulse = 0.94 + 0.06 * sin(time * speed * 10.0 + rq * 22.0);
            pad_col = mix(pad_col, clamp(lock_col * scan_pulse, 0.0, 1.0), h);
        }

        // Subtle CRT phosphor scanline texture
        float crt = 0.5 + 0.5 * sin(p.y * radius * 1.55);
        pad_col *= 1.0 - scan_grid * mix(0.14, 0.06, h) * crt;

        float pad_alpha = mix(desktop ? 0.94 : 0.88, 0.97, h);
        lay(o, clamp(pad_col, 0.0, 1.0), pad_cov * pad_alpha);
    }

    // Crisp L-shaped tactical corner bracket ticks [ ] framing every slice backing pad
    float near_rad = 1.0 - smoothstep(0.045, 0.070, abs(d_rad));
    float near_side = 1.0 - smoothstep(0.045, 0.070, abs(d_side));
    float corner_mask = near_rad * near_side;
    float bracket_w = mix(0.0055, 0.0085, h);
    float d_bracket = abs(d_pad) - bracket_w;
    float bracket_cov = cover(d_bracket * sc) * corner_mask * fade_open * edge_fade;

    // Hairline subtle frame along remaining pad edge
    float thin_frame = cover((abs(d_pad) - 0.0028) * sc) * fade_open * edge_fade;
    lay(o, accent, thin_frame * mix(0.32, 0.88, h));
    vec3 brk_col = mix(accent, vec3(0.92, 1.0, 0.95), 0.35 + 0.35 * h);
    lay(o, brk_col, bracket_cov * 0.96);
    ret_emit += exp(-abs(d_pad) * 44.0) * corner_mask * (0.34 + 0.55 * h_pop);

    // Target-lock outer chevron tick right above the picked slice
    if (h > 0.02) {
        vec2 cp = sp - vec2(0.0, 0.975 + 0.015 * sin(time * speed * 8.0));
        float d_chev = abs(cp.y + abs(cp.x) * 0.95) - 0.007;
        float chev_lim = abs(cp.x) - 0.055;
        float chev_cov = cover(max(d_chev, chev_lim) * sc) * h * fade_open * edge_fade;
        lay(o, mix(warn_col, vec3(1.0), 0.45), chev_cov);
        ret_emit += exp(-max(max(d_chev, chev_lim), 0.0) * 38.0) * h_pop * 0.55;
    }

    // Apply unified monochrome phosphor bloom
    o.rgb += accent * ret_emit * bloom_amt * fade_open * edge_fade;

    // Center tactical radar hub (clean dark phosphor-glass backing for crisp text_center on any desktop)
    float d_core = rq - 0.402;
    float core_cov = cover(d_core * sc) * fade_open;
    if (core_cov > 0.001) {
        vec3 c_col = mix(hud_tint * 1.15, hud_tint * 0.82, smoothstep(0.0, 0.40, rq));

        // Subtle inner oscilloscope cardinal tick marks around r = 0.33..0.37 (keeping 0..0.32 crystal clean)
        float c_ax = min(abs(q.x), abs(q.y));
        float c_tick = (1.0 - smoothstep(0.002, 0.006, c_ax)) * smoothstep(0.32, 0.335, rq) * (1.0 - smoothstep(0.365, 0.38, rq));
        c_col += accent * c_tick * 0.55;

        float crt_c = 0.5 + 0.5 * sin(p.y * radius * 1.55);
        c_col *= 1.0 - scan_grid * 0.10 * crt_c;

        float core_alpha = desktop ? 0.96 : 0.92;
        lay(o, clamp(c_col, 0.0, 1.0), core_cov * core_alpha);

        // Segmented outer phosphor border around central hub
        float hub_dash = smoothstep(-0.35, -0.15, sin(ang_cw * count - time * speed * 0.35));
        float hub_rim = cover((abs(d_core + 0.004) - 0.0045) * sc) * mix(0.35, 1.0, hub_dash);
        lay(o, mix(accent, vec3(0.88, 1.0, 0.92), 0.30), hub_rim * 0.92);
        o.rgb += accent * exp(-abs(d_core) * 52.0) * 0.32 * bloom_amt * fade_open * edge_fade;
    }

    // High-intensity phosphor scan progress arc around center tactical core
    float prog = progress_arc(p, 0.382 * sc, 0.015 * sc) * fade_open;
    lay(o, mix(accent, vec3(0.95, 1.0, 0.96), 0.45), prog);
    o.rgb += accent * prog * 0.68 * bloom_amt * edge_fade;

    return o;
}
