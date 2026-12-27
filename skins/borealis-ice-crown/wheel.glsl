float sq(float x) {
    return x * x;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 sky_lo = vec3(0.022, 0.052, 0.098);
    vec3 sky_hi = vec3(0.036, 0.044, 0.095);
    vec3 col = mix(sky_lo, sky_hi, clamp(p.y * 0.45 + 0.5, 0.0, 1.0));

    float w = sin(p.x * 2.4 + time * 0.35 + noise(p * 1.8) * 2.6);
    float band = exp(-sq((p.y - 0.18 * w) / 0.45));
    col += mix(accent, aurora_hi, clamp(p.y * 0.5 + 0.45, 0.0, 1.0)) * band * 0.14 * (1.0 - smoothstep(0.4, 2.0, r));

    vec2 sg = p * 22.0;
    vec2 sid = floor(sg);
    vec2 sf = fract(sg) - 0.5;
    float sh = hash(sid + vec2(4.7, 19.3));
    if (sh > 0.86) {
        float sd = length(sf);
        float tw = 0.55 + 0.45 * sin(time * 2.0 + sh * 50.0);
        col += vec3(0.80, 0.94, 1.0) * (1.0 - smoothstep(0.0, 0.10, sd)) * tw * 0.55;
    }
    return col;
}

float b_ang(vec2 v) {
    float l = length(v);
    vec2 q = l < 0.0001 ? vec2(0.0, 1.0) : v;
    return atan(q.x, q.y + 0.000001);
}

float crystal_profile(float u, float id, float h_pop, float slen) {
    // u in [0, 1]: 0 is slice center, 1 is slice divider
    float t_div = clamp((u - 0.72) / 0.28, 0.0, 1.0);
    float div_needle = (t_div > 0.0 ? pow(t_div, 1.65) : 0.0) * 0.255 * slen;
    float mid_dist = abs(u - 0.52);
    float t_mid = clamp(1.0 - mid_dist / 0.19, 0.0, 1.0);
    float mid_needle = (t_mid > 0.0 ? pow(t_mid, 1.55) : 0.0) * (0.115 + 0.035 * hash(vec2(id, 3.7))) * slen;
    float t_cen = clamp(1.0 - u / 0.24, 0.0, 1.0);
    float cen_needle = t_cen * sqrt(t_cen) * (0.068 + 0.135 * h_pop) * slen;
    float micro_tooth = abs(fract(u * 4.0) - 0.5) * 0.028 * slen;
    return 0.975 + max(max(div_needle, mid_needle), cen_needle) + micro_tooth;
}

