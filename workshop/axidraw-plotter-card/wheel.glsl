const float OPEN_TURN = 0.2618;

float sq(float x) {
    return x * x;
}

// Count-adaptive rounded geometric drafting bay SDF (clean for count 2..12)
float sd_sector_tile(float r, float ang, float half_w, float r_in, float r_out, float gap, float cr) {
    float div_ang = max(half_w - abs(ang), 0.0);
    float d_div = r * sin(div_ang);
    float avail_w = max(r_in * sin(min(half_w, 1.25)) - gap, 0.008);
    float max_cr = max(0.004, min(0.42 * avail_w, 0.44 * (r_out - r_in)));
    float rad = min(cr, max_cr);
    float dr = max((r_in + rad) - r, r - (r_out - rad));
    float dw = (gap + rad) - d_div;
    vec2 q = vec2(dr, dw);
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
}

// Crisp technical fineliner parallel hatching line mask in metric coordinate coord
float plotter_hatch(float coord, float spacing, float nib_px) {
    float period = max(spacing, 0.008);
    float u = fract(coord / period + 0.5) - 0.5;
    float dist = abs(u) * period;
    return 1.0 - smoothstep(nib_px * 0.45, nib_px * 1.45, dist);
}

float bristol_tooth(vec2 p) {
    float g1 = noise(p * 112.0) - 0.5;
    float g2 = noise(p * 235.0 + vec2(31.2, 14.8)) - 0.5;
    float g3 = fbm(p * 14.0) - 0.5;
    return g1 * 0.48 + g2 * 0.34 + g3 * 0.18;
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Warm archival drafting board with whisper-faint cobalt engineering grid
    vec2 g = abs(fract(p * 5.0 + 0.5) - 0.5) / 5.0;
    float g_line = 1.0 - smoothstep(0.0018, 0.0045, min(g.x, g.y));
    float tooth = bristol_tooth(p) * 0.028 * paper_tooth;
    float vig = smoothstep(0.35, 1.75, r);
    vec3 desk = mix(card_col * 0.965, card_col * 0.895, vig) + vec3(tooth);
    desk = mix(desk, cobalt_col, g_line * 0.048 * (1.0 - 0.5 * vig));
    return clamp(desk, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float appear = smoothstep(0.0, 0.14, open);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);

    float inv_scale = 1.0 / max(mix(0.86, 1.0, clamp(open, 0.0, 1.0)), 0.01);
    vec2 q = p * inv_scale;
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(q, turn);
    float half_w = max(0.5 * s.width, 0.001);
    float h = clamp(s.heat, 0.0, 1.0);

    // Slice-local metric Cartesian frame: sp.x perpendicular to centerline, sp.y along centerline
    vec2 sp = vec2(rq * sin(s.angle), rq * cos(s.angle));
    float div_ang = max(half_w - abs(s.angle), 0.0);
    float d_div = rq * sin(div_ang);
    float d_center_ray = abs(sp.x);

    // Subtle cotton-rag Bristol grain (continuous in q, zero s.id seam)
    float tooth = bristol_tooth(q) * paper_tooth;
    // Uniform Rotring 0.35mm technical fineliner nib width
    float nib = max(1.25 * px, 0.0028);

    vec4 o = vec4(0.0);

    // 1. Clean archival cardstock drop shadow (gives crisp silhouette on #ffffff desktops)
    float card_r = 1.006;
    float sh_d = length(q - vec2(0.014, -0.020));
    float sh_soft = (1.0 - smoothstep(card_r - 0.02, card_r + 0.13, sh_d)) * 0.22 * fade_out;
    float sh_edge = (1.0 - smoothstep(card_r - 0.008, card_r + 0.026, sh_d)) * 0.18 * fade_out;
    lay(o, vec3(0.08, 0.085, 0.10), (sh_soft + sh_edge) * appear);

    // 2. Die-Cut 300gsm Off-White Archival Bristol Drafting Card (r = 0.0..1.006)
    float card_cov = cover(rq - card_r);
    if (card_cov > 0.001) {
        vec2 n_q = q / max(rq, 0.0001);
        vec2 ldir = normalize(vec2(-0.55, 0.83));
        float card_shade = dot(n_q, ldir) * 0.016 * smoothstep(0.55, card_r, rq);
        vec3 col = card_col + vec3(tooth * 0.032 + card_shade);

        // Subtle warm paper-thickness cut edge along card perimeter
        float deckle_edge = smoothstep(card_r - 0.010, card_r, rq);
        col = mix(col, card_col * 0.82 - vec3(0.03), deckle_edge * 0.72);
        // Fine dark archival edge hairline so pale card defines cleanly on #ffffff
        float edge_line = 1.0 - smoothstep(0.0, 1.3 * px, abs(rq - (card_r - 0.002)));
        col = mix(col, cobalt_col * 0.55, edge_line * 0.42);

        // Precision outer plotted cobalt registration border (r = 0.960)
        float outer_border = 1.0 - smoothstep(nib * 0.45, nib * 1.35, abs(rq - 0.960));
        col = mix(col, cobalt_col, outer_border * 0.84);

        // Outer AxiDraw crop / alignment ticks (symmetric, slice-independent on dividers!)
        if (reg_marks) {
            float tick_r = smoothstep(0.962, 0.965, rq) * (1.0 - smoothstep(0.986, 0.989, rq));
            float div_tick = (1.0 - smoothstep(nib * 0.40, nib * 1.30, d_div)) * tick_r;
            float mid_tick_r = smoothstep(0.962, 0.965, rq) * (1.0 - smoothstep(0.978, 0.981, rq));
            float mid_tick = (1.0 - smoothstep(nib * 0.40, nib * 1.30, d_center_ray)) * mid_tick_r;
            col = mix(col, cobalt_col, div_tick * 0.76);
            col = mix(col, accent, mid_tick * 0.84);

            // Tiny plotter registration crosshair along outer margin tracking cursor when away from center
            float m_len = length(mouse);
            float m_vis = mouse_on * smoothstep(0.06, 0.18, m_len);
            if (m_vis > 0.01) {
                vec2 m_dir = mouse / max(m_len, 0.001);
                vec2 m_pt = m_dir * 0.976;
                vec2 dm = q - m_pt;
                float cross_h = (1.0 - smoothstep(nib * 0.4, nib * 1.2, abs(dm.y))) *
                    (1.0 - smoothstep(0.016, 0.018, abs(dm.x)));
                float cross_v = (1.0 - smoothstep(nib * 0.4, nib * 1.2, abs(dm.x))) *
                    (1.0 - smoothstep(0.016, 0.018, abs(dm.y)));
                float ret_pulse = 0.85 + 0.15 * sin(time * 2.5 * speed);
                col = mix(col, accent, clamp(cross_h + cross_v, 0.0, 1.0) * 0.68 * ret_pulse * m_vis);
            }
        }

        // Geometric Plotted Slice Bay (strictly divider-separated with generous clean margins!)
        float bay_gap = 0.022;
        float d_bay = sd_sector_tile(rq, s.angle, half_w, 0.448, 0.928, bay_gap, 0.016);
        float inside_bay = cover(d_bay);
        float inside_bay_inset = cover(d_bay + 0.008);

        // Generous full-width uncluttered Bristol label window centered cleanly at label_radius = 0.678!
        float win_in = 0.558;
        float win_out = 0.798;
        float d_win = sd_sector_tile(rq, s.angle, half_w, win_in, win_out, bay_gap + 0.008, 0.010);
        float inside_win = cover(d_win);

        // Clean architectural upper & lower hatch bands inside bay (zero stray side slivers!)
        float upper_hatch_band = smoothstep(win_out + 0.005, win_out + 0.008, rq);
        float lower_hatch_band = 1.0 - smoothstep(win_in - 0.008, win_in - 0.005, rq);
        float hatch_zone = inside_bay_inset * clamp(upper_hatch_band + lower_hatch_band, 0.0, 1.0);

        if (d_bay < nib * 2.0) {
            // Subtle warm Bristol highlight inside picked label window (keeps >8:1 text_picked contrast)
            col = mix(col, mix(card_col, vec3(0.99, 0.96, 0.91), 0.55), inside_win * h * 0.55);

            // Razor-crisp parallel plotter-pen hatching lines in local 45-degree drafting axes
            float spacing = 0.025 / max(hatch_freq, 0.35);
            float diag_a = (sp.x + sp.y) * 0.70710678;
            float diag_b = (sp.x - sp.y) * 0.70710678;

            // Primary cobalt parallel hatching (every slice)
            float hatch_cobalt = plotter_hatch(diag_a, spacing, nib) * hatch_zone;
            // Slight authentic fineliner ink density variation (continuous in q)
            float ink_var = 0.86 + 0.14 * noise(q * 36.0);
            col = mix(col, cobalt_col, hatch_cobalt * 0.84 * ink_var);

            // Crisp Vermilion cross-hatching plotting cleanly across picked slice!
            if (h > 0.003) {
                // Pen-plotter sweep animation across the bay as h rises from 0 to 1
                float bay_t = clamp((sp.y - 0.44) / 0.50, 0.0, 1.0);
                float sweep = smoothstep(bay_t * 0.72 - 0.08, bay_t * 0.72 + 0.12, h * 1.08);
                float hatch_verm = plotter_hatch(diag_b, spacing, nib) * hatch_zone * sweep;
                // Subtractive-feel ink layering where vermilion crosses cobalt
                vec3 ink_over = mix(accent, mix(accent, cobalt_col, 0.35) * 0.72, hatch_cobalt * 0.65);
                col = mix(col, ink_over, hatch_verm * 0.92 * ink_var);
            }

            // Crisp bay structural framing lines & clean architectural window ruling bars
            float bay_outline = 1.0 - smoothstep(nib * 0.45, nib * 1.35, abs(d_bay));
            float win_rule_top = (1.0 - smoothstep(nib * 0.40, nib * 1.30, abs(rq - win_out))) * inside_bay;
            float win_rule_bot = (1.0 - smoothstep(nib * 0.40, nib * 1.30, abs(rq - win_in))) * inside_bay;
            vec3 bay_ink = mix(cobalt_col, accent, h);
            col = mix(col, bay_ink, bay_outline * (0.88 + 0.10 * h));
            col = mix(col, bay_ink, clamp(win_rule_top + win_rule_bot, 0.0, 1.0) * (0.64 + 0.32 * h));

            // Extra crisp inner double-rule vermilion accent hairline inside picked label window
            if (h > 0.005) {
                float dbl_win = (1.0 - smoothstep(nib * 0.35, nib * 1.25, abs(d_win + 0.008))) * inside_win;
                col = mix(col, accent, dbl_win * 0.70 * h);
            }
        }

        // Subtle crisp cobalt divider centerline tick marks in the generous margin between bays
        float in_margin = smoothstep(0.452, 0.464, rq) * (1.0 - smoothstep(0.916, 0.926, rq));
        float div_dash = smoothstep(0.32, 0.42, fract(rq * 26.0)) * (1.0 - smoothstep(0.76, 0.86, fract(rq * 26.0)));
        float div_hair = (1.0 - smoothstep(nib * 0.35, nib * 1.20, d_div)) * in_margin * div_dash;
        col = mix(col, cobalt_col, div_hair * 0.30);

        // 3. Center Archival Origin Compass Medallion (r = 0.0..0.405, pure calm bed for text_center)
        float hub_outer = 1.0 - smoothstep(nib * 0.45, nib * 1.35, abs(rq - 0.402));
        float hub_inner = 1.0 - smoothstep(nib * 0.40, nib * 1.30, abs(rq - 0.382));
        col = mix(col, cobalt_col, hub_outer * 0.86 + hub_inner * 0.42);

        // Clean N/E/S/W compass registration ticks between twin hub rings (keeps 0.0..0.36 totally open!)
        if (reg_marks) {
            float axis_d = min(abs(q.x), abs(q.y));
            float axis_band = smoothstep(0.376, 0.380, rq) * (1.0 - smoothstep(0.405, 0.409, rq));
            float axis_tick = (1.0 - smoothstep(nib * 0.45, nib * 1.30, axis_d)) * axis_band;
            col = mix(col, accent, axis_tick * 0.88);
        }

        lay(o, clamp(col, 0.0, 1.0), card_cov * appear);
    }

    // 4. Vermilion Plotted Progress Arc in the Clean Moat (r = 0.424)
    float prog_r = 0.424;
    float track_line = 1.0 - smoothstep(nib * 0.40, nib * 1.30, abs(rq - prog_r));
    lay(o, cobalt_col, track_line * 0.24 * appear);

    float pa = progress_arc(q, prog_r, 0.015);
    if (pa > 0.001) {
        // Crisp hatched vermilion progress stroke
        float p_hatch = plotter_hatch((q.x + q.y) * 0.70710678, 0.016, nib);
        vec3 pa_col = mix(accent, accent * 0.78, p_hatch * 0.35);
        lay(o, pa_col, pa * 0.94 * appear);
    }

    return o;
}
