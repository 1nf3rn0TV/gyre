vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = mix(vec3(0.028, 0.036, 0.062), vec3(0.016, 0.020, 0.038), smoothstep(0.0, 1.6, r));
    float mw = noise(p * 1.8 + vec2(-2.1, 3.3)) * 0.6 + noise(p * 4.2 + vec2(4.1, -1.5)) * 0.4;
    col += mix(vec3(0.014, 0.022, 0.044), vec3(0.045, 0.034, 0.018), mw) * 0.34;

    vec2 g1 = p * 22.0;
    vec2 id1 = floor(g1);
    vec2 f1 = fract(g1) - 0.5;
    float h1 = hash(id1 + vec2(3.7, 17.9));
    if (h1 > 0.85) {
        vec2 off = vec2(hash(id1 + vec2(11.4, 8.2)), hash(id1 + vec2(23.7, 4.1))) - 0.5;
        float d = length(f1 - off * 0.62);
        float tw = 0.6 + 0.4 * sin(time * 1.1 + h1 * 38.0);
        vec3 scol = mix(vec3(0.76, 0.88, 1.0), vec3(1.0, 0.90, 0.72), fract(h1 * 13.7));
        col += scol * (1.0 - smoothstep(0.0, 0.095, d)) * tw * 0.68;
    }

    vec2 g2 = p * 40.0 + vec2(9.1, 14.3);
    vec2 id2 = floor(g2);
    vec2 f2 = fract(g2) - 0.5;
    float h2 = hash(id2 + vec2(29.3, 6.7));
    if (h2 > 0.90) {
        col += vec3(0.84, 0.90, 1.0) * (1.0 - smoothstep(0.0, 0.08, length(f2))) * 0.36;
    }
    return col;
}

float sq(float x) {
    return x * x;
}

