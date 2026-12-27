vec3 ground(vec2 p) {
    float r = length(p);
    float grain = noise(p * 6.5) * 0.6 + noise(p * 17.0 + vec2(3.1, -2.4)) * 0.4;
    vec3 col = slate * (0.58 + 0.22 * grain) * (1.0 - 0.30 * smoothstep(0.3, 1.9, r));
    float ring1 = 1.0 - smoothstep(0.003, 0.012, abs(r - 1.32));
    float ring2 = 1.0 - smoothstep(0.002, 0.009, abs(r - 1.38));
    col += accent * (ring1 * 0.08 + ring2 * 0.05);
    col += vec3(0.055, 0.032, 0.016) * (1.0 - smoothstep(0.0, 1.4, r));
    return col;
}

float sq(float x) {
    return x * x;
}

float h_ang(vec2 v) {
    float l = length(v);
    vec2 q = l < 0.0001 ? vec2(0.0, 1.0) : v;
    return atan(q.x, q.y + 0.000001);
}

mat2 h_rot(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

float sd_eq_tri(vec2 p, float r) {
    const float k = 1.7320508;
    p.x = abs(p.x) - r;
    p.y = p.y + r / k;
    if (p.x + k * p.y > 0.0) {
        p = vec2(p.x - k * p.y, -k * p.x - p.y) * 0.5;
    }
    p.x -= clamp(p.x, -2.0 * r, 0.0);
    return -length(p) * sign(p.y);
}

float alch_element_sigil(vec2 p, float elem_id, float sz) {
    float e = floor(mod(elem_id, 4.0));
    vec2 tp = p;
    if (e == 1.0 || e == 3.0) {
        tp.y = -tp.y;
    }
    float d_tri = abs(sd_eq_tri(tp, sz));
    float stroke = d_tri;
    if (e == 2.0 || e == 3.0) {
        vec2 bp = tp - vec2(0.0, sz * 0.22);
        float d_bar = max(abs(bp.y), abs(bp.x) - sz * 0.85);
        stroke = min(stroke, d_bar);
    }
    return stroke;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float fade_in = smoothstep(0.0, 0.25, open);
    float outer_fade = 1.0 - smoothstep(1.28, 1.64, r);
    float sc = mix(0.42, 1.0, open);
    vec2 q = p / max(sc, 0.001);
    float qr = length(q);
    float ang = h_ang(q);

    Slice s = slice_at(p, (1.0 - open) * 0.5236);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float t_alch = time * speed;

    // Local isometric Cartesian coords inside this slice (centerline is +Y)
    vec2 lp = vec2(qr * sin(s.angle), qr * cos(s.angle));

    // Sculpted polygonal chamfered ritual slate silhouette with protruding astrolabe divider tabs
    float poly_alpha = min(half_w, 0.42);
    float poly_ratio = cos(poly_alpha) / max(cos(u * poly_alpha), 0.50);
    float base_poly = 0.995 * mix(1.0, poly_ratio, 0.55);
    float tab_bump = sq(clamp((u - 0.78) / 0.22, 0.0, 1.0)) * 0.068;
    float outer_r = base_poly + tab_bump + 0.024 * h_pop * (1.0 - u * u);
    float inner_r = 0.404;

    float d_slate = qr - outer_r;
    float slate_mask = cover(max(d_slate, inner_r - qr));

    // Warm dark ambient shadow behind the carved stone wheel
    float drop_sh = (1.0 - smoothstep(0.0, 0.14, d_slate)) * smoothstep(0.30, 0.45, qr);
    lay(o, vec3(0.025, 0.022, 0.028), drop_sh * (desktop ? 0.72 : 0.48) * fade_in * outer_fade);

    // Subtle backdrop sample for bronze/gold bezel environmental reflection (1 backdrop call total)
    vec3 bg_ref = backdrop(p, 0.35);

    // Tactile carved dark ritual slate surface (2 fbm calls total)
    float st1 = fbm(q * 4.8 + vec2(1.7, -2.3));
    float st2 = fbm(q * 11.5 + vec2(st1 * 1.4, -st1 * 1.1));
    float slate_bump = st1 * 0.62 + st2 * 0.38;

    // Candlelight direction follows mouse subtly
    vec2 candle_dir = normalize(vec2(-0.48, 0.88));
    if (mouse_on > 0.5 && length(mouse) > 0.05) {
        candle_dir = normalize(mix(candle_dir, normalize(mouse), 0.58));
    }
    vec2 rdir = q / max(qr, 0.0001);
    float candle_lit = clamp(dot(rdir, candle_dir) * 0.42 + 0.58, 0.0, 1.0);
    float bevel_shade = smoothstep(outer_r - 0.055, outer_r - 0.004, qr);

    // Sacred geometry linework (chalk + inlaid gold)
    float w_fine = max(0.0055, px * 1.5);
    float w_mid = max(0.0085, px * 1.9);

    // Concentric transmutation rings
    float ring_in_1 = cover(abs(qr - 0.455) - w_fine);
    float ring_out_1 = cover(abs(qr - 0.895) - w_mid);
    float ring_out_2 = cover(abs(qr - 0.968) - w_fine);

    // Inscribed count-adaptive sacred polygon chord (frames label zone cleanly)
    float chord_ref = cos(min(half_w, 0.95));
    float d_chord = abs(lp.y - 0.905 * chord_ref);
    float poly_chord = cover(d_chord - w_fine) * smoothstep(0.45, 0.52, qr) * (1.0 - smoothstep(0.89, 0.93, qr));

    // Secondary counter-angled diamond/hexagram lattice near inner and outer margins
    float d_diag = abs(abs(lp.x) * 0.86 + (lp.y - 0.69) * 0.50 - 0.24);
    float diag_sigil = cover(d_diag - w_fine * 0.85) * smoothstep(0.45, 0.50, qr) * (1.0 - smoothstep(0.88, 0.91, qr));

    // Outer rotating alchemical runic inscription band (qr = 0.895..0.968)
    float rune_band = smoothstep(0.900, 0.912, qr) * (1.0 - smoothstep(0.955, 0.966, qr));
    float rune_ang = ang - t_alch * 0.14;
    float rune_freq = floor(18.0 + 26.0 * rune_density);
    float rune_cell = fract(rune_ang * rune_freq / TAU);
    float rune_id = mod(floor(rune_ang * rune_freq / TAU), rune_freq);
    float rh = hash(vec2(rune_id, 5.17));
    float rune_r = (qr - 0.905) / 0.058;
    float r_vert = (1.0 - smoothstep(0.06, 0.16, abs(rune_cell - 0.5))) * smoothstep(0.12, 0.22, rune_r) * (1.0 - smoothstep(0.78, 0.88, rune_r));
    float r_diag = (1.0 - smoothstep(0.06, 0.15, abs(rune_cell - mix(0.25, 0.75, rune_r)))) * step(0.32, rh);
    float r_bar = (1.0 - smoothstep(0.07, 0.16, abs(rune_r - (0.3 + 0.4 * fract(rh * 7.3))))) * smoothstep(0.22, 0.30, rune_cell) * (1.0 - smoothstep(0.70, 0.78, rune_cell));
    float runes = clamp(r_vert + r_diag * 0.85 + r_bar * 0.9, 0.0, 1.0) * rune_band;

    // Slice dividers: inlaid gilded ley channels + sacred brass nodes
    float div_ang = max(half_w - abs(s.angle), 0.0);
    float div_d = div_ang * max(qr, 0.35);
    float div_groove = 1.0 - smoothstep(0.008, 0.026, div_d);
    float div_gold = 1.0 - smoothstep(0.002, 0.009, div_d);
    float div_rivet_in = cover(length(vec2(div_d, qr - 0.455)) - 0.020);
    float div_rivet_out = cover(length(vec2(div_d, qr - 0.932)) - 0.024);

    // Four-elements Hermetic triangle glyph placed cleanly in outer alcove above label_radius
    vec2 elem_p = lp - vec2(0.0, 0.838);
    float d_elem = alch_element_sigil(elem_p, s.id, 0.036);
    float elem_glyph = cover(d_elem - w_fine * 0.85);

    // Keep text lane around label_radius = 0.68 calm & readable
    float label_calm = exp(-sq((qr - 0.68) / 0.115));
    float chalk_lines = clamp(
        ring_in_1 * 0.90 +
        ring_out_1 * 1.00 +
        ring_out_2 * 0.85 +
        poly_chord * (0.72 - 0.35 * label_calm) +
        diag_sigil * (0.48 - 0.32 * label_calm) * rune_density +
        runes * 0.82 +
        elem_glyph * 0.92,
        0.0, 1.0
    );

    // Unpicked ritual slate body
    vec3 slate_col = slate * (0.78 + 0.36 * slate_bump) * (0.76 + 0.30 * candle_lit);
    slate_col = mix(slate_col, slate_col * 0.55, bevel_shade * 0.65);
    slate_col = mix(slate_col, vec3(0.04, 0.04, 0.06), div_groove * 0.75);

    // Picked slice: blazing crimson Philosopher's Stone transmutation arc!
    // Deep rich ruby behind label_radius so bright ivory text_picked stays >9:1 contrast
    float trans_pulse = 0.85 + 0.15 * sin(t_alch * 3.8 - qr * 12.0 + st2 * 3.0);
    vec3 crim_deep = crimson * vec3(0.58, 0.42, 0.46);
    vec3 crim_edge = mix(crimson, vec3(1.0, 0.36, 0.14), 0.48) * trans_pulse;
    vec3 picked_col = mix(crim_edge, crim_deep, 0.58 * label_calm + 0.25 * (1.0 - bevel_shade));
    picked_col *= (0.86 + 0.24 * slate_bump);

    vec3 body_col = mix(slate_col, picked_col, h);

    // Apply glowing chalk/gold sacred geometry inlay
    vec3 chalk_base = mix(accent, vec3(1.0, 0.95, 0.82), 0.38);
    vec3 chalk_hot = mix(vec3(1.0, 0.92, 0.72), accent, 0.35);
    vec3 sigil_col = mix(chalk_base, chalk_hot, h) * (0.78 + 0.34 * chalk_glow);
    body_col = mix(body_col, sigil_col, chalk_lines * (0.62 + 0.35 * h));
    body_col = mix(body_col, mix(accent, bg_ref * 0.35 + accent * 0.75, 0.30), max(div_gold, max(div_rivet_in, div_rivet_out)) * (0.82 + 0.18 * h));

    // Outer engraved antique-gold chamfer rim
    float outer_rim_line = cover(abs(d_slate + 0.010) - max(0.010, px * 2.0));
    body_col = mix(body_col, mix(accent * 0.85, vec3(1.0, 0.92, 0.72), candle_lit * 0.55 + h * 0.4), outer_rim_line * 0.92);

    lay(o, body_col, slate_mask * 0.97 * fade_in);

    // Blazing crimson-gold additive transmutation aura on picked slice & glowing chalk
    float picked_ember = slate_mask * h_pop * (0.28 * (1.0 - 0.65 * label_calm) + 0.42 * chalk_lines);
    o.rgb += mix(crimson, accent, 0.45 + 0.35 * chalk_lines) * picked_ember * chalk_glow * fade_in * outer_fade;
    o.rgb += accent * slate_mask * chalk_lines * 0.14 * chalk_glow * fade_in * outer_fade;

    // Orbiting sigil satellite nodes & ley-line connectors outside each slice
    if (orbit_nodes) {
        float breath = 0.022 * sin(t_alch * 1.45 + s.id * 1.618);
        float node_r = 1.155 + breath + 0.040 * h_pop;
        vec2 np = lp - vec2(0.0, node_r);
        float nd = length(np);
        float node_rad = 0.072 + 0.012 * h_pop;

        // Ley-line chalk connector from stone wheel out to orbiting medallion
        float ley_line = (1.0 - smoothstep(0.002, 0.009, abs(lp.x))) * smoothstep(outer_r - 0.02, outer_r + 0.01, lp.y) * (1.0 - smoothstep(node_r - node_rad - 0.01, node_r - node_rad + 0.01, lp.y));
        lay(o, mix(accent, vec3(1.0, 0.92, 0.72), h), ley_line * (0.55 + 0.42 * h) * fade_in * outer_fade);

        // Satellite medallion shadow + dark slate disc + spinning inner sigil diamond
        float node_sh = 1.0 - smoothstep(node_rad, node_rad + 0.055, nd);
        lay(o, vec3(0.02, 0.018, 0.024), node_sh * (desktop ? 0.65 : 0.42) * fade_in * outer_fade);

        float node_disc = cover(nd - node_rad);
        float node_ring = cover(abs(nd - (node_rad - 0.009)) - max(0.006, px * 1.5));
        vec2 nrot = h_rot(t_alch * 0.75 * (mod(s.id, 2.0) < 0.5 ? 1.0 : -1.0)) * np;
        float d_star_sq = abs(max(abs(nrot.x), abs(nrot.y)) - node_rad * 0.48);
        float d_star_dia = abs((abs(nrot.x) + abs(nrot.y)) * 0.7071 - node_rad * 0.48);
        float node_sigil = cover(min(d_star_sq, d_star_dia) - max(0.0045, px * 1.3));

        vec3 node_fill = mix(slate * 0.82, crimson * 0.72, h);
        node_fill = mix(node_fill, mix(accent, vec3(1.0, 0.94, 0.80), h), max(node_ring, node_sigil * 0.92));
        lay(o, node_fill, node_disc * 0.96 * fade_in * outer_fade);
        o.rgb += mix(accent, crimson, 0.45 * h) * (node_ring + node_sigil) * (0.20 + 0.48 * h_pop) * chalk_glow * fade_in * outer_fade;

        // Continuous orbiting alchemical astrolabe sparks circling the outer perimeter
        float orb_step = TAU / max(count, 2.0);
        float orb_ang = mod(ang - t_alch * 0.42 + 0.5 * orb_step, orb_step) - 0.5 * orb_step;
        vec2 orb_p = vec2(qr * sin(orb_ang), qr * cos(orb_ang) - 1.068);
        float orb_d = length(orb_p);
        float orb_bead = cover(orb_d - 0.018);
        float orb_glow = exp(-sq(orb_d / 0.042));
        lay(o, mix(accent, vec3(1.0, 0.96, 0.86), 0.55), orb_bead * 0.95 * fade_in * outer_fade);
        o.rgb += accent * orb_glow * 0.34 * chalk_glow * fade_in * outer_fade;
    }

    // Center Philosopher's Seal (0.0..0.404) - high-contrast recessed dark slate backing
    float cen_mask = cover(qr - inner_r);
    float cen_inner_ring = cover(abs(qr - 0.366) - max(0.005, px * 1.4));
    float cen_cross = (1.0 - smoothstep(0.002, 0.008, min(abs(q.x), abs(q.y)))) * smoothstep(0.32, 0.365, qr) * (1.0 - smoothstep(0.388, 0.402, qr));
    vec3 cen_col = slate * (0.64 + 0.18 * slate_bump);
    cen_col = mix(cen_col, accent, max(cen_inner_ring * 0.72, cen_cross * 0.80));
    lay(o, cen_col, cen_mask * 0.98 * fade_in);

    // Chased gold inner seal rim
    float cen_rim = cover(abs(qr - inner_r) - max(0.009, px * 1.8));
    lay(o, mix(accent * 0.88, vec3(1.0, 0.94, 0.78), 0.42), cen_rim * 0.94 * fade_in);

    // Progress arc flowing like molten alchemical mercury-gold around the inner seal
    float prog = progress_arc(q, inner_r, 0.015);
    lay(o, mix(accent, vec3(1.0, 0.95, 0.82), 0.48), prog * fade_in);
    o.rgb += mix(accent, crimson, 0.25) * prog * 0.58 * chalk_glow * fade_in * outer_fade;

    return o;
}
