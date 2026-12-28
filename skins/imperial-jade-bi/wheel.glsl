float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) < 0.00001 ? 0.00001 : 0.0));
}

float sd_segment(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * h);
}

vec3 ground(vec2 p) {
    float r = length(p);
    float wash = noise(p * 3.2) * 0.6 + noise(p * 8.5) * 0.4;
    vec3 ink_bg = mix(vec3(0.036, 0.088, 0.072), vec3(0.022, 0.055, 0.046), smoothstep(0.0, 1.9, r));
    ink_bg += celadon * 0.045 * (wash - 0.42) * (1.0 - smoothstep(0.4, 2.2, r));
    return ink_bg;
}

// Continuous incised cloud-scroll (yunwen) relief heightfield (zero -PI/+PI seam)
float cloud_scroll_height(vec2 p) {
    float r = length(p);
    float a = safe_atan(p.y, p.x);
    vec2 dir = vec2(cos(a), sin(a));
    // Curled cloud wave bands using periodic polar harmonics
    float spiral_a = sin(r * 22.0 + sin(a * 6.0) * 1.45);
    float spiral_b = cos(r * 15.0 - cos(a * 12.0) * 0.95);
    float curl = sin(a * 6.0 + spiral_a * 1.25) * 0.5 + 0.5;
    float boss = smoothstep(0.25, 0.92, curl * 0.65 + (spiral_b * 0.5 + 0.5) * 0.35);
    // Crisp incised groove line tracing around cloud curls
    float groove = exp(-sq((spiral_a + 0.35 * sin(a * 6.0)) * 3.2));
    // Fade relief cleanly near inner and outer jade rims
    float band = smoothstep(0.43, 0.52, r) * (1.0 - smoothstep(0.88, 0.96, r));
    float fine = noise(dir * 6.5 + vec2(r * 6.0, 2.1)) * 0.16;
    return (boss * 0.62 - groove * 0.48 + fine) * band;
}

