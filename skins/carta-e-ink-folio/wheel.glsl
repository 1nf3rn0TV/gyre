const float OPEN_TURN = 0.2618;

float sq(float x) {
    return x * x;
}

float carta_grain(vec2 p) {
    float g1 = noise(p * 118.0) - 0.5;
    float g2 = noise(p * 245.0 + vec2(17.3, 9.1)) - 0.5;
    float g3 = fbm(p * 18.0) - 0.5;
    return (g1 * 0.52 + g2 * 0.36 + g3 * 0.12);
}

// Exact count-adaptive rounded annular sector SDF (works cleanly for count 2..12)
float sd_sector_tile(float r, float ang, float half_w, float r_in, float r_out, float gap, float cr) {
    float div_ang = max(half_w - abs(ang), 0.0);
    float d_div = r * sin(div_ang);
    float max_cr = max(0.004, min(0.42 * max(r_in * sin(min(half_w, 1.25)) - gap, 0.008), 0.45 * (r_out - r_in)));
    float rad = min(cr, max_cr);
    float dr = max((r_in + rad) - r, r - (r_out - rad));
    float dw = (gap + rad) - d_div;
    vec2 q = vec2(dr, dw);
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
}

vec3 ground(vec2 p) {
    float r = length(p);
    float tooth = carta_grain(p) * 0.036 * grain;
    float vig = smoothstep(0.35, 1.75, r);
    vec3 base = mix(paper_col * 1.015, paper_col * 0.945, vig);
    // Whisper-faint editorial folio margin rule on preview page
    float rule = exp(-sq(abs(r - 1.18) * 140.0)) * 0.055;
    vec3 col = base + vec3(tooth);
    col = mix(col, ink_col, rule);
    return clamp(col, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float appear = smoothstep(0.0, 0.14, open);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);

    // Gentle scale settle on open
    float inv_scale = 1.0 / max(mix(0.86, 1.0, clamp(open, 0.0, 1.0)), 0.01);
    vec2 q = p * inv_scale;
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(q, turn);
    float half_w = max(0.5 * s.width, 0.001);
    float h = clamp(s.heat, 0.0, 1.0);

    // Continuous directional lighting (subtly follows cursor on matte bezel)
    vec2 ldir_base = normalize(vec2(-0.62, 0.78));
    vec2 m_norm = mouse / max(length(mouse), 0.001);
    vec2 ldir = normalize(mix(ldir_base, mix(ldir_base, m_norm, 0.32), mouse_on * 0.65));

    // Shared fine e-paper micro-capsule grain (continuous in q, zero s.id seam)
    float e_grain = carta_grain(q) * grain;

    vec4 o = vec4(0.0);

    // 1. Soft neutral folio drop shadow beneath the tablet chassis (clean contrast on #ffffff)
    float sh_off = length(q - vec2(0.014, -0.022));
    float outer_r = 1.022;
    float sh_soft = (1.0 - smoothstep(outer_r - 0.03, outer_r + 0.14, sh_off)) * 0.24 * fade_out;
    float sh_tight = (1.0 - smoothstep(outer_r - 0.01, outer_r + 0.035, sh_off)) * 0.18 * fade_out;
    lay(o, vec3(0.06, 0.065, 0.072), (sh_soft + sh_tight) * appear);

    // 2. Anodized hairline aluminum chassis rim (r = 0.992..1.022)
    float d_chassis = rq - outer_r;
    float chassis_cov = cover(d_chassis);
    if (chassis_cov > 0.001) {
        vec2 n_rim = q / max(rq, 0.0001);
        float rim_lit = dot(n_rim, ldir) * 0.5 + 0.5;
        vec3 rim_dark = mix(ink_col, bezel_col, 0.28);
        vec3 rim_bright = mix(bezel_col, vec3(0.95, 0.94, 0.91), 0.45);
        vec3 rim_col = mix(rim_dark, rim_bright, smoothstep(0.18, 0.85, rim_lit));
        // Subtle crisp outer graphite edge for definition on pure white desktops
        float edge_dark = smoothstep(outer_r - 0.010, outer_r, rq);
        rim_col = mix(rim_col, ink_col * 1.15, edge_dark * 0.62);
        lay(o, rim_col, chassis_cov * appear);
    }

    // 3. Flush matte warm-stone e-reader bezel (r = 0.932..0.998)
    float bezel_outer = 0.998;
    float screen_r = 0.932;
    float d_bezel = rq - bezel_outer;
    float bezel_cov = cover(d_bezel);
    if (bezel_cov > 0.001) {
        vec2 n_q = q / max(rq, 0.0001);
        float bevel_shade = dot(n_q, ldir) * 0.045;
        // Subtle stepped chamfer lip where bezel meets recessed e-paper screen
        float step_lip = smoothstep(screen_r + 0.022, screen_r, rq);
        float lip_light = dot(-n_q, ldir);
        vec3 bcol = bezel_col + vec3(bevel_shade) + vec3(e_grain * 0.022);
        bcol += vec3(lip_light * 0.095 - 0.03) * step_lip;
        // Razor-thin micro groove separating stone bezel from metallic rim
        float rim_seam = 1.0 - smoothstep(0.0, 1.4 * px, abs(rq - bezel_outer + 0.004));
        bcol = mix(bcol, ink_col, rim_seam * 0.32);
        lay(o, clamp(bcol, 0.0, 1.0), bezel_cov * appear);
    }

    // 4. Recessed Carta 1300 matte e-paper viewport (r = 0.415..0.932)
    float screen_cov = cover(rq - screen_r);
    if (screen_cov > 0.001) {
        // Subtle paper tone + tactile electrophoretic pigment micro-grain
        vec3 e_paper = paper_col + vec3(e_grain * 0.036);
        // Authentic 0.4mm recessed display bezel shadow cast from upper-left onto screen edge
        float r_sh = length(q - ldir * 0.014);
        float recess_sh = smoothstep(screen_r - 0.036, screen_r + 0.004, r_sh);
        e_paper *= (1.0 - recess_sh * 0.145);
        // Delicate soft inner ambient occlusion right against the bezel wall
        float wall_ao = smoothstep(screen_r - 0.018, screen_r, rq);
        e_paper *= (1.0 - wall_ao * 0.075);

        // Razor-sharp hairline screen border
        float frame_line = 1.0 - smoothstep(0.0, 1.25 * px, abs(rq - (screen_r - 0.003)));
        e_paper = mix(e_paper, ink_col, frame_line * 0.48);

        // Clean slice-divider hairlines (strictly symmetric and slice-independent!)
        float div_ang = max(half_w - abs(s.angle), 0.0);
        float d_div = rq * sin(div_ang);
        float in_ring = smoothstep(0.422, 0.432, rq) * (1.0 - smoothstep(0.916, 0.926, rq));
        float div_line = (1.0 - smoothstep(0.0, 1.25 * px, d_div)) * in_ring;
        e_paper = mix(e_paper, ink_col, div_line * 0.36);

        // Restrained Swiss editorial margin ticks & micro-dot corners (far from label bed)
        if (grid_marks) {
            float d_center_ray = rq * abs(sin(s.angle));
            float outer_tick_r = smoothstep(0.892, 0.896, rq) * (1.0 - smoothstep(0.915, 0.919, rq));
            float center_tick = (1.0 - smoothstep(0.0, 1.15 * px, d_center_ray)) * outer_tick_r;
            // Subtle crisp inner rule ring just outside the hub
            float inner_rule = (1.0 - smoothstep(0.0, 1.15 * px, abs(rq - 0.432))) *
                smoothstep(0.012, 0.022, d_div);
            // Tiny micro registration dots at outer corner margins
            float dot_r = abs(rq - 0.904);
            float dot_w = abs(d_div - 0.022);
            float corner_dot = 1.0 - smoothstep(0.004, 0.004 + 1.1 * px, length(vec2(dot_r, dot_w)));
            float marks = clamp(center_tick * 0.42 + inner_rule * 0.24 + corner_dot * 0.35, 0.0, 1.0);
            e_paper = mix(e_paper, ink_col, marks);
        }

        // High-contrast E-Ink polarity inversion card on picked slice
        // Strictly inside divider-separated sector bounds (zero divider seam!)
        float gap = 0.014;
        float d_card = sd_sector_tile(rq, s.angle, half_w, 0.438, 0.908, gap, 0.028);
        float card_cov = cover(d_card);

        if (h > 0.002 && card_cov > 0.001) {
            // Subtle Carta partial-refresh micro-stipple purely during transition
            float trans = 4.0 * h * (1.0 - h);
            float dither_cell = hash(floor(q * max(radius, 120.0) * 0.72));
            float dither_mix = smoothstep(0.15, 0.85, h + (dither_cell - 0.5) * 0.28 * trans);

            // Velvet matte e-ink charcoal inverted card with micro-capsule tooth
            vec3 inv_col = ink_col + vec3(e_grain * 0.024);
            // Subtle crisp inner paper-white hairline framing the inverted card
            float inner_rule_d = abs(d_card + 0.011);
            float inner_hairline = (1.0 - smoothstep(0.0, 1.15 * px, inner_rule_d)) *
                smoothstep(0.0, 0.006, -d_card);
            inv_col = mix(inv_col, paper_col, inner_hairline * 0.28 * h);

            // Razor-thin stylus bookmark indicator bar along the outer card margin (away from label!)
            float bm_r = smoothstep(0.882, 0.886, rq) * (1.0 - smoothstep(0.896, 0.900, rq));
            float bm_w = smoothstep(0.022, 0.030, d_div);
            vec3 bm_col = mix(paper_col, accent, 0.55);
            inv_col = mix(inv_col, bm_col, bm_r * bm_w * 0.65 * h);

            // Keep recessed bezel shadow continuous across inverted card edge
            inv_col *= (1.0 - wall_ao * 0.08);

            e_paper = mix(e_paper, inv_col, card_cov * dither_mix);
        }

        lay(o, clamp(e_paper, 0.0, 1.0), screen_cov * appear);
    }

    // 5. Recessed reading-chapter progress channel (r = 0.405..0.428)
    float prog_r = 0.417;
    float track_band = 1.0 - smoothstep(0.006, 0.006 + 1.4 * px, abs(rq - prog_r));
    lay(o, mix(paper_col, ink_col, 0.16), track_band * 0.85 * appear);

    float pa = progress_arc(q, prog_r, 0.012);
    if (pa > 0.001) {
        float pen_breathe = 0.92 + 0.08 * sin(time * 2.2 * speed);
        vec3 pcol = mix(ink_col, accent, 0.65) * pen_breathe;
        lay(o, clamp(pcol, 0.0, 1.0), pa * 0.94 * appear);
    }

    // 6. Calm Center E-Paper Medallion (r = 0.0..0.404, effortless >14:1 contrast for text_center)
    float hub_r = 0.404;
    float hub_cov = cover(rq - hub_r);
    if (hub_cov > 0.001) {
        vec3 hub = mix(paper_col, vec3(0.95, 0.94, 0.91), 0.24) + vec3(e_grain * 0.030);
        // Subtle crisp studio rim bevel on center folio disc
        vec2 n_h = q / max(rq, 0.0001);
        float rim_band = smoothstep(hub_r - 0.018, hub_r, rq);
        hub += vec3(dot(n_h, ldir) * 0.045 - 0.015) * rim_band;
        // Razor-crisp twin concentric ink hairlines around center hub edge
        float outer_ring = 1.0 - smoothstep(0.0, 1.25 * px, abs(rq - (hub_r - 0.002)));
        float inner_ring = 1.0 - smoothstep(0.0, 1.10 * px, abs(rq - (hub_r - 0.016)));
        hub = mix(hub, ink_col, outer_ring * 0.52 + inner_ring * 0.18);
        lay(o, clamp(hub, 0.0, 1.0), hub_cov * appear);
    }

    // Transient page-settle hairline glint strictly while opening (0.0 at rest)
    float settle = smoothstep(0.55, 0.85, open) * (1.0 - smoothstep(0.85, 0.99, open));
    if (settle > 0.001) {
        float pulse_ring = 1.0 - smoothstep(0.0, 2.0 * px, abs(rq - screen_r));
        o.rgb += vec3(0.05) * pulse_ring * settle * appear * fade_out;
    }

    return o;
}