float safe_ang(vec2 v) {
    vec2 q = length(v) < 0.0001 ? vec2(0.0, 1.0) : v;
    return atan(q.x, q.y + 0.000001);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

float sd_round_box(vec2 p, vec2 b, float rad) {
    vec2 q = abs(p) - b;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
}

// Segment distance for engraved pulsar rays & diagram glyphs
float sd_seg(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * h);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float open_fade = clamp(open, 0.0, 1.0);
    float fade_in = smoothstep(0.0, 0.24, open);
    float outer_fade = 1.0 - smoothstep(1.36, 1.64, r);
    float t_flow = time * speed;

    float sc = mix(0.45, 1.0, open);
    vec2 q = p / max(sc, 0.001);
    float qr = length(q);
    float ang = safe_ang(q);

    Slice s = slice_at(p, (1.0 - open) * 0.5236);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float taper = 1.0 - u * u;

    // Anisotropic starlight reflection axis steers smoothly with mouse
    float sheen_ang = 0.62 + t_flow * 0.08;
    if (mouse_on > 0.5) {
        sheen_ang = safe_ang(mouse) + 0.35;
    }

    // 1. Aerospace Mounting Flange Tabs (4 diagonal spacecraft bolt ears breaking circular silhouette!)
    // Fold into first quadrant symmetry at 45 degrees without touching slice logic
    vec2 q_diag = rot2(0.78539816) * q;
    vec2 tab_p = vec2(abs(q_diag.x), abs(q_diag.y));
    if (tab_p.x < tab_p.y) {
        tab_p = tab_p.yx;
    }
    vec2 tab_local = tab_p - vec2(1.035, 0.0);
    float d_tab = sd_round_box(tab_local, vec2(0.085, 0.072), 0.028);
    float d_bolt_hole = length(tab_local - vec2(0.032, 0.0)) - 0.036;
    float d_bolt_head = length(tab_local - vec2(0.032, 0.0)) - 0.022;
    float d_tab_collar = abs(d_bolt_hole) - 0.009;

    // Main disc outer perimeter with subtle tapered telemetry bevel flare on hovered sector
    float disc_r = 1.005 + 0.030 * h_pop * taper;
    float d_disc = qr - disc_r;
    float d_shell = min(d_disc, d_tab);

    // Deep space shadow lip framing the golden aluminum cover on bright white desktops
    float drop_sh = 1.0 - smoothstep(-0.01, 0.12, d_shell);
    lay(o, vec3(0.012, 0.015, 0.024), drop_sh * (desktop ? 0.64 : 0.42) * fade_in * outer_fade);

    // Render the 4 spacecraft mounting tabs behind the main record platter rim
    float tab_mask = cover(d_tab) * (1.0 - cover(d_disc));
    if (tab_mask > 0.001) {
        float tab_bevel = smoothstep(-0.032, 0.0, d_tab);
        float brush = 0.90 + 0.10 * sin(tab_local.y * 140.0 + tab_local.x * 20.0);
        float tab_spec = 0.5 + 0.5 * cos((ang - sheen_ang) * 2.0);
        vec3 tab_gold = mix(copper_tint, accent, 0.62 + 0.28 * tab_spec) * brush;
        tab_gold = mix(tab_gold, vec3(1.0, 0.96, 0.84), 0.25 * pow(max(tab_spec, 0.0), 4.0));
        tab_gold = mix(tab_gold, copper_tint * 0.48, tab_bevel * 0.65);

        // Recessed countersunk hex-socket aerospace bolt inside each mounting ear
        float hole_m = cover(d_bolt_hole);
        float head_m = cover(d_bolt_head);
        float slot_line = 1.0 - smoothstep(0.002, 0.006, abs(tab_local.y));
        vec3 bolt_col = mix(vec3(0.06, 0.05, 0.05), vec3(0.32, 0.29, 0.26), head_m * (1.0 - 0.65 * slot_line));
        tab_gold = mix(tab_gold, bolt_col, hole_m * 0.95);
        tab_gold += vec3(0.95, 0.88, 0.68) * cover(d_tab_collar) * 0.35;

        lay(o, tab_gold, tab_mask * 0.98 * fade_in);
    }

    // 2. Anodized Gold-Plated Copper Disc Surface (0.41..disc_r)
    float inner_r = 0.415;
    float platter_mask = cover(max(d_disc, inner_r - qr));

    // Twin opposing anisotropic lathe-turned "bowtie" specular lobes (iconic metallic LP luster!)
    float aniso_a = ang - sheen_ang;
    float lobe_main = pow(max(abs(cos(aniso_a)), 0.0), 4.0);
    float lobe_sharp = pow(max(abs(cos(aniso_a)), 0.0), 18.0);
    float lobe_star = pow(max(0.5 + 0.5 * cos(ang - sheen_ang - 0.42), 0.0), 10.0);

    // Fine concentric micro-grooves + subtle copper-gold anodization grain
    float gp = groove_density;
    float micro_groove = 0.5 + 0.5 * sin(qr * 210.0 * gp + 0.4 * sin(ang * 4.0));
    float track_band = 0.5 + 0.5 * sin(qr * 38.0 * gp);
    float grain = noise(vec2(cos(ang), sin(ang)) * 6.0 + vec2(qr * 24.0, 1.9));

    // 3. Authentic Voyager Binary Waveform Calibration Grooves & Etched 14-Pulsar Radial Map
    // Outer & inner binary calibration tracks (`| - | - - |` timing pulses etched in copper-gold)
    float outer_cal_band = smoothstep(0.865, 0.880, qr) * (1.0 - smoothstep(0.935, 0.950, qr));
    float inner_cal_band = smoothstep(0.455, 0.468, qr) * (1.0 - smoothstep(0.510, 0.522, qr));
    float bin_idx_out = mod(floor((ang + 3.14159265) / TAU * 96.0), 96.0);
    float bin_bit_out = step(0.48, hash(vec2(bin_idx_out, 7.3)));
    float bin_tick_out = outer_cal_band * (1.0 - smoothstep(0.08, 0.24, abs(fract((ang + 3.14159265) / TAU * 96.0) - 0.5)));
    float bin_bar_out = bin_tick_out * (0.35 + 0.65 * bin_bit_out);

    // Sinusoidal analog video-calibration waveform etched along the inner track (r ~ 0.485)
    float wave_r = 0.484 + 0.015 * sin(ang * 24.0) * (0.45 + 0.55 * sin(ang * 6.0 + 1.1));
    float waveform_etch = (1.0 - smoothstep(0.002, 0.007, abs(qr - wave_r))) * inner_cal_band;

    // 14-Pulsar Star Map radiating from an eccentric galactic origin on the record cover
    float pulsar_etch = 0.0;
    if (pulsar_map) {
        vec2 origin = vec2(-0.18, -0.14);
        vec2 vp = q - origin;
        float vr = length(vp);
        float va = safe_ang(vp);
        for (int i = 0; i < 14; i++) {
            float fi = float(i);
            float ray_a = -3.02 + fi * 0.435 + 0.14 * sin(fi * 2.7);
            float ray_len = 0.56 + 0.44 * hash(vec2(fi * 3.1, 9.7));
            float da = abs(mod(va - ray_a + 3.14159265, TAU) - 3.14159265);
            float ray_dist = da * vr;
            float along = smoothstep(0.28, 0.34, vr) * (1.0 - smoothstep(ray_len - 0.02, ray_len + 0.01, vr));
            float line_hit = (1.0 - smoothstep(0.0015, 0.0052, ray_dist)) * along;
            // Binary timing tick dashes perpendicular along each pulsar ray
            float dash_seg = floor(vr * 42.0);
            float dash_bit = step(0.42, hash(vec2(fi * 11.3, dash_seg)));
            float dash_hit = (1.0 - smoothstep(0.004, 0.014, ray_dist)) * (1.0 - smoothstep(0.10, 0.25, abs(fract(vr * 42.0) - 0.5))) * dash_bit * along;
            float end_tick = (1.0 - smoothstep(0.003, 0.009, abs(vr - ray_len))) * (1.0 - smoothstep(0.005, 0.018, ray_dist));
            pulsar_etch = max(pulsar_etch, max(line_hit, max(dash_hit * 0.72, end_tick)));
        }
    }

    // Label lane gentle smoothing around label_radius = 0.72 so dark engraved text (#140b02) stays razor-sharp (>8:1)
    float label_lane = exp(-sq((qr - 0.72) / 0.125));
    float groove_vis = (0.55 + 0.45 * micro_groove) * (1.0 - 0.55 * label_lane);

    // Rich bright anodized 24k gold-plated copper platter (luminance safely > 0.38 everywhere for >8:1 dark text)
    vec3 gold_warm = mix(copper_tint, accent, 0.76);
    vec3 gold_bright = mix(accent, vec3(1.0, 0.95, 0.78), 0.42);
    vec3 unpicked_gold = mix(gold_warm, gold_bright, clamp(0.26 + 0.46 * lobe_main + 0.18 * track_band * (1.0 - 0.5 * label_lane), 0.0, 1.0));
    unpicked_gold *= 0.90 + 0.10 * groove_vis + 0.05 * (grain - 0.5);
    // Deep-space cool starlight specular sweep across anodized gold
    unpicked_gold = mix(unpicked_gold, mix(vec3(1.0, 0.98, 0.90), starlight, 0.45), lobe_sharp * 0.46 + lobe_star * 0.18);

    // Apply copper-umber etched grooves & pulsar rays (subtle in label lane so typography never fights lines)
    float etch_amt = clamp(pulsar_etch * (0.72 - 0.46 * label_lane) + bin_bar_out * 0.78 + waveform_etch * 0.85, 0.0, 1.0) * etch_depth;
    vec3 etch_dark = mix(copper_tint * 0.36, vec3(0.22, 0.13, 0.05), 0.55);
    unpicked_gold = mix(unpicked_gold, etch_dark, clamp(etch_amt * 0.62, 0.0, 0.78));

    // 4. Picked Sector: Deep-Space Telemetry Negative Plate with blazing gold pulsar & waveform readout!
    // Deep cosmic obsidian-navy (#0a1220) makes gold-cream text_picked (#fff2c6) pop at >15:1 contrast!
    vec3 picked_plate = mix(vec3(0.035, 0.052, 0.095), vec3(0.055, 0.088, 0.155), 0.35 + 0.45 * lobe_main);
    picked_plate += starlight * (0.08 * groove_vis + 0.12 * lobe_sharp * (1.0 - 0.6 * label_lane));
    // Etched pulsar rays & calibration grooves glow warm backlit gold on the picked sector!
    float picked_etch = clamp(pulsar_etch * (0.95 - 0.62 * label_lane) + bin_bar_out * 0.95 + waveform_etch, 0.0, 1.0);
    picked_plate += mix(accent, vec3(1.0, 0.96, 0.82), 0.45) * picked_etch * 0.85 * etch_depth;

    // Machined sector radial groove dividers (count 2..12 clean)
    float div_d = max(0.5 * s.width - abs(s.angle), 0.0) * max(qr, 0.35);
    float div_groove = 1.0 - smoothstep(0.003, 0.015, div_d);
    float div_highlight = 1.0 - smoothstep(0.002, 0.010, abs(div_d - 0.013));

    vec3 platter_col = mix(unpicked_gold, picked_plate, h);
    platter_col = mix(platter_col, mix(vec3(0.18, 0.10, 0.03), accent, h * 0.85), div_groove * 0.82);
    platter_col = mix(platter_col, mix(vec3(1.0, 0.95, 0.80), starlight, 0.3 * h), div_highlight * (0.45 + 0.45 * h));

    // Stepped outer machined record rim & protective lip bevel
    float outer_lip = smoothstep(disc_r - 0.045, disc_r - 0.012, qr);
    float outer_chamfer = exp(-sq((qr - (disc_r - 0.010)) / 0.012));
    platter_col = mix(platter_col, mix(copper_tint * 0.65, gold_bright, 0.45 + 0.45 * lobe_main), outer_lip * 0.72 * (1.0 - 0.45 * h));
    platter_col = mix(platter_col, vec3(1.0, 0.97, 0.86), outer_chamfer * (0.55 + 0.38 * h));

    lay(o, platter_col, platter_mask * 0.985 * fade_in);

    // Subtle deep-space starlight rim bloom on picked sector
    float picked_rim_glow = platter_mask * h_pop * (outer_chamfer * 0.55 + bin_bar_out * 0.42);
    o.rgb += mix(accent, starlight, 0.35) * picked_rim_glow * 0.55 * open_fade * outer_fade;

    // 5. Center Electroplated Label & Hydrogen Hyperfine Emblem (0.0..0.415, ZERO s.id!)
    // Deep anodized bronze-obsidian center well keeps golden text_center (#fff0c4) at >15:1 contrast
    float hub_r = 0.415;
    float hub_mask = cover(qr - hub_r);
    float hub_ring_d = abs(qr - 0.398);
    float hub_collar = cover(hub_ring_d - 0.020);

    vec3 hub_col = mix(vec3(0.048, 0.036, 0.024), vec3(0.085, 0.062, 0.036), 0.35 + 0.45 * lobe_main);
    float hub_micro = 0.5 + 0.5 * sin(qr * 150.0);
    hub_col += accent * 0.035 * hub_micro * smoothstep(0.18, 0.38, qr);

    // Iconic Hydrogen Hyperfine Spin-Flip diagram etched neatly at bottom rim of center label (y ~ -0.28)
    vec2 h_off = q - vec2(0.0, -0.275);
    float h_circ_l = abs(length(h_off - vec2(-0.085, 0.0)) - 0.038);
    float h_circ_r = abs(length(h_off - vec2(0.085, 0.0)) - 0.038);
    float h_bridge = sd_seg(h_off, vec2(-0.045, 0.0), vec2(0.045, 0.0));
    float h_tick = sd_seg(h_off, vec2(0.0, -0.048), vec2(0.0, -0.024));
    float h_glyph = 1.0 - smoothstep(0.002, 0.007, min(min(h_circ_l, h_circ_r), min(h_bridge, h_tick)));
    hub_col = mix(hub_col, accent * 0.85, h_glyph * 0.55);

    // Machined gold inner clamping bezel ring around center label
    vec3 collar_gold = mix(copper_tint, gold_bright, 0.52 + 0.40 * lobe_main);
    collar_gold += starlight * lobe_sharp * 0.30;

    lay(o, hub_col, hub_mask * 0.99 * fade_in);
    lay(o, collar_gold, hub_collar * 0.98 * fade_in);

    // 6. Progress arc machined into the center gold bezel channel
    float prog = progress_arc(q, 0.398, 0.015);
    vec3 prog_col = mix(vec3(1.0, 0.96, 0.82), starlight, 0.35);
    lay(o, prog_col, prog * fade_in);
    o.rgb += mix(accent, starlight, 0.40) * prog * 0.58 * open_fade * outer_fade;

    // Subtle deep-space starlight sheen flare off rim fading smoothly before r = 1.65
    float star_glint = exp(-sq((qr - disc_r) / 0.05)) * pow(max(abs(cos(aniso_a)), 0.0), 12.0);
    o.rgb += mix(accent, starlight, 0.52) * star_glint * 0.42 * open_fade * outer_fade;

    return o;
}
