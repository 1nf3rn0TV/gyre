const float OPEN_TURN = 0.3491;

float sq(float x) {
    return x * x;
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 room = vec3(0.098, 0.078, 0.062);
    float warm_pool = (1.0 - smoothstep(0.0, 1.9, r)) * 0.065;
    float tatami = (noise(vec2(p.x * 4.0, p.y * 28.0)) - 0.5) * 0.012;
    vec3 col = room + vec3(0.095, 0.062, 0.030) * warm_pool + vec3(tatami);
    return clamp(col, 0.0, 1.0);
}

// Tapered silhouette of a single softly diffused bamboo leaf on the outer garden side
float bamboo_leaf(vec2 p, vec2 origin, float ang, float len, float wid) {
    vec2 q = rot2(p - origin, -ang);
    float t = clamp(q.x / max(len, 0.001), 0.0, 1.0);
    // Gentle arch along the leaf spine
    float arch = sin(t * 3.14159) * len * 0.09;
    float half_w = wid * sin(pow(t, 0.72) * 3.14159);
    float dy = abs(q.y - arch) - half_w;
    float dx = max(-q.x, q.x - len);
    float d = max(dy, dx);
    // Softly blurred as light scatters through handmade washi paper
    return 1.0 - smoothstep(-0.008, 0.042, d);
}

// Clean poetic bamboo culm and leaves drifting slowly across the upper-right pane
float eval_bamboo_shadow(vec2 p, float t) {
    float sway = sin(t * 0.52) * 0.028 + sin(t * 0.27 + 1.3) * 0.014;
    vec2 q = p;
    q.x -= sway * smoothstep(-0.4, 0.9, p.y);

    // Slender primary bamboo stalk rising gently from lower-right to upper-right
    float stalk_x = 0.52 - 0.14 * q.y + 0.025 * sin(q.y * 2.2);
    float d_stalk = abs(q.x - stalk_x) - 0.012;
    float stalk = (1.0 - smoothstep(0.0, 0.042, d_stalk)) * smoothstep(-0.75, -0.30, q.y);

    // Delicate secondary twig branching left-upward
    vec2 twig_o = vec2(0.47, 0.22);
    vec2 tw = rot2(q - twig_o, -2.52 - sway * 1.4);
    float d_twig = max(abs(tw.y) - 0.005, max(-tw.x, tw.x - 0.42));
    float twig = 1.0 - smoothstep(0.0, 0.032, d_twig);

    // Four clean, gracefully spaced bamboo leaves
    float l1 = bamboo_leaf(q, vec2(0.46, 0.28), 2.55 + sway * 1.8, 0.34, 0.036);
    float l2 = bamboo_leaf(q, vec2(0.42, 0.40), 2.18 + sway * 2.1, 0.29, 0.032);
    float l3 = bamboo_leaf(q, vec2(0.24, 0.48), 2.86 + sway * 2.4, 0.28, 0.030);
    float l4 = bamboo_leaf(q, vec2(0.50, -0.02), 2.72 + sway * 1.5, 0.30, 0.032);

    float raw_sh = max(max(stalk * 0.72, twig * 0.58), max(max(l1, l2), max(l3, l4)));
    return clamp(raw_sh, 0.0, 1.0);
}

