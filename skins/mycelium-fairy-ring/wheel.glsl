float safe_atan(float y, float x) {
    return atan(y, (abs(x) < 0.00001 && abs(y) < 0.00001) ? 0.00001 : x);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 loam = vec3(0.039, 0.071, 0.051);
    vec3 shade = vec3(0.020, 0.038, 0.027);
    vec3 col = mix(loam, shade, smoothstep(0.20, 1.55, r));

    float mist = fbm(p * 2.2 + vec2(time * 0.04, -time * 0.03));
    col += vec3(0.024, 0.065, 0.040) * smoothstep(0.32, 0.86, mist) * (1.0 - smoothstep(0.55, 1.65, r));

    // Distant woodland twilight spore bokeh
    vec2 cell = floor(p * 7.5 + vec2(sin(time * 0.25) * 0.4, -time * 0.18));
    vec2 fuv = fract(p * 7.5 + vec2(sin(time * 0.25) * 0.4, -time * 0.18)) - 0.5;
    float h0 = hash(cell);
    vec2 off = (vec2(h0, fract(h0 * 29.7)) - 0.5) * 0.65;
    float tw = 0.5 + 0.5 * sin(time * 2.2 + h0 * 24.0);
    float sp = (1.0 - smoothstep(0.02, 0.12, length(fuv - off))) * step(0.82, h0) * tw;
    col += vec3(0.28, 0.68, 0.36) * sp * 0.18;
    return col;
}

