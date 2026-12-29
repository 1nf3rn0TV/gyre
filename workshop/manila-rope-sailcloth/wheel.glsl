float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 0.0001) ? 0.0001 : x);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

float sailcloth_grain(vec2 q, float px) {
    float aa = 1.0 - smoothstep(0.0035, 0.015, px);
    float warp = 0.5 + 0.5 * sin(q.x * 150.0);
    float weft = 0.5 + 0.5 * sin(q.y * 150.0);
    float tex = (warp * 0.5 + weft * 0.5) - 0.5;
    float duck = (noise(q * 34.0) - 0.5) * 0.30;
    return (tex * 0.65 + duck * 0.35) * aa;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.043, 0.078, 0.141);
    float beam = exp(-sq(length(p - vec2(-0.22, 0.32))) * 0.56);
    vec3 col = base * (0.76 + 0.38 * beam);
    if (canvas_weave) {
        float cg = sailcloth_grain(p * 1.1, 0.004);
        col += vec3(0.018, 0.026, 0.040) * cg;
    }
    float vig = 1.0 - smoothstep(0.38, 1.85, r) * 0.24;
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

    float turn = (1.0 - open) * 0.4712;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float d_div = max(half_w - abs(s.angle), 0.0) * r;
    float edge_taper = smoothstep(0.006, 0.020, d_div);
    float heat_s = clamp(s.heat, 0.0, 1.0);

    vec2 q = rot2(-turn) * p;
    vec2 rdir = p / max(r, 0.0001);
    vec2 tdir = vec2(rdir.y, -rdir.x);
    vec2 light_dir = normalize(vec2(-0.48, 0.80));
    float key_l = dot(rdir, light_dir);

    float r_rope_mid = 0.962;
    float w_rope = 0.052;
    float r_canvas_out = 0.928;
    float r_hub = 0.416;

    // Grounded maritime drop shadow
    vec2 sp = p - vec2(0.018, -0.032);
    float sh_alpha = (1.0 - smoothstep(0.95, 1.28, length(sp))) * 0.46 * fade_out * appear;
    lay(o, vec3(0.015, 0.024, 0.042), sh_alpha);

    // 1. Clean navy canvas sailcloth disc (r = 0.0..0.928)
    float canvas_mask = cover(r - r_canvas_out);
    if (canvas_mask > 0.0001) {
        float cg = canvas_weave ? sailcloth_grain(q, px) : 0.0;
        float sky_l = clamp(0.5 + 0.5 * dot(p, light_dir), 0.0, 1.0);

        vec3 navy = navy_col * (0.84 + 0.24 * sky_l);
        navy += vec3(0.06, 0.08, 0.12) * cg;

        // Calm label bed around label_radius = 0.675
        float calm = exp(-sq((r - 0.675) / 0.135));
        navy *= mix(1.0, 0.93, calm);

        // Crisp nautical signal-yellow picked panel (strictly tapered inside sail seams)
        float panel_zone = smoothstep(r_hub + 0.010, r_hub + 0.024, r);
        float pick_amt = heat_s * edge_taper * panel_zone;

        vec3 sig_y = accent * (0.88 + 0.16 * sky_l + 0.06 * (1.0 - u * u));
        sig_y += vec3(0.08, 0.07, 0.03) * cg * 0.65;

        vec3 col = mix(navy, sig_y, pick_amt);

        // Flat-felled sailmaker's radial panel seams (symmetric, count-adaptive 2..12)
        float seam_zone = smoothstep(r_hub + 0.014, r_hub + 0.026, r) * (1.0 - smoothstep(0.800, 0.814, r));
        float seam_fold = (1.0 - smoothstep(0.0018, 0.0068, d_div)) * seam_zone;
        col = mix(col, navy_col * 0.36, seam_fold * 0.78);

        // Twin subtle white sailmaker's stitch lines flanking each divider seam
        float st_r = fract(r * 34.0) - 0.5;
        float d_twin = length(vec2(abs(d_div - 0.0105), max(abs(st_r) - 0.22, 0.0) / 34.0)) - 0.0019;
        float twin_m = cover(d_twin) * seam_zone;
        col = mix(col, mix(vec3(0.88, 0.90, 0.94), vec3(0.24, 0.22, 0.12), pick_amt), twin_m * 0.55);

        // Soft cast shadow on canvas directly tucked under the manila rope torus
        float rope_cast = smoothstep(0.878, 0.920, r);
        col *= mix(1.0, 0.44, rope_cast);

        lay(o, clamp(col, 0.0, 1.0), canvas_mask * appear);
    }

    // 2. Brushed-brass sail grommets positioned cleanly AT every slice divider (count-adaptive 2..12)
    float r_grom = 0.848;
    float ang_from_div = (s.angle >= 0.0) ? (s.angle - half_w) : (s.angle + half_w);
    vec2 g_local = vec2(r * sin(ang_from_div), r * cos(ang_from_div) - r_grom);
    float g_dist = length(g_local);
    if (g_dist < 0.062) {
        // Rotate grommet local coords into global screen space so shadow and specular share unified sky light
        float ca = cos(ang_from_div);
        float sa = sin(ang_from_div);
        vec2 div_rad = vec2(rdir.x * ca - rdir.y * sa, rdir.x * sa + rdir.y * ca);
        vec2 div_tan = vec2(div_rad.y, -div_rad.x);
        vec2 g_scr = div_tan * g_local.x + div_rad * g_local.y;

        // Subtle unified cast shadow around brass grommet flange
        float g_sh = (1.0 - smoothstep(0.032, 0.056, length(g_scr - vec2(0.004, -0.005)))) * 0.48;
        lay(o, vec3(0.02, 0.035, 0.065), g_sh * canvas_mask * appear);

        // Outer brushed-brass eyelet flange (r = 0.019..0.039)
        float g_outer = cover(g_dist - 0.039);
        if (g_outer > 0.0001) {
            vec2 g_dir = g_scr / max(g_dist, 0.0001);

            float flange_t = clamp((g_dist - 0.019) / 0.020, 0.0, 1.0);
            float f_arch = sin(flange_t * 3.14159265);
            float f_tilt = (flange_t * 2.0 - 1.0);

            // Brushed radial anisotropic satin highlight
            float g_ang = safe_atan(g_scr.y, g_scr.x);
            float brush = 0.90 + 0.10 * sin(g_dist * 460.0 + sin(g_ang * 6.0) * 0.4);
            float aniso_l = 0.55 + 0.45 * dot(g_dir, light_dir);
            float spec = pow(max(0.5 + 0.5 * dot(g_dir, light_dir), 0.0), 5.0) * f_arch;

            vec3 b_col = brass_col * (0.52 + 0.56 * aniso_l * (0.62 + 0.38 * f_arch)) * brush;
            b_col += vec3(0.46, 0.38, 0.22) * spec * 0.65;
            b_col *= mix(0.72, 1.0, 1.0 - 0.35 * abs(f_tilt));

            // Recessed dark marine bore inside eyelet (g_dist < 0.019)
            float bore_m = cover(g_dist - 0.019);
            vec3 bore_col = vec3(0.035, 0.055, 0.095) * (0.75 + 0.35 * max(-dot(g_dir, light_dir), 0.0));
            vec3 grom_c = mix(b_col, bore_col, bore_m);

            // Crisp specular rim on inner lip of brass eyelet
            float lip = 1.0 - smoothstep(0.0015, 0.0045, abs(g_dist - 0.0195));
            grom_c += vec3(0.32, 0.26, 0.14) * lip * (0.45 + 0.55 * max(-dot(g_dir, light_dir), 0.0));

            lay(o, clamp(grom_c, 0.0, 1.0), g_outer * appear);
        }
    }

    // 3. Sculpted three-strand twisted natural manila rope torus border (36 even-integer lays -> zero seam)
    float a_cw = safe_atan(p.x, p.y) - turn;
    float n_lay = 36.0;
    float scallop_out = 0.0085 * abs(sin(0.5 * (a_cw * n_lay + 1.65)));
    float scallop_in = 0.0075 * abs(sin(0.5 * (a_cw * n_lay - 1.65)));
    float r_rope_out = r_rope_mid + w_rope - 0.0085 + scallop_out;
    float r_rope_in = r_rope_mid - w_rope + 0.0075 - scallop_in;

    float d_rope = max(r - r_rope_out, r_rope_in - r);
    float rope_mask = cover(d_rope);
    if (rope_mask > 0.0001) {
        float r_c = 0.5 * (r_rope_in + r_rope_out);
        float r_hw = max(0.5 * (r_rope_out - r_rope_in), 0.001);
        float vn = clamp((r - r_c) / r_hw, -1.0, 1.0);
        float z_tube = sqrt(max(1.0 - vn * vn, 0.0));

        // Helical 3-strand twist phase across the torus tube
        float phi = a_cw * n_lay + vn * 1.65;
        float half_phi = 0.5 * phi;
        float s_sin = sin(half_phi);
        float s_arch = abs(s_sin);
        float s_slope = cos(half_phi) * ((s_sin >= 0.0) ? 1.0 : -1.0);

        // Combine torus curvature and helical strand pillow curvature into 3D normal
        vec2 strand_grad = rdir * (vn * 0.92 - s_slope * 0.34) - tdir * (s_slope * 0.62);
        vec3 n_rope = normalize(vec3(strand_grad.x, strand_grad.y, max(z_tube * (0.45 + 0.55 * s_arch), 0.12)));

        vec3 l_vec = normalize(vec3(-0.48, 0.78, 0.42));
        float ndl = max(dot(n_rope, l_vec), 0.0);
        float wrap_l = clamp(0.45 + 0.55 * dot(n_rope, l_vec), 0.0, 1.0);

        // Inter-strand crevice ambient occlusion & fine natural hemp fibers running along each strand
        float crevice_ao = smoothstep(0.03, 0.34, s_arch);
        float fibers = 0.91 + 0.09 * sin(phi * 4.0 + vn * 10.0) + 0.05 * sin(phi * 9.0 - vn * 16.0);
        vec2 p_per = vec2(cos(a_cw), sin(a_cw));
        float hemp_var = (noise(p_per * 9.0 + vec2(vn * 4.0, 1.5)) - 0.5) * 0.12;

        vec3 r_shade = rope_col * (0.34 + 0.78 * wrap_l) * (0.38 + 0.62 * crevice_ao) * fibers;
        r_shade += vec3(0.24, 0.18, 0.10) * pow(max(ndl, 0.0), 3.0) * crevice_ao * z_tube * 0.45;
        r_shade += rope_col * hemp_var;

        // Subtle sunlit rim and dark outer hemp outline so manila rope reads crisply over both black and white desktops
        float rim_hi = pow(max(1.0 - z_tube, 0.0), 2.0) * (0.4 + 0.6 * max(key_l, 0.0));
        r_shade += vec3(0.22, 0.18, 0.12) * rim_hi * 0.32;
        r_shade *= mix(0.66, 1.0, smoothstep(0.0, 0.36, z_tube));

        lay(o, clamp(r_shade, 0.0, 1.0), rope_mask * appear);
    }

    // 4. Turned brushed-brass central hub bezel (r = 0.402..0.428)
    float d_hub_brass = abs(r - r_hub) - 0.0125;
    float hb_m = cover(d_hub_brass);
    if (hb_m > 0.0001) {
        float bt = clamp((r - (r_hub - 0.0125)) / 0.025, 0.0, 1.0);
        float b_arch = sin(bt * 3.14159265);
        float brush_h = 0.94 + 0.06 * sin(r * 520.0);
        float aniso_h = 0.56 + 0.44 * max(0.5 + 0.5 * key_l, 0.0);
        vec3 b_col = brass_col * (0.58 + 0.48 * aniso_h * (0.58 + 0.42 * b_arch)) * brush_h;
        b_col += vec3(0.36, 0.30, 0.18) * pow(max(0.5 + 0.5 * key_l, 0.0), 4.0) * b_arch * 0.42;
        lay(o, clamp(b_col, 0.0, 1.0), hb_m * appear);
    }

    // 5. Calm deep navy sailcloth central hub (r = 0.0..0.404, spotless for text_center)
    float hub_mask = cover(r - (r_hub - 0.011));
    if (hub_mask > 0.0001) {
        float cg_h = canvas_weave ? sailcloth_grain(q * 1.1, px) : 0.0;
        float hub_l = clamp(0.5 + 0.5 * dot(p * 1.8, light_dir), 0.0, 1.0);
        vec3 hub_col = navy_col * vec3(0.60, 0.64, 0.70) * (0.82 + 0.24 * hub_l);
        hub_col += vec3(0.04, 0.06, 0.09) * cg_h * 0.7;

        // Subtle crisp stitched inner collar ring at r = 0.386
        float st_ring = 1.0 - smoothstep(0.0018, 0.0052, abs(r - 0.386));
        hub_col = mix(hub_col, brass_col * 0.65, st_ring * 0.38);

        float pulse = 0.5 + 0.5 * sin(time * speed * 2.1);
        hub_col += accent * (0.04 * progress * (0.75 + 0.25 * pulse));

        lay(o, clamp(hub_col, 0.0, 1.0), hub_mask * appear);
    }

    // Crisp nautical signal-yellow progress arc seated cleanly along the brass hub ring
    float arc = progress_arc(p, r_hub, 0.014);
    if (arc > 0.0001) {
        vec3 arc_col = mix(accent, vec3(1.0, 0.96, 0.76), 0.30);
        lay(o, arc_col, arc * appear);
        o.rgb += arc_col * (arc * 0.22 * appear * fade_out);
    }

    return o;
}
