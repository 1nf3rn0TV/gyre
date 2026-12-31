const float OPEN_TURN = 0.2618;

float sq(float x) {
    return x * x;
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.090, 0.082, 0.071);
    float plaster = (noise(p * 5.0) - 0.5) * 0.022 + (noise(p * 18.0) - 0.5) * 0.010;
    float sun_wash = (1.0 - smoothstep(0.0, 1.85, length(p - vec2(-0.55, 0.55)))) * 0.045;
    float vig = 1.0 - smoothstep(0.65, 2.2, r) * 0.28;
    vec3 col = (base + vec3(plaster) + vec3(0.036, 0.028, 0.016) * sun_wash) * vig;
    return clamp(col, 0.0, 1.0);
}

// Three smooth Kyoto river stones placed along the outer rim (san-zon-seki triad)
float stone_sdf_single(vec2 p, vec2 center, vec2 radii, float tilt) {
    vec2 q = rot2(p - center, tilt);
    vec2 e = q / radii;
    float k0 = length(e);
    float k1 = length(e / radii);
    float d = (k0 < 0.0001) ? -min(radii.x, radii.y) : k0 * (k0 - 1.0) / max(k1, 0.000001);
    // Gentle organic river-worn asymmetry
    float bump = 0.0022 * sin(q.x * 38.0 + q.y * 21.0) + 0.0014 * cos(q.y * 44.0 - q.x * 16.0);
    return d + bump;
}

void eval_stones(vec2 p, out float d_min, out vec2 nearest_dir, out float stone_id) {
    vec2 c0 = vec2(-0.775, 0.495);
    vec2 c1 = vec2(0.840, 0.360);
    vec2 c2 = vec2(-0.245, -0.892);

    float d0 = stone_sdf_single(p, c0, vec2(0.062, 0.044), 0.52);
    float d1 = stone_sdf_single(p, c1, vec2(0.052, 0.036), -0.42);
    float d2 = stone_sdf_single(p, c2, vec2(0.048, 0.034), 0.24);

    d_min = d0;
    nearest_dir = normalize(p - c0 + vec2(0.00001, 0.0));
    stone_id = 0.0;

    if (d1 < d_min) {
        d_min = d1;
        nearest_dir = normalize(p - c1 + vec2(0.00001, 0.0));
        stone_id = 1.0;
    }
    if (d2 < d_min) {
        d_min = d2;
        nearest_dir = normalize(p - c2 + vec2(0.00001, 0.0));
        stone_id = 2.0;
    }
}

// Continuous branch-cut-free raked sand groove height field
float rake_height(vec2 p, float d_stone) {
    float r = length(p);
    float freq = 148.0 * rake_density;

    // Gentle concentric gravel wave phase with subtle natural hand-rake undulation
    vec2 u = p / max(r, 0.0001);
    float sway = 0.0032 * sin(u.x * 5.0 - u.y * 3.0) + 0.0018 * cos(u.y * 7.0 + u.x * 4.0);
    float base_phase = (r + sway) * freq;

    float phase = base_phase;
    if (stone_ripples) {
        // Concentric ripples wrapping gracefully around each river stone
        float stone_phase = max(d_stone, 0.0) * freq * 1.05;
        float blend = exp(-max(d_stone, 0.0) * 10.5);
        // Smooth transition from stone aura into circular garden rings
        float ring_wave = sin(base_phase);
        float stone_wave = sin(stone_phase + 0.6);
        float combined = mix(ring_wave, stone_wave, clamp(blend * 1.15, 0.0, 1.0));
        // Soft triangular rake crest shaping (calm, sculpted V-groove)
        return combined - 0.14 * sin(2.0 * mix(base_phase, stone_phase + 0.6, blend));
    }

    return sin(phase) - 0.14 * sin(2.0 * phase);
}

