float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) + abs(y) < 0.00001 ? 1.0 : x);
}

// Compressed sisal-fiber biscuit veins & tight bristle grain (seamless in 2D Cartesian coords)
vec2 sisal_texture(vec2 p, float strength) {
    vec2 g = p * 7.2;
    vec2 id = floor(g);
    vec2 f = fract(g);
    float d1 = 8.0;
    float d2 = 8.0;
    for (int j = 0; j < 3; j++) {
        for (int i = 0; i < 3; i++) {
            vec2 off = vec2(float(i) - 1.0, float(j) - 1.0);
            vec2 cid = id + off;
            vec2 rnd = vec2(hash(cid), hash(cid + vec2(53.1, 29.7)));
            vec2 diff = off + 0.18 + 0.64 * rnd - f;
            float dist = length(diff);
            if (dist < d1) {
                d2 = d1;
                d1 = dist;
            } else if (dist < d2) {
                d2 = dist;
            }
        }
    }
    // Fine compressed sisal biscuit seam cracks
    float vein = 1.0 - smoothstep(0.0, 0.055, d2 - d1);
    // Micro bristle pores & tight sisal fibers
    float micro1 = noise(p * 78.0);
    float micro2 = noise(p * 155.0 + vec2(17.3, 41.9));
    float dimple = smoothstep(0.84, 0.96, noise(p * 44.0));
    float grain = (micro1 * 0.62 + micro2 * 0.38 - 0.5) * 0.34 - dimple * 0.16;
    return vec2(grain * strength, vein * strength);
}

