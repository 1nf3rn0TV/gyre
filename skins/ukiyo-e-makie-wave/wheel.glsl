vec3 ground(vec2 p) {
    float r = length(p);
    vec3 buff = vec3(0.898, 0.847, 0.753);
    float baren_h = noise(vec2(p.x * 7.0, p.y * 46.0)) - 0.5;
    float fiber = noise(p * 34.0) - 0.5;
    float vig = smoothstep(0.35, 1.95, r);
    vec3 col = buff - vec3(0.055, 0.052, 0.048) * vig;
    col += vec3(0.022, 0.019, 0.014) * baren_h + vec3(0.012) * fiber;
    return clamp(col, 0.0, 1.0);
}

vec2 safe_norm2(vec2 v) {
    float lv = length(v);
    return (lv > 0.0001) ? (v / lv) : vec2(0.0, 1.0);
}

float seigaiha_pattern(vec2 q) {
    vec2 g = q * 9.5;
    float row = floor(g.y);
    g.x += mod(row, 2.0) * 0.5;
    vec2 f1 = fract(g) - vec2(0.5, 0.0);
    vec2 f2 = fract(g - vec2(0.5, 0.5)) - vec2(0.5, 0.0);
    float d1 = length(f1);
    float d2 = length(f2);
    float ring1 = smoothstep(0.35, 0.75, sin(d1 * 24.0)) * (1.0 - smoothstep(0.48, 0.55, d1));
    float ring2 = smoothstep(0.35, 0.75, sin(d2 * 24.0)) * (1.0 - smoothstep(0.48, 0.55, d2));
    return clamp(max(ring1, ring2), 0.0, 1.0);
}

float edo_cartouche(vec2 q) {
    vec2 d = abs(q) - vec2(0.022, 0.036);
    float box = length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0);
    float inner = length(max(abs(q) - vec2(0.015, 0.029), vec2(0.0))) + min(max(abs(q.x) - 0.015, abs(q.y) - 0.029), 0.0);
    float frame = max(box, -inner);
    float stroke_a = length(max(abs(q - vec2(0.0, 0.010)) - vec2(0.009, 0.003), vec2(0.0)));
    float stroke_b = length(max(abs(q - vec2(0.0, -0.008)) - vec2(0.008, 0.003), vec2(0.0)));
    float stroke_v = length(max(abs(q) - vec2(0.003, 0.020), vec2(0.0)));
    float ink = min(frame, min(stroke_v, min(stroke_a, stroke_b)));
    return 1.0 - smoothstep(0.0, 0.004, ink);
}

