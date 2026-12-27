float safe_atan(float y, float x) {
    return (abs(x) + abs(y) < 0.00001) ? 0.0 : atan(y, x + 0.000001);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, s, -s, c);
}

float smin(float a, float b, float k) {
    float h = max(k - abs(a - b), 0.0) / max(k, 0.0001);
    return min(a, b) - h * h * k * 0.25;
}

float smax(float a, float b, float k) {
    return -smin(-a, -b, k);
}

float sd_box(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec2 uv = rot2(0.7854) * p * 14.0;
    float diag = sin(uv.x * 3.1416) * sin(uv.y * 3.1416);
    float grain = noise(p * 18.0);
    vec3 base = vec3(0.051, 0.063, 0.082);
    vec3 sheen = vec3(0.095, 0.112, 0.145) * (0.45 + 0.55 * smoothstep(0.0, 1.4, 1.35 - r));
    vec3 col = mix(base, sheen, 0.42 + 0.08 * diag + 0.06 * grain);
    float pit_glow = exp(-r * r * 1.4) * 0.05;
    col += accent * pit_glow * 0.28 + titanium * pit_glow * 0.18;
    return col;
}

float cockpit_sdf(vec2 q) {
    float r = length(q);
    float d_rim = r - 1.005;
    float d_flat = -q.y - 0.865;
    float d_body = smax(d_rim, d_flat, 0.115);

    vec2 vp = q - vec2(0.0, 0.905);
    float d_visor = sd_box(vp, vec2(0.51, 0.175), 0.075);
    d_body = smin(d_body, d_visor, 0.065);

    vec2 side = vec2(abs(q.x), q.y);
    float d_bolster_top = length((side - vec2(0.955, 0.24)) * vec2(1.25, 0.72)) - 0.145;
    float d_bolster_bot = length((side - vec2(0.935, -0.34)) * vec2(1.20, 0.68)) - 0.165;
    float d_grips = smin(d_bolster_top, d_bolster_bot, 0.12);
    d_body = smin(d_body, d_grips, 0.075);

    float d_thumb = length((side - vec2(1.065, 0.03)) * vec2(1.15, 0.85)) - 0.105;
    d_body = smax(d_body, -d_thumb, 0.055);
    return d_body;
}

vec3 carbon_twill(vec2 q, vec2 ldir, vec3 tint) {
    vec2 ruv = rot2(0.785398) * q * weave_scale;
    vec2 cell = floor(ruv);
    vec2 f = fract(ruv);
    float phase = mod(cell.x + cell.y, 4.0);
    float is_warp = step(phase, 1.5);

    float arch_u = sin(f.x * 3.14159);
    float arch_v = sin(f.y * 3.14159);
    float height = mix(arch_v, arch_u, is_warp);
    float strand_rib = mix(
        0.5 + 0.5 * sin(f.x * 31.4159),
        0.5 + 0.5 * sin(f.y * 31.4159),
        is_warp
    );

    vec2 grad_rot = mix(
        vec2(0.0, cos(f.y * 3.14159)),
        vec2(cos(f.x * 3.14159), 0.0),
        is_warp
    );
    vec2 g_world = rot2(-0.785398) * grad_rot;
    float aniso = clamp(dot(g_world, ldir) * 0.5 + 0.5, 0.0, 1.0);
    float tow_spec = pow(aniso, 3.0) * (0.45 + 0.55 * height);
    float seam = smoothstep(0.0, 0.14, min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y)));

    vec3 dark_tow = vec3(0.028, 0.032, 0.040) * (0.75 + 0.25 * tint);
    vec3 light_tow = vec3(0.115, 0.128, 0.152) * (0.7 + 0.3 * tint);
    vec3 col = mix(dark_tow, light_tow, 0.22 + 0.48 * height * seam + 0.12 * strand_rib);
    col += vec3(0.17, 0.19, 0.23) * tow_spec * seam;
    return col;
}

