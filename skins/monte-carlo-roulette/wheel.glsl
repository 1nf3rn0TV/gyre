vec3 ground(vec2 p) {
    float r = length(p);
    // Fine Monaco baize green casino felt with subtle directional nap
    float felt = noise(p * 42.0) * 0.5 + noise(p * 95.0) * 0.5;
    vec3 baize_c = vec3(0.045, 0.138, 0.098);
    vec3 baize_d = vec3(0.025, 0.082, 0.058);
    vec3 col = mix(baize_d, baize_c, 0.40 + 0.35 * felt + 0.25 * (1.0 - smoothstep(0.0, 1.2, r)));
    // Subtle gold hairline table ring on baize
    float line_m = 1.0 - smoothstep(0.002, 0.009, abs(r - 1.32));
    col = mix(col, vec3(0.42, 0.34, 0.16), line_m * 0.28);
    col *= 1.0 - 0.34 * smoothstep(0.45, 1.60, r);
    return col;
}

float sd_diamond(vec2 q, vec2 sz) {
    vec2 a = abs(q) / max(sz, vec2(0.0001));
    return (a.x + a.y - 1.0) * min(sz.x, sz.y) * 0.7071;
}

vec3 shade_ivory_ball(vec2 dpos, float br, vec2 ldir) {
    vec2 nxy = dpos / max(br, 0.0001);
    float nz = sqrt(max(1.0 - dot(nxy, nxy), 0.0001));
    vec3 n = normalize(vec3(nxy, nz));
    vec3 l3 = normalize(vec3(ldir * 0.72, 0.78));
    vec3 h3 = normalize(l3 + vec3(0.0, 0.0, 1.0));
    float diff = max(dot(n, l3), 0.0);
    float spec = pow(max(dot(n, h3), 0.0), 44.0);
    float rim = pow(max(1.0 - nz, 0.0), 2.5);
    vec3 ivory_lo = vec3(0.56, 0.51, 0.42);
    vec3 ivory_hi = vec3(0.99, 0.96, 0.88);
    vec3 col = mix(ivory_lo, ivory_hi, 0.28 + 0.72 * diff);
    col += vec3(1.0, 0.99, 0.95) * spec * 1.15;
    col += vec3(0.75, 0.65, 0.45) * rim * 0.18;
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return o;
    }

    float sc = max(open, 0.001);
    vec2 wp = p / sc;
    float r = length(wp);
    float open_a = smoothstep(0.02, 0.30, open);

    // Rotor spin on open matching [wheel].open_turn = 0.7854
    float turn = (1.0 - open) * 0.7854;
    Slice s = slice_at(wp, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float hw = s.width * 0.5;

    // Check whether any slice is currently picked (for ivory ball drop transition)
    float max_h = 0.0;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        max_h = max(max_h, clamp(heat(float(i)), 0.0, 1.0));
    }

    vec2 sloc = vec2(r * cos(s.angle), r * sin(s.angle));
    vec2 wall_n = vec2(-sin(hw), cos(hw));
    float d_wall = dot(vec2(sloc.x, abs(sloc.y)), wall_n);

    vec2 light_dir = normalize(vec2(-0.52, 0.78) + mouse * 0.44 * mouse_on);
    vec2 rdir = wp / max(r, 0.0001);
    float world_ang = atan(wp.y, wp.x + 0.00001);

    // Gently fluted luxury mahogany bowl outer silhouette (adapts to count)
    float flute = cos(s.angle * 2.0 * (3.14159265 / max(s.width, 0.001))) * 0.006;
    float r_bowl_out = 1.135 + flute;
    float r_apron_out = 1.075;
    float r_rotor_out = 0.958;
    float r_pocket_in = 0.812;
    float r_hub_out = 0.414;

    // Grounded drop shadow
    float sh_d = length(wp - vec2(0.028, -0.044)) - r_bowl_out;
    float sh_a = (1.0 - smoothstep(-0.04, 0.24, sh_d)) * 0.56 * open_a;
    sh_a *= (1.0 - smoothstep(1.38, 1.64, r_raw));
    lay(o, vec3(0.015, 0.018, 0.014), sh_a);

    // Subtle warm chandelier gold aura on picked wheel edge
    if (h_pop > 0.02) {
        float aura = (1.0 - smoothstep(1.06, 1.46, r_raw)) * smoothstep(0.92, 1.14, r_raw);
        o.rgb += accent * aura * h_pop * 0.36 * open_a * (1.0 - smoothstep(1.40, 1.64, r_raw));
    }

    // 1. Lacquered Rosewood Outer Bowl & Concave Ball-Track Apron (0.958 .. r_bowl_out)
    float bowl_m = cover(r - r_bowl_out) * open_a;
    if (bowl_m > 0.001) {
        // Turned rosewood burl grain (periodic world coords, zero -x seam)
        float wood_n = fbm(wp * 4.5 + rdir * 1.8);
        float burl = sin(r * 42.0 + wood_n * 5.2) * 0.5 + 0.5;
        vec3 rw_dark = rosewood * 0.46;
        vec3 rw_rich = rosewood * 1.24 + vec3(0.08, 0.02, 0.01);
        vec3 wood_col = mix(rw_dark, rw_rich, 0.35 + 0.45 * burl + 0.20 * wood_n);

        // Concave ball-track shading (r_rotor_out .. r_apron_out) vs domed lip (r_apron_out .. r_bowl_out)
        float lip_t = clamp((r - r_apron_out) / max(r_bowl_out - r_apron_out, 0.01), 0.0, 1.0);
        float apron_t = clamp((r - r_rotor_out) / max(r_apron_out - r_rotor_out, 0.01), 0.0, 1.0);
        float in_lip = smoothstep(r_apron_out - 0.008, r_apron_out + 0.008, r);

        float slope_lip = -(lip_t * 2.0 - 1.0) * 0.78;
        float slope_apron = (apron_t * 2.0 - 0.55) * 0.62;
        float slope = mix(slope_apron, slope_lip, in_lip);
        vec3 n_wood = normalize(vec3(rdir * slope, 0.78));
        vec3 l3 = normalize(vec3(light_dir * 0.74, 0.72));
        vec3 h3 = normalize(l3 + vec3(0.0, 0.0, 1.0));
        float diff = max(dot(n_wood, l3), 0.0);
        float spec = pow(max(dot(n_wood, h3), 0.0), 28.0) * lacquer_gloss;

        wood_col *= 0.62 + 0.52 * diff;
        // Deep concave groove shadow at the ball-track apron crease
        float crease_ao = 1.0 - smoothstep(0.0, 0.032, abs(r - r_apron_out));
        wood_col *= 1.0 - 0.38 * crease_ao;
        // French-polish mahogany clearcoat reflection
        wood_col += vec3(1.0, 0.90, 0.74) * spec * 0.55;

        // Turned brass inlay trim rings at lip crest and rotor edge
        float outer_brass = cover(abs(r - 1.116) - 0.0075);
        float inner_brass = cover(abs(r - r_rotor_out) - 0.011);
        float aniso = 0.55 + 0.45 * pow(abs(dot(rdir, light_dir)), 1.6);
        vec3 brass_c = mix(vec3(0.55, 0.39, 0.16), accent * 1.15, aniso);
        wood_col = mix(wood_col, brass_c, max(outer_brass, inner_brass) * 0.95);

        lay(o, wood_col, bowl_m);
    }

    // 2. Faceted Brass Diamond Deflectors mounted on the concave apron (one per slice divider!)
    // Placed seamlessly at slice boundaries (abs(s.angle) -> hw) for any count 2..12
    if (r > 0.96 && r < 1.08) {
        float ang_to_edge = hw - abs(s.angle);
        vec2 def_q = vec2(r - 1.018, ang_to_edge * 1.018);
        vec2 d_sz = vec2(0.020, 0.038);
        float d_def = sd_diamond(def_q, d_sz);
        vec2 tdir = vec2(-rdir.y, rdir.x);
        float side_sgn = (s.angle >= 0.0) ? 1.0 : -1.0;
        float sh_r = dot(-light_dir, rdir) * 0.010;
        float sh_t = dot(-light_dir, tdir) * (-side_sgn) * 0.010;
        float d_def_sh = sd_diamond(vec2(def_q.x - sh_r, abs(def_q.y - sh_t)), d_sz * 1.08);
        lay(o, vec3(0.03, 0.01, 0.008), (1.0 - smoothstep(-0.004, 0.018, d_def_sh)) * 0.45 * open_a);

        float def_m = cover(d_def) * open_a;
        if (def_m > 0.001) {
            // 4-facet world-lit pyramid brass bevel
            float sx = (def_q.x >= 0.0) ? 1.0 : -1.0;
            vec2 fac_n = normalize(rdir * sx * 0.72 + tdir * (-side_sgn) * 0.55 + vec2(0.0001, 0.0001));
            float fac_l = 0.42 + 0.58 * max(dot(fac_n, light_dir), 0.0);
            vec3 def_col = mix(vec3(0.46, 0.31, 0.12), accent * 1.25, fac_l);
            float ridge_hi = 1.0 - smoothstep(0.0, 0.006, min(abs(def_q.x), abs(def_q.y)));
            def_col += vec3(0.42, 0.35, 0.20) * ridge_hi;
            lay(o, def_col, def_m);
        }
    }

    // 3. Rotor Wheel Pockets: Emerald Zero, Crimson Rouge, Obsidian Noir (0.414 .. 0.958)
    float rotor_m = cover(r - (r_rotor_out - 0.008)) * open_a;
    if (rotor_m > 0.001) {
        // Casino pocket color assignment adapting cleanly to ANY count 2..12
        float is_zero = 1.0 - step(0.5, s.id);
        float is_odd = step(0.5, mod(s.id, 2.0));
        vec3 noir_col = vec3(0.088, 0.092, 0.112);
        vec3 pocket_base = mix(noir_col, rouge_col, is_odd);
        pocket_base = mix(pocket_base, emerald_zero, is_zero);

        // Micro-lacquered satin grain & brushed radial sheen
        float satin = noise(sloc * vec2(26.0, 14.0)) * 0.10;
        vec3 p_col = pocket_base * (0.86 + 0.24 * smoothstep(0.42, 0.80, r) + satin);

        // Recessed outer pocket ball cradle (0.812 .. 0.950) slightly deeper velvet-lacquer
        float in_cradle = smoothstep(r_pocket_in - 0.008, r_pocket_in + 0.008, r);
        float cradle_ao = smoothstep(r_pocket_in, r_pocket_in + 0.03, r) * (1.0 - smoothstep(0.915, 0.952, r));
        p_col *= mix(1.0, 0.68 + 0.32 * cradle_ao, in_cradle);

        // Picked slice lights up into champagne-gold luxury spotlight (high contrast with #1b1008 text_picked!)
        vec3 picked_c = mix(accent, vec3(0.99, 0.91, 0.66), 0.38 + 0.24 * smoothstep(0.45, 0.80, r));
        picked_c *= mix(1.0, 0.80 + 0.20 * cradle_ao, in_cradle);
        // Subtle radial champagne silk reflection
        float silk = pow(max(dot(rdir, light_dir), 0.0), 4.0);
        picked_c += vec3(0.14, 0.11, 0.05) * silk;

        p_col = mix(p_col, picked_c, h * 0.96);

        // Pocket fret wall ambient occlusion shadow
        float fret_ao = smoothstep(-0.036, -0.011, d_wall);
        p_col *= 1.0 - 0.36 * fret_ao;

        // Glossy overhead casino lamp specular across the rotor cone
        vec3 n_cone = normalize(vec3(rdir * 0.28, 0.96));
        vec3 l3 = normalize(vec3(light_dir * 0.65, 0.76));
        float lamp_spec = pow(max(dot(n_cone, normalize(l3 + vec3(0.0, 0.0, 1.0))), 0.0), 18.0) * lacquer_gloss;
        p_col += vec3(1.0, 0.94, 0.80) * lamp_spec * (0.18 + 0.14 * h);

        // Crisp gilt hairline separating label band from outer ball cradle (r = 0.812)
        float gilt_line = cover(abs(r - r_pocket_in) - 0.0075);
        float aniso_g = 0.50 + 0.50 * pow(abs(dot(rdir, light_dir)), 1.8);
        vec3 brass_g = mix(vec3(0.56, 0.40, 0.16), accent * 1.18, aniso_g);
        p_col = mix(p_col, brass_g, gilt_line * 0.94);

        // Milled radial brass frets separating every slice (works identically for count 2..12)
        float fret_w = mix(0.010, 0.012, h);
        float fret_m = cover(abs(d_wall) - fret_w);
        if (fret_m > 0.001) {
            float fret_ridge = 1.0 - smoothstep(0.0, fret_w, abs(d_wall));
            vec3 fret_col = mix(vec3(0.48, 0.34, 0.14), accent * 1.25, 0.35 + 0.65 * fret_ridge * aniso_g);
            p_col = mix(p_col, fret_col, fret_m);
        }

        lay(o, p_col, rotor_m);
    }

    // 4. Glossy 3D Ivory Roulette Ball
    if (ivory_ball) {
        float ball_r = 0.044;

        // A) Ball cruising smoothly around the upper rosewood ball track when idle (no slice picked)
        float idle_vis = (1.0 - smoothstep(0.02, 0.30, max_h)) * open_a;
        if (idle_vis > 0.002) {
            float orb_ang = -time * speed * 1.85 + turn;
            vec2 b_center = vec2(sin(orb_ang), cos(orb_ang)) * 1.036;
            vec2 dp_orb = wp - b_center;
            float d_orb = length(dp_orb) - ball_r;
            // Soft cast shadow on rosewood track
            float d_orb_sh = length(dp_orb - vec2(0.014, -0.016)) - ball_r * 1.08;
            lay(o, vec3(0.02, 0.01, 0.008), (1.0 - smoothstep(-0.008, 0.024, d_orb_sh)) * 0.52 * idle_vis);
            float orb_m = cover(d_orb) * idle_vis;
            if (orb_m > 0.001) {
                lay(o, shade_ivory_ball(dp_orb, ball_r, light_dir), orb_m);
            }
        }

        // B) Ball physically dropping radially into the picked slice's outer pocket cradle!
        if (h_pop > 0.02) {
            float drop_t = smoothstep(0.02, 0.95, h);
            float bounce = (h_pop - 1.0) * 0.045;
            float b_rad = mix(1.036, 0.882, drop_t) - bounce;
            // Tiny damped pocket-fret rattle along slice tangent during settle
            float rattle = sin(h_pop * 14.0 + time * speed * 4.0) * (1.0 - drop_t) * min(hw * 0.35, 0.07);
            vec2 b_loc = vec2(b_rad, rattle);
            vec2 dp_loc = sloc - b_loc;
            float d_drop = length(dp_loc) - ball_r;
            float drop_vis = smoothstep(0.02, 0.24, h_pop) * open_a;

            // Contact shadow cast onto the illuminated pocket cradle floor
            float d_sh_loc = length(dp_loc - vec2(-0.010, -0.012)) - ball_r * 1.12;
            lay(o, vec3(0.04, 0.02, 0.01), (1.0 - smoothstep(-0.008, 0.026, d_sh_loc)) * 0.56 * drop_vis);

            float drop_m = cover(d_drop) * drop_vis;
            if (drop_m > 0.001) {
                // Convert local offset into world-aligned shading vector for consistent lamp highlight
                vec2 s_rad = wp / max(r, 0.0001);
                vec2 s_tan = vec2(s_rad.y, -s_rad.x);
                vec2 dp_world = s_rad * dp_loc.x + s_tan * dp_loc.y;
                lay(o, shade_ivory_ball(dp_world, ball_r, light_dir), drop_m);
            }
        }
    }

    // 5. Progress arc as gilt brass ring orbiting the central turret collar
    float prog = progress_arc(wp, 0.422, 0.012) * open_a;
    if (prog > 0.001) {
        vec3 pg_col = mix(accent, vec3(1.0, 0.92, 0.65), 0.45);
        lay(o, pg_col, prog);
        o.rgb += pg_col * prog * 0.40;
    }

    // 6. Central Casino Turret Collar & Obsidian Hub (0.0 .. 0.414)
    // Solid dark obsidian center guarantees >16:1 contrast for text_center on both #000 and #fff desktops!
    float hub_sh = (1.0 - smoothstep(-0.01, 0.055, r - r_hub_out)) * open_a;
    lay(o, vec3(0.015, 0.012, 0.010), hub_sh * 0.58);

    float hub_m = cover(r - r_hub_out) * open_a;
    if (hub_m > 0.001) {
        // Turned brushed brass bezel ring (0.358 .. 0.414)
        float aniso_h = 0.45 + 0.55 * pow(abs(dot(rdir, light_dir)), 1.5);
        float lathe = sin(r * 160.0) * 0.06;
        vec3 brass_rim = mix(vec3(0.46, 0.33, 0.14), accent * 1.18, aniso_h) + lathe;

        // 4-spoke engraved brass finial notches around the outer collar (r = 0.345..0.405)
        float cross_fin = min(abs(wp.x), abs(wp.y));
        float fin_m = (1.0 - smoothstep(0.008, 0.016, cross_fin)) * smoothstep(0.335, 0.365, r);

        // Matte-obsidian lacquered center disc (r < 0.358)
        vec3 obs_core = vec3(0.072, 0.064, 0.068);
        float core_spec = pow(max(dot(normalize(wp * 2.0 + vec2(0.0001, 0.0001)), light_dir), 0.0), 12.0);
        obs_core += vec3(0.16, 0.13, 0.09) * core_spec * 0.30;
        // Fine inner gold hairline
        float hair = cover(abs(r - 0.342) - 0.0045);
        obs_core = mix(obs_core, brass_rim, hair * 0.82);

        float bezel_m = smoothstep(0.356, 0.366, r);
        vec3 hub_col = mix(obs_core, brass_rim, max(bezel_m, fin_m * 0.85));
        // Subtle bevel lip shadow
        hub_col *= 0.86 + 0.14 * (1.0 - smoothstep(0.398, 0.414, r));

        lay(o, hub_col, hub_m);
    }

    if (desktop) {
        o.a = max(o.a, cover(r - r_hub_out) * open_a);
    }

    return o;
}
