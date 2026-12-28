float sq(float x) {
    return x * x;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 dusk_top = vec3(0.044, 0.075, 0.145);
    vec3 engawa = vec3(0.072, 0.105, 0.168);
    vec3 col = mix(engawa, dusk_top, clamp(p.y * 0.5 + 0.5, 0.0, 1.0));
    float lantern = 1.0 - smoothstep(0.25, 1.85, r);
    col += vec3(0.045, 0.052, 0.088) * lantern;
    float mist = (noise(p * 4.5 + vec2(time * 0.08, 0.0)) - 0.5) * 0.025;
    col += vec3(mist * 0.6, mist * 0.8, mist);
    return clamp(col, 0.0, 1.0);
}

float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) + abs(y) < 0.00001 ? 0.00001 : 0.0));
}

vec2 safe_norm(vec2 v) {
    float l = length(v);
    return l > 0.0001 ? v / l : vec2(0.0, 1.0);
}

float sd_segment(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.00001), 0.0, 1.0);
    return length(pa - ba * h);
}

vec4 paint_goldfish(vec2 q, vec2 pos, float heading, float scale, float swim_phase, float px) {
    vec2 rel = (q - pos) / max(scale, 0.001);
    float c = cos(heading);
    float s = sin(heading);
    vec2 g = vec2(c * rel.x + s * rel.y, -s * rel.x + c * rel.y);
    if (abs(g.x) > 1.8 || abs(g.y) > 1.4) {
        return vec4(0.0);
    }

    // Sinuous fish spine sway along body x (head at +0.65, tail at -1.15)
    float tail_flex = 1.0 - smoothstep(-1.1, 0.2, g.x);
    float gy = g.y - sin(swim_phase - g.x * 3.2) * 0.24 * tail_flex;

    // Plump Edo ryukin goldfish body
    float d_body = length(vec2((g.x - 0.18) * 1.12, gy * 1.95)) - 0.52;
    float cov_body = 1.0 - smoothstep(-px * 6.0, px * 6.0, d_body);

    // Flowing twin fan tail fins
    float tx = -(g.x + 0.24);
    float fan_env = smoothstep(0.0, 0.25, tx) * (1.0 - smoothstep(0.62, 1.08, tx));
    float upper_tail = abs(gy - (0.06 + tx * 0.56)) - (0.14 + tx * 0.18) * fan_env;
    float lower_tail = abs(gy + (0.06 + tx * 0.52)) - (0.13 + tx * 0.17) * fan_env;
    float d_tail = min(upper_tail, lower_tail);
    float cov_tail = (1.0 - smoothstep(-px * 5.0, px * 6.0, d_tail)) * smoothstep(-0.04, 0.06, tx) * (1.0 - smoothstep(0.95, 1.12, tx));

    // Pectoral side fins
    float d_fin_a = length(vec2((g.x - 0.14) * 2.2, (gy - 0.34) * 1.6)) - 0.26;
    float d_fin_b = length(vec2((g.x - 0.14) * 2.2, (gy + 0.34) * 1.6)) - 0.26;
    float cov_fins = 1.0 - smoothstep(-px * 5.0, px * 6.0, min(d_fin_a, d_fin_b));

    float cov_all = max(cov_body, max(cov_tail * 0.78, cov_fins * 0.65));
    if (cov_all <= 0.001) {
        return vec4(0.0);
    }

    // Calico vermilion-and-ivory lacquer markings
    float patch_w = smoothstep(-0.08, 0.16, sin(g.x * 4.5 + 0.7) * cos(gy * 3.8));
    vec3 fcol = mix(accent, vec3(0.99, 0.94, 0.86), patch_w * 0.62);
    fcol = mix(fcol, vec3(1.0, 0.78, 0.45), smoothstep(0.1, 0.85, tx) * 0.45);
    float tail_ribs = 0.86 + 0.14 * sin(gy * 26.0 + tx * 8.0);
    fcol *= mix(1.0, tail_ribs, cov_tail);

    // Ink eye dots
    float eye = 1.0 - smoothstep(0.05, 0.09, length(vec2(g.x - 0.48, abs(gy) - 0.13)));
    fcol = mix(fcol, vec3(0.06, 0.05, 0.08), eye * cov_body);

    return vec4(clamp(fcol, 0.0, 1.0), cov_all);
}