vec3 brushed_titanium(vec2 q, vec2 ldir) {
    float r = length(q);
    vec2 rad = q / max(r, 0.0001);
    float brush_ring = noise(rad * 6.5 + vec2(r * 88.0, -r * 42.0));
    float brush_fine = noise(rad * 18.0 + vec2(-r * 130.0, r * 130.0));
    float brush = brush_ring * 0.62 + brush_fine * 0.38;
    vec2 tang = vec2(-rad.y, rad.x);
    float spec_aniso = pow(max(1.0 - abs(dot(tang, ldir)), 0.0), 4.0);
    float spec_broad = clamp(dot(rad, ldir) * 0.5 + 0.5, 0.0, 1.0);

    vec3 base = titanium * (0.44 + 0.24 * brush + 0.18 * spec_broad);
    base += mix(titanium, vec3(1.0), 0.55) * spec_aniso * (0.28 + 0.24 * brush);
    return base;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return o;
    }

    float fade_open = smoothstep(0.0, 0.22, open);
    if (fade_open <= 0.001) {
        return o;
    }

    float sc = max(open, 0.001);
    float turn = (1.0 - open) * 0.35;
    vec2 q_unrot = p / sc;
    vec2 q = rot2(turn) * q_unrot;
    float qr = length(q);
    float ang = safe_atan(q.x, q.y);

    Slice s = slice_at(p, (1.0 - open) * 0.35);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);

    float any_heat = 0.0;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        any_heat = max(any_heat, clamp(heat(float(i)), 0.0, 1.0));
    }

    vec2 m_loc = rot2(turn) * (mouse / sc);
    vec2 light_src = mix(vec2(-0.55, 0.78), m_loc * 0.95, mouse_on * 0.72);
    vec2 ldir = (light_src - q) / max(length(light_src - q), 0.0001);

    float d_body = cockpit_sdf(q);
    float d_shadow = cockpit_sdf(q - vec2(0.0, -0.032));
    float shadow_a = (1.0 - smoothstep(-0.04, 0.24, d_shadow)) * 0.56 * fade_open;
    float edge_fade = 1.0 - smoothstep(1.25, 1.64, r_raw);
    lay(o, vec3(0.01, 0.012, 0.018), shadow_a * edge_fade);

    float body_mask = cover(d_body * sc) * fade_open;
    vec3 light_add = vec3(0.0);

    if (body_mask > 0.001) {
        vec2 eps = vec2(0.006, 0.0);
        vec2 grad_b = vec2(
            cockpit_sdf(q + eps.xy) - cockpit_sdf(q - eps.xy),
            cockpit_sdf(q + eps.yx) - cockpit_sdf(q - eps.yx)
        );
        vec2 n_edge = grad_b / max(length(grad_b), 0.0001);
        float bevel_w = 0.068;
        float rim_t = clamp(-d_body / bevel_w, 0.0, 1.0);
        float rim_slope = sqrt(max(1.0 - rim_t * rim_t, 0.0));
        vec3 n_surf = normalize(vec3(n_edge * rim_slope * 0.85, max(rim_t, 0.25)));
        vec3 l3 = normalize(vec3(ldir * 0.82, 0.72));
        float ndl = max(dot(n_surf, l3), 0.0);
        float spec_coat = pow(max(dot(reflect(-l3, n_surf), vec3(0.0, 0.0, 1.0)), 0.0), 28.0);

        vec3 deck = carbon_twill(q, ldir, vec3(0.92, 0.96, 1.05));
        deck *= (0.76 + 0.36 * ndl);
        deck += vec3(0.22, 0.26, 0.33) * spec_coat * (0.35 + 0.65 * rim_slope);

        float outer_lip = 1.0 - smoothstep(0.012, 0.040, -d_body);
        vec3 ti_lip = brushed_titanium(q, ldir) * (0.65 + 0.55 * ndl);
        deck = mix(deck, ti_lip, outer_lip * 0.82);

        if (suede) {
            float grip_zone = smoothstep(0.76, 0.88, abs(q.x))
                * smoothstep(-0.62, -0.44, q.y)
                * (1.0 - smoothstep(0.32, 0.50, q.y))
                * smoothstep(0.014, 0.042, -d_body);
            if (grip_zone > 0.001) {
                vec2 puv = q * 46.0;
                float perf = length(fract(puv) - vec2(0.5));
                float hole = 1.0 - smoothstep(0.14, 0.24, perf);
                float suede = noise(q * 65.0) * 0.55 + noise(q * 130.0) * 0.45;
                vec3 alc = vec3(0.042, 0.045, 0.052) * (0.78 + 0.44 * suede);
                alc *= (1.0 - 0.55 * hole);
                float stitch_d = abs(abs(q.x) - 0.845 - 0.025 * cos(q.y * 4.0));
                float dash = step(0.45, fract(q.y * 22.0));
                float stitch = (1.0 - smoothstep(0.004, 0.011, stitch_d)) * dash * grip_zone;
                alc = mix(alc, accent * 1.15, stitch * 0.9);
                deck = mix(deck, alc, grip_zone * 0.94);
            }
        }

        float slice_band = smoothstep(0.435, 0.455, qr) * (1.0 - smoothstep(0.845, 0.875, qr));
        float pad_inner = smoothstep(0.055, 0.095, -d_body);
        float pad_mask = slice_band * pad_inner;

        float dist_div_ang = max(0.5 * s.width - abs(s.angle), 0.0);
        float dist_div_arc = dist_div_ang * qr;
        float spoke_rib = (1.0 - smoothstep(0.008, 0.022, dist_div_arc)) * slice_band;
        float spoke_groove = (1.0 - smoothstep(0.001, 0.007, dist_div_arc)) * slice_band;

        float pad_margin = smoothstep(0.018, 0.036, dist_div_arc) * pad_mask;
        vec3 picked_plate = mix(vec3(0.91, 0.935, 0.97), accent, 0.17);
        float ghost_weave = dot(carbon_twill(q, ldir, vec3(1.0)), vec3(0.333));
        picked_plate *= (0.93 + 0.14 * ghost_weave + 0.08 * ndl);

        float pad_edge_bar = pad_margin
            * smoothstep(0.795, 0.822, qr)
            * (1.0 - smoothstep(0.838, 0.858, qr));
        vec3 pad_col = mix(deck, picked_plate, h * pad_margin * 0.96);
        pad_col = mix(pad_col, mix(accent, vec3(1.0, 0.92, 0.88), 0.25), pad_edge_bar * (0.22 + 0.78 * h));
        deck = pad_col;

        vec3 ti_spoke = brushed_titanium(q, ldir) * (0.72 + 0.38 * ndl);
        deck = mix(deck, ti_spoke, spoke_rib * 0.92);
        deck = mix(deck, vec3(0.012, 0.015, 0.020), spoke_groove * 0.88);

        float y_spoke_l = 1.0 - smoothstep(0.032, 0.068, abs(ang + 1.05) * qr);
        float y_spoke_r = 1.0 - smoothstep(0.032, 0.068, abs(ang - 1.05) * qr);
        float y_spoke_b = 1.0 - smoothstep(0.045, 0.088, abs(q.x)) * step(q.y, -0.42);
        float strut = max(max(y_spoke_l, y_spoke_r), y_spoke_b)
            * smoothstep(0.41, 0.44, qr)
            * (1.0 - smoothstep(0.46, 0.52, qr));
        deck = mix(deck, ti_spoke * 1.08, strut * 0.85);

        float bolt_r = abs(qr - 0.452);
        float bolt_d = length(vec2(dist_div_arc, bolt_r));
        float bolt_head = 1.0 - smoothstep(0.015, 0.022, bolt_d);
        float bolt_hex = 1.0 - smoothstep(0.005, 0.009, bolt_d);
        deck = mix(deck, ti_spoke * 1.25, bolt_head * 0.92);
        deck = mix(deck, vec3(0.02, 0.025, 0.032), bolt_hex * 0.85);

        float visor_well = 1.0 - smoothstep(-0.008, 0.012, sd_box(q - vec2(0.0, 0.962), vec2(0.42, 0.048), 0.024));
        float rev_arc = smoothstep(0.885, 0.896, qr)
            * (1.0 - smoothstep(0.930, 0.942, qr))
            * (1.0 - smoothstep(1.98, 2.08, abs(ang)))
            * step(-0.74, q.y)
            * (1.0 - visor_well);
        float rev_u = clamp((ang + 2.02) / 4.04, 0.0, 1.0);
        float tick_phase = fract(rev_u * 36.0);
        float tick_mark = smoothstep(0.18, 0.28, tick_phase) * (1.0 - smoothstep(0.72, 0.82, tick_phase));
        float idle_rpm = 0.44 + 0.08 * sin(time * 2.4) + 0.04 * sin(time * 6.3);
        float live_rpm = clamp(mix(idle_rpm, 0.86 + 0.07 * sin(time * 9.0), any_heat) + progress * 0.35, 0.0, 1.0);
        float rev_lit = step(rev_u, live_rpm);
        float is_redzone = smoothstep(0.74, 0.78, rev_u);

        vec3 rev_off_col = mix(vec3(0.10, 0.12, 0.15), redline * 0.24, is_redzone);
        vec3 rev_on_col = mix(
            mix(vec3(0.18, 0.88, 0.45), vec3(1.0, 0.72, 0.12), smoothstep(0.35, 0.70, rev_u)),
            redline * 1.25,
            is_redzone
        );
        deck = mix(deck, vec3(0.02, 0.025, 0.032), rev_arc * 0.88);
        deck = mix(deck, mix(rev_off_col, rev_on_col, rev_lit), rev_arc * tick_mark * 0.92);
        light_add += rev_on_col * rev_arc * tick_mark * rev_lit * 0.42 * led_boost * body_mask;

        deck = mix(deck, vec3(0.016, 0.018, 0.024), visor_well * 0.95);

        float strobe = 0.65 + 0.35 * sin(time * 24.0);
        for (int i = 0; i < 15; i++) {
            float fi = float(i);
            float t_led = fi / 14.0;
            float lx = mix(-0.365, 0.365, t_led);
            float ly = 0.966 - 0.032 * (t_led - 0.5) * (t_led - 0.5) * 4.0;
            vec2 lp = q - vec2(lx, ly);
            float d_led = sd_box(lp, vec2(0.016, 0.022), 0.005);
            float led_core = 1.0 - smoothstep(-0.002, 0.005, d_led);
            float led_halo = exp(-max(d_led, 0.0) * 34.0);

            vec3 diode_col = vec3(0.10, 0.95, 0.42);
            if (i >= 5 && i < 10) {
                diode_col = vec3(1.0, 0.68, 0.10);
            } else if (i >= 10) {
                diode_col = redline * 1.15;
            }
            float lit = smoothstep(t_led - 0.04, t_led + 0.02, live_rpm);
            float peak_flash = (live_rpm > 0.90) ? strobe : 1.0;
            float intensity = lit * peak_flash * led_boost;
            deck = mix(deck, mix(vec3(0.06, 0.07, 0.09), diode_col * 1.25, lit), led_core * 0.95);
            light_add += diode_col * (led_core * 0.55 + led_halo * 0.34) * intensity * body_mask;
        }

        float collar = smoothstep(0.392, 0.408, qr) * (1.0 - smoothstep(0.436, 0.452, qr));
        vec3 ti_collar = brushed_titanium(q, ldir) * (0.85 + 0.45 * ndl);
        deck = mix(deck, ti_collar, collar * 0.96);

        float hub_mask = 1.0 - smoothstep(0.396, 0.412, qr);
        if (hub_mask > 0.001) {
            float scan = 0.5 + 0.5 * sin(q.y * 145.0);
            float grid_x = 1.0 - smoothstep(0.0, 0.02, abs(fract(q.x * 10.0) - 0.5));
            vec3 oled = vec3(0.030, 0.038, 0.052) * (0.90 + 0.10 * scan);
            oled += vec3(0.015, 0.025, 0.038) * grid_x * 0.35;
            oled += vec3(0.05, 0.06, 0.08) * smoothstep(0.18, 0.40, qr) * 0.4;
            deck = mix(deck, oled, hub_mask);
        }

        float rim_glint = (1.0 - smoothstep(0.002, 0.014, abs(d_body + 0.014))) * (0.35 + 0.65 * ndl);
        deck += mix(titanium, vec3(1.0), 0.6) * rim_glint * 0.45;

        lay(o, deck, body_mask * (desktop ? 0.996 : 0.99));

        light_add += accent * pad_edge_bar * (0.25 + 0.85 * hp) * led_boost * body_mask;
    }

    float track_ring = smoothstep(0.404, 0.412, qr) * (1.0 - smoothstep(0.424, 0.432, qr)) * fade_open;
    lay(o, vec3(0.018, 0.022, 0.030), track_ring * 0.82);

    float prog = progress_arc(p, 0.418 * sc, 0.012 * sc) * fade_open;
    if (prog > 0.001) {
        vec3 pcol = mix(accent, redline, progress) * 1.15;
        lay(o, mix(pcol, vec3(1.0, 0.95, 0.9), 0.25), prog);
        light_add += pcol * prog * 0.65 * led_boost;
    }

    o.rgb += light_add * edge_fade * fade_open;
    return o;
}