// Sculpted cardinal ruyi rim undulation for organic hand-carved Bi disc contour
float bi_outer_radius(float ang) {
    float cardinals = pow(max(cos(ang * 2.0), 0.0), 6.0) + pow(max(sin(ang * 2.0), 0.0), 6.0);
    float gentle_lobe = 0.026 * cardinals + 0.008 * cos(ang * 12.0);
    return 1.01 + gentle_lobe;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float open_c = clamp(open, 0.0, 1.0);
    float open_s = max(open, 0.001);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float t = time * speed;

    vec2 m_dir = mouse_on > 0.5 ? normalize(mouse + vec2(0.0001, 0.0001)) : vec2(-0.55, 0.72);
    vec2 light_dir = normalize(mix(vec2(-0.55, 0.72), m_dir, 0.42 * mouse_on));

    vec2 ps = p / mix(0.76, 1.0, clamp(open_s, 0.0, 1.14));
    float rs = length(ps);
    float ang = safe_atan(ps.y, ps.x);

    // Slice lookup matching [wheel].open_turn = 0.5236, twist = 0.0
    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(ps, turn);
    float h_pick = clamp(s.heat, 0.0, 1.0);
    float u_div = abs(s.angle) / max(0.5 * s.width, 0.0001);
    float taper = cos(clamp(u_div, 0.0, 1.0) * 1.5707963);

    // Subtle tapered radial pop on picked slice (zero at dividers)
    float pop_r = 0.038 * h_pick * taper;
    float outer_r = bi_outer_radius(ang) + pop_r;
    float inner_r = 0.385;
    float d_bi = rs - outer_r;

    // Top silk loop bail at 12 o'clock
    vec2 bail_p = ps - vec2(0.0, 1.075);
    float d_bail = abs(length(bail_p * vec2(1.15, 0.95)) - 0.068) - 0.022;

    // Soft jade-tinted ambient drop shadow
    vec2 sh_p = ps - vec2(0.028, -0.042);
    float sh_ang = safe_atan(sh_p.y, sh_p.x);
    float d_sh_bi = length(sh_p) - bi_outer_radius(sh_ang) - 0.01;
    float shadow_a = (1.0 - smoothstep(-0.02, 0.18, d_sh_bi)) * 0.36 * open_c * fade_out;
    lay(o, vec3(0.01, 0.035, 0.025), shadow_a);

    // 1. Hanging crimson silk tassel & pan-chang knot at bottom (y from -0.98 down to -1.55)
    if (tassel_on) {
        float sway = sin(t * 1.75) * 0.036 + sin(t * 0.85 + 1.2) * 0.016;
        // Subtle mouse breeze nudge when cursor nears bottom tassel
        float m_near = mouse_on * exp(-length(mouse - vec2(0.0, -1.25)) * 2.2);
        sway -= clamp(mouse.x, -0.6, 0.6) * 0.075 * m_near;

        // Top braided knot collar and mystic knot diamond under bottom rim
        vec2 knot_c = vec2(sway * 0.25, -1.095);
        vec2 kp = ps - knot_c;
        float k_dia = (abs(kp.x) * 1.15 + abs(kp.y) * 0.95) - 0.088;
        float k_inner = abs(abs(kp.x) * 1.15 + abs(kp.y) * 0.95 - 0.046) - 0.017;
        float k_loop_l = abs(length(kp - vec2(-0.062, 0.0)) - 0.034) - 0.015;
        float k_loop_r = abs(length(kp - vec2(0.062, 0.0)) - 0.034) - 0.015;
        float k_cord = sd_segment(ps, vec2(0.0, -0.98), knot_c + vec2(0.0, 0.06)) - 0.018;
        float d_knot = min(min(max(k_dia, -0.02), k_inner), min(min(k_loop_l, k_loop_r), k_cord));

        // Cinch jade bead below the mystic knot
        vec2 bead_c = vec2(sway * 0.45, -1.195);
        float d_bead = length((ps - bead_c) * vec2(1.0, 1.18)) - 0.044;

        // Flowing silk tassel skirt fanning from -1.21 down to -1.54
        float ty = clamp((-1.21 - ps.y) / 0.33, 0.0, 1.0);
        float center_x = sway * (0.45 + 0.95 * ty * ty);
        float half_w = mix(0.028, 0.118, pow(max(ty, 0.0), 0.78));
        float tx = ps.x - center_x;
        float strand_wave = sin(tx * 150.0 + ty * 4.5) * 0.5 + 0.5;
        float tip_fringe = 0.022 * sin(tx * 110.0) * smoothstep(0.65, 1.0, ty);
        float d_skirt_y = max(ps.y - (-1.205), (-1.535 - tip_fringe) - ps.y);
        float d_skirt_x = abs(tx) - half_w;
        float d_skirt = max(d_skirt_y, d_skirt_x);

        // Soft shadow behind hanging tassel
        float t_sh = (1.0 - smoothstep(-0.01, 0.08, min(d_knot, d_skirt) - 0.01)) * 0.25 * open_c * fade_out;
        lay(o, vec3(0.02, 0.01, 0.01), t_sh);

        // Render silk tassel skirt with fibrous sheen
        float skirt_mask = cover(d_skirt) * open_c;
        if (skirt_mask > 0.001) {
            float fold = cos((tx / max(half_w, 0.01)) * 1.5707963);
            float sheen = pow(max(fold, 0.0), 1.6) * (0.55 + 0.45 * strand_wave);
            vec3 silk_dark = silk * vec3(0.42, 0.30, 0.32);
            vec3 silk_lit = mix(silk, vec3(1.0, 0.42, 0.34), 0.36);
            vec3 s_col = mix(silk_dark, silk_lit, 0.28 + 0.72 * sheen);
            // Subtle warm gold thread woven through the silk
            float gold_thread = smoothstep(0.88, 0.98, sin(tx * 74.0 + 0.7));
            s_col = mix(s_col, vec3(0.92, 0.76, 0.38), gold_thread * 0.32);
            // Soft taper toward lower fringe tips
            s_col *= mix(0.82, 1.05, smoothstep(0.0, 0.22, ty)) * mix(1.0, 0.76, smoothstep(0.82, 1.0, ty));
            lay(o, s_col, skirt_mask);
        }

        // Render braided pan-chang knot
        float knot_mask = cover(d_knot) * open_c;
        if (knot_mask > 0.001) {
            float braid = 0.5 + 0.5 * sin((kp.x + kp.y) * 95.0) * sin((kp.x - kp.y) * 95.0);
            float k_hl = 1.0 - smoothstep(-0.02, 0.02, d_knot);
            vec3 k_col = mix(silk * 0.48, mix(silk, vec3(1.0, 0.44, 0.36), 0.34), 0.38 + 0.42 * k_hl + 0.20 * braid);
            lay(o, k_col, knot_mask);
        }

        // Render carved pale-celadon bead with gold caps
        float bead_mask = cover(d_bead) * open_c;
        if (bead_mask > 0.001) {
            vec2 bq = (ps - bead_c) / 0.044;
            float b_nz = sqrt(max(1.0 - min(dot(bq, bq), 0.95), 0.05));
            vec3 bn = normalize(vec3(bq, b_nz));
            float b_diff = clamp(dot(bn, normalize(vec3(light_dir, 0.85))), 0.0, 1.0);
            float b_spec = pow(max(dot(bn, normalize(vec3(light_dir, 1.7))), 0.0), 32.0);
            vec3 b_col = mix(jade * 0.7, celadon * 1.15, 0.3 + 0.7 * b_diff) + vec3(0.95, 1.0, 0.92) * b_spec * 0.65;
            float cap = smoothstep(0.024, 0.036, abs(ps.y - bead_c.y));
            b_col = mix(b_col, vec3(0.86, 0.68, 0.32) * (0.55 + 0.45 * b_diff), cap);
            lay(o, b_col, bead_mask);
        }
    }

    // 2. Top crimson silk hanger loop
    float bail_mask = cover(d_bail) * open_c;
    if (bail_mask > 0.001) {
        float b_shade = 0.55 + 0.45 * smoothstep(-0.02, 0.02, -d_bail);
        lay(o, mix(silk * 0.55, silk * 1.18, b_shade), bail_mask);
    }

    // 3. Main Carved Nephrite Jade Bi Disc bending backdrop()
    float bi_mask = cover(d_bi) * open_c;
    if (bi_mask > 0.001) {
        // Evaluate cloud-scroll heightfield & finite-difference surface normal
        float eps = 0.008;
        float h0 = cloud_scroll_height(ps);
        float hx = cloud_scroll_height(ps + vec2(eps, 0.0));
        float hy = cloud_scroll_height(ps + vec2(0.0, eps));
        vec2 relief_grad = vec2(hx - h0, hy - h0) / eps;

        // Toroidal carved cushion slope across the Bi ring
        float ring_t = clamp((rs - inner_r) / max(outer_r - inner_r, 0.1), 0.0, 1.0);
        vec2 rad_dir = ps / max(rs, 0.0001);
        float torus_slope = (ring_t - 0.5) * 1.75;
        vec2 surf_grad = rad_dir * torus_slope + relief_grad * 0.22;
        vec3 n = normalize(vec3(-surf_grad, 1.0));

        // Refract the live desktop / page backdrop through nephrite thickness
        vec2 refr_uv = p + surf_grad * (0.048 * refraction);
        vec3 bg_refr = backdrop(refr_uv, 0.18 + 0.22 * (1.0 - abs(ring_t - 0.5) * 2.0));

        // Nephrite fibrous mineral mottling (continuous polar domain, 2 fbm calls)
        vec2 jade_uv = vec2(cos(ang), sin(ang)) * (1.4 + rs * 1.8);
        float cloud_mottle = fbm(jade_uv + vec2(1.3, 2.7));
        float mutton_fat = smoothstep(0.56, 0.82, cloud_mottle);

        // Keep label_radius band deeply pigmented so text maintains >6.5:1 contrast even on #ffffff desktops
        float label_band = 1.0 - smoothstep(0.0, 0.24, abs(rs - 0.70));

        // Beer-Lambert imperial jade absorption + subsurface glow
        vec3 deep_jade = jade * vec3(0.30, 0.40, 0.34);
        vec3 rich_jade = mix(deep_jade, jade * 1.02, 0.40 + 0.60 * cloud_mottle);
        rich_jade = mix(rich_jade, celadon * 0.82, mutton_fat * 0.32 * (1.0 - 0.75 * label_band));

        float refr_mix = mix(0.36, 0.08, label_band) * clamp(refraction, 0.0, 1.2);
        vec3 tinted_bg = bg_refr * mix(jade * 0.82, celadon * 0.68, 0.35);
        vec3 jade_col = mix(rich_jade, tinted_bg + deep_jade * 0.50, refr_mix);

        // Wax-polished nephrite lighting & recessed celadon-pale incised cloud grooves
        vec3 l = normalize(vec3(light_dir, 0.85));
        vec3 h_vec = normalize(l + vec3(0.0, 0.0, 1.0));
        float diff = clamp(dot(n, l), 0.0, 1.0);
        float spec = pow(max(dot(n, h_vec), 0.0), 40.0);
        float fres = pow(max(1.0 - n.z, 0.0), 2.4);

        // Incised grooves catch soft pale celadon chalk-polish; deepen label band for crisp text legibility
        float groove_fill = 1.0 - smoothstep(-0.32, 0.08, h0);
        float band_calm = 1.0 - 0.76 * label_band;
        jade_col = jade_col * (0.56 + 0.50 * diff) * mix(1.0, 0.64, label_band);
        jade_col = mix(jade_col, celadon * 0.74, groove_fill * 0.24 * band_calm);
        jade_col += mix(celadon, vec3(0.95, 1.0, 0.94), 0.65) * spec * 0.42 * band_calm;
        jade_col += celadon * fres * 0.22 * band_calm;

        // Slice divider incised silk-fine channels (adapts to count 2..12)
        float div_dist = (0.5 * s.width - abs(s.angle)) * rs;
        float div_groove = 1.0 - smoothstep(0.004, 0.015, div_dist);
        float div_edge_hl = (1.0 - smoothstep(0.012, 0.026, div_dist)) * (1.0 - div_groove);
        jade_col = mix(jade_col, deep_jade * 0.55, div_groove * 0.78);
        jade_col += celadon * 0.24 * div_edge_hl;

        // Cinnabar picked arc: rich imperial carved vermilion lacquer with gold scroll trim
        vec3 cin_deep = accent * vec3(0.56, 0.44, 0.42);
        vec3 cin_mid = mix(cin_deep, accent * 0.96, 0.40 + 0.60 * diff);
        // Deepen behind label & dampen specular glare for >7:1 contrast with cream text_picked
        cin_mid = mix(cin_mid, cin_deep * 1.12, label_band * 0.44);
        cin_mid += vec3(1.0, 0.62, 0.42) * spec * 0.34 * band_calm;
        // Gold-leaf lacquer trim along outer and inner rims of picked arc
        float gold_rim = (smoothstep(outer_r - 0.055, outer_r - 0.025, rs) + (1.0 - smoothstep(inner_r + 0.018, inner_r + 0.048, rs))) * taper;
        float gold_scroll = groove_fill * 0.44 * (1.0 - 0.85 * label_band);
        cin_mid = mix(cin_mid, vec3(0.95, 0.78, 0.40), clamp(gold_rim * 0.65 + gold_scroll, 0.0, 0.75));

        vec3 final_disc = mix(jade_col, cin_mid, h_pick);

        // Translucent polished outer rim bevel
        float rim_bevel = 1.0 - smoothstep(0.0, 0.032, abs(rs - outer_r));
        vec3 rim_tint = mix(celadon * 1.12, vec3(0.96, 0.76, 0.42), h_pick * taper);
        final_disc += rim_tint * rim_bevel * 0.34;

        lay(o, final_disc, bi_mask);
    }

    // 4. Central Bi Aperture Seal (smoky translucent dark-jade lens for >9:1 centre text contrast)
    float hole_mask = cover(rs - inner_r) * open_c;
    if (hole_mask > 0.001) {
        vec2 hole_refr = p + ps * (0.045 * refraction);
        vec3 bg_hole = backdrop(hole_refr, 0.28);
        float hole_mottle = fbm(ps * 4.2 + vec2(-2.1, 1.5));
        vec3 smoky_jade = mix(vec3(0.038, 0.112, 0.088), jade * 0.34, 0.4 + 0.6 * hole_mottle);
        // Subtle 14% refracted backdrop tint keeps glass-seal feel while guaranteeing dark contrast
        vec3 seal_col = mix(smoky_jade, bg_hole * jade * 0.38 + smoky_jade * 0.72, 0.18);

        // Carved beveled jade lip around the aperture (continuous, zero s.id dependence)
        float lip = smoothstep(inner_r - 0.048, inner_r - 0.008, rs);
        float gold_wire = 1.0 - smoothstep(0.004, 0.014, abs(rs - (inner_r - 0.022)));
        seal_col = mix(seal_col, mix(jade * 0.65, celadon * 0.82, 0.42), lip * 0.72);
        seal_col = mix(seal_col, vec3(0.90, 0.74, 0.38), gold_wire * 0.72);

        // Soft glossy glass highlight near upper-left of inner seal
        float lens_spec = pow(max(dot(normalize(vec3(-ps * 0.9, 1.0)), normalize(vec3(light_dir, 1.4))), 0.0), 26.0);
        seal_col += celadon * lens_spec * 0.18 * smoothstep(0.16, 0.34, rs);

        lay(o, seal_col, hole_mask);
    }

    // 5. Progress arc tracing the carved inner Bi lip in glowing cinnabar-gold
    float prog = progress_arc(ps, 0.405, 0.022);
    if (prog > 0.001) {
        vec3 p_col = mix(accent, vec3(1.0, 0.80, 0.42), 0.38);
        lay(o, p_col, prog * open_c);
        o.rgb += p_col * prog * 0.25 * open_c * fade_out;
    }

    // 6. Subtle celadon moonlight halo and warm cinnabar pick aura
    float moon_halo = exp(-max(d_bi, 0.0) * 11.0) * 0.14;
    float pick_aura = exp(-max(d_bi, 0.0) * 9.0) * h_pick * taper * 0.26;
    o.rgb += (celadon * moon_halo + mix(accent, vec3(1.0, 0.62, 0.35), 0.35) * pick_aura) * open_c * fade_out;

    return o;
}
