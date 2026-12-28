float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

float sd_seg(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.00001), 0.0, 1.0);
    return length(pa - ba * h);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.063, 0.071, 0.082);
    float vig = 1.0 - smoothstep(0.25, 1.85, r);
    vec3 col = base * (0.70 + 0.38 * vig);
    float shop = fbm(p * 5.0);
    col += vec3(0.018, 0.020, 0.023) * (shop - 0.5);
    // Faint workshop floor hazard stripe hint near outer edge
    float diag = sin((p.x + p.y) * 16.0);
    float stripe = smoothstep(0.15, 0.35, diag) * smoothstep(1.12, 1.38, r) * (1.0 - smoothstep(1.42, 1.78, r));
    col += vec3(0.24, 0.18, 0.02) * stripe * 0.14;
    return col;
}

// Directional hooked carbide sawblade tooth profile (24 asymmetric teeth, seamless mod TAU)
// Returns vec2(signed_dist_to_blade_edge, is_carbide_tip_mask)
vec2 eval_saw_teeth(float r, float a_spin) {
    float n_teeth = 24.0;
    float step_a = TAU / n_teeth;
    float f = fract(a_spin / step_a); // 0..1 around each tooth period

    // Asymmetric directional hook profile:
    // f in [0.00..0.28]: deep rounded gullet trough (r ~ 0.925)
    // f in [0.28..0.44]: steep forward-hooked rake face rising sharply to carbide tip (r ~ 1.148)
    // f in [0.44..1.00]: sweeping machined clearance back slope descending smoothly to next gullet
    float rise = smoothstep(0.24, 0.42, f);
    float fall = 1.0 - smoothstep(0.45, 0.96, f);
    float hook_notch = exp(-sq((f - 0.25) / 0.09)) * 0.048;
    float tooth_r = 0.955 + 0.190 * rise * fall - hook_notch;

    // Gradient-normalized SDF so steep forward-hooked rake face antialiases smoothly
    float d = (r - tooth_r) / 1.85;

    // Brazed tungsten-carbide tooth insert perched on the leading cutting face
    float tip_m = smoothstep(0.35, 0.40, f) * (1.0 - smoothstep(0.50, 0.56, f)) * smoothstep(1.03, 1.06, r);
    return vec2(d, tip_m);
}

