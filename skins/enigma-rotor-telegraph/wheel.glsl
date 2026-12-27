float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

float sd_octagon(vec2 v, float rad) {
    vec2 av = abs(v);
    float d1 = max(av.x, av.y);
    float d2 = (av.x + av.y) * 0.70710678;
    return max(d1, d2) - rad;
}

float sd_round_box(vec2 p, vec2 b, float r) {
    vec2 d = abs(p) - b;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.071, 0.086, 0.078);
    float vig = 1.0 - smoothstep(0.25, 1.9, r);
    vec3 col = base * (0.72 + 0.36 * vig);
    float tex = fbm(p * 4.2);
    col += vec3(0.012, 0.015, 0.013) * (tex - 0.5);
    // Faint cryptographer cipher-sheet coordinate ruling
    vec2 gp = abs(fract(p * 4.0 + 0.5) - 0.5);
    float sheet = 1.0 - smoothstep(0.0, 0.022, min(gp.x, gp.y));
    col += vec3(0.14, 0.13, 0.09) * sheet * (1.0 - smoothstep(0.55, 1.78, r)) * 0.22;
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

    float op_scale = mix(0.32, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.08;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;
    float turn = (1.0 - open) * 0.3927;
    float a = safe_atan(q.x, q.y) - turn;
    float aa = max(1.5 / max(radius, 1.0), 0.003);

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    vec2 raw_l = mix(vec2(-0.52, 0.85), mouse * 0.72 + vec2(-0.24, 0.76), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);
    float fade_out = 1.0 - smoothstep(1.38, 1.64, raw_r);

    // Rotate octagonal casing gently with opening unfurl
    float c_t = cos(turn);
    float s_t = sin(turn);
    vec2 qo = vec2(c_t * q.x - s_t * q.y, s_t * q.x + c_t * q.y);

    // 1. Knurled octagonal Enigma rotor drum + top/bottom brass telegraph binding posts
    float d_oct_base = sd_octagon(qo, 1.045);
    float kd = clamp(knurl_depth, 0.0, 0.06);
    float knurl_wave = 0.5 + 0.5 * clamp(cos(a * 48.0) * 1.95, -1.0, 1.0);
    float d_oct_knurled = d_oct_base - kd * knurl_wave;

    // Industrial brass telegraph binding posts protruding at 12 & 6 o'clock
    vec2 post_p = vec2(qo.x, abs(qo.y) - 1.115);
    float d_post = sd_round_box(post_p, vec2(0.088, 0.052), 0.016);
    float d_collar_post = sd_round_box(vec2(qo.x, abs(qo.y) - 1.055), vec2(0.135, 0.032), 0.012);
    float d_posts = min(d_post, d_collar_post);

    float d_outer_all = min(d_oct_knurled, d_posts);

    // Grounded mechanical drop shadow
    float sh = (1.0 - smoothstep(-0.02, 0.30, d_outer_all)) * 0.50 * fade_out * vis;
    lay(o, vec3(0.015, 0.018, 0.016), sh);

    // 2. Top & bottom knurled brass telegraph binding-post lugs
    float post_cov = cover(d_posts);
    if (post_cov > 0.001) {
        float kn = 0.88 + 0.12 * sin(qo.x * 165.0);
        vec3 pcol = accent * kn * (0.68 + 0.38 * dot(dir, ldir));
        // Dark machined recess between collar and thumbnut
        float gap = 1.0 - smoothstep(0.0, 0.012, abs(abs(qo.y) - 1.078));
        pcol = mix(pcol, vec3(0.10, 0.09, 0.07), gap * 0.72);
        // Brass binding-post bore dot
        float bore = cover(length(post_p - vec2(0.0, 0.006)) - 0.022);
        pcol = mix(pcol, vec3(0.09, 0.10, 0.09), bore * 0.85);
        float p_hi = 1.0 - smoothstep(0.0, 0.010, abs(d_posts + 0.006));
        pcol += vec3(1.0, 0.94, 0.78) * p_hi * 0.30;
        lay(o, pcol, post_cov * vis);
    }

    // 3. Knurled octagonal wrinkle-enamel Bakelite & parkerized steel Enigma rotor casing
    float oct_cov = cover(d_oct_knurled);
    if (oct_cov > 0.001) {
        // Hammered wartime crinkle-enamel micro-texture
        float crinkle = noise(qo * 68.0) * 0.6 + fbm(qo * 11.0) * 0.4;
        float top_l = 0.60 + 0.44 * dot(dir, ldir);
        vec3 ccol = casing * (0.86 + 0.24 * crinkle) * top_l;

        // Diamond-knurled outer thumbwheel facet shading
        float in_knurl = smoothstep(-0.075, -0.005, d_oct_base);
        float tooth_side = sin(a * 48.0);
        float knurl_shade = 0.66 + 0.48 * clamp(tooth_side * 0.85, -1.0, 1.0);
        vec3 knurl_metal = mix(casing * 1.35, vec3(0.46, 0.48, 0.45), 0.36) * knurl_shade * top_l;
        ccol = mix(ccol, knurl_metal, in_knurl * 0.88);

        // Stepped machined chamfer ring framing the circular cipher drum (r = 0.915..1.015)
        float chamf_line = 1.0 - smoothstep(0.0, 0.012, abs(d_oct_base + 0.068));
        ccol += vec3(0.42, 0.44, 0.40) * chamf_line * (0.35 + 0.55 * max(dot(dir, ldir), 0.0));

        // 8 octagonal corner countersunk rivets at flat-side intersections
        vec2 c_abs = abs(qo);
        vec2 corner_ref = c_abs.x > c_abs.y ? vec2(0.955, 0.396) : vec2(0.396, 0.955);
        float riv_d = length(c_abs - corner_ref);
        float riv_well = cover(riv_d - 0.030);
        float riv_head = cover(riv_d - 0.020);
        ccol = mix(ccol, vec3(0.07, 0.08, 0.07), riv_well * 0.85);
        ccol = mix(ccol, mix(accent * 0.82, vec3(0.62, 0.60, 0.54), 0.45), riv_head * 0.90);

        // Recessed circular ivory-ticked cipher bezel ring (r = 0.905..0.985)
        float bezel_band = smoothstep(0.905, 0.915, r) * (1.0 - smoothstep(0.980, 0.992, r));
        if (bezel_band > 0.001) {
            vec3 ring_c = vec3(0.11, 0.13, 0.12) * (0.78 + 0.30 * dot(dir, ldir));
            // Crisp inlaid ivory hairline graduation ticks (60 fine + 12 bold cipher markers)
            float fine_t = smoothstep(0.84, 0.96, cos(a * 60.0)) * smoothstep(0.922, 0.928, r) * (1.0 - smoothstep(0.962, 0.970, r));
            float bold_t = smoothstep(0.92, 0.98, cos(a * 12.0)) * smoothstep(0.914, 0.920, r) * (1.0 - smoothstep(0.972, 0.978, r));
            float ivory_m = clamp(fine_t * 0.72 + bold_t * 0.95, 0.0, 1.0);
            ring_c = mix(ring_c, ivory, ivory_m * 0.92);

            // Per-slice brass index window pip at s.angle == 0.0 (adapts to any count 2..12)
            vec2 idx_p = vec2(s.angle * 0.946, r - 0.946);
            float idx_box = cover(sd_round_box(idx_p, vec2(0.028, 0.020), 0.005));
            vec3 idx_c = mix(accent * 0.65, mix(lamp_glow, vec3(1.0, 0.95, 0.80), 0.45), h);
            ring_c = mix(ring_c, idx_c, idx_box * 0.95);

            // Brass hairline inner/outer bezel lips
            float b_lip1 = 1.0 - smoothstep(0.0, 0.008, abs(r - 0.910));
            float b_lip2 = 1.0 - smoothstep(0.0, 0.008, abs(r - 0.982));
            ring_c = mix(ring_c, accent * 0.95, clamp(b_lip1 + b_lip2 * 0.75, 0.0, 1.0));

            ccol = mix(ccol, ring_c, bezel_band);
        }

        lay(o, ccol, oct_cov * vis);
    }

    // 4. Mechanical split-flap slatted telegraph compartments (r = 0.455..0.910, any count 2..12)
    float drum_cov = cover(max(0.452 - r, r - 0.910));
    if (drum_cov > 0.001) {
        float edge_ang = 0.5 * s.width - abs(s.angle);
        float edge_d = edge_ang * safe_r;

        // Recessed mechanical cassette well behind each split-flap blade
        vec3 well_col = vec3(0.055, 0.062, 0.058);

        // Individual slatted telegraph flap boundary inset cleanly from slice dividers
        float flap_d = max(0.018 - edge_d, max(0.468 - r, r - 0.892));
        float flap_cov = cover(flap_d);

        // Unpicked flap: matte graphite-bakelite split-flap blade with crisp ivory text contrast
        float slat_grain = 0.96 + 0.04 * noise(vec2(s.angle * 40.0, r * 140.0));
        // Subtle 3D curved split-flap top/bottom louver bevel
        float r_norm = clamp((r - 0.468) / 0.424, 0.0, 1.0);
        float flap_shade = 0.86 + 0.18 * (1.0 - abs(r_norm - 0.5) * 1.4) + 0.08 * dot(dir, ldir);
        vec3 unpicked_flap = vec3(0.105, 0.122, 0.114) * slat_grain * flap_shade;

        // Mechanical louvered slats at inner (r ~ 0.50) and outer (r ~ 0.86) edges of each flap
        float slat_lines = (1.0 - smoothstep(0.002, 0.006, abs(r - 0.505))) + (1.0 - smoothstep(0.002, 0.006, abs(r - 0.858)));
        unpicked_flap = mix(unpicked_flap, vec3(0.045, 0.052, 0.048), clamp(slat_lines, 0.0, 1.0) * 0.72);

        // Picked flap: warm backlit frosted-ivory Enigma lampbank plate (ultra-crisp contrast for dark text_picked)
        float lamp_center = 1.0 - smoothstep(0.0, 0.28, abs(r - 0.71));
        vec3 ivory_lit = mix(ivory, mix(lamp_glow, vec3(1.0, 0.96, 0.84), 0.58), 0.36 + 0.24 * lamp_center);
        // Subtle flip-transition mechanical sheen flash mid-flip (peaks around h = 0.5)
        float flip_flash = sin(h * 3.14159265) * 0.22;
        ivory_lit += vec3(1.0, 0.94, 0.78) * flip_flash;
        // Subtle warm edge vignette inside backlit frosted glass window
        float win_edge = 1.0 - smoothstep(0.0, 0.036, -flap_d);
        ivory_lit = mix(ivory_lit, mix(lamp_glow, accent, 0.45), win_edge * 0.42);
        ivory_lit = mix(ivory_lit, vec3(0.55, 0.44, 0.25), clamp(slat_lines, 0.0, 1.0) * 0.32);

        vec3 flap_col = mix(unpicked_flap, ivory_lit, h);

        // Optional split-flap hinge notches & delicate horizontal flip-hinge crease
        if (flaps_split) {
            // Subtle mechanical split hairline at r = 0.585 and r = 0.825 framing the label zone cleanly
            float split_seams = (1.0 - smoothstep(0.0015, 0.005, abs(r - 0.578))) + (1.0 - smoothstep(0.0015, 0.005, abs(r - 0.832)));
            // Plus whisper-thin side-notched center split pins along flap edges at r = 0.71
            float hinge_pin_d = length(vec2(edge_d - 0.028, r - 0.71));
            float hinge_pin = cover(hinge_pin_d - 0.014);
            vec3 seam_c = mix(vec3(0.035, 0.040, 0.038), vec3(0.48, 0.38, 0.22), h);
            flap_col = mix(flap_col, seam_c, clamp(split_seams, 0.0, 1.0) * 0.65);
            flap_col = mix(flap_col, accent * (0.85 + 0.35 * h), hinge_pin * 0.92);
        }

        // Crisp stamped-metal bevel highlight around each split-flap blade
        float flap_rim = 1.0 - smoothstep(0.0, 0.009, abs(flap_d + 0.004));
        vec3 rim_c = mix(vec3(0.32, 0.35, 0.33), mix(accent, vec3(1.0, 0.95, 0.80), 0.45), h);
        flap_col = mix(flap_col, rim_c, flap_rim * 0.65);

        vec3 comp_col = mix(well_col, flap_col, flap_cov);

        // Sculpted steel-and-brass divider bars separating every slice cassette (adapts to any count 2..12)
        float bar_cov = cover(edge_d - 0.012);
        if (bar_cov > 0.001) {
            float bar_ridge = 1.0 - clamp(edge_d / 0.012, 0.0, 1.0);
            vec3 bar_c = mix(vec3(0.24, 0.27, 0.25), mix(accent, vec3(0.95, 0.88, 0.72), 0.30), bar_ridge * 0.75 + h * 0.25);
            comp_col = mix(comp_col, bar_c, bar_cov);
        }

        lay(o, comp_col, drum_cov * vis);
    }

    // 5. Clicking brass Enigma ratchet stepping ring (r = 0.412..0.460)
    float step_a = a + floor(time * 2.0 + progress * 12.0) * (TAU / 36.0);
    float ratchet_r = 0.452 + 0.010 * clamp(cos(step_a * 36.0) * 2.0, -1.0, 1.0);
    float ratchet_cov = cover(max(0.410 - r, r - ratchet_r));
    if (ratchet_cov > 0.001) {
        vec3 rat_c = accent * (0.68 + 0.38 * dot(dir, ldir));
        float tooth_hi = 0.5 + 0.5 * sin(step_a * 36.0);
        rat_c *= 0.76 + 0.34 * tooth_hi;
        lay(o, rat_c, ratchet_cov * vis);
    }

    // 6. Centre brass locking collar, progress arc & opaque gunmetal cipher cap (0.0 .. 0.418)
    float hub_ring = cover(max(0.376 - r, r - 0.418));
    if (hub_ring > 0.001) {
        float u_hr = clamp((r - 0.376) / 0.042, 0.0, 1.0);
        vec3 hcol = mix(casing * 1.4, accent * 0.92, 0.58) * (0.68 + 0.42 * sin(u_hr * 3.14159265));
        // 12 micro ivory index dots around locking collar
        float idot = smoothstep(0.94, 0.99, cos(a * 12.0)) * (1.0 - smoothstep(0.0, 0.008, abs(r - 0.397)));
        hcol = mix(hcol, ivory, idot * 0.85);
        lay(o, hcol, hub_ring * vis);
    }

    // Incandescent tungsten telegraph signal progress arc
    float prog_cov = progress_arc(p, 0.397 * op_scale, 0.016 * op_scale);
    if (prog_cov > 0.001) {
        vec3 p_col = mix(lamp_glow, vec3(1.0, 0.96, 0.84), 0.52);
        lay(o, p_col, prog_cov * vis);
        o.rgb += lamp_glow * prog_cov * 0.38 * vis;
    }

    // Solid matte dark gunmetal cipher hub core (high contrast for text_center on any desktop)
    float core_cov = cover(r - 0.380);
    if (core_cov > 0.001) {
        vec3 core_col = vec3(0.078, 0.094, 0.086);
        // Subtle turned concentric micro-sheen & fine ivory hairline near perimeter
        core_col += vec3(0.008, 0.010, 0.009) * sin(r * 130.0);
        float c_line = 1.0 - smoothstep(0.0, aa * 1.5, abs(r - 0.352));
        core_col = mix(core_col, ivory * 0.72, c_line * 0.48);
        core_col *= 0.84 + 0.16 * (1.0 - smoothstep(0.26, 0.380, r));
        lay(o, core_col, core_cov * vis);
    }

    // 7. Warm Enigma tungsten lampbank glow bleeding softly around picked slice (fades before r = 1.65)
    float lamp_aura = exp(-abs(r - 0.945) * 14.0) * h_pop * fade_out * vis;
    o.rgb += lamp_glow * lamp_aura * 0.24;

    return o;
}