vec4 wheel(vec2 p) {
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return vec4(0.0);
    }

    float appear = smoothstep(0.0, 0.14, open);
    if (appear <= 0.0001) {
        return vec4(0.0);
    }

    float aa = max(1.25 / max(radius, 1.0), 0.0022);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r_raw);
    float sc = mix(0.89, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.14;
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(p, turn);

    // Symmetry-safe divider taper so hover effects never step across seams
    float half_w = max(0.5 * s.width, 0.0001);
    float u_slice = abs(s.angle) / half_w;
    float edge_taper = smoothstep(0.0, 0.12, 1.0 - u_slice);
    float div_arc = abs(half_w - abs(s.angle)) * rq;

    // Morning sun light vector (soft upper-left courtyard angle, gently alive)
    float breath = sin(time * speed * 0.35) * 0.05;
    vec2 sun_dir = normalize(vec2(-0.74 + breath, 0.64 + breath * 0.5));
    if (mouse_on > 0.01) {
        vec2 m_bias = clamp(mouse, vec2(-1.0), vec2(1.0)) * 0.12 * mouse_on;
        sun_dir = normalize(sun_dir + m_bias);
    }

    vec4 o = vec4(0.0);

    // 1. Soft courtyard grounding shadow beneath the garden basin
    float d_shadow = length(q - vec2(0.022, -0.032)) - 1.022;
    float sh_alpha = (1.0 - smoothstep(-0.02, 0.24, d_shadow)) * 0.40 * appear * fade_out;
    lay(o, vec3(0.045, 0.038, 0.030), sh_alpha);

    // 2. Outer weathered granite & cedar garden curb (0.960..1.020)
    float d_outer = rq - 1.020;
    float a_outer = cover(d_outer) * appear;
    if (a_outer > 0.0001) {
        vec2 n_rad = q / max(rq, 0.0001);
        float curb_light = dot(n_rad, sun_dir);
        float curb_grain = (noise(q * 24.0) - 0.5) * 0.04 + (noise(q * 65.0) - 0.5) * 0.02;
        vec3 curb_base = mix(basalt_col * 1.45, vec3(0.32, 0.29, 0.25), 0.42);
        vec3 curb_col = curb_base + vec3(0.085, 0.075, 0.060) * curb_light + vec3(curb_grain);

        // Top chamfer highlight along the granite coping stone
        float rim_bevel = smoothstep(0.962, 0.990, rq) * (1.0 - smoothstep(0.998, 1.020, rq));
        curb_col += vec3(0.08, 0.072, 0.058) * rim_bevel * (0.45 + 0.55 * max(curb_light, 0.0));

        // Subtle warm morning edge catch on the picked sector (tapered at dividers)
        float pick_curb = s.heat * edge_taper * sun_warmth * 0.32;
        curb_col = mix(curb_col, mix(curb_col, accent * 1.08, 0.55), pick_curb);

        lay(o, clamp(curb_col, 0.0, 1.0), a_outer);
    }

    // 3. Pale warm Shirakawa raked-sand garden bed (0.402..0.962)
    float d_bed = rq - 0.962;
    float a_bed = cover(d_bed) * appear;
    float d_stone_c = 1.0;
    vec2 stone_ndir = vec2(0.0, 1.0);
    float stone_id = 0.0;
    eval_stones(q, d_stone_c, stone_ndir, stone_id);

    if (a_bed > 0.0001 && rq > 0.385) {
        // Finite-difference rake normal for crisp soft morning shadows across ridges
        float eps = 0.0028;
        float h0 = rake_height(q, d_stone_c);
        float d_sx = 1.0;
        vec2 tmp_n = vec2(0.0);
        float tmp_id = 0.0;
        eval_stones(q + vec2(eps, 0.0), d_sx, tmp_n, tmp_id);
        float hx = rake_height(q + vec2(eps, 0.0), d_sx);
        float d_sy = 1.0;
        eval_stones(q + vec2(0.0, eps), d_sy, tmp_n, tmp_id);
        float hy = rake_height(q + vec2(0.0, eps), d_sy);

        vec2 grad = vec2(hx - h0, hy - h0) / eps;
        float slope_lit = clamp(dot(grad, sun_dir) * 0.0052, -1.0, 1.0);

        // Keep the label ring serene and gently sculpted for effortless dark-ink legibility
        float label_calm = 1.0 - 0.32 * exp(-sq((rq - 0.695) / 0.105));
        float relief = (slope_lit * 0.072 + h0 * 0.018) * label_calm;

        // Restrained granite-sand mineral micro-grain (subtle quartz/mica speckle)
        float grain_coarse = (noise(q * 36.0) - 0.5) * 0.024;
        float grain_fine = (noise(q * 115.0) - 0.5) * 0.018;
        float mica = smoothstep(0.86, 0.98, noise(q * 165.0)) * 0.032;

        // Soft ambient occlusion tucked inside the outer granite curb and around center stone
        float curb_ao = smoothstep(0.915, 0.962, rq) * 0.12;
        float core_ao = (1.0 - smoothstep(0.402, 0.452, rq)) * 0.11;

        // Soft directional stone contact shadow cast opposite the morning sun
        float d_sh_stone = 1.0;
        eval_stones(q + sun_dir * 0.018, d_sh_stone, tmp_n, tmp_id);
        float stone_shadow = (1.0 - smoothstep(-0.004, 0.034, d_sh_stone)) * 0.24;

        // Base Shirakawa sand tone with warm/cool morning ridge lighting
        vec3 ridge_sun = vec3(1.00, 0.96, 0.88);
        vec3 ridge_shd = vec3(0.76, 0.73, 0.68);
        vec3 sand = sand_col + vec3(grain_coarse + grain_fine + mica);
        sand = mix(sand, sand * ridge_sun, max(relief, 0.0) * 1.4);
        sand = mix(sand, sand * ridge_shd, max(-relief, 0.0) * 1.7);
        sand *= (1.0 - curb_ao - core_ao - stone_shadow);

        // Warm golden courtyard sunlight pouring cleanly onto the picked sector
        float pick_fill = s.heat * edge_taper * sun_warmth;
        vec3 sunlit_sand = mix(sand, mix(sand_col * vec3(1.06, 0.97, 0.81), accent * 1.18, 0.28), 0.72);
        // Sunlit ridges catch crisp golden warmth
        sunlit_sand += accent * (0.095 * max(slope_lit, 0.0) + 0.045) * label_calm;
        sand = mix(sand, sunlit_sand, clamp(pick_fill, 0.0, 1.0));

        // Subtle warm golden inner border shimmer along the picked sector's outer rim
        float rim_glow = smoothstep(0.900, 0.958, rq) * s.heat * edge_taper * sun_warmth;
        sand = mix(sand, mix(sand, accent * 1.05, 0.36), rim_glow);

        // Clean recessed cedar-slate divider lines between sectors (symmetric, slice-independent)
        float div_mask = (1.0 - smoothstep(0.0028, 0.0028 + aa * 1.3, div_arc))
            * smoothstep(0.415, 0.435, rq) * (1.0 - smoothstep(0.945, 0.962, rq));
        float div_groove = (1.0 - smoothstep(0.006, 0.016, div_arc))
            * smoothstep(0.415, 0.435, rq) * (1.0 - smoothstep(0.945, 0.962, rq));
        sand *= (1.0 - 0.065 * div_groove);
        vec3 div_col = mix(basalt_col * 1.55, sand_col * 0.55, 0.45);
        sand = mix(sand, div_col, div_mask * 0.78);

        lay(o, clamp(sand, 0.0, 1.0), a_bed);
    }

    // 4. Three smooth dark Kyoto basalt river stones nested near the outer rim
    float a_stone = cover(d_stone_c) * cover(rq - 0.960) * appear;
    if (a_stone > 0.0001) {
        // Domed river-worn 3D stone normal derived from SDF depth
        float depth = clamp(-d_stone_c / 0.044, 0.0, 1.0);
        float dome_z = sqrt(max(1.0 - sq(1.0 - depth), 0.04));
        vec3 n_stone = normalize(vec3(stone_ndir * (1.0 - depth) * 0.92, dome_z));
        vec3 l_3d = normalize(vec3(sun_dir * 0.72, 0.69));

        float ndl = max(dot(n_stone, l_3d), 0.0);
        vec3 half_v = normalize(l_3d + vec3(0.0, 0.0, 1.0));
        float spec = pow(max(dot(n_stone, half_v), 0.0), 18.0) * 0.16;

        float mineral = (noise(q * 48.0 + vec2(stone_id * 3.7, stone_id * 1.9)) - 0.5) * 0.055;
        vec3 st_col = basalt_col * (0.72 + 0.62 * ndl) + vec3(mineral);
        st_col += vec3(0.95, 0.90, 0.80) * spec;
        // Subtle warm bounced sand light on the lower rim of each basalt stone
        st_col += sand_col * (1.0 - dome_z) * 0.10;

        lay(o, clamp(st_col, 0.0, 1.0), a_stone);
    }

    // 5. Central dark honed-basalt stepping stone core (0.0..0.402, 100% opaque for text_center)
    float d_collar = rq - 0.416;
    float a_collar = cover(d_collar) * appear;
    if (a_collar > 0.0001) {
        // Recessed shadow-gap channel between sand and central basalt stone
        vec3 channel_col = basalt_col * 0.62;
        lay(o, channel_col, a_collar);
    }

    float d_core = rq - 0.398;
    float a_core = cover(d_core) * appear;
    if (a_core > 0.0001) {
        vec2 n_core = q / max(rq, 0.0001);
        float bevel = smoothstep(0.352, 0.398, rq);
        float rim_lit = dot(n_core, sun_dir);
        float st_grain = (noise(q * 28.0) - 0.5) * 0.025 + (noise(q * 72.0) - 0.5) * 0.012;

        vec3 core = basalt_col * (0.90 + 0.14 * (1.0 - rq * 1.6)) + vec3(st_grain);
        core += vec3(0.085, 0.078, 0.066) * bevel * (0.35 + 0.65 * max(rim_lit, 0.0));
        core -= vec3(0.045) * bevel * max(-rim_lit, 0.0);

        // Delicate recessed Zen enso hairline ring framing the center text cleanly
        float enso_d = abs(rq - 0.336) - 0.0028;
        float enso = cover(enso_d) * 0.24;
        core = mix(core, sand_col * 0.72, enso);

        lay(o, clamp(core, 0.0, 1.0), a_core);
    }

    // 6. Progress arc inlaid cleanly into the bronze-stone core channel
    float prog = progress_arc(q, 0.407, 0.015) * appear;
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, vec3(0.98, 0.88, 0.66), 0.35);
        lay(o, prog_col, prog * 0.95);
        o.rgb += accent * prog * 0.12 * fade_out;
    }

    return o;
}