// Evaluates a single miniature glowing woodland mushroom cap + stem in local (x_arc, y_rad) coords
vec4 eval_mushroom(vec2 lp, float cap_r, float stem_h, float h_val, float seed) {
    // Stem sits at x = 0, y from -0.02 up to stem_h
    float stem_w = cap_r * 0.26;
    float stem_bend = sin(lp.y * 18.0 + seed * 6.0) * cap_r * 0.08;
    float d_stem_x = abs(lp.x - stem_bend) - stem_w;
    float d_stem_y = max(-0.025 - lp.y, lp.y - stem_h);
    float d_stem = max(d_stem_x, d_stem_y);

    // Plump domed cap resting at y = stem_h
    vec2 cp = vec2(lp.x, (lp.y - stem_h) * 1.28);
    float cap_shape = length(cp - vec2(0.0, cap_r * 0.10)) - cap_r;
    // Slightly flared bell underside cut cleanly at y = stem_h - cap_r * 0.16
    float d_cap = max(cap_shape, (stem_h - cap_r * 0.14) - lp.y);

    float stem_cov = cover(d_stem);
    float cap_cov = cover(d_cap);

    // Returns (cap_cov, stem_cov, gill_glow, dome_light)
    float gill = (1.0 - smoothstep(0.0, cap_r * 0.42, abs(lp.y - (stem_h - cap_r * 0.06))))
               * (1.0 - smoothstep(cap_r * 0.65, cap_r * 1.05, abs(lp.x)))
               * (0.6 + 0.4 * sin(lp.x / max(cap_r, 0.001) * 26.0));
    float dome_hi = clamp(1.0 - length(cp - vec2(-cap_r * 0.24, cap_r * 0.42)) / max(cap_r * 1.15, 0.001), 0.0, 1.0);
    float spots = smoothstep(0.68, 0.90, noise(lp * 32.0 + vec2(seed * 11.3, seed * 5.7)));
    float dome_val = clamp(dome_hi * 0.78 + spots * 0.28 + 0.22 * h_val, 0.0, 1.0);
    return vec4(cap_cov, stem_cov, gill, dome_val);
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
    float outer_fade = 1.0 - smoothstep(1.25, 1.63, r);
    float px = 1.0 / max(radius, 1.0);

    Slice s = slice_at(p, (1.0 - open) * 0.34);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(s.angle / half_w, -1.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    float id_prev = mod(s.id - 1.0 + count, count);
    float id_next = mod(s.id + 1.0, count);
    float h_adj = max(clamp(heat(id_prev), 0.0, 1.0), clamp(heat(id_next), 0.0, 1.0));

    float seam_d = (half_w - abs(s.angle)) * r_u;
    float arc_x = s.angle * r_u;
    float arc_half = half_w * r_u;

    // 2 core FBM fields reused across bark silhouette, moss cushions, mycelium web, and wood grain
    float f_bark = fbm(p * 3.8 + vec2(1.7, -2.3));
    float f_moss = fbm(p * 7.2 + vec2(f_bark * 1.15, -f_bark * 0.85));

    // Organic gnarled bark & mossy cushion outer perimeter (tapers hover cleanly at u = +-1.0)
    float lobe_swell = 0.036 * cos(u * 3.14159265);
    float hover_env = 0.5 + 0.5 * cos(u * 3.14159265);
    float gnarled = (f_bark - 0.5) * 0.072 + (f_moss - 0.5) * 0.026;
    float outer_r = 1.02 + lobe_swell + gnarled + 0.056 * h_pop * hover_env;
    float d_ring = r_u - outer_r;
    float inner_r = 0.388;

    // Mouse woodland lantern position
    vec2 lantern = mix(vec2(-0.52, 0.65), mouse, 0.82 * mouse_on);
    float lantern_d = length(p - lantern);
    float lantern_falloff = 0.55 + 0.65 * exp(-lantern_d * lantern_d * 2.2);

    // 1. Damp earth shadow halo under fairy ring
    float earth_shad = (1.0 - smoothstep(-0.04, 0.25, d_ring)) * outer_fade * vis;
    lay(o, vec3(0.015, 0.025, 0.018), earth_shad * (desktop ? 0.64 : 0.48));

    // Soft bioluminescent forest haze radiating from picked sector
    float bio_haze = exp(-max(d_ring, 0.0) * 10.5) * (0.14 + 0.40 * h_pop) * outer_fade * vis;
    o.rgb += mix(spore_glow, accent, 0.38) * bio_haze * (0.20 + 0.44 * h);

    // 2. Main Wet Moss & Glowing Mycelium Fairy Ring
    float ring_cov = cover(d_ring) * vis;
    if (ring_cov > 0.0001) {
        float edge_in = max(outer_r - r_u, 0.0);
        float label_zone = 1.0 - smoothstep(0.11, 0.23, abs(r_u - 0.69));

        // Organic rough bark collar along outer rim
        float bark_w = 0.118 + 0.025 * (f_bark - 0.5);
        float bark_mask = 1.0 - smoothstep(bark_w - 0.032, bark_w + 0.014, edge_in);
        float bark_furrow = 0.5 + 0.5 * sin(safe_atan(p.x, p.y) * 34.0 + f_bark * 9.0 + r_u * 14.0);
        vec3 bark_col = mix(vec3(0.095, 0.068, 0.048), vec3(0.195, 0.140, 0.098), bark_furrow * 0.72 + f_moss * 0.28);
        // Emerald moss tufts creeping over the gnarled bark rim
        float bark_moss = smoothstep(0.52, 0.76, f_moss + 0.18 * h);
        bark_col = mix(bark_col, moss_col * 0.85, bark_moss * 0.55);

        // Plush wet moss & humus interior bed
        float moss_tuft = noise(p * 26.0 + vec2(f_moss * 2.0, -f_bark * 2.0));
        vec3 humus = vec3(0.045, 0.088, 0.058);
        vec3 moss_bed = mix(humus, moss_col * 0.68, smoothstep(0.24, 0.78, f_moss));
        moss_bed *= (0.84 + 0.28 * moss_tuft) * (0.85 + 0.22 * lantern_falloff);

        // Glowing subsurface mycelium network (domain-warped branching ridge filaments)
        float hypha_a = 1.0 - smoothstep(0.02, 0.14, abs(sin(r_u * 18.0 + f_bark * 7.5 + s.angle * 5.0)));
        float hypha_b = 1.0 - smoothstep(0.02, 0.12, abs(sin(arc_x * 24.0 - f_moss * 6.8 + r_u * 9.0)));
        float seam_root = (1.0 - smoothstep(0.006, 0.028, seam_d)) * smoothstep(inner_r, inner_r + 0.06, r_u);
        float hyphae = clamp(hypha_a * 0.65 + hypha_b * 0.55 + seam_root * 0.95, 0.0, 1.0);

        // Bio-electric nutrient pulse flowing outward from heartwood to mushrooms
        float pulse_wave = 0.52 + 0.48 * sin(r_u * 15.0 - time * (2.6 + 2.4 * h) + s.id * 1.5);
        float pulse_adj = h_adj * (1.0 - smoothstep(0.0, 0.14, seam_d)) * 0.45;
        vec3 hypha_col = mix(spore_glow, accent, 0.35 + 0.25 * pulse_wave);

        // Unpicked bed keeps deep contrasty woodland velvet behind label_radius
        vec3 unpicked_col = moss_bed;
        unpicked_col += hypha_col * hyphae * (0.14 + 0.16 * pulse_wave + pulse_adj) * (1.0 - 0.52 * label_zone);
        unpicked_col = mix(unpicked_col, min(unpicked_col, vec3(0.11, 0.21, 0.14)), label_zone * 0.58);

        // Picked slice: bioluminescent fairy-ring bloom surging with warm luminous spore-mint light
        vec3 picked_bed = mix(spore_glow, vec3(0.90, 0.99, 0.78), 0.52);
        picked_bed = mix(picked_bed, mix(accent, vec3(0.96, 1.0, 0.85), 0.45), 0.35 * pulse_wave);
        // Subtle darker organic moss & hyphal lace filigree for rich depth while keeping >12:1 text contrast
        picked_bed *= (0.90 + 0.12 * f_moss);
        picked_bed = mix(picked_bed, vec3(0.68, 0.96, 0.64), hyphae * 0.28 * (1.0 - 0.65 * label_zone));

        vec3 surf_col = mix(unpicked_col, picked_bed, h);
        surf_col = mix(surf_col, bark_col * (1.0 + 0.25 * h), bark_mask * 0.94);

        // Glowing mossy cleft veins along slice seams
        float cleft_line = (1.0 - smoothstep(0.004, 0.016, seam_d)) * smoothstep(inner_r, inner_r + 0.05, r_u);
        vec3 cleft_col = mix(mix(spore_glow * 0.72, accent, 0.4), vec3(0.14, 0.36, 0.20), h * 0.65);
        surf_col = mix(surf_col, cleft_col, cleft_line * (0.65 + 0.25 * h));

        // Wet dew micro-glints catching the mouse lantern
        float dew_glint = pow(max(moss_tuft, 0.0), 10.0) * smoothstep(0.55, 0.92, f_moss) * wet_sheen * lantern_falloff;
        surf_col += mix(vec3(0.62, 0.96, 0.78), vec3(1.0, 0.98, 0.82), h) * dew_glint * (0.55 - 0.35 * label_zone * (1.0 - h));

        lay(o, surf_col, ring_cov * 0.97);
        o.rgb += hypha_col * hyphae * (0.04 + 0.14 * h) * (1.0 - 0.75 * label_zone) * ring_cov * outer_fade;
    }

    // 3. Sculpted Tiny Luminous Woodland Mushroom Caps Ringing the Bark Perimeter
    if (mushrooms_on && r_u > 0.84) {
        float base_cap = min(arc_half * 0.24, 0.072);
        // 3 fairy toadstools per slice: central hero + 2 flanking tiny buds
        for (int i = 0; i < 3; i++) {
            float fi = float(i) - 1.0;
            float u_m = fi * 0.56 + 0.06 * sin(s.id * 3.1 + float(i) * 2.2);
            float sc = (i == 1) ? 1.08 : (i == 0 ? 0.76 : 0.68);
            float cap_r = base_cap * sc * (1.0 + 0.16 * h_pop);
            float stem_h = cap_r * (0.78 + 0.22 * h_pop);
            float rim_anchor = outer_r - 0.032 - abs(fi) * 0.022;
            vec2 lp = vec2((u - u_m) * arc_half, r_u - rim_anchor);

            vec4 msh = eval_mushroom(lp, cap_r, stem_h, h, s.id * 3.0 + float(i));
            float m_stem = msh.y * outer_fade * vis;
            float m_cap = msh.x * outer_fade * vis;
            float m_gill = msh.z * outer_fade * vis;
            float m_dome = msh.w;

            if (m_stem > 0.0001) {
                vec3 st_col = mix(vec3(0.45, 0.62, 0.44), mix(spore_glow, vec3(0.95, 1.0, 0.84), 0.55), 0.35 + 0.55 * h);
                lay(o, st_col, m_stem * 0.95);
            }
            if (m_cap > 0.0001) {
                vec3 cap_dark = mix(moss_col * 0.75 + vec3(0.06, 0.24, 0.18), spore_glow * 0.72, 0.42 + 0.35 * h);
                vec3 cap_lit = mix(spore_glow, mix(accent, vec3(0.98, 1.0, 0.88), 0.48), 0.40 + 0.45 * h);
                vec3 cap_col = mix(cap_dark, cap_lit, m_dome);
                cap_col += vec3(0.32, 0.44, 0.30) * m_gill * (0.45 + 0.55 * h);
                lay(o, cap_col, m_cap * 0.97);
                o.rgb += mix(spore_glow, accent, 0.38) * (m_cap * (0.14 + 0.36 * h) + m_gill * 0.22) * outer_fade;
            }
        }
    }

    // 4. Drifting Bioluminescent Spores Floating Around the Fairy Ring
    if (spore_drift > 0.01 && r_u > 0.86) {
        float sp_accum = 0.0;
        for (int k = 0; k < 2; k++) {
            float fk = float(k);
            float cells_a = 24.0 + 14.0 * fk;
            float radial_speed = (0.16 + 0.09 * fk) * time;
            float ang_s = safe_atan(p.x, p.y) + sin(time * (0.5 + 0.25 * fk) + r_u * 4.0) * 0.16;
            vec2 sp_grid = vec2((ang_s / TAU + 0.5) * cells_a, (r_u - radial_speed) * (7.0 + 3.0 * fk));
            vec2 cid = floor(sp_grid);
            cid.x = mod(cid.x + cells_a, cells_a);
            vec2 cf = fract(sp_grid) - 0.5;
            float sh = hash(cid + vec2(fk * 19.3, 4.7));
            vec2 off = (vec2(sh, fract(sh * 43.1)) - 0.5) * 0.58;
            float tw = 0.45 + 0.55 * sin(time * (2.8 + 2.0 * sh) + sh * 31.0);
            float sp_sz = 0.07 + 0.07 * fract(sh * 13.7);
            float dot_s = (1.0 - smoothstep(sp_sz * 0.25, sp_sz, length(cf - off))) * step(0.56 - 0.18 * clamp(spore_drift, 0.0, 1.5), sh);
            float band = smoothstep(0.92, 1.08, r_u) * (1.0 - smoothstep(1.30, 1.58, r_u));
            sp_accum += dot_s * tw * band * (0.75 + 0.85 * h);
        }
        float sp_val = clamp(sp_accum * spore_drift, 0.0, 1.4) * outer_fade * vis;
        if (sp_val > 0.001) {
            vec3 sp_col = mix(spore_glow, mix(accent, vec3(1.0, 0.98, 0.82), 0.5), 0.48);
            lay(o, sp_col, clamp(sp_val * 0.72, 0.0, 0.90));
            o.rgb += sp_col * sp_val * 0.42 * outer_fade;
        }
    }

    // 5. Center Ancient Heartwood Cross-Section (0.0 .. 0.388)
    float d_hub = r_u - inner_r;
    float hub_cov = cover(d_hub) * vis;
    if (hub_cov > 0.0001) {
        // Concentric dark-walnut annual growth rings warped gently by f_bark
        float ring_r = r_u + (f_bark - 0.5) * 0.036;
        float growth = 0.5 + 0.5 * sin(ring_r * 68.0);
        vec3 wood_dark = vec3(0.056, 0.040, 0.028);
        vec3 wood_grain = vec3(0.105, 0.074, 0.050);
        vec3 hub_col = mix(wood_dark, wood_grain, growth * 0.65);

        // Damp mossy inner cambium rim around outer edge of heartwood
        float cambium = smoothstep(inner_r - 0.055, inner_r - 0.006, r_u);
        hub_col = mix(hub_col, moss_col * 0.42, cambium * 0.62);

        // Strictly opaque & dark walnut so text_center (#f6f7dc) maintains >15:1 contrast
        lay(o, hub_col, hub_cov * 0.98);
    }

    // Glowing hyphal cambium ring + progress_arc
    float bezel = (1.0 - smoothstep(0.003, 0.015, abs(d_hub))) * vis;
    lay(o, mix(moss_col * 1.4, spore_glow, 0.48), bezel * 0.86);

    float prog = progress_arc(p, 0.388 * pop, 0.016) * vis;
    if (prog > 0.0001) {
        vec3 prog_col = mix(spore_glow, accent, 0.55) * 1.08;
        lay(o, prog_col, prog * 0.98);
        o.rgb += spore_glow * prog * 0.28 * outer_fade;
    }

    return o;
}
