float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, abs(v.x) < 1e-6 ? 1e-6 : v.x);
}

float sd_rbox(vec2 q, vec2 b, float rad) {
    vec2 d = abs(q) - b + vec2(rad);
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - rad;
}

float sd_seg(vec2 q, vec2 a, vec2 b) {
    vec2 pa = q - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
    return length(pa - ba * h);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.933, 0.941, 0.949);
    float light = clamp(1.0 - 0.08 * length(p - vec2(-0.3, 0.4)), 0.88, 1.04);
    float vig = 1.0 - 0.05 * smoothstep(0.5, 1.9, r);
    return base * light * vig;
}

float lollipop_sdf(vec2 q, vec2 hdir) {
    vec2 hperp = vec2(hdir.y, -hdir.x);
    float along = dot(q, hdir);
    float across = dot(q, hperp);
    vec2 loc = vec2(across, along);

    // Counterweight tail emerging cleanly outside center text ring
    float d_tail = sd_seg(loc, vec2(0.0, -0.468), vec2(0.0, -0.408)) - 0.0115;
    // Inner pointer stem pointing cleanly toward picked slice label
    float d_inner = sd_seg(loc, vec2(0.0, 0.408), vec2(0.0, 0.518)) - 0.0095;
    // Outer lollipop stem, signature circular paddle, and precision tip
    float d_outer = sd_seg(loc, vec2(0.0, 0.818), vec2(0.0, 0.934)) - 0.0085;
    float d_disc = length(loc - vec2(0.0, 0.862)) - 0.044;

    return min(min(d_tail, d_inner), min(d_outer, d_disc));
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68 || open <= 0.0001) {
        return vec4(0.0);
    }

    float appear = smoothstep(0.0, 0.14, open);
    float sc = mix(0.84, 1.0, clamp(open, 0.0, 1.05));
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);

    Slice s = slice_at(p, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = abs(s.angle) / half_w;
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_taper = h * edge_taper;

    vec2 dir = q / max(rq, 0.0001);
    vec2 light_dir = normalize(vec2(-0.52, 0.85));
    float ldot = dot(dir, light_dir);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, r);
    vec4 o = vec4(0.0);

    // 1. Machined stainless-steel winding crown silhouette at 3 o'clock
    vec2 crown_q = q - vec2(1.062, 0.0);
    float d_crown = sd_rbox(crown_q, vec2(0.046, 0.068), 0.014);
    float d_case_union = min(rq - 1.040, d_crown);

    // Crisp watchcase drop shadow (works on both #000000 and #ffffff desktops)
    vec2 sh_q = q - vec2(0.022, -0.036);
    float d_sh_crown = sd_rbox(sh_q - vec2(1.062, 0.0), vec2(0.046, 0.068), 0.014);
    float d_sh = min(length(sh_q) - 1.040, d_sh_crown);
    float sh_a = (1.0 - smoothstep(-0.02, 0.24, d_sh)) * 0.26 * fade_out * appear;
    lay(o, vec3(0.05, 0.06, 0.075), sh_a);
    float ao_a = (1.0 - smoothstep(0.0, 0.042, d_case_union)) * 0.24 * fade_out * appear;
    lay(o, vec3(0.08, 0.09, 0.11), ao_a);

    // Crown fluted stainless steel body (drawn before bezel so case lip overlaps cleanly)
    float crown_m = cover(d_crown) * appear;
    if (crown_m > 0.001) {
        float flutes = 0.5 + 0.5 * cos(crown_q.y * 230.0);
        float c_shade = 0.72 + 0.30 * (crown_q.y / 0.07 + 0.35) + 0.16 * flutes * sheen;
        vec3 c_col = steel_col * clamp(c_shade, 0.45, 1.24);
        float c_rim = smoothstep(-0.012, 0.0, d_crown);
        c_col = mix(c_col, steel_col * 0.42, c_rim * 0.65);
        lay(o, c_col, crown_m);
    }

    // 2. Brushed stainless-steel Mondaine watchcase rim (r = 0.942 .. 1.040)
    float case_m = cover(rq - 1.040) * appear;
    if (case_m > 0.001) {
        // Periodic anisotropic brushed steel bands (zero -PI/+PI branch cut!)
        float ang = safe_atan(vec2(q.y, q.x));
        float aniso = 0.5 + 0.5 * cos(2.0 * ang + 0.75);
        float aniso2 = 0.5 + 0.5 * cos(4.0 * ang - 0.55);
        float radial_cyl = smoothstep(0.942, 0.992, rq) * (1.0 - smoothstep(0.992, 1.040, rq));
        vec3 metal = steel_col * (0.76 + 0.26 * aniso * sheen + 0.12 * aniso2 * sheen);
        metal += vec3(0.24, 0.25, 0.27) * radial_cyl * (0.4 + 0.6 * max(ldot, 0.0)) * sheen;
        // Micro-fine circular brushing grooves
        metal += vec3(sin(rq * 340.0) * 0.012 * sheen);
        // Dark outer rim definition for pure white desktop contrast
        float outer_lip = smoothstep(1.028, 1.040, rq);
        metal = mix(metal, steel_col * 0.36, outer_lip * 0.78);
        // Crisp dark inner step right where the sapphire crystal seats
        float inner_step = 1.0 - smoothstep(0.942, 0.955, rq);
        metal = mix(metal, steel_col * 0.48, inner_step * 0.72);
        lay(o, metal, case_m);
    }

    // 3. Snow-white porcelain enamel dial (r = 0.0 .. 0.946)
    float dial_m = cover(rq - 0.946) * appear;
    if (dial_m > 0.001) {
        // Ultra-clean dome-lit snow-white enamel
        vec3 dial = dial_col * (0.985 + 0.025 * dot(q, light_dir));
        // Subtle crisp luminous lift on the picked slice bed (tapered cleanly at dividers!)
        float sector_band = smoothstep(0.405, 0.420, rq) * (1.0 - smoothstep(0.930, 0.945, rq));
        vec3 picked_enamel = mix(dial_col, vec3(1.0, 1.0, 1.0), 0.75);
        dial = mix(dial, picked_enamel, h_taper * sector_band);

        // Soft recessed bezel inner shadow cast onto enamel dial
        float bezel_sh = smoothstep(0.900, 0.946, rq) * (0.14 - 0.06 * ldot);
        dial *= 1.0 - max(bezel_sh, 0.0);

        // Whisper-clean minimal sector hairlines (between center ring and baton track)
        float div_arc_d = abs(half_w - abs(s.angle)) * rq;
        float div_r = smoothstep(0.415, 0.430, rq) * (1.0 - smoothstep(0.810, 0.825, rq));
        float div_line = cover(div_arc_d - 0.0018) * div_r;
        dial = mix(dial, dial_col * 0.86, div_line * 0.75);

        // Clean hairline recessed inner dial ring framing center text bed (r = 0.404)
        float center_ring = cover(abs(rq - 0.404) - 0.0024);
        dial = mix(dial, dial_col * 0.83, center_ring * 0.85);

        // 4. Razor-sharp SBB Mondaine 60-minute & 12-hour matte-black baton ticks
        if (rq > 0.825 && rq < 0.942) {
            float clk_a = atan(q.x, abs(q.y) < 1e-6 ? 1e-6 : q.y);
            float step_min = TAU / 60.0;
            float idx_min = floor(clk_a / step_min + 0.5);
            float da_min = clk_a - idx_min * step_min;
            vec2 mxy = vec2(rq * sin(da_min), rq * cos(da_min));

            // Fine minute baton
            float d_min = sd_rbox(mxy - vec2(0.0, 0.910), vec2(0.0052, 0.022), 0.0008);

            // Bold SBB 12-hour baton
            float step_hr = TAU / 12.0;
            float idx_hr = floor(clk_a / step_hr + 0.5);
            float da_hr = clk_a - idx_hr * step_hr;
            vec2 hxy = vec2(rq * sin(da_hr), rq * cos(da_hr));
            float d_hr = sd_rbox(hxy - vec2(0.0, 0.888), vec2(0.0135, 0.044), 0.0010);

            float baton_m = cover(min(d_min, d_hr));
            dial = mix(dial, baton_col, baton_m * 0.96);
        }

        // Precision SBB railway-red outer index arc on picked slice (tapered at dividers!)
        float pick_rail = cover(abs(rq - 0.938) - 0.0065) * smoothstep(0.0, 0.14, 0.88 - u) * h_taper;
        dial = mix(dial, accent, pick_rail * 0.94);

        // 5. Iconic SBB Red Railway Lollipop Hand (sweeps cleanly into picked slice!)
        // Compute target direction from all active slice heats (count 2..12 safe)
        vec2 sum_dir = vec2(0.0);
        vec2 best_dir = vec2(0.0, 1.0);
        float max_h = 0.0;
        float step_s = TAU / max(count, 2.0);
        for (int i = 0; i < 12; i++) {
            if (float(i) >= count) {
                break;
            }
            float hi = heat(float(i));
            float ai = float(i) * step_s;
            vec2 di = vec2(sin(ai), cos(ai));
            sum_dir += di * hi;
            if (hi > max_h) {
                max_h = hi;
                best_dir = di;
            }
        }

        // Authentic SBB 58.5s sweep + 1.5s pause at 12 o'clock when idle
        float cyc = fract(time * max(speed, 0.0) * 0.055);
        float sweep_t = stop_to_go ? clamp(cyc / 0.94, 0.0, 1.0) : cyc;
        float idle_a = sweep_t * TAU;
        vec2 idle_dir = vec2(sin(idle_a), cos(idle_a));

        vec2 pick_dir = (length(sum_dir) > 0.02) ? normalize(sum_dir) : best_dir;
        float lock_w = smoothstep(0.0, 0.30, max_h);
        // Shortest-arc blend between idle sweep direction and picked slice axis
        float a_idle = atan(idle_dir.x, abs(idle_dir.y) < 1e-6 ? 1e-6 : idle_dir.y);
        float a_pick = atan(pick_dir.x, abs(pick_dir.y) < 1e-6 ? 1e-6 : pick_dir.y);
        float diff_a = mod(a_pick - a_idle + 0.5 * TAU, TAU) - 0.5 * TAU;
        float hand_a = a_idle + diff_a * lock_w;
        vec2 hand_dir = vec2(sin(hand_a), cos(hand_a));

        // Soft cast shadow of lollipop hand onto white enamel dial
        float d_hand_sh = lollipop_sdf(q - vec2(0.009, -0.012), hand_dir);
        float hand_sh_m = (1.0 - smoothstep(-0.004, 0.018, d_hand_sh)) * 0.16;
        dial *= 1.0 - hand_sh_m;

        // Crisp matte-lacquered SBB crimson lollipop hand
        float d_hand = lollipop_sdf(q, hand_dir);
        float hand_m = cover(d_hand);
        if (hand_m > 0.001) {
            vec3 red_lacq = accent * (0.94 + 0.12 * ldot);
            float disc_hl = 1.0 - smoothstep(0.0, 0.032, length(q - hand_dir * 0.862 - light_dir * 0.012));
            red_lacq += vec3(0.14, 0.08, 0.08) * disc_hl;
            dial = mix(dial, red_lacq, hand_m);
        }

        // Whisper-subtle sapphire watch crystal curved glint in upper-left arc
        float glint_band = exp(-sq((q.y - q.x * 0.85 - 0.52) * 5.2)) * smoothstep(0.45, 0.90, rq);
        dial = mix(dial, vec3(1.0), glint_band * 0.10 * sheen);

        lay(o, dial, dial_m);
    }

    // 6. Clean integrated railway-red progress arc along inner hub hairline
    float prog = progress_arc(q, 0.404, 0.016) * appear;
    if (prog > 0.001) {
        lay(o, accent, prog * 0.96);
    }

    return o;
}
