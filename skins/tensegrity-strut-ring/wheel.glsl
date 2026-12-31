float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 1e-6) ? 1.0 : x);
}

// Signed projection onto line segment a->b: returns vec3(dist, signed_perp, t_along)
vec3 seg_frame(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float ba2 = max(dot(ba, ba), 1e-6);
    float t = clamp(dot(pa, ba) / ba2, 0.0, 1.0);
    vec2 diff = pa - ba * t;
    float d = length(diff);
    vec2 nrm = vec2(-ba.y, ba.x) / sqrt(ba2);
    float sp = dot(diff, nrm);
    return vec3(d, sp, t);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.067, 0.086, 0.114);
    vec3 lift = vec3(0.105, 0.132, 0.172);
    float vig = 1.0 - smoothstep(0.12, 1.55, r);
    // Crisp subtle architectural drafting hairlines
    vec2 g = abs(fract(p * 4.0 + 0.5) - 0.5);
    float grid = 1.0 - smoothstep(0.0, 0.018, min(g.x, g.y));
    vec3 col = mix(base, lift, vig * 0.55);
    col += vec3(0.020, 0.028, 0.038) * grid * (0.30 + 0.45 * vig);
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68 || open <= 0.0001) {
        return o;
    }

    float appear = smoothstep(0.0, 0.14, open);
    float open_c = clamp(open, 0.0, 1.0);
    float op_scale = mix(0.38, 1.0, open_c) + max(open - 1.0, 0.0) * 0.05;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.3927, twist = 0.0
    float turn = (1.0 - open) * 0.3927;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);

    float t = time * speed;
    float px = max(1.0 / max(radius, 1.0), 0.0022);
    float fade_out = 1.0 - smoothstep(1.38, 1.65, raw_r);

    // Directional studio light subtly responsive to mouse
    vec2 lraw = vec2(-0.54, 0.84) + mouse * mouse_on * 0.32;
    vec2 ldir = lraw / max(length(lraw), 0.0001);

    // Count-adaptive tensegrity structure: use 4 struts for 2-slice symmetry, else exact count
    float n_nodes = (count < 2.5) ? 4.0 : count;
    float step_a = TAU / n_nodes;
    float chiral = clamp(step_a * 0.62, 0.36, 0.92);
    float r_in = 0.432;
    float r_out = 0.968;
    float strut_r = 0.022;

    float min_strut_d = 10.0;
    float best_strut_sp = 0.0;
    float best_strut_t = 0.5;
    float best_strut_h = 0.0;
    float min_node_d = 10.0;

    float min_cable_d = 10.0;
    float best_cable_h = 0.0;
    float cable_pulse = 0.0;

    // Evaluate all chiral compression struts and taut tension cables continuously
    for (int i = 0; i < 12; i++) {
        float fi = float(i);
        if (fi >= n_nodes) {
            break;
        }
        float a0 = fi * step_a + turn + 0.5 * step_a;
        float a1 = a0 + step_a;
        float ao0 = a0 + chiral;
        float ao1 = a1 + chiral;

        vec2 pi0 = vec2(sin(a0), cos(a0)) * r_in;
        vec2 pi1 = vec2(sin(a1), cos(a1)) * r_in;
        vec2 po0 = vec2(sin(ao0), cos(ao0)) * r_out;
        vec2 po1 = vec2(sin(ao1), cos(ao1)) * r_out;

        float hi0 = clamp(slice_at(pi0, turn).heat, 0.0, 1.0);
        float hi1 = clamp(slice_at(po0, turn).heat, 0.0, 1.0);
        float h_link = max(hi0, hi1);

        // Compression strut from inner node pi0 to chiral outer node po0
        vec3 sf = seg_frame(q, pi0, po0);
        if (sf.x < min_strut_d) {
            min_strut_d = sf.x;
            best_strut_sp = sf.y;
            best_strut_t = sf.z;
            best_strut_h = h_link;
        }
        min_node_d = min(min_node_d, min(length(q - pi0), length(q - po0)));

        if (show_cables) {
            // Outer tension ring chord, inner tension chord, and cross-bracing tension wire
            vec3 c_out = seg_frame(q, po0, po1);
            vec3 c_in = seg_frame(q, pi0, pi1);
            vec3 c_diag = seg_frame(q, po0, pi1);

            float d_c = c_out.x;
            float t_c = c_out.z;
            if (c_in.x < d_c) {
                d_c = c_in.x;
                t_c = c_in.z;
            }
            if (c_diag.x < d_c) {
                d_c = c_diag.x;
                t_c = c_diag.z;
            }
            if (d_c < min_cable_d) {
                min_cable_d = d_c;
                best_cable_h = h_link;
                cable_pulse = 0.5 + 0.5 * sin(t_c * 6.2831853 - t * 2.4 + fi * 0.8);
            }
        }
    }

    // Floating dark slate plate SDF (real open negative-space bays around every plate!)
    float u_sl = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float bay_taper = smoothstep(0.0, 0.22, 1.0 - u_sl);
    float gap_ang = max(0.056, s.width * 0.125);
    float half_span = max(0.5 * s.width - gap_ang, 0.115);
    float r_mid = 0.708;
    float half_rad = 0.138 + 0.008 * h;
    float plate_ang = half_span + 0.005 * h;
    float cr = 0.032;
    vec2 box_p = vec2((abs(s.angle) - plate_ang) * safe_r + cr, abs(r - r_mid) - half_rad + cr);
    float d_plate = length(max(box_p, vec2(0.0))) + min(max(box_p.x, box_p.y), 0.0) - cr;

    // 1. Soft localized drop shadows ONLY under solid hub, struts, and slate plates (open bays stay crystal-clear!)
    float d_hub_sh = length(q - vec2(0.014, -0.022)) - 0.405;
    float sh_hub = (1.0 - smoothstep(-0.02, 0.11, d_hub_sh)) * 0.42;
    float sh_plate = (1.0 - smoothstep(-0.01, 0.068 + 0.014 * h * bay_taper, d_plate)) * (0.38 + 0.10 * h) * bay_taper;
    float sh_strut = (1.0 - smoothstep(strut_r * 0.6, strut_r + 0.055, min_strut_d)) * 0.28;
    float sh_all = clamp(max(max(sh_hub, sh_plate), sh_strut), 0.0, 0.50) * fade_out * appear;
    lay(o, vec3(0.015, 0.022, 0.032), sh_all);

    // 2. Taut luminous hairline tension cables (behind struts and plates)
    if (show_cables) {
        float cw = max(0.0044, px * 1.15);
        float c_cov = 1.0 - smoothstep(cw * 0.45, cw * 1.45, min_cable_d);
        float c_aura = exp(-sq(min_cable_d / 0.020)) * (0.20 + 0.58 * best_cable_h) * cable_glow;
        float mouse_prox = exp(-sq(length(q - mouse) / 0.36)) * mouse_on;
        vec3 cable_base = mix(strut_col * 0.88, accent, 0.38 + 0.52 * best_cable_h);
        vec3 cable_hi = mix(cable_base, vec3(0.92, 0.98, 1.0), 0.35 * best_cable_h + 0.22 * mouse_prox);
        lay(o, cable_hi, c_cov * (0.76 + 0.22 * best_cable_h) * appear);
        o.rgb += accent * c_aura * (0.24 + 0.24 * cable_pulse + 0.22 * mouse_prox) * fade_out * appear;
    }

    // 3. Matte-titanium cylindrical compression struts & machined end clevises
    float d_strut_sdf = min_strut_d - strut_r;
    float strut_cov = cover(d_strut_sdf * op_scale);
    if (strut_cov > 0.001) {
        float cyl_u = clamp(best_strut_sp / max(strut_r, 0.001), -1.0, 1.0);
        float cyl_z = sqrt(max(1.0 - cyl_u * cyl_u, 0.0));
        float spec_shift = (mouse.x * 0.24 - mouse.y * 0.16) * mouse_on;
        float spec_u = cyl_u - (0.30 + spec_shift);
        float ridge = exp(-sq(spec_u / 0.26)) * strut_sheen;
        float shade = 0.46 + 0.52 * cyl_z + 0.24 * max(-cyl_u, 0.0);

        // Subtle brushed titanium length grain + machined dark ferrule end caps
        float brushed = noise(vec2(best_strut_t * 36.0, cyl_u * 6.0)) * 0.06;
        float ferrule = 1.0 - smoothstep(0.055, 0.082, min(best_strut_t, 1.0 - best_strut_t));
        vec3 ti_base = mix(strut_col, strut_col * 0.48, ferrule * 0.78);
        vec3 ti_col = ti_base * (shade + brushed) + vec3(0.92, 0.96, 1.0) * ridge * 0.36;
        // Subtle cyan reflection along strut when connected slice is active
        ti_col = mix(ti_col, mix(ti_col, accent, 0.45), best_strut_h * (0.18 + 0.25 * ferrule));
        lay(o, ti_col, strut_cov * appear);
    }

    // Precision clevis pin joints at inner & outer tensegrity anchor nodes
    float d_pin = min_node_d - 0.030;
    float pin_cov = cover(d_pin * op_scale);
    if (pin_cov > 0.001) {
        float pin_ring = 1.0 - smoothstep(0.012, 0.019, min_node_d);
        vec3 pin_col = mix(strut_col * 0.72, vec3(0.90, 0.95, 1.0), 0.28 + 0.30 * max(dot(dir, ldir), 0.0));
        pin_col = mix(pin_col, mix(slate_col, accent, 0.45), pin_ring * 0.72);
        lay(o, pin_col, pin_cov * appear);
    }

    // 4. Clean suspended architectural dark slate slice plates (calm unobstructed label bed!)
    float plate_cov = cover(d_plate * op_scale);
    if (plate_cov > 0.001) {
        float key_l = dot(dir, ldir);
        float slate_grain = (noise(q * 34.0) - 0.5) * 0.035;
        vec3 bed_unpicked = slate_col * (0.94 + 0.12 * (0.5 + 0.5 * key_l) + slate_grain);
        vec3 bed_picked = mix(slate_col * vec3(1.12, 1.48, 1.88), accent * 0.30, 0.34);
        vec3 scol = mix(bed_unpicked, bed_picked, h);

        // Soft inner depth shading keeping center label bed crisp and calm
        float inner_pad = smoothstep(0.0, 0.035, -d_plate);
        scol *= 0.88 + 0.14 * inner_pad;

        // Crisp 1px titanium edge chamfer + luminous cyan rim on picked plate
        float rim_m = 1.0 - smoothstep(0.0015, 0.0115, abs(d_plate + 0.004));
        vec3 rim_c = mix(strut_col * (0.62 + 0.36 * max(key_l, 0.0)), mix(accent, vec3(0.90, 0.98, 1.0), 0.32), h);
        scol = mix(scol, rim_c, rim_m * (0.72 + 0.28 * h));

        // Micro titanium clevis corner pins anchoring each slate plate
        float pin_r0 = r_mid - half_rad + 0.026;
        float pin_r1 = r_mid + half_rad - 0.026;
        float pin_ang = max(plate_ang - 0.042, 0.02);
        vec2 dp0 = vec2((abs(s.angle) - pin_ang) * r_mid, r - pin_r0);
        vec2 dp1 = vec2((abs(s.angle) - pin_ang) * r_mid, r - pin_r1);
        float rivet_m = cover((min(length(dp0), length(dp1)) - 0.010) * op_scale);
        scol = mix(scol, mix(strut_col, accent, h * 0.65), rivet_m * 0.82);

        lay(o, scol, plate_cov * appear);
    }

    // Subtle crisp outer rim glow strictly hugging the picked slate plate (tapered to 0 across open bay)
    float plate_halo = exp(-sq(max(d_plate, 0.0) / 0.022)) * smoothstep(-0.005, 0.005, d_plate);
    o.rgb += accent * plate_halo * h * bay_taper * 0.30 * cable_glow * fade_out * appear;

    // 5. Solid dark matte-slate & machined titanium center hub (0.0 .. 0.406)
    float d_hub = r - 0.406;
    float hub_cov = cover(d_hub * op_scale);
    if (hub_cov > 0.001) {
        float key_l = dot(dir, ldir);
        vec3 hub_col = slate_col * 0.82 * (0.94 + 0.10 * smoothstep(0.0, 0.36, r));
        // Machined titanium outer collar (r = 0.376 .. 0.406)
        float collar_m = smoothstep(0.372, 0.379, r);
        float u_c = clamp((r - 0.376) / 0.030, 0.0, 1.0);
        vec3 collar_col = strut_col * (0.58 + 0.46 * sin(u_c * 3.14159265) * (0.72 + 0.36 * key_l));
        float groove = 1.0 - smoothstep(0.0, 0.006, abs(r - 0.375));
        hub_col = mix(hub_col, slate_col * 0.32, groove * 0.78);
        hub_col = mix(hub_col, collar_col, collar_m);
        lay(o, hub_col, hub_cov * appear);
    }

    // 6. Integrated luminous progress arc along the titanium hub collar
    float pa = progress_arc(q, 0.391, 0.015);
    if (pa > 0.001) {
        lay(o, mix(accent, vec3(0.92, 0.99, 1.0), 0.30), pa * appear);
    }

    return o;
}