// Fine straight-grained Japanese hinoki cedar wood shading
vec3 hinoki_shade(vec2 p, vec2 grain_uv, float lit, vec3 base_wood) {
    float g1 = sin(grain_uv.y * 58.0 + noise(grain_uv * 6.0) * 3.8) * 0.5 + 0.5;
    float g2 = noise(vec2(grain_uv.x * 16.0, grain_uv.y * 42.0));
    float grain = (g1 * 0.55 + g2 * 0.45 - 0.5) * 0.14;
    vec3 col = base_wood * (0.86 + 0.28 * lit + grain);
    col += vec3(0.11, 0.078, 0.042) * max(lit, 0.0) * 0.42;
    return clamp(col, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return vec4(0.0);
    }

    float appear = smoothstep(0.0, 0.14, open);
    if (appear <= 0.0001) {
        return vec4(0.0);
    }

    float aa = max(1.25 / max(radius, 1.0), 0.0022);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r_raw);
    float sc = mix(0.88, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.14;
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u_slice = abs(s.angle) / half_w;
    float edge_taper = smoothstep(0.0, 0.11, 1.0 - u_slice);
    float div_arc = abs(half_w - abs(s.angle)) * rq;

    vec2 light_dir = normalize(vec2(-0.66, 0.75));
    vec4 o = vec4(0.0);

    // 1. Soft shoji architectural drop shadow
    float d_sh = length(q - vec2(0.018, -0.028)) - 1.028;
    float sh_a = (1.0 - smoothstep(-0.02, 0.24, d_sh)) * 0.42 * appear * fade_out;
    lay(o, vec3(0.04, 0.028, 0.018), sh_a);

    // 2. Softly luminous frosted kozo washi paper panes (0.405..0.960)
    // Guaranteed >9:1 text legibility over both #000000 and #ffffff desktops
    float d_paper = rq - 0.962;
    float a_paper = cover(d_paper) * appear;
    if (a_paper > 0.0001 && rq > 0.388) {
        vec3 bg_soft = clamp(backdrop(p, 0.14), 0.0, 1.0);

        // Restrained handmade mulberry kozo fiber tooth (calm, never muddy)
        float fiber_a = noise(rot2(q, 0.42) * vec2(18.0, 62.0));
        float fiber_b = noise(rot2(q, -0.88) * vec2(52.0, 16.0));
        float kozo = ((fiber_a + fiber_b) * 0.5 - 0.5) * 0.042;
        float fine_tooth = (noise(q * 95.0) - 0.5) * 0.016;

        // Diffuse desktop subtly through luminous warm mulberry paper (max ~17% bleed)
        float bleed = clamp(0.115 * translucency, 0.0, 0.175);
        vec3 paper = mix(washi_col, mix(washi_col, bg_soft, 0.85), bleed);
        paper += vec3(kozo + fine_tooth);

        // Subtle warm paper luminance gradient (gentle dusk courtyard ambiance)
        float radial_warm = 1.0 - smoothstep(0.42, 0.95, rq) * 0.06;
        paper *= radial_warm;

        // Clean drifting bamboo shadow silhouette on the outer washi paper
        if (bamboo_shadow) {
            float b_sh = eval_bamboo_shadow(q, time * speed);
            vec3 shadow_tint = vec3(0.46, 0.44, 0.42);
            // Slightly softened where lantern light warms the picked pane
            float sh_strength = 0.125 * (1.0 - 0.35 * s.heat * edge_taper);
            paper = mix(paper, paper * shadow_tint, b_sh * sh_strength);
        }

        // Warm Japanese andon paper-lantern glow blooming cleanly inside the picked pane
        float pane_rad = 1.0 - smoothstep(0.0, 0.34, abs(rq - 0.685));
        float lantern = s.heat * edge_taper * clamp(lantern_glow, 0.0, 1.6);
        vec3 warm_lantern = mix(washi_col * vec3(1.04, 0.93, 0.72), accent * 1.16, 0.44);
        paper = mix(paper, warm_lantern, clamp(lantern * (0.62 + 0.28 * pane_rad), 0.0, 0.92));

        // Subtle fibrous backlight lift along the picked pane center
        paper += accent * (0.045 + 0.035 * max(fiber_a - 0.45, 0.0)) * lantern * pane_rad;

        // Soft cast shadow from cedar mullions onto the translucent paper
        float rim_sh = smoothstep(0.915, 0.960, rq) * 0.11;
        float core_sh = (1.0 - smoothstep(0.408, 0.448, rq)) * 0.11;
        float div_sh = (1.0 - smoothstep(0.008, 0.028, div_arc)) * 0.085;
        float hoop_sh = (1.0 - smoothstep(0.005, 0.020, abs(rq - 0.858))) * 0.075;
        paper *= (1.0 - rim_sh - core_sh - div_sh - hoop_sh);

        lay(o, clamp(paper, 0.0, 1.0), a_paper);
    }

    // 3. Architectural hinoki-cedar kumiko lattice mullions (outer hoop + radial bars)
    float in_lattice_r = smoothstep(0.400, 0.412, rq) * (1.0 - smoothstep(0.955, 0.968, rq));

    // Subtle concentric kumiko cross-rail at r = 0.858 (cleanly outside label_radius = 0.685)
    float d_hoop = abs(rq - 0.858) - 0.0085;
    float a_hoop = cover(d_hoop) * appear;
    if (a_hoop > 0.0001) {
        vec2 n_r = q / max(rq, 0.0001);
        float hoop_lit = dot(n_r, light_dir) * 0.6 + 0.35 * (1.0 - abs(rq - 0.858) / 0.009);
        vec3 h_col = hinoki_shade(q, vec2(rq * 4.0, (rq - 0.858) * 18.0), hoop_lit, cedar_col * 1.06);
        lay(o, h_col, a_hoop);
    }

    // Radial kumiko mullions cleanly framing each slice divider (symmetric, slice-independent)
    float d_mullion = div_arc - 0.0092;
    float a_mullion = cover(d_mullion) * in_lattice_r * appear;
    if (a_mullion > 0.0001) {
        float bevel = 1.0 - clamp(div_arc / 0.0095, 0.0, 1.0);
        float m_lit = 0.25 + 0.55 * bevel + 0.25 * dot(q / max(rq, 0.0001), light_dir);
        vec3 m_col = hinoki_shade(q, vec2(rq * 3.5, div_arc * 22.0), m_lit, cedar_col * 1.08);
        lay(o, m_col, a_mullion);
    }

    // 4. Outer circular hinoki-cedar kamachi frame (0.952..1.028)
    float d_frame_out = rq - 1.028;
    float d_frame_in = 0.952 - rq;
    float d_frame = max(d_frame_out, d_frame_in);
    float a_frame = cover(d_frame) * appear;
    if (a_frame > 0.0001) {
        vec2 n_r = q / max(rq, 0.0001);
        float t_frame = clamp((rq - 0.952) / 0.076, 0.0, 1.0);
        float crown = sin(t_frame * 3.14159);
        float f_lit = dot(n_r, light_dir) * 0.65 + crown * 0.35;
        vec3 f_col = hinoki_shade(q, vec2(dot(q, vec2(0.8, 0.6)), dot(q, vec2(-0.6, 0.8))), f_lit, cedar_col);

        // Crisp inner bevel rabbet & subtle lantern bounce on picked sector
        float rabbet = 1.0 - smoothstep(0.0, 0.18, t_frame);
        f_col *= (1.0 - rabbet * 0.18);
        f_col += accent * rabbet * s.heat * edge_taper * lantern_glow * 0.26;

        // Subtle outer hairline chamfer
        float outer_lip = smoothstep(0.84, 0.96, t_frame) * max(dot(n_r, light_dir), 0.0);
        f_col += vec3(0.14, 0.10, 0.06) * outer_lip;

        lay(o, clamp(f_col, 0.0, 1.0), a_frame);
    }

    // 5. Central smoked-cedar (yakisugi lacquer) core medallion + hinoki collar (0.0..0.412)
    float d_collar = rq - 0.414;
    float a_collar = cover(d_collar) * appear;
    if (a_collar > 0.0001) {
        vec2 n_r = q / max(rq, 0.0001);
        float c_lit = dot(n_r, light_dir) * 0.55 + 0.35;
        vec3 col_wood = hinoki_shade(q, vec2(q.x * 2.5, q.y * 5.0), c_lit, cedar_col * 1.02);
        lay(o, col_wood, a_collar);
    }

    float d_core = rq - 0.388;
    float a_core = cover(d_core) * appear;
    if (a_core > 0.0001) {
        float c_grain = (noise(vec2(q.x * 8.0, q.y * 34.0)) - 0.5) * 0.032;
        vec3 dark_cedar = mix(cedar_col * 0.24, vec3(0.15, 0.105, 0.075), 0.65);
        vec3 core_col = dark_cedar * (0.92 + 0.16 * (1.0 - rq * 1.5)) + vec3(c_grain);

        // Delicate recessed gold-cedar inner ring framing text_center cleanly
        float inner_ring = cover(abs(rq - 0.332) - 0.0024) * 0.32;
        core_col = mix(core_col, mix(cedar_col, accent, 0.45), inner_ring);

        lay(o, clamp(core_col, 0.0, 1.0), a_core);
    }

    // 6. Progress arc glowing softly in the hinoki collar channel
    float prog = progress_arc(q, 0.401, 0.014) * appear;
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.92, 0.72), 0.38);
        lay(o, prog_col, prog * 0.96);
        o.rgb += accent * prog * 0.16 * fade_out;
    }

    // Subtle warm exterior lantern aura on picked sector only (tapered at dividers, fades before 1.65)
    float ext_halo = smoothstep(1.022, 1.032, rq) * (1.0 - smoothstep(1.032, 1.24, rq));
    float halo_amt = ext_halo * s.heat * edge_taper * lantern_glow * 0.13 * appear * fade_out;
    o.rgb += accent * halo_amt;

    return o;
}
