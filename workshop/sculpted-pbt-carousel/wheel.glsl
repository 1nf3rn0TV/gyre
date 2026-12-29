const float OPEN_TURN = 0.3142;

float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? 0.00001 : x);
}

// Count-adaptive rounded annular sector SDF (exact rounded corners for count 2..12)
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

float pbt_grain(vec2 p) {
    float g1 = noise(p * 128.0) - 0.5;
    float g2 = noise(p * 252.0 + vec2(11.7, 23.4)) - 0.5;
    return g1 * 0.58 + g2 * 0.42;
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Matte charcoal woven deskmat texture with soft overhead studio light
    float weave = (noise(p * 95.0) - 0.5) * 0.018 + (noise(p * 210.0) - 0.5) * 0.012;
    float spot = exp(-sq(r * 0.72));
    vec3 col = mix(vec3(0.068, 0.074, 0.088), vec3(0.118, 0.126, 0.145), spot) + vec3(weave);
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

    float inv_scale = 1.0 / max(mix(0.84, 1.0, clamp(open, 0.0, 1.0)), 0.01);
    vec2 q = p * inv_scale;
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(q, turn);
    float half_w = max(0.5 * s.width, 0.001);
    float h = clamp(s.heat, 0.0, 1.0);
    float div_ang = max(half_w - abs(s.angle), 0.0);
    float d_div = rq * sin(div_ang);
    // Exact metric gap taper: 0.0 at divider ray (zero seam), 1.0 right along all 4 keycap skirts!
    float gap_taper = smoothstep(0.0, 0.011, d_div);
    float led_pulse = 0.94 + 0.06 * sin(time * 2.8 * speed);

    // Local polar orthonormal basis: e_r outward, e_cw clockwise (direction of +s.angle)
    vec2 e_r = q / max(rq, 0.0001);
    vec2 e_cw = vec2(e_r.y, -e_r.x);

    // Crisp studio top-left key light (gently responsive to mouse)
    vec3 key_base = normalize(vec3(-0.46, 0.62, 0.64));
    vec2 m_shift = clamp(mouse, vec2(-1.0), vec2(1.0)) * 0.18 * mouse_on;
    vec3 L = normalize(vec3(key_base.xy + m_shift, key_base.z));

    // Continuous switch-plate LED bounce across dividers (for seamless under-switch bleed)
    float plate_led = 0.0;
    float slice_step = TAU / max(count, 2.0);
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float hi = clamp(heat(float(i)), 0.0, 1.0);
        if (hi > 0.005) {
            float sa = float(i) * slice_step + turn;
            vec2 cap_c = vec2(sin(sa), cos(sa)) * 0.685;
            plate_led += hi * exp(-sq(length(q - cap_c) * 3.1));
        }
    }

    float matte_tex = pbt_grain(q);

    vec4 o = vec4(0.0);

    // 1. Crisp studio top-down drop shadow beneath CNC anodized aluminum chassis
    float chassis_r = 1.012;
    float sh_d = length(q - vec2(0.018, -0.028));
    float sh_soft = (1.0 - smoothstep(chassis_r - 0.02, chassis_r + 0.15, sh_d)) * 0.34 * fade_out;
    float sh_ao = (1.0 - smoothstep(chassis_r - 0.01, chassis_r + 0.032, sh_d)) * 0.28 * fade_out;
    lay(o, vec3(0.02, 0.024, 0.030), (sh_soft + sh_ao) * appear);

    // 2. CNC-machined matte dark-anodized aluminum switch plate & chamfered outer bezel
    float chassis_cov = cover(rq - chassis_r);
    if (chassis_cov > 0.001) {
        float bevel = smoothstep(0.958, chassis_r, rq);
        float rim_lit = dot(e_r, L.xy) * 0.5 + 0.5;
        vec3 pcol = plate_col + vec3(matte_tex * 0.016);
        // Subtle bead-blasted outer anodized aluminum chamfer
        vec3 chamfer_col = mix(plate_col * 0.85, plate_col * 1.55 + vec3(0.08), rim_lit);
        pcol = mix(pcol, chamfer_col, bevel * 0.85);
        // Recessed switch-well floor inside r = 0.41..0.955
        float well_step = 1.0 - smoothstep(0.946, 0.960, rq);
        pcol = mix(pcol, plate_col * 0.68, well_step * 0.65);
        // Crisp machined inner bevel highlight at r = 0.956
        float inner_chamfer = 1.0 - smoothstep(0.0, 1.5 * px, abs(rq - 0.956));
        pcol += vec3(0.16, 0.18, 0.21) * inner_chamfer * (0.35 + 0.65 * (1.0 - rim_lit));
        // Soft continuous under-switch LED reflection across anodized switch plate
        pcol += accent * plate_led * 0.22 * led_glow * well_step;
        lay(o, clamp(pcol, 0.0, 1.0), chassis_cov * appear);
    }

    // 3. Sculpted Double-Shot Matte PBT Keycap Geometry (depresses smoothly on pick!)
    float depress = h * 0.016;
    float base_in = 0.440 + depress * 0.55;
    float base_out = 0.934 - depress * 0.55;
    // Adapt gap smoothly for 2..12 keys so caps never collide or collapse
    float base_gap = clamp(0.022 + depress * 0.35, 0.016, 0.032);
    float d_base = sd_sector_tile(rq, s.angle, half_w, base_in, base_out, base_gap, 0.044);

    // Top-down directional studio shadow cast by keycap onto anodized switch plate
    // Tightens & shrinks cleanly as the keycap depresses downward into the switch!
    vec2 sh_vec = vec2(0.015, -0.022) * mix(1.0, 0.26, h);
    // Project shift cleanly into local slice polar coordinates (no cross-slice seam!)
    float dr_sh = dot(-sh_vec, e_r);
    float da_sh = dot(-sh_vec, e_cw) / max(rq, 0.30);
    float d_cap_sh = sd_sector_tile(rq + dr_sh, s.angle + da_sh, half_w, base_in, base_out, base_gap, 0.044);
    float sh_blur = mix(0.026, 0.010, h);
    float cap_sh_mask = (1.0 - smoothstep(-0.004, sh_blur, d_cap_sh)) *
        smoothstep(-0.002, 0.008, d_base) * smoothstep(0.415, 0.435, rq) * (1.0 - smoothstep(0.945, 0.960, rq));
    lay(o, vec3(0.015, 0.018, 0.024), cap_sh_mask * mix(0.62, 0.36, h) * gap_taper * appear);

    // Vibrant per-switch under-keycap LED rim lighting up uniformly around depressed keycap perimeter!
    if (h > 0.003 && led_glow > 0.001) {
        float led_rim = exp(-sq(max(d_base, 0.0) * 44.0)) * smoothstep(-0.006, 0.004, d_base);
        float led_tight = (1.0 - smoothstep(0.0, 0.015, max(d_base, 0.0))) * smoothstep(-0.003, 0.003, d_base);
        float led_mask = (led_rim * 0.72 + led_tight * 0.88) * gap_taper *
            smoothstep(0.418, 0.432, rq) * (1.0 - smoothstep(0.945, 0.956, rq));
        vec3 led_hot = mix(accent, vec3(1.0, 0.96, 0.90), 0.32 * led_tight);
        lay(o, led_hot, clamp(led_mask * h * 0.84 * led_glow * led_pulse, 0.0, 0.94) * appear);
        o.rgb += accent * led_rim * h * 0.48 * led_glow * led_pulse * gap_taper * appear * fade_out;
    }

    // Keycap body rendering (tapered sidewalls + sculpted spherical concave dish)
    float cap_cov = cover(d_base);
    if (cap_cov > 0.001) {
        // Compute top-face plateau SDF inside base footprint
        float top_in = base_in + 0.044;
        float top_out = base_out - 0.048;
        float max_gap_inset = max(0.012, min(0.036, 0.24 * (base_in * sin(min(half_w, 1.15)) - base_gap)));
        float top_gap = base_gap + max_gap_inset;
        float d_top = sd_sector_tile(rq, s.angle, half_w, top_in, top_out, top_gap, 0.034);

        // Smooth analytical 3D slope normal via local polar finite differences (seam-free!)
        float eps = 0.0025;
        float d_rp = sd_sector_tile(rq + eps, s.angle, half_w, top_in, top_out, top_gap, 0.034);
        float d_rm = sd_sector_tile(rq - eps, s.angle, half_w, top_in, top_out, top_gap, 0.034);
        float ang_eps = eps / max(rq, 0.35);
        float d_ap = sd_sector_tile(rq, s.angle + ang_eps, half_w, top_in, top_out, top_gap, 0.034);
        float d_am = sd_sector_tile(rq, s.angle - ang_eps, half_w, top_in, top_out, top_gap, 0.034);
        vec2 grad_top = ((d_rp - d_rm) / (2.0 * eps)) * e_r + ((d_ap - d_am) / (2.0 * eps)) * e_cw;
        float grad_len = length(grad_top);
        vec2 grad_n = grad_top / max(grad_len, 0.0001);

        // Wall blend factor: 0 inside flat/dished top face, 1 on sloped skirt sidewalls
        float wall_t = smoothstep(-0.014, 0.016, d_top);
        vec3 n_wall = normalize(vec3(grad_n * 0.72, 0.69));

        // Gentle spherical concave dish (MT3/DSA finger scoop) centered cleanly at label_radius!
        float r_mid = 0.685;
        float dish_half_r = 0.175;
        float dish_half_w = clamp(r_mid * sin(min(half_w, 0.95)) - top_gap, 0.085, 0.32);
        vec2 dish_uv = vec2((rq * sin(s.angle)) / max(dish_half_w, 0.06), (rq - r_mid) / dish_half_r);
        float dish_r2 = dot(dish_uv, dish_uv);
        float dish_mask = (1.0 - wall_t) * (1.0 - smoothstep(0.55, 1.18, dish_r2));
        // Concave inward tilt: surface normal leans INWARD toward dish center!
        vec2 n_dish_xy = -(dish_uv.x * e_cw + dish_uv.y * e_r) * 0.36 * dish_depth * dish_mask;
        vec3 n_top = normalize(vec3(n_dish_xy, 1.0));

        vec3 N = normalize(mix(n_top, n_wall, wall_t));

        // Physically grounded studio softbox shading on dry matte PBT plastic
        float ndl = max(dot(N, L), 0.0);
        float fill = max(dot(N, normalize(vec3(0.55, -0.45, 0.70))), 0.0);
        // Subtle soft matte sheen (wide roughness lobe, never glossy!)
        vec3 H = normalize(L + vec3(0.0, 0.0, 1.0));
        float pbt_sheen = pow(max(dot(N, H), 0.0), 10.0) * 0.075;

        // Subtle shadow darkening on lower skirt and soft concave scoop occlusion
        float skirt_ao = mix(1.0, 0.88, smoothstep(-0.015, 0.0, d_base) * wall_t);
        float dish_ao = 1.0 - 0.045 * dish_depth * (1.0 - clamp(dish_r2, 0.0, 1.0)) * (1.0 - wall_t);

        // When depressed into switch plate, top catches slightly less overhead light (~7%)
        float press_dim = mix(1.0, 0.93, h);

        float shade = (0.74 + 0.30 * ndl + 0.08 * fill) * skirt_ao * dish_ao * press_dim;
        vec3 cap_col = keycap_col * shade + vec3(pbt_sheen) + vec3(matte_tex * 0.022);

        // Crisp subtle sculpted shoulder highlight along the rounded top-face lip
        float shoulder = exp(-sq((d_top + 0.002) * 75.0));
        float shoulder_lit = dot(grad_n, L.xy) * 0.5 + 0.5;
        cap_col += vec3(0.075) * shoulder * shoulder_lit;

        // Subtle vibrant under-switch LED bounce tinting ONLY the lower outer skirt of depressed keycap!
        float skirt_bounce = smoothstep(-0.022, 0.0, d_base) * wall_t * h * led_glow;
        cap_col = mix(cap_col, mix(cap_col, accent, 0.52), skirt_bounce * 0.68);

        lay(o, clamp(cap_col, 0.0, 1.0), cap_cov * appear);
    }

    // 4. Illuminated Recessed Progress LED Ring in the Center Moat (r = 0.412)
    float prog_r = 0.412;
    float moat_track = 1.0 - smoothstep(0.007, 0.007 + 1.4 * px, abs(rq - prog_r));
    lay(o, plate_col * 0.55, moat_track * 0.85 * appear);

    float pa = progress_arc(q, prog_r, 0.015);
    if (pa > 0.001) {
        vec3 pa_col = mix(accent, vec3(1.0, 0.94, 0.88), 0.25);
        lay(o, pa_col, pa * 0.95 * appear);
        o.rgb += accent * pa * 0.35 * led_glow * appear * fade_out;
    }

    // 5. Machined Knurled Aluminum Center Rotary Encoder Knob (r = 0.0..0.388)
    float knob_r = 0.388;
    float knob_sh = (1.0 - smoothstep(knob_r - 0.01, knob_r + 0.026, length(q - vec2(0.010, -0.014)))) * 0.45;
    lay(o, vec3(0.01, 0.012, 0.016), knob_sh * appear);

    float knob_cov = cover(rq - knob_r);
    if (knob_cov > 0.001) {
        // Strictly periodic 48-flute knurled perimeter band (r = 0.356..0.388, zero branch cut!)
        float k_ang = safe_atan(q.x, q.y);
        float knurl_band = smoothstep(0.354, 0.362, rq);
        float flute = 0.5 + 0.5 * sin(k_ang * 48.0);
        float rim_lit = dot(e_r, L.xy) * 0.5 + 0.5;

        // Calm matte dark-anodized concave top face (0.0..0.354) for >14:1 text_center contrast
        vec2 k_uv = q / 0.354;
        float k_dish = 1.0 - clamp(dot(k_uv, k_uv), 0.0, 1.0);
        vec3 kn_n = normalize(vec3(-k_uv * 0.24, 1.0));
        float k_ndl = max(dot(kn_n, L), 0.0);
        vec3 k_top = knob_col * (0.78 + 0.26 * k_ndl - 0.04 * k_dish) + vec3(matte_tex * 0.014);

        vec3 k_rim = knob_col * (0.68 + 0.48 * rim_lit) * (0.82 + 0.26 * flute);
        vec3 k_col = mix(k_top, k_rim, knurl_band);

        // Crisp chamfered silver-anodized hairline bevel separating knurl from top face
        float k_bevel = 1.0 - smoothstep(0.0, 1.4 * px, abs(rq - 0.355));
        k_col += vec3(0.24, 0.26, 0.30) * k_bevel * (0.45 + 0.55 * rim_lit);

        lay(o, clamp(k_col, 0.0, 1.0), knob_cov * appear);
    }

    return o;
}
