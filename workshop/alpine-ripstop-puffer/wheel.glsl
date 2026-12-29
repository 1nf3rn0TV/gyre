float sq(float x) {
    return x * x;
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

float ripstop_weave(vec2 q, float px) {
    float aa = 1.0 - smoothstep(0.0032, 0.015, px);
    vec2 cell = abs(fract(q * 28.0) - 0.5);
    float rib_x = 1.0 - smoothstep(0.41, 0.49, cell.x);
    float rib_y = 1.0 - smoothstep(0.41, 0.49, cell.y);
    float grid = max(1.0 - rib_x, 1.0 - rib_y);
    float micro = (noise(q * 72.0) - 0.5) * 0.25;
    return (grid * 0.65 + micro * 0.35) * aa;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.067, 0.078, 0.098);
    float overcast = exp(-sq(length(p - vec2(-0.24, 0.34))) * 0.58);
    vec3 col = base * (0.78 + 0.34 * overcast);
    if (ripstop_grid) {
        float rg = ripstop_weave(p * 1.1, 0.004);
        col += vec3(0.014, 0.017, 0.022) * rg;
    }
    float vig = 1.0 - smoothstep(0.38, 1.85, r) * 0.22;
    return clamp(col * vig, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float appear = smoothstep(0.0, 0.14, open);
    if (appear <= 0.0001) {
        return o;
    }
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float px = 1.0 / max(radius, 1.0);

    float turn = (1.0 - open) * 0.3491;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float sgn_a = (s.angle >= 0.0) ? 1.0 : -1.0;
    float d_div = max(half_w - abs(s.angle), 0.0) * r;
    float edge_taper = smoothstep(0.005, 0.020, d_div);
    float heat_s = clamp(s.heat, 0.0, 1.0);

    vec2 q = rot2(-turn) * p;
    vec2 rdir = p / max(r, 0.0001);
    // Clockwise tangent matching positive s.angle direction
    vec2 tdir = vec2(rdir.y, -rdir.x);

    float r_hub = 0.418;
    float r_in = 0.434;

    // Count-adaptive scalloped down-baffle outer profile (exact match at every divider u = 1.0)
    float arch_u = 1.0 - u * u;
    float notch_amp = mix(0.030, 0.018, smoothstep(4.0, 12.0, count)) * clamp(loft, 0.3, 1.5);
    float hover_pop = 0.015 * heat_s * sq(arch_u);
    float r_out = 0.976 + notch_amp * arch_u + hover_pop;

    // Soft floating technical drop shadow
    vec2 sp = p - vec2(0.018, -0.032);
    float sh_alpha = (1.0 - smoothstep(0.92, 1.25, length(sp))) * 0.44 * fade_out * appear;
    lay(o, vec3(0.02, 0.024, 0.032), sh_alpha);

    // Subtle matte shell rim lift on pure-black desktops
    float rim_sep = smoothstep(r_out - 0.018, r_out, r) * (1.0 - smoothstep(r_out - 0.003, r_out + 0.010, r));
    lay(o, vec3(0.30, 0.34, 0.40), rim_sep * 0.36 * fade_out * appear);

    // Quilted down-filled ripstop nylon baffle ring
    float ring_mask = cover(r - r_out);
    if (ring_mask > 0.0001) {
        float loft_k = clamp(loft, 0.3, 1.5);
        float vr = clamp((r - r_in) / max(r_out - r_in, 0.001), 0.0, 1.0);
        float hr_sin = sin(vr * 3.14159265);
        float ha_cos = cos(u * 1.5707963);

        // Plump down-filled baffle dome with calm broad crown across label_radius
        float hr = pow(max(hr_sin, 0.0), 0.56);
        float ha = pow(max(ha_cos, 0.0), 0.52);
        float h_pillow = hr * ha;

        // Analytical 3D baffle normal for satin-matte technical shell shading
        float dhr_dr = cos(vr * 3.14159265) * 1.65 * pow(max(hr_sin, 0.02), -0.44) * ha;
        float dha_du = -sin(u * 1.5707963) * 1.15 * pow(max(ha_cos, 0.02), -0.48) * hr * sgn_a;
        // Scale angular slope gracefully so narrow counts (10..12) and wide counts (2..4) both look plush
        float ang_scale = clamp(0.45 / max(half_w * r, 0.08), 0.45, 1.45);
        vec2 grad_xy = clamp(rdir * dhr_dr * 0.38 + tdir * dha_du * 0.34 * ang_scale, vec2(-1.4), vec2(1.4)) * loft_k;
        vec3 n_baf = normalize(vec3(-grad_xy.x, -grad_xy.y, 1.0));

        vec3 l_vec = normalize(vec3(-0.46, 0.68, 0.57));
        vec3 h_vec = normalize(l_vec + vec3(0.0, 0.0, 1.0));
        float ndl = max(dot(n_baf, l_vec), 0.0);
        // Broad soft satin-matte nylon specular sheen
        float satin_spec = pow(max(dot(n_baf, h_vec), 0.0), 14.0);
        float fresnel = pow(max(1.0 - n_baf.z, 0.0), 2.2);

        // Subtle quilted pinch crease occlusion tucked at baffle edges
        float ao = mix(0.42, 1.0, smoothstep(0.0, 0.36, h_pillow));
        float rip = ripstop_grid ? ripstop_weave(q, px) : 0.0;

        // Unpicked matte slate-charcoal nylon baffle
        vec3 slate_col = shell_col * (0.58 + 0.54 * ndl) * ao;
        slate_col += vec3(0.18, 0.21, 0.26) * satin_spec * (0.48 + 0.22 * rip);
        slate_col += vec3(0.09, 0.11, 0.14) * fresnel * 0.42 * ao;
        slate_col *= (1.0 + 0.065 * rip);

        // Picked baffle: crisp alpine safety-orange technical shell (tapered cleanly inside stitch seam)
        float baf_zone = smoothstep(r_in - 0.002, r_in + 0.012, r);
        float pick_amt = heat_s * edge_taper * baf_zone;

        vec3 orange_col = accent * (0.78 + 0.32 * ndl) * mix(0.60, 1.0, ao);
        orange_col += vec3(0.40, 0.21, 0.08) * satin_spec * (0.56 + 0.20 * rip);
        orange_col += vec3(0.24, 0.12, 0.04) * fresnel * 0.34 * ao;
        orange_col *= (1.0 + 0.05 * rip);

        vec3 col = mix(slate_col, orange_col, pick_amt);

        // Clean count-adaptive quilted baffle stitch seam at EVERY slice divider
        float div_zone = smoothstep(r_in - 0.004, r_in + 0.010, r) * (1.0 - smoothstep(r_out - 0.010, r_out, r));
        float seam_trench = (1.0 - smoothstep(0.0018, 0.0075, d_div)) * div_zone;
        col = mix(col, seam_col, seam_trench * 0.94);

        // Crisp tonal technical lock-stitch dashes embedded in each divider channel
        float st_phase = fract(r * 30.0) - 0.5;
        float d_st = length(vec2(d_div, max(abs(st_phase) - 0.24, 0.0) / 30.0)) - 0.0022;
        float st_m = cover(d_st) * div_zone;
        col = mix(col, vec3(0.32, 0.36, 0.42), st_m * 0.58);

        // Outer bound ripstop edge seam trim
        float edge_bind = smoothstep(r_out - 0.018, r_out - 0.006, r);
        col = mix(col, mix(seam_col, shell_col, 0.38) * (0.85 + 0.25 * ndl), edge_bind * 0.65);

        // Crisp inner collar quilt tuck at r = r_in
        float in_tuck = 1.0 - smoothstep(0.002, 0.009, abs(r - r_in));
        col = mix(col, seam_col, in_tuck * 0.90);

        lay(o, clamp(col, 0.0, 1.0), ring_mask * appear);
    }

    // Welded TPU technical collar bezel (r = 0.402..0.436)
    float d_tpu = abs(r - r_hub) - 0.016;
    float tpu_m = cover(d_tpu);
    if (tpu_m > 0.0001) {
        float tt = clamp((r - (r_hub - 0.016)) / 0.032, 0.0, 1.0);
        float tz = sqrt(max(1.0 - sq(tt * 2.0 - 1.0), 0.0));
        float key_l = dot(rdir, normalize(vec2(-0.46, 0.68)));
        vec3 tpu_col = mix(seam_col, shell_col, 0.42) * (0.76 + 0.38 * tz);
        tpu_col += vec3(0.18, 0.21, 0.26) * pow(max(tz, 0.0), 5.0) * (0.45 + 0.55 * max(key_l, 0.0));
        lay(o, tpu_col, tpu_m * appear);
    }

    // Clean matte technical softshell central hub (r = 0.0..0.404, spotless for text_center)
    float hub_mask = cover(r - (r_hub - 0.014));
    if (hub_mask > 0.0001) {
        float hub_l = clamp(0.5 + 0.5 * dot(p * 1.9, normalize(vec2(-0.46, 0.68))), 0.0, 1.0);
        float rip_h = ripstop_grid ? ripstop_weave(q * 1.08, px) : 0.0;
        vec3 hub_col = mix(seam_col, shell_col, 0.48) * (0.82 + 0.24 * hub_l);
        hub_col *= (1.0 + 0.055 * rip_h);

        // Subtle heat-welded inner hairline ring at r = 0.384
        float weld_ring = 1.0 - smoothstep(0.0018, 0.0055, abs(r - 0.384));
        hub_col = mix(hub_col, shell_col * 1.38, weld_ring * 0.45);

        float pulse = 0.5 + 0.5 * sin(time * speed * 2.2);
        hub_col += accent * (0.04 * progress * (0.75 + 0.25 * pulse));

        lay(o, clamp(hub_col, 0.0, 1.0), hub_mask * appear);
    }

    // High-vis safety-orange welded technical progress arc embedded in the TPU collar
    float arc = progress_arc(p, r_hub, 0.014);
    if (arc > 0.0001) {
        vec3 arc_col = mix(accent, vec3(1.0, 0.86, 0.64), 0.24);
        lay(o, arc_col, arc * appear);
        o.rgb += arc_col * (arc * 0.24 * appear * fade_out);
    }

    return o;
}
