vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = mix(vec3(0.022, 0.044, 0.078), vec3(0.012, 0.022, 0.042), smoothstep(0.0, 1.55, r));
    // Subtle holodeck calibration grid so backdrop refraction is unmistakable in preview
    vec2 g = abs(fract(p * 6.5) - 0.5);
    float grid = 1.0 - smoothstep(0.012, 0.042, min(g.x, g.y));
    float sub_g = 1.0 - smoothstep(0.01, 0.035, min(abs(fract(p.x * 26.0) - 0.5), abs(fract(p.y * 26.0) - 0.5)));
    float rings = 1.0 - smoothstep(0.01, 0.035, abs(fract(r * 3.0) - 0.5));
    col += vec3(0.03, 0.14, 0.22) * grid * 0.42;
    col += vec3(0.015, 0.06, 0.10) * sub_g * 0.18;
    col += vec3(0.02, 0.10, 0.18) * rings * 0.24 * (1.0 - smoothstep(0.4, 1.8, r));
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

// Flat-top hexagonal shield lattice: xy = local coords, z = edge distance, w = cell hash
vec4 hex_shield(vec2 p) {
    vec2 s = vec2(1.0, 1.7320508);
    vec2 h = s * 0.5;
    vec2 a = mod(p, s) - h;
    vec2 b = mod(p - h, s) - h;
    vec2 gv = dot(a, a) < dot(b, b) ? a : b;
    vec2 id = p - gv;
    vec2 ap = abs(gv);
    float edge_d = 0.5 - max(dot(ap, normalize(s)), ap.x);
    float cid = hash(floor(id * 2.0 + 0.5));
    return vec4(gv, edge_d, cid);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float open_fade = clamp(open, 0.0, 1.0);
    float fade_in = smoothstep(0.0, 0.22, open);
    float outer_fade = 1.0 - smoothstep(1.36, 1.64, r);
    float t_flow = time * speed;

    float sc = mix(0.42, 1.0, open);
    vec2 q = p / max(sc, 0.001);
    float qr = length(q);
    float ang = safe_ang(q);

    Slice s = slice_at(p, (1.0 - open) * 0.3491);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float taper = 1.0 - u * u;

    // 1. Open Floating Hard-Light Shield Plate Geometry (detached floating beveled plates per slice!)
    // Real open-air gap between adjacent plates and between center projector and plates
    float div_arc = max(0.5 * s.width - abs(s.angle), 0.0) * max(qr, 0.42);
    float gap_half = 0.024;

    // Faceted hexagonal chevron crown at outer edge of each floating shield plate
    float chevron = 0.048 * (1.0 - smoothstep(0.0, 0.85, u)) - 0.016 * smoothstep(0.68, 0.96, u);
    float hover_slide = 0.056 * h_pop * taper;
    float plate_outer = 1.005 + chevron + hover_slide;
    float plate_inner = 0.468 + 0.018 * h_pop * taper;

    // Chamfered corner cut on each floating shield plate (clean signed distance)
    float d_out = qr - plate_outer;
    float d_in = plate_inner - qr;
    float d_side = gap_half - div_arc;
    // Bevel the 4 corners of the floating plate by blending max with chamfer plane
    float d_box = max(max(d_out, d_in), d_side);
    float corner_chamfer = max(d_out + d_side, d_in + d_side) * 0.70710678 + 0.022;
    float d_plate = max(d_box, corner_chamfer);
    float plate_mask = cover(d_plate);

    // Detached outer floating telemetry chevron bracket orbiting outside each shield plate
    float brk_r = plate_outer + 0.055;
    float d_brk_r = abs(qr - brk_r) - 0.009;
    float d_brk_a = (u - 0.42) * max(qr, 0.5);
    float d_bracket = max(d_brk_r, d_brk_a);
    float bracket_mask = cover(d_bracket);

    // 2. Hard-light Hexagonal Matrix & Refractive Backdrop Bending (strictly 2 backdrop calls, zero in loops!)
    vec4 hx = hex_shield(q * hex_density);
    float hex_edge = hx.z;
    float hex_id = hx.w;
    float hex_line = 1.0 - smoothstep(0.024, 0.072, hex_edge);

    // Prism deflection normal derived from hex facets + radial shield curvature
    vec2 rad_v = q / max(qr, 0.0001);
    vec2 bend_vec = (rad_v * 0.045 + hx.xy * 0.075) * refract_amt * (0.75 + 0.45 * h);
    vec3 bg_bend = backdrop(p + bend_vec, 0.055);
    // Subtle chromatic edge dispersion sample near shield borders
    vec3 bg_edge = backdrop(p - bend_vec * 0.65, 0.025);

    // Soft dark ambient optical halo behind floating plates so they stand out cleanly on #ffffff desktops
    float plate_shadow = 1.0 - smoothstep(-0.01, 0.09, d_plate);
    lay(o, vec3(0.01, 0.024, 0.045), plate_shadow * (desktop ? 0.56 : 0.34) * fade_in * outer_fade);

    // 3. Hard-Light Holographic Energy Tethers bridging the open air gaps (emitter -> plates)
    float tether_ray = exp(-sq((abs(s.angle) * max(qr, 0.35)) / 0.0085)) * smoothstep(0.39, 0.42, qr) * (1.0 - smoothstep(plate_inner - 0.01, plate_inner + 0.02, qr));
    float ring_tether = exp(-sq((qr - 0.73) / 0.007)) * smoothstep(0.0, 0.032, d_side + 0.02) * (1.0 - plate_mask);
    o.rgb += mix(shield_tint, accent, 0.65) * (tether_ray * (0.45 + 0.75 * h) + ring_tether * 0.36) * open_fade * outer_fade;

    // 4. Sweeping Volumetric Holographic Scan-Beam & Edge Energy Trace
    float beam_wave = 0.0;
    float beam_line = 0.0;
    if (scan_beam) {
        // Periodic diagonal scan plane sweeping smoothly across the matrix
        float scan_pos = mod(t_flow * 0.62, 2.8) - 1.4;
        float scan_d = abs((q.y * 0.85 - q.x * 0.52) - scan_pos);
        beam_wave = exp(-sq(scan_d / 0.14));
        beam_line = exp(-sq(scan_d / 0.022));
    }
    // Mouse proximity energy ripple across hexagonal cells
    float mouse_ripple = 0.0;
    if (mouse_on > 0.5) {
        float md = length(q - mouse);
        mouse_ripple = exp(-sq(md / 0.28)) * (0.65 + 0.35 * sin(md * 26.0 - t_flow * 4.5));
    }

    // Perimeter scan-beam trace hugging every detached floating shield plate edge
    float edge_band = exp(-sq(max(-d_plate, 0.0) / 0.024));
    float edge_razor = 1.0 - smoothstep(0.002, 0.014, abs(d_plate + 0.008));
    float edge_pulse = 0.72 + 0.28 * sin(ang * 6.0 - t_flow * 3.2 + qr * 10.0);

    // 5. Dark Polarized Optical Text-Backing Core inside each floating shield plate
    // Keeps unpicked cyan-white text (#e6fbff) > 13:1 readable over BOTH #000000 and #ffffff desktops
    // while letting bent backdrop() refract visibly through the crystalline hexagonal borders!
    float label_zone = exp(-sq((qr - 0.73) / 0.155)) * (1.0 - smoothstep(0.55, 0.94, u));
    float crystal_rim = smoothstep(-0.12, -0.005, d_plate);

    // Chromatic glass refraction tint blended with dark polarized backing
    vec3 refr_glass = vec3(bg_bend.r * 0.82, bg_bend.g * 0.96, bg_edge.b * 1.15);
    vec3 dark_core = vec3(0.020, 0.052, 0.095);
    // Border shows richer backdrop refraction; label lozenge is crisp deep smoked optical slate
    float tint_mix = clamp(0.68 + 0.24 * label_zone - 0.22 * crystal_rim, 0.42, 0.93);
    vec3 unpicked_plate = mix(refr_glass * 0.58 + shield_tint * 0.16, dark_core, tint_mix);

    // Hexagonal lattice energizes subtly near edges, scan-beam, and mouse proximity
    float cell_shimmer = 0.55 + 0.45 * sin(t_flow * 2.1 + hex_id * TAU);
    float hex_vis = hex_line * (0.28 + 0.52 * crystal_rim + 0.58 * beam_wave + 0.55 * mouse_ripple) * (1.0 - 0.55 * label_zone);
    vec3 hex_col = mix(shield_tint, accent, 0.62 + 0.35 * cell_shimmer);
    hex_col = mix(hex_col, overdrive, beam_line * 0.48);
    unpicked_plate += hex_col * hex_vis * 0.72;
    unpicked_plate += mix(shield_tint, accent, 0.70) * edge_band * (0.42 + 0.25 * edge_pulse);
    unpicked_plate = mix(unpicked_plate, mix(accent, vec3(0.92, 0.99, 1.0), 0.55), edge_razor * 0.85);

    // 6. Picked Plate: Solidified Hyper-Luminous Hard-Light Overdrive!
    // Bright solid cyan-white hard-light energy face ensures >13:1 contrast for dark navy text_picked (#04121c)
    vec3 picked_plate = mix(accent, vec3(0.90, 0.99, 1.0), 0.40 + 0.28 * label_zone + 0.18 * edge_band);
    picked_plate = mix(picked_plate, refr_glass * 0.35 + accent * 0.88, 0.16 * crystal_rim);
    picked_plate = mix(picked_plate, mix(accent, overdrive, 0.38), hex_line * (0.35 - 0.22 * label_zone));
    picked_plate = mix(picked_plate, vec3(1.0, 0.99, 0.96), edge_razor * 0.92);

    vec3 final_plate = mix(unpicked_plate, picked_plate, h);
    // High opacity on label lozenge (0.94) so white desktop never bleeds through behind text; translucent crystal lip (0.82)
    float plate_alpha = mix(0.84, 0.95, clamp(label_zone + 0.65 * h, 0.0, 1.0));
    lay(o, final_plate, plate_mask * plate_alpha * fade_in);

    // Render outer floating chevron brackets
    vec3 brk_col = mix(mix(shield_tint, accent, 0.72), mix(overdrive, vec3(1.0, 0.97, 0.88), 0.45), h);
    lay(o, brk_col, bracket_mask * 0.92 * fade_in);

    // Additive hard-light edge scan glow + bracket bloom
    float edge_glow = (edge_razor * (0.48 + 0.55 * h) + beam_line * plate_mask * 0.35 + bracket_mask * (0.32 + 0.55 * h));
    o.rgb += mix(accent, overdrive, 0.25 * beam_line + 0.35 * h * bracket_mask) * edge_glow * 0.62 * open_fade * outer_fade;

    // 7. Center Holographic Projector Core & Anamorphic Lens Flare (0.0..0.41, ZERO s.id!)
    float proj_r = 0.404;
    float proj_mask = cover(qr - proj_r);
    float ring_bevel = exp(-sq((qr - 0.386) / 0.016));
    float inner_hex = 1.0 - smoothstep(0.025, 0.075, hex_shield(q * 8.5).z);

    // Segmented projector emitter aperture blades around r = 0.36..0.41
    float blade_wave = 0.5 + 0.5 * cos(ang * 12.0 + t_flow * 0.45);
    float aperture_zone = smoothstep(0.32, 0.37, qr);

    // Smoked dark sapphire optical projector backing guarantees >15:1 contrast for text_center (#e8fcff)
    vec3 proj_col = mix(vec3(0.016, 0.038, 0.072), vec3(0.032, 0.082, 0.145), smoothstep(0.0, proj_r, qr) * 0.65);
    proj_col += mix(shield_tint, accent, 0.5) * inner_hex * 0.10 * smoothstep(0.16, 0.36, qr);
    proj_col += mix(shield_tint, accent, 0.75) * aperture_zone * blade_wave * 0.32;
    proj_col = mix(proj_col, mix(accent, vec3(0.92, 0.99, 1.0), 0.55), ring_bevel * 0.82);

    lay(o, proj_col, proj_mask * 0.97 * fade_in);

    // Anamorphic horizontal projector flare streak sweeping across the emitter bezel (not washing out center text!)
    float flare_rot = mouse_on > 0.5 ? clamp(mouse.y * 0.25, -0.35, 0.35) : 0.0;
    vec2 fq = rot2(flare_rot) * q;
    float anamorph = exp(-sq(fq.y / 0.022)) * exp(-sq((abs(fq.x) - 0.41) / 0.26)) * smoothstep(0.30, 0.40, qr);
    float emitter_halo = exp(-sq((qr - 0.405) / 0.030));
    o.rgb += mix(shield_tint, accent, 0.72) * (anamorph * 0.52 + emitter_halo * 0.42) * open_fade * outer_fade;

    // 8. Progress arc: Holographic charge conduit orbiting the projector lens
    float prog = progress_arc(q, 0.426, 0.015);
    vec3 prog_col = mix(accent, vec3(0.94, 0.99, 1.0), 0.50);
    lay(o, prog_col, prog * fade_in);
    o.rgb += mix(accent, overdrive, 0.22) * prog * 0.65 * open_fade * outer_fade;

    // Outer hard-light diffraction halo fading smoothly before r = 1.65
    float outer_aura = exp(-sq((qr - (plate_outer + 0.06)) / 0.085)) * (0.15 + 0.40 * h * taper);
    o.rgb += mix(shield_tint, accent, 0.68) * outer_aura * 0.45 * open_fade * outer_fade;

    return o;
}
