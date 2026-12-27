vec3 ground(vec2 p) {
    vec3 deep = vec3(0.070, 0.040, 0.145);
    vec3 mid = vec3(0.115, 0.065, 0.225);
    float rad = length(p);
    vec3 col = mix(mid, deep, smoothstep(0.15, 1.45, rad));
    float blob1 = exp(-length(p - vec2(-0.55, 0.45)) * 2.4);
    float blob2 = exp(-length(p - vec2(0.62, -0.42)) * 2.4);
    col += shell_col * blob1 * 0.18 + accent * blob2 * 0.12;
    vec2 g = fract(p * 8.0) - 0.5;
    float dots = 1.0 - smoothstep(0.04, 0.09, length(g));
    col += vec3(0.10, 0.08, 0.16) * dots * 0.35;
    return col;
}

float smin(float a, float b, float k) {
    float h = clamp(0.5 + 0.5 * (b - a) / max(k, 0.0001), 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

float sdCapsule(vec2 p, vec2 a, vec2 b, float r) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float denom = max(dot(ba, ba), 0.0001);
    float h = clamp(dot(pa, ba) / denom, 0.0, 1.0);
    return length(pa - ba * h) - r;
}

float sdAtomicPod(vec2 p) {
    float core = length(p) - 1.02;
    vec2 gp = vec2(abs(p.x) - 0.80, p.y * 1.12);
    float grips = length(gp) - 0.34;
    float body = smin(core, grips, 0.20);

    // Molded Y2K keychain / lanyard eyelet loop at upper-right shoulder
    float tab = length(p - vec2(0.76, 0.77)) - 0.165;
    body = smin(body, tab, 0.08);
    float hole = length(p - vec2(0.79, 0.80)) - 0.064;
    return max(body, -hole);
}

vec2 podGrad(vec2 p) {
    float e = 0.004;
    float gx = sdAtomicPod(p + vec2(e, 0.0)) - sdAtomicPod(p - vec2(e, 0.0));
    float gy = sdAtomicPod(p + vec2(0.0, e)) - sdAtomicPod(p - vec2(0.0, e));
    vec2 g = vec2(gx, gy);
    float len = length(g);
    return len > 0.00001 ? g / len : vec2(0.0, 1.0);
}

float pcbPattern(vec2 u) {
    float pat = 0.0;

    // Fine orthogonal and 45-degree routed copper bus traces
    vec2 g1 = u * 9.5;
    vec2 id1 = floor(g1);
    vec2 f1 = fract(g1) - 0.5;
    float h1 = hash(id1);

    float trace_d = 1.0;
    if (h1 < 0.34) {
        trace_d = abs(f1.x);
    } else if (h1 < 0.68) {
        trace_d = abs(f1.y);
    } else {
        trace_d = abs(f1.x - f1.y) * 0.70710678;
    }
    float bus_line = 1.0 - smoothstep(0.045, 0.095, trace_d);

    // Secondary parallel twin trace
    float twin_d = abs(trace_d - 0.17);
    float twin_line = (1.0 - smoothstep(0.030, 0.075, twin_d)) * step(0.45, hash(id1 + vec2(7.1, 3.3)));

    // Circular gold-copper solder via pads with dark drill center
    float r_via = length(f1);
    float via_on = step(0.56, hash(id1 + vec2(2.7, 9.4)));
    float via_ring = (1.0 - smoothstep(0.11, 0.16, r_via)) * smoothstep(0.045, 0.075, r_via) * via_on;

    // Concentric PCB ground-plane bus rings at r = 0.46 and r = 0.84
    float ru = length(u);
    float ring1 = 1.0 - smoothstep(0.005, 0.013, abs(ru - 0.455));
    float ring2 = 1.0 - smoothstep(0.005, 0.013, abs(ru - 0.845));

    // Tiny SMD solder pad ticks around the outer PCB ring
    float ang = atan(u.y, u.x + 0.00001);
    float smd_seg = smoothstep(0.25, 0.45, sin(ang * 28.0));
    float smd_ring = (1.0 - smoothstep(0.014, 0.024, abs(ru - 0.872))) * smd_seg;

    pat = max(max(bus_line * 0.65, twin_line * 0.48), max(via_ring, max(ring1, ring2) * 0.78));
    pat = max(pat, smd_ring * 0.82);
    return clamp(pat, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float open_clamped = clamp(open, 0.0, 1.0);
    float spring = max(open - 1.0, 0.0);
    float sc = max(0.001, mix(0.24, 1.0, smoothstep(0.0, 1.0, open_clamped)) + spring * 0.17);
    float fade_open = smoothstep(0.0, 0.22, open);
    float edge_fade = 1.0 - smoothstep(1.34, 1.64, r);

    vec2 q = p / sc;
    float rq = length(q);
    float turn = (1.0 - open) * (-0.3491);
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float d_div = sin(max(s.width * 0.5 - abs(s.angle), 0.0)) * rq;

    float d_pod = sdAtomicPod(q);
    float d_pcb = rq - 0.895;
    float d_hub = rq - 0.402;

    // Soft colored caustic shadow beneath the translucent Y2K pod
    float d_shad = sdAtomicPod(q - vec2(0.02, -0.032));
    float shad_a = (1.0 - smoothstep(-0.02, 0.22, d_shad)) * 0.42 * fade_open * edge_fade;
    lay(o, mix(vec3(0.06, 0.02, 0.14), shell_col * 0.35, 0.4), shad_a);

    // Subtle colored ambient aura outside rim
    float rim_aura = exp(-max(d_pod, 0.0) * 11.0) * 0.24 * fade_open * edge_fade;
    o.rgb += mix(shell_col, accent, teal_shift ? 0.45 : 0.10) * rim_aura;

    // Translucent atomic-purple / Bondi-teal molded polycarbonate shell
    float pod_cov = cover(d_pod * sc) * fade_open;
    if (pod_cov > 0.001) {
        vec2 n = podGrad(q);
        float edge_thick = smoothstep(-0.26, 0.0, d_pod);
        float fresnel = smoothstep(-0.18, 0.0, d_pod);

        // Refracted wallpaper/backdrop seen through curved tinted polycarbonate
        vec2 refr_off = n * (0.038 + 0.062 * edge_thick) * lens_bend;
        vec3 bg_refr = backdrop(p - refr_off, 0.022 + 0.035 * edge_thick);

        float teal_w = teal_shift ? clamp(0.18 + 0.62 * fresnel + 0.20 * (q.x * 0.5 + 0.5), 0.0, 0.88) : 0.08;
        vec3 plastic_tint = mix(shell_col, accent, teal_w);

        // Beer-Lambert tinted optical transmission through clear outer shell
        vec3 glass = bg_refr * mix(vec3(1.0), plastic_tint * 1.18, 0.52 + 0.38 * edge_thick);
        glass += plastic_tint * (0.14 + 0.30 * edge_thick);

        // Internal molded polycarbonate snap-fit wall & four internal screw standoffs
        float seam_wall = 1.0 - smoothstep(0.005, 0.020, abs(d_pod + 0.055));
        glass += mix(plastic_tint, vec3(0.92, 0.96, 1.0), 0.45) * seam_wall * 0.35;

        vec2 post_p = vec2(abs(q.x) - 0.94, abs(q.y) - 0.22);
        float d_post = length(post_p);
        float post_ring = (1.0 - smoothstep(0.032, 0.044, d_post)) * smoothstep(0.014, 0.022, d_post);
        float post_screw = 1.0 - smoothstep(0.014, 0.020, d_post);
        glass = mix(glass, mix(plastic_tint, vec3(0.95, 0.95, 1.0), 0.55), post_ring * 0.55);
        glass = mix(glass, vec3(0.68, 0.72, 0.80), post_screw * 0.72);

        // Specular bevel highlight on outer curved rim
        vec2 ldir = normalize(vec2(-0.62, 0.78) + mouse * mouse_on * 0.22);
        float rim_lit = max(dot(n, ldir), 0.0) * fresnel;
        glass += vec3(0.92, 0.98, 1.0) * rim_lit * 0.42 * gloss;

        // Clear outer shell transparency: translucent on outer bumpers, grounded cleanly
        float shell_alpha = clamp(mix(0.76, 0.92, edge_thick) + (desktop ? 0.05 : 0.0), 0.0, 0.96);
        lay(o, clamp(glass, 0.0, 1.0), pod_cov * shell_alpha);

        // Suspended internal solder-mask PCB with parallax faux-copper traces
        float pcb_cov = cover(max(d_pcb, -d_hub) * sc) * pod_cov;
        if (pcb_cov > 0.001) {
            vec2 pcb_uv = q + mouse * mouse_on * 0.028 - q * 0.022;
            float copper = pcbPattern(pcb_uv);

            // Dark translucent plum solder-mask keeps text contrast >10:1 over BOTH black & white desktops
            vec3 mask_base = mix(vec3(0.085, 0.035, 0.175), shell_col * 0.22, 0.35);
            vec3 bg_soft = backdrop(p, 0.065);
            float leak = desktop ? 0.06 : 0.11;
            vec3 pcb_col = mix(mask_base, clamp(bg_soft * plastic_tint * 0.45, 0.0, 0.22), leak);

            // Restrain copper brightness near label_radius so labels read cleanly
            float label_clear = 1.0 - smoothstep(0.09, 0.20, abs(rq - 0.67));
            float copper_vis = copper * mix(0.62, 0.24, label_clear);
            float copper_shimmer = 0.85 + 0.15 * sin(pcb_uv.x * 18.0 + pcb_uv.y * 12.0 + time * speed * 1.4);
            pcb_col = mix(pcb_col, pcb_copper * copper_shimmer, copper_vis);

            // Internal molded translucent polycarbonate slice divider ribs (count 2..12 safe)
            float rib_hi = cover((abs(d_div - 0.006) - 0.004) * sc);
            float rib_lo = cover((d_div - 0.005) * sc);
            pcb_col = mix(pcb_col, vec3(0.04, 0.015, 0.10), rib_lo * 0.65);
            pcb_col = mix(pcb_col, mix(plastic_tint, vec3(0.95, 0.98, 1.0), 0.55), rib_hi * 0.58);

            // Picked slice: bright internal Bondi-teal/opal LED underglow (high contrast for dark text_picked)
            if (h > 0.001) {
                vec3 lit_pod = mix(accent, vec3(0.86, 0.99, 0.98), 0.58);
                float dome_hi = 1.0 - smoothstep(0.0, 0.26, abs(rq - 0.67));
                lit_pod *= mix(0.88, 1.04, dome_hi);
                // Subtle golden illuminated PCB traces visible around outer perimeter of picked slice
                lit_pod = mix(lit_pod, mix(pcb_copper, vec3(1.0, 0.95, 0.72), 0.4), copper * (1.0 - label_clear * 0.78) * 0.35);
                float inner_slice = smoothstep(0.008, 0.020, d_div);
                pcb_col = mix(pcb_col, lit_pod, h * inner_slice);
            }

            float pcb_alpha = desktop ? 0.94 : 0.90;
            lay(o, clamp(pcb_col, 0.0, 1.0), pcb_cov * pcb_alpha);

            if (h > 0.01) {
                o.rgb += accent * exp(-d_div * 24.0) * h_pop * 0.36 * pcb_cov * edge_fade;
            }
        }

        // Translucent molded lip around the PCB chamber
        float pcb_lip = cover((abs(d_pcb) - 0.008) * sc) * pod_cov;
        lay(o, mix(plastic_tint, vec3(0.94, 0.98, 1.0), 0.52), pcb_lip * 0.72);
    }

    // Central Y2K opaque pearlescent-plum RF shield puck (solid contrast backing for text_center)
    float hub_cov = cover(d_hub * sc) * fade_open;
    if (hub_cov > 0.001) {
        vec3 puck = mix(vec3(0.115, 0.048, 0.225), vec3(0.068, 0.028, 0.145), smoothstep(0.0, 0.40, rq));
        float dome_sh = 1.0 - smoothstep(0.0, 0.32, length(q - vec2(-0.12, 0.16)));
        puck += mix(shell_col, accent, 0.45) * dome_sh * 0.16;
        float puck_rim = cover((abs(d_hub + 0.010) - 0.008) * sc);
        puck = mix(puck, mix(accent, vec3(0.92, 0.98, 1.0), 0.52), puck_rim * 0.78);
        lay(o, clamp(puck, 0.0, 1.0), hub_cov);
    }

    // Glowing aqua-teal molded optical light-pipe progress arc
    float prog = progress_arc(p, 0.372 * sc, 0.016 * sc) * fade_open;
    lay(o, mix(accent, vec3(0.94, 1.0, 1.0), 0.42), prog);
    o.rgb += accent * prog * 0.58 * edge_fade;

    // Signature glossy Y2K candy highlight pills across the clear curved dome outer shoulders
    if (pod_cov > 0.001) {
        vec2 mq = q - mouse * mouse_on * 0.10;
        // Upper-left bold glossy candy pill capsule (sits safely on outer shoulder r ~ 0.94)
        float d_pill1 = sdCapsule(mq, vec2(-0.74, 0.62), vec2(-0.36, 0.89), 0.046);
        float pill1 = (1.0 - smoothstep(-0.012, 0.022, d_pill1)) * 0.72 * gloss;
        // Companion glossy jelly droplet dot next to main pill
        float d_dot1 = length(mq - vec2(-0.18, 0.945)) - 0.036;
        float dot1 = (1.0 - smoothstep(-0.010, 0.018, d_dot1)) * 0.65 * gloss;
        // Lower-right cool Bondi-teal rim bounce pill
        float d_pill2 = sdCapsule(mq, vec2(0.46, -0.84), vec2(0.76, -0.58), 0.034);
        float pill2 = (1.0 - smoothstep(-0.010, 0.020, d_pill2)) * 0.48 * gloss;
        // Left ergonomic bumper grip highlight
        float d_pill3 = sdCapsule(mq, vec2(-1.05, 0.16), vec2(-1.03, -0.14), 0.028);
        float pill3 = (1.0 - smoothstep(-0.010, 0.018, d_pill3)) * 0.52 * gloss;

        float pill_sum = pill1 + dot1 + pill2 + pill3;
        vec3 hi_col = mix(vec3(0.96, 0.99, 1.0), mix(accent, vec3(0.92, 1.0, 1.0), 0.45), clamp(pill2 / max(pill_sum, 0.0001), 0.0, 1.0));
        lay(o, hi_col, clamp(pill_sum * 0.72, 0.0, 0.86) * pod_cov);
        o.rgb += hi_col * clamp(pill_sum, 0.0, 1.0) * 0.22 * pod_cov * edge_fade;
    }

    return o;
}