vec3 wire_metal(vec3 tint, float cross_n, vec2 dir, vec2 ldir, float hammer_n) {
    float cyl = sqrt(max(1.0 - sq(clamp(cross_n, -1.0, 1.0)), 0.0));
    float top_l = 0.52 + 0.48 * dot(dir, ldir);
    float spec = pow(max(cyl * (0.72 + 0.28 * top_l), 0.0), 6.0);
    vec3 col = tint * (0.46 + 0.56 * cyl) * (0.86 + 0.16 * hammer_n);
    col += mix(tint, vec3(1.0, 0.98, 0.92), 0.72) * spec * 0.68;
    return col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.071, 0.063, 0.055);
    float vig = 1.0 - smoothstep(0.25, 1.90, r);
    vec3 col = base * (0.66 + 0.46 * vig);
    // Warm dark pub timber backboard planks
    float plank_x = p.x * 3.8;
    float plank_seam = 1.0 - smoothstep(0.0, 0.03, abs(fract(plank_x) - 0.5));
    float grain = fbm(vec2(p.x * 11.0, p.y * 2.2));
    col += vec3(0.022, 0.016, 0.011) * (grain - 0.45);
    col *= 1.0 - plank_seam * 0.16;
    float pool = (1.0 - smoothstep(0.0, 1.45, r)) * 0.10;
    col += vec3(0.26, 0.19, 0.10) * pool;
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

    float op_scale = mix(0.32, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.07;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;
    float turn = (1.0 - open) * 0.3142;
    float a = safe_atan(q.x, q.y) - turn;
    float t = time * speed;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float pop_taper = cos(u * 1.5707963);
    float edge_ang = half_w - abs(s.angle);
    float signed_edge = (s.angle >= 0.0 ? -edge_ang : edge_ang);

    vec2 raw_l = mix(vec2(-0.34, 0.94), mouse * 0.72 + vec2(-0.12, 0.84), mouse_on * 0.56);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, raw_r);
    float open_fade = clamp(open, 0.0, 1.0);

    // Overhead warm pub lamp pool steering softly with mouse
    vec2 lamp_center = mix(vec2(0.0, 0.25), mouse * 0.55, mouse_on * 0.65);
    float lamp_pool = pub_lamp ? (0.84 + 0.26 * (1.0 - smoothstep(0.0, 1.35, length(q - lamp_center)))) : 0.95;

    // 1. Soft architectural wall shadow beneath dartboard cabinet
    float sh_d = length(q + ldir * 0.045) - 1.07;
    float sh_cov = (1.0 - smoothstep(-0.04, 0.34, sh_d)) * 0.52 * fade_out * vis;
    lay(o, vec3(0.02, 0.018, 0.015), sh_cov);

    // 2. Outer matte rubber surround & bent-steel floating number-ring wire with bracket clasps
    float surround_r = 1.055;
    float d_surr = max(0.950 - r, r - surround_r);
    float surr_cov = cover(d_surr);
    if (surr_cov > 0.001) {
        float surr_grain = (noise(q * 68.0) - 0.5) * 0.06;
        vec3 surr_col = vec3(0.075, 0.072, 0.068) + vec3(surr_grain);
        float rim_bevel = 1.0 - smoothstep(0.0, 0.016, abs(r - surround_r + 0.010));
        surr_col += vec3(0.18, 0.16, 0.14) * rim_bevel * (0.45 + 0.55 * (0.5 + 0.5 * dot(dir, ldir)));
        // Steel tension band riveted around outer rim of dartboard
        float band = 1.0 - smoothstep(0.004, 0.010, abs(r - 1.044));
        surr_col = mix(surr_col, vec3(0.32, 0.31, 0.29), band * 0.65);
        lay(o, surr_col, surr_cov * vis);
    }

    // Floating bent-steel number-ring wire + protruding radial clasp loops (non-circular silhouette)
    float ring_r = 1.112 + 0.024 * h_pop * pop_taper;
    float d_numwire = abs(r - ring_r) - 0.011;
    // Radial bracket stems connecting surround (1.04) to wire ring (1.145) on every slice divider
    float div_dist_outer = edge_ang * safe_r;
    float d_clasp = max(div_dist_outer - 0.016, max(1.035 - r, r - 1.148));
    // Diamond bent-wire scoring pips centered outside each slice on the number ring
    vec2 pip_p = vec2(s.angle * ring_r, r - ring_r);
    float d_pip = abs((abs(pip_p.x) + abs(pip_p.y)) * 0.7071 - 0.030) - 0.008;
    float d_wire_frame = min(d_numwire, min(d_clasp, d_pip));
    // Drop shadow for floating steel number ring
    float ring_sh = (1.0 - smoothstep(0.0, 0.036, abs(length(q + ldir * 0.022) - ring_r))) * 0.42 * fade_out * vis;
    lay(o, vec3(0.02, 0.018, 0.016), ring_sh);

    float wire_frame_cov = cover(d_wire_frame);
    if (wire_frame_cov > 0.001) {
        float w_n = clamp((d_wire_frame + 0.011) / 0.011, 0.0, 1.0);
        float ham = noise(q * 36.0);
        vec3 steel_tint = mix(vec3(0.76, 0.78, 0.80), accent * 1.18, h * pop_taper);
        vec3 wcol = wire_metal(steel_tint, w_n, dir, ldir, ham);
        // Brass clasp ferrule cap at divider tips
        float cap_m = cover(length(vec2(signed_edge * 1.132, r - 1.132)) - 0.022);
        wcol = mix(wcol, wire_metal(accent * 1.1, 0.0, dir, ldir, ham), cap_m);
        lay(o, wcol, wire_frame_cov * vis);
    }

    // 3. Compressed sisal-fiber dartboard playing bed (r = 0.40 .. 0.960)
    float d_bed = max(0.398 - r, r - 0.962);
    float bed_cov = cover(d_bed);
    if (bed_cov > 0.001) {
        vec2 stex = sisal_texture(q, bristle);
        float grain = stex.x;
        float vein = stex.y;
        float parity = mod(s.id, 2.0);

        // Tournament double ring (0.875..0.955) & treble ring (0.470..0.540): alternating crimson & forest green
        float in_double = smoothstep(0.871, 0.879, r) * (1.0 - smoothstep(0.951, 0.959, r));
        float in_treble = smoothstep(0.466, 0.474, r) * (1.0 - smoothstep(0.536, 0.544, r));
        float in_ring = clamp(in_double + in_treble, 0.0, 1.0);

        // Inner single bed (0.402..0.470): classic alternating sisal-cream & charcoal
        float in_inner_single = 1.0 - smoothstep(0.466, 0.474, r);

        vec3 ring_col = mix(crimson, pine, parity);
        ring_col = mix(ring_col * 0.88, ring_col * 1.24 + vec3(0.08, 0.06, 0.02), h);

        vec3 dark_sisal_a = vec3(0.088, 0.082, 0.074);
        vec3 dark_sisal_b = vec3(0.132, 0.118, 0.100);
        vec3 unpicked_outer = mix(dark_sisal_a, dark_sisal_b, parity);

        // Picked slice: sunlit warm sisal cream bed (>12:1 contrast with dark #181209 text_picked)
        vec3 picked_outer = mix(sisal_cream, vec3(0.97, 0.92, 0.80), 0.36);

        vec3 inner_single_col = mix(dark_sisal_a * 1.1, sisal_cream * 0.94, parity);
        inner_single_col = mix(inner_single_col, picked_outer * 0.95, h * 0.55);

        vec3 col = mix(unpicked_outer, picked_outer, h);
        col = mix(col, inner_single_col, in_inner_single);
        col = mix(col, ring_col, in_ring);

        // Apply authentic compressed sisal biscuit cracks & bristle micro-grain
        col += vec3(grain * 0.42);
        col *= 1.0 - vein * 0.18;
        col *= lamp_pool;

        // Subtle warm pub spotlight cone highlight on picked slice
        float spot_hi = h * pop_taper * (1.0 - smoothstep(0.50, 0.96, abs(r - 0.71) * 2.4));
        col += vec3(0.12, 0.09, 0.04) * spot_hi * (pub_lamp ? 1.0 : 0.4);

        lay(o, col, bed_cov * vis);
    }

    // 4. Razor-thin hammered spider-wire dividers & concentric double/treble wires
    // Compute signed distance to full spider-wire web (adapts cleanly to ANY count 2..12)
    float div_d = edge_ang * safe_r;
    float radial_span = smoothstep(0.392, 0.406, r) * (1.0 - smoothstep(0.954, 0.970, r));
    float d_rad_wire = mix(1.0, div_d, radial_span);

    float d_w1 = abs(r - 0.955);
    float d_w2 = abs(r - 0.875);
    float d_w3 = abs(r - 0.540);
    float d_w4 = abs(r - 0.470);
    float d_conc_wire = min(min(d_w1, d_w2), min(d_w3, d_w4));
    float d_spider = min(d_rad_wire, d_conc_wire);

    // Directional shadow cast by raised spider-wire onto sisal bristles beneath
    vec2 sw_q = q - ldir * 0.011;
    float sw_r = length(sw_q);
    float sw_c = min(min(abs(sw_r - 0.955), abs(sw_r - 0.875)), min(abs(sw_r - 0.540), abs(sw_r - 0.470)));
    float sw_rad = mix(1.0, abs(signed_edge * safe_r - dot(ldir, vec2(dir.y, -dir.x)) * 0.011), radial_span);
    float d_wire_sh = min(sw_c, sw_rad);
    float wire_sh_cov = (1.0 - smoothstep(0.004, 0.018, d_wire_sh)) * cover(d_bed);
    if (wire_sh_cov > 0.001) {
        lay(o, vec3(0.02, 0.015, 0.012), wire_sh_cov * 0.52 * vis);
    }

    float wire_thick = 0.0085;
    float spider_cov = cover(d_spider - wire_thick);
    if (spider_cov > 0.001) {
        float ham = noise(q * 48.0 + vec2(sin(a * 8.0), cos(a * 8.0)) * 0.4);
        float w_cross = clamp(d_spider / wire_thick, 0.0, 1.0);
        vec3 spider_tint = mix(vec3(0.80, 0.81, 0.83), accent * 1.12, h * 0.35);
        vec3 sp_col = wire_metal(spider_tint, w_cross, dir, ldir, ham);
        lay(o, sp_col, spider_cov * vis);
    }

    // Miniature hammered wire staples pinning radial spider wires at outer rim (r = 0.968)
    vec2 stp_p = vec2(signed_edge * 0.968, r - 0.968);
    float d_stp = max(abs(stp_p.x) - 0.020, abs(stp_p.y) - 0.010);
    float stp_cov = cover(d_stp);
    if (stp_cov > 0.001) {
        vec3 stp_col = wire_metal(vec3(0.76, 0.74, 0.70), stp_p.y / 0.010, dir, ldir, 0.5);
        lay(o, stp_col, stp_cov * vis);
    }

    // 5. Tournament hammered brass bullseye collar & deep crimson-oxblood centre core (r = 0.0 .. 0.415)
    // Outer green bull ring (r = 0.356 .. 0.402) bounded by brass bullseye wires
    float d_obull = max(0.356 - r, r - 0.404);
    float obull_cov = cover(d_obull);
    if (obull_cov > 0.001) {
        vec2 stex_b = sisal_texture(q, bristle * 0.85);
        vec3 ob_col = pine * 0.95 + vec3(stex_b.x * 0.35);
        ob_col *= (1.0 - stex_b.y * 0.16) * lamp_pool;
        lay(o, ob_col, obull_cov * vis);
    }

    // Hammered brass bullseye framing wires (r = 0.404 and r = 0.356)
    float d_bwire = min(abs(r - 0.404), abs(r - 0.356)) - 0.012;
    float bwire_cov = cover(d_bwire);
    if (bwire_cov > 0.001) {
        float local_d = min(abs(r - 0.404), abs(r - 0.356));
        float ham_b = noise(vec2(cos(a), sin(a)) * 14.0);
        vec3 bcol = wire_metal(accent * 1.12, local_d / 0.012, dir, ldir, ham_b);
        lay(o, bcol, bwire_cov * vis);
    }

    // Golden brass progress arc inlaid smoothly along the outer bullseye ring
    float prog_cov = progress_arc(p, 0.382 * op_scale, 0.020 * op_scale);
    if (prog_cov > 0.001) {
        vec3 pcol = mix(accent, vec3(1.0, 0.95, 0.78), 0.52);
        lay(o, pcol, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.38 * open_fade;
    }

    // Opaque deep oxblood-crimson inner bullseye core (zero s.id, >13:1 contrast for #fff4d6 text_center)
    float core_cov = cover(r - 0.354);
    if (core_cov > 0.001) {
        vec2 stex_c = sisal_texture(q, bristle * 0.65);
        vec3 bull_col = mix(vec3(0.24, 0.045, 0.058), vec3(0.14, 0.026, 0.036), smoothstep(0.08, 0.35, r));
        bull_col += vec3(stex_c.x * 0.14);
        bull_col *= (1.0 - stex_c.y * 0.12) * (0.90 + 0.12 * lamp_pool);
        // Delicate inner hammered brass pinhole ring near bezel edge, well outside centre text
        float inner_ring = 1.0 - smoothstep(0.002, 0.006, abs(r - 0.324));
        bull_col = mix(bull_col, accent * 0.85, inner_ring * 0.58);
        lay(o, bull_col, core_cov * vis);
    }

    // 6. Subtle warm overhead brass pub-lamp rim glow along picked double ring
    if (pub_lamp) {
        float glow_ring = smoothstep(0.86, 1.06, r) * (1.0 - smoothstep(1.06, 1.48, r));
        float pulse = 0.92 + 0.08 * sin(t * 2.2);
        o.rgb += mix(accent, vec3(1.0, 0.86, 0.54), 0.5) * glow_ring * h * pop_taper * 0.24 * pulse * fade_out * open_fade;
    }

    return o;
}
