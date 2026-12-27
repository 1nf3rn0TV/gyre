float sq(float x) {
    return x * x;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 plum = vec3(0.086, 0.024, 0.133);
    vec3 wine = vec3(0.165, 0.035, 0.195);
    float swirl = fbm(p * 1.35 + vec2(sin(time * 0.12) * 0.3, -time * 0.08));
    vec3 col = mix(plum, wine, swirl * 0.62 * exp(-r * r * 0.32));
    // Soft ambient bottom-coil lava warmth in preview background
    float warm = exp(-length(p - vec2(0.0, -0.75)) * 1.6);
    col += vec3(0.20, 0.06, 0.02) * warm * 0.32;
    return max(col, vec3(0.0));
}

// Analytical 2D buoyant metaball lava field (returns vec3(grad.x, grad.y, potential))
vec3 lava_metaballs(vec2 q, float g_scale, vec2 m_pt, float m_on) {
    float val = 0.0;
    vec2 grad = vec2(0.0);

    for (int i = 0; i < 9; i++) {
        float fi = float(i);
        float seed_a = fi * 1.73 + 0.45;
        float seed_b = fi * 2.41 + 1.18;
        float spd = 0.24 + 0.055 * fract(sin(seed_a * 13.7) * 437.5);
        float phase = time * spd + fi * 0.698;

        // Smooth buoyant convection: rises slowly through middle, loops gently on sides
        float cy = sin(phase) * 0.82;
        float side_bias = (mod(fi, 2.0) < 0.5) ? -1.0 : 1.0;
        float cx = cos(phase * 0.65 + seed_b) * (0.58 + 0.22 * sin(seed_a)) + side_bias * 0.16 * cos(phase);

        // Keep globs circulating lushly through the ring chamber (0.45 .. 0.96)
        vec2 c = vec2(cx, cy);
        float cl = length(c);
        if (cl < 0.46) {
            c = (cl > 0.001 ? (c / cl) : vec2(cos(seed_a), sin(seed_a))) * 0.54;
        }
        if (cl > 0.96) {
            c = (c / cl) * 0.94;
        }

        // Gentle thermal drift toward mouse cursor warmth
        if (m_on > 0.01) {
            vec2 to_m = m_pt - c;
            float md = length(to_m);
            c += to_m * (0.14 * m_on * exp(-md * md * 1.4));
        }

        // Viscous vertical tear-drop elongation while rising, flattening near top/bottom
        float rising = cos(phase);
        float stretch_y = 1.0 - 0.16 * abs(rising) + 0.14 * abs(cy);
        float stretch_x = 1.0 / max(stretch_y, 0.55);
        vec2 sc_axes = vec2(stretch_x, stretch_y);

        float rad = (0.155 + 0.058 * fract(sin(seed_b * 19.3) * 219.1)) * g_scale;
        vec2 dv = (q - c) * sc_axes;
        float r2 = dot(dv, dv) + 0.016;
        float k = (rad * rad) / r2;
        val += k;
        grad += (-2.0 * k / r2) * dv * sc_axes;
    }

    // Extra responsive warm wax bud following cursor directly inside the glass chamber
    if (m_on > 0.01) {
        float ml = length(m_pt);
        vec2 mc = m_pt;
        if (ml < 0.48 && ml > 0.001) {
            mc = (m_pt / ml) * 0.50;
        }
        if (ml > 0.95) {
            mc = (m_pt / ml) * 0.95;
        }
        float rad_m = 0.16 * g_scale * m_on;
        vec2 dm = q - mc;
        float r2m = dot(dm, dm) + 0.018;
        float km = (rad_m * rad_m) / r2m;
        val += km;
        grad += (-2.0 * km / r2m) * dm;
    }

    return vec3(grad, val);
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
    float env = (1.0 - smoothstep(1.26, 1.63, r)) * vis;

    float turn = (1.0 - open) * 0.4712;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = 0.5 * max(s.width, 0.001);
    float su = clamp(s.angle / half_w, -1.0, 1.0);

    // Retro 60s scalloped mod-flower petal silhouette (adapts seamlessly to any count 2..12!)
    float petal_cos = max(cos(su * 1.5707963), 0.0);
    float petal_lobe = pow(max(petal_cos, 0.0001), 0.68);
    float swell = 0.068 * hp * petal_lobe;
    float r_chamber = 0.895 + 0.185 * petal_lobe + swell;
    float bezel_w = 0.068;
    float r_outer = r_chamber + bezel_w;

    float d_chamber = rq - r_chamber;
    float d_outer = rq - r_outer;

    vec4 o = vec4(0.0);

    // Warm groovy magenta-tangerine ambient lava lamp halo + floating bokeh micro-bubbles
    float halo_d = max(d_outer, 0.0);
    float drop_sh = exp(-halo_d * 5.8) * (desktop ? 0.52 : 0.38) * env;
    lay(o, vec3(0.04, 0.01, 0.06), drop_sh);

    vec3 halo_tint = mix(wax_col, accent, 0.38 + 0.52 * h);
    float lamp_halo = exp(-halo_d * 3.6) * (0.20 + 0.24 * hp) * env;
    o.rgb += halo_tint * lamp_halo * 0.55;

    // Tiny buoyant psychedelic outer bokeh bubbles drifting softly around the petals
    for (int i = 0; i < 6; i++) {
        float fi = float(i);
        float ba = fi * 1.0472 + time * (0.14 + 0.03 * mod(fi, 3.0));
        float br = 1.24 + 0.12 * sin(time * 0.55 + fi * 2.1);
        vec2 bc = vec2(sin(ba), cos(ba)) * br;
        float brad = 0.024 + 0.014 * sin(fi * 3.7 + time * 0.9);
        float bd = length(q - bc) - brad;
        float bm = cover(bd) * env;
        if (bm > 0.001) {
            vec2 bn = (q - bc) / max(brad, 0.001);
            float bglint = exp(-length(bn - vec2(-0.35, 0.40)) * 5.5);
            vec3 bcol = mix(wax_col, accent, mod(fi, 2.0) * 0.85) * 0.9 + vec3(1.0, 0.95, 0.85) * bglint * 0.7;
            lay(o, bcol, bm * 0.78);
        }
    }

    // Chunky sculpted 1960s creamy Bakelite/acrylic mod-flower bezel frame
    float bezel_m = cover(d_outer) * (1.0 - cover(rq - 0.39)) * vis;
    if (bezel_m > 0.001) {
        float t_bez = clamp((rq - r_chamber) / max(bezel_w, 0.001), 0.0, 1.0);
        float dome_p = sin(t_bez * 3.14159265);
        float top_light = 0.55 + 0.45 * clamp((q.y - q.x * 0.45) / max(r_outer, 0.1), -1.0, 1.0);
        vec3 bez_base = mix(bezel_col * 0.68, bezel_col * 1.06, dome_p * (0.72 + 0.34 * top_light));
        // Subtle groovy tangerine tint reflected into bezel along picked petal
        bez_base = mix(bez_base, mix(bezel_col, accent * 1.15, 0.52), h * 0.65);
        // Glossy molded-plastic specular ribbon along crest of flower bezel
        float bez_spec = pow(max(dome_p, 0.0), 6.0) * (0.35 + 0.65 * top_light);
        bez_base += vec3(1.0, 0.98, 0.92) * bez_spec * 0.48;
        // Crisp retro mod pinstripe ink border along outer & inner bezel edges
        float outer_lip = 1.0 - smoothstep(0.0, px * 3.2, abs(d_outer + 0.005));
        float inner_lip = 1.0 - smoothstep(0.0, px * 2.8, abs(d_chamber - 0.005));
        bez_base = mix(bez_base, fluid_col * 0.5, max(outer_lip * 0.65, inner_lip * 0.55));
        lay(o, bez_base, bezel_m * (desktop ? 0.99 : 0.98));
    }

    // Blown-glass Lava-Lamp Chamber interior (0.39 .. r_chamber)
    float chamber_m = cover(d_chamber) * (1.0 - cover(rq - 0.39)) * vis;
    if (chamber_m > 0.001) {
        vec2 m_clamped = clamp(mouse, vec2(-1.05), vec2(1.05));
        vec3 mb = lava_metaballs(q, glob_size, m_clamped, mouse_on);
        vec2 mb_grad = mb.xy;
        float mb_val = mb.z;

        // Soft heating-coil vertical temperature gradient (hot bottom -> cool velvet top)
        float heat_y = 1.0 - smoothstep(-1.05, 1.05, q.y);

        // Single glass refraction backdrop call
        vec3 bg_glass = backdrop(p * 0.92 + mb_grad * 0.012, 0.38);

        // Deep groovy viscous lamp fluid (rich dark plum on unpicked slices -> bright text contrast!)
        vec3 fl_top = fluid_col * 0.58;
        vec3 fl_bot = mix(fluid_col * 1.18, wax_col * 0.46, 0.45);
        vec3 fluid_u = mix(fl_top, fl_bot, heat_y);
        fluid_u = mix(fluid_u, bg_glass * 0.28 + fl_top * 0.72, glass_sheen ? (desktop ? 0.14 : 0.22) : 0.0);

        // Picked petal ignites with glowing heated tangerine-gold lava chamber fluid!
        vec3 fluid_p = mix(accent * 0.86, min(accent * 1.24 + vec3(0.18, 0.14, 0.02), vec3(1.0)), 0.35 + 0.45 * heat_y);
        vec3 base_fluid = mix(fluid_u, fluid_p, h);

        // Plump 3D metaball wax surface threshold & analytical subsurface normal
        float wax_iso = 0.86;
        float wax_mask = smoothstep(wax_iso - 0.08, wax_iso + 0.10, mb_val);
        float wax_edge = smoothstep(wax_iso - 0.18, wax_iso + 0.06, mb_val) * (1.0 - wax_mask);
        vec3 n_wax = normalize(vec3(-mb_grad * 0.15, 1.0));
        vec3 l_lamp = normalize(vec3(-0.28, 0.58, 0.80));
        float wax_diff = clamp(dot(n_wax, l_lamp), 0.0, 1.0);
        float wax_sub = clamp(dot(n_wax, vec3(0.0, -0.82, 0.57)), 0.0, 1.0);
        float wax_spec = pow(max(dot(reflect(-l_lamp, n_wax), vec3(0.0, 0.0, 1.0)), 0.0), 16.0);

        // Unpicked wax: luscious translucent berry-magenta (tempered softly over label lane for crisp text!)
        float label_zone = exp(-sq((rq - 0.70) / 0.15));
        vec3 wax_u_core = mix(wax_col * 0.56, mix(wax_col * 0.84, accent * 0.65, 0.32), 0.35 + 0.65 * wax_sub * heat_y);
        wax_u_core *= (0.72 + 0.42 * wax_diff);
        wax_u_core += vec3(1.0, 0.84, 0.90) * wax_spec * 0.28;
        wax_u_core *= mix(1.0, 0.72, label_zone);

        // Picked wax: incandescent hot honey-tangerine & golden-lemon buoyant globs (>10:1 vs dark text_picked!)
        vec3 wax_p_core = mix(accent * 1.05, vec3(1.0, 0.90, 0.48), 0.42 + 0.48 * wax_sub);
        wax_p_core *= (0.88 + 0.22 * wax_diff);
        wax_p_core += vec3(1.0, 0.98, 0.86) * wax_spec * 0.34;

        vec3 wax_c = mix(wax_u_core, wax_p_core, h);

        // Soft subsurface scattering halo around oozing wax globs in the viscous fluid
        vec3 sss_halo = mix(wax_col * 0.75, vec3(1.0, 0.85, 0.35), h);
        vec3 chamber_col = base_fluid + sss_halo * wax_edge * 0.38;
        chamber_col = mix(chamber_col, wax_c, wax_mask * 0.92);

        // Retro mod curved glass divider seams between petals (adapts to count 2..12)
        float seam_arc = (half_w - abs(s.angle)) * rq;
        float div_dark = 1.0 - smoothstep(0.0, 0.016, seam_arc);
        float div_bead = 1.0 - smoothstep(0.0, 0.0055, seam_arc);
        chamber_col = mix(chamber_col, fluid_col * 0.35, div_dark * 0.62 * (1.0 - 0.5 * h));
        chamber_col = mix(chamber_col, mix(bezel_col * 0.85, vec3(1.0, 0.92, 0.70), h), div_bead * 0.76);

        // Subtle curved convex glass dome reflection sweep across top-left of lamp
        if (glass_sheen) {
            float glass_arc = exp(-sq(length(q - vec2(-0.34, 0.42)) - 0.54) * 95.0)
                            * smoothstep(-0.1, 0.6, q.y - q.x * 0.55);
            float rim_fres = smoothstep(0.75, 1.0, rq / max(r_chamber, 0.1)) * 0.22;
            chamber_col += vec3(1.0, 0.96, 0.92) * (glass_arc * 0.24 + rim_fres * 0.32) * (1.0 - 0.6 * label_zone);
        }

        // Cute groovy flower-petal dimple dot near outer tip of each petal
        float dot_d = length(vec2(s.angle * rq, rq - (r_chamber - 0.068))) - 0.022;
        chamber_col = mix(chamber_col, mix(bezel_col, vec3(0.20, 0.04, 0.22), h), cover(dot_d) * 0.86);

        lay(o, chamber_col, chamber_m * (desktop ? 0.985 : 0.96));

        // Buoyant glowing lava radiance radiating from picked mod petal
        float lava_glow = hp * chamber_m * (0.14 + 0.18 * wax_mask);
        o.rgb += mix(accent, wax_col, 0.28) * lava_glow * 0.36;
    }

    // Center Retro 60s Mod-Flower Enamel Medallion Cap (0.0 .. 0.40) for crystal-clear center text
    float d_hub = rq - 0.388;
    float hub_m = cover(d_hub) * vis;
    if (hub_m > 0.001) {
        vec3 cap_core = vec3(0.095, 0.024, 0.155);
        vec3 cap_edge = mix(fluid_col * 0.95, wax_col * 0.36, 0.35);
        vec3 hub_c = mix(cap_core, cap_edge, smoothstep(0.18, 0.38, rq));
        // Subtle 60s flower sunburst micro-ring hugging the collar edge (keeps center clean)
        float petal_ring = exp(-abs(rq - 0.345) * 85.0) * 0.35;
        hub_c = mix(hub_c, accent, petal_ring);
        lay(o, hub_c, hub_m * (desktop ? 0.995 : 0.98));
    }

    // Chunky glossy 60s cream mod collar separating center cap and lava chamber
    float d_collar = abs(rq - 0.392) - 0.017;
    float col_m = cover(d_collar) * vis;
    if (col_m > 0.001) {
        float col_dome = 1.0 - abs(rq - 0.392) / 0.017;
        vec3 c_col = bezel_col * (0.76 + 0.30 * clamp(col_dome, 0.0, 1.0));
        lay(o, c_col, col_m * 0.96);
    }

    // Groovy glowing tangerine progress filament arc inlaid cleanly on the mod collar
    float prog_m = progress_arc(p, 0.392 * sc, 0.014 * sc) * vis;
    lay(o, mix(accent, vec3(1.0, 0.94, 0.65), 0.32), prog_m);
    o.rgb += accent * prog_m * 0.38;

    o.a = clamp(o.a, 0.0, 1.0);
    return o;
}
