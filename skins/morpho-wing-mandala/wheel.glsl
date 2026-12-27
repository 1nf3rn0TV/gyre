float safe_atan(float y, float x) {
    return atan(y, (abs(x) < 0.00001 && abs(y) < 0.00001) ? 0.00001 : x);
}

vec3 morpho_film(float phase) {
    // Structural Morpho thin-film interference: deep royal -> sapphire -> cyan -> violet
    vec3 a = vec3(0.10, 0.24, 0.56);
    vec3 b = vec3(0.14, 0.34, 0.42);
    vec3 c = vec3(1.0, 1.0, 1.0);
    vec3 d = vec3(0.58, 0.14, 0.02);
    return clamp(a + b * cos(TAU * (c * phase + d)), 0.0, 1.0);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 cab = vec3(0.047, 0.039, 0.071);
    vec3 rim = vec3(0.022, 0.018, 0.036);
    vec3 col = mix(cab, rim, smoothstep(0.18, 1.55, r));

    // Entomology cabinet silk-velvet weave
    float weave = 0.5 + 0.5 * sin((p.x + p.y) * 140.0) * sin((p.x - p.y) * 140.0);
    col += vec3(0.022, 0.018, 0.034) * weave;
    float sheen = fbm(p * 2.4 + vec2(0.0, time * 0.03));
    col += vec3(0.020, 0.032, 0.065) * smoothstep(0.35, 0.85, sheen) * (1.0 - smoothstep(0.5, 1.6, r));
    return col;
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

    Slice s = slice_at(p, (1.0 - open) * 0.36);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(s.angle / half_w, -1.0, 1.0);
    float abs_u = abs(u);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    float seam_d = (half_w - abs(s.angle)) * r_u;
    float arc_x = s.angle * r_u;
    float arc_half = half_w * r_u;

    // Gentle living wing-flutter breathing
    float flutter = 0.009 * sin(time * 1.9 + s.id * 1.4) * smoothstep(0.45, 1.05, r_u);

    // Ornate scalloped butterfly wing silhouette (tapers seamlessly at u = +-1.0)
    float wing_arch = max(cos(u * 1.5707963), 0.0);
    float arch_env = pow(wing_arch, 0.5);
    float sub_scallop = 0.026 * cos(u * 9.424778) + 0.011 * cos(u * 15.70796);
    float tail_crest = 0.042 * pow(wing_arch, 4.0);
    float wing_r = 0.945 + 0.088 * pow(wing_arch, 0.72) + sub_scallop + tail_crest + (flutter + 0.072 * h_pop) * arch_env;
    float d_wing = r_u - wing_r;
    float inner_r = 0.390;

    // Soft velvety shadow underneath wings
    float shad = (1.0 - smoothstep(-0.03, 0.22, d_wing)) * outer_fade * vis;
    lay(o, vec3(0.016, 0.012, 0.026), shad * (desktop ? 0.62 : 0.48));

    // Delicate wing-tip golden shimmer aura when picked
    if (h_pop > 0.01) {
        float aura = exp(-max(d_wing, 0.0) * 14.0) * h_pop * outer_fade * vis;
        o.rgb += mix(accent, vec3(0.35, 0.85, 1.0), 0.35) * aura * 0.34;
    }

    // 1. Main Butterfly Wing Panel
    float wing_cov = cover(d_wing) * vis;
    if (wing_cov > 0.0001) {
        float edge_in = max(wing_r - r_u, 0.0);
        float label_zone = 1.0 - smoothstep(0.11, 0.23, abs(r_u - 0.67));

        // Staggered shingled chitin micro-scales in physical arc coordinates
        vec2 sc_uv = vec2(arc_x * 38.0, r_u * 46.0);
        float row_id = floor(sc_uv.y);
        sc_uv.x += mod(row_id, 2.0) * 0.5;
        vec2 cell_id = floor(sc_uv);
        vec2 cell_f = fract(sc_uv) - 0.5;
        float sc_hash = hash(cell_id + vec2(s.id * 17.3, 3.1));

        // Teardrop rounded scale overlap profile + fine longitudinal chitin grooves
        float scale_lip = smoothstep(0.36, 0.50, cell_f.y + 0.14 * (1.0 - 4.0 * cell_f.x * cell_f.x));
        float scale_groove = 0.5 + 0.5 * sin(cell_f.x * 18.84955 + sc_hash * 6.28318);
        float scale_relief = mix(1.0, (0.80 + 0.24 * (1.0 - scale_lip)) * (0.90 + 0.16 * scale_groove), clamp(scale_grain, 0.0, 1.5) * 0.72);

        // 3D curved wing surface normal tilted by mouse viewing angle
        vec2 rad_dir = p / max(r, 0.0001);
        vec2 tan_dir = vec2(rad_dir.y, -rad_dir.x);
        vec2 tilt_2d = rad_dir * (0.28 * smoothstep(inner_r, wing_r, r_u) - 0.12)
                     + tan_dir * (0.34 * sin(u * 3.14159265))
                     + vec2(sc_hash - 0.5, fract(sc_hash * 19.7) - 0.5) * (0.12 * scale_grain);
        vec3 nrm = normalize(vec3(tilt_2d, 1.0));

        vec2 m_target = mix(vec2(-0.45, 0.68), mouse, 0.85 * mouse_on);
        vec3 view_dir = normalize(vec3((m_target - p) * 1.35, 0.92));
        float ndv = clamp(dot(nrm, view_dir), 0.0, 1.0);
        float m_sweep = dot(normalize(vec2(m_target.x + 0.0001, m_target.y + 0.0001)), rad_dir);

        // Thin-film structural iridescence phase shifts dramatically as mouse glides across wings
        float iri_phase = 0.22 + (1.0 - ndv) * 0.85 * iridescence
                        + 0.18 * m_sweep * iridescence
                        + 0.24 * r_u
                        + 0.08 * (sc_hash - 0.5) * scale_grain
                        + 0.05 * sin(time * 0.8 + s.id * 1.1);
        vec3 film = morpho_film(iri_phase);

        // Unpicked Morpho wing: deep velvety sapphire with bright mouse-reactive structural sheen
        // Keep label zone controlled in luminance so ivory text (#f4f8ff) stays >10:1 readable
        vec3 unpicked_deep = mix(wing_blue * 0.36, wing_blue * 0.62, smoothstep(inner_r, 0.88, r_u));
        vec3 unpicked_iri = mix(unpicked_deep, film * mix(wing_blue * 1.45, vec3(0.18, 0.76, 1.0), 0.45), clamp(0.45 * iridescence, 0.0, 0.78));
        unpicked_iri *= scale_relief;
        // Micro-glint on individual scales catching mouse angle
        float scale_spark = pow(max(ndv, 0.0), 14.0) * smoothstep(0.68, 0.98, sc_hash) * scale_grain;
        unpicked_iri += vec3(0.28, 0.85, 1.0) * scale_spark * (0.45 - 0.28 * label_zone);
        // Gently anchor luminance at label_radius for guaranteed high contrast
        unpicked_iri = mix(unpicked_iri, min(unpicked_iri, vec3(0.14, 0.30, 0.58)), label_zone * 0.65);

        // Picked wing: transforms into sunlit iridescent Monarch Gold-Pearl with cyan-amber shimmer
        vec3 monarch_base = mix(accent, vec3(0.99, 0.93, 0.76), 0.50);
        vec3 monarch_shimmer = mix(monarch_base, mix(vec3(0.98, 0.76, 0.32), vec3(0.56, 0.96, 1.0), 0.30 * film.g), 0.32 * clamp(iridescence, 0.0, 1.5));
        monarch_shimmer *= (0.90 + 0.14 * scale_relief);
        monarch_shimmer += vec3(0.20, 0.16, 0.06) * pow(max(ndv, 0.0), 8.0);

        vec3 wing_col = mix(unpicked_iri, monarch_shimmer, h);

        // Anatomical branched chitin wing venation
        // 1) Primary inter-slice boundary vein
        float v_seam = 1.0 - smoothstep(0.008, 0.025, seam_d);
        // 2) Forking sub-veins curving around the open discal label cell
        float fork_t = smoothstep(0.44, 0.96, r_u);
        float branch_u1 = 0.46 + 0.22 * fork_t;
        float branch_u2 = 0.74 + 0.14 * fork_t;
        float d_v1 = abs(abs_u - branch_u1) * arc_half;
        float d_v2 = abs(abs_u - branch_u2) * arc_half;
        // Discal cross-vein framing the base below label_radius
        float d_cross = abs(r_u - (0.505 + 0.032 * cos(u * 3.14159))) + smoothstep(0.68, 0.85, abs_u) * 0.08;
        float v_branch = max(1.0 - smoothstep(0.005, 0.017, d_v1),
                             (1.0 - smoothstep(0.004, 0.014, d_v2)) * smoothstep(0.56, 0.66, r_u));
        float v_cross = (1.0 - smoothstep(0.005, 0.016, d_cross)) * smoothstep(inner_r, inner_r + 0.06, r_u);
        float vein_mask = clamp(max(v_seam, max(v_branch * 0.92, v_cross * 0.80)), 0.0, 1.0);

        // Chitin vein shading: plush black-ebony tube with crisp glossy specular ridge
        float vein_hi = (1.0 - smoothstep(0.001, 0.008, min(seam_d, d_v1))) * (0.35 + 0.65 * pow(max(ndv, 0.0), 6.0));
        vec3 vein_col = mix(velvet_edge * 0.75, vec3(0.05, 0.035, 0.065), 0.5)
                      + mix(vec3(0.18, 0.36, 0.62), accent * 0.85, h) * vein_hi * 0.42;
        wing_col = mix(wing_col, vein_col, vein_mask * 0.94);

        // Velvety scalloped outer border band
        float border_w = 0.138 + 0.022 * sin(u * 9.424778) * 0.5;
        float velvet_mask = 1.0 - smoothstep(border_w - 0.026, border_w + 0.012, edge_in);
        // Subtle fine velvet nap grain (1 fbm call)
        float nap = fbm(p * 11.0);
        vec3 velvet_col = velvet_edge * (0.76 + 0.34 * nap) + vec3(0.02, 0.015, 0.04) * pow(max(1.0 - ndv, 0.0), 2.0);
        // Subtle gilded inner trim piping between iridescent wing field and velvet border
        float piping = 1.0 - smoothstep(0.004, 0.016, abs(edge_in - border_w));
        wing_col = mix(wing_col, velvet_col, velvet_mask * 0.96);
        wing_col = mix(wing_col, mix(wing_blue * 1.6 + vec3(0.15, 0.45, 0.75), accent * 1.15, 0.45 + 0.55 * h), piping * (0.55 + 0.40 * h));

        // Luminous pearled border eyespots / marginal dots inside velvet band
        float pearl_bloom = 0.0;
        vec3 pearl_bloom_col = vec3(0.0);
        if (border_pearls && edge_in < border_w + 0.02) {
            float dot_r_base = min(arc_half * 0.135, 0.029);
            float p_glow = 0.0;
            float p_core = 0.0;

            // Row 1: 3 primary nacre pearls centered on scallop lobes
            for (int i = 0; i < 3; i++) {
                float u_dot = (float(i) - 1.0) * 0.54;
                vec2 dp = vec2((u - u_dot) * arc_half, edge_in - 0.078);
                float dl = length(dp);
                float pr = dot_r_base * (i == 1 ? 1.18 : 0.92);
                float dot_m = 1.0 - smoothstep(pr * 0.55, pr, dl);
                float dot_hi = 1.0 - smoothstep(0.0, pr * 0.55, length(dp - vec2(-pr * 0.25, pr * 0.22)));
                p_core = max(p_core, dot_m);
                p_glow = max(p_glow, dot_hi);
            }
            // Row 2: 4 smaller marginal seed-pearls along outer scallop lip
            for (int j = 0; j < 4; j++) {
                float u_s = -0.72 + float(j) * 0.48;
                vec2 dp2 = vec2((u - u_s) * arc_half, edge_in - 0.036);
                float pr2 = dot_r_base * 0.56;
                float dot_m2 = 1.0 - smoothstep(pr2 * 0.48, pr2, length(dp2));
                p_core = max(p_core, dot_m2 * 0.92);
            }

            vec3 pearl_col = mix(vec3(0.84, 0.91, 1.0), mix(vec3(1.0, 0.95, 0.80), accent * 1.2, 0.45), h);
            pearl_col += vec3(0.35, 0.38, 0.42) * p_glow;
            wing_col = mix(wing_col, pearl_col, p_core * 0.96);
            pearl_bloom = p_core * (0.08 + 0.22 * h);
            pearl_bloom_col = pearl_col;
        }

        // Crisp opaque wing body for bulletproof readability on black and white desktops
        lay(o, wing_col, wing_cov * 0.97);
        if (pearl_bloom > 0.001) {
            o.rgb += pearl_bloom_col * pearl_bloom * wing_cov * outer_fade;
        }
    }

    // Hairline chitin rim contour
    float rim_line = (1.0 - smoothstep(0.0, max(px * 2.8, 0.009), abs(d_wing))) * vis * outer_fade;
    lay(o, mix(velvet_edge * 1.8 + vec3(0.12, 0.22, 0.42), accent, 0.35 + 0.55 * h), rim_line * 0.88);

    // 2. Center Velvet Chitin Thorax Medallion (0.0 .. 0.390)
    float d_hub = r_u - inner_r;
    float hub_cov = cover(d_hub) * vis;
    if (hub_cov > 0.0001) {
        float h_ang = safe_atan(p.x, p.y);
        vec3 hub_col = mix(vec3(0.062, 0.044, 0.092), vec3(0.034, 0.024, 0.052), smoothstep(0.0, inner_r, r_u));

        // Delicate recessed golden-chitin dorsal collar filigree near rim (keeps centre clear)
        float collar = smoothstep(inner_r - 0.085, inner_r - 0.012, r_u);
        float fili = 0.5 + 0.5 * cos(h_ang * 12.0 + r_u * 28.0);
        hub_col += mix(wing_blue * 0.65, accent * 0.72, 0.55) * collar * fili * 0.24;

        // Twin inner gilded hairline ring
        float inner_ring = 1.0 - smoothstep(0.003, 0.011, abs(r_u - (inner_r - 0.036)));
        hub_col = mix(hub_col, accent * 0.85, inner_ring * 0.55);

        lay(o, hub_col, hub_cov * 0.98);
    }

    // Burnished gold-chitin thorax bezel + progress_arc
    float bezel = (1.0 - smoothstep(0.004, 0.016, abs(d_hub))) * vis;
    lay(o, mix(accent * 0.72, vec3(0.95, 0.82, 0.52), 0.45), bezel * 0.92);

    float prog = progress_arc(p, 0.390 * pop, 0.016) * vis;
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.95, 0.74), 0.35);
        lay(o, prog_col, prog * 0.98);
        o.rgb += accent * prog * 0.26 * outer_fade;
    }

    return o;
}
