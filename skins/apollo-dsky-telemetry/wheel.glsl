vec3 ground(vec2 p) {
    float r = length(p);
    // Matte NASA Command Module instrument bulkhead in charcoal-olive slate
    vec3 col = mix(vec3(0.034, 0.044, 0.042), vec3(0.020, 0.026, 0.025), smoothstep(0.0, 1.55, r));
    float stipple = noise(p * 34.0) * 0.55 + noise(p * 12.0 + vec2(3.1, -2.4)) * 0.45;
    col += vec3(0.010, 0.014, 0.013) * (stipple - 0.45);
    vec2 g = abs(fract(p * 5.0) - 0.5);
    float seam = 1.0 - smoothstep(0.006, 0.020, min(g.x, g.y));
    col = mix(col, vec3(0.012, 0.016, 0.015), seam * 0.35);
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

// Chamfered regular octagon SDF for machined aerospace DSKY instrument bezel
float sd_chamfer_oct(vec2 p, float rad, float corner) {
    vec2 a = abs(p);
    float d_sq = max(a.x, a.y) - rad;
    float d_diag = (a.x + a.y) * 0.70710678 - (rad * 1.035);
    float d_base = max(d_sq, d_diag);
    return d_base - corner;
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

    float sc = mix(0.46, 1.0, open);
    vec2 q = p / max(sc, 0.001);
    float qr = length(q);
    float ang = safe_ang(q);

    Slice s = slice_at(p, (1.0 - open) * 0.2618);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float taper = 1.0 - u * u;

    // Overhead Apollo cockpit directional light + subtle mouse gleam
    vec3 ldir = normalize(vec3(-0.36, 0.64, 0.72));
    if (mouse_on > 0.5) {
        ldir = normalize(vec3(clamp(mouse.x * 0.9, -0.9, 0.9), clamp(mouse.y * 0.9, -0.9, 0.9), 0.85));
    }

    // 1. Chamfered Aerospace Titanium Octagonal Bezel + 4 Recessed Corner Mounting Bosses
    float d_bezel = sd_chamfer_oct(q, 1.03, 0.032);
    // 4 machined mounting lug ears at 45-degree diagonals
    vec2 q_abs = abs(q);
    vec2 lug_p = q_abs - vec2(0.755, 0.755);
    float d_lug = length(lug_p) - 0.118;
    float d_housing = min(d_bezel, d_lug);
    float housing_mask = cover(d_housing);

    // Grounded cockpit shadow beneath the titanium chassis (crisp on white & black desktops)
    float chassis_sh = 1.0 - smoothstep(-0.01, 0.13, d_housing);
    lay(o, vec3(0.01, 0.014, 0.014), chassis_sh * (desktop ? 0.66 : 0.46) * fade_in * outer_fade);

    // Machined brushed titanium bezel surface with 45-degree milled bevel chamfers
    float well_r = 0.952;
    float d_well = qr - well_r;
    float bezel_mask = housing_mask * (1.0 - cover(d_well));
    if (bezel_mask > 0.001) {
        // Compute chamfer normal from outer bezel edge and inner circular instrument recess
        float outer_slope = smoothstep(-0.065, -0.004, d_housing);
        float inner_slope = 1.0 - smoothstep(0.0, 0.048, d_well);
        vec2 rad_v = q / max(qr, 0.0001);
        vec3 bn = normalize(vec3(rad_v * (outer_slope * 1.1 - inner_slope * 0.95), 0.85));
        float b_ndl = max(dot(bn, ldir), 0.0);
        vec3 b_hvec = normalize(ldir + vec3(0.0, 0.0, 1.0));
        float b_spec = pow(max(dot(bn, b_hvec), 0.0), 22.0);

        // Fine CNC lathe/mill brush texture & subtle anodized wear
        float brush = 0.92 + 0.08 * sin(q.x * 165.0 + q.y * 28.0);
        float micro_wear = noise(q * 22.0 + vec2(4.2, -3.7));
        vec3 ti_dark = titanium * 0.44;
        vec3 ti_lit = titanium * (0.88 + 0.36 * b_ndl) + vec3(0.28, 0.32, 0.34) * b_spec * (0.45 + 0.55 * bezel_wear);
        vec3 ti_col = mix(ti_dark, ti_lit, 0.40 + 0.60 * b_ndl) * brush;
        // Bright CNC milled chamfer edge gleam
        float edge_glint = smoothstep(-0.020, -0.003, d_housing) + exp(-sq((d_well - 0.012) / 0.014));
        ti_col += vec3(0.28, 0.32, 0.34) * edge_glint * (0.28 + 0.25 * bezel_wear) * (0.7 + 0.3 * micro_wear);

        // Engraved white-grey NASA vernier degree ticks around the inner titanium flange
        float tick_zone = smoothstep(well_r + 0.016, well_r + 0.024, qr) * (1.0 - smoothstep(well_r + 0.056, well_r + 0.064, qr));
        float tick_u = fract((ang + 3.14159265) / TAU * 72.0);
        float tick_line = (1.0 - smoothstep(0.08, 0.22, abs(tick_u - 0.5))) * tick_zone;
        ti_col = mix(ti_col, vec3(0.76, 0.82, 0.78), tick_line * 0.55);

        // 4 Corner Recessed Slotted Titanium Machine Screws
        float screw_r = length(lug_p);
        float bore_m = cover(screw_r - 0.068);
        float head_m = cover(screw_r - 0.052);
        // Slightly varied authentic hand-torqued screw slot angles per quadrant
        float slot_ang = 0.45 + 0.35 * sign(q.x) - 0.28 * sign(q.y);
        vec2 sp = rot2(slot_ang) * lug_p;
        float slot_m = (1.0 - smoothstep(0.004, 0.011, abs(sp.y))) * head_m;
        float screw_shade = 0.55 + 0.45 * clamp(dot(normalize(lug_p + vec2(0.0001, 0.0001)), ldir.xy), -1.0, 1.0);
        vec3 screw_col = mix(vec3(0.06, 0.07, 0.08), titanium * (1.05 * screw_shade), head_m);
        screw_col = mix(screw_col, vec3(0.04, 0.05, 0.05), slot_m * 0.92);
        ti_col = mix(ti_col, screw_col, bore_m * 0.96);

        lay(o, ti_col, bezel_mask * 0.99 * fade_in);
    }

    // 2. Recessed Matte-Black Aerospace Telemetry Instrument Well (0.415..well_r)
    float inner_r = 0.415;
    float well_mask = cover(max(d_well, inner_r - qr));

    // Tactile sector telemetry face with subtle hover mechanical detent rise (tapered to 0 at dividers)
    float sector_r_hi = well_r - 0.012 + 0.016 * h_pop * taper;
    float div_d = max(0.5 * s.width - abs(s.angle), 0.0) * max(qr, 0.35);
    float div_bar = 1.0 - smoothstep(0.006, 0.020, div_d);
    float div_edge = 1.0 - smoothstep(0.002, 0.010, abs(div_d - 0.018));

    // Recessed smoked-emerald EL readout glass window around label_radius = 0.68
    float label_band = exp(-sq((qr - 0.68) / 0.125));
    float glass_sheen = pow(max(0.5 + 0.5 * dot(normalize(q + vec2(0.0001, 0.0001)), ldir.xy), 0.0), 5.0);

    // 3. Glowing Green Electroluminescent (EL) Segmented Telemetry Bars (outer arc r = 0.81..0.92)
    float el_band = smoothstep(0.818, 0.830, qr) * (1.0 - smoothstep(0.916, 0.928, qr)) * (1.0 - smoothstep(0.74, 0.88, u));
    // Subdivide each sector's telemetry track into crisp discrete vertical EL phosphor bars
    float bar_count = clamp(floor(s.width * 11.5), 4.0, 12.0);
    float bar_pos = (s.angle / max(0.5 * s.width, 0.0001) * 0.5 + 0.5) * bar_count;
    float bar_idx = floor(bar_pos);
    float bar_frac = fract(bar_pos);
    float bar_cell = (1.0 - smoothstep(0.34, 0.44, abs(bar_frac - 0.5))) * el_band;
    // Horizontal phosphor scan-segments inside each vertical EL bar (authentic 1969 EL segmented display)
    float bar_seg_r = fract((qr - 0.82) * 38.0);
    float bar_seg = 1.0 - smoothstep(0.32, 0.44, abs(bar_seg_r - 0.5));
    // Live telemetry fill level oscillates gently per sector, surges to 100% on hovered sector
    float seed = hash(vec2(s.id * 7.3 + 1.1, bar_idx * 3.7));
    float telem_wave = 0.42 + 0.34 * sin(t_flow * 1.8 + s.id * 2.1 + bar_idx * 0.85) + 0.18 * seed;
    float telem_level = mix(clamp(telem_wave, 0.18, 0.88), 1.0, h);
    float bar_lit = step((qr - 0.82) / 0.105, telem_level) * bar_cell * bar_seg;
    float bar_unlit = bar_cell * bar_seg * (1.0 - bar_lit);

    // 4. Inner Amber Caution / Warning Annunciator Lamp Strip (r = 0.445..0.525)
    float lamp_band = smoothstep(0.445, 0.456, qr) * (1.0 - smoothstep(0.515, 0.526, qr)) * (1.0 - smoothstep(0.52, 0.72, u));
    float lamp_bevel = smoothstep(0.445, 0.466, qr) * (1.0 - smoothstep(0.505, 0.526, qr)) * (1.0 - smoothstep(0.42, 0.66, u));
    float lamp_blink = 0.82 + 0.18 * sin(t_flow * 4.5 + s.id * 1.9);

    // Unpicked Instrument Sector: Deep NASA matte charcoal-emerald well (#08120d) for >15:1 contrast with text (#dcffe8)
    vec3 unpicked_well = mix(vec3(0.024, 0.044, 0.036), vec3(0.040, 0.068, 0.056), 0.30 * glass_sheen);
    // Faint green electroluminescent CRT/EL graticule line behind text well (kept subtle for ultra readability)
    float grid_r = 1.0 - smoothstep(0.002, 0.007, abs(fract(qr * 12.0) - 0.5));
    unpicked_well += el_green * grid_r * 0.045 * (1.0 - 0.45 * label_band);

    // Paint EL phosphor bar readout (unlit dim jade segments + blazing electroluminescent green active bars)
    unpicked_well = mix(unpicked_well, vec3(0.04, 0.10, 0.07), bar_unlit * 0.85);
    vec3 el_bright = mix(el_green, vec3(0.86, 1.0, 0.90), 0.35);
    unpicked_well = mix(unpicked_well, el_bright, bar_lit * 0.94);

    // Resting Caution/Warning annunciator jewel (smoked amber-ochre acrylic lens)
    if (annunciators) {
        vec3 lamp_idle = mix(vec3(0.16, 0.09, 0.02), accent * 0.55, 0.35 + 0.35 * lamp_bevel);
        unpicked_well = mix(unpicked_well, lamp_idle, lamp_band * 0.92);
    }

    // 5. Picked Sector: Master Caution / Warning Amber Annunciator Panel IGNITES!
    // Backlit translucent NASA aerospace amber acrylic diffuser (#ffb02e..#ffe28a) -> >12:1 contrast with dark text_picked (#1a0c00)
    float bulb_spot = exp(-sq((qr - 0.68) / 0.24)) * (1.0 - 0.32 * sq(u));
    vec3 amber_hot = mix(accent, vec3(1.0, 0.93, 0.68), 0.36 * bulb_spot + 0.20 * label_band);
    vec3 amber_edge = accent * vec3(0.76, 0.52, 0.20);
    vec3 picked_well = mix(amber_edge, amber_hot, 0.52 + 0.48 * bulb_spot);
    // Subtle translucent acrylic diffuser grain & dark recessed framing around the outer EL telemetry bar slot
    picked_well *= 0.94 + 0.06 * sin(qr * 90.0);
    // Keep outer EL telemetry slot framed in dark recessed metal bezel with full-scale glowing green bars!
    float el_slot = smoothstep(0.806, 0.818, qr) * (1.0 - smoothstep(0.926, 0.938, qr)) * (1.0 - smoothstep(0.78, 0.90, u));
    picked_well = mix(picked_well, vec3(0.03, 0.05, 0.04), el_slot * 0.94);
    picked_well = mix(picked_well, el_bright, bar_lit * 0.98);
    if (annunciators) {
        vec3 warn_hot = mix(accent, vec3(1.0, 0.97, 0.82), 0.55 * lamp_blink);
        picked_well = mix(picked_well, warn_hot, lamp_band * 0.78);
    }

    vec3 face_col = mix(unpicked_well, picked_well, h);

    // Machined titanium divider ribs & recessed well inner shadow rim
    vec3 div_ti = mix(titanium * 0.45, titanium * 0.95, 0.5 + 0.5 * glass_sheen);
    face_col = mix(face_col, vec3(0.015, 0.022, 0.020), div_bar * 0.92);
    face_col = mix(face_col, div_ti, div_edge * 0.78);

    // Inner recessed bevel shadow right under the titanium bezel lip
    float well_lip_sh = smoothstep(well_r - 0.045, well_r, qr);
    face_col = mix(face_col, vec3(0.01, 0.015, 0.014), well_lip_sh * 0.75 * (1.0 - 0.45 * h));
    // Crisp amber perimeter highlight on hovered annunciator bay
    float picked_rim = (1.0 - smoothstep(0.002, 0.015, abs(qr - sector_r_hi))) * h;
    face_col = mix(face_col, vec3(1.0, 0.95, 0.78), picked_rim * 0.75);

    lay(o, face_col, well_mask * 0.99 * fade_in);

    // Additive phosphor & amber lamp bloom (kept off label_band on picked so text_picked stays razor crisp)
    float el_bloom = well_mask * bar_lit * 0.55 * el_glow;
    float warn_bloom = well_mask * (annunciators ? lamp_band * (0.14 + 0.48 * h * lamp_blink) : 0.0);
    o.rgb += el_green * el_bloom * open_fade * outer_fade;
    o.rgb += accent * warn_bloom * 0.55 * el_glow * open_fade * outer_fade;

    // 6. Central Apollo AGC COMP-ACTY Display Well & Titanium Bezel Ring (0.0..0.415, ZERO s.id!)
    float hub_r = 0.415;
    float hub_mask = cover(qr - hub_r);
    float inner_bezel = cover(abs(qr - 0.396) - 0.024);

    // Deep smoked-emerald EL screen backing keeps text_center (#d8ffe6) at >15:1 contrast over #000 and #fff
    vec3 crt_col = mix(vec3(0.018, 0.042, 0.032), vec3(0.032, 0.068, 0.052), smoothstep(0.0, 0.36, qr) * 0.55);
    // Faint aerospace crosshair reticle & glass reflection inside center well
    float cross_h = (1.0 - smoothstep(0.002, 0.006, abs(q.y))) * smoothstep(0.24, 0.35, abs(q.x));
    float cross_v = (1.0 - smoothstep(0.002, 0.006, abs(q.x))) * smoothstep(0.24, 0.35, abs(q.y));
    float ret_ring = 1.0 - smoothstep(0.002, 0.007, abs(qr - 0.342));
    crt_col += el_green * (max(cross_h, cross_v) * 0.28 + ret_ring * 0.18) * el_glow;
    crt_col += vec3(0.22, 0.35, 0.28) * pow(max(0.5 + 0.5 * dot(normalize(q + vec2(0.0001, 0.0001)), ldir.xy), 0.0), 8.0) * 0.14;

    // Machined inner titanium bezel collar around center AGC screen
    vec2 hub_v = q / max(qr, 0.0001);
    float collar_lit = 0.55 + 0.45 * max(dot(hub_v, ldir.xy), -0.4);
    vec3 collar_ti = titanium * (0.65 + 0.55 * collar_lit);

    lay(o, crt_col, hub_mask * 0.995 * fade_in);
    lay(o, collar_ti, inner_bezel * 0.99 * fade_in);

    // 7. Progress arc: Segmented Electroluminescent Green Telemetry Sweep on inner bezel
    float prog_raw = progress_arc(q, 0.396, 0.017);
    float prog_ticks = 0.72 + 0.28 * step(0.18, fract((ang + 3.14159265) / TAU * 48.0));
    float prog = prog_raw * prog_ticks;
    lay(o, el_bright, prog * fade_in);
    o.rgb += el_green * prog * 0.62 * el_glow * open_fade * outer_fade;

    // Subtle outer cockpit indicator rim glow fading cleanly before r = 1.65
    float outer_glow = exp(-sq((d_housing - 0.02) / 0.07)) * (0.14 + 0.34 * h * taper);
    o.rgb += mix(el_green, accent, h * taper) * outer_glow * 0.38 * el_glow * open_fade * outer_fade;

    return o;
}
