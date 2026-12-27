float sq(float x) {
    return x * x;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = mix(vec3(0.058, 0.036, 0.115), vec3(0.024, 0.018, 0.048), smoothstep(0.0, 1.55, r));
    float grid_x = 1.0 - smoothstep(0.015, 0.045, abs(fract(p.x * 4.0 + 0.5) - 0.5));
    float grid_y = 1.0 - smoothstep(0.015, 0.045, abs(fract(p.y * 4.0 + 0.5) - 0.5));
    float lab_grid = max(grid_x, grid_y) * (1.0 - smoothstep(0.3, 1.85, r));
    col += accent * lab_grid * 0.055;
    col += corona * exp(-sq(r / 0.85)) * 0.06;
    return col;
}

float t_ang(vec2 v) {
    float l = length(v);
    vec2 q = l < 0.0001 ? vec2(0.0, 1.0) : v;
    return atan(q.x, q.y + 0.000001);
}

vec3 eval_plasma_arc(vec2 q, float target_ang, float seed, float t_volt, float spread, float strength) {
    vec2 dir_a = vec2(sin(target_ang), cos(target_ang));
    vec2 perp_a = vec2(cos(target_ang), -sin(target_ang));
    float by = dot(q, dir_a);
    float bx = dot(q, perp_a);

    float in_span = smoothstep(0.35, 0.40, by) * (1.0 - smoothstep(0.955, 0.995, by));
    if (in_span <= 0.001) {
        float d_tip_far = length(vec2(bx, by - 0.975));
        float far_bloom = exp(-d_tip_far * 14.0) * 0.65 * strength;
        return vec3(0.0, 0.0, far_bloom);
    }

    float st = clamp((by - 0.37) / 0.605, 0.0, 1.0);
    float env = sin(st * 3.14159265);

    float j1 = (noise(vec2(by * 7.2 - t_volt * 2.6, seed * 3.7 + t_volt * 1.15)) - 0.5) * 0.21 * spread;
    float j2 = (noise(vec2(by * 18.5 - t_volt * 5.8, seed * 8.9 - t_volt * 2.4)) - 0.5) * 0.075 * spread;
    float j3 = sin(by * 46.0 - t_volt * 14.5 + seed * 11.3) * 0.015 * spread;
    float main_x = (j1 + j2 + j3) * env;
    float d_main = abs(bx - main_x);

    // Branching secondary ionized fork splitting off mid-stream
    float fork_st = clamp((st - 0.34) / 0.66, 0.0, 1.0);
    float fork_side = fract(seed * 4.371) > 0.5 ? 1.0 : -1.0;
    float fork_j = (noise(vec2(by * 14.5 - t_volt * 4.3, seed * 15.1)) - 0.5) * 0.085;
    float fork_x = main_x + fork_side * fork_st * 0.185 * spread + fork_j * fork_st;
    float d_fork = abs(bx - fork_x);
    float fork_mask = smoothstep(0.34, 0.46, st);

    float core = (exp(-d_main * 115.0) + exp(-d_fork * 135.0) * 0.62 * fork_mask) * in_span * strength;
    float sheath = (exp(-d_main * 24.0) + exp(-d_fork * 28.0) * 0.42 * fork_mask) * in_span * strength;

    float d_tip = length(vec2(bx, by - 0.975));
    float tip_x_fork = fork_side * 0.185 * spread;
    float d_tip2 = length(vec2(bx - tip_x_fork, by - 0.965));
    float bloom = (exp(-d_tip * 18.0) + exp(-d_tip * 6.5) * 0.42 + exp(-d_tip2 * 22.0) * 0.55) * strength;

    return vec3(core, sheath, bloom);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float fade_in = smoothstep(0.0, 0.25, open);
    float outer_fade = 1.0 - smoothstep(1.25, 1.64, r);
    float sc = mix(0.42, 1.0, open);
    vec2 q = p / max(sc, 0.001);
    float qr = length(q);
    float t_v = time * speed;

    Slice s = slice_at(p, (1.0 - open) * 0.35);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    float half_w = max(0.5 * s.width, 0.0001);
    vec2 lp = vec2(qr * sin(s.angle), qr * cos(s.angle));

    float globe_r = 1.010;
    float inner_r = 0.398;

    // Sculpted Art-Deco Bakelite & Copper Transformer Base Collar at bottom of the globe
    vec2 bp = q - vec2(0.0, -0.965);
    float base_top = -0.02 + 0.16 * bp.x * bp.x;
    float base_w = 0.44 + 0.14 * clamp(-bp.y / 0.22, 0.0, 1.0);
    float d_base = max(max(abs(bp.x) - base_w, bp.y - base_top), -bp.y - 0.22);
    float base_mask = cover(d_base) * smoothstep(0.92, 0.99, qr);

    // Protruding ribbed copper/ceramic capacitive insulator terminal lugs at every slice center
    vec2 lug_p = lp - vec2(0.0, 1.055 + 0.025 * h_pop);
    float lug_w = 0.056 - 0.014 * clamp((lug_p.y + 0.05) / 0.10, 0.0, 1.0);
    float d_lug = max(abs(lug_p.x) - lug_w, abs(lug_p.y) - 0.062) - 0.012;
    float lug_mask = cover(d_lug) * smoothstep(0.96, 1.00, qr);

    // Outer shadow behind glass globe, lugs, and transformer base
    float d_shell = min(qr - globe_r, min(d_lug, d_base));
    float shell_sh = (1.0 - smoothstep(0.0, 0.14, d_shell)) * smoothstep(0.28, 0.45, qr);
    lay(o, vec3(0.02, 0.012, 0.038), shell_sh * (desktop ? 0.72 : 0.48) * fade_in * outer_fade);

    // Render Art-Deco Transformer Base Pedestal (behind globe edge)
    if (base_mask > 0.001) {
        float fins = 0.5 + 0.5 * sin(bp.y * 105.0);
        float cyl_shade = 1.0 - clamp(abs(bp.x) / max(base_w, 0.01), 0.0, 1.0);
        vec3 bakelite = vec3(0.08, 0.065, 0.10) * (0.62 + 0.48 * cyl_shade);
        vec3 copper = vec3(0.76, 0.44, 0.24) * (0.55 + 0.55 * cyl_shade);
        float fin_band = smoothstep(-0.14, -0.10, bp.y) * (1.0 - smoothstep(-0.04, -0.01, bp.y));
        vec3 base_col = mix(bakelite, copper, fin_band * (0.35 + 0.55 * fins));
        float trim_edge = cover(abs(d_base + 0.008) - max(0.007, px * 1.5));
        base_col = mix(base_col, vec3(0.90, 0.62, 0.40), trim_edge * 0.65);
        lay(o, base_col, base_mask * 0.97 * fade_in * outer_fade);
    }

    // Render Copper/Ceramic Capacitive Terminal Lugs around every slice
    if (lug_mask > 0.001) {
        float lug_ribs = 0.5 + 0.5 * sin(lug_p.y * 140.0);
        float lug_cyl = 1.0 - clamp(abs(lug_p.x) / 0.065, 0.0, 1.0);
        vec3 brass = vec3(0.74, 0.48, 0.30) * (0.52 + 0.58 * lug_cyl);
        vec3 ceramic = vec3(0.18, 0.15, 0.28) * (0.7 + 0.35 * lug_ribs);
        vec3 lug_col = mix(ceramic, brass, smoothstep(0.01, 0.045, lug_p.y));
        lug_col += mix(accent, corona, 0.65) * h * (0.45 + 0.35 * lug_cyl);
        lay(o, lug_col, lug_mask * 0.96 * fade_in * outer_fade);
    }

    // Spherical dark blown-glass chamber optics (1 backdrop call total)
    float globe_mask = cover(max(qr - globe_r, inner_r - qr));
    float dome_z = sqrt(max(1.0 - clamp(qr * qr / (globe_r * globe_r), 0.0, 0.995), 0.005));
    vec3 bg_glass = backdrop(p * (1.0 - 0.13 * dome_z), 0.16);

    // Subtle ionized noble-gas chamber mist (1 fbm call total)
    float gas = fbm(q * 3.2 + vec2(t_v * 0.22, -t_v * 0.18));

    // Evaluate branching electric-violet plasma arcs!
    vec3 arc_sum = vec3(0.0);
    float m_ang = t_ang(mouse);
    float m_active = mouse_bolt && (mouse_on > 0.5) ? 1.0 : 0.0;

    // 4 ambient wandering streamers (strictly plain literal N = 4 loop)
    for (int i = 0; i < 4; i++) {
        float fi = float(i);
        float drift = fi * (TAU * 0.25) + t_v * (0.38 + 0.11 * fi) + sin(t_v * 0.9 + fi * 2.1) * 0.42;
        arc_sum += eval_plasma_arc(q, drift, fi * 7.3 + 1.1, t_v * 1.15, 1.05, 0.72 * voltage);
    }

    // High-voltage primary mouse-tracking lightning bolt snapping directly toward cursor
    if (m_active > 0.5) {
        arc_sum += eval_plasma_arc(q, m_ang, 31.7, t_v * 1.55, 0.82, 1.38 * voltage);
        arc_sum += eval_plasma_arc(q, m_ang + 0.11 * sin(t_v * 6.0), 47.2, t_v * 1.85, 0.65, 0.68 * voltage);
    }

    // Picked-slice supercharged plasma conduits evaluated across all heated slices (no divider clipping!)
    float sl_step = TAU / max(count, 2.0);
    float turn_open = (1.0 - open) * 0.35;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float hi = max(heat(float(i)), 0.0);
        if (hi > 0.01) {
            float sa = float(i) * sl_step + turn_open;
            arc_sum += eval_plasma_arc(q, sa, float(i) * 5.7 + 19.3, t_v * 1.65, 0.72, 1.45 * hi * voltage);
        }
    }

    float arc_core = clamp(arc_sum.x, 0.0, 2.2);
    float arc_sheath = clamp(arc_sum.y, 0.0, 2.2);
    float arc_bloom = clamp(arc_sum.z, 0.0, 2.2);

    // Slice dividers: etched dark-glass calibration meridians adapting cleanly to count 2..12
    float div_ang = max(half_w - abs(s.angle), 0.0);
    float div_d = div_ang * max(qr, 0.35);
    float div_etch = 1.0 - smoothstep(0.002, 0.012, div_d);

    // Label readability zone around label_radius = 0.69
    float label_zone = exp(-sq((qr - 0.69) / 0.125));

    // Unpicked smoky obsidian-violet evacuated chamber (high contrast for bright text)
    vec3 chamber_dark = mix(glass_tint, glass_tint * 0.55 + bg_glass * 0.25, desktop ? 0.22 : 0.35);
    chamber_dark += accent * gas * 0.08 * (1.0 - 0.45 * label_zone);
    // Keep plasma luminous and vivid while moderating core white right over unpicked text
    vec3 plasma_col = accent * arc_sheath * 0.55 + vec3(0.94, 0.88, 1.0) * arc_core * (0.95 - 0.38 * label_zone) + corona * arc_bloom * 0.72;
    vec3 unpicked_col = chamber_dark + plasma_col * 0.78;

    // Picked slice: blazing ionized lavender-white discharge panel contrasting strongly with dark text_picked
    vec3 picked_field = mix(vec3(0.84, 0.78, 0.99), vec3(0.95, 0.93, 1.0), 0.42 + 0.35 * label_zone);
    picked_field = mix(picked_field, mix(accent, corona, 0.35), (1.0 - label_zone) * 0.38);
    picked_field -= accent * 0.18 * (1.0 - label_zone) * clamp(arc_sheath, 0.0, 1.0);
    picked_field += vec3(0.14, 0.12, 0.18) * clamp(arc_core, 0.0, 1.0) * (1.0 - 0.5 * label_zone);

    vec3 globe_col = mix(unpicked_col, picked_field, h);
    globe_col = mix(globe_col, mix(accent, corona, 0.5), div_etch * (0.28 + 0.52 * h));

    // Realistic curved blown-glass Fresnel rim & studio specular highlights
    float fresnel = pow(max(1.0 - dome_z, 0.0001), 3.2);
    float glass_wall = smoothstep(0.945, 0.995, qr) * (1.0 - smoothstep(0.995, 1.012, qr));
    vec2 glint_shift = mouse_on > 0.5 ? clamp(mouse * 0.12, vec2(-0.14), vec2(0.14)) : vec2(0.0);
    vec2 sp1 = (q - vec2(-0.46, 0.52) - glint_shift) * vec2(1.4, 2.2);
    float spec_arc1 = exp(-dot(sp1, sp1) * 5.2) * smoothstep(0.46, 0.88, qr) * (1.0 - smoothstep(0.90, 0.99, qr));
    vec2 sp2 = (q - vec2(0.56, -0.44) + glint_shift * 0.5) * vec2(1.9, 2.6);
    float spec_arc2 = exp(-dot(sp2, sp2) * 7.0) * smoothstep(0.50, 0.92, qr);

    globe_col += mix(vec3(0.66, 0.58, 0.98), vec3(0.92, 0.95, 1.0), 0.55) * (fresnel * 0.42 + glass_wall * 0.52) * glass_glint;
    globe_col += vec3(0.92, 0.94, 1.0) * (spec_arc1 * 0.46 + spec_arc2 * 0.24) * glass_glint * (1.0 - 0.55 * h);

    // Crisp outer glass bezel edge
    float rim_outline = cover(abs(qr - globe_r) - max(0.009, px * 1.8));
    globe_col = mix(globe_col, mix(accent, vec3(0.88, 0.84, 1.0), 0.52), rim_outline * 0.85);

    lay(o, globe_col, globe_mask * 0.95 * fade_in);

    // Additive ionized plasma bloom escaping through glass wall & terminal lugs
    o.rgb += (accent * arc_sheath * 0.22 + corona * arc_bloom * 0.42) * globe_mask * (1.0 - 0.65 * label_zone) * fade_in * outer_fade;
    float outer_corona_glow = (1.0 - smoothstep(0.98, 1.24, qr)) * smoothstep(0.88, 1.02, qr);
    o.rgb += mix(accent, corona, 0.55) * outer_corona_glow * (0.14 + 0.36 * h_pop + 0.25 * clamp(arc_bloom, 0.0, 1.0)) * voltage * fade_in * outer_fade;

    // Central High-Voltage Graphite Electrode (0.0..0.398) - solid dark sphere for crisp centre text
    float cen_mask = cover(qr - inner_r);
    float elec_z = sqrt(max(1.0 - clamp(qr * qr / (inner_r * inner_r), 0.0, 0.99), 0.01));
    vec3 elec_col = vec3(0.048, 0.032, 0.082) * (0.65 + 0.55 * elec_z);
    float elec_corona = exp(-sq((qr - 0.378) / 0.032));
    elec_col += mix(accent, corona, 0.48) * elec_corona * (0.45 + 0.25 * sin(t_v * 5.0 + qr * 20.0));
    lay(o, elec_col, cen_mask * 0.98 * fade_in);

    // Crackling corona insulator ring around central electrode
    float cen_rim = cover(abs(qr - inner_r) - max(0.009, px * 1.8));
    lay(o, mix(accent, vec3(0.94, 0.88, 1.0), 0.52), cen_rim * 0.94 * fade_in);
    o.rgb += mix(accent, corona, 0.45) * exp(-sq((qr - inner_r) / 0.032)) * 0.38 * voltage * fade_in * outer_fade;

    // Progress arc glowing as high-voltage ionized ring around the central electrode
    float prog = progress_arc(q, inner_r, 0.015);
    lay(o, mix(corona, vec3(1.0, 0.92, 1.0), 0.45), prog * fade_in);
    o.rgb += mix(accent, corona, 0.6) * prog * 0.62 * fade_in * outer_fade;

    return o;
}
