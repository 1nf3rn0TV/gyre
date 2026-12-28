float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) < 0.00001 && abs(y) < 0.00001) ? 0.00001 : x);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 plinth = vec3(0.071, 0.063, 0.051);
    vec3 vignette = vec3(0.032, 0.027, 0.022);
    vec3 col = mix(plinth, vignette, smoothstep(0.18, 1.55, r));

    // Warm museum display lighting falling across sedimentary limestone plinth
    float grain = fbm(p * 3.8 + vec2(1.1, -0.8));
    float lamp_pool = exp(-sq(length(p - vec2(-0.35, 0.42))) * 0.85);
    col += vec3(0.048, 0.040, 0.028) * (0.45 + 0.55 * grain) * lamp_pool;
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.0001) {
        return o;
    }

    float pop = max(open, 0.001);
    float open_glow = clamp(open, 0.0, 1.0);
    float r_u = r / pop;
    float px = 1.0 / max(radius, 1.0);
    float outer_fade = 1.0 - smoothstep(1.40, 1.65, r);

    // Spiraling ammonite slice field matching [wheel].open_turn = 0.50 and [wheel].twist = -0.58
    Slice s = slice_at(p, (1.0 - open) * 0.50 - 0.58 * (length(p) - 0.7));
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(s.angle / half_w, -1.0, 1.0);
    float abs_u = abs(u);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float arch_env = max(cos(u * 1.5707963), 0.0);

    // Exact perpendicular distance to curved spiral suture wall (compensating for twist slope -0.58)
    float twist_cos = 1.0 / sqrt(1.0 + sq(0.58 * r_u));
    float suture_d = (half_w - abs(s.angle)) * r_u * twist_cos;

    vec2 rad_dir = p / max(r, 0.0001);
    vec2 tan_dir = vec2(rad_dir.y, -rad_dir.x);

    float turn = (1.0 - open) * 0.50;
    float ct = cos(turn);
    float st = sin(turn);
    vec2 p_rot = vec2(ct * p.x + st * p.y, -st * p.x + ct * p.y) / pop;
    vec2 dir_rot = p_rot / max(length(p_rot), 0.0001);
    float ang_rot = safe_atan(dir_rot.y, dir_rot.x);

    // Shared FBM calls (strictly <= 5 total including ground)
    float f_lime = fbm(p_rot * 4.2 + vec2(-1.6, 2.3));
    float f_rock = fbm(dir_rot * 2.8 + vec2(4.2, -1.1));
    float f_grain = fbm(p_rot * 11.0 + vec2(0.9, -3.4));

    // Chiseled Jurassic limestone fossil nodule silhouette (seamless periodic harmonics)
    float slab_lobe = 0.056 * cos(3.0 * ang_rot - 0.55)
                    + 0.034 * sin(5.0 * ang_rot + 1.25)
                    + 0.020 * cos(7.0 * ang_rot - 0.40)
                    + (f_rock - 0.5) * 0.064;
    float matrix_r = 1.095 + slab_lobe + 0.028 * h_pop * arch_env;

    // Sculpted ribbed Ammonite outer keel rising proudly inside the limestone bed
    float rib_n = max(3.0, floor(s.width * 4.8 + 0.5));
    float rib_phase = (u * 0.5 + 0.5) * rib_n * TAU;
    float rib_wave = 0.5 + 0.5 * cos(rib_phase);
    float rib_slope = -sin(rib_phase);
    float keel_flute = 0.018 * clamp(rib_relief, 0.0, 1.6) * rib_wave;
    float ammo_r = 0.945 + 0.022 * arch_env + keel_flute + 0.054 * h_pop * arch_env;
    float inner_r = 0.396;

    float d_matrix = r_u - matrix_r;

    // Warm museum plinth shadow underneath limestone fossil specimen
    float shad = (1.0 - smoothstep(-0.04, 0.25, d_matrix)) * outer_fade * vis;
    lay(o, vec3(0.018, 0.014, 0.010), shad * (desktop ? 0.68 : 0.48));

    // Subtle warm golden museum spotlight aura on hovered ammonite sector
    if (h_pop > 0.01) {
        float aura = exp(-max(d_matrix, 0.0) * 12.5) * h_pop * arch_env * outer_fade * open_glow;
        o.rgb += mix(pyrite_col, accent, 0.55) * aura * 0.32;
    }

    // Mouse-guided warm museum halogen gallery spotlight
    vec2 lamp = mix(vec2(-0.56, 0.72), mouse, 0.84 * mouse_on);
    vec3 ldir = normalize(vec3(lamp - p, 1.02));
    vec3 vdir = normalize(vec3((mouse - p) * (0.58 * mouse_on), 1.0));
    vec3 hdir = normalize(ldir + vdir);

    // 1. Limestone Fossil Matrix Bed + Sculpted Pyritized Ammonite Whorl
    float d_body = max(d_matrix, inner_r - r_u);
    float body_cov = cover(d_body) * vis;
    if (body_cov > 0.0001) {
        float label_zone = 1.0 - smoothstep(0.10, 0.22, abs(r_u - 0.69));
        float rr = clamp(rib_relief, 0.0, 1.6);

        // --- Zone A: Chiseled Jurassic Limestone Fossil Matrix ---
        float strata = 0.5 + 0.5 * sin(p_rot.y * 18.0 + f_lime * 5.2);
        vec3 lime_nrm = normalize(vec3(rad_dir * (0.32 + (f_lime - 0.5) * 0.6) + tan_dir * ((f_grain - 0.5) * 0.55), 0.90));
        float l_ndl = clamp(dot(lime_nrm, ldir), 0.0, 1.0);

        vec3 lime_dark = limestone_col * 0.44;
        vec3 lime_mid = mix(limestone_col * 0.78, limestone_col * 1.12, strata * 0.55 + f_lime * 0.45);
        vec3 lime_col = mix(lime_dark, lime_mid, 0.32 + 0.68 * l_ndl);
        // Tiny dark calcite micro-pitting & warm ochre sedimentary staining
        lime_col *= (0.86 + 0.26 * f_grain);
        float edge_chip = (1.0 - smoothstep(0.0, 0.036, max(matrix_r - r_u, 0.0))) * (0.5 + 0.5 * l_ndl);
        lime_col += vec3(0.24, 0.21, 0.16) * edge_chip * 0.55;
        // Deep carved fossil excavation shadow hugging the ammonite outer keel
        float exc_shad = 1.0 - smoothstep(0.0, 0.068, max(r_u - ammo_r, 0.0));
        lime_col *= (1.0 - exc_shad * 0.58);

        // --- Zone B: Sculpted Ribbed Metallic-Gold Pyritized Ammonite Whorl ---
        float d_ammo = r_u - ammo_r;
        float ammo_cov = cover(d_ammo);

        vec3 col = lime_col;

        if (ammo_cov > 0.0001) {
            float whorl_t = clamp((r_u - inner_r) / max(ammo_r - inner_r, 0.01), 0.0, 1.0);
            // Convex tubular ammonite whorl profile + bold fluted transverse ribs
            float tube_slope = (whorl_t - 0.48) * 0.95;
            float rib_amp = (0.48 * rr) * smoothstep(0.06, 0.28, whorl_t) * (1.0 - 0.42 * label_zone);
            // Spiral tangent tilt blends curved ammonite ribs naturally along the negative twist
            vec2 sp_tan = normalize(tan_dir + rad_dir * (0.58 * r_u));
            vec2 sp_rad = vec2(-sp_tan.y, sp_tan.x);
            vec3 py_nrm = normalize(vec3(sp_tan * (rib_slope * rib_amp) + sp_rad * tube_slope, 0.88));

            float p_ndl = clamp(dot(py_nrm, ldir), 0.0, 1.0);
            float p_spec = pow(max(dot(py_nrm, hdir), 0.0), 30.0);
            float p_glint = pow(max(dot(py_nrm, hdir), 0.0), 76.0);
            float p_fres = pow(max(1.0 - clamp(dot(py_nrm, vdir), 0.0, 1.0), 0.0), 3.0);

            // Micro-crystalline metallic iron-pyrite sparkle
            float py_micro = 0.88 + 0.24 * f_grain;
            float rib_ao = mix(1.0, 0.62 + 0.42 * rib_wave, clamp(rr * 0.72, 0.0, 1.0));
            float whorl_ao = 0.72 + 0.28 * smoothstep(0.015, 0.11, suture_d);

            // Unpicked chamber: antique patinated dark bronze-marcasite with gleaming pyrite rib crests
            vec3 bronze_base = mix(patina_col * 0.50, mix(patina_col * 1.12, pyrite_col * 0.48, 0.42), p_ndl);
            vec3 unpicked_py = bronze_base * rib_ao * whorl_ao * py_micro;
            // Metallic brassy gold grazing highlights on raised fluted rib crests
            float crest_gold = pow(max(rib_wave, 0.0), 2.2) * (0.35 + 0.65 * p_ndl);
            unpicked_py += pyrite_col * crest_gold * 0.36 * (1.0 - 0.56 * label_zone);
            unpicked_py += mix(pyrite_col, vec3(1.0, 0.96, 0.82), 0.52) * (p_spec * 0.58 + p_glint * 0.85) * (1.0 - 0.54 * label_zone);
            unpicked_py += accent * p_fres * 0.18 * (1.0 - 0.5 * label_zone);
            // Lock deep bronze-umber contrast behind #fff5df text at label_radius
            unpicked_py = mix(unpicked_py, min(unpicked_py, vec3(0.20, 0.14, 0.075)), label_zone * 0.65);

            // Picked chamber: freshly burnished museum-lit fool's-gold metallic pyrite!
            vec3 gold_core = mix(pyrite_col * 1.08, vec3(1.0, 0.91, 0.62), 0.48);
            vec3 picked_py = mix(gold_core * 0.82, gold_core * 1.12, 0.42 + 0.58 * p_ndl);
            picked_py *= mix(0.86, 1.06, rib_wave * 0.55 + 0.45) * (0.88 + 0.12 * whorl_ao) * py_micro;
            picked_py += vec3(0.32, 0.28, 0.16) * (p_spec * 0.65 + p_glint * 0.75);

            vec3 ammo_col = mix(unpicked_py, picked_py, h);

            // Crisp ornate fluted ammonitic suture ridges along every curved spiral chamber wall
            // Strictly symmetric in suture_d + r_u (zero seam discontinuity across dividers!)
            float lobe_wobble = suture_filigree ? (0.011 * (0.5 + 0.5 * sin(r_u * 46.0)) * (0.65 + 0.35 * cos(r_u * 23.0))) : 0.0;
            float sut_w = 0.018 + lobe_wobble;
            float sut_mask = (1.0 - smoothstep(sut_w * 0.45, sut_w, suture_d)) * smoothstep(inner_r + 0.006, inner_r + 0.036, r_u);
            float sut_crest = 1.0 - smoothstep(0.0, sut_w * 0.55, suture_d);
            float sut_groove = (1.0 - smoothstep(sut_w * 0.70, sut_w * 1.55, suture_d)) * (1.0 - sut_mask);

            vec3 sut_col = mix(patina_col * 0.88, mix(pyrite_col * 1.15, vec3(1.0, 0.95, 0.78), 0.54), sut_crest * (0.55 + 0.45 * p_ndl));
            // Hover gilding tapers cleanly to 0 at suture_d == 0 so shared suture crest never jumps across dividers
            sut_col = mix(sut_col, mix(accent * 1.15, vec3(1.0, 0.97, 0.86), 0.58), h * 0.55 * smoothstep(0.0, sut_w * 0.75, suture_d));

            ammo_col = mix(ammo_col, ammo_col * 0.52, sut_groove * 0.72);
            ammo_col = mix(ammo_col, sut_col, sut_mask * 0.95);

            // Outer sculpted golden keel lip catching warm gallery light
            float keel_lip = 1.0 - smoothstep(0.0, 0.026, max(ammo_r - r_u, 0.0));
            ammo_col = mix(ammo_col, mix(pyrite_col * 1.18, vec3(1.0, 0.94, 0.76), 0.45), keel_lip * (0.45 + 0.35 * p_ndl + 0.20 * h * arch_env));

            col = mix(col, ammo_col, ammo_cov * 0.99);
        }

        lay(o, col, body_cov * 0.99);

        // Warm metallic pyrite glint along hovered fluted ribs
        if (h > 0.01 && ammo_cov > 0.01) {
            float rib_glint = pow(max(rib_wave, 0.0), 3.0) * smoothstep(0.02, 0.08, suture_d) * h * ammo_cov * body_cov * outer_fade * open_glow;
            o.rgb += mix(accent, vec3(1.0, 0.96, 0.80), 0.5) * rib_glint * 0.24;
        }
    }

    // Crisp chiseled limestone matrix rim highlight
    float rim_edge = (1.0 - smoothstep(0.0, max(px * 2.6, 0.009), abs(d_matrix))) * vis * outer_fade;
    lay(o, mix(limestone_col * 1.18, accent * 0.92, h * arch_env * 0.45), rim_edge * 0.78);

    // 2. Center Recessed Fossil Umbilicus Core (0.0 .. 0.396, zero s.id!)
    float d_core = r_u - inner_r;
    float core_cov = cover(d_core) * vis;
    if (core_cov > 0.0001) {
        float ang = safe_atan(p.x, p.y);
        vec3 core_col = mix(vec3(0.082, 0.068, 0.052), vec3(0.052, 0.042, 0.032), smoothstep(0.0, inner_r, r_u));
        core_col *= (0.90 + 0.18 * f_lime);

        // Coiled inner pyritized ammonite embryonic whorl hugging the outer umbilicus ledge (integer freq = 1.0 -> seamless!)
        float log_r = log(max(r_u, 0.025));
        float whorl_curve = abs(sin((log_r * 4.2 - ang + (1.0 - open) * 0.50) * 0.5));
        float spiral_ridge = 1.0 - smoothstep(0.14, 0.50, whorl_curve);
        float whorl_env = smoothstep(0.24, 0.37, r_u) * (1.0 - smoothstep(inner_r - 0.03, inner_r, r_u));
        core_col += mix(pyrite_col * 0.72, accent * 0.65, 0.45) * spiral_ridge * whorl_env * 0.36;

        lay(o, core_col, core_cov * 0.99);
    }

    // Burnished golden umbilicus collar & warm museum pyrite progress_arc
    float inner_bezel = (1.0 - smoothstep(0.004, 0.016, abs(d_core))) * vis;
    lay(o, mix(pyrite_col, accent, 0.58), inner_bezel * 0.92);

    float prog = progress_arc(p, 0.396 * pop, 0.017) * vis;
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.96, 0.82), 0.44);
        lay(o, prog_col, prog * 0.99);
        o.rgb += pyrite_col * prog * 0.34 * outer_fade * open_glow;
    }

    return o;
}
