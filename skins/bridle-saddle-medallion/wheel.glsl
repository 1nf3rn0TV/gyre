float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 0.0001) ? 0.0001 : x);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

float leather_grain(vec2 q) {
    float n1 = noise(q * 26.0);
    float n2 = noise(q * 58.0 + vec2(7.3, 13.1));
    float pore = smoothstep(0.62, 0.92, n2);
    return (n1 - 0.5) * 0.065 - pore * 0.028;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.090, 0.051, 0.031);
    float lamp = exp(-sq(length(p - vec2(-0.22, 0.30))) * 0.65);
    vec3 col = base * (0.76 + 0.42 * lamp);
    if (grain_on) {
        float g = leather_grain(p * 1.4);
        col += vec3(0.035, 0.022, 0.014) * g * 2.4;
    }
    float vig = 1.0 - smoothstep(0.35, 1.85, r) * 0.28;
    return clamp(col * vig, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float appear = smoothstep(0.0, 0.14, open);
    if (appear <= 0.0001) {
        return o;
    }
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float px = 1.0 / max(radius, 1.0);

    float turn = (1.0 - open) * 0.4363;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float d_div = max(half_w - abs(s.angle), 0.0) * r;
    float edge_taper = smoothstep(0.007, 0.024, d_div);
    float heat_s = clamp(s.heat, 0.0, 1.0);

    vec2 q = rot2(-turn) * p;
    vec2 rdir = p / max(r, 0.0001);
    vec2 light_dir = normalize(vec2(-0.52, 0.78));
    float key_l = dot(rdir, light_dir);

    float r_out = 1.004;
    float r_hub = 0.424;

    // Soft grounded desk shadow (visible cleanly over both dark and light desktops)
    vec2 sp = p - vec2(0.022, -0.034);
    float sr = length(sp);
    float sh_alpha = (1.0 - smoothstep(0.92, 1.24, sr)) * 0.46 * fade_out * appear;
    lay(o, vec3(0.03, 0.015, 0.008), sh_alpha);

    // Subtle outer rim separation halo on dark desktops
    float rim_sep = (1.0 - smoothstep(r_out - 0.004, r_out + 0.010, r)) * smoothstep(r_out - 0.022, r_out, r);
    lay(o, vec3(0.28, 0.16, 0.09), rim_sep * 0.35 * fade_out * appear);

    // Main vegetable-tanned bridle leather body
    float body_mask = cover(r - r_out);
    if (body_mask > 0.0001) {
        float g_val = grain_on ? leather_grain(q) : 0.0;
        float patina = (fbm(q * 2.2 + vec2(3.1, 1.7)) - 0.5) * 0.14;

        // Subtle tallow dome sheen from upper-left studio light
        float tallow_grad = clamp(0.5 + 0.5 * dot(p, light_dir), 0.0, 1.0);
        float dome_spec = pow(max(1.0 - length(p - vec2(-0.34, 0.46)) * 0.72, 0.0), 2.6) * 0.16;

        // Unpicked dark cognac-espresso bridle hide
        vec3 hide = leather_col * (0.84 + 0.24 * tallow_grad + patina * 0.65);
        hide += vec3(0.14, 0.08, 0.04) * dome_spec;
        hide += vec3(0.22, 0.13, 0.07) * g_val;

        // Calm darkening across label track for effortless contrast
        float track_calm = exp(-sq((r - 0.705) / 0.135));
        hide *= mix(1.0, 0.90, track_calm);

        // Picked panel: warm sunlit saddle-tan pull-up hide, tapered cleanly inside creases
        float panel_zone = smoothstep(r_hub + 0.016, r_hub + 0.034, r) * (1.0 - smoothstep(0.858, 0.876, r));
        float pick_amt = heat_s * edge_taper * panel_zone;

        vec3 tan_hi = mix(accent, vec3(0.96, 0.78, 0.52), 0.18);
        vec3 tan_lo = accent * vec3(0.84, 0.72, 0.60);
        float sun_sweep = clamp(0.55 + 0.45 * dot(p, light_dir) + 0.10 * (1.0 - u * u), 0.0, 1.0);
        vec3 picked_hide = mix(tan_lo, tan_hi, sun_sweep);
        picked_hide += vec3(0.10, 0.07, 0.03) * g_val * 0.7;
        picked_hide += vec3(0.14, 0.10, 0.05) * pow(max(1.0 - u * u, 0.0), 2.0) * 0.18;

        vec3 col = mix(hide, picked_hide, pick_amt);

        // Blind-tooled hot-creased radial panel dividers (symmetric, count-adaptive 2..12)
        float div_band = smoothstep(r_hub + 0.010, r_hub + 0.024, r) * (1.0 - smoothstep(0.862, 0.878, r));
        float crease_core = (1.0 - smoothstep(0.0025, 0.0085, d_div)) * div_band;
        float crease_shoulder = smoothstep(0.006, 0.012, d_div) * (1.0 - smoothstep(0.012, 0.022, d_div)) * div_band;
        col = mix(col, leather_col * 0.24, crease_core * 0.88);
        col += vec3(0.16, 0.10, 0.05) * crease_shoulder * (0.28 + 0.25 * max(key_l, 0.0));

        // Parallel blind-tooled perimeter edge crease (r = 0.946) and stitch channel (r = 0.910)
        float d_outer_crease = abs(r - 0.946);
        float outer_crease = 1.0 - smoothstep(0.002, 0.0075, d_outer_crease);
        col = mix(col, leather_col * 0.22, outer_crease * 0.82);
        float outer_crease_hi = smoothstep(0.004, 0.009, d_outer_crease) * (1.0 - smoothstep(0.009, 0.016, d_outer_crease));
        col += vec3(0.18, 0.11, 0.06) * outer_crease_hi * 0.24;

        float d_trench = abs(r - 0.910);
        float trench = 1.0 - smoothstep(0.006, 0.018, d_trench);
        col *= mix(1.0, 0.72, trench * clamp(stitch_depth, 0.0, 1.5) * 0.65);

        // Inner collar recess near hub
        float inner_groove = 1.0 - smoothstep(0.003, 0.011, abs(r - (r_hub + 0.012)));
        col = mix(col, leather_col * 0.26, inner_groove * 0.72);

        // Dark burnished beeswaxed perimeter edge (r = 0.964..1.004)
        float edge_t = smoothstep(0.958, 0.974, r);
        float edge_arch = clamp((r - 0.966) / max(r_out - 0.966, 0.001), 0.0, 1.0);
        float wax_dome = sin(edge_arch * 3.14159265);
        vec3 burnish = leather_col * vec3(0.36, 0.28, 0.24);
        float wax_spec = pow(max(0.55 + 0.45 * key_l, 0.0), 5.0) * pow(max(wax_dome, 0.0), 1.6);
        burnish += vec3(0.42, 0.28, 0.16) * wax_spec * 0.75;
        burnish *= mix(0.62, 1.0, (1.0 - smoothstep(0.990, 1.004, r)) * 0.6 + 0.4);
        col = mix(col, burnish, edge_t);

        // Subtle sunlit brass index pip on picked panel (tapered well inside slice)
        vec2 pip_off = vec2(s.angle * r, r - 0.846);
        float d_pip = length(pip_off) - 0.010;
        float pip_m = cover(d_pip) * heat_s * edge_taper;
        vec3 brass_pip = mix(vec3(0.56, 0.36, 0.14), vec3(0.96, 0.84, 0.56), clamp(0.55 + 0.45 * key_l, 0.0, 1.0));
        col = mix(col, brass_pip, pip_m * 0.92);

        // Crisp slanted French saddle-stitch ring (60 exact integer stitches -> zero seam)
        if (stitch_depth > 0.01 && r > 0.875 && r < 0.945) {
            float a_cw = safe_atan(p.x, p.y) - turn;
            float n_st = 60.0;
            float ph = a_cw * n_st / TAU;
            float u_st = fract(ph) - 0.5;
            float cell_w = TAU * 0.910 / n_st;

            float sx = u_st * cell_w;
            float sy = r - 0.910;
            // Classic 24-degree pricking-iron saddle-stitch slant
            vec2 st = vec2(sx * 0.9135 - sy * 0.4067, sx * 0.4067 + sy * 0.9135);

            // Diamond awl needle perforations tucked at each stitch end
            vec2 awl_p = vec2(abs(st.x) - 0.026, st.y);
            float d_awl = length(vec2(awl_p.x * 0.9, awl_p.y * 1.45)) - 0.0085;
            float awl_m = (1.0 - smoothstep(-px * 1.5, px * 2.5, d_awl)) * clamp(stitch_depth, 0.0, 1.5);
            col = mix(col, vec3(0.05, 0.022, 0.010), clamp(awl_m * 0.88, 0.0, 0.95));

            // Plump waxed linen stitch capsule
            float st_half = 0.0245;
            float st_rad = 0.0074;
            float d_th = length(vec2(max(abs(st.x) - st_half, 0.0), st.y)) - st_rad;

            // Soft contact shadow directly under thread
            float d_th_sh = length(vec2(max(abs(st.x - 0.002) - st_half, 0.0), st.y + 0.0032)) - st_rad * 1.18;
            float th_sh = (1.0 - smoothstep(-px, px * 3.0, d_th_sh)) * 0.55 * clamp(stitch_depth, 0.0, 1.5);
            col *= (1.0 - th_sh * 0.65);

            float th_m = cover(d_th) * clamp(stitch_depth, 0.0, 1.0);
            if (th_m > 0.0001) {
                float cross_prof = sqrt(max(1.0 - sq(clamp(st.y / st_rad, -1.0, 1.0)), 0.0));
                float end_tuck = 1.0 - smoothstep(st_half * 0.45, st_half + st_rad, abs(st.x));
                float twist_rib = 0.93 + 0.07 * sin(st.x * 240.0 + st.y * 140.0);
                vec3 th_col = thread_col * (0.64 + 0.44 * cross_prof * (0.78 + 0.22 * end_tuck)) * twist_rib;
                th_col += vec3(0.14, 0.11, 0.07) * pow(max(cross_prof, 0.0), 3.0) * (0.55 + 0.45 * max(key_l, 0.0));
                col = mix(col, clamp(th_col, 0.0, 1.0), th_m);
            }
        }

        lay(o, clamp(col, 0.0, 1.0), body_mask * appear);
    }

    // Raised brushed-brass saddle collar bezel between slices and central medallion
    float d_brass = abs(r - r_hub) - 0.0085;
    float brass_m = cover(d_brass);
    if (brass_m > 0.0001) {
        float bt = clamp((r - (r_hub - 0.0085)) / 0.017, 0.0, 1.0);
        float b_arch = sin(bt * 3.14159265);
        float aniso = 0.60 + 0.40 * pow(max(0.5 + 0.5 * key_l, 0.0), 2.2);
        vec3 brass_base = mix(vec3(0.42, 0.29, 0.13), vec3(0.88, 0.72, 0.44), aniso * (0.55 + 0.45 * b_arch));
        lay(o, brass_base, brass_m * appear);
    }

    // Serene central bridle leather medallion (r = 0.0..0.416, completely clean for text_center)
    float hub_mask = cover(r - (r_hub - 0.007));
    if (hub_mask > 0.0001) {
        float g_hub = grain_on ? leather_grain(q * 1.1) : 0.0;
        float hub_dome = sqrt(max(1.0 - sq(clamp(r / max(r_hub, 0.001), 0.0, 1.0)) * 0.55, 0.0));
        float hub_l = clamp(0.5 + 0.5 * dot(p * 1.8, light_dir), 0.0, 1.0);

        vec3 hub_col = leather_col * vec3(0.56, 0.52, 0.50) * (0.80 + 0.28 * hub_dome * (0.72 + 0.28 * hub_l));
        hub_col += vec3(0.10, 0.06, 0.03) * g_hub * 0.7;

        // Subtle blind-tooled single perimeter ring at r = 0.394 (keeps 0.0..0.38 spotless)
        float hub_ring = 1.0 - smoothstep(0.0025, 0.0075, abs(r - 0.394));
        hub_col = mix(hub_col, leather_col * 0.18, hub_ring * 0.72);
        float hub_ring_hi = 1.0 - smoothstep(0.002, 0.006, abs(r - 0.386));
        hub_col += vec3(0.14, 0.08, 0.04) * hub_ring_hi * 0.22;

        // Subtle warm pulse on active progress
        float pulse = 0.5 + 0.5 * sin(time * speed * 2.2);
        hub_col += accent * (0.04 * progress * (0.7 + 0.3 * pulse));

        lay(o, clamp(hub_col, 0.0, 1.0), hub_mask * appear);
    }

    // Integrated burnished-gold progress arc along the saddle brass collar
    float arc = progress_arc(p, r_hub, 0.0135);
    if (arc > 0.0001) {
        vec3 arc_col = mix(accent, vec3(1.0, 0.92, 0.72), 0.45);
        lay(o, arc_col, arc * appear);
        o.rgb += arc_col * (arc * 0.20 * appear * fade_out);
    }

    return o;
}
