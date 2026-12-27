float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return (abs(x) + abs(y) < 0.00001) ? 0.0 : atan(y, x + 0.000001);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 abyss = vec3(0.027, 0.075, 0.114);
    vec3 trench = vec3(0.048, 0.118, 0.168);
    float shelf = fbm(p * 1.5 + vec2(1.2, -0.8));
    vec3 col = mix(abyss, trench, shelf * 0.52 * exp(-r * r * 0.25));
    float iso = abs(fract(shelf * 9.0 + 0.5) - 0.5);
    float line = 1.0 - smoothstep(0.0, 0.04, iso);
    col += vec3(0.08, 0.22, 0.28) * line * 0.24 * exp(-r * 0.35);
    vec2 g = abs(fract(p * 3.0 + 0.5) - 0.5);
    float grid = 1.0 - smoothstep(0.0, 0.014, min(g.x, g.y));
    col += vec3(0.06, 0.14, 0.18) * grid * 0.22;
    return max(col, vec3(0.0));
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }
    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float sc = mix(0.32, 1.0, smoothstep(0.0, 1.0, open)) + max(open - 1.0, 0.0) * 0.35;
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);
    float env = (1.0 - smoothstep(1.28, 1.63, r)) * vis;

    float turn = (1.0 - open) * 0.4363;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = 0.5 * max(s.width, 0.001);
    float su = clamp(s.angle / half_w, -1.0, 1.0);
    float asu = abs(su);

    // Rotate terrain coordinates cohesively with wheel opening turn
    vec2 qr = rot2(q, turn);
    float ang_r = safe_atan(qr.x, qr.y);

    // Multi-scale archipelago terrain field (2 fbm calls total)
    float n_macro = fbm(qr * 2.15 + vec2(3.4, -2.1));
    float n_ridge = fbm(qr * 4.65 + vec2(-1.8, 4.3) + vec2(n_macro * 0.58, -n_macro * 0.42));

    // Cheap 2-tap directional hillshade derivative via noise()
    float eps = 0.04;
    float h0 = noise(qr * 5.2 + vec2(n_macro * 1.4));
    float hx = noise((qr + vec2(eps, 0.0)) * 5.2 + vec2(n_macro * 1.4)) - h0;
    float hy = noise((qr + vec2(0.0, eps)) * 5.2 + vec2(n_macro * 1.4)) - h0;
    vec2 m_sun = mix(vec2(-0.55, 0.65), clamp(mouse, vec2(-1.0), vec2(1.0)), mouse_on * 0.72);
    vec3 sun_dir = normalize(vec3(m_sun, 0.78));
    vec3 terr_n = normalize(vec3(-hx * 16.0 * relief_depth, -hy * 16.0 * relief_depth, 1.0));
    float hillshade = clamp(dot(terr_n, sun_dir), 0.15, 1.25);

    // Organic archipelago coastline per slice (peninsulas, fjords, adapts to count 2..12)
    float fjord = 0.085 * pow(max(asu, 0.0001), 2.2);
    float penin = 0.155 * (n_macro - 0.48) + 0.088 * (n_ridge - 0.50);
    float coast_r = 1.045 + penin - fjord + 0.068 * hp * (1.0 - asu * asu);

    // Detached outer barrier islets and submerged seamounts (r ~ 1.15 .. 1.34)
    float islet_band = exp(-sq((rq - 1.225) / 0.075));
    float islet_h = (n_macro * 0.58 + n_ridge * 0.42) * islet_band - 0.54;

    // Continuous bathymetry + terrestrial elevation field
    // > 0.0 is land/archipelago; < 0.0 is stepped deep ocean bathymetry shelf
    float coastal_dist = coast_r - rq;
    float spine_peak = exp(-sq((rq - 0.71) / 0.24)) * (1.0 - 0.46 * asu * asu);
    float base_elev = coastal_dist * 1.15 + spine_peak * (0.28 + 0.34 * n_ridge * relief_depth);
    float elev = max(base_elev, islet_h * 1.65);

    // Picked slice tectonic uplift: rises into glowing emerald & amber mountain ridges
    float uplift_mask = smoothstep(-0.08, 0.06, coastal_dist) * (1.0 - smoothstep(0.86, 0.99, asu));
    float elev_picked = elev + hp * (0.58 * uplift_mask * (0.58 + 0.42 * spine_peak + 0.25 * n_ridge));

    // Terraced stepped elevation for sculpted bathymetric contour relief
    float steps = max(contour_steps, 4.0);
    float terrace_val = floor(elev_picked * steps) / steps;
    float smooth_elev = mix(elev_picked, terrace_val, 0.48);

    // Crisp anti-aliased contour isolines + bolder index contours every 4th step
    float iso_f = abs(fract(elev_picked * steps + 0.5) - 0.5);
    float iso_idx = abs(fract(elev_picked * steps * 0.25 + 0.5) - 0.5);
    float iso_w = clamp(px * steps * 0.95, 0.025, 0.14);
    float iso_line = 1.0 - smoothstep(iso_w * 0.45, iso_w * 1.45, iso_f);
    float idx_line = 1.0 - smoothstep(iso_w * 0.22, iso_w * 0.75, iso_idx);

    vec4 o = vec4(0.0);

    // Outer abyssal bathymetry shelf fading cleanly before r = 1.63
    float shelf_outer = (1.0 - smoothstep(1.06, 1.56, rq)) * env;
    if (shelf_outer > 0.001) {
        // Subtle water refraction backdrop tint in the ocean trenches (1 backdrop call)
        vec3 water_bg = backdrop(p + vec2(hx, hy) * 0.6, 0.48);
        float depth_t = clamp(-smooth_elev * 1.85, 0.0, 1.0);
        vec3 deep_sea = ocean_col * 0.36;
        vec3 mid_sea = ocean_col * 0.82 + vec3(0.01, 0.07, 0.11);
        vec3 shoal_sea = mix(ocean_col, ridge_col, 0.30) * 0.82;
        vec3 sea_col = mix(shoal_sea, mix(mid_sea, deep_sea, depth_t), smoothstep(0.0, 0.72, depth_t));
        sea_col = mix(sea_col, water_bg * 0.45 + deep_sea * 0.55, desktop ? 0.14 : 0.22);

        // Translucent turquoise reef shoal glow hugging the shallow continental shelf
        float reef_glow = exp(-max(-elev_picked, 0.0) * 16.0) * (1.0 - smoothstep(0.0, 0.02, elev_picked));
        sea_col += mix(vec3(0.10, 0.52, 0.58), ridge_col, 0.35 + 0.40 * h) * reef_glow * 0.34;

        // Glowing cartographic ocean depth isolines
        vec3 sea_iso_c = mix(vec3(0.24, 0.64, 0.74), ridge_col, 0.35 + 0.45 * h);
        sea_col = mix(sea_col, sea_iso_c, iso_line * (0.28 + 0.26 * idx_line) * (1.0 - 0.55 * depth_t));

        // Optional cartographic latitude/longitude graticule, compass bearing ticks & mouse sonar ping
        if (sonar_on) {
            float rad_ring = 1.0 - smoothstep(0.0, px * 2.2, abs(fract(rq * 3.0) - 0.5) * 0.33);
            float mer_ang = abs(fract(ang_r * max(count, 2.0) / 6.2831853 + 0.5) - 0.5) * rq;
            float mer_line = 1.0 - smoothstep(0.0, 0.005, mer_ang);
            // Outer brass hydrographic compass tick ring around r = 1.36
            float outer_tick = pow(max(0.0, cos(ang_r * 48.0)), 18.0);
            float tick_zone = smoothstep(1.32, 1.34, rq) * (1.0 - smoothstep(1.38, 1.40, rq));
            sea_col += vec3(0.18, 0.48, 0.56) * max(rad_ring * 0.22, mer_line * 0.26);
            sea_col += accent * outer_tick * tick_zone * 0.42;

            vec2 ping_c = mix(vec2(0.0), clamp(mouse, vec2(-1.2), vec2(1.2)), mouse_on);
            float ping_r = fract(time * 0.26) * 1.35;
            float ping_w = exp(-abs(length(q - ping_c) - ping_r) * 28.0) * (1.0 - ping_r / 1.35);
            sea_col += mix(ridge_col, accent, 0.35) * ping_w * 0.38;
        }

        float sea_alpha = smoothstep(-0.74, -0.04, elev_picked) * shelf_outer * (desktop ? 0.85 : 0.77);
        lay(o, sea_col, sea_alpha);
    }

    // Archipelago Island Massif + Detached Barrier Islets (elev_picked >= 0.0)
    float land_m = smoothstep(-px * 2.4, px * 2.4, elev_picked) * (1.0 - cover(rq - 0.39)) * env;
    if (land_m > 0.001) {
        // Coastline foam / crisp hydrographic shoreline double-ink border
        float shore_band = exp(-abs(elev_picked) * 48.0);
        float inner_coast = exp(-abs(elev_picked - 0.045) * 70.0);
        float seam_arc = (half_w - abs(s.angle)) * rq;
        float strait_line = 1.0 - smoothstep(0.0, 0.0085, seam_arc);

        // Unpicked terrain palette: deep maritime slate-pine contours (high contrast for bright text!)
        float un_t = clamp(smooth_elev * 1.45, 0.0, 1.0);
        vec3 u_low = ocean_col * 0.52 + vec3(0.02, 0.06, 0.07);
        vec3 u_mid = mix(ocean_col * 0.70, ridge_col * 0.32, 0.52);
        vec3 u_hi = mix(u_mid, ridge_col * 0.54, 0.65);
        vec3 u_col = mix(u_low, mix(u_mid, u_hi, smoothstep(0.28, 0.85, un_t)), smoothstep(0.0, 0.75, un_t));
        u_col *= (0.72 + 0.42 * hillshade);

        // Keep label lane cleanly dark & tranquil on unpicked slices for razor-sharp bright text
        float label_zone = exp(-sq((rq - 0.70) / 0.16));
        u_col *= mix(1.0, 0.78, label_zone);

        // Crisp luminous seafoam contour lines across unpicked islands
        vec3 u_iso = mix(vec3(0.32, 0.78, 0.72), ridge_col * 1.1, 0.45);
        u_col = mix(u_col, u_iso, iso_line * (0.34 + 0.32 * idx_line) * mix(1.0, 0.55, label_zone));
        u_col = mix(u_col, vec3(0.55, 0.90, 0.86), shore_band * 0.74);
        u_col = mix(u_col, ocean_col * 0.25, inner_coast * 0.38);

        // Picked terrain palette: terraced glowing emerald lowlands rising into luminous amber summits!
        // Bright highland luminance around label_radius guarantees >9:1 contrast with dark text_picked!
        float pk_t = clamp((smooth_elev - 0.05) * 1.12, 0.0, 1.0);
        vec3 p_low = mix(ridge_col * 0.88, vec3(0.34, 0.86, 0.64), 0.35);
        vec3 p_mid = mix(ridge_col * 1.08, accent * 0.96, 0.52);
        vec3 p_hi = min(accent * 1.12 + vec3(0.14, 0.10, 0.02), vec3(1.0));
        vec3 p_col = mix(p_low, p_mid, smoothstep(0.08, 0.52, pk_t));
        p_col = mix(p_col, p_hi, smoothstep(0.45, 0.88, pk_t));
        // Sunlit warm champagne-gold alpine crest highlight on tallest ridges
        float alpine_crest = smoothstep(0.76, 0.96, pk_t) * smoothstep(0.55, 1.1, hillshade);
        p_col = mix(p_col, vec3(1.0, 0.97, 0.82), alpine_crest * 0.42);
        p_col *= (0.86 + 0.24 * hillshade);

        // Dark engraved topographic contour lines on the luminous picked highland
        vec3 p_iso = vec3(0.06, 0.22, 0.16);
        p_col = mix(p_col, p_iso, iso_line * (0.28 + 0.28 * idx_line) * mix(1.0, 0.55, label_zone));
        p_col = mix(p_col, vec3(1.0, 0.96, 0.76), shore_band * 0.82);

        vec3 island_col = mix(u_col, p_col, h);

        // Cartographic maritime boundary rhumb lines between slices (adapts to count 2..12)
        float dash = smoothstep(-0.1, 0.1, sin(rq * 54.0));
        vec3 rhumb_c = mix(vec3(0.48, 0.78, 0.74), accent * 0.9, h * 0.7);
        island_col = mix(island_col, rhumb_c, strait_line * (0.35 + 0.45 * dash));

        // Topographic survey triangulation diamond marker near each slice's outer summit
        float peak_d = (abs(s.angle * rq) + abs(rq - 0.91)) - 0.026;
        float peak_ring = abs(peak_d) - 0.004;
        island_col = mix(island_col, mix(accent, vec3(0.07, 0.19, 0.13), h), cover(peak_d) * 0.85);
        island_col = mix(island_col, vec3(0.95, 0.98, 0.90), cover(peak_ring) * 0.70);

        lay(o, island_col, land_m * (desktop ? 0.98 : 0.96));

        // Warm radiant highland aura around picked ridge peaks
        float summit_glow = hp * land_m * smoothstep(0.32, 0.85, pk_t) * 0.26;
        o.rgb += mix(ridge_col, accent, smoothstep(0.45, 0.85, pk_t)) * summit_glow;
    }

    // Center Abyssal Caldera & Nautical Compass Sounding Well (0.0 .. 0.40)
    float d_hub = rq - 0.392;
    float hub_m = cover(d_hub) * vis;
    if (hub_m > 0.001) {
        vec3 caldera = vec3(0.024, 0.072, 0.112);
        vec3 caldera_rim = mix(ocean_col * 0.55, vec3(0.04, 0.12, 0.18), 0.5);
        vec3 hub_c = mix(caldera, caldera_rim, smoothstep(0.18, 0.39, rq));

        // Subtle bathymetric sounding ring & brass degree ticks at outer hub edge
        float deg_tick = pow(max(0.0, cos(ang_r * 36.0)), 14.0);
        float tick_band = smoothstep(0.32, 0.34, rq) * (1.0 - smoothstep(0.37, 0.385, rq));
        hub_c = mix(hub_c, accent * 0.82, deg_tick * tick_band * 0.58);

        // Delicate compass rose 4-point tips hugging inner margin (leaves center text wide open)
        float card_ang = abs(cos(ang_r * 2.0));
        float card_tip = smoothstep(0.985, 0.998, card_ang) * smoothstep(0.31, 0.38, rq);
        hub_c = mix(hub_c, accent, card_tip * 0.72);

        lay(o, hub_c, hub_m * (desktop ? 0.99 : 0.98));
    }

    // Engraved antique-brass caldera bezel ring
    float d_bezel = abs(rq - 0.392) - 0.011;
    vec3 brass_c = mix(accent * 0.72, vec3(0.84, 0.74, 0.48), 0.35);
    lay(o, brass_c, cover(d_bezel) * vis * 0.90);

    // Coastal navigation progress arc tracking around the caldera compass rim
    float prog_m = progress_arc(p, 0.392 * sc, 0.013 * sc) * vis;
    lay(o, mix(accent, vec3(1.0, 0.95, 0.75), 0.32), prog_m);
    o.rgb += accent * prog_m * 0.34;

    o.a = clamp(o.a, 0.0, 1.0);
    return o;
}