// Ballistic grinding spark shower erupting tangentially from a heated slice's perimeter tooth
vec3 eval_spark_shower(vec2 q, float slice_a, float strength, float t_anim, float seed_base) {
    // Contact point at outer tooth perimeter; tangent shoots clockwise (direction of blade cut)
    vec2 origin = vec2(sin(slice_a), cos(slice_a)) * 1.045;
    vec2 tang = vec2(cos(slice_a), -sin(slice_a));
    vec2 radial = vec2(sin(slice_a), cos(slice_a));
    vec2 rel = q - origin;

    // Quick bounding cull far from this spark shower
    if (length(rel) > 0.78) {
        return vec3(0.0);
    }

    vec3 acc = vec3(0.0);
    // White-hot grinding arc flash right at tooth contact point
    float flash_d = length(rel);
    float flash_flicker = 0.75 + 0.25 * sin(t_anim * 31.0 + seed_base * 7.0);
    acc += vec3(1.0, 0.95, 0.78) * exp(-sq(flash_d / 0.068)) * 0.95 * flash_flicker;
    acc += spark_col * exp(-sq(flash_d / 0.19)) * 0.55 * flash_flicker;

    // 14 motion-blurred ballistic grinding sparks (strict literal N = 14)
    for (int j = 0; j < 14; j++) {
        float fj = float(j);
        float h1 = hash(vec2(fj + seed_base * 13.7, 3.17));
        float h2 = hash(vec2(fj * 2.3 + 5.1, seed_base * 4.9));
        float h3 = hash(vec2(fj * 3.7 + 9.2, seed_base * 1.3));
        float rate = 1.65 + 1.45 * h1;
        float life = fract(t_anim * rate + h2);
        float spread = (h3 - 0.42) * 0.48;
        vec2 vel = normalize(tang + radial * (0.28 + spread)) * (0.42 + 0.48 * h1);
        vec2 grav = vec2(0.0, -0.42);
        vec2 p_head = vel * life + 0.5 * grav * life * life;
        float dt = 0.085;
        float life_tail = max(life - dt, 0.0);
        vec2 p_tail = vel * life_tail + 0.5 * grav * life_tail * life_tail;

        float seg_d = sd_seg(rel, p_tail, p_head);
        float fade_l = smoothstep(0.0, 0.08, life) * (1.0 - smoothstep(0.55, 1.0, life));
        float core = exp(-sq(seg_d / 0.0085)) * fade_l;
        float halo = exp(-sq(seg_d / 0.028)) * fade_l;
        // Cooling color gradient: white-hot near tooth -> blazing orange-gold toward tail
        vec3 s_col = mix(vec3(1.0, 0.97, 0.84), spark_col, clamp(life * 1.15, 0.0, 1.0));
        acc += s_col * (core * 1.25 + halo * 0.34);
    }

    return acc * strength;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68) {
        return o;
    }

    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return o;
    }
    float open_fade = clamp(open, 0.0, 1.0);

    float op_scale = mix(0.32, 1.0, open_fade) + max(open - 1.0, 0.0) * 0.06;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    float turn = (1.0 - open) * 0.5236;
    float a_body = safe_atan(q.x, q.y) - turn;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float seam_taper = 1.0 - u * u;

    vec2 raw_l = mix(vec2(-0.54, 0.84), mouse * 0.56 + vec2(-0.28, 0.80), mouse_on * 0.48);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, raw_r);
    float t_anim = time * speed;

    // Spin outer hooked tooth ring smoothly (while keeping body slices rock-steady for reading)
    float tooth_spin = a_body - (spin_teeth ? t_anim * 0.55 : 0.0) - (1.0 - open) * 1.0472;
    vec2 saw_eval = eval_saw_teeth(r, tooth_spin);
    float d_saw = saw_eval.x;
    float carbide_m = saw_eval.y;

    // 1. Industrial drop shadow under spinning sawblade
    float sh_d = length(p - vec2(0.025, -0.045)) - 1.09 * op_scale;
    float sh = (1.0 - smoothstep(-0.04, 0.28, sh_d)) * 0.54 * fade_out * vis;
    lay(o, vec3(0.015, 0.018, 0.022), sh);

    // 2. Machined Brushed-Steel Circular Sawblade Body & Hooked Carbide Teeth
    float blade_cov = cover(d_saw);
    if (blade_cov > 0.001) {
        // Seamless concentric brushed-steel anisotropy (zero -PI/+PI seam!)
        float aniso = abs(dot(dir, vec2(-ldir.y, ldir.x)));
        float brush_sheen = pow(max(1.0 - aniso, 0.0001), 3.2);
        float brush_rings = 0.92 + 0.08 * sin(r * 260.0 + sin(r * 45.0) * 1.4);
        float micro = fbm(q * 14.0);

        // High-contrast dark machined gunmetal steel inside label zone (0.43..0.92), brighter steel on outer teeth
        float outer_tooth_band = smoothstep(0.89, 0.96, r);
        vec3 base_steel = mix(steel_col * 0.62, mix(steel_col, carbide_col, 0.42), outer_tooth_band);
        vec3 scol = base_steel * brush_rings * (0.72 + 0.34 * max(dot(dir, ldir), 0.0));
        scol += mix(steel_col, vec3(0.88, 0.92, 0.98), 0.65) * brush_sheen * (0.20 + 0.32 * outer_tooth_band);
        scol *= 0.92 + 0.12 * micro;

        // Heat-blued temper band right below the tooth gullets (r ~ 0.89..0.95)
        float temper_ring = exp(-sq((r - 0.925) / 0.032));
        scol = mix(scol, vec3(0.16, 0.24, 0.42), temper_ring * 0.36);

        // Laser-cut thermal expansion slots & keyhole stress-relief vents (6 slots around r = 0.86..0.96)
        float slot_step = TAU / 6.0;
        float sa6 = mod(tooth_spin + slot_step * 0.5, slot_step) - slot_step * 0.5;
        vec2 sl_p = vec2(sin(sa6) * r, cos(sa6) * r);
        float slot_line = sd_seg(sl_p, vec2(0.0, 0.865), vec2(0.018, 0.965)) - 0.009;
        float slot_hole = length(sl_p - vec2(0.0, 0.865)) - 0.020;
        float d_slot = min(slot_line, slot_hole);
        float in_slot = cover(d_slot);
        scol = mix(scol, vec3(0.02, 0.025, 0.03), in_slot * 0.92);

        // Brazed bright carbide tips gleaming on the leading cutting edge of every tooth
        if (carbide_m > 0.001) {
            vec3 tip_c = carbide_col * (0.78 + 0.48 * max(dot(dir, ldir), 0.0) + 0.40 * brush_sheen);
            // Brass braze seam right beneath carbide insert
            float braze = 1.0 - smoothstep(0.0, 0.014, abs(r - 1.045));
            tip_c = mix(tip_c, vec3(0.88, 0.66, 0.24), braze * 0.65);
            scol = mix(scol, tip_c, carbide_m);
        }

        // Sharp bevel catchlight along tooth silhouette
        float edge_hi = 1.0 - smoothstep(0.0, 0.014, abs(d_saw + 0.006));
        scol += vec3(0.95, 0.97, 1.0) * edge_hi * 0.34;

        // Crisp etched steel slice dividers adapting cleanly to count 2..12
        float lbl_band = exp(-sq((r - 0.69) / 0.135));
        float div_ang = max(half_w - abs(s.angle), 0.0);
        float div_px = div_ang * max(r, 0.36);
        float div_line = (1.0 - smoothstep(0.002, 0.011, div_px)) * smoothstep(0.425, 0.445, r) * (1.0 - smoothstep(0.89, 0.91, r));
        scol = mix(scol, vec3(0.05, 0.06, 0.075), div_line * 0.82);
        float div_hi = (1.0 - smoothstep(0.011, 0.020, div_px)) * smoothstep(0.43, 0.45, r) * (1.0 - smoothstep(0.89, 0.91, r));
        scol += vec3(0.45, 0.50, 0.58) * div_hi * 0.22;

        // Keep label zone cleanly dark brushed gunmetal on unpicked slices (>11:1 vs bright #f5f8fc text)
        scol *= 1.0 - 0.28 * lbl_band * (1.0 - h);

        // Picked slice: blazing caution-yellow industrial sector (>12:1 vs dark #12100a text_picked)
        if (h > 0.001) {
            float pick_out = 0.895 + 0.022 * h_pop * seam_taper;
            float pick_zone = smoothstep(0.432, 0.450, r) * (1.0 - smoothstep(pick_out - 0.014, pick_out, r));
            float pick_in = smoothstep(0.006, 0.018, div_px);
            vec3 haz_lit = mix(accent, vec3(1.0, 0.92, 0.48), 0.36 + 0.22 * lbl_band);
            // Subtle brushed steel sheen carried onto the anodized yellow caution panel
            haz_lit *= 0.92 + 0.10 * brush_sheen;
            // Thin black industrial hazard accent border along outer edge of picked slice
            float outer_chev = smoothstep(pick_out - 0.048, pick_out - 0.036, r);
            float chev_pat = smoothstep(0.0, 0.15, sin((q.x + q.y) * 34.0));
            haz_lit = mix(haz_lit, vec3(0.09, 0.09, 0.10), outer_chev * chev_pat * 0.82);
            scol = mix(scol, haz_lit, pick_zone * pick_in * h * 0.96);
        }

        lay(o, scol, blade_cov * vis);
    }

    // 3. Yellow/Black Diagonal Hazard Collar & Dark Spindle Arbor Hub (0.0..0.432)
    float hub_cov = cover(r - 0.432);
    if (hub_cov > 0.001) {
        // Outer hazard caution collar (r = 0.348..0.432) with crisp 45-deg yellow/black stripes
        float is_collar = smoothstep(0.342, 0.354, r);
        float stripe_v = sin((q.x - q.y) * 26.0);
        float stripe_m = smoothstep(-0.08, 0.08, stripe_v);
        vec3 col_black = vec3(0.065, 0.070, 0.078);
        vec3 col_yellow = accent * (0.88 + 0.16 * max(dot(dir, ldir), 0.0));
        vec3 collar_c = mix(col_black, col_yellow, stripe_m);
        // Chamfered steel rim border on collar
        float c_out = 1.0 - smoothstep(0.0, 0.012, abs(r - 0.424));
        float c_in = 1.0 - smoothstep(0.0, 0.012, abs(r - 0.350));
        collar_c = mix(collar_c, carbide_col * 0.72, max(c_out, c_in) * 0.85);

        // Dark satin black-oxide spindle arbor center (0.0..0.348, >14:1 contrast for text_center!)
        vec3 arbor_c = vec3(0.068, 0.074, 0.084) * (0.90 + 0.10 * sin(r * 180.0));
        arbor_c *= 0.88 + 0.18 * (1.0 - smoothstep(0.0, 0.34, r));
        // Subtle recessed steel flange washer ring at r = 0.315
        float wash_ring = 1.0 - smoothstep(0.0, 0.009, abs(r - 0.315));
        arbor_c += carbide_col * wash_ring * 0.22;

        vec3 hcol = mix(arbor_c, collar_c, is_collar);
        lay(o, hcol, hub_cov * vis);
    }

    // 4. Progress arc (crisp glowing hazard-yellow precision ring along outer collar edge)
    float prog = progress_arc(p, 0.438 * op_scale, 0.024 * op_scale);
    if (prog > 0.001) {
        lay(o, mix(accent, vec3(1.0, 0.96, 0.76), 0.45), prog * vis);
    }

    // 5. Bright Welding / Grinding Spark Shower on Picked Tooth (evaluated across ALL heated slices: zero divider clipping!)
    float spk_str = clamp(spark_amt, 0.0, 1.5);
    if (spk_str > 0.01) {
        vec3 spark_sum = vec3(0.0);
        float sl_step = TAU / max(count, 2.0);
        for (int i = 0; i < 12; i++) {
            if (float(i) >= count) {
                break;
            }
            float hi = clamp(heat(float(i)), 0.0, 1.25);
            if (hi > 0.01) {
                float sa = float(i) * sl_step + turn;
                spark_sum += eval_spark_shower(q, sa, hi * spk_str, t_anim, float(i) + 1.0);
            }
        }
        o.rgb += spark_sum * open_fade * fade_out;
    }

    return o;
}