vec4 wheel(vec2 p) {
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float op = clamp(open, 0.0, 1.35);
    float op01 = clamp(open, 0.0, 1.0);
    float vis = smoothstep(0.0, 0.22, op01);
    if (vis <= 0.001) {
        return vec4(0.0);
    }

    float sc = max(0.22 + 0.78 * op, 0.01);
    vec2 q = p / sc;
    float r = length(q);
    float ang = safe_atan(q.x, q.y);
    vec2 rdir = safe_norm(q);

    Slice s = slice_at(p, (1.0 - open) * 0.28);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float taper = 1.0 - sq(u);

    float t = time * speed;
    float fade_outer = 1.0 - smoothstep(1.40, 1.65, r_raw);
    float fade_solid = 1.0 - smoothstep(1.56, 1.65, r_raw);

    vec2 m_dir = mouse_on > 0.5 ? safe_norm(mouse) : vec2(-0.50, 0.80);
    vec3 ldir = normalize(vec3(m_dir.x * 0.58, m_dir.y * 0.58, 0.80));
    float m_wind = mouse_on > 0.5 ? clamp(mouse.x * 0.18, -0.25, 0.25) : 0.0;

    // Hand-blown Edo furin glass bell silhouette (subtle organic glass flare at mouth lip)
    float mouth_flare = 0.036 * exp(-sq((q.y + 0.94) / 0.18)) * smoothstep(0.05, 0.45, abs(q.x));
    float blown_wave = 0.006 * sin(ang * 3.0 + 0.5) + 0.004 * cos(ang * 2.0 - 0.8);
    float bell_r = 1.015 + mouth_flare + blown_wave + 0.012 * hp * taper;
    float d_bell = r - bell_r;

    // Top braided red silk hanging cord loop (y = 1.00..1.19)
    float d_cord_loop = max(abs(length((q - vec2(0.0, 1.115)) * vec2(1.45, 1.0)) - 0.068) - 0.013, 1.00 - q.y);

    // Curved glass dome refraction (2 backdrop calls total)
    float u_r = min(r / 1.03, 0.999);
    float dome_z = sqrt(max(1.0 - sq(u_r), 0.0));
    vec3 n_glass = normalize(vec3(q.x / 1.03, q.y / 1.03, max(dome_z, 0.08)));
    float fresnel = pow(max(1.0 - dome_z, 0.0), 2.3);
    float ripple_g = sin(q.x * 9.0 + q.y * 7.0) * 0.008;

    vec2 bend_in = -rdir * (0.055 + 0.055 * sq(u_r) + ripple_g) * glass_bend;
    vec2 bend_lip = -rdir * (0.145 * sq(u_r)) * glass_bend;
    vec3 bg_in = backdrop(p + bend_in, 0.20);
    vec3 bg_lip = backdrop(p + bend_lip, 0.06);

    vec4 o = vec4(0.0);

    // Soft glass shadow halo (keeps blown glass legible over pure white desktops)
    float d_sh_bell = length(q - vec2(0.024, -0.030)) - 1.028;
    float bell_sh = exp(-max(d_sh_bell, 0.0) * 14.0) * (1.0 - smoothstep(0.0, 0.22, d_sh_bell));
    bell_sh *= (desktop ? 0.54 : 0.38) * fade_outer * vis;
    lay(o, vec3(0.025, 0.04, 0.075), bell_sh);

    // Breeze-swaying paper Tanzaku poetry strip + silk cord + glass clapper bead below
    if (tanzaku_on) {
        float y_top = -1.03;
        float y_bot = -1.48;
        float depth_t = clamp((y_top - q.y) / (y_top - y_bot), 0.0, 1.0);
        float sway_wave = (sin(t * 2.05 - depth_t * 2.5) * 0.095 + sin(t * 3.4 - depth_t * 4.0) * 0.022) * wind_sway;
        float strip_cx = (sway_wave + m_wind * 0.55) * pow(max(depth_t, 0.0), 1.25);

        // Red silk string connecting bell mouth to glass clapper and paper strip
        vec2 clapper_pos = vec2(strip_cx * 0.25, -1.045);
        float d_str = sd_segment(q, vec2(0.0, -0.96), vec2(strip_cx * 0.35, -1.075)) - 0.0075;
        float cov_str = cover(d_str * sc) * fade_solid * vis;
        if (cov_str > 0.001) {
            lay(o, mix(accent, vec3(0.75, 0.16, 0.14), 0.45), cov_str * 0.98);
        }

        // Paper strip SDF & cast shadow
        float strip_hw = 0.098;
        float d_strip = max(abs(q.x - strip_cx) - strip_hw, max(q.y - (y_top - 0.02), y_bot - q.y));
        float d_strip_sh = max(abs((q.x - 0.018) - strip_cx) - strip_hw, max((q.y + 0.020) - (y_top - 0.02), y_bot - (q.y + 0.020)));
        float strip_sh = (1.0 - smoothstep(0.0, 0.042, d_strip_sh)) * (desktop ? 0.45 : 0.32) * fade_outer * vis;
        lay(o, vec3(0.03, 0.04, 0.06), strip_sh);

        float cov_strip = cover(d_strip * sc) * fade_solid * vis;
        if (cov_strip > 0.001) {
            float sx = (q.x - strip_cx) / strip_hw;
            float washi_fib = (noise(vec2(q.x * 55.0, q.y * 55.0)) - 0.5) * 0.045;
            float gold_fleck = step(0.92, hash(floor(vec2(sx * 9.0, depth_t * 24.0))));
            float wave_slope = cos(t * 2.05 - depth_t * 2.5) * 0.35 * wind_sway;
            float paper_lit = 0.88 + 0.14 * clamp(wave_slope * ldir.x + 0.5, 0.0, 1.0);

            vec3 pcol = washi_col * paper_lit + vec3(washi_fib);
            // Soft summer-sky indigo watercolor wash along top & bottom edges of tanzaku
            float wash = smoothstep(0.68, 1.0, depth_t) + (1.0 - smoothstep(0.0, 0.22, depth_t));
            pcol = mix(pcol, mix(blossom_col, washi_col, 0.58), clamp(wash, 0.0, 1.0) * 0.55);
            pcol = mix(pcol, vec3(0.96, 0.84, 0.46), gold_fleck * 0.65);

            // Delicate vertical sumi brush poetry strokes along center of tanzaku
            float stroke_x = abs(sx + 0.05 * sin(depth_t * 24.0));
            float stroke_seg = smoothstep(0.18, 0.24, depth_t) * (1.0 - smoothstep(0.76, 0.82, depth_t));
            float glyph_mod = 0.5 + 0.5 * sin(depth_t * 36.0 + sin(depth_t * 14.0) * 1.8);
            float glyph_w = 0.14 + 0.14 * glyph_mod;
            float brush_ink = (1.0 - smoothstep(glyph_w * 0.45, glyph_w, stroke_x)) * smoothstep(0.28, 0.52, glyph_mod) * stroke_seg;
            pcol = mix(pcol, vec3(0.11, 0.13, 0.20), brush_ink * 0.78);

            // Tiny vermilion hanko artist stamp near bottom-left corner
            float d_hanko = max(abs(sx + 0.48) - 0.18, abs(depth_t - 0.84) - 0.055);
            float cov_hanko = 1.0 - smoothstep(-0.02, 0.02, d_hanko);
            pcol = mix(pcol, accent * 0.92, cov_hanko * 0.88);

            // Crisp warm border rule so paper strip stays sharp on pure white desktops
            float p_border = 1.0 - smoothstep(0.0, 0.0055 + px * 1.5, abs(d_strip));
            pcol = mix(pcol, vec3(0.26, 0.28, 0.38), p_border * 0.68);

            lay(o, clamp(pcol, 0.0, 1.0), cov_strip * 0.99);
        }

        // Translucent blown-glass clapper bead right at mouth opening
        vec2 cl_rel = q - clapper_pos;
        float d_clap = length(cl_rel) - 0.032;
        float cov_clap = cover(d_clap * sc) * fade_outer * vis;
        if (cov_clap > 0.001) {
            float cz = sqrt(max(1.0 - dot(cl_rel / 0.033, cl_rel / 0.033), 0.0));
            vec3 cl_col = mix(glass_col * 1.4, vec3(0.90, 0.97, 1.0), pow(max(cz, 0.0), 3.0) * 0.65);
            cl_col = mix(cl_col, accent, (1.0 - cz) * 0.35);
            lay(o, clamp(cl_col, 0.0, 1.0), cov_clap * 0.96);
        }
    }

    // Top braided red silk cord loop
    float cov_cloop = cover(d_cord_loop * sc) * fade_outer * vis;
    if (cov_cloop > 0.001) {
        float braid = 0.82 + 0.18 * sin(q.x * 115.0 + q.y * 90.0);
        vec3 cloop_col = mix(accent, vec3(0.76, 0.16, 0.16), 0.40) * braid;
        lay(o, clamp(cloop_col, 0.0, 1.0), cov_cloop * 0.99);
    }

    // Hand-blown Edo Glass Furin Dome
    float cov_bell = cover(d_bell * sc) * vis;
    if (cov_bell > 0.001) {
        float label_calm = exp(-sq((r - 0.69) / 0.125));
        float pond_rip = sin(r * 28.0 - t * 1.3 + sin(ang * 4.0) * 0.8) * 0.5 + 0.5;
        vec3 base_glass = mix(glass_col * 0.62, glass_col * 0.95, 0.35 + 0.40 * smoothstep(-0.75, 0.85, q.y));
        base_glass += vec3(0.02, 0.06, 0.11) * pond_rip * (1.0 - 0.55 * label_calm);

        // Refracted backdrop tinted cleanly through Edo cobalt glass (>9:1 contrast for text on white)
        float refr_w = mix(0.22, 0.10, label_calm) * clamp(glass_bend, 0.0, 1.0);
        vec3 unpicked = mix(base_glass, bg_in * vec3(0.28, 0.44, 0.68) + base_glass * 0.45, refr_w);

        // Picked slice: warm summer-festival washi lantern illumination (>11:1 with text_picked)
        vec3 picked = mix(washi_col, vec3(0.99, 0.95, 0.86), 0.38);
        picked = mix(picked, mix(accent, vec3(1.0, 0.94, 0.82), 0.72), 0.25 + 0.15 * pond_rip);

        float rim_h = mix(h, h * taper, smoothstep(0.93, 0.97, r));
        vec3 col = mix(unpicked, picked, rim_h);

        // Hand-painted Morning-Glory (Asagao) blossoms & summer vine along each slice outer rim (adapts to count 2..12)
        float flower_r = 0.885;
        float fl_x = s.angle * flower_r;
        float fl_y = r - flower_r;
        float fl_d = length(vec2(fl_x, fl_y));
        float fl_a = safe_atan(fl_x, fl_y);
        float petal_wave = 0.056 + 0.012 * cos(fl_a * 5.0);
        float fl_ok = smoothstep(0.08, 0.18, s.width * flower_r);
        float cov_fl = (1.0 - smoothstep(petal_wave - 0.008, petal_wave + 0.006, fl_d)) * fl_ok;
        if (cov_fl > 0.001) {
            float star_throat = pow(max(0.5 + 0.5 * cos(fl_a * 5.0), 0.0), 3.0) * (1.0 - smoothstep(0.012, 0.054, fl_d));
            float center_eye = 1.0 - smoothstep(0.008, 0.022, fl_d);
            vec3 petal_c = mix(blossom_col * 0.82, mix(blossom_col, vec3(0.95, 0.93, 1.0), 0.72), max(star_throat * 0.85, center_eye));
            petal_c = mix(petal_c, vec3(0.98, 0.88, 0.52), 1.0 - smoothstep(0.004, 0.011, fl_d));
            col = mix(col, petal_c, cov_fl * 0.90);
        }

        // Delicate painted vine curl flanking each morning-glory along the outer rim
        float vine_d = abs(r - (0.892 + 0.022 * sin(s.angle * 9.424778 / max(half_w, 0.15))));
        float vine_m = (1.0 - smoothstep(0.003, 0.009, vine_d)) * smoothstep(0.06, 0.12, fl_d) * smoothstep(0.84, 0.94, r);
        col = mix(col, vec3(0.24, 0.56, 0.36), vine_m * 0.65);

        // Two hand-painted Edo Goldfish gliding smoothly along orbital water currents (outside center medallion)
        float gf1_ang = t * 0.34 + 0.5;
        vec2 gf1_pos = vec2(sin(gf1_ang), cos(gf1_ang)) * 0.54;
        vec4 gf1 = paint_goldfish(q, gf1_pos, -gf1_ang, 0.115, t * 4.4, px);
        col = mix(col, gf1.rgb, gf1.a * (0.86 - 0.32 * label_calm));

        float gf2_ang = t * 0.28 + 3.64;
        vec2 gf2_pos = vec2(sin(gf2_ang), cos(gf2_ang)) * 0.815;
        vec4 gf2 = paint_goldfish(q, gf2_pos, -gf2_ang, 0.105, t * 4.8 + 1.9, px);
        col = mix(col, gf2.rgb, gf2.a * (0.88 - 0.25 * label_calm));

        // Gilded summer water-wave dividers adapting cleanly to count 2..12
        float div_d = max(half_w - abs(s.angle), 0.0) * max(r, 0.35);
        float in_slices = smoothstep(0.405, 0.422, r) * (1.0 - smoothstep(0.94, 0.965, r));
        float div_gold = (1.0 - smoothstep(0.001, 0.0075 + px * 1.4, div_d)) * in_slices;
        vec3 kinpaku = mix(vec3(0.88, 0.75, 0.42), accent, h * 0.55);
        col = mix(col, kinpaku, div_gold * 0.82);

        // Thick hand-blown glass rim wall refracting backdrop() vividly
        float rim_band = smoothstep(0.91, 0.975, r);
        vec3 lip_glass = mix(bg_lip * 0.60 + vec3(0.58, 0.80, 0.98) * 0.40, glass_col * 0.95, 0.36);
        col = mix(col, lip_glass, rim_band * (0.58 + 0.28 * fresnel));

        // Blown-glass curved reflections + mouse highlight
        float arch_hi = exp(-sq((r - 0.77) / 0.085)) * smoothstep(0.32, 0.78, dot(rdir, normalize(vec2(-0.68, 0.73))));
        float arch_lo = exp(-sq((r - 0.86) / 0.050)) * smoothstep(0.42, 0.86, dot(rdir, normalize(vec2(0.70, -0.71))));
        vec3 hvec = normalize(ldir + vec3(0.0, 0.0, 1.0));
        float spec = pow(max(dot(n_glass, hvec), 0.0), 32.0);
        col += vec3(0.76, 0.91, 1.0) * (arch_hi * 0.28 + arch_lo * 0.22 + fresnel * 0.34) * (1.0 - 0.62 * label_calm);
        col += vec3(0.98, 0.99, 1.0) * spec * 0.45 * (1.0 - 0.55 * label_calm);

        // Crisp Edo cobalt rim outline so blown glass stays razor-clear on pure white desktops
        float rim_line = 1.0 - smoothstep(0.0, 0.008 + px * 1.7, abs(d_bell));
        col = mix(col, mix(glass_col * 0.45, vec3(0.84, 0.94, 1.0), 0.32), rim_line * 0.84);

        lay(o, clamp(col, 0.0, 1.0), cov_bell * 0.98);
    }

    // Center Medallion (0.0..0.405) - spotless deep Edo-indigo lacquer for text_center (zero s.id)
    float d_hub = r - 0.405;
    float cov_hub = cover(d_hub * sc) * vis;
    if (cov_hub > 0.001) {
        float rim_glow = exp(-sq((r - 0.372) / 0.044));
        vec3 hub_col = mix(glass_col * 0.48, vec3(0.045, 0.092, 0.175), 0.52);
        hub_col += mix(blossom_col, vec3(0.92, 0.82, 0.52), 0.45) * rim_glow * 0.15;

        float gold_ring = 1.0 - smoothstep(0.0, 0.0085 + px * 1.6, abs(r - 0.395));
        hub_col = mix(hub_col, vec3(0.92, 0.78, 0.44), gold_ring * 0.90);

        lay(o, clamp(hub_col, 0.0, 1.0), cov_hub * 0.985);
    }

    // Progress arc drawn as glowing goldfish-vermilion festival silk ring
    float prog = progress_arc(q, 0.417, 0.015) * vis;
    if (prog > 0.001) {
        lay(o, mix(accent, vec3(1.0, 0.88, 0.62), 0.28), prog * 0.98);
        o.rgb += accent * prog * 0.42 * op01 * fade_outer;
    }

    // Delicate twilight lantern glow off rim on hover
    float rim_aura = exp(-max(d_bell, 0.0) * 16.0) * (1.0 - smoothstep(0.0, 0.24, d_bell));
    o.rgb += mix(blossom_col, accent, 0.55 * h * taper) * rim_aura * (0.10 + 0.32 * hp * taper) * op01 * fade_outer * (1.0 - cov_bell);

    return o;
}
