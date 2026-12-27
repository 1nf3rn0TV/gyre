float safe_atan(float y, float x) {
    return atan(y, (abs(x) < 0.00001 && abs(y) < 0.00001) ? 0.00001 : x);
}

vec3 cilia_rainbow(float t) {
    return 0.52 + 0.48 * cos(TAU * (t + vec3(0.0, 0.33, 0.67)));
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 abyss = vec3(0.015, 0.039, 0.086);
    vec3 deep = vec3(0.008, 0.020, 0.048);
    vec3 col = mix(abyss, deep, smoothstep(0.15, 1.55, r));

    float drift = fbm(p * 1.9 + vec2(time * 0.05, -time * 0.08));
    float caustic = pow(max(drift, 0.0), 2.4) * 0.065;
    col += vec3(0.04, 0.24, 0.34) * caustic * (1.0 - smoothstep(0.6, 1.7, r));

    vec2 snow_cell = floor(p * 10.0 + vec2(0.0, time * 0.22));
    vec2 snow_uv = fract(p * 10.0 + vec2(0.0, time * 0.22)) - 0.5;
    float sh = hash(snow_cell);
    vec2 soff = (vec2(sh, fract(sh * 37.13)) - 0.5) * 0.65;
    float mote = (1.0 - smoothstep(0.02, 0.11, length(snow_uv - soff))) * step(0.84, sh);
    col += vec3(0.18, 0.55, 0.68) * mote * 0.14;
    return col;
}

