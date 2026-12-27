vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = mix(vec3(0.022, 0.026, 0.048), vec3(0.052, 0.036, 0.042), smoothstep(0.0, 1.5, r));
    float neb = noise(p * 1.9 + vec2(2.3, -1.7)) * 0.65 + noise(p * 4.1 - vec2(1.1, 3.4)) * 0.35;
    col += mix(vec3(0.015, 0.028, 0.055), vec3(0.065, 0.028, 0.012), neb) * 0.45 * (1.0 - smoothstep(0.2, 1.8, r));

    vec2 g1 = p * 18.0;
    vec2 id1 = floor(g1);
    vec2 f1 = fract(g1) - 0.5;
    float h1 = hash(id1);
    if (h1 > 0.84) {
        vec2 off = vec2(hash(id1 + vec2(13.1, 7.7)), hash(id1 + vec2(5.3, 19.9))) - 0.5;
        float d = length(f1 - off * 0.65);
        float st = (1.0 - smoothstep(0.0, 0.11, d)) * (0.45 + 0.55 * sin(time * 1.4 + h1 * 40.0));
        vec3 scol = mix(vec3(0.75, 0.86, 1.0), vec3(1.0, 0.86, 0.68), fract(h1 * 17.3));
        col += scol * st * 0.7;
    }

    vec2 g2 = p * 34.0 + vec2(7.3, 11.9);
    vec2 id2 = floor(g2);
    vec2 f2 = fract(g2) - 0.5;
    float h2 = hash(id2 + vec2(31.4, 9.2));
    if (h2 > 0.88) {
        float d2 = length(f2);
        col += vec3(0.75, 0.82, 0.96) * (1.0 - smoothstep(0.0, 0.09, d2)) * 0.42;
    }
    return col;
}

float sq(float x) {
    return x * x;
}

float g_ang(vec2 v) {
    float l = length(v);
    vec2 q = l < 0.0001 ? vec2(0.0, 1.0) : v;
    return atan(q.x, q.y + 0.000001);
}