float snow_layer(vec2 p, float scale, float t_fall, float seed) {
    vec2 uv = p * scale;
    uv.y += t_fall;
    uv.x += sin(uv.y * 0.55 + seed) * 0.42;
    vec2 id = floor(uv);
    vec2 f = fract(uv) - 0.5;
    float h = hash(id + vec2(seed, seed * 1.7));
    if (h < 0.72) {
        return 0.0;
    }
    vec2 off = vec2(hash(id + vec2(9.1, 2.3)), hash(id + vec2(3.4, 14.8))) - 0.5;
    vec2 d = f - off * 0.58;
    float r = length(d);
    float flake = 1.0 - smoothstep(0.015, 0.095, r);
    float glint = 0.65 + 0.35 * sin(time * 3.2 + h * 45.0);
    return flake * glint;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float fade_in = smoothstep(0.0, 0.25, open);
    float outer_fade = 1.0 - smoothstep(1.26, 1.64, r);
    float sc = mix(0.42, 1.0, open);
    vec2 q = p / max(sc, 0.001);
    float qr = length(q);
    float ang = b_ang(q);

    Slice s = slice_at(p, (1.0 - open) * 0.42);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float sign_u = s.angle >= 0.0 ? 1.0 : -1.0;

    // Faceted icicle crown outer silhouette
    float rim_r = crystal_profile(u, s.id, h_pop, spire_length);
    float eps_u = 0.02;
    float u_hi = min(u + eps_u, 1.0);
    float u_lo = max(u - eps_u, 0.0);
    float rim_r_hi = crystal_profile(u_hi, s.id, h_pop, spire_length);
    float rim_r_lo = crystal_profile(u_lo, s.id, h_pop, spire_length);
    float facet_slope = (rim_r_hi - rim_r_lo) * (0.04 / max(u_hi - u_lo, 0.001)) * sign_u;

    float dome_r = 0.925;
    float inner_r = 0.405;

    float d_crown = qr - rim_r;
    float dome_mask = cover(max(qr - dome_r, inner_r - qr));
    float bezel_mask = cover(max(d_crown, dome_r - 0.015 - qr));

    // Soft glacial drop-shadow halo behind the jagged ice crown (ensures visibility on white desktops!)
    float crown_shadow = (1.0 - smoothstep(0.0, 0.14, d_crown)) * smoothstep(0.32, 0.46, qr);
    lay(o, vec3(0.018, 0.042, 0.082), crown_shadow * (desktop ? 0.65 : 0.42) * fade_in * outer_fade);

    // Refracted arctic glass backdrop inside crystal bezel (1 backdrop call total)
    vec2 rdir = p / max(r, 0.0001);
    vec2 rtang = vec2(-rdir.y, rdir.x);
    vec2 crystal_n = normalize(rdir + rtang * clamp(facet_slope * 3.8, -1.8, 1.8));
    vec3 bg_refr = backdrop(p + crystal_n * 0.042, 0.22);

    // Arctic moonlight direction (tracks mouse subtly)
    vec2 light_dir = normalize(vec2(-0.55, 0.84));
    if (mouse_on > 0.5 && length(mouse) > 0.05) {
        light_dir = normalize(mix(light_dir, normalize(mouse), 0.62));
    }

    // Multi-layered undulating emerald/violet/magenta silk aurora curtains (2 fbm calls total)
    float t_aur = time * speed * (0.45 + 0.55 * curtain_flow);
    vec2 m_pull = mouse_on > 0.5 ? (mouse - q) * 0.24 * exp(-length(mouse - q) * 1.4) : vec2(0.0);
    vec2 aq = q + m_pull;

    float f1 = fbm(vec2(aq.x * 2.1 * curtain_flow + t_aur * 0.28, aq.y * 1.6 - t_aur * 0.14));
    float f2 = fbm(vec2(aq.x * 4.4 - t_aur * 0.35 + f1 * 1.3, aq.y * 2.8 + t_aur * 0.18));

    // Vertical geomagnetic curtain striations + 3 folded silk waves
    float ray_phase = aq.x * (16.0 + 10.0 * curtain_flow) + f1 * 5.4 + sin(aq.y * 3.5 + t_aur * 0.9) * 1.8;
    float rays = 0.42 + 0.58 * sq(0.5 + 0.5 * sin(ray_phase));

    float fold1 = aq.y + 0.26 * sin(aq.x * 2.7 + t_aur * 0.72 + f1 * 2.4) + 0.14;
    float fold2 = aq.y - 0.22 * cos(aq.x * 3.5 - t_aur * 0.58 + f2 * 2.0) - 0.18;
    float fold3 = (aq.y * 0.8 + aq.x * 0.45) + 0.20 * sin(aq.x * 4.2 + t_aur * 0.95 + f1 * 1.8);

    float c1 = exp(-sq(fold1 / 0.24)) * smoothstep(-0.28, 0.22, fold1 + 0.24);
    float c2 = exp(-sq(fold2 / 0.22)) * smoothstep(-0.24, 0.20, fold2 + 0.22);
    float c3 = exp(-sq(fold3 / 0.18));

    vec3 magenta_silk = mix(aurora_hi, vec3(1.0, 0.32, 0.74), 0.55);
    vec3 col_c1 = mix(accent, aurora_hi, smoothstep(-0.18, 0.26, fold1));
    vec3 col_c2 = mix(mix(accent, ice_tint, 0.45), magenta_silk, smoothstep(-0.16, 0.24, fold2));
    vec3 col_c3 = mix(aurora_hi, magenta_silk, clamp(f2, 0.0, 1.0));

    vec3 aurora_light = (col_c1 * c1 * 0.95 + col_c2 * c2 * 0.82 + col_c3 * c3 * 0.55) * rays;

    // Subtle deep polar stars inside the sky dome
    vec2 ds = q * 16.0;
    vec2 dsid = floor(ds);
    vec2 dsf = fract(ds) - 0.5;
    float dsh = hash(dsid + vec2(17.2, 8.6));
    float dome_star = dsh > 0.85 ? (1.0 - smoothstep(0.0, 0.11, length(dsf))) * (0.45 + 0.55 * sin(time * 2.5 + dsh * 30.0)) : 0.0;

    // Unpicked polar sky dome: rich deep arctic midnight with luminous silk aurora ribbons
    // Gently moderate luminance right behind label_radius = 0.70 so white ice text stays >10:1 contrast
    float label_band = exp(-sq((qr - 0.70) / 0.125));
    vec3 sky_base = mix(vec3(0.024, 0.062, 0.122), vec3(0.042, 0.048, 0.125), smoothstep(0.40, 0.94, qr));
    vec3 unpicked_dome = sky_base + aurora_light * (0.58 - 0.24 * label_band) + vec3(0.82, 0.95, 1.0) * dome_star * 0.38;

    // Picked slice: bright glacial aurora-crystal burst contrasting strongly with dark text_picked
    vec3 picked_dome = mix(ice_tint, vec3(0.90, 1.0, 0.98), 0.56);
    picked_dome = mix(picked_dome, mix(accent, vec3(0.92, 1.0, 0.96), 0.55), 0.35 + 0.25 * rays * c1);
    float frost_vein = sq(sq(0.5 + 0.5 * sin(qr * 34.0 + abs(s.angle) * 26.0 + f2 * 3.5)));
    picked_dome += vec3(0.10, 0.14, 0.16) * frost_vein * (1.0 - 0.45 * label_band);

    // Slice dividers: crystalline frosted glass seams adapting to any count 2..12
    float div_ang = max(half_w - abs(s.angle), 0.0);
    float div_d = div_ang * max(qr, 0.35);
    float div_frost = 1.0 - smoothstep(0.002, 0.015, div_d);
    float div_core = 1.0 - smoothstep(0.001, 0.006, div_d);

    vec3 dome_final = mix(unpicked_dome, picked_dome, h);
    dome_final = mix(dome_final, mix(ice_tint * 0.55, vec3(0.88, 0.98, 1.0), 0.45 + 0.45 * h), div_frost * 0.65);
    dome_final += vec3(0.85, 0.97, 1.0) * div_core * (0.35 + 0.45 * h);

    // Subtle dome curvature Fresnel rim
    float dome_rim = exp(-sq((qr - (dome_r - 0.015)) / 0.025));
    dome_final += mix(ice_tint, accent, 0.45) * dome_rim * (0.30 + 0.35 * h);

    lay(o, dome_final, dome_mask * 0.96 * fade_in);

    // Faceted Crystalline Icicle Crown Bezel (r = 0.91 .. rim_r)
    float facet_lit = clamp(dot(crystal_n, light_dir) * 0.55 + 0.45, 0.0, 1.0);
    float facet_spec = pow(max(dot(crystal_n, normalize(light_dir + vec2(0.0, 0.35))), 0.0001), 10.0);
    float ridge_line = 1.0 - smoothstep(0.004, 0.026, abs(u - 0.52) * 0.45);
    float tip_glint = smoothstep(0.95, rim_r, qr);

    vec3 ice_dark = vec3(0.08, 0.20, 0.34);
    vec3 ice_mid = mix(ice_tint * 0.62, bg_refr * 0.55 + ice_tint * 0.45, desktop ? 0.38 : 0.55);
    vec3 crystal_col = mix(ice_dark, ice_mid, facet_lit);
    crystal_col = mix(crystal_col, mix(accent, aurora_hi, 0.42), (0.18 + 0.45 * h) * tip_glint);
    crystal_col += vec3(0.88, 0.97, 1.0) * (facet_spec * 0.72 + ridge_line * 0.22);
    // Crisp dark glacial bevel edge so translucent needles stay razor-clear against pure white desktop
    float outer_edge_line = cover(abs(d_crown + 0.006) - max(0.007, px * 1.6));
    crystal_col = mix(crystal_col, mix(vec3(0.14, 0.36, 0.52), vec3(0.92, 0.99, 1.0), facet_lit), outer_edge_line * 0.72);

    lay(o, crystal_col, bezel_mask * 0.93 * fade_in);

    // Sharp frosted inner collar border between aurora dome and icicle crown
    float collar_line = cover(abs(qr - dome_r) - max(0.009, px * 1.8));
    lay(o, mix(ice_tint, vec3(0.94, 0.99, 1.0), 0.55 + 0.3 * facet_lit), collar_line * 0.88 * fade_in);

    // Center Polar Sky Medallion (0.0..0.405) - solid dark backing for crisp centre text
    float cen_mask = cover(qr - inner_r);
    float cen_ring_glow = exp(-sq((qr - 0.375) / 0.045));
    float hex_star = pow(max(abs(cos(ang * 3.0)), 0.0001), 16.0) * (1.0 - smoothstep(0.08, 0.36, qr));
    vec3 cen_col = vec3(0.022, 0.056, 0.112) + mix(accent, ice_tint, 0.6) * (cen_ring_glow * 0.16 + hex_star * 0.06);
    lay(o, cen_col, cen_mask * 0.97 * fade_in);

    // Beveled inner frost collar around centre medallion
    float cen_rim = cover(abs(qr - inner_r) - max(0.0085, px * 1.8));
    lay(o, mix(ice_tint, vec3(0.92, 0.99, 1.0), 0.55), cen_rim * 0.92 * fade_in);

    // Progress arc nestled along the frosted inner polar ring
    float prog = progress_arc(q, inner_r, 0.014);
    lay(o, mix(accent, vec3(0.88, 1.0, 0.96), 0.35), prog * fade_in);
    o.rgb += accent * prog * 0.52 * fade_in * outer_fade;

    // Subtle additive aurora glow radiating off the crown tips and picked wedge
    float crown_aura = (1.0 - smoothstep(0.0, 0.24, d_crown)) * smoothstep(0.88, 1.05, qr);
    o.rgb += mix(accent, aurora_hi, 0.45 + 0.35 * sin(ang * 2.0 + t_aur)) * crown_aura * (0.18 + 0.38 * h_pop) * fade_in * outer_fade;

    // Drifting multi-depth arctic snowfall across dome and crown
    if (snowfall) {
        float t_s = time * speed;
        float sn1 = snow_layer(q, 5.2, t_s * 0.58, 1.7);
        float sn2 = snow_layer(q, 9.4, t_s * 0.92, 8.3);
        float sn_env = (1.0 - smoothstep(1.10, 1.56, qr)) * smoothstep(0.36, 0.48, qr);
        float sn = (sn1 * 0.72 + sn2 * 0.48) * sn_env;
        o.rgb += mix(vec3(0.88, 0.97, 1.0), ice_tint, 0.35) * sn * 0.68 * fade_in * outer_fade;
    }

    return o;
}
