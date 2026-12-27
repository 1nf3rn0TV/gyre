#define PI 3.14159265

vec2 gr_rot(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

vec2 gr_laurel_leaf(vec2 u, float len, float wid) {
    // Returns (signed_distance, midrib_ridge 0..1) for a pointed carved laurel leaf
    vec2 p = vec2(u.x / max(len, 0.0001), u.y / max(wid, 0.0001));
    // Vesica / pointed leaf profile: pinch width gently toward tips
    float pinch = 1.0 - 0.32 * p.x * p.x;
    float d_norm = length(vec2(p.x, p.y / max(pinch, 0.25))) - 1.0;
    float d = d_norm * min(len, wid);
    float ridge = exp(-(p.y * 5.2) * (p.y * 5.2)) * (1.0 - smoothstep(0.1, 1.0, abs(p.x)));
    return vec2(d, ridge);
}

float gr_meander(vec2 uv) {
    // Classical Greek key (meander) geometric frieze in cell [0,1) x [-0.5, 0.5]
    vec2 f = vec2(fract(uv.x), uv.y + 0.5);
    float x = f.x;
    float y = f.y;
    // Crisp interlocking L-spiral segments on 5x5 subgrid
    float gx = floor(x * 5.0);
    float gy = floor(y * 5.0);
    float on = 0.0;
    if (gy >= 3.5 && gy < 4.5 && gx < 4.5) {
        on = 1.0;
    } else if (gy >= 0.5 && gy < 1.5 && gx >= 1.5) {
        on = 1.0;
    } else if (gx >= 3.5 && gx < 4.5 && gy >= 1.5 && gy < 4.5) {
        on = 1.0;
    } else if (gx >= 0.5 && gx < 1.5 && gy >= 0.5 && gy < 3.5) {
        on = 1.0;
    } else if (gy >= 2.5 && gy < 3.5 && gx >= 1.5 && gx < 3.5) {
        on = 1.0;
    }
    return on;
}

vec3 ground(vec2 p) {
    // Sunlit Attic limestone courtyard pavers with gentle warm marble veining
    vec2 tile = fract(p * 1.6 + 0.5);
    float seam = 1.0 - smoothstep(0.0, 0.025, min(min(tile.x, 1.0 - tile.x), min(tile.y, 1.0 - tile.y)));
    float n1 = noise(p * 3.8);
    float n2 = noise(p * 9.5 + vec2(n1 * 2.0, -n1 * 1.5));
    float vein = 1.0 - smoothstep(0.0, 0.22, abs(sin((p.x * 2.4 + p.y * 1.7) + n2 * 4.2)));
    float sun = clamp(0.94 + 0.12 * dot(p, normalize(vec2(-0.55, 0.83))), 0.82, 1.08);
    vec3 col = marble * (0.98 - 0.05 * vein) * sun;
    col = mix(col, marble * 0.82, seam * 0.45);
    col += accent * 0.04 * exp(-dot(p, p) * 0.65);
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68 || open <= 0.001) {
        return o;
    }

    float sc = max(open, 0.001);
    float open_fade = smoothstep(0.0, 0.20, open);
    float outer_fade = 1.0 - smoothstep(1.36, 1.64, raw_r);
    vec2 q = p / sc;
    float r = length(q);

    Slice s = slice_at(p, (1.0 - open) * 0.2618);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float sw = max(s.width, 0.0001);

    // Local coordinates aligned to slice centerline and nearest Doric column divider
    float ca = cos(s.angle);
    float sa = sin(s.angle);
    vec2 sloc = vec2(sa, ca) * r;
    float div_ang = (s.angle >= 0.0) ? (0.5 * sw - s.angle) : (-0.5 * sw - s.angle);
    vec2 dloc = vec2(sin(div_ang), cos(div_ang)) * r;

    // Warm Mediterranean sun shifting gently with mouse
    float t = time * max(speed, 0.0);
    vec2 sun2 = normalize(mix(
        vec2(-0.62, 0.78),
        mouse * 1.15 + vec2(-0.18, 0.24),
        mouse_on * 0.60
    ) + vec2(0.0001, 0.0001));
    vec3 sun_dir = normalize(vec3(sun2.x * 0.68, sun2.y * 0.68, 0.73));
    vec3 half_v = normalize(sun_dir + vec3(0.0, 0.0, 1.0));

    float u_abs = abs(s.angle) / max(sw * 0.5, 0.0001);
    float pop_full = 0.022 * h_pop;
    float pop_r = pop_full * clamp(1.0 - u_abs * u_abs, 0.0, 1.0);
    float cornice_r = 0.975 + pop_r * 0.6;
    float core_r = 0.382;
    float curb_r = 0.422;

    // Evaluate carved golden laurel wreath silhouette around each slice perimeter (adapts to count 2..12)
    float leaf_pairs = max(2.0, floor(sw * 3.8 + 0.5));
    float u_arc = (s.angle / sw) + 0.5;
    float cell_f = fract(u_arc * leaf_pairs) - 0.5;
    float cell_arc_len = (sw / leaf_pairs) * 1.035;
    float lf_len = min(0.086, cell_arc_len * 0.39);
    float lf_wid = lf_len * 0.42;
    vec2 wreath_p = vec2(cell_f * cell_arc_len, r - (1.032 + pop_r));
    // Outer sweeping leaf & inner counter-angled leaf per cluster pair
    vec2 lp_out = gr_rot(wreath_p - vec2(0.012, 0.026), -0.52);
    vec2 lp_in = gr_rot(wreath_p - vec2(-0.012, -0.012), 0.46);
    vec2 lf1 = gr_laurel_leaf(lp_out, lf_len, lf_wid);
    vec2 lf2 = gr_laurel_leaf(lp_in, lf_len * 0.91, lf_wid * 0.89);
    // Secondary crown leaf fanning at slice apex for sculptural silhouette peak
    vec2 apex_p = sloc - vec2(0.0, 1.072 + pop_full);
    vec2 lf_apex = gr_laurel_leaf(vec2(apex_p.y, apex_p.x), 0.072, 0.034);
    float d_leaves = min(min(lf1.x, lf2.x), lf_apex.x);
    float leaf_ridge = (lf_apex.x <= lf1.x && lf_apex.x <= lf2.x)
        ? lf_apex.y
        : ((lf1.x < lf2.x) ? lf1.y : lf2.y);
    // Braided golden laurel stem ring connecting leaves
    float d_stem = abs(r - (1.012 + pop_r)) - 0.014;
    float d_wreath = min(d_leaves, d_stem);

    // Fluted Doric marble column capital centered at every slice divider (dloc = 0, 0.925)
    vec2 col_v = dloc - vec2(0.0, 0.928);
    float col_r_base = min(0.064, 0.44 * sw * 0.56);
    float col_ang = atan(col_v.y, abs(col_v.x) < 0.00001 ? 0.00001 : col_v.x);
    float flutes = 0.0045 * sin(col_ang * 16.0);
    float d_column = length(col_v) - (col_r_base + flutes);

    // Combined outer architectural silhouette for sculpted cast drop shadow
    float d_silhouette = min(min(r - cornice_r, d_wreath), d_column);
    float drop_sh = (1.0 - smoothstep(-0.03, 0.24, (d_silhouette - 0.022) * sc)) * 0.52 * open_fade * outer_fade;
    lay(o, vec3(0.05, 0.07, 0.12), drop_sh);

    // Subtle sunlit Olympic gold halo on picked slice crown
    float gold_halo = exp(-max(d_wreath, 0.0) * 11.0) * h_pop * sun_gold;
    o.rgb += mix(accent, vec3(1.0, 0.92, 0.62), 0.35) * gold_halo * 0.36 * open_fade * outer_fade;

    // Pentelic marble calcite veining (2 fbm calls total; continuous across marble & central orchestra)
    float m_f1 = fbm(q * 4.4 + vec2(0.5, 1.3));
    float m_f2 = fbm(q * 11.5 + vec2(m_f1 * 1.9, -m_f1 * 1.4));
    float vein_wave = abs(sin((q.x * 5.2 + q.y * 3.8) + m_f1 * 4.8 + m_f2 * 2.4));
    float primary_vein = (1.0 - smoothstep(0.0, 0.14, vein_wave)) * vein_richness;
    float fine_vein = (1.0 - smoothstep(0.0, 0.07, abs(sin((q.x * 9.0 - q.y * 6.5) + m_f2 * 5.5)))) * vein_richness;

    // Render sculpted golden laurel wreath FIRST (behind cornice edge, projecting outward)
    if (d_wreath < 0.03) {
        vec2 radial_w = q / max(r, 0.0001);
        vec3 N_gold = normalize(vec3(
            radial_w.x * (0.45 - leaf_ridge * 0.35) + (m_f2 - 0.5) * 0.14,
            radial_w.y * (0.45 - leaf_ridge * 0.35) + (m_f1 - 0.5) * 0.14,
            0.82 + 0.32 * leaf_ridge
        ));
        float g_diff = max(dot(N_gold, sun_dir), 0.0);
        float g_spec = pow(max(dot(N_gold, half_v), 0.0001), 36.0) * sun_gold;
        vec3 gold_lo = accent * 0.56 + vec3(0.14, 0.08, 0.01);
        vec3 gold_hi = mix(accent * 1.25, vec3(1.0, 0.95, 0.72), 0.45 + 0.25 * h);
        vec3 leaf_col = mix(gold_lo, gold_hi, clamp(0.32 + 0.55 * g_diff + 0.28 * leaf_ridge + 0.22 * h, 0.0, 1.0));
        leaf_col += vec3(1.0, 0.97, 0.84) * g_spec * 0.68;
        // Crisp antique bronze outline around leaves so gold crown pops on white desktops
        float leaf_edge = smoothstep(-0.012, 0.0, d_wreath);
        leaf_col = mix(leaf_col, vec3(0.34, 0.23, 0.07), leaf_edge * 0.78);
        lay(o, leaf_col, cover(d_wreath * sc) * open_fade);
    }

    // Stepped amphitheatre marble tiers (cavea) from 0.422 to 0.975
    float d_amph = max((r - cornice_r) * sc, (curb_r - r) * sc);
    float tier_r = clamp((r - 0.44) / 0.41, 0.0, 0.9999);
    float tier_f = fract(tier_r * 4.0);
    float tier_step = smoothstep(0.0, 0.09, tier_f) * (1.0 - smoothstep(0.91, 1.0, tier_f));
    float tier_riser = 1.0 - smoothstep(0.0, 0.075, tier_f);
    // Keep label zone around label_radius (0.68) gently smoothed for ultra-crisp text readability
    float label_zone = 1.0 - smoothstep(0.04, 0.15, abs(r - 0.68));

    // Radial marble stair aisles (klimakes) along slice dividers
    float stair_d = abs(dloc.x);
    float in_stair = 1.0 - smoothstep(0.010, 0.022, stair_d);
    float stair_steps = 0.5 + 0.5 * sin(r * 92.0);

    // Classical cornice & Greek key frieze band (0.845 .. 0.910)
    float frieze_band = smoothstep(0.842, 0.852, r) * (1.0 - smoothstep(0.902, 0.912, r));
    float frieze_pat = 0.0;
    if (key_frieze) {
        float key_rep = max(2.0, floor(sw * 6.5 + 0.5));
        vec2 key_uv = vec2((s.angle / sw + 0.5) * key_rep, (r - 0.877) / 0.056);
        frieze_pat = gr_meander(key_uv) * frieze_band;
    }

    // Analytical marble relief normal
    vec2 radial_dir = q / max(r, 0.0001);
    vec2 tang_dir = vec2(-radial_dir.y, radial_dir.x);
    float cornice_lip = smoothstep(cornice_r - 0.036, cornice_r - 0.006, r);
    float n_rad = (tier_riser * 0.45 * (1.0 - 0.65 * label_zone) - cornice_lip * 0.52)
                + (m_f1 - 0.5) * 0.10;
    float n_tan = in_stair * sign(div_ang + 0.00001) * 0.55 + (m_f2 - 0.5) * 0.08;
    vec3 N_marb = normalize(vec3(
        radial_dir.x * n_rad + tang_dir.x * n_tan,
        radial_dir.y * n_rad + tang_dir.y * n_tan,
        1.0
    ));
    float diff_m = max(dot(N_marb, sun_dir), 0.0);
    float spec_m = pow(max(dot(N_marb, half_v), 0.0001), 28.0);

    // Unpicked Pentelic marble wedge: warm honey-veined ivory marble (high contrast for deep Aegean text)
    vec3 honey_vein = mix(vec3(0.76, 0.69, 0.58), accent * 0.72, 0.35);
    vec3 cool_vein = vec3(0.78, 0.80, 0.82);
    vec3 marb_base = marble * (0.95 + 0.07 * m_f1);
    float v_atten = 1.0 - 0.58 * label_zone;
    marb_base = mix(marb_base, honey_vein, clamp(primary_vein * 0.36 * v_atten, 0.0, 0.55));
    marb_base = mix(marb_base, cool_vein, clamp(fine_vein * 0.24 * v_atten, 0.0, 0.35));
    vec3 unpicked_col = marb_base * (0.82 + 0.24 * diff_m) * (0.93 + 0.07 * tier_step);
    unpicked_col *= (1.0 - tier_riser * 0.14 * (1.0 - 0.6 * label_zone));
    unpicked_col += vec3(1.0, 0.98, 0.94) * spec_m * 0.22;
    // Subtle carved gold Greek key frieze on unpicked marble
    vec3 frieze_gold = accent * (0.72 + 0.38 * diff_m) + vec3(1.0, 0.95, 0.78) * spec_m * 0.35;
    unpicked_col = mix(unpicked_col, frieze_gold, frieze_pat * 0.82);

    // Picked slice: deep Aegean-blue sanctuary wedge with sunlit Mediterranean caustic sheen & gold trim!
    float caust = sin((q.x * 14.0 + t * 1.4) + m_f2 * 4.0) * sin((q.y * 14.0 - t * 1.1) + m_f1 * 4.0);
    float caust_hi = smoothstep(0.35, 0.95, caust * 0.5 + 0.5) * (1.0 - 0.65 * label_zone);
    vec3 picked_col = aegean * (0.64 + 0.42 * diff_m) * (0.92 + 0.14 * m_f1);
    picked_col += mix(vec3(0.18, 0.56, 0.88), accent, 0.35) * caust_hi * 0.22;
    picked_col += vec3(0.85, 0.94, 1.0) * spec_m * 0.28;
    // Gleaming golden tier inlays & brilliant Greek key frieze on picked Aegean wedge
    picked_col = mix(picked_col, frieze_gold * 1.22, frieze_pat * 0.95);
    picked_col += accent * tier_riser * 0.26 * (1.0 - 0.72 * label_zone);

    vec3 amph_col = mix(unpicked_col, picked_col, h);

    // Radial marble stair aisles between wedges
    vec3 stair_col = mix(marble * (0.76 + 0.12 * stair_steps), accent * (0.78 + 0.22 * stair_steps), h * 0.65)
                   * (0.72 + 0.35 * diff_m);
    amph_col = mix(amph_col, stair_col, in_stair * 0.88);
    // Crisp dark architectural cornice ink line so marble reads sharply against white desktops
    float cornice_rim = smoothstep(cornice_r - 0.015, cornice_r, r);
    amph_col = mix(amph_col, mix(aegean * 0.45, vec3(0.36, 0.25, 0.08), 0.5), cornice_rim * 0.75);

    lay(o, amph_col, cover(d_amph) * open_fade);

    // Fluted Doric Pentelic marble column capitals seated at every slice divider
    float col_sh_d = length(col_v + sun2 * 0.022) - col_r_base;
    float col_sh = (1.0 - smoothstep(-0.008, 0.024, col_sh_d)) * 0.36 * cover(d_amph) * open_fade;
    lay(o, vec3(0.07, 0.11, 0.18), col_sh);

    if (d_column < 0.03) {
        vec2 cv = col_v / max(col_r_base, 0.0001);
        float cr = length(cv);
        float cz = sqrt(max(0.05, 1.0 - min(cr * cr, 0.95) * 0.55));
        float flute_n = cos(col_ang * 16.0) * 0.32 * smoothstep(0.45, 0.95, cr);
        vec3 N_col = normalize(vec3(
            cv.x * 0.55 - sin(col_ang) * flute_n,
            cv.y * 0.55 + cos(col_ang) * flute_n,
            cz
        ));
        float c_diff = max(dot(N_col, sun_dir), 0.0);
        float c_spec = pow(max(dot(N_col, half_v), 0.0001), 32.0);
        // Sculpted echinus rings on top of the Doric capital
        float ring_c1 = exp(-((cr - 0.62) * 14.0) * ((cr - 0.62) * 14.0));
        float ring_c2 = exp(-((cr - 0.34) * 16.0) * ((cr - 0.34) * 16.0));
        vec3 col_mat = marble * (0.76 + 0.30 * c_diff) * (1.0 - 0.12 * ring_c1);
        col_mat = mix(col_mat, accent * 1.12, ring_c2 * (0.45 + 0.50 * h));
        col_mat += vec3(1.0, 0.98, 0.92) * c_spec * 0.38;
        // Subtle dark fluted rim contour
        float c_rim = smoothstep(col_r_base - 0.008, col_r_base + 0.004, length(col_v));
        col_mat = mix(col_mat, vec3(0.32, 0.34, 0.38), c_rim * 0.65);
        lay(o, col_mat, cover(d_column * sc) * open_fade);
    }

    // Golden laurel berries nestled on slice dividers outside the Doric capitals
    float berry_d = (length(dloc - vec2(0.0, 1.028)) - 0.020) * sc;
    if (berry_d < 0.025) {
        vec2 bv = (dloc - vec2(0.0, 1.028)) / 0.020;
        float bz = sqrt(max(0.0, 1.0 - dot(bv, bv)));
        vec3 bn = normalize(vec3(bv.x, bv.y, max(bz, 0.2)));
        float bspec = pow(max(dot(bn, half_v), 0.0001), 40.0) * sun_gold;
        vec3 bcol = accent * (0.58 + 0.58 * max(dot(bn, sun_dir), 0.0)) + vec3(1.0, 0.98, 0.85) * bspec * 0.85;
        lay(o, vec3(0.28, 0.19, 0.05), cover(berry_d - 0.005 * sc) * open_fade * 0.75);
        lay(o, bcol, cover(berry_d) * open_fade);
    }

    // Pentelic marble orchestra podium curb (0.382 .. 0.422)
    float d_curb = max((r - (curb_r + 0.005)) * sc, (core_r - r) * sc);
    vec3 curb_col = marble * (0.78 + 0.26 * diff_m) + vec3(1.0, 0.97, 0.90) * spec_m * 0.25;
    curb_col = mix(curb_col, accent * 0.85, smoothstep(0.408, 0.420, r) * 0.55);
    lay(o, curb_col, cover(d_curb) * open_fade);

    // Gilded Olympic laurel progress arc seated inside the marble orchestra curb
    float prog_cov = progress_arc(p, 0.398 * sc, 0.015 * sc);
    vec3 prog_col = mix(accent, vec3(1.0, 0.94, 0.72), 0.28 + 0.12 * sin(t * 2.6)) * 1.12;
    lay(o, prog_col, prog_cov * open_fade);
    o.rgb += accent * prog_cov * 0.24 * sun_gold * open_fade;

    // Deep Aegean sanctuary orchestra core (0.0 .. 0.382) - dark high contrast for ivory text_center
    float d_core = (r - core_r) * sc;
    if (d_core < 0.03) {
        vec3 orch_col = aegean * 0.46 + vec3(0.01, 0.03, 0.07);
        orch_col *= (0.90 + 0.16 * m_f1);
        // Subtle golden inlay ring framing center text cleanly near outer edge of core
        float dr_in = (r - 0.340) * 90.0;
        orch_col += accent * exp(-dr_in * dr_in) * (0.42 + 0.18 * sun_gold);
        // Crisp Pentelic stone bezel lip
        float c_lip = smoothstep(core_r - 0.018, core_r, r);
        orch_col = mix(orch_col, accent * 0.75, c_lip * 0.65);
        lay(o, orch_col, cover(d_core) * open_fade);
    }

    return o;
}
