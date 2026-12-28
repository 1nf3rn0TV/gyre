float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

float sd_round_box(vec2 p, vec2 b, float rad) {
    vec2 q = abs(p) - b + vec2(rad);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - rad;
}

float sprocket_sdf(float r, float a, float ring_r, float hole_count, vec2 half_sz, float corner_r) {
    float step_a = TAU / hole_count;
    float local_a = mod(a + 0.5 * step_a, step_a) - 0.5 * step_a;
    vec2 cell_p = vec2(local_a * ring_r, r - ring_r);
    return sd_round_box(cell_p, half_sz, corner_r);
}

vec3 brushed_aluminum(vec3 base_col, vec2 dir, vec2 ldir, float r) {
    float aniso = abs(dot(dir, vec2(-ldir.y, ldir.x)));
    float sheen = pow(max(1.0 - aniso, 0.0), 3.0);
    float lathe = 0.94 + 0.06 * sin(r * 220.0);
    float top_l = 0.64 + 0.36 * dot(dir, ldir);
    vec3 col = base_col * lathe * (0.66 + 0.42 * top_l);
    col += vec3(0.95, 0.93, 0.88) * sheen * 0.36;
    return col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.071, 0.051, 0.039);
    float vig = 1.0 - smoothstep(0.20, 1.80, r);
    vec3 col = base * (0.72 + 0.35 * vig);
    float tex = fbm(p * 4.5);
    col += vec3(0.022, 0.015, 0.009) * (tex - 0.5);
    float cone = exp(-sq(p.x) * 1.4) * smoothstep(-1.4, 1.2, p.y) * 0.055;
    col += vec3(0.35, 0.24, 0.10) * cone;
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68) {
        return o;
    }

    float open_c = clamp(open, 0.0, 1.0);
    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return o;
    }

    float op_scale = mix(0.35, 1.0, open_c) + max(open - 1.0, 0.0) * 0.07;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.5236, twist = 0.0
    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(p, turn);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float taper = 1.0 - u * u;

    float a = safe_atan(q.x, q.y) - turn;
    float aa = max(1.4 / max(radius, 1.0), 0.003);

    vec2 raw_l = mix(vec2(-0.50, 0.86), mouse * 0.72 + vec2(-0.20, 0.70), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);
    float fade_out = 1.0 - smoothstep(1.36, 1.64, raw_r);

    // 24fps two-blade cinema projector gate flicker (organic tungsten hum)
    float ft = time * max(speed, 0.05);
    float shutter = 0.5 + 0.5 * sin(ft * 48.0) * 0.55 + 0.45 * sin(ft * 23.7 + 1.3);
    float gate_pulse = 1.0 + (shutter - 0.5) * 0.16 * clamp(flicker, 0.0, 1.5);

    // Punched KS-style rounded-square 35mm sprocket holes (outer: 36 holes, inner: 24 holes)
    float d_sprock_out = sprocket_sdf(r, a, 0.976, 36.0, vec2(0.044, 0.029), 0.009);
    float d_sprock_in = sprocket_sdf(r, a, 0.478, 24.0, vec2(0.033, 0.021), 0.007);
    float d_sprock = min(d_sprock_out, d_sprock_in);
    float hole_mask = cover(d_sprock);

    // 1. Cast-aluminum 35mm cinema reel flange ears peeking outside the filmstrip (3x at 120 deg)
    float reel_a = a + (reel_spin ? ft * 0.18 : 0.0);
    float flange_a = mod(reel_a + 1.04719755, 2.09439510) - 1.04719755;
    float flange_hw = mix(0.28, 0.21, smoothstep(1.02, 1.145, r));
    float d_flange = max((abs(flange_a) - flange_hw) * safe_r, max(1.015 - r, r - 1.142)) - 0.018;
    // Punched lightening window inside each aluminum reel flange ear
    float d_ear_cut = sd_round_box(vec2(flange_a * 1.088, r - 1.088), vec2(0.115, 0.022), 0.012);
    float d_flange_punched = max(d_flange, -d_ear_cut);

    // Soft drop shadow (masked OUT inside every punched sprocket hole & flange cutout so desktop shows through cleanly!)
    float d_sh_ring = min(raw_r - 1.055, d_flange_punched);
    float sh_alpha = (1.0 - smoothstep(-0.03, 0.30, d_sh_ring)) * (1.0 - hole_mask) * 0.45 * fade_out * vis;
    // Keep cutout window clean too
    float ear_window = cover(d_ear_cut);
    sh_alpha *= (1.0 - ear_window);
    lay(o, vec3(0.025, 0.015, 0.008), sh_alpha);

    float flange_cov = cover(d_flange_punched) * (1.0 - hole_mask);
    if (flange_cov > 0.001) {
        vec3 fcol = brushed_aluminum(spool_metal * 1.38, dir, ldir, r);
        float f_bev = 1.0 - smoothstep(0.0, 0.011, abs(d_flange_punched + 0.006));
        fcol += vec3(0.92, 0.88, 0.78) * f_bev * 0.28;
        // Twin steel rivets flanking each reel flange ear
        vec2 rv_p = vec2((abs(flange_a) - 0.195) * 1.085, r - 1.085);
        float rv_m = cover(length(rv_p) - 0.015);
        fcol = mix(fcol, vec3(0.70, 0.68, 0.64), rv_m * 0.75);
        lay(o, fcol, flange_cov * vis);
    }

    // 2. Curved 35mm Kodachrome Celluloid Filmstrip Band (r = 0.432 .. 1.044) with TRUE punched sprocket holes
    float film_outer = 1.042 + 0.018 * h_pop * taper;
    float d_film_band = max(0.432 - r, r - film_outer);
    float d_film_punched = max(d_film_band, -d_sprock);
    float film_cov = cover(d_film_punched);
    if (film_cov > 0.001) {
        // Warm Kodak photographic film grain (periodic-free world-space + subtle 24fps jitter)
        float grain_t = floor(ft * 24.0);
        float fine_g = hash(floor(q * 190.0) + vec2(mod(grain_t, 37.0) * 1.37, mod(grain_t, 19.0) * 2.13));
        float soft_tex = fbm(q * 6.5);
        float g_amt = clamp(grain, 0.0, 1.5);

        // Inter-frame matte-black framelines and inner/outer sprocket rail borders
        float edge_ang = 0.5 * s.width - abs(s.angle);
        float div_dist = edge_ang * safe_r;

        // Celluloid sprocket rail substrate (rich dark mahogany-brown translucent-feeling acetate)
        vec3 base_acet = mix(celluloid * 0.44, celluloid * 0.68, 0.45 + 0.35 * dot(dir, ldir));
        base_acet += vec3(0.035, 0.015, 0.004) * (soft_tex - 0.5);

        // Kodak golden edge-code dots & frame index notches between outer sprocket holes
        float code_band = smoothstep(1.016, 1.022, r) * (1.0 - smoothstep(1.031, 1.036, r));
        float code_dash = smoothstep(0.65, 0.85, cos(a * 36.0 + 3.14159265)) * smoothstep(0.35, 0.65, sin(a * 12.0));
        float arrow_mark = (1.0 - smoothstep(0.003, 0.010, abs(s.angle) * safe_r)) * smoothstep(0.924, 0.934, r) * (1.0 - smoothstep(0.942, 0.950, r));
        base_acet = mix(base_acet, edge_ink, clamp(code_band * code_dash * 0.65 + arrow_mark * 0.85, 0.0, 1.0));

        // Optical soundtrack wave squiggle along inner margin (r = 0.515 .. 0.530)
        float wave_r = 0.522 + 0.0045 * sin(a * 64.0 + sin(a * 16.0) * 1.8);
        float sound_track = 1.0 - smoothstep(0.001, 0.0045, abs(r - wave_r));
        base_acet = mix(base_acet, mix(edge_ink, vec3(0.98, 0.86, 0.62), 0.45), sound_track * 0.55);

        // Inner image frame aperture inside each slice (r = 0.542 .. 0.908, inset from framelines)
        float frame_r_d = max(0.544 - r, r - 0.906);
        float frame_a_d = 0.020 - div_dist;
        // Rounded projection-gate frame corners
        vec2 corner_v = max(vec2(frame_r_d, frame_a_d) + vec2(0.018), vec2(0.0));
        float d_frame = length(corner_v) + min(max(frame_r_d, frame_a_d) + 0.018, 0.0) - 0.018;
        float frame_mask = cover(d_frame);

        if (frame_mask > 0.001) {
            // Unpicked frame: velvety deep backlit Kodachrome sepia-amber emulsion (guarantees >11:1 contrast for #fff4dc text)
            float rad_u = clamp((r - 0.544) / 0.362, 0.0, 1.0);
            float vig_f = 1.0 - 0.32 * sq(rad_u - 0.5) * 4.0;
            vec3 dark_emul = mix(celluloid * 0.34, celluloid * 0.54, vig_f);
            // Warm subtle Kodachrome shadow depth & organic analog grain
            dark_emul *= (0.92 + 0.16 * soft_tex) * (1.0 + (fine_g - 0.5) * 0.09 * g_amt);
            dark_emul *= mix(1.0, gate_pulse, 0.35);

            // Picked frame: BLAZING incandescent tungsten-lamp projector gate illumination (high contrast for #1f1005 text_picked)
            float lamp_falloff = 1.0 - 0.16 * sq(rad_u - 0.48) * 4.0 - 0.14 * sq(u);
            vec3 bright_gate = mix(vec3(1.0, 0.94, 0.78), accent, 0.30) * clamp(lamp_falloff, 0.78, 1.05);
            bright_gate *= gate_pulse;
            bright_gate *= 1.0 + (fine_g - 0.5) * 0.05 * g_amt;
            // Subtle warm ruby-amber Kodachrome halation kissing the very rim of the lit frame
            float halation = 1.0 - smoothstep(-0.045, 0.0, d_frame);
            bright_gate = mix(bright_gate, mix(bright_gate, vec3(0.98, 0.62, 0.28), 0.32), (1.0 - halation) * 0.55);

            vec3 emul = mix(dark_emul, bright_gate, h);

            // Faint vintage projector hairline micro-scratch drifting gently
            float scratch = (1.0 - smoothstep(0.0, 0.0025, abs(r - (0.64 + 0.16 * sin(ft * 0.7 + 2.1))))) * 0.07 * g_amt;
            emul += vec3(0.95, 0.85, 0.68) * scratch * (0.4 + 0.6 * h);

            // Crisp bevel border around each film frame aperture
            float frame_lip = 1.0 - smoothstep(0.0, 0.008, abs(d_frame + 0.003));
            emul = mix(emul, mix(vec3(0.06, 0.03, 0.02), vec3(1.0, 0.92, 0.72), h * 0.7), frame_lip * 0.65);

            base_acet = mix(base_acet, emul, frame_mask);
        }

        // Crisp matte-black inter-frame bar along dividers
        float bar_m = cover(div_dist - 0.015) * smoothstep(0.525, 0.545, r) * (1.0 - smoothstep(0.905, 0.925, r));
        base_acet = mix(base_acet, vec3(0.035, 0.022, 0.016), bar_m * 0.92);

        // Acetate cut-edge specular rim hugging every punched sprocket perforation
        float sprock_rim = 1.0 - smoothstep(0.0, 0.006 + aa, abs(d_sprock));
        vec3 sprock_hi = mix(edge_ink * 0.72, vec3(1.0, 0.92, 0.74), 0.45 + 0.35 * h * taper);
        base_acet = mix(base_acet, sprock_hi, sprock_rim * 0.62);

        // Outer celluloid glossy edge highlight
        float edge_hi = 1.0 - smoothstep(0.0, 0.008, abs(r - (film_outer - 0.004)));
        base_acet += vec3(0.95, 0.76, 0.45) * edge_hi * (0.24 + 0.30 * h * taper);

        lay(o, base_acet, film_cov * vis);
    }

    // 3. Brass projector gate bracket framing the picked slice cleanly across neighbors
    float d_gate_rim = max(0.916 - r, r - 0.934);
    float gate_rim_cov = cover(d_gate_rim) * h * taper;
    if (gate_rim_cov > 0.001) {
        vec3 gate_brass = mix(accent, vec3(1.0, 0.95, 0.80), 0.45);
        lay(o, gate_brass, gate_rim_cov * 0.85 * vis);
    }

    // 4. Center Machined 35mm Projector Hub & Spool Spindle (r = 0.0 .. 0.436)
    float d_hub_ring = max(0.390 - r, r - 0.436);
    float hub_ring_cov = cover(d_hub_ring);
    if (hub_ring_cov > 0.001) {
        float u_h = clamp((r - 0.390) / 0.046, 0.0, 1.0);
        vec3 hcol = brushed_aluminum(spool_metal * 1.48, dir, ldir, r);
        hcol *= 0.72 + 0.38 * sin(u_h * 3.14159265);
        // Subtle machined knurl notches on hub collar
        float notches = smoothstep(0.75, 0.95, cos(a * 36.0));
        hcol *= 0.88 + 0.16 * notches;
        lay(o, hcol, hub_ring_cov * vis);
    }

    // Warm tungsten progress arc integrated into projector hub collar
    float prog_cov = progress_arc(p, 0.413 * op_scale, 0.017 * op_scale);
    if (prog_cov > 0.001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.96, 0.82), 0.45);
        lay(o, prog_col, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.38 * open_c * fade_out;
    }

    // Opaque deep ebony cinema reel spindle core (0.0 .. 0.394, zero s.id, >14:1 contrast for text_center)
    float core_cov = cover(r - 0.394);
    if (core_cov > 0.001) {
        float lathe_c = 0.94 + 0.06 * sin(r * 165.0);
        vec3 core = vec3(0.052, 0.042, 0.036) * lathe_c;
        // 3 keyed projector drive-dog notches tucked cleanly at perimeter r = 0.355..0.388
        float key_a = mod(reel_a + 1.04719755, 2.09439510) - 1.04719755;
        float d_key = max((abs(key_a) - 0.09) * safe_r, max(0.354 - r, r - 0.388));
        float key_m = cover(d_key);
        core = mix(core, vec3(0.18, 0.15, 0.12), key_m * 0.75);
        // Warm inner bezel reflection
        float core_lip = 1.0 - smoothstep(0.0, 0.014, abs(r - 0.388));
        core += edge_ink * core_lip * 0.18;
        lay(o, core, core_cov * vis);
    }

    // 5. Warm incandescent projector light bloom spilling gently from hovered frame(s)
    float hover_bloom = 0.0;
    float slice_step = TAU / max(count, 2.0);
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float hi = clamp(heat(float(i)), 0.0, 1.0);
        if (hi > 0.01) {
            float sa = float(i) * slice_step + turn;
            vec2 s_center = vec2(sin(sa), cos(sa)) * 0.72;
            float dist_s = length(q - s_center);
            float halo = exp(-dist_s * 3.1) * smoothstep(0.86, 1.06, r);
            hover_bloom += hi * halo;
        }
    }
    o.rgb += accent * hover_bloom * 0.42 * gate_pulse * open_c * fade_out;

    return o;
}