float tentacle_strand(float ang_diff, float r_u, float start_r, float max_len, float phase, float h_pop, out float bead_glow) {
    bead_glow = 0.0;
    if (max_len <= 0.005 || r_u < start_r - 0.08 || r_u > start_r + max_len + 0.08) {
        return 0.0;
    }
    float ext = clamp((r_u - start_r) / max(max_len, 0.001), 0.0, 1.0);
    float amp = (0.024 + 0.052 * ext) * (1.0 + 0.38 * h_pop);
    float wave = sin(r_u * 14.0 - time * 3.0 + phase) * amp
               + sin(r_u * 23.0 - time * 4.4 + phase * 1.7) * amp * 0.28;
    float dist = abs(ang_diff * r_u + wave);
    float scallop = 1.0 + 0.34 * sin(r_u * 30.0 - time * 3.8 + phase);
    float half_thick = (0.021 * (1.0 - 0.78 * ext) * scallop + 0.004 * h_pop);
    float tip_env = smoothstep(start_r - 0.04, start_r + 0.03, r_u)
                  * (1.0 - smoothstep(start_r + max_len * 0.65, start_r + max_len, r_u));
    float core = (1.0 - smoothstep(half_thick * 0.25, half_thick + 0.012, dist)) * tip_env;
    float pulse = pow(max(0.5 + 0.5 * sin(r_u * 22.0 - time * 5.2 + phase), 0.0), 5.0);
    bead_glow = core * (0.35 + 1.15 * pulse);
    return core;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.0001) {
        return o;
    }

    float pop = max(open, 0.001);
    float r_u = r / pop;
    float outer_fade = 1.0 - smoothstep(1.22, 1.63, r);
    float px = 1.0 / max(radius, 1.0);

    Slice s = slice_at(p, (1.0 - open) * 0.42);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = s.angle / half_w;
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    float id_prev = mod(s.id - 1.0 + count, count);
    float id_next = mod(s.id + 1.0, count);
    float h_adj = max(clamp(heat(id_prev), 0.0, 1.0), clamp(heat(id_next), 0.0, 1.0));

    float seam_d = (half_w - abs(s.angle)) * r_u;
    float center_d = abs(s.angle) * r_u;

    vec2 rad_dir = p / max(r, 0.0001);
    vec2 tan_dir = vec2(rad_dir.y, -rad_dir.x);
    float m_dist = length(p - mouse);
    float m_wake = mouse_on * exp(-m_dist * m_dist * 3.4);

    // Breathing scalloped ctenophore bell silhouette (tapers seamlessly to 0 at u = +-1.0)
    float breath = 0.016 * sin(time * 1.45 - s.id * 0.9) + 0.008 * sin(time * 2.3 + u * 3.14159);
    float lappet = cos(clamp(u, -1.0, 1.0) * 1.5707963);
    float lappet_env = max(lappet, 0.0);
    float ruffle = 0.015 * sin(u * 9.424778 + time * 2.1 + s.id * 1.7);
    float bell_r = 0.94 + 0.105 * pow(lappet_env, 0.68) + (ruffle + breath + 0.068 * h_pop) * lappet_env + 0.015 * m_wake;
    float d_bell = r_u - bell_r;
    float inner_r = 0.392;

    // 1. Soft abyssal drop halo & trailing oral veil behind bell
    float shadow_env = (1.0 - smoothstep(-0.04, 0.28, d_bell)) * outer_fade * vis;
    lay(o, vec3(0.01, 0.025, 0.055), shadow_env * (desktop ? 0.56 : 0.42));

    // Undulating translucent oral-arm veil and 3 scalloped tentacles per lobe
    if (tentacle_len > 0.01 && r_u > 0.72) {
        float veil_len = 0.26 * tentacle_len * (1.0 + 0.25 * h_pop);
        float veil_wave = 0.032 * sin(u * 12.56637 + r_u * 11.0 - time * 2.4 + s.id * 1.3) * lappet_env;
        float veil_r = bell_r + veil_len * lappet_env + veil_wave;
        float veil_mask = smoothstep(bell_r - 0.12, bell_r + 0.01, r_u)
                        * (1.0 - smoothstep(veil_r - 0.09, veil_r + 0.02, r_u))
                        * smoothstep(0.0, 0.16, lappet_env)
                        * outer_fade * vis;
        float veil_frill = 0.55 + 0.45 * sin(u * 18.84955 + r_u * 16.0 - time * 2.8);
        vec3 veil_col = mix(bell_tint * 1.5 + vec3(0.02, 0.12, 0.24),
                            mix(bio_glow, cilia_rainbow(r_u * 1.8 - time * 0.45 + s.id * 0.19), 0.45 * clamp(cilia_shift, 0.0, 1.0)),
                            0.35 + 0.55 * h);
        lay(o, veil_col, veil_mask * (0.28 + 0.20 * veil_frill + 0.18 * h));

        float t_span = 0.40 * tentacle_len * (1.0 + 0.28 * h_pop);
        float bg0 = 0.0;
        float bg1 = 0.0;
        float bg2 = 0.0;
        float t0 = tentacle_strand(s.angle, r_u, bell_r - 0.06, t_span, s.id * 2.1, h_pop, bg0);
        float t1 = tentacle_strand(s.angle - 0.48 * half_w, r_u, bell_r - 0.09, t_span * 0.76, s.id * 2.1 + 1.9, h_pop, bg1);
        float t2 = tentacle_strand(s.angle + 0.48 * half_w, r_u, bell_r - 0.09, t_span * 0.76, s.id * 2.1 + 3.8, h_pop, bg2);

        float t_cov = clamp(t0 + (t1 + t2) * 0.85, 0.0, 1.0) * outer_fade * vis;
        float t_glow = (bg0 + (bg1 + bg2) * 0.75) * outer_fade * vis;
        vec3 rain_t = cilia_rainbow(r_u * 2.4 - time * 0.7 + s.id * 0.23);
        vec3 tent_col = mix(mix(bell_tint * 1.8, accent, 0.48), mix(bio_glow, rain_t, 0.48 * clamp(cilia_shift, 0.0, 1.0)), h);
        lay(o, tent_col, t_cov * (0.62 + 0.28 * h));
        o.rgb += mix(bio_glow, rain_t, 0.45 * clamp(cilia_shift, 0.0, 1.0)) * t_glow * (0.18 + 0.42 * h) * outer_fade;
    }

    // 2. Sculpted gelatinous bell dome with backdrop() refraction
    float bell_cov = cover(d_bell) * vis;
    if (bell_cov > 0.0001) {
        // 3D pillowed dome normal
        float dome_slope = smoothstep(inner_r, bell_r, r_u);
        float rib_slope = sin(u * 3.14159265) * 0.34;
        vec2 dome_n = rad_dir * (0.48 * dome_slope) + tan_dir * rib_slope + (p - mouse) * (0.16 * m_wake);

        // Single backdrop() sample for true refractive glass-jelly optics
        vec3 refr = mix(bell_tint * 0.45, vec3(0.02, 0.06, 0.14), 0.5);
        if (refract_on) {
            vec2 refr_uv = p - dome_n * (0.095 + 0.03 * h);
            refr = backdrop(refr_uv, 0.016);
        }

        // Mesoglea internal bioluminescent fluid caustics (2 fbm calls)
        vec2 warp_p = p * 2.8 + dome_n * 0.55;
        float f1 = fbm(warp_p + vec2(time * 0.16, -time * 0.12));
        float f2 = fbm(warp_p * 1.7 + vec2(f1 * 1.4 - time * 0.14, f1 * 1.1 + time * 0.10));
        float caustic = smoothstep(0.36, 0.84, f2);

        // Controlled translucent depth: clear bending at rim, readable velvet depth at label_radius
        float rim_band = smoothstep(0.76, 1.0, r_u / max(bell_r, 0.001));
        float label_zone = 1.0 - smoothstep(0.11, 0.24, abs(r_u - 0.70));
        float refr_mix = refract_on ? mix(desktop ? 0.10 : 0.22, desktop ? 0.26 : 0.42, rim_band) * (1.0 - 0.35 * label_zone) : 0.0;

        // Unpicked deep abyssal mesoglea vs picked incandescent cyan-pearl flash
        vec3 base_deep = mix(bell_tint * 0.55, vec3(0.025, 0.095, 0.195), 0.45);
        base_deep = mix(base_deep, refr * mix(vec3(0.35, 0.65, 0.85), vec3(0.70, 0.92, 1.0), rim_band), refr_mix);
        base_deep += mix(bell_tint, accent, 0.55) * caustic * 0.22;
        base_deep += accent * 0.08 * h_adj * (1.0 - smoothstep(0.0, 0.16, seam_d));

        // Picked lobe surges into luminous bioluminescent aqua-pearl for crisp dark text_picked
        vec3 picked_body = mix(bio_glow, vec3(0.84, 0.99, 1.0), 0.54);
        vec3 picked_rim = mix(bio_glow, cilia_rainbow(u * 0.45 + r_u * 1.6 - time * 0.65), 0.42 * clamp(cilia_shift, 0.0, 1.0));
        vec3 picked_col = mix(picked_body, picked_rim, 0.38 * rim_band);
        picked_col = mix(picked_col, picked_col * 0.90 + refr * 0.14, refr_mix * 0.45);
        picked_col += vec3(0.10, 0.16, 0.18) * caustic;

        vec3 body_col = mix(base_deep, picked_col, h);

        // Specular dome highlight driven by mouse position
        vec2 light_pos = mix(vec2(-0.55, 0.72), mouse, 0.65 * mouse_on);
        vec3 ldir = normalize(vec3(light_pos - p, 1.15));
        vec3 surf_n = normalize(vec3(dome_n * 0.85, 1.0));
        float ndl = max(dot(surf_n, ldir), 0.0);
        vec3 half_v = normalize(ldir + vec3(0.0, 0.0, 1.0));
        float spec = pow(max(dot(surf_n, half_v), 0.0), 26.0);
        body_col += mix(vec3(0.55, 0.92, 1.0), vec3(1.0, 1.0, 1.0), h) * spec * (0.28 + 0.14 * rim_band) * (1.0 - 0.55 * label_zone * (1.0 - h));
        body_col *= 0.88 + 0.20 * ndl;

        // Subtle radial gastrovascular canal lines along seams & outer ring canal
        float canal = (1.0 - smoothstep(0.004, 0.020, seam_d)) * smoothstep(inner_r, inner_r + 0.05, r_u);
        float ring_canal = 1.0 - smoothstep(0.005, 0.022, abs(r_u - (bell_r - 0.062)));
        float canal_glow = clamp(canal + ring_canal * 0.85, 0.0, 1.0);
        vec3 canal_col = mix(mix(accent, bio_glow, 0.45), vec3(0.06, 0.36, 0.48), h * 0.55);
        body_col = mix(body_col, canal_col, canal_glow * (0.48 + 0.25 * h));

        // Ctenophore comb rows: twin meridian tracks of pulsing rainbow cilia plates
        float track_off = min(0.42 * half_w * r_u, 0.20);
        float d_track = abs(center_d - track_off);
        float track_env = (1.0 - smoothstep(0.006, 0.028, d_track))
                        * smoothstep(inner_r + 0.04, inner_r + 0.11, r_u)
                        * (1.0 - smoothstep(bell_r - 0.08, bell_r - 0.01, r_u));
        float plate_phase = r_u * 64.0 - time * (6.2 + 5.8 * h) + s.id * 1.4;
        float comb_plate = smoothstep(0.18, 0.86, sin(plate_phase));
        float wave_burst = 0.55 + 0.45 * sin(r_u * 9.2 - time * 4.8 + s.id * 1.1);
        float cilia_rain_t = r_u * 2.6 - time * (0.75 + 0.55 * h) + s.id * 0.17 + 0.25 * m_wake;
        vec3 cilia_col = mix(bio_glow, cilia_rainbow(cilia_rain_t), clamp(cilia_shift * (0.35 + 0.65 * h + 0.35 * m_wake), 0.0, 1.0));

        // Keep label area clean on picked lobe while letting comb rows blaze along flanks & rim
        float cilia_amp = track_env * comb_plate * wave_burst * (0.36 + 0.88 * h + 0.30 * m_wake);
        body_col = mix(body_col, cilia_col, clamp(cilia_amp * 0.72, 0.0, 0.85));

        // Iridescent rim cilia wave along scalloped bell margin
        float rim_wave = (1.0 - smoothstep(0.004, 0.036, abs(d_bell + 0.018))) * (0.55 + 0.45 * sin(u * 24.0 - time * 6.0));
        vec3 rim_cilia = mix(accent, cilia_rainbow(u * 0.85 - time * 0.85 + s.id * 0.2), clamp(cilia_shift * (0.35 + 0.65 * h), 0.0, 1.0));
        body_col = mix(body_col, rim_cilia, rim_wave * (0.48 + 0.48 * h));

        // High opacity in label band guarantees WCAG contrast over both black and white desktops
        float bell_alpha = mix(desktop ? 0.94 : 0.90, 0.97, h);
        bell_alpha = mix(bell_alpha, desktop ? 0.86 : 0.82, rim_band * (1.0 - h) * 0.5);
        lay(o, body_col, bell_cov * bell_alpha);

        // Bioluminescent additive bloom on comb plates & picked scallop edge
        vec3 emit = cilia_col * cilia_amp * (0.14 + 0.36 * h) * (1.0 - 0.65 * label_zone * h);
        emit += rim_cilia * rim_wave * (0.10 + 0.34 * h);
        o.rgb += emit * bell_cov * outer_fade;
    }

    // Soft outer bioluminescent aura on picked scallop
    float aura_d = max(d_bell, 0.0);
    float picked_aura = exp(-aura_d * 11.0) * (0.14 + 0.36 * h_pop) * outer_fade * vis;
    vec3 aura_col = mix(bio_glow, cilia_rainbow(u * 0.6 - time * 0.5 + s.id * 0.2), 0.38 * clamp(cilia_shift, 0.0, 1.0));
    o.rgb += aura_col * picked_aura * (0.28 + 0.55 * h);

    // 3. Center Manubrium & Gastrovascular Chamber (0.0 .. 0.392)
    float d_hub = r_u - inner_r;
    float hub_cov = cover(d_hub) * vis;
    if (hub_cov > 0.0001) {
        float hub_ang = safe_atan(p.x, p.y);
        // Sculpted 4-fold internal gonad horseshoe motif kept subtly dark for crisp centre text
        float clover = cos(hub_ang * 4.0 - time * 0.45);
        float gonad_ring = 1.0 - smoothstep(0.012, 0.055, abs(r_u - (0.235 + 0.032 * clover)));
        vec3 hub_base = mix(vec3(0.018, 0.052, 0.105), vec3(0.010, 0.026, 0.060), smoothstep(0.0, inner_r, r_u));
        hub_base += mix(bell_tint, accent, 0.4) * gonad_ring * 0.16;

        // Subtle glass apex Fresnel collar
        float hub_rim = smoothstep(inner_r - 0.065, inner_r - 0.006, r_u);
        hub_base += mix(accent, bio_glow, 0.5) * hub_rim * 0.22;

        // Keep center strictly opaque & dark so text_center (#e4fcff) has >14:1 contrast
        lay(o, hub_base, hub_cov * 0.97);
    }

    // Velarium glass bezel ring + progress_arc
    float bezel = (1.0 - smoothstep(0.003, 0.014, abs(d_hub))) * vis;
    lay(o, mix(accent, vec3(0.75, 0.98, 1.0), 0.42), bezel * 0.85);

    float prog = progress_arc(p, 0.392 * pop, 0.016) * vis;
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, bio_glow, 0.5) * 1.18 + vec3(0.15, 0.22, 0.25);
        lay(o, prog_col, prog * 0.96);
        o.rgb += bio_glow * prog * 0.28 * outer_fade;
    }

    // Hairline anti-aliased glass glint on outer bell margin
    float edge_glint = (1.0 - smoothstep(0.0, max(px * 3.0, 0.010), abs(d_bell))) * vis * outer_fade;
    lay(o, mix(accent, vec3(0.88, 0.99, 1.0), 0.55), edge_glint * (0.45 + 0.42 * h));

    return o;
}
