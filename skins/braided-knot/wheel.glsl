float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return (abs(x) + abs(y) < 0.00001) ? 0.0 : atan(y, x + 0.000001);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.063, 0.078, 0.110);
    vec3 lift = vec3(0.095, 0.118, 0.160);
    vec3 col = mix(base, lift, exp(-r * r * 0.35) * 0.55);
    // Faint Escher isometric triangular drafting lattice
    float s3 = 1.7320508;
    float l1 = abs(fract(p.y * 5.0 + 0.5) - 0.5);
    float l2 = abs(fract((p.x * s3 * 0.5 + p.y * 0.5) * 5.0 + 0.5) - 0.5);
    float l3 = abs(fract((-p.x * s3 * 0.5 + p.y * 0.5) * 5.0 + 0.5) - 0.5);
    float iso = 1.0 - smoothstep(0.0, 0.022, min(l1, min(l2, l3)));
    col += vec3(0.09, 0.12, 0.17) * iso * 0.34 * exp(-r * 0.28);
    return max(col, vec3(0.0));
}

vec3 shade_metal_ribbon(
    vec3 base_c,
    float u_cross,
    vec2 grain_p,
    vec2 tang,
    vec3 ldir,
    vec3 env_c,
    float ao,
    float z_val,
    float picked_t
) {
    float au = abs(u_cross);
    // Sculpted beveled metallic cross-section with raised side flange rails
    float bevel_n = clamp(u_cross * 1.15, -0.95, 0.95);
    float nz = sqrt(max(1.0 - bevel_n * bevel_n * 0.55, 0.15));
    vec2 perp = vec2(-tang.y, tang.x);
    vec3 n3 = normalize(vec3(perp * bevel_n * 0.72 + tang * (0.12 * z_val), nz));

    // Directional anisotropic brushed-metal micro-grain along the ribbon length (seam-free)
    float streak = noise(grain_p * 1.2 + vec2(u_cross * 16.0, -u_cross * 11.0)) - 0.5;
    float fine_s = noise(grain_p * 2.8 + vec2(-u_cross * 36.0, u_cross * 28.0)) - 0.5;
    float grain = (streak * 0.65 + fine_s * 0.35) * 0.24 * brush_grain;

    // Optional Escher parallel architectural engraving grooves
    float flute = 0.0;
    if (escher_grid) {
        float g1 = exp(-abs(au - 0.74) * 48.0);
        float g2 = exp(-abs(au - 0.54) * 58.0) * 0.45;
        flute = clamp(g1 + g2, 0.0, 1.0);
    }

    float diff = clamp(dot(n3, ldir), 0.0, 1.0);
    vec3 hvec = normalize(ldir + vec3(0.0, 0.0, 1.0));
    float spec = pow(max(dot(n3, hvec), 0.0), 18.0);
    float rim_hi = exp(-abs(au - 0.86) * 32.0) * (0.45 + 0.55 * diff);

    vec3 col = base_c * (0.48 + 0.66 * diff + grain);
    col = mix(col, base_c * 0.34, flute * 0.52);
    col += mix(vec3(0.84, 0.90, 0.98), vec3(1.0, 0.94, 0.76), picked_t) * (spec * 0.42 + rim_hi * 0.24);
    col += env_c * (0.10 + 0.08 * (1.0 - au * 0.4));

    // Crisp dark edge seam outline for unmistakable Escher woodcut/engraving legibility
    float border_ink = smoothstep(0.88, 0.99, au);
    col = mix(col, vec3(0.03, 0.04, 0.06), border_ink * 0.72);

    // Apply baked weave crossing ambient occlusion shadow
    float ao_pow = mix(1.0, clamp(ao, 0.16, 1.0), clamp(weave_depth * 0.85, 0.0, 1.0));
    return col * ao_pow;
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

    float sc = mix(0.32, 1.0, smoothstep(0.0, 1.0, open)) + max(open - 1.0, 0.0) * 0.35;
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);
    float env = (1.0 - smoothstep(1.28, 1.63, r)) * vis;

    // NONZERO twist (0.42) matching [wheel].twist and [wheel].open_turn (0.5236)
    float turn = (1.0 - open) * 0.5236 + 0.42 * (length(p) - 0.7);
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = 0.5 * max(s.width, 0.001);
    float su = clamp(s.angle / half_w, -1.0, 1.0);
    float phi = su * 3.14159265;

    // Dynamic mouse-tracking architectural studio spotlight
    vec2 m_dir = mix(vec2(cos(time * 0.38) * 0.42, sin(time * 0.31) * 0.42 + 0.35),
                     clamp(mouse, vec2(-1.1), vec2(1.1)) * 0.85, mouse_on);
    vec3 ldir = normalize(vec3(m_dir, 0.92));

    // Single metallic chrome backdrop reflection sample
    vec3 env_c = backdrop(p * 0.92 + m_dir * 0.06, 0.38);

    // Local tangent basis around the ring
    vec2 rad_dir = (rq > 0.0001) ? (q / rq) : vec2(0.0, 1.0);
    vec2 cw_tang = vec2(rad_dir.y, -rad_dir.x);
    float ang_g = safe_atan(q.x, q.y) - (1.0 - open) * 0.5236;

    // --- GEOMETRY OF INTERLOCKING BRAIDED METALLIC RIBBONS (ADAPTS TO COUNT 2..12) ---
    // 1. Primary Twisted Slice Ribbon A (follows exact twist = 0.42 spiral, 0.435 .. 0.975)
    float c_phi = cos(phi);
    float s_phi = sin(phi);
    float r_slice_in = 0.435;
    float r_slice_out = 0.975 + 0.032 * hp;
    float seam_arc = (half_w - abs(s.angle)) * rq;
    float d_slice_rad = max(r_slice_in - rq, rq - r_slice_out);
    float d_slice = max(d_slice_rad, 0.012 - seam_arc);
    // Smoothly undulating Escher z-elevation so crossings at inner & outer braids are 100% seamless
    float z_slice = mix(0.52 * s_phi, 0.52 * c_phi, smoothstep(0.54, 0.86, rq)) + 0.08 * h;

    // 2. Outer Braided Wreath Pair B1 & B2 (1 full continuous braid cycle per slice!)
    //    B1 & B2 cross at phi = +-PI/2 with opposite z (+0.95 vs -0.95), and weave over/under Slice A!
    float amp_b = 0.084;
    float r_b_mid = 1.00;
    float hw_b = 0.056;

    float r_b1 = r_b_mid + amp_b * c_phi;
    float slope_b1 = (-amp_b * s_phi * 3.14159265) / max(half_w * max(rq, 0.2), 0.001);
    float inv_len_b1 = 1.0 / sqrt(1.0 + slope_b1 * slope_b1);
    float sd_b1 = (rq - r_b1) * inv_len_b1;
    float d_b1 = abs(sd_b1) - hw_b;
    float z_b1 = s_phi * 0.95;

    float r_b2 = r_b_mid - amp_b * c_phi;
    float slope_b2 = (amp_b * s_phi * 3.14159265) / max(half_w * max(rq, 0.2), 0.001);
    float inv_len_b2 = 1.0 / sqrt(1.0 + slope_b2 * slope_b2);
    float sd_b2 = (rq - r_b2) * inv_len_b2;
    float d_b2 = abs(sd_b2) - hw_b;
    float z_b2 = -s_phi * 0.95;

    // 3. Inner Collar Braided Pair C1 & C2 framing center medallion (0.39 .. 0.53)
    float amp_c = 0.040;
    float r_c_mid = 0.442;
    float hw_c = 0.036;

    float r_c1 = r_c_mid + amp_c * s_phi;
    float slope_c1 = (amp_c * c_phi * 3.14159265) / max(half_w * max(rq, 0.2), 0.001);
    float inv_len_c1 = 1.0 / sqrt(1.0 + slope_c1 * slope_c1);
    float sd_c1 = (rq - r_c1) * inv_len_c1;
    float d_c1 = abs(sd_c1) - hw_c;
    float z_c1 = c_phi * 0.95;

    float r_c2 = r_c_mid - amp_c * s_phi;
    float slope_c2 = (-amp_c * c_phi * 3.14159265) / max(half_w * max(rq, 0.2), 0.001);
    float inv_len_c2 = 1.0 / sqrt(1.0 + slope_c2 * slope_c2);
    float sd_c2 = (rq - r_c2) * inv_len_c2;
    float d_c2 = abs(sd_c2) - hw_c;
    float z_c2 = -c_phi * 0.95;

    // Combined sculptural silhouette SDF for soft cast ambient shadow
    float d_all = min(d_slice, min(min(d_b1, d_b2), min(d_c1, d_c2)));

    vec4 o = vec4(0.0);

    // Sculptural Escher drop shadow beneath the braided wreath
    float drop_sh = exp(-max(d_all, 0.0) * 6.8) * (desktop ? 0.54 : 0.40) * env;
    lay(o, vec3(0.012, 0.016, 0.024), drop_sh);

    // Compute ribbon colors & baked weave crossing AO shadows
    float sh_reach = 0.068 * clamp(weave_depth, 0.2, 1.8);

    // Slice A shading (baked shadows from any braid strand currently OVER Slice A)
    float ao_slice = 1.0;
    float b1_over_a = smoothstep(-0.08, 0.26, z_b1 - z_slice);
    float b2_over_a = smoothstep(-0.08, 0.26, z_b2 - z_slice);
    float c1_over_a = smoothstep(-0.08, 0.26, z_c1 - z_slice);
    float c2_over_a = smoothstep(-0.08, 0.26, z_c2 - z_slice);
    ao_slice *= mix(1.0, smoothstep(-0.008, sh_reach, d_b1), b1_over_a);
    ao_slice *= mix(1.0, smoothstep(-0.008, sh_reach, d_b2), b2_over_a);
    ao_slice *= mix(1.0, smoothstep(-0.006, sh_reach * 0.85, d_c1), c1_over_a);
    ao_slice *= mix(1.0, smoothstep(-0.006, sh_reach * 0.85, d_c2), c2_over_a);

    // Unpicked twisted slice ribbon: deep satin gunmetal steel (high contrast for bright text)
    // Picked twisted slice ribbon: burnished luminous champagne-gold (high contrast for dark text_picked)
    vec3 slice_unpicked = ribbon_col * 0.72;
    vec3 slice_picked = mix(accent * 0.94, min(accent * 1.18 + vec3(0.12, 0.08, 0.02), vec3(1.0)), 0.45);
    vec3 slice_base = mix(slice_unpicked, slice_picked, h);
    vec2 slice_tang = normalize(rad_dir + cw_tang * (0.42 * rq));
    float slice_u = clamp(su * 1.04, -1.0, 1.0);
    vec2 ring_dir = vec2(cos(ang_g), sin(ang_g));
    vec2 grain_slice = vec2(rq * 3.8 + s.id * 1.3, s.id * 0.7);
    vec3 col_slice = shade_metal_ribbon(slice_base, slice_u, grain_slice, slice_tang, ldir, env_c, ao_slice, z_slice, h);

    // Subtle matte contrast dampening near label_radius on unpicked slices so labels read crisply
    float label_zone = exp(-sq((rq - 0.70) / 0.14));
    col_slice *= mix(1.0, mix(0.84, 1.04, h), label_zone);

    // Outer Braid B1 shading (baked shadow from B2 and Slice A whenever they pass over B1)
    float ao_b1 = 1.0;
    ao_b1 *= mix(1.0, smoothstep(-0.008, sh_reach, d_b2), smoothstep(-0.10, 0.28, z_b2 - z_b1));
    ao_b1 *= mix(1.0, smoothstep(-0.008, sh_reach, d_slice), smoothstep(-0.10, 0.28, z_slice - z_b1));
    vec3 b1_base = mix(weave_col * 0.86, mix(weave_col, accent, 0.58), h * 0.65);
    vec2 tang_b1 = normalize(cw_tang + rad_dir * slope_b1);
    vec3 col_b1 = shade_metal_ribbon(b1_base, clamp(sd_b1 / hw_b, -1.0, 1.0), ring_dir * 3.2 + vec2(0.4, -0.7), tang_b1, ldir, env_c, ao_b1, z_b1, h * 0.6);

    // Outer Braid B2 shading (darker forged titanium-slate contrast alloy)
    float ao_b2 = 1.0;
    ao_b2 *= mix(1.0, smoothstep(-0.008, sh_reach, d_b1), smoothstep(-0.10, 0.28, z_b1 - z_b2));
    ao_b2 *= mix(1.0, smoothstep(-0.008, sh_reach, d_slice), smoothstep(-0.10, 0.28, z_slice - z_b2));
    vec3 b2_base = mix(mix(ribbon_col, weave_col, 0.45), mix(accent * 0.78, weave_col, 0.35), h * 0.55);
    vec2 tang_b2 = normalize(cw_tang + rad_dir * slope_b2);
    vec3 col_b2 = shade_metal_ribbon(b2_base, clamp(sd_b2 / hw_b, -1.0, 1.0), ring_dir * 3.2 + vec2(2.3, 1.5), tang_b2, ldir, env_c, ao_b2, z_b2, h * 0.5);

    // Inner Braid C1 & C2 shading
    float ao_c1 = 1.0;
    ao_c1 *= mix(1.0, smoothstep(-0.006, sh_reach * 0.85, d_c2), smoothstep(-0.10, 0.28, z_c2 - z_c1));
    ao_c1 *= mix(1.0, smoothstep(-0.006, sh_reach * 0.85, d_slice), smoothstep(-0.10, 0.28, z_slice - z_c1));
    vec3 c1_base = mix(weave_col * 0.90, accent * 0.95, h * 0.55);
    vec2 tang_c1 = normalize(cw_tang + rad_dir * slope_c1);
    vec3 col_c1 = shade_metal_ribbon(c1_base, clamp(sd_c1 / hw_c, -1.0, 1.0), ring_dir * 2.4 + vec2(-1.2, 0.9), tang_c1, ldir, env_c, ao_c1, z_c1, h * 0.5);

    float ao_c2 = 1.0;
    ao_c2 *= mix(1.0, smoothstep(-0.006, sh_reach * 0.85, d_c1), smoothstep(-0.10, 0.28, z_c1 - z_c2));
    ao_c2 *= mix(1.0, smoothstep(-0.006, sh_reach * 0.85, d_slice), smoothstep(-0.10, 0.28, z_slice - z_c2));
    vec3 c2_base = mix(mix(ribbon_col, weave_col, 0.38), accent * 0.72, h * 0.55);
    vec2 tang_c2 = normalize(cw_tang + rad_dir * slope_c2);
    vec3 col_c2 = shade_metal_ribbon(c2_base, clamp(sd_c2 / hw_c, -1.0, 1.0), ring_dir * 2.4 + vec2(1.7, -2.1), tang_c2, ldir, env_c, ao_c2, z_c2, h * 0.4);

    // True depth-ordered over/under compositing (back pass -> middle slice -> front pass)
    float m_slice = cover(d_slice) * vis;
    float m_b1 = cover(d_b1) * env;
    float m_b2 = cover(d_b2) * env;
    float m_c1 = cover(d_c1) * vis;
    float m_c2 = cover(d_c2) * vis;

    // Pass 1: Strands tucked UNDER Slice A (z < z_slice)
    if (z_b1 <= z_b2) {
        if (z_b1 < z_slice) { lay(o, col_b1, m_b1); }
        if (z_b2 < z_slice) { lay(o, col_b2, m_b2); }
    } else {
        if (z_b2 < z_slice) { lay(o, col_b2, m_b2); }
        if (z_b1 < z_slice) { lay(o, col_b1, m_b1); }
    }
    if (z_c1 <= z_c2) {
        if (z_c1 < z_slice) { lay(o, col_c1, m_c1); }
        if (z_c2 < z_slice) { lay(o, col_c2, m_c2); }
    } else {
        if (z_c2 < z_slice) { lay(o, col_c2, m_c2); }
        if (z_c1 < z_slice) { lay(o, col_c1, m_c1); }
    }

    // Pass 2: Twisted Slice Ribbon A (with high opacity for crisp readability over any desktop)
    lay(o, col_slice, m_slice * (desktop ? 0.99 : 0.97));

    // Pass 3: Strands arching OVER Slice A (z >= z_slice), sorted against each other!
    if (z_b1 <= z_b2) {
        if (z_b1 >= z_slice) { lay(o, col_b1, m_b1); }
        if (z_b2 >= z_slice) { lay(o, col_b2, m_b2); }
    } else {
        if (z_b2 >= z_slice) { lay(o, col_b2, m_b2); }
        if (z_b1 >= z_slice) { lay(o, col_b1, m_b1); }
    }
    if (z_c1 <= z_c2) {
        if (z_c1 >= z_slice) { lay(o, col_c1, m_c1); }
        if (z_c2 >= z_slice) { lay(o, col_c2, m_c2); }
    } else {
        if (z_c2 >= z_slice) { lay(o, col_c2, m_c2); }
        if (z_c1 >= z_slice) { lay(o, col_c1, m_c1); }
    }

    // Warm gilded rim gleam on picked twisted ribbon
    float pick_aura = hp * m_slice * (0.12 + 0.14 * smoothstep(0.65, 1.0, abs(slice_u)));
    o.rgb += accent * pick_aura * 0.32;

    // Sculpted recessed Escher obsidian-gunmetal center hub (0.0 .. 0.39) for crisp center text
    float d_hub = rq - 0.388;
    float hub_m = cover(d_hub) * vis;
    if (hub_m > 0.001) {
        vec3 hub_core = vec3(0.048, 0.062, 0.088);
        vec3 hub_rim = mix(hub_core, ribbon_col * 0.65, smoothstep(0.18, 0.38, rq));
        // Subtle Escher stepped optical bevel rings near hub perimeter
        float ring_e = exp(-abs(rq - 0.34) * 95.0) * 0.32;
        float twist_lines = 0.5 + 0.5 * sin(ang_g * max(count, 2.0) * 2.0 + rq * 22.0);
        hub_rim += weave_col * (ring_e + twist_lines * smoothstep(0.27, 0.37, rq) * 0.08);
        lay(o, hub_rim, hub_m * (desktop ? 0.995 : 0.98));
    }

    // Fine chamfered metallic collar bordering the center hub
    float d_collar = abs(rq - 0.388) - 0.009;
    lay(o, weave_col * 0.85, cover(d_collar) * vis * 0.92);

    // Gilded progress arc inlaid along the hub collar
    float prog_m = progress_arc(p, 0.388 * sc, 0.012 * sc) * vis;
    lay(o, mix(accent, vec3(1.0, 0.95, 0.78), 0.28), prog_m);
    o.rgb += accent * prog_m * 0.32;

    o.a = clamp(o.a, 0.0, 1.0);
    return o;
}
