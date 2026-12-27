float safe_atan(float y, float x) {
    return atan(y, (abs(x) < 0.00001 && abs(y) < 0.00001) ? 0.00001 : x);
}

vec3 nacre_palette(float t) {
    // Mother-of-pearl aragonite thin-film: rose-pearl, seafoam-opal, champagne, pale-violet
    return 0.62 + 0.36 * cos(TAU * (t + vec3(0.02, 0.31, 0.64)));
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 slate = vec3(0.051, 0.075, 0.102);
    vec3 trench = vec3(0.024, 0.036, 0.052);
    vec3 col = mix(slate, trench, smoothstep(0.18, 1.55, r));

    // Gentle sunlit reef caustics across pelagic slate
    float c1 = fbm(p * 2.5 + vec2(time * 0.06, -time * 0.04));
    float ripple = pow(max(0.5 + 0.5 * sin(r * 14.0 - time * 0.55 + c1 * 5.0), 0.0), 4.0);
    col += vec3(0.045, 0.088, 0.110) * ripple * (1.0 - smoothstep(0.55, 1.65, r));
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
    float r_u = r / pop;
    float outer_fade = 1.0 - smoothstep(1.24, 1.63, r);
    float px = 1.0 / max(radius, 1.0);

    // Curved golden-spiral slice field matching [wheel].open_turn = 0.52 and [wheel].twist = 0.62
    Slice s = slice_at(p, (1.0 - open) * 0.52 + 0.62 * (length(p) - 0.7));
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(s.angle / half_w, -1.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    // Exact perpendicular distance to curved spiral septum wall (compensating for spiral slope k*r)
    float twist_cos = 1.0 / sqrt(1.0 + (0.62 * r_u) * (0.62 * r_u));
    float septum_d = (half_w - abs(s.angle)) * r_u * twist_cos;

    // 1 shared organic shell grain FBM call
    float f_shell = fbm(p * 4.6 + vec2(0.8, -1.4));

    // Sculpted Nautilus outer calcareous shell lip with smooth spiral chamber arcs & coral ridges
    float chamber_step = 0.044 * smoothstep(-1.0, 0.68, u) * (1.0 - smoothstep(0.68, 1.0, u));
    float arch_env = max(cos(u * 1.5707963), 0.0);
    float arch_swell = 0.028 * arch_env;
    float coral_flute = 0.015 * ridge_depth * sin(u * 18.84955 + f_shell * 2.2);
    float outer_r = 1.015 + chamber_step + arch_swell + coral_flute + 0.060 * h_pop * arch_env;
    float d_shell = r_u - outer_r;
    float inner_r = 0.390;

    // Soft oceanic shadow under shell specimen
    float shad = (1.0 - smoothstep(-0.04, 0.25, d_shell)) * outer_fade * vis;
    lay(o, vec3(0.018, 0.024, 0.034), shad * (desktop ? 0.64 : 0.48));

    // Warm opalescent pearl aura around picked chamber rim
    if (h_pop > 0.01) {
        float aura = exp(-max(d_shell, 0.0) * 13.0) * h_pop * outer_fade * vis;
        o.rgb += mix(accent, coral_rim, 0.35) * aura * 0.34;
    }

    // 1. Cross-Sectioned Chambered Nautilus Body
    float shell_cov = cover(d_shell) * vis;
    if (shell_cov > 0.0001) {
        float edge_in = max(outer_r - r_u, 0.0);
        float label_zone = 1.0 - smoothstep(0.11, 0.23, abs(r_u - 0.70));

        // 3D Concave Chamber Dish Normal (curving smoothly inward across u and radially)
        vec2 rad_dir = p / max(r, 0.0001);
        vec2 tan_dir = vec2(rad_dir.y, -rad_dir.x);
        // Spiral tangent tilt blends radial & tangential axes along the curved septum
        float bowl_u = -sin(u * 2.85) * 0.48;
        float bowl_r = -sin(clamp((r_u - inner_r) / max(outer_r - inner_r, 0.01), 0.0, 1.0) * 3.14159265) * 0.25;
        float growth_grooves = sin(r_u * 82.0 + f_shell * 6.5) * 0.06;
        vec3 nrm = normalize(vec3(tan_dir * bowl_u + rad_dir * (bowl_r + growth_grooves), 1.0));

        // Mouse-driven studio lamp lighting & Fresnel viewing vector
        vec2 lamp_pos = mix(vec2(-0.55, 0.68), mouse, 0.82 * mouse_on);
        vec3 ldir = normalize(vec3(lamp_pos - p, 1.05));
        vec3 vdir = normalize(vec3((mouse - p) * (0.65 * mouse_on), 1.0));
        vec3 hdir = normalize(ldir + vdir);
        float ndl = clamp(dot(nrm, ldir), 0.0, 1.0);
        float ndv = clamp(dot(nrm, vdir), 0.0, 1.0);
        float spec = pow(max(dot(nrm, hdir), 0.0), 22.0);

        // Mother-of-pearl aragonite thin-film iridescence
        float film_phase = 0.18 + (1.0 - ndv) * 0.78 * pearl_sheen
                         + r_u * 0.52 + u * 0.24
                         + f_shell * 0.36
                         + 0.05 * sin(time * 0.65 + s.id * 0.9);
        vec3 opal = nacre_palette(film_phase);

        // Concave baked chamber shadow (deep warm sepia occlusion hugging the trailing septum)
        float concave_ao = 0.66 + 0.34 * smoothstep(0.015, 0.13, septum_d);
        float spiral_shade = 0.84 + 0.16 * smoothstep(-0.9, 0.6, u);
        float nacre_striations = 0.94 + 0.06 * sin(r_u * 96.0 + f_shell * 7.0);

        // Unpicked chamber: deep smoked abalone-nacre slate with liquid pearlescent shimmer
        vec3 unpicked = mix(nacre_base * 0.42, nacre_base * 0.78, ndl);
        unpicked = mix(unpicked, opal * mix(nacre_base * 1.45, vec3(0.45, 0.72, 0.82), 0.42), clamp(0.32 * pearl_sheen, 0.0, 0.62) * (1.0 - 0.48 * label_zone));
        unpicked *= concave_ao * spiral_shade * nacre_striations;
        unpicked += opal * spec * 0.32 * (1.0 - 0.55 * label_zone);
        // Guarantee high contrast behind ivory text (#faf3e6) at label_radius
        unpicked = mix(unpicked, min(unpicked, vec3(0.18, 0.27, 0.35)), label_zone * 0.60);

        // Picked chamber: radiant sunlit Mother-of-Pearl Champagne & Rose-Opal
        vec3 picked_core = mix(vec3(0.95, 0.90, 0.80), accent, 0.34);
        vec3 picked = mix(picked_core, mix(picked_core, opal * 1.05, 0.52), clamp(0.45 * pearl_sheen, 0.0, 0.72));
        picked *= (0.88 + 0.14 * ndl) * (0.86 + 0.14 * concave_ao) * nacre_striations;
        picked += vec3(0.18, 0.16, 0.12) * spec;

        vec3 body_col = mix(unpicked, picked, h);

        // Outer calcareous coral-ridged shell wall with Nautilus flame-stripe growth bands
        float wall_w = 0.114 + 0.014 * ridge_depth * sin(u * 18.84955 + f_shell * 2.2);
        float wall_mask = 1.0 - smoothstep(wall_w - 0.022, wall_w + 0.008, edge_in);
        float ridge_wave = 0.5 + 0.5 * sin(u * 18.84955 + edge_in * 14.0 + f_shell * 2.2);
        float flame_band = smoothstep(0.35, 0.72, sin(u * 9.424778 - edge_in * 26.0 + f_shell * 4.0));
        vec3 shell_ivory = vec3(0.84, 0.77, 0.66);
        vec3 wall_col = mix(shell_ivory * 0.76, coral_rim, flame_band * 0.72);
        // Sculpted calcareous ridge highlight & shadow relief
        float ridge_shade = mix(1.0, 0.74 + 0.44 * ridge_wave, clamp(ridge_depth, 0.0, 1.5) * 0.75);
        wall_col *= ridge_shade * (0.78 + 0.32 * ndl);
        wall_col = mix(wall_col, mix(wall_col, accent * 1.15, 0.40), h);
        // Crisp dark inner nacre-to-wall shadow groove & pearlescent suture fillet at septum-wall corners
        float wall_groove = 1.0 - smoothstep(0.004, 0.018, abs(edge_in - wall_w));
        float suture_corner = (1.0 - smoothstep(0.0, 0.055, septum_d)) * (1.0 - smoothstep(0.0, 0.052, abs(edge_in - wall_w)));
        body_col = mix(body_col, vec3(0.08, 0.06, 0.05), wall_groove * 0.58);
        body_col = mix(body_col, mix(vec3(0.96, 0.91, 0.82), opal, 0.42), suture_corner * (0.48 + 0.32 * h));
        body_col = mix(body_col, wall_col, wall_mask * 0.96);

        // Subtle sculpted calcareous coral-ridge rim notches along outer crest
        float crest_band = 1.0 - smoothstep(0.0, 0.036, edge_in);
        float coral_tooth = pow(max(ridge_wave, 0.0), 2.4) * crest_band * clamp(ridge_depth, 0.0, 1.5);
        body_col += mix(coral_rim * 0.45, vec3(1.0, 0.94, 0.84), 0.55) * coral_tooth * (0.28 + 0.25 * h);

        // Curved porcelain-ivory golden-spiral septum walls (exact uniform thickness via septum_d)
        float sep_w = 0.024;
        float sep_mask = (1.0 - smoothstep(sep_w * 0.48, sep_w, septum_d)) * smoothstep(inner_r - 0.01, inner_r + 0.03, r_u);
        float sep_ridge = 1.0 - smoothstep(0.0, sep_w * 0.55, septum_d);
        float sep_crease = 1.0 - smoothstep(sep_w * 0.65, sep_w * 1.55, septum_d);
        vec3 sep_col = mix(vec3(0.68, 0.60, 0.50), mix(vec3(0.99, 0.95, 0.87), opal, 0.28), sep_ridge);
        // Fine pearlescent glaze glint sliding along curved septum crests with mouse light
        float sep_glint = pow(max(ndl, 0.0), 4.0) * sep_ridge * (0.42 + 0.58 * h);
        sep_col += mix(opal, vec3(1.0, 0.97, 0.90), 0.5) * sep_glint * 0.34;
        sep_col = mix(sep_col, mix(accent * 1.15, vec3(1.0, 0.97, 0.88), 0.55), h * 0.65);

        body_col = mix(body_col, body_col * 0.58, sep_crease * (1.0 - sep_mask) * 0.65);
        body_col = mix(body_col, sep_col, sep_mask * 0.96);

        // Pearl siphuncle tube & beads piercing every curved septum wall seamlessly
        if (siphuncle_on) {
            float siph_r = 0.505;
            float tube_line = (1.0 - smoothstep(0.003, 0.012, abs(r_u - siph_r))) * (1.0 - sep_mask);
            body_col = mix(body_col, mix(accent * 0.72, opal, 0.42), tube_line * (0.42 + 0.28 * h));

            // Seamless pearl cabochon centered directly on (septum_d == 0, r_u == siph_r)
            float bead_d = length(vec2(septum_d, r_u - siph_r));
            float bead_rad = 0.027;
            float bead_cov = 1.0 - smoothstep(bead_rad * 0.72, bead_rad, bead_d);
            float bead_hi = 1.0 - smoothstep(0.0, bead_rad * 0.58, length(vec2(septum_d - 0.005, (r_u - siph_r) - 0.007)));
            float bead_ring = 1.0 - smoothstep(0.002, 0.009, abs(bead_d - bead_rad));
            vec3 bead_col = mix(vec3(0.76, 0.72, 0.68), mix(vec3(1.0, 0.98, 0.93), opal, 0.35), 0.55 + 0.45 * bead_hi);
            body_col = mix(body_col, coral_rim * 0.85, bead_ring * 0.75);
            body_col = mix(body_col, bead_col, bead_cov * 0.96);
        }

        lay(o, body_col, shell_cov * 0.97);

        // Luminous nacre rim shimmer along outer picked chamber curve (applied after lay)
        if (h > 0.01) {
            float nacre_sheen_arc = (1.0 - smoothstep(0.005, 0.026, abs(edge_in - wall_w - 0.022))) * smoothstep(0.02, 0.07, septum_d);
            o.rgb += mix(opal, accent, 0.42) * nacre_sheen_arc * h * 0.24 * shell_cov * outer_fade;
        }
    }

    // Fine calcareous ivory edge glint on outer coral shell contour
    float rim_glint = (1.0 - smoothstep(0.0, max(px * 2.8, 0.009), abs(d_shell))) * vis * outer_fade;
    lay(o, mix(coral_rim * 1.15, vec3(0.98, 0.92, 0.82), 0.45 + 0.35 * h), rim_glint * 0.86);

    // 2. Center Embryonic Protoconch Umbilicus (0.0 .. 0.390)
    float d_hub = r_u - inner_r;
    float hub_cov = cover(d_hub) * vis;
    if (hub_cov > 0.0001) {
        float ang = safe_atan(p.x, p.y);
        vec3 hub_col = mix(vec3(0.055, 0.078, 0.105), vec3(0.030, 0.044, 0.062), smoothstep(0.0, inner_r, r_u));

        // Coiled inner golden-ratio logarithmic whorl (exact integer angular freq = 1.0 -> seamless!)
        if (siphuncle_on) {
            float log_r = log(max(r_u, 0.025));
            float spiral_line = 1.0 - smoothstep(0.18, 0.58, abs(sin((log_r * 3.8 + ang - (1.0 - open) * 0.52) * 0.5)));
            float whorl_env = smoothstep(0.16, 0.35, r_u) * (1.0 - smoothstep(inner_r - 0.04, inner_r, r_u));
            hub_col += mix(accent * 0.55, coral_rim * 0.45, 0.4) * spiral_line * whorl_env * 0.24;
        }

        // Recessed ivory-abalone collar rim keeping center dark for crisp text_center (#fff5e4)
        float collar = smoothstep(inner_r - 0.055, inner_r - 0.006, r_u);
        hub_col += mix(nacre_base, accent, 0.45) * collar * 0.20;

        lay(o, hub_col, hub_cov * 0.98);
    }

    // Gleaming coral-gold inner umbilicus bezel + progress_arc
    float bezel = (1.0 - smoothstep(0.004, 0.016, abs(d_hub))) * vis;
    lay(o, mix(coral_rim, accent, 0.62), bezel * 0.92);

    float prog = progress_arc(p, 0.390 * pop, 0.016) * vis;
    if (prog > 0.0001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.96, 0.84), 0.38);
        lay(o, prog_col, prog * 0.98);
        o.rgb += accent * prog * 0.25 * outer_fade;
    }

    return o;
}
