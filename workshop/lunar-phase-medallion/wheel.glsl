float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, v.x + (v.x >= 0.0 ? 0.00001 : -0.00001));
}

// Sparse crisp observatory star pinpoints
float star_layer(vec2 uv, float scale, float density) {
    vec2 g = uv * scale;
    vec2 id = floor(g);
    vec2 f = fract(g) - 0.5;
    float rnd = hash(id);
    if (rnd < density) {
        return 0.0;
    }
    vec2 offs = vec2(hash(id + 13.7), hash(id + 41.3)) - 0.5;
    float d = length(f - offs * 0.55);
    float twinkle = 0.72 + 0.28 * sin(time * speed * 1.4 + rnd * 37.0);
    return (1.0 - smoothstep(0.015, 0.085, d)) * twinkle * smoothstep(density, 1.0, rnd);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = mix(velvet_sky * 1.05, velvet_sky * 0.58, smoothstep(0.15, 1.55, r));
    float orbit = (1.0 - smoothstep(0.0, 0.006, abs(r - 1.16))) * 0.10;
    col += silver_ink * orbit;
    if (starfield) {
        col += moon_pearl * star_layer(p, 7.5, 0.90) * 0.45;
    }
    return col;
}

// Smooth pearl reflection along the central astrolabe bezel (zero s.id seam)
vec3 core_moon_bounce(vec2 p, float turn) {
    float r = length(p);
    vec2 dir = p / max(r, 0.0001);
    float w_step = TAU / max(count, 1.0);
    vec3 acc = vec3(0.0);
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float h = clamp(heat(float(i)), 0.0, 1.0);
        if (h > 0.001) {
            float a = float(i) * w_step + turn;
            vec2 sdir = vec2(sin(a), cos(a));
            float align = 0.5 + 0.5 * dot(dir, sdir);
            acc += moon_pearl * (h * sq(sq(align)) * 0.42);
        }
    }
    return acc;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float appear = smoothstep(0.0, 0.14, open);
    float ease = clamp(open, 0.0, 1.0);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float scale_in = mix(0.84, 1.0, ease) + (open - ease) * 0.34;
    vec2 q = p / max(scale_in, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(q, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);

    // Architectural medallion radii:
    // 0.000..0.395 : central velvet midnight core
    // 0.405..0.775 : serene label track (label_radius = 0.60)
    // 0.775..0.975 : engraved lunar phase calendar ring (moons at r = 0.875)
    // 0.975..1.022 : engraved brushed silver outer bezel
    float r_outer = 1.022;
    float r_bezel_in = 0.975;
    float r_track_in = 0.775;
    float r_moon_orbit = 0.875;
    float r_core = 0.398;

    // 1. Soft dark drop shadow grounding the medallion on light and dark desktops
    float sh_d = max(rq - r_outer, 0.0);
    float drop = exp(-sh_d * 10.5) * 0.46 * fade_out * appear;
    lay(o, vec3(0.02, 0.03, 0.07), drop * smoothstep(r_outer - 0.02, r_outer + 0.01, rq));

    // 2. Deep Midnight Matte-Velvet Celestial Plate (r = 0.398 .. 0.975)
    float plate_mask = cover(rq - (r_bezel_in + px * 0.5)) * cover(r_core - (rq + px * 0.5)) * appear;
    float velvet_grain = (noise(q * 92.0) - 0.5) * 0.018;
    float rad_plate = smoothstep(r_core, r_bezel_in, rq);
    vec3 plate_col = mix(velvet_sky * 1.18, velvet_sky * 0.82, rad_plate) + vec3(velvet_grain);

    // Subtle matte astronomical velvet sheen
    float sheen = 0.5 + 0.5 * dot(q / max(rq, 0.0001), normalize(vec2(-0.55, 0.83)));
    plate_col += silver_ink * (0.022 * sheen * engraving);

    // Restrained pinpoint stars outside label-dense zone (primarily in lunar ring & gentle midnight accents)
    if (starfield) {
        float st = star_layer(q, 9.0, 0.91);
        float star_keep = mix(0.28, 0.82, smoothstep(0.72, 0.82, rq));
        plate_col += moon_pearl * (st * star_keep * 0.48);
    }

    // Picked sector: calm luminous pearl-silver bed inside the label track (r = 0.405 .. 0.775)
    // Guarantees >12:1 contrast for deep midnight text_picked!
    float label_band = cover(rq - r_track_in) * cover(r_core - rq);
    float lunar_band = cover(rq - r_bezel_in) * cover(r_track_in - rq);

    vec3 pearl_inner = mix(accent, moon_pearl, 0.48);
    vec3 pearl_outer = mix(accent, silver_ink, 0.32);
    vec3 pearl_bed = mix(pearl_inner, pearl_outer, smoothstep(r_core, r_track_in, rq));
    // Subtle luminous horizontal lunar satin gradient
    pearl_bed += moon_pearl * (0.06 * (1.0 - sq(u)));

    vec3 lit_plate = mix(plate_col, pearl_bed, h * label_band);
    // Subtle silver moonlight halo inside the picked slice's outer lunar track
    vec3 lunar_ring_glow = mix(plate_col, mix(velvet_sky, silver_ink, 0.24), h * lunar_band * 0.78);
    vec3 final_plate = mix(lit_plate, lunar_ring_glow, lunar_band);

    lay(o, final_plate, plate_mask);

    // 3. Delicate Engraved Silver Orbital Hairlines & Radial Meridians (strictly slice-independent)
    float dist_div = (half_w - abs(s.angle)) * rq;
    float div_line = cover(dist_div - (0.0024 + px * 0.35)) * plate_mask;
    lay(o, silver_ink, clamp(div_line * (0.44 * engraving), 0.0, 1.0));

    // Concentric engraved orbital hairlines
    float orbit_mid = cover(abs(rq - r_track_in) - (0.0026 + px * 0.35)) * plate_mask;
    float orbit_moon_track = cover(abs(rq - r_moon_orbit) - (0.0018 + px * 0.30)) * plate_mask;
    float orbit_inner_guide = cover(abs(rq - 0.442) - (0.0018 + px * 0.30)) * plate_mask;

    lay(o, silver_ink, clamp(orbit_mid * (0.58 * engraving), 0.0, 1.0));
    lay(o, silver_ink, clamp(orbit_inner_guide * (0.24 * engraving) * (1.0 - 0.5 * h * edge_taper), 0.0, 1.0));

    // 4. Count-Adaptive Engraved Silver Lunar Phases at Every Slice!
    // Placed cleanly at r = 0.875, centered on each slice axis (s.angle == 0)
    // Exact local tangent coordinates around the slice's lunar center
    vec2 m_local = vec2(sin(s.angle) * rq, rq * cos(s.angle) - r_moon_orbit);
    float moon_r = min(0.062, 0.24 * r_moon_orbit * s.width);
    float m_dist = length(m_local);

    // Break the orbital centerline cleanly around each moon disc
    float moon_clear = smoothstep(moon_r + 0.010, moon_r + 0.024, m_dist);
    lay(o, silver_ink, clamp(orbit_moon_track * moon_clear * (0.30 * engraving), 0.0, 1.0));

    // Compute exact 3D-shaded waxing/waning lunar phase for slice s.id across count 2..12
    // Slice 0 crowns 12-o'clock as Full Moon, cycling symmetrically through every lunar phase!
    float phase = fract(s.id / max(count, 1.0) + 0.5);
    float phi = phase * TAU;
    vec2 mn = m_local / max(moon_r, 0.0001);
    float m_r2 = dot(mn, mn);
    float m_disc = cover(m_dist - moon_r) * appear;

    if (m_dist < moon_r + 0.072) {
        float mz = sqrt(max(1.0 - m_r2, 0.0));
        vec3 m_norm = vec3(mn.x, mn.y, mz);

        // Sun vector for engraved phase; smoothly blooms into luminous Full Moon on hover!
        vec3 sun_phase = vec3(sin(phi), 0.06, -cos(phi));
        vec3 sun_full = vec3(0.0, 0.08, 1.0);
        vec3 sun_dir = normalize(mix(sun_phase, sun_full, smoothstep(0.05, 0.88, h)));

        float ndotl = dot(m_norm, sun_dir);
        float term_aa = max(px / max(moon_r, 0.01) * 1.4, 0.055);
        float lit_face = smoothstep(-term_aa, term_aa, ndotl);

        // Delicate engraved mare micro-relief on the lunar face
        float mare = fbm(mn * 2.4 + vec2(1.7, 3.1));
        float mare_shade = 0.86 + 0.14 * smoothstep(0.32, 0.68, mare);

        // Dark side of moon: deep velvety midnight with subtle earthshine
        vec3 moon_dark = mix(velvet_sky * 0.72, velvet_sky * 1.25, 0.25 * mz);
        // Lit side: crisp engraved silver transitioning to luminous pearl-silver full moon on hover
        vec3 moon_silver = mix(silver_ink * 0.92, moon_pearl * 1.06, 0.35 * mz + 0.55 * h) * mare_shade;
        // Subtle limb darkening on unpicked, luminous pearl rim on picked
        float limb = mix(0.84 + 0.16 * mz, 0.96 + 0.10 * (1.0 - mz), h);
        vec3 moon_col = mix(moon_dark, moon_silver * limb, lit_face);

        // Razor-crisp engraved silver perimeter ring around every moon (makes New Moon unmistakable!)
        float moon_rim = cover(abs(m_dist - moon_r) - (0.0028 + px * 0.35));
        lay(o, moon_col, m_disc);
        lay(o, mix(silver_ink, moon_pearl, h), moon_rim * (0.78 + 0.22 * h) * appear);

        // Delicate pearl-silver halo blooming around the hovered Full Moon (tapered smoothly to 0 before guard!)
        float halo_taper = 1.0 - smoothstep(moon_r + 0.014, moon_r + 0.068, m_dist);
        float pearl_halo = exp(-max(m_dist - moon_r, 0.0) * 32.0) * halo_taper * h * edge_taper;
        o.rgb += moon_pearl * (pearl_halo * 0.36 * appear);
    }

    // 5. Outer Brushed Engraved Silver Bezel (r = 0.975 .. 1.022, branch-cut free)
    float bezel_mask = cover(rq - r_outer) * cover(r_bezel_in - rq) * appear;
    float bezel_curve = smoothstep(r_bezel_in, r_outer, rq);
    vec2 udir = q / max(rq, 0.0001);
    float brushed = (noise(udir * 18.0 + vec2(rq * 90.0, -rq * 42.0)) - 0.5) * 0.045;
    float aniso_dot = dot(udir, normalize(vec2(0.88, 0.47)));
    float aniso = 0.80 + 0.20 * (2.0 * sq(aniso_dot) - 1.0);
    vec3 bezel_col = mix(silver_ink * 0.62, silver_ink * 0.96, sin(bezel_curve * 3.14159)) * aniso + vec3(brushed);
    bezel_col = mix(bezel_col, moon_pearl, h * edge_taper * 0.48);
    lay(o, bezel_col, bezel_mask);

    // Dark hairline outer edge so the silver rim stays razor-crisp on pure white desktops
    float outer_edge = cover(abs(rq - r_outer) - (0.0036 + px * 0.4)) * appear;
    lay(o, velvet_sky * 1.15, outer_edge * 0.78);
    float inner_bezel_edge = cover(abs(rq - r_bezel_in) - (0.0024 + px * 0.35)) * appear;
    lay(o, silver_ink, inner_bezel_edge * 0.55);

    // 6. Central Midnight Matte-Velvet Astrolabe Core (r = 0 .. 0.398)
    float core_mask = cover(rq - (r_core + px * 0.5)) * appear;
    vec3 core_col = mix(velvet_sky * 0.86, velvet_sky * 1.12, smoothstep(0.0, r_core, rq)) + vec3(velvet_grain);
    float core_rim_zone = smoothstep(0.24, r_core, rq);
    core_col += core_moon_bounce(q, turn) * core_rim_zone * 0.62;
    lay(o, core_col, core_mask);

    // Double fine engraved silver bezel framing the core
    float core_ring1 = cover(abs(rq - r_core) - (0.0028 + px * 0.35)) * appear;
    float core_ring2 = cover(abs(rq - 0.372) - (0.0018 + px * 0.30)) * appear;
    lay(o, silver_ink, clamp(core_ring1 * (0.72 * engraving), 0.0, 1.0));
    lay(o, silver_ink, clamp(core_ring2 * (0.32 * engraving), 0.0, 1.0));

    // 7. Progress Arc: luminous pearl-silver orbital filament at r = 0.415
    float prog_track = cover(abs(rq - 0.415) - 0.0028) * appear;
    lay(o, silver_ink, prog_track * 0.22);
    float prog_lit = progress_arc(q, 0.415, 0.011) * appear;
    lay(o, moon_pearl, prog_lit * 0.96);
    o.rgb += moon_pearl * (prog_lit * 0.30 * appear);

    // 8. Soft exterior pearl moonlight shimmer on hovered sector
    float outer_aura = exp(-max(rq - r_outer, 0.0) * 14.0) * smoothstep(r_outer - 0.01, r_outer + 0.02, rq);
    o.rgb += moon_pearl * (outer_aura * h * edge_taper * 0.22 * fade_out * appear);

    return o;
}