mat2 g_rot(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

vec3 blackbody_ramp(float k, vec3 base_plasma, vec3 ring_gold, vec3 blue_shift, float dopp) {
    float t = clamp(k, 0.0, 1.0);
    vec3 cold = base_plasma * vec3(0.32, 0.14, 0.09);
    vec3 mid = mix(base_plasma, ring_gold, smoothstep(0.25, 0.78, t));
    vec3 hot = mix(mid, vec3(1.0, 0.97, 0.90), smoothstep(0.72, 1.0, t));
    vec3 col = mix(cold, hot, smoothstep(0.0, 0.42, t));
    float blue_w = smoothstep(0.05, 0.95, dopp) * smoothstep(0.35, 0.98, t);
    float red_w = smoothstep(0.05, 0.95, -dopp) * (1.0 - 0.4 * t);
    col = mix(col, mix(col, blue_shift, 0.48), blue_w * 0.55);
    col = mix(col, col * vec3(1.12, 0.62, 0.46), red_w * 0.42);
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float fade_in = smoothstep(0.0, 0.25, open);
    float outer_fade = 1.0 - smoothstep(1.24, 1.64, r);

    float sc = mix(0.42, 1.0, open);
    vec2 q = p / max(sc, 0.001);
    float qr = length(q);
    float ang = g_ang(q);

    Slice s = slice_at(p, (1.0 - open) * 0.7854 + 0.48 * (length(p) - 0.7));
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    float tilt = 0.24;
    if (mouse_on > 0.5) {
        tilt += clamp(mouse.x * 0.22, -0.32, 0.32);
    }
    vec2 qt = g_rot(tilt) * q;

    // Gravitational lensing deflection of backdrop around the Schwarzschild radius
    vec2 rdir = p / max(r, 0.0001);
    vec2 rtang = vec2(-rdir.y, rdir.x);
    float einstein_band = smoothstep(0.36, 0.52, qr) * (1.0 - smoothstep(0.75, 1.54, qr));
    float deflate = lens_power * 0.19 / max(qr * qr + 0.14, 0.14) * einstein_band;
    vec2 p_lens = p - rdir * deflate + rtang * (deflate * 0.32);
    vec3 bg_lensed = backdrop(p_lens, 0.06 + 0.12 * smoothstep(0.42, 1.25, qr));

    // Secondary tighter photon-sphere Einstein mirage sample
    float mirage_ring = smoothstep(0.39, 0.45, qr) * (1.0 - smoothstep(0.46, 0.62, qr));
    vec2 p_mirage = p + rdir * (0.28 * lens_power) - rtang * 0.16;
    vec3 bg_mirage = backdrop(p_mirage, 0.04);

    // Outer gravitationally lensed Einstein ring shell (visible over both light and dark backdrops)
    float lens_shell = smoothstep(0.94, 1.05, qr) * (1.0 - smoothstep(1.16, 1.52, qr));
    float einstein_ring_line = exp(-sq((qr - 1.085) / 0.045));
    vec3 lensed_tint = mix(bg_lensed * vec3(0.86, 0.90, 1.04), bg_lensed * 0.72 + plasma * 0.18, 0.38);
    if (desktop) {
        lensed_tint = mix(lensed_tint, vec3(0.05, 0.04, 0.06) + plasma * 0.15, 0.35);
    }
    lay(o, lensed_tint, lens_shell * 0.78 * fade_in * outer_fade);

    // Sculpted upper & lower Interstellar gravitational lensing arches (breaks circular silhouette!)
    float t_flow = time * speed;
    float arch_glow = 0.0;
    float arch_body = 0.0;
    if (einstein_arch) {
        vec2 au = vec2(qt.x / 1.06, (qt.y - 0.16) / 1.04);
        float du = length(au) - 0.96;
        float top_mask = smoothstep(-0.08, 0.38, qt.y);
        float upper_band = exp(-sq(du / 0.095)) * top_mask;
        float upper_core = exp(-sq(du / 0.028)) * top_mask;

        vec2 al = vec2(qt.x / 1.02, (qt.y + 0.15) / 0.98);
        float dl = length(al) - 0.92;
        float bot_mask = smoothstep(-0.08, 0.36, -qt.y);
        float lower_band = exp(-sq(dl / 0.085)) * bot_mask;
        float lower_core = exp(-sq(dl / 0.026)) * bot_mask;

        float wing = exp(-sq(qt.y / 0.16)) * smoothstep(0.75, 1.02, abs(qt.x)) * (1.0 - smoothstep(1.06, 1.38, abs(qt.x)));
        float arch_shimmer = 0.78 + 0.22 * sin(ang * 4.0 - t_flow * 1.6 + qr * 9.0);

        arch_body = clamp((upper_band * 0.85 + lower_band * 0.72 + wing * 0.65) * smoothstep(0.86, 1.01, qr), 0.0, 1.0);
        arch_glow = (upper_core * 0.95 + lower_core * 0.78 + wing * 0.55) * arch_shimmer;

        vec3 arch_col = mix(vec3(0.08, 0.04, 0.03), plasma, 0.68);
        arch_col = mix(arch_col, accent, clamp(arch_glow * 0.75, 0.0, 1.0));
        lay(o, arch_col * 0.55, arch_body * 0.82 * fade_in * outer_fade);
        o.rgb += mix(plasma, accent, 0.62) * arch_glow * 0.52 * fade_in * outer_fade;
    }

    // Main twisted accretion disk silhouette (hover taper avoids discontinuity at twisted divider)
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float outer_r = 1.015 + 0.048 * h_pop * (1.0 - u * u);
    outer_r += 0.022 * sin(ang * 2.0 - t_flow * 0.75) * (einstein_arch ? 1.0 : 0.4);
    float inner_r = 0.415;

    float d_disk_out = qr - outer_r;
    float d_disk_in = inner_r - qr;
    float disk_mask = cover(max(d_disk_out, d_disk_in));

    // Soft dark gravitational shadow lip framing the disk over bright desktops
    float rim_shadow = (1.0 - smoothstep(outer_r - 0.02, outer_r + 0.14, qr)) * smoothstep(inner_r - 0.04, inner_r + 0.02, qr);
    lay(o, vec3(0.02, 0.015, 0.022), rim_shadow * (desktop ? 0.68 : 0.45) * fade_in * outer_fade);

    // Log-spiral sheared plasma coordinates (seamless periodic angular sampling, zero branch cut)
    float omega_r = 0.55 + 0.55 / max(qr, 0.36);
    float sp_ang = ang - 0.48 * (qr - 0.7) - t_flow * omega_r * 0.62;
    vec2 fuv = vec2(cos(sp_ang), sin(sp_ang)) * (1.8 + 0.5 * turbulence) + vec2(qr * 3.8, -t_flow * 0.24);
    float f1 = fbm(fuv);
    float f2 = fbm(fuv * 2.05 + vec2(f1 * 1.45, -qr * 2.8));
    float f3 = fbm(vec2(cos(sp_ang * 2.0), sin(sp_ang * 2.0)) * 2.2 + vec2(-qr * 3.2 - t_flow * 0.35, qr * 4.4 + f1 * 1.2));

    // Relativistic Doppler beaming direction (steered subtly by mouse)
    float beam_ang = -1.25 + t_flow * 0.10;
    if (mouse_on > 0.5) {
        beam_ang = g_ang(mouse) - 0.65;
    }
    float dopp = cos(ang - beam_ang);

    // Keplerian concentric shear rings + spiral filaments
    float rings = 0.5 + 0.5 * sin(qr * 44.0 - sp_ang * 2.0 + f1 * 5.2);
    float plasma_energy = clamp(0.28 + 0.42 * f2 + 0.22 * rings + 0.18 * f3, 0.0, 1.0);

    // Dark dust lane around label_radius = 0.72 on unpicked slices so text stays ultra-crisp
    float label_lane = exp(-sq((qr - 0.72) / 0.135));
    float inner_heat = exp(-sq((qr - 0.445) / 0.09));
    float outer_cool = 1.0 - smoothstep(0.76, outer_r, qr);

    float unpicked_temp = clamp(plasma_energy * (0.48 + 0.45 * inner_heat) * (0.52 + 0.48 * outer_cool) * (1.0 - 0.42 * label_lane), 0.0, 1.0);
    vec3 disk_base = vec3(0.038, 0.024, 0.028);
    vec3 unpicked_plasma = blackbody_ramp(unpicked_temp, plasma, accent, doppler, dopp);
    vec3 disk_col = mix(disk_base, unpicked_plasma, 0.56 + 0.34 * inner_heat);

    // Subtle refracted Einstein mirage tint mixed inside inner edge
    disk_col += bg_mirage * mirage_ring * 0.10 * lens_power;

    // Picked slice: blazing superheated coronal tidal flare with high contrast against dark text_picked
    float flare_tex = clamp(0.68 + 0.24 * f2 + 0.16 * rings, 0.0, 1.0);
    vec3 picked_core = mix(plasma, accent, 0.66);
    picked_core = mix(picked_core, vec3(1.0, 0.95, 0.84), 0.42 * flare_tex + 0.28 * label_lane);
    picked_core = mix(picked_core, mix(picked_core, doppler, 0.22), smoothstep(0.1, 0.95, dopp) * 0.35);

    // Twisted magnetic-flux slice dividers (adapt cleanly to any count 2..12)
    float div_ang = max(0.5 * s.width - abs(s.angle), 0.0);
    float div_d = div_ang * max(qr, 0.35);
    float div_trough = 1.0 - smoothstep(0.008, 0.034, div_d);
    float div_filament = 1.0 - smoothstep(0.002, 0.011, abs(div_d - 0.014));
    float picked_border = (1.0 - smoothstep(0.002, 0.018, div_d)) * h;

    // Subtle slice-center radial azimuth marker near outer rim
    float center_tick_ang = abs(s.angle) * max(qr, 0.35);
    float outer_notch = (1.0 - smoothstep(0.003, 0.012, center_tick_ang)) * smoothstep(outer_r - 0.09, outer_r - 0.025, qr) * (1.0 - smoothstep(outer_r - 0.015, outer_r + 0.01, qr));

    vec3 final_disk = mix(disk_col, picked_core, h);
    // Keep unpicked divider deep dark with glowing plasma edge; picked edge blazes white-gold
    final_disk = mix(final_disk, vec3(0.02, 0.012, 0.018), div_trough * (1.0 - 0.75 * h) * 0.82);
    final_disk += mix(plasma, accent, 0.55) * div_filament * (0.28 + 0.45 * inner_heat) * (1.0 - 0.4 * h);
    final_disk = mix(final_disk, vec3(1.0, 0.96, 0.86), picked_border * 0.78);
    final_disk += accent * outer_notch * (0.45 + 0.55 * h);

    // Outer bevel hot corona rim
    float rim_band = exp(-sq((qr - (outer_r - 0.012)) / 0.018));
    final_disk += mix(plasma, accent, 0.5 + 0.4 * h) * rim_band * (0.34 + 0.55 * h);

    // High opacity on disk so labels contrast cleanly against BOTH black and white desktops
    lay(o, final_disk, disk_mask * 0.96 * fade_in);

    // Blazing additive tidal corona on picked slice
    float picked_bloom = disk_mask * h_pop * (0.26 + 0.22 * f3) * (1.0 - 0.55 * label_lane);
    o.rgb += mix(plasma, accent, 0.65) * picked_bloom * fade_in * outer_fade;

    // Pitch-black Event Horizon (0.0..0.41) - solid void backing for crisp centre text
    float eh_mask = cover(qr - 0.412);
    float eh_shimmer = exp(-sq((qr - 0.385) / 0.035)) * (0.5 + 0.5 * f2);
    vec3 eh_col = vec3(0.012, 0.011, 0.018) + plasma * eh_shimmer * 0.08;
    lay(o, eh_col, eh_mask * 0.99 * fade_in);

    // Razor-sharp relativistic Photon Ring + secondary lensed echo ring
    float pr_main = exp(-sq((qr - 0.414) / max(0.0085, px * 2.2)));
    float pr_echo = exp(-sq((qr - 0.448) / 0.016));
    float pr_caustic = 0.75 + 0.25 * sin(ang * 3.0 - t_flow * 2.1 + f1 * 3.0);
    if (mouse_on > 0.5) {
        float m_ang = g_ang(mouse);
        float m_glint = pow(max(0.5 + 0.5 * cos(ang - m_ang), 0.0001), 6.0);
        pr_caustic += m_glint * 0.75;
    }
    vec3 pr_col = mix(accent, vec3(1.0, 0.98, 0.92), 0.62);
    pr_col = mix(pr_col, doppler, smoothstep(0.15, 0.95, dopp) * 0.28);

    lay(o, pr_col, clamp(pr_main * 0.95, 0.0, 1.0) * fade_in);
    o.rgb += pr_col * (pr_main * 0.72 + pr_echo * 0.28) * pr_caustic * fade_in * outer_fade;

    // Progress arc integrated along the photon-sphere orbital collar
    float prog = progress_arc(q, 0.414, 0.015);
    lay(o, mix(accent, vec3(1.0, 0.97, 0.90), 0.45), prog * fade_in);
    o.rgb += accent * prog * 0.55 * fade_in * outer_fade;

    // Outer Einstein-ring luminous caustic halo fading to zero well before r = 1.65
    float outer_halo = einstein_ring_line * (0.22 + 0.14 * sin(ang * 2.0 + t_flow * 0.8));
    o.rgb += mix(plasma, doppler, 0.35 + 0.35 * dopp) * outer_halo * 0.45 * fade_in * outer_fade;

    return o;
}
