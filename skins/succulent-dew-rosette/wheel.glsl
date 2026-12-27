float safe_atan(float y, float x) {
    return atan(y, (abs(x) < 0.00001 && abs(y) < 0.00001) ? 0.00001 : x);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 slate = vec3(0.051, 0.086, 0.075);
    vec3 corner = vec3(0.026, 0.045, 0.039);
    vec3 col = mix(slate, corner, smoothstep(0.18, 1.55, r));

    // Subtle conservatory limestone grain and dappled greenhouse light
    float stone = fbm(p * 3.6 + vec2(0.4, -0.9));
    float dapple = smoothstep(0.38, 0.85, stone) * (1.0 - smoothstep(0.55, 1.65, r));
    col += vec3(0.032, 0.056, 0.044) * dapple;
    return col;
}

// Pointed fleshy succulent petal radial contour for normalized slice coord u in [-1, 1]
float petal_radius(float u_norm, float lift) {
    float au = clamp(abs(u_norm), 0.0, 1.0);
    float shoulder = pow(max(cos(au * 1.5707963), 0.0), 0.56);
    float mucro = pow(max(1.0 - au, 0.0), 2.35);
    return 0.855 + 0.175 * shoulder + 0.145 * mucro + 0.085 * lift * shoulder;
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
    float outer_fade = 1.0 - smoothstep(1.26, 1.63, r);
    float px = 1.0 / max(radius, 1.0);

    Slice s = slice_at(p, (1.0 - open) * 0.38);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(s.angle / half_w, -1.0, 1.0);
    float abs_u = abs(u);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    float seam_d = (half_w - abs(s.angle)) * r_u;
    float arc_half = half_w * r_u;
    float inner_r = 0.388;

    // Neighbor slice heat for staggered back-layer guard sepals
    float nb_id = (u >= 0.0) ? mod(s.id + 1.0, count) : mod(s.id - 1.0 + count, count);
    float h_nb = clamp(heat(nb_id), 0.0, 1.0);
    float h_back = max(h, h_nb) * 0.65;

    // Gentle living botanical breathing (front tapers at cleft; back uses continuous global phase)
    float breath = 0.009 * sin(time * 1.15 + s.id * 1.3);
    float front_env = max(cos(abs_u * 1.5707963), 0.0);
    float back_breath = 0.006 * sin(time * 1.15);

    // Front fleshy petal silhouette & staggered back-layer sepal silhouette (offset by half a slice)
    float front_r = petal_radius(u, h_pop) + breath * front_env;
    float u_back = (u >= 0.0) ? (u - 1.0) : (u + 1.0);
    float back_r = petal_radius(u_back, h_back * 0.55) * 0.945 - 0.01 + back_breath;

    float d_front = r_u - front_r;
    float d_back = r_u - back_r;
    float d_union = min(d_front, d_back);

    // Shared organic waxy farina & botanical cellular texture (1 fbm call)
    float f_wax = fbm(p * 6.5 + vec2(1.1, -0.7));

    // Mouse greenhouse sun direction
    vec2 sun_pos = mix(vec2(-0.55, 0.72), mouse, 0.80 * mouse_on);
    vec3 ldir = normalize(vec3(sun_pos - p, 1.10));
    vec3 vdir = normalize(vec3((mouse - p) * (0.55 * mouse_on), 1.0));
    vec2 rad_dir = p / max(r, 0.0001);
    vec2 tan_dir = vec2(rad_dir.y, -rad_dir.x);

    // 1. Soft conservatory shadow beneath layered rosette
    float shad = (1.0 - smoothstep(-0.04, 0.24, d_union)) * outer_fade * vis;
    lay(o, vec3(0.016, 0.026, 0.022), shad * (desktop ? 0.64 : 0.48));

    // Warm crimson-amber backlight aura when picked petal opens
    if (h_pop > 0.01) {
        float aura = exp(-max(d_front, 0.0) * 13.0) * h_pop * outer_fade * vis;
        o.rgb += mix(tip_crimson, accent, 0.48) * aura * 0.34;
    }

    // 2. Back-Layer Staggered Guard Sepals (peeking between front petal clefts)
    float back_cov = cover(d_back) * vis;
    if (back_cov > 0.0001) {
        float back_edge = max(back_r - r_u, 0.0);
        float back_au = clamp(abs(u_back), 0.0, 1.0);
        float back_tip = pow(max(1.0 - back_au, 0.0), 1.8) * (1.0 - smoothstep(0.0, 0.26, back_edge));
        float back_rim = 1.0 - smoothstep(0.0, 0.065, back_edge);

        vec3 back_col = mix(leaf_jade * 0.42, leaf_jade * 0.68, smoothstep(0.55, back_r, r_u));
        // Crimson anthocyanin blush on back sepal tips
        back_col = mix(back_col, tip_crimson * 0.82, clamp(back_tip * 0.92 + back_rim * 0.42, 0.0, 0.92));
        // Subtle powdery farina wax on back sepal shoulders
        back_col = mix(back_col, vec3(0.46, 0.60, 0.56), 0.16 * clamp(wax_bloom, 0.0, 1.5) * (0.6 + 0.4 * f_wax));
        // Deep cast occlusion shadow from the overlapping front rosette petals!
        float overlap_ao = smoothstep(-0.02, 0.10, d_front);
        back_col *= (0.48 + 0.52 * overlap_ao);
        back_col += mix(tip_crimson, accent, 0.4) * h_back * 0.16;

        lay(o, back_col, back_cov * 0.97);
    }

    // 3. Front-Layer Hero Fleshy Pointed Succulent Petals
    float front_cov = cover(d_front) * vis;
    if (front_cov > 0.0001) {
        float edge_in = max(front_r - r_u, 0.0);
        float label_zone = 1.0 - smoothstep(0.11, 0.23, abs(r_u - 0.68));

        // Plump 3D succulent leaf normal: fleshy beveled edges + gently spooned upper face + central keel
        float edge_bevel = 1.0 - smoothstep(0.0, 0.095, min(edge_in, seam_d));
        float spoon_u = sin(u * 3.14159265) * 0.36;
        float keel = -sign(u) * exp(-abs_u * 6.5) * 0.18 * smoothstep(0.42, 0.95, r_u);
        float rad_dome = 0.28 * smoothstep(inner_r, front_r, r_u) + 0.32 * edge_bevel;
        vec3 leaf_n = normalize(vec3(rad_dir * rad_dome + tan_dir * (spoon_u + keel), 1.0));

        float ndl = clamp(dot(leaf_n, ldir), 0.0, 1.0);
        float ndv = clamp(dot(leaf_n, vdir), 0.0, 1.0);
        vec3 hdir = normalize(ldir + vdir);
        float wax_spec = pow(max(dot(leaf_n, hdir), 0.0), 16.0);
        float fresnel = pow(max(1.0 - ndv, 0.0), 2.3);

        // Anthocyanin crimson blush along fleshy margins & pointed mucronate apex
        float margin_blush = 1.0 - smoothstep(0.015, 0.115, min(edge_in, seam_d * 1.15));
        float tip_blush = pow(max(1.0 - abs_u, 0.0), 1.65) * (1.0 - smoothstep(0.0, 0.30, edge_in));
        float sharp_tip = pow(max(1.0 - abs_u, 0.0), 3.6) * (1.0 - smoothstep(0.0, 0.13, edge_in));
        float crimson_w = clamp(tip_blush * 0.95 + margin_blush * 0.52, 0.0, 1.0);

        // Subtle longitudinal botanical leaf vasculature
        float rib_vein = 0.5 + 0.5 * sin(u * 15.70796 + f_wax * 2.4);
        float midrib_hi = exp(-abs_u * 9.0) * smoothstep(0.44, 0.98, r_u);

        // Unpicked petal: lush deep succulent jade with powdery farina bloom & glossy crimson tips
        vec3 jade_lit = mix(leaf_jade * 0.45, leaf_jade * 0.88, 0.35 + 0.65 * ndl);
        jade_lit *= (0.93 + 0.10 * rib_vein);
        // Powdery silvery-sage epicuticular farina bloom strongest at grazing angles & shoulders
        float farina_amt = clamp((0.20 + 0.42 * fresnel + 0.14 * f_wax) * wax_bloom * (1.0 - 0.55 * sharp_tip), 0.0, 0.62);
        vec3 unpicked = mix(jade_lit, vec3(0.50, 0.67, 0.62), farina_amt * (1.0 - 0.58 * label_zone));
        // Crimson tip & fleshy edge pigmentation
        vec3 ruby = mix(tip_crimson * 0.82, vec3(0.95, 0.16, 0.34), sharp_tip);
        unpicked = mix(unpicked, ruby, crimson_w * (1.0 - 0.55 * label_zone));
        unpicked += vec3(0.32, 0.46, 0.40) * midrib_hi * 0.12 * (1.0 - 0.70 * label_zone);
        // Keep label landing zone dark & rich so soft ivory text (#f4f8ec) reads >10.5:1
        unpicked = mix(unpicked, min(unpicked, vec3(0.14, 0.28, 0.22)), label_zone * 0.62);

        // Picked petal: warm backlit carnivorous nectar-peach & rose-ivory subsurface glow + blazing ruby tip
        vec3 nectar_core = mix(tip_crimson, vec3(1.0, 0.92, 0.82), 0.66);
        vec3 nectar_edge = mix(accent, vec3(1.0, 0.82, 0.68), 0.45);
        vec3 picked = mix(nectar_core, nectar_edge, 0.32 * fresnel + 0.18 * ndl);
        picked *= (0.92 + 0.10 * rib_vein);
        // Blazing glossy ruby-crimson pointed tip contrasting against the luminous pale rose-ivory interior
        picked = mix(picked, mix(tip_crimson * 1.15, vec3(1.0, 0.24, 0.40), 0.55), clamp(tip_blush * 0.88 + margin_blush * 0.32, 0.0, 0.92) * (1.0 - 0.85 * label_zone));

        vec3 petal_col = mix(unpicked, picked, h);

        // Soft waxy highlight & fleshy inner cleft shadow between adjacent front petals
        petal_col += mix(vec3(0.45, 0.62, 0.54), vec3(0.32, 0.20, 0.18), h) * wax_spec * 0.24 * (1.0 - 0.60 * label_zone * (1.0 - h));
        float seam_ao = 1.0 - smoothstep(0.0, 0.042, seam_d);
        petal_col *= (1.0 - 0.44 * seam_ao);
        // Translucent backlit fleshy margin rim glow
        float sss_rim = (1.0 - smoothstep(0.0, 0.032, edge_in)) * (0.45 + 0.55 * h);
        petal_col += mix(tip_crimson, accent, 0.42 + 0.35 * h) * sss_rim * 0.38;

        // 4. Crystal-Clear backdrop()-Refracting Dewdrops Resting on Fleshy Petals
        if (dewdrops_on && dew_size > 0.01) {
            float drop_scale = clamp(dew_size, 0.0, 1.5);
            float max_dr = min(arc_half * 0.175, 0.056) * drop_scale;
            float side_sign = (mod(s.id, 2.0) < 0.5) ? 1.0 : -1.0;

            // Drop A: plump hero dewdrop near the outer fleshy shoulder (clear of label_radius)
            float r_a = 0.875 + 0.03 * h_pop;
            float u_a = side_sign * 0.34;
            float rad_a = max_dr * (0.92 + 0.14 * hash(vec2(s.id, 1.7)));
            vec2 dp_a = vec2((u - u_a) * arc_half, r_u - r_a);

            // Drop B: delicate secondary dewdrop near the inner fleshy base
            float r_b = 0.515;
            float u_b = -side_sign * 0.40;
            float rad_b = max_dr * 0.62;
            vec2 dp_b = vec2((u - u_b) * arc_half, r_u - r_b);

            float da = length(dp_a) - rad_a;
            float db = length(dp_b) - rad_b;

            // Subtle darkened contact shadow cast beneath each droplet away from light in local (arc, radial) space
            vec2 l_loc = vec2(dot(ldir.xy, tan_dir), dot(ldir.xy, rad_dir));
            vec2 sh_off = -(l_loc / max(length(l_loc), 0.001)) * (max_dr * 0.28);
            float sh_a = 1.0 - smoothstep(rad_a * 0.62, rad_a * 1.28, length(dp_a - sh_off));
            float sh_b = 1.0 - smoothstep(rad_b * 0.62, rad_b * 1.28, length(dp_b - sh_off));
            float drop_sh = max(sh_a, sh_b * 0.85) * smoothstep(0.01, 0.05, edge_in);
            petal_col *= (1.0 - 0.38 * drop_sh);

            // Select active dewdrop & evaluate single backdrop() refraction outside any loop
            bool use_a = (da <= db);
            float d_drop = use_a ? da : db;
            vec2 dp = use_a ? dp_a : dp_b;
            float dr = max(use_a ? rad_a : rad_b, 0.0001);
            float drop_cov = cover(d_drop) * smoothstep(0.005, 0.032, edge_in);

            if (drop_cov > 0.001) {
                vec2 qn = clamp(dp / dr, -1.0, 1.0);
                float qz = sqrt(max(1.0 - dot(qn, qn), 0.001));
                // Convert local (arc, radial) dome normal to screen-space normal
                vec2 world_n2 = tan_dir * qn.x + rad_dir * qn.y;
                vec3 drop_n = normalize(vec3(world_n2, qz));

                // Single backdrop() refraction sample bending background through the water lens
                vec3 refr_bg = backdrop(p - world_n2 * (0.145 * drop_scale), 0.0);
                // Blend refracted backdrop with magnified translucent leaf tint (clean over black & white desktops)
                float bg_w = desktop ? 0.42 : 0.56;
                vec3 lens_col = mix(petal_col * 1.28 + vec3(0.04, 0.08, 0.07), refr_bg * 0.92 + vec3(0.06, 0.12, 0.10), bg_w);

                // Internal inverted caustic crescent on the rim opposite the sun direction
                vec2 l2 = normalize(vec2(ldir.x + 0.0001, ldir.y + 0.0001));
                float rim_caustic = smoothstep(0.48, 0.96, length(qn)) * smoothstep(0.10, 0.85, -dot(world_n2, l2));
                lens_col += mix(vec3(0.76, 0.96, 0.88), vec3(1.0, 0.90, 0.78), h) * rim_caustic * 0.65;

                // Crisp Fresnel rim & razor-sharp sunlit specular pinpoint
                float drop_fres = pow(max(1.0 - qz, 0.0), 2.5);
                vec3 dh = normalize(ldir + vec3(0.0, 0.0, 1.0));
                float drop_spec = pow(max(dot(drop_n, dh), 0.0), 64.0);
                lens_col = mix(lens_col, vec3(0.90, 0.98, 0.96), drop_fres * 0.42);
                lens_col += vec3(1.0, 0.99, 0.96) * drop_spec * 1.35;

                petal_col = mix(petal_col, lens_col, drop_cov * 0.96);
            }
        }

        lay(o, petal_col, front_cov * 0.98);
    }

    // Fine glossy crimson-wax petal outline
    float rim_hi = (1.0 - smoothstep(0.0, max(px * 2.6, 0.008), abs(d_front))) * vis * outer_fade;
    lay(o, mix(tip_crimson * 0.95, vec3(1.0, 0.82, 0.76), 0.30 + 0.45 * h), rim_hi * 0.82);

    // 5. Miniature Inner Bud Petals Framing the Blossom Heart (r ~ 0.36 .. 0.45)
    float bud_env = max(cos(u * 1.5707963), 0.0);
    float bud_r = inner_r + 0.048 * pow(bud_env, 1.4) + 0.022 * h_pop * bud_env;
    float d_bud = r_u - bud_r;
    float bud_cov = cover(d_bud) * smoothstep(inner_r - 0.03, inner_r + 0.005, r_u) * vis;
    if (bud_cov > 0.0001) {
        float bud_tip = smoothstep(inner_r + 0.01, bud_r, r_u);
        vec3 bud_col = mix(leaf_jade * 0.65, mix(tip_crimson, accent, 0.32 + 0.35 * h), bud_tip * 0.85);
        lay(o, bud_col, bud_cov * 0.96);
    }

    // 6. Center Carnivorous Blossom Heart & Pistil Crown (0.0 .. 0.388)
    float d_hub = r_u - inner_r;
    float hub_cov = cover(d_hub) * vis;
    if (hub_cov > 0.0001) {
        float ang = safe_atan(p.x, p.y);
        vec3 heart_col = mix(vec3(0.115, 0.042, 0.068), vec3(0.058, 0.022, 0.036), smoothstep(0.0, inner_r, r_u));

        // Subtle golden stamen pollen corona tucked near outer rim (keeps center clear for text_center)
        float stamen_band = smoothstep(inner_r - 0.072, inner_r - 0.015, r_u);
        float pollen = pow(max(0.5 + 0.5 * cos(ang * 18.0 + sin(r_u * 20.0)), 0.0), 6.0);
        heart_col += mix(tip_crimson * 0.45, accent * 0.75, pollen) * stamen_band * 0.28;

        // Strictly dark velvet burgundy heart so text_center (#fff5e6) reads >15:1
        lay(o, heart_col, hub_cov * 0.98);
    }

    // Crimson-gold nectar bezel + progress_arc
    float bezel = (1.0 - smoothstep(0.004, 0.015, abs(d_hub))) * vis;
    lay(o, mix(tip_crimson * 0.90, accent, 0.58), bezel * 0.90);

    float prog = progress_arc(p, 0.388 * pop, 0.016) * vis;
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.95, 0.78), 0.36);
        lay(o, prog_col, prog * 0.98);
        o.rgb += accent * prog * 0.25 * outer_fade;
    }

    return o;
}
