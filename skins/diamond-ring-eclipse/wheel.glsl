float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

// NaN-proof shortest-arc 2D unit-direction slerp (explicit +PI tie-breaker when anti-parallel)
vec2 slerp_dir(vec2 a, vec2 b, float t) {
    float aa = safe_atan(a.x, a.y);
    float ba = safe_atan(b.x, b.y);
    float da = safe_atan(sin(ba - aa), cos(ba - aa));
    if (dot(a, b) < -0.9999) {
        da = 3.14159265;
    }
    float ang = aa + da * clamp(t, 0.0, 1.0);
    return vec2(sin(ang), cos(ang));
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = vec3(0.020, 0.024, 0.032);
    float glow = exp(-sq((r - 0.98) * 2.4)) * 0.045;
    col += vec3(0.75, 0.80, 0.90) * glow;
    float vig = 1.0 - smoothstep(0.20, 1.90, r);
    return col * (0.68 + 0.36 * vig);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68) {
        return o;
    }

    float open_c = clamp(open, 0.0, 1.0);
    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return o;
    }

    float op_scale = mix(0.35, 1.0, open_c) + max(open - 1.0, 0.0) * 0.06;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.5236, twist = 0.0
    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(p, turn);
    float half_w = max(0.5 * s.width, 0.0001);
    float h = clamp(s.heat, 0.0, 1.0);

    float t = time * speed;
    float fade_out = 1.0 - smoothstep(1.30, 1.64, raw_r);
    float div_dist = (half_w - abs(s.angle)) * safe_r;

    // Compute smooth orbital direction of the pinpoint diamond-ring flare across all slices (count 2..12)
    float s_step = TAU / max(count, 2.0);
    vec2 pick_vec = vec2(0.0);
    float w_sum = 0.0;
    float max_h = 0.0;
    vec2 best_dir = vec2(0.0, 1.0);

    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float hi = clamp(heat(float(i)), 0.0, 1.0);
        if (hi > 0.001) {
            float sa_w = float(i) * s_step + turn;
            vec2 sd = vec2(sin(sa_w), cos(sa_w));
            pick_vec += sd * hi;
            w_sum += hi;
            if (hi > max_h) {
                max_h = hi;
                best_dir = sd;
            }
        }
    }

    // Resting orbital position glides serenely along upper limb (or tracks mouse softly), locking cleanly onto picked slice
    float rest_a = turn + sin(t * 0.32) * 0.55;
    vec2 rest_dir = vec2(sin(rest_a), cos(rest_a));
    float m_len = length(mouse);
    if (mouse_on > 0.01 && m_len > 0.05) {
        vec2 mdir = mouse / max(m_len, 0.0001);
        rest_dir = slerp_dir(rest_dir, mdir, mouse_on * 0.65);
    }
    float pv_len = length(pick_vec);
    vec2 pick_dir = pv_len > 0.06 ? (pick_vec / max(pv_len, 0.0001)) : best_dir;
    float lock_t = smoothstep(0.0, 0.32, w_sum);
    vec2 flare_dir = slerp_dir(rest_dir, pick_dir, lock_t);
    float flare_boost = mix(0.52, 1.0, smoothstep(0.0, 0.85, max_h));

    // 1. Dark totality veil outside limb (guarantees razor-white chromosphere & pearlescent corona pop on #ffffff desktops too!)
    float veil_r = raw_r - 0.99;
    float veil_a = (1.0 - smoothstep(-0.02, 0.44, veil_r)) * 0.50 * fade_out * vis;
    lay(o, vec3(0.016, 0.018, 0.024), veil_a);

    // 2. Ultra-Subtle Pearlescent Solar Corona Wisps (periodic angular coordinates -> zero -PI/+PI seam!)
    float cr = clamp(corona_reach, 0.0, 1.8);
    if (cr > 0.01 && r > 0.92) {
        // Periodic unit-circle vector wrapped into fbm (only 2 fbm calls total)
        vec2 p_ang = dir * 2.4;
        float w1 = fbm(p_ang * 1.45 + vec2(t * 0.08, -t * 0.06));
        float w2 = fbm(p_ang * 3.10 + vec2(-t * 0.05, t * 0.09) + dir * (r * 0.55));
        float streamers = pow(max(0.52 * w1 + 0.48 * w2, 0.0), 1.65);

        // Subtle dipole coronal elongation aligned with diamond-ring axis
        float axis_align = 0.62 + 0.38 * sq(dot(dir, flare_dir));
        float near_flare = exp(-sq((1.0 - dot(dir, flare_dir)) * 4.2));

        float r_ext = max(r - 0.988, 0.0);
        float radial_fall = exp(-r_ext * (4.4 / max(cr, 0.25))) * smoothstep(0.955, 1.005, r);
        float wisp_val = radial_fall * (0.28 + 0.95 * streamers) * axis_align * (1.0 + 0.55 * near_flare * flare_boost);

        vec3 pearl_col = mix(corona_tint, accent, 0.45 + 0.35 * near_flare);
        // Subtle soft layered corona body + pure additive ethereal sheen
        lay(o, pearl_col * 0.78, clamp(wisp_val * 0.28, 0.0, 0.38) * fade_out * vis);
        o.rgb += pearl_col * wisp_val * 0.44 * open_c * fade_out;
    }

    // 3. Stark Monochrome Lunar Umbra Disc (r = 0.402 .. 0.996)
    float ring_cov = cover(max(0.402 - r, r - 0.996));
    if (ring_cov > 0.001) {
        // Velvety obsidian-black unpicked umbra with whisper-subtle lunar earthshine toward the diamond flare
        float limb_grad = smoothstep(0.42, 0.98, r);
        float earthshine = max(dot(dir, flare_dir), 0.0) * smoothstep(0.68, 0.98, r);
        vec3 dark_bed = umbra_col * (0.85 + 0.30 * limb_grad);
        dark_bed += corona_tint * earthshine * 0.065 * flare_boost;

        // Subtle calm matte-slate elevation near outer rim
        float inner_ao = smoothstep(0.402, 0.435, r);
        dark_bed *= mix(0.75, 1.0, inner_ao);

        // Picked slice: stark gallery-clean pure pearlescent white aperture flood (>17:1 contrast for #07080b text_picked!)
        // Clean inset inside radial hairline dividers so zero step/bleed crosses slices
        float pick_inset = smoothstep(0.004, 0.011, div_dist) * smoothstep(0.410, 0.422, r) * (1.0 - smoothstep(0.958, 0.974, r));
        vec3 lit_bed = mix(vec3(0.91, 0.93, 0.96), accent, 0.55);
        // Subtle radial silver poise shading inside picked slice
        float lit_grad = 0.94 + 0.06 * (1.0 - abs(r - 0.70) * 1.8);
        lit_bed *= lit_grad;

        vec3 slice_col = mix(dark_bed, lit_bed, h * pick_inset);

        // Crisp dark hairline separating unpicked vs picked cleanly along the inner chromosphere edge
        float pre_rim_dark = exp(-sq((r - 0.974) / 0.007)) * (1.0 - h * 0.55);
        slice_col *= 1.0 - 0.38 * pre_rim_dark;

        lay(o, slice_col, ring_cov * 0.98 * vis);
    }

    // 4. Ultra-Clean Minimalist Hairline Meridian Dividers (r = 0.404 .. 0.972, symmetric)
    float div_span = smoothstep(0.402, 0.412, r) * (1.0 - smoothstep(0.964, 0.978, r));
    if (div_span > 0.001) {
        float div_line = (1.0 - smoothstep(0.0018, 0.0052, div_dist)) * div_span;
        float div_glow = 0.24 + 0.22 * smoothstep(0.55, 0.97, r);
        lay(o, mix(corona_tint, accent, 0.5), div_line * div_glow * vis);
    }

    // 5. Razor-Thin Pure White Chromosphere Ring (r = 0.988, crisp & luminous around full 360 deg!)
    float d_chromo = abs(r - 0.990);
    float chromo_core = 1.0 - smoothstep(0.0035, 0.0115, d_chromo);
    float chromo_halo = exp(-sq(d_chromo / 0.026));
    // Subtle natural Baily's-bead solar prominence brightening toward the diamond-ring flare
    float bead_arc = pow(max(0.5 + 0.5 * dot(dir, flare_dir), 0.0), 5.0);
    float chromo_str = 0.86 + 0.30 * bead_arc * flare_boost;

    lay(o, accent, clamp(chromo_core * chromo_str, 0.0, 1.0) * vis);
    o.rgb += mix(corona_tint, accent, 0.65) * chromo_halo * (0.24 + 0.34 * bead_arc * flare_boost) * open_c * fade_out;

    // 6. Center Totality Umbra & Hairline Silver Progress Ring (r = 0.0 .. 0.405, zero s.id)
    float hub_ring = 1.0 - smoothstep(0.0022, 0.0075, abs(r - 0.402));
    lay(o, mix(corona_tint, accent, 0.55), hub_ring * 0.58 * vis);

    float core_cov = cover(r - 0.398);
    if (core_cov > 0.001) {
        vec3 core = umbra_col * (0.82 + 0.26 * smoothstep(0.18, 0.39, r));
        // Whisper-thin inner corona reflection strictly on outer edge of center disc
        float inner_rim = smoothstep(0.355, 0.398, r);
        core += corona_tint * inner_rim * 0.09;
        lay(o, core, core_cov * 0.98 * vis);
    }

    // Crisp pure-white monochrome progress arc riding on the inner totality collar
    float prog_cov = progress_arc(p, 0.402 * op_scale, 0.015 * op_scale);
    if (prog_cov > 0.001) {
        lay(o, accent, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.42 * open_c * fade_out;
    }

    // 7. Single Blazing Pinpoint Diamond-Ring Flare Orbiting Smoothly to the Picked Slice (Global, Zero Clipping!)
    float fp = clamp(flare_power, 0.0, 2.0);
    if (fp > 0.01) {
        vec2 f_pos = flare_dir * 0.992;
        vec2 df = q - f_pos;
        float dist_f = length(df);

        // Local orthogonal tangent/normal frame aligned with the solar limb at the flare
        vec2 f_tang = vec2(-flare_dir.y, flare_dir.x);
        float lx = dot(df, f_tang);
        float ly = dot(df, flare_dir);

        // Incandescent pinpoint core + crisp concentric pearlescent bloom
        float pinpoint = exp(-dist_f * 26.0);
        float inner_bloom = exp(-dist_f * 8.2);
        float outer_bloom = exp(-dist_f * 3.4);

        // Razor-clean optical star diffraction spikes (4-point main + delicate 45-deg secondary)
        float spikes = 0.0;
        if (diffraction) {
            float sp_t = exp(-abs(ly) * 52.0) * exp(-abs(lx) * 3.2);
            float sp_r = exp(-abs(lx) * 46.0) * exp(-abs(ly) * 4.0);
            float d1 = (lx + ly) * 0.70710678;
            float d2 = (lx - ly) * 0.70710678;
            float sp_d1 = exp(-abs(d1) * 58.0) * exp(-abs(d2) * 6.5);
            float sp_d2 = exp(-abs(d2) * 58.0) * exp(-abs(d1) * 6.5);
            spikes = (sp_t * 0.95 + sp_r * 0.85 + (sp_d1 + sp_d2) * 0.42) * (0.65 + 0.35 * sin(t * 2.4) * 0.08);
        }

        // Solid white core lay so the pinpoint reads brilliantly on BOTH black and white desktops
        float core_solid = clamp(pinpoint * 1.35 * flare_boost * fp, 0.0, 1.0);
        lay(o, vec3(1.0, 1.0, 1.0), core_solid * vis * fade_out);

        // Luminous pearlescent additive radiance & diffraction spikes
        vec3 flare_col = vec3(1.0, 1.0, 1.0) * (pinpoint * 0.90 + spikes * 0.78);
        flare_col += mix(corona_tint, vec3(1.0, 1.0, 1.0), 0.62) * (inner_bloom * 0.56 + outer_bloom * 0.24);
        o.rgb += flare_col * flare_boost * fp * open_c * fade_out;
    }

    return o;
}
