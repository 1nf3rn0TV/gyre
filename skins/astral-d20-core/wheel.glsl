float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) + abs(y) < 0.00001 ? 1.0 : x);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

float sd_poly_sector(float r, float local_a, float sub_hw, float apothem) {
    float cs = cos(clamp(local_a, -sub_hw, sub_hw));
    return r * cs - apothem;
}

float glitter_layer(vec2 uv, float scale, vec2 ldir, float t) {
    vec2 g = uv * scale;
    vec2 id = floor(g);
    vec2 f = fract(g) - 0.5;
    float h1 = hash(id);
    float h2 = hash(id + vec2(37.2, 19.7));
    vec2 jitter = (vec2(h1, h2) - 0.5) * 0.62;
    vec2 d = f - jitter;
    float rad = length(d);
    float flake_size = mix(0.05, 0.16, hash(id + vec2(11.3, 73.1)));
    float mask = 1.0 - smoothstep(flake_size * 0.35, flake_size, rad);
    float phase = h1 * TAU + dot(ldir, vec2(cos(h2 * TAU), sin(h2 * TAU))) * 3.4 + t * (0.9 + h2 * 1.6);
    float glint = pow(max(0.5 + 0.5 * sin(phase), 0.0), 10.0);
    return mask * glint;
}

vec3 inked_gold(vec3 base_col, vec2 dir, vec2 ldir, float bevel_n) {
    float top_l = 0.58 + 0.42 * dot(dir, ldir);
    float spec = pow(max(dot(dir, ldir) * 0.5 + 0.5, 0.0), 5.0);
    vec3 col = base_col * (0.68 + 0.44 * top_l) * (0.84 + 0.28 * bevel_n);
    col += vec3(1.0, 0.96, 0.80) * spec * 0.42;
    return col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.047, 0.059, 0.114);
    float vig = 1.0 - smoothstep(0.20, 1.95, r);
    vec3 col = base * (0.68 + 0.46 * vig);
    float n = fbm(p * 2.8);
    col += vec3(0.025, 0.016, 0.048) * (n - 0.45);
    // Subtle arcane d20 drafting triangles on tabletop mat
    float a = safe_atan(p.x, p.y);
    float ring = 1.0 - smoothstep(0.0, 0.008, abs(r - 1.28));
    float deca = 1.0 - smoothstep(0.0, 0.008, abs(r * cos(mod(a + 0.31416, 0.62832) - 0.31416) - 1.32));
    float guide = clamp(ring * 0.45 + deca * 0.65, 0.0, 1.0) * smoothstep(1.02, 1.20, r) * (1.0 - smoothstep(1.42, 1.72, r));
    col += vec3(0.32, 0.24, 0.10) * guide * 0.30;
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68) {
        return o;
    }

    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return o;
    }

    float op_scale = mix(0.32, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.08;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;
    float turn = (1.0 - open) * 0.6283;
    float a = safe_atan(q.x, q.y) - turn;
    float t = time * speed;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float pop_taper = cos(u * 1.5707963);
    float edge_ang = half_w - abs(s.angle);
    float signed_edge = (s.angle >= 0.0 ? -edge_ang : edge_ang);

    vec2 raw_l = mix(vec2(-0.50, 0.86), mouse * 0.76 + vec2(-0.18, 0.74), mouse_on * 0.60);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);
    vec2 parallax = (mouse * mouse_on) * 0.065;

    float fade_out = 1.0 - smoothstep(1.38, 1.65, raw_r);
    float open_fade = clamp(open, 0.0, 1.0);

    // Exact icosahedral polyhedral facet subdivision adapting seamlessly to count 2..12
    float sub_n = (count <= 2.5) ? 5.0 : ((count <= 4.5) ? 3.0 : ((count <= 8.5) ? 2.0 : 1.0));
    float sub_w = s.width / sub_n;
    float sub_hw = 0.5 * sub_w;
    float shifted_a = s.angle + half_w;
    float sub_idx = floor(clamp(shifted_a / max(sub_w, 0.0001), 0.0, sub_n - 0.001));
    float sub_local = shifted_a - (sub_idx + 0.5) * sub_w;
    float facet_lift = 0.036 * h_pop * pop_taper;
    float outer_ap = 1.028 + facet_lift;
    float vertex_r = 1.028 / max(cos(sub_hw), 0.75);
    float d_poly = sd_poly_sector(r, sub_local, sub_hw, outer_ap);

    // 1. Critical-hit radiant sunburst aura behind hovered polyhedral face (crosses outside rim!)
    if (crit_aura) {
        float crit_beam = 0.0;
        float crit_motes = 0.0;
        float step_w = TAU / max(count, 2.0);
        for (int i = 0; i < 12; i++) {
            if (float(i) >= count) {
                break;
            }
            float fi = float(i);
            float hi = clamp(heat(fi), 0.0, 1.0);
            if (hi > 0.01) {
                float ca = fi * step_w;
                float da = mod(a - ca + 3.14159265, TAU) - 3.14159265;
                float ang_fall = exp(-sq(da / max(step_w * 0.58, 0.22)));
                float ray_pat = 0.65 + 0.35 * sin(da * 14.0 - t * 2.2) * sin(da * 7.0 + t * 1.4);
                float rad_fall = smoothstep(0.88, 1.08, r) * (1.0 - smoothstep(1.10, 1.60, r));
                crit_beam += hi * ang_fall * rad_fall * ray_pat;
                // Orbiting critical-hit diamond sparks
                float sp_ang = da * 6.0 + sin(r * 12.0 - t * 2.4) * 0.6;
                float sp_wave = pow(max(cos(sp_ang), 0.0), 16.0);
                float sp_ring = 1.0 - smoothstep(0.0, 0.055, abs(r - (1.22 + 0.06 * sin(t * 2.8 + fi))));
                crit_motes += hi * ang_fall * sp_wave * sp_ring;
            }
        }
        float aura_m = clamp(crit_beam * 0.68 + crit_motes * 0.95, 0.0, 1.5) * fade_out * open_fade;
        o.rgb += mix(crit_glow, vec3(1.0, 0.95, 0.78), 0.42) * aura_m * 0.72;
    }

    // 2. Faceted polyhedral drop shadow
    vec2 sh_q = q + ldir * 0.042;
    float sh_r = length(sh_q);
    float d_sh = sh_r - 1.06;
    float sh_cov = (1.0 - smoothstep(-0.04, 0.30, d_sh)) * 0.46 * fade_out * vis;
    lay(o, vec3(0.018, 0.022, 0.045), sh_cov);

    // 3. Main faceted crystal-resin polyhedral body (r = 0.375 .. d_poly <= 0, tucked under hex core bezel)
    float d_body = max(0.375 - r, d_poly);
    float body_cov = cover(d_body);
    if (body_cov > 0.001) {
        // Periodic swirl coordinates for seamless liquid core (zero -PI/+PI seam, zero s.id)
        vec2 swirl_p = rot2(q - parallax, t * 0.22 + r * 0.45);
        float swirl_n1 = fbm(swirl_p * 2.4 + vec2(sin(t * 0.28), cos(t * 0.24)) * 0.45);
        vec2 warp_v = vec2(cos(swirl_n1 * TAU), sin(swirl_n1 * TAU)) * 0.28;
        float swirl_n2 = fbm(swirl_p * 3.6 + warp_v);

        // Subtle optical refraction of desktop backdrop capped strictly to preserve contrast
        vec3 refr = backdrop(p + warp_v * 0.08, 0.14);

        // Facet normal lighting across outer beveled edge & triangular D20 sub-planes
        float outer_bevel = smoothstep(-0.085, 0.0, d_poly);
        vec2 facet_dir = vec2(sin(sub_local), cos(sub_local));
        float facet_tilt = dot(rot2(facet_dir, a - sub_local), ldir);
        float tri_ridge_d = abs(r - mix(0.955, 0.855, abs(sub_local) / max(sub_hw, 0.0001)));
        float tri_band = smoothstep(0.84, 0.96, r);

        // Unpicked crystal resin: deep cosmic indigo with liquid amethyst-nebula currents
        vec3 core_fluid = mix(resin * 0.62, nebula * 0.92, smoothstep(0.28, 0.78, swirl_n2));
        core_fluid = mix(core_fluid, resin * 0.48, 0.36 * (1.0 - tri_band));
        // Keep label band (r = 0.56..0.82) deeply saturated dark indigo for >11:1 contrast with #faf2dc
        float label_zone = smoothstep(0.50, 0.60, r) * (1.0 - smoothstep(0.79, 0.88, r));
        core_fluid = mix(core_fluid, mix(resin * 0.55, nebula * 0.42, swirl_n2 * 0.45), label_zone * 0.58);
        core_fluid = mix(core_fluid, refr * 0.20 + resin * 0.45, 0.14);

        // Suspended parallax holographic mica glitter inside liquid core
        float g1 = glitter_layer(q - parallax * 1.25, 11.5, ldir, t);
        float g2 = glitter_layer(rot2(q - parallax * 0.65, 0.72), 18.0, ldir, t * 1.3);
        float glit = (g1 * 0.95 + g2 * 0.65) * glitter * (1.0 - label_zone * 0.52);
        vec3 glit_col = mix(vec3(0.68, 0.86, 1.0), accent * 1.25, g2 > g1 ? 0.65 : 0.25);
        core_fluid += glit_col * glit * 0.85;

        // Sharp resin bevel specular & prismatic facet bounce
        float rim_spec = pow(max(0.5 + 0.5 * facet_tilt, 0.0), 5.0) * outer_bevel;
        core_fluid += mix(nebula, vec3(0.78, 0.88, 1.0), 0.65) * rim_spec * 0.42;
        core_fluid *= 0.84 + 0.26 * (0.5 + 0.5 * facet_tilt);

        // Picked slice: luminous critical-hit gilded amber crystal (>11:1 contrast with #171005)
        vec3 crit_base = mix(accent, vec3(1.0, 0.94, 0.74), 0.46 + 0.18 * swirl_n2);
        crit_base = mix(crit_base, crit_glow * 1.15, outer_bevel * 0.45);
        crit_base += vec3(1.0, 0.97, 0.84) * (g1 * 0.45 + rim_spec * 0.35);
        // Ensure clean uniform luminous face under picked label
        crit_base = mix(crit_base, vec3(0.98, 0.88, 0.58), label_zone * 0.42);

        vec3 col = mix(core_fluid, crit_base, h);

        // Crisp D20 internal triangular icosahedral facet ridges (inked gold)
        vec3 gold_col = inked_gold(accent, dir, ldir, 1.0 - outer_bevel * 0.4);
        float outer_edge_ink = 1.0 - smoothstep(0.004, 0.015, abs(d_poly + 0.012));
        float tri_edge_ink = (1.0 - smoothstep(0.003, 0.011, tri_ridge_d)) * smoothstep(0.83, 0.86, r);
        float sub_div_d = (sub_hw - abs(sub_local)) * safe_r;
        float sub_ridge = (1.0 - smoothstep(0.003, 0.010, sub_div_d)) * smoothstep(0.84, 0.88, r);
        float inner_tri = (1.0 - smoothstep(0.003, 0.010, abs(r - (0.485 + 0.042 * cos(u * 3.14159265))))) * smoothstep(0.41, 0.43, r);

        float ink_net = clamp(outer_edge_ink * 0.95 + tri_edge_ink * 0.72 + sub_ridge * 0.65 + inner_tri * 0.78, 0.0, 1.0);
        // On picked bright gold face, darken inked edges slightly to bronze-obsidian so geometry stays crisp
        vec3 edge_finish = mix(gold_col, vec3(0.32, 0.20, 0.06), h * 0.68);
        col = mix(col, edge_finish, ink_net);

        // Decorative engraved gold chevron pip near the outer tip of each slice
        vec2 tip_p = vec2(s.angle * 0.94, r - 0.945);
        float chev = abs(abs(tip_p.x) * 1.4 + tip_p.y) - 0.016;
        float chev_m = (1.0 - smoothstep(0.002, 0.006, abs(chev))) * step(-0.025, tip_p.y) * step(tip_p.y, 0.018);
        col = mix(col, edge_finish, chev_m * 0.75);

        lay(o, col, body_cov * vis);
    }

    // 4. Inked-gold primary slice facet ridges & vertex corner caps
    float div_dist = edge_ang * safe_r;
    float in_span = smoothstep(0.390, 0.410, r) * (1.0 - smoothstep(vertex_r - 0.015, vertex_r + 0.015, r));
    if (in_span > 0.001) {
        // Carved bevel shadow flanking every primary icosahedron edge
        float bevel_sh = (1.0 - smoothstep(0.006, 0.026, div_dist)) * in_span;
        lay(o, vec3(0.03, 0.03, 0.07), bevel_sh * 0.48 * vis);

        float ridge_w = 0.012;
        float ridge_cov = cover(div_dist - ridge_w) * in_span;
        if (ridge_cov > 0.001) {
            float crown = 1.0 - clamp(div_dist / ridge_w, 0.0, 1.0);
            vec3 gcol = inked_gold(mix(accent * 0.86, accent * 1.22, crown), dir, ldir, crown);
            gcol += vec3(1.0, 0.96, 0.80) * pow(max(crown, 0.0), 3.0) * 0.34;
            lay(o, gcol, ridge_cov * vis);
        }
    }

    // Diamond vertex finials anchored cleanly on every outer polyhedral slice vertex
    vec2 vert_p = vec2(signed_edge * vertex_r, r - vertex_r);
    float d_vert = (abs(vert_p.x) + abs(vert_p.y)) * 0.7071 - 0.028;
    float vert_cov = cover(d_vert);
    if (vert_cov > 0.001) {
        vec3 vcol = inked_gold(accent * 1.15, dir, ldir, 1.0);
        float gem = cover(length(vert_p) - 0.010);
        vcol = mix(vcol, vec3(1.0, 0.96, 0.86), gem * 0.82);
        lay(o, vcol, vert_cov * vis);
    }

    // 5. Faceted central D20 table bezel & obsidian-sapphire core (r = 0.0 .. 0.435, zero s.id)
    float hex_a = mod(a + 0.5235988, 1.0471975) - 0.5235988;
    float d_core_outer = r * cos(hex_a) - 0.398;
    float d_core_inner = r * cos(hex_a) - 0.362;
    float bezel_cov = cover(max(d_core_outer, -d_core_inner));
    if (bezel_cov > 0.001) {
        float u_b = clamp((r * cos(hex_a) - 0.362) / 0.036, 0.0, 1.0);
        vec3 bcol = inked_gold(accent, dir, ldir, sin(u_b * 3.14159265));
        lay(o, bcol, bezel_cov * vis);
    }

    // Glowing arcane gold progress arc riding the central facet collar
    float prog_cov = progress_arc(p, 0.406 * op_scale, 0.018 * op_scale);
    if (prog_cov > 0.001) {
        vec3 pcol = mix(accent, vec3(1.0, 0.97, 0.84), 0.56);
        lay(o, pcol, prog_cov * vis);
        o.rgb += crit_glow * prog_cov * 0.44 * open_fade;
    }

    // Opaque deep indigo-obsidian central D20 face (guarantees >13:1 contrast for text_center)
    float core_cov = cover(d_core_inner);
    if (core_cov > 0.001) {
        vec2 cp = rot2(q - parallax * 0.5, -t * 0.18);
        float cn = noise(cp * 4.5);
        vec3 core_col = mix(vec3(0.038, 0.056, 0.125), resin * 0.62, 0.45 + 0.35 * cn);
        float c_glit = glitter_layer(q - parallax * 0.8, 15.0, ldir, t) * glitter * 0.45;
        core_col += accent * c_glit * smoothstep(0.20, 0.36, r);
        // Crisp faceted hexagonal inner gold hairline well outside centre text
        float inner_hex_edge = 1.0 - smoothstep(0.002, 0.007, abs(r * cos(hex_a) - 0.332));
        core_col = mix(core_col, accent * 0.84, inner_hex_edge * 0.56);
        core_col *= 0.86 + 0.14 * (1.0 - smoothstep(0.24, 0.37, r));
        lay(o, core_col, core_cov * vis);
    }

    // 6. Subtle picked-face crystalline inner sheen
    float pick_spark = h * pop_taper * (1.0 - smoothstep(0.0, 0.045, abs(d_poly))) * open_fade * fade_out;
    o.rgb += vec3(1.0, 0.92, 0.66) * pick_spark * 0.45;

    return o;
}
