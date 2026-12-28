const float OPEN_TURN = 0.5236;

float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, x + (1.0 - step(0.00001, abs(x) + abs(y))) * 0.00001);
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Warm oiled teak studio tabletop with subtle woven tatami rush texture
    vec3 base = vec3(0.075, 0.059, 0.047);
    float vig = 1.0 - smoothstep(0.24, 1.92, r);
    float weave = sin(p.x * 95.0) * 0.5 + 0.5;
    float rush = noise(vec2(p.x * 16.0, p.y * 42.0));
    vec3 col = base * (0.74 + 0.34 * vig);
    col += vec3(0.014, 0.011, 0.008) * (rush - 0.5) + vec3(0.006, 0.005, 0.004) * (weave - 0.5);
    float lamp = exp(-sq(length(p - vec2(-0.34, 0.42))) * 0.90);
    col += vec3(0.052, 0.036, 0.018) * lamp;
    return col;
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

    float open_glow = clamp(open, 0.0, 1.0);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, raw_r);
    float op_scale = mix(0.30, 1.0, open_glow) + max(open - 1.0, 0.0) * 0.07;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    float turn = (1.0 - open) * OPEN_TURN;
    float a = safe_atan(q.x, q.y) - turn;
    float aa = max(1.5 / max(radius, 1.0), 0.003);
    float spd = max(speed, 0.0);
    float t_anim = time * spd;
    float vib_amt = clamp(tine_vib, 0.0, 1.8);
    float g_depth = clamp(grain_depth, 0.2, 1.5);

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float u_slice = abs(s.angle) / max(0.5 * s.width, 0.0001);
    float edge_taper = smoothstep(0.0, 1.0, clamp(1.0 - u_slice, 0.0, 1.0));

    // Aggregate hover activity across any count 2..12 for seamless center soundport breath
    float any_pick = 0.0;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        any_pick = max(any_pick, clamp(heat(float(i)), 0.0, 1.0));
    }

    vec2 raw_l = mix(vec2(-0.54, 0.84), mouse * 0.70 + vec2(-0.24, 0.70), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    // Mouse angular proximity to trigger direct spring-steel tine plucking
    vec2 m_q = mouse / max(op_scale, 0.001);
    float m_r = length(m_q);
    vec2 m_dir = m_q / max(m_r, 0.0001);
    float m_ang_prox = pow(max(dot(dir, m_dir), 0.0), 18.0) * mouse_on * smoothstep(0.65, 0.95, m_r) * (1.0 - smoothstep(1.38, 1.62, m_r));

    // Per-slice spring-steel kalimba tine geometry (adapts cleanly to any count 2..12)
    float n_tines = clamp(floor(s.width * 4.4 + 0.5), 2.0, 11.0);
    float tine_u = (s.angle / max(s.width, 0.0001)) + 0.5;
    float tine_pos = tine_u * n_tines;
    float tine_idx = floor(tine_pos);
    float tine_local = fract(tine_pos) - 0.5;
    float tine_center_u = abs((tine_idx + 0.5) / n_tines - 0.5) * 2.0;

    // Classic kalimba/koto staggered staircase lengths: longest bass tine at slice center
    float scale_arch = cos(clamp(tine_center_u, 0.0, 1.0) * 1.38);
    float tine_len = 1.115 + scale_arch * 0.195 + h_pop * edge_taper * 0.032;

    // Live spring-steel cantilever vibration (pinned at brass bridge bar r = 0.885, max deflection at tip)
    float cant_flex = sq(clamp((r - 0.885) / max(tine_len - 0.885, 0.08), 0.0, 1.0));
    float tine_freq = 28.0 + tine_center_u * 22.0 + tine_idx * 4.5;
    float excite = clamp(h * edge_taper + m_ang_prox * 0.85, 0.0, 1.25) * vib_amt;
    float vib_shift = sin(t_anim * tine_freq) * cant_flex * excite * 0.011;

    float slot_arc = (s.width / n_tines) * safe_r;
    float tine_hw = max(min(slot_arc * 0.34, 0.040), 0.006);
    float dx_tine = abs(tine_local * slot_arc + vib_shift);
    // Rounded-tip spring-steel spatula tine SDF
    float tip_r = min(tine_hw, 0.034);
    vec2 td = vec2(dx_tine - (tine_hw - tip_r), max(0.845 - r, r - (tine_len - tip_r)));
    float d_tine = length(max(td, vec2(0.0))) + min(max(td.x, td.y), 0.0) - tip_r;
    float div_gap = (0.5 * s.width - abs(s.angle)) * safe_r;
    d_tine = max(d_tine, 0.011 - div_gap);

    // 1. Sculpted shadow cast beneath carved walnut resonator body & protruding tines
    float r_wood = 0.942;
    float d_wood = r - r_wood;
    float d_sh_all = min(d_wood, d_tine);
    float sh = (1.0 - smoothstep(-0.02, 0.30, d_sh_all)) * 0.52 * fade_out * vis;
    lay(o, vec3(0.014, 0.009, 0.006), sh);

    // 2. Carved Oiled African Walnut Resonator Soundboard (r = 0.405 .. 0.942)
    float wood_cov = cover(d_wood);
    if (wood_cov > 0.001) {
        // Organic cathedral-arch walnut burl wood grain (continuous across entire soundboard, zero s.id!)
        float w_warp = fbm(vec2(q.x * 3.8, q.y * 2.4)) * 0.42;
        float rings = sin((q.x * 16.0 + w_warp * 11.0) + sin(q.y * 4.5) * 1.4) * 0.5 + 0.5;
        float fine_pore = noise(vec2(q.x * 58.0, q.y * 9.0));
        float sat_light = 0.78 + 0.28 * (0.5 + 0.5 * dot(dir, ldir));

        // Unpicked dark hand-rubbed walnut (>12:1 contrast with warm cream text at label_radius = 0.67)
        vec3 unpicked_c = walnut_col * (0.68 + 0.46 * mix(0.5, rings, g_depth * 0.68) + 0.10 * (fine_pore - 0.5));
        unpicked_c *= sat_light;
        // Soft hand-carved beveled shoulder along outer edge of walnut resonator
        float shoulder = smoothstep(0.875, 0.942, r);
        unpicked_c = mix(unpicked_c, walnut_col * 0.65 + vec3(0.14, 0.08, 0.04) * max(dot(dir, ldir), 0.0), shoulder * 0.65);

        // Picked slice: warm honey-maple resonant glow with concentric acoustic wood ripples (>12.5:1 dark text)
        float lab_band = 1.0 - smoothstep(0.05, 0.20, abs(r - 0.67));
        vec3 honey_wood = mix(accent, vec3(0.99, 0.91, 0.70), 0.54 + 0.14 * lab_band);
        honey_wood *= 0.90 + 0.14 * rings;
        // Expanding acoustic ripple waves traveling inward across hovered resonator chamber
        if (ripples_on) {
            float rip = sin((0.90 - r) * 38.0 - t_anim * 9.5) * 0.5 + 0.5;
            float rip_env = smoothstep(0.44, 0.58, r) * (1.0 - smoothstep(0.84, 0.92, r));
            honey_wood += mix(ripple_col, vec3(1.0, 0.98, 0.88), 0.65) * pow(max(rip, 0.0), 4.0) * rip_env * 0.22;
        }

        // Confine honey-maple highlight to divider-bounded chamber; taper softly onto outer shoulder
        float chamber_mask = smoothstep(0.474, 0.486, r) * (1.0 - smoothstep(0.848, 0.862, r));
        float shoulder_glow = smoothstep(0.890, 0.915, r) * edge_taper * 0.35;
        float h_wood = h * clamp(chamber_mask + shoulder_glow, 0.0, 1.0);
        vec3 wcol = mix(unpicked_c, honey_wood, h_wood);

        // Hand-burned pyrography chevron rosette framing soundport (r = 0.415 .. 0.478)
        float pyro_band = smoothstep(0.415, 0.424, r) * (1.0 - smoothstep(0.468, 0.478, r));
        if (pyro_band > 0.001) {
            float chev_a = fract((a / TAU + 1.0) * 28.0);
            float tri = abs(chev_a - 0.5) * 2.0;
            float ur_p = clamp((r - 0.420) / 0.052, 0.0, 1.0);
            float zig = 1.0 - smoothstep(0.08, 0.22, abs(ur_p - tri * 0.80 - 0.10));
            vec3 inlay_c = mix(vec3(0.88, 0.74, 0.48), vec3(1.0, 0.90, 0.62), h * edge_taper * 0.65);
            wcol = mix(wcol, inlay_c, zig * pyro_band * 0.72);
        }

        // Clean carved maple-inlay radial slice dividers (adapts cleanly to any count 2..12)
        float edge_d = (0.5 * s.width - abs(s.angle)) * safe_r;
        float div_line = 1.0 - smoothstep(0.002, 0.0085, edge_d);
        float div_groove = 1.0 - smoothstep(0.008, 0.020, edge_d);
        float div_mask = smoothstep(0.472, 0.484, r) * (1.0 - smoothstep(0.850, 0.862, r));
        wcol *= 1.0 - div_groove * div_mask * 0.42 * (1.0 - h_wood * 0.45);
        wcol = mix(wcol, accent * 0.86, div_line * div_mask * 0.82);

        // Soft cast shadow from spring-steel tine roots onto walnut shoulder
        float tine_root_sh = cover(d_tine - 0.012) * smoothstep(0.835, 0.855, r);
        wcol *= 1.0 - tine_root_sh * 0.42;

        lay(o, wcol, wood_cov * vis);
    }

    // 3. Turned Brass Saddle Bar & Rear Z-Bracket Clamping the Tines (r = 0.845 .. 0.905)
    float bridge_cov = cover(max(0.852 - r, r - 0.896));
    if (bridge_cov > 0.001) {
        float ub = clamp((r - 0.852) / 0.044, 0.0, 1.0);
        float cyl_b = sin(ub * 3.14159265);
        vec3 br_c = mix(accent * 0.72, vec3(1.0, 0.94, 0.72), cyl_b * 0.62);
        br_c *= 0.76 + 0.34 * (0.5 + 0.5 * dot(dir, ldir));
        // Machined slotted brass clamp screws positioned cleanly at slice boundaries
        vec2 sc_p = vec2((0.5 * s.width - abs(s.angle)) * safe_r, r - 0.874);
        float sc_d = length(sc_p);
        float sc_cov = cover(sc_d - 0.020);
        if (sc_cov > 0.001) {
            vec3 sc_c = mix(accent, vec3(0.98, 0.92, 0.74), 0.45) * (0.76 + 0.32 * dot(dir, ldir));
            float slot = 1.0 - smoothstep(0.002, 0.0055, abs(sc_p.y));
            sc_c = mix(sc_c, vec3(0.14, 0.09, 0.04), slot * 0.88);
            br_c = mix(br_c, sc_c, sc_cov);
        }
        lay(o, br_c, bridge_cov * vis);
    }

    // 4. Protruding Spring-Steel Kalimba Metallic Tines (resting over walnut & brass bridge, r = 0.845..1.34)
    float tine_cov = cover(d_tine);
    if (tine_cov > 0.001) {
        // Motion-blur ghosting envelope when tine is actively vibrating
        float u_t = clamp((r - 0.85) / max(tine_len - 0.85, 0.08), 0.0, 1.0);
        float brush_steel = noise(vec2(tine_local * 44.0, r * 14.0));
        // Subtle convex spring-steel cross-section & bent ergonomic thumb-tip reflection
        float nx_t = clamp((tine_local * slot_arc + vib_shift) / max(tine_hw, 0.001), -1.0, 1.0);
        float convex = sqrt(max(1.0 - sq(nx_t) * 0.55, 0.0));
        float tip_bend = smoothstep(0.74, 0.96, u_t);

        // Cool lustrous blued spring-steel warming to champagne-teal harmonic glint on pluck
        vec3 st_base = mix(steel_col * 0.76, vec3(0.92, 0.96, 1.0), convex * 0.52 + brush_steel * 0.12);
        // Subtle heat-tempered blue-violet tint near tine root & gleaming chamfer at tip
        st_base = mix(st_base, vec3(0.46, 0.58, 0.74), (1.0 - smoothstep(0.0, 0.25, u_t)) * 0.35);
        st_base *= 0.74 + 0.38 * (0.5 + 0.5 * dot(dir, ldir));
        // Bright curved reflection across bent thumb-tip
        st_base += vec3(0.95, 0.97, 1.0) * tip_bend * pow(max(0.5 + 0.5 * dot(dir, ldir), 0.0), 3.0) * 0.36;
        // Engraved fine musical note notch across tine face near r = 1.02
        float note_mark = (1.0 - smoothstep(0.002, 0.006, abs(r - 1.025))) * (1.0 - smoothstep(tine_hw * 0.35, tine_hw * 0.65, dx_tine));
        st_base = mix(st_base, vec3(0.16, 0.20, 0.26), note_mark * 0.72);
        // Resonant shimmer on vibrating tine
        if (excite > 0.02) {
            float sheen_v = 0.5 + 0.5 * sin(t_anim * 22.0 + tine_idx * 1.7);
            st_base = mix(st_base, mix(ripple_col, vec3(1.0, 0.98, 0.90), 0.55), excite * tip_bend * (0.35 + 0.25 * sheen_v));
        }
        // Dark machined edge bevel on tine sides
        float t_edge = 1.0 - smoothstep(0.0, 0.007, abs(d_tine));
        st_base *= 1.0 - t_edge * 0.24;

        lay(o, st_base, tine_cov * vis);
    }

    // Vibration motion-blur shimmer halo immediately flanking actively plucked steel tines
    if (excite > 0.04) {
        float blur_w = max(cant_flex * excite * 0.024, 0.004);
        float d_vib_blur = max(abs(tine_local * slot_arc) - (tine_hw + blur_w), max(0.89 - r, r - tine_len));
        float blur_m = (1.0 - smoothstep(-0.004, 0.014, d_vib_blur)) * (1.0 - tine_cov) * cant_flex;
        o.rgb += mix(steel_col, ripple_col, 0.55) * blur_m * excite * 0.32 * open_glow * fade_out;
    }

    // 5. Carved Acoustic Soundport Collar, Progress Arc & Deep Hollow Core (0.0 .. 0.422)
    float port_rim = cover(max(0.390 - r, r - 0.422));
    if (port_rim > 0.001) {
        vec3 rim_c = mix(walnut_col * 1.45, accent * 0.85, 0.45 + 0.30 * dot(dir, ldir));
        lay(o, rim_c, port_rim * vis);
    }

    // Warm inlaid brass-chime progress arc around carved soundport rim
    float prog_cov = progress_arc(p, 0.406 * op_scale, 0.016 * op_scale);
    if (prog_cov > 0.001) {
        vec3 pcol = mix(accent, ripple_col, 0.35);
        lay(o, mix(pcol, vec3(1.0, 0.96, 0.82), 0.42), prog_cov * vis);
        o.rgb += pcol * prog_cov * 0.38 * open_glow * fade_out;
    }

    // Solid deep carved hollow walnut soundport (0.0 .. 0.394) - >18:1 contrast for text_center
    float core_cov = cover(r - 0.394);
    if (core_cov > 0.001) {
        float inner_g = noise(vec2(q.x * 28.0, q.y * 6.0));
        vec3 hollow = vec3(0.052, 0.035, 0.025) * (0.88 + 0.20 * inner_g);
        // Subtle interior rim bevel depth shadow
        hollow *= 1.0 - smoothstep(0.28, 0.394, r) * 0.42;
        // Soft acoustic breath ring at inner rim when any slice is hovered (zero pie-slice seam)
        float rim_breath = (1.0 - smoothstep(0.0, 0.028, abs(r - 0.380))) * any_pick;
        hollow += mix(accent, ripple_col, 0.45) * rim_breath * 0.24;
        lay(o, hollow, core_cov * vis);
    }

    // 6. Expanding Concentric Acoustic Air-Ripples Radiating Out from Vibrating Tines
    if (ripples_on && excite > 0.03) {
        float wave = sin(r * 28.0 - t_anim * 10.5) * 0.5 + 0.5;
        float w_mask = smoothstep(0.95, 1.12, r) * (1.0 - smoothstep(1.30, 1.60, r));
        float w_rings = pow(max(wave, 0.0), 5.0) * w_mask * edge_taper;
        o.rgb += mix(ripple_col, accent, 0.35) * w_rings * excite * 0.30 * open_glow * fade_out;
    }

    return o;
}