float makie_sparkle(vec2 q, float t, float amt) {
    if (amt <= 0.001) {
        return 0.0;
    }
    vec2 g1 = floor(q * 38.0);
    vec2 f1 = fract(q * 38.0) - 0.5;
    float h1 = hash(g1 + vec2(1.7, 9.2));
    float h2 = hash(g1 + vec2(5.3, 3.8));
    vec2 c1 = (vec2(h1, h2) - 0.5) * 0.62;
    float d1 = length(f1 - c1);
    float grain1 = (1.0 - smoothstep(0.04, 0.14, d1)) * step(0.62 - amt * 0.14, h1);
    float glint1 = 0.65 + 0.35 * sin(t * 2.4 + h2 * TAU * 3.0);

    vec2 g2 = floor(q * 74.0 + vec2(4.1, 2.7));
    vec2 f2 = fract(q * 74.0 + vec2(4.1, 2.7)) - 0.5;
    float h3 = hash(g2 + vec2(8.1, 1.4));
    float d2 = length(f2);
    float grain2 = (1.0 - smoothstep(0.06, 0.18, d2)) * step(0.76 - amt * 0.10, h3);

    return clamp((grain1 * glint1 + grain2 * 0.65) * amt, 0.0, 1.0);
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

    float sc = max(0.16 + 0.84 * op, 0.01);
    vec2 ps = p / sc;
    float r = length(ps);

    Slice s = slice_at(p, (1.0 - open) * 0.38 + 0.48 * (length(p) - 0.7));
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);

    float t = time * speed;
    float hw = max(s.width * 0.5, 0.001);
    float u = clamp(s.angle / hw, -1.0, 1.0);
    float v = (u + 1.0) * 0.5;

    float swell = pow(max(v, 0.0001), 1.45) * pow(max(1.0 - v, 0.0001), 0.55) * 3.25;
    float claw_env = smoothstep(0.42, 0.68, v) * (1.0 - smoothstep(0.84, 0.99, v));
    float claws = (0.5 + 0.5 * sin(v * 34.0 + sin(t * 1.1 + s.id * 1.3) * 0.35)) * claw_env;
    float crest_bob = sin(t * 1.3 + s.id * 1.7 + v * 4.0) * 0.008 * swell;

    float r_wave = 0.905 + (0.165 + 0.055 * hp) * swell + crest_bob;
    if (foam_crest) {
        r_wave += 0.042 * claws;
    }

    float d_wave = r - r_wave;
    float fade_outer = 1.0 - smoothstep(1.24, 1.62, r_raw);

    vec2 m_dir = mouse_on > 0.5 ? safe_norm2(mouse) : vec2(-0.38, 0.75);
    vec3 light_dir = normalize(vec3(m_dir.x * 0.60, m_dir.y * 0.60, 0.78));

    vec4 o = vec4(0.0);

    float sh_d = d_wave + dot(safe_norm2(ps), vec2(0.024, -0.032)) * 0.55;
    float drop_sh = exp(-max(sh_d, 0.0) * 14.0) * (1.0 - smoothstep(0.0, 0.24, sh_d));
    drop_sh *= (desktop ? 0.44 : 0.32) * fade_outer * vis;
    lay(o, vec3(0.05, 0.06, 0.09), drop_sh);

    if (foam_crest) {
        float spray_ang_band = smoothstep(0.50, 0.74, v) * (1.0 - smoothstep(0.86, 0.99, v));
        float sp_r1 = r_wave + 0.058 + 0.012 * sin(t * 1.8 + s.id * 2.1);
        float sp_v1 = 0.74 + 0.04 * cos(t * 1.3 + s.id);
        vec2 dp1 = vec2((v - sp_v1) * max(s.width * r, 0.25), r - sp_r1);
        float d_sp1 = length(dp1) - (0.017 + 0.005 * hp);

        float sp_r2 = r_wave + 0.088 + 0.010 * cos(t * 1.5 + s.id * 3.2);
        float sp_v2 = 0.62 - 0.03 * sin(t * 1.2 + s.id);
        vec2 dp2 = vec2((v - sp_v2) * max(s.width * r, 0.25), r - sp_r2);
        float d_sp2 = length(dp2) - 0.012;

        float d_sp = min(d_sp1, d_sp2);
        float cov_sp = cover(d_sp * sc) * spray_ang_band * fade_outer * vis;
        if (cov_sp > 0.001) {
            float ink_sp = 1.0 - smoothstep(0.0, px * 2.2 + 0.005 * sumi_ink, abs(d_sp));
            vec3 sp_col = mix(vec3(0.95, 0.91, 0.83), vec3(0.96, 0.80, 0.38), h * 0.85);
            sp_col = mix(sp_col, vec3(0.07, 0.08, 0.11), ink_sp * 0.85);
            lay(o, sp_col, cov_sp * 0.96);
        }
    }

    float cov_wave = cover(d_wave * sc) * vis;
    if (cov_wave > 0.001) {
        float mokume = (noise(vec2(ps.x * 9.0, ps.y * 62.0)) - 0.5) * 0.09 * wood_grain;
        float pulp = (fbm(ps * 5.5) - 0.5) * 0.08 * wood_grain;

        float stria_phase = r * 44.0 - v * 9.5 + sin(v * 6.28318) * 0.65 - t * 0.35;
        float stria = smoothstep(0.32, 0.82, 0.5 + 0.5 * sin(stria_phase));
        float stria_fine = smoothstep(0.55, 0.92, 0.5 + 0.5 * sin(stria_phase * 2.0 + 1.1));

        float bokashi = smoothstep(0.42, 0.96, r);
        vec3 deep_indigo = wave_blue * 0.64;
        vec3 mid_prussian = wave_blue;
        vec3 light_aizuri = mix(wave_blue, vec3(0.34, 0.56, 0.72), 0.42);

        vec3 wave_col = mix(deep_indigo, mid_prussian, smoothstep(0.42, 0.68, r));
        wave_col = mix(wave_col, light_aizuri, smoothstep(0.78, 0.98, r) * 0.58);

        float label_calm = 1.0 - smoothstep(0.11, 0.21, abs(r - 0.72));
        float rib_strength = mix(0.28, 0.09, label_calm);
        wave_col = mix(wave_col, deep_indigo * 0.72, stria * rib_strength);
        wave_col = mix(wave_col, light_aizuri * 1.10, stria_fine * rib_strength * 0.55);

        float inner_seigaiha = seigaiha_pattern(ps) * smoothstep(0.43, 0.48, r) * (1.0 - smoothstep(0.56, 0.63, r));
        wave_col = mix(wave_col, light_aizuri * 1.05, inner_seigaiha * 0.22);

        float baren_band = smoothstep(0.58, 0.88, r) * (0.5 + 0.5 * sin(ps.y * 110.0 + ps.x * 14.0));
        wave_col += vec3(0.012, 0.016, 0.022) * baren_band * wood_grain;

        if (foam_crest) {
            float foam_depth = 0.085 + 0.045 * swell + 0.020 * sin(v * 28.0 + s.id * 2.0);
            float foam_edge = (r_wave - foam_depth) - r;
            float foam_mask = (1.0 - smoothstep(-0.008, 0.012, foam_edge)) * smoothstep(0.24, 0.44, v);
            float foam_outline = (1.0 - smoothstep(0.0, px * 2.0 + 0.005 * sumi_ink, abs(foam_edge))) * smoothstep(0.26, 0.42, v);
            vec3 foam_white = vec3(0.95, 0.91, 0.83) + vec3(mokume * 0.5);
            wave_col = mix(wave_col, foam_white, foam_mask * (1.0 - h * 0.78));
            wave_col = mix(wave_col, vec3(0.06, 0.07, 0.10), foam_outline * 0.82 * (1.0 - h * 0.55));
        }

        vec3 n_lacq = normalize(vec3(ps.x * 0.32, ps.y * 0.32, 0.92));
        vec3 view_dir = vec3(0.0, 0.0, 1.0);
        vec3 half_vec = normalize(light_dir + view_dir);
        float spec = pow(max(dot(n_lacq, half_vec), 0.0001), 22.0);
        float ndl = clamp(dot(n_lacq, light_dir), 0.0, 1.0);

        vec3 urushi_deep = accent * 0.72;
        vec3 urushi_mid = accent * (0.96 + 0.14 * ndl);
        vec3 lacquer_col = mix(urushi_deep, urushi_mid, 1.0 - bokashi * 0.35);
        lacquer_col += vec3(0.95, 0.72, 0.55) * spec * 0.24 * (1.0 - label_calm * 0.55);

        float cloud_mist = smoothstep(0.32, 0.78, fbm(ps * 4.2 + vec2(s.id * 1.9, t * 0.08)));
        float edge_mist = max(1.0 - smoothstep(0.42, 0.60, r), smoothstep(0.80, 0.98, r));
        float gold_sp = makie_sparkle(ps, t, gold_dust);
        vec3 gold_col = vec3(0.95, 0.78, 0.34);

        float mist_unpicked = cloud_mist * smoothstep(0.82, 0.96, r) * 0.24 * gold_dust;
        wave_col = mix(wave_col, gold_col, clamp(mist_unpicked * gold_sp, 0.0, 0.65));

        float mist_picked = (0.30 + 0.70 * edge_mist) * (0.45 + 0.55 * cloud_mist);
        lacquer_col = mix(lacquer_col, gold_col, clamp(gold_sp * mist_picked * 0.78, 0.0, 0.72));
        lacquer_col += vec3(0.18, 0.13, 0.04) * edge_mist * cloud_mist * gold_dust * 0.35;

        vec3 col = mix(wave_col, lacquer_col, h);
        col += vec3(mokume + pulp) * mix(1.0, 0.25, h);

        float seam_ang = max(hw - abs(s.angle), 0.0);
        float seam_dist = seam_ang * r;
        float ink_w = (0.0085 + 0.004 * sin(r * 19.0 + s.id)) * sumi_ink + px * 1.8;
        float seam_ink = 1.0 - smoothstep(0.0, ink_w, seam_dist);
        vec3 seam_col = mix(vec3(0.06, 0.07, 0.10), vec3(0.94, 0.76, 0.34), h * 0.85);
        col = mix(col, seam_col, seam_ink * 0.90);

        float outer_ink_w = (0.013 + 0.004 * sin(v * 14.0)) * sumi_ink + px * 2.2;
        float outer_ink = 1.0 - smoothstep(0.0, outer_ink_w, abs(d_wave));
        vec3 rim_col = mix(vec3(0.06, 0.07, 0.10), vec3(0.95, 0.78, 0.36), h * 0.72);
        col = mix(col, rim_col, outer_ink * 0.92);

        lay(o, clamp(col, 0.0, 1.0), cov_wave * 0.99);
    }

    float d_hub = r - 0.408;
    float hub_sh = exp(-max(d_hub, 0.0) * 34.0) * (1.0 - smoothstep(0.0, 0.09, d_hub)) * 0.42 * vis;
    lay(o, vec3(0.03, 0.02, 0.02), hub_sh);

    float cov_hub = cover(d_hub * sc) * vis;
    if (cov_hub > 0.001) {
        vec3 n_hub = normalize(vec3(ps.x * 0.65, ps.y * 0.65, 0.90));
        float hub_spec = pow(max(dot(n_hub, normalize(light_dir + vec3(0.0, 0.0, 1.0))), 0.0001), 28.0);
        vec3 kuro = vec3(0.075, 0.068, 0.078) + vec3(0.18, 0.15, 0.12) * hub_spec * (0.45 + 0.55 * smoothstep(0.22, 0.39, r));

        float hub_sp = makie_sparkle(ps * 1.1 + vec2(2.3, -1.7), t, gold_dust);
        float collar_band = smoothstep(0.28, 0.37, r) * (1.0 - smoothstep(0.38, 0.405, r));
        kuro = mix(kuro, vec3(0.92, 0.75, 0.33), clamp(hub_sp * collar_band * 0.72, 0.0, 0.68));

        float inner_gold = 1.0 - smoothstep(0.0, px * 1.8 + 0.004, abs(r - 0.382));
        float outer_gold = 1.0 - smoothstep(0.0, px * 2.4 + 0.006, abs(r - 0.404));
        kuro = mix(kuro, vec3(0.90, 0.73, 0.33), max(inner_gold * 0.65, outer_gold * 0.92));

        float cart = edo_cartouche(ps - vec2(0.245, -0.205));
        kuro = mix(kuro, accent * 1.18, cart * 0.88);

        lay(o, clamp(kuro, 0.0, 1.0), cov_hub * 0.995);
    }

    float parc = progress_arc(p, 0.435, 0.021) * vis;
    if (parc > 0.001) {
        float arc_shimmer = 0.88 + 0.12 * sin(t * 2.5 + p.x * 14.0 - p.y * 14.0);
        vec3 arc_gold = vec3(0.96, 0.79, 0.36) * arc_shimmer;
        lay(o, clamp(arc_gold, 0.0, 1.0), parc * 0.98);
    }

    float rim_glow = hp * exp(-max(d_wave, 0.0) * 16.0) * (1.0 - smoothstep(1.16, 1.56, r_raw)) * vis;
    o.rgb += mix(accent, vec3(0.96, 0.78, 0.34), 0.45) * rim_glow * 0.24 * (1.0 - cov_wave * 0.6);

    return o;
}
