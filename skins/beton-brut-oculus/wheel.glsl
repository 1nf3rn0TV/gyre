#define PI 3.14159265

float br_plank_field(vec2 uv, float sid) {
    // Board-formed timber formwork planks with staggered end-joints and wood grain
    float row = floor(uv.y * 13.0);
    float fy = fract(uv.y * 13.0);
    float seam = 1.0 - smoothstep(0.0, 0.065, min(fy, 1.0 - fy));
    float row_tone = hash(vec2(row + sid * 7.0, 3.1)) - 0.5;
    float grain = (noise(vec2(uv.x * 26.0 + row * 1.7, uv.y * 110.0)) - 0.5) * 0.7
                + (noise(vec2(uv.x * 8.0, uv.y * 34.0 + sid)) - 0.5) * 0.5;
    return row_tone * 0.42 + grain * 0.48 - seam * 0.65;
}

vec3 ground(vec2 p) {
    // Raw sunlit architectural concrete gallery wall
    float plank_y = floor(p.y * 4.5);
    float fy = fract(p.y * 4.5);
    float seam = 1.0 - smoothstep(0.0, 0.035, min(fy, 1.0 - fy));
    float tone = (hash(vec2(plank_y, 1.7)) - 0.5) * 0.05;
    float agg = (noise(p * 18.0) - 0.5) * 0.06 + (noise(p * 42.0) - 0.5) * 0.04;
    float sun_grad = clamp(0.92 + 0.14 * dot(p, normalize(vec2(-0.6, 0.8))), 0.78, 1.10);
    vec3 col = concrete * (1.03 + tone + agg) * sun_grad;
    col *= (1.0 - 0.14 * seam);
    // Subtle cast tie-hole grid on gallery wall
    vec2 cell = fract(p * 1.5 + 0.5) - 0.5;
    float hole = 1.0 - smoothstep(0.018, 0.032, length(cell));
    col = mix(col, shadow_ink * 1.35, hole * 0.25);
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68 || open <= 0.001) {
        return o;
    }

    float sc = max(open, 0.001);
    float open_fade = smoothstep(0.0, 0.20, open);
    float outer_fade = 1.0 - smoothstep(1.36, 1.64, raw_r);
    vec2 q = p / sc;
    float r = length(q);

    Slice s = slice_at(p, (1.0 - open) * 0.3142);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float sw = max(s.width, 0.0001);

    // Local coordinates aligned to slice centerline and nearest expansion joint
    float ca = cos(s.angle);
    float sa = sin(s.angle);
    vec2 sloc = vec2(sa, ca) * r;
    float div_ang = (s.angle >= 0.0) ? (0.5 * sw - s.angle) : (-0.5 * sw - s.angle);
    vec2 dloc = vec2(sin(div_ang), cos(div_ang)) * r;

    // Raking architectural sun shifts angle subtly with mouse
    vec2 sun2 = normalize(mix(vec2(-0.68, 0.73), mouse + vec2(-0.25, 0.35), mouse_on * 0.55) + vec2(0.0001, 0.0001));
    vec3 sun_dir = normalize(vec3(sun2.x * 0.78, sun2.y * 0.78, 0.62));
    vec3 half_v = normalize(sun_dir + vec3(0.0, 0.0, 1.0));

    // Cantilevered polygonal concrete fin silhouette (works for any count 2..12)
    float pop_out = 0.034 * h_pop;
    float u_norm = s.angle / max(sw * 0.5, 0.0001);
    // Asymmetric brutalist cantilevered ear protruding on the positive-angle flank
    float cant_step = smoothstep(0.04, 0.14, u_norm) * (1.0 - smoothstep(0.84, 0.94, u_norm));
    float chord_base = 0.97 + 0.068 * cant_step;
    float radial_base = 1.09 + 0.055 * cant_step;
    float d_outer_base = max(
        max(sloc.y - chord_base, r - radial_base),
        (sloc.y * 0.84 + abs(sloc.x) * 0.54) - (chord_base * 1.02)
    );
    float chord_cap = chord_base + pop_out;
    float radial_cap = radial_base + pop_out;
    // Chamfered faceted outer edge combining flat chord and radial envelope
    float d_chord = sloc.y - chord_cap;
    float d_rad_cap = r - radial_cap;
    float d_chamfer = (sloc.y * 0.84 + abs(sloc.x) * 0.54) - (chord_cap * 1.02);
    float d_outer_fin = max(max(d_chord, d_rad_cap), d_chamfer);

    // Deep architectural expansion joint gap between wedges
    float joint_half = 0.015;
    float d_joint = joint_half - abs(dloc.x);

    // Inner stepped shadow well boundary
    float oculus_r = 0.415;
    float step1_r = 0.475;
    float step2_r = 0.535;
    float d_slab = max(max(d_outer_fin, step1_r - r), d_joint) * sc;
    float d_overall = max(d_outer_fin, oculus_r - r) * sc;

    // Dramatic architectural directional cast shadow beneath the concrete monolith
    vec2 sh_q = q + sun2 * (0.065 + 0.035 * h_pop);
    float sh_r = length(sh_q);
    float sh_dist = max(sh_r - (radial_cap + 0.01), d_outer_fin - 0.11) * sc;
    float cast_sh = (1.0 - smoothstep(-0.02, 0.22, sh_dist)) * (0.48 + 0.18 * sun_rake) * open_fade * outer_fade;
    lay(o, vec3(0.04, 0.045, 0.052), cast_sh);

    // Dark recessed structural backing inside expansion joints & shadow rebates (un-popped so chasm stays seamless)
    vec3 bg_peek = backdrop(p, 0.35);
    float d_joint_floor = max(d_outer_base + 0.03, oculus_r - r) * sc;
    vec3 chasm_col = mix(shadow_ink * 0.58, bg_peek * 0.28, 0.35);
    lay(o, chasm_col, cover(d_joint_floor) * open_fade);

    // Board-formed poured concrete material (2 fbm calls total; agg_fbm continuous across central oculus drum)
    float agg_fbm = fbm(q * 11.0 + vec2(0.4, 0.7));
    float stain_fbm = fbm(vec2(s.angle * 3.5, r * 4.5) + vec2(0.0, s.id * 2.1));
    float plank = br_plank_field(sloc, s.id) * plank_grain;
    float pits = smoothstep(0.72, 0.88, noise(q * 58.0));

    // Stepped concrete rebate walls descending toward the oculus (0.415 .. 0.535)
    float d_step_ring = max(max(step2_r - r, oculus_r - r), d_joint * 0.7) * sc;
    float in_step2 = smoothstep(step1_r - 0.006, step1_r + 0.006, r) * (1.0 - smoothstep(step2_r - 0.006, step2_r + 0.006, r));

    // Raking sun shadow cast from inner walls into the recessed shadow wells
    vec2 radial_dir = q / max(r, 0.0001);
    float sun_wall = dot(radial_dir, sun2);
    float well_shadow1 = smoothstep(-0.25, 0.65, -sun_wall) * 0.58 * sun_rake;
    float well_shadow2 = smoothstep(-0.20, 0.60, -sun_wall) * 0.38 * sun_rake;

    // Paint the stepped lower architectural collar (between 0.415 and 0.475)
    float d_lower_tier = max(max(r - (step1_r + 0.008), oculus_r - r), d_joint * 0.65) * sc;
    vec3 lower_col = mix(concrete * 0.62, shadow_ink * 1.15, h * 0.85);
    lower_col *= (0.86 + 0.20 * agg_fbm) * (1.0 - well_shadow1);
    lay(o, lower_col, cover(d_lower_tier) * open_fade);

    // Compute analytical normals for main cantilevered slab + chamfered bevels
    float bevel_outer = smoothstep(-0.042, -0.002, d_outer_fin);
    float bevel_joint = 1.0 - smoothstep(0.0, 0.026, abs(dloc.x) - joint_half);
    float ds2 = (r - step2_r) * 45.0;
    float step2_edge = exp(-ds2 * ds2);

    vec2 tang_dir = vec2(-radial_dir.y, radial_dir.x);
    float n_rad = bevel_outer * 0.65 - step2_edge * 0.35 + (agg_fbm - 0.5) * 0.16;
    float n_tan = bevel_joint * sign(div_ang + 0.00001) * 0.72 + plank * 0.18;
    vec3 N = normalize(vec3(
        radial_dir.x * n_rad + tang_dir.x * n_tan,
        radial_dir.y * n_rad + tang_dir.y * n_tan,
        1.0
    ));
    float diff = max(dot(N, sun_dir), 0.0);
    float spec = pow(max(dot(N, half_v), 0.0001), 16.0);

    // Subtle rain-stain weathering and clean architectural contrast zone at label_radius (0.71)
    float label_zone = 1.0 - smoothstep(0.05, 0.16, abs(r - 0.71));
    float weathered = (agg_fbm - 0.5) * 0.16 + (stain_fbm - 0.5) * 0.12 + plank * 0.14 - pits * 0.12;
    weathered *= (1.0 - 0.52 * label_zone);

    // Unpicked poured concrete slab (light, tactile raw beton brut -> strong contrast for dark text)
    vec3 unpicked_col = concrete * (0.94 + weathered);
    float sun_mod = mix(0.84, 1.08, diff) * (1.0 + 0.08 * sun_rake * (diff - 0.5));
    unpicked_col *= sun_mod;
    unpicked_col *= (1.0 - in_step2 * (0.14 + well_shadow2 * 0.65));
    unpicked_col += vec3(1.0, 0.98, 0.94) * spec * 0.08;

    // Picked concrete slab: stark architectural slate-black monolith with blazing hazard-orange framing
    vec3 picked_col = shadow_ink * (0.86 + 0.24 * agg_fbm + plank * 0.18);
    picked_col *= (0.78 + 0.42 * diff);
    picked_col += vec3(0.32, 0.36, 0.42) * spec * 0.22;
    picked_col = mix(picked_col, shadow_ink * 0.92, label_zone * 0.55);

    vec3 slab_col = mix(unpicked_col, picked_col, h);

    // Exposed hazard-orange architectural wayfinding stripe along cantilevered outer fascia
    float stripe_band = smoothstep(-0.095, -0.085, d_outer_fin) * (1.0 - smoothstep(-0.020, -0.010, d_outer_fin));
    float cant_stripe = stripe_band * (0.55 + 0.45 * cant_step);
    // Subtle micro-chipped concrete peeking through weathered paint edge
    float paint_wear = smoothstep(0.24, 0.62, agg_fbm + (1.0 - plank_grain * 0.3) * 0.35 + h * 0.5);
    float orange_mask = cant_stripe * mix(0.65, 1.0, paint_wear);
    // Add crisp hazard-orange inner structural datum bar on picked slice
    float inner_datum = smoothstep(step1_r + 0.008, step1_r + 0.014, r) *
                        (1.0 - smoothstep(step1_r + 0.036, step1_r + 0.044, r)) * h;
    float edge_rail = smoothstep(0.015, 0.022, abs(dloc.x)) * (1.0 - smoothstep(0.034, 0.042, abs(dloc.x))) *
                      smoothstep(0.55, 0.58, r) * h;

    vec3 hazard_lit = accent * (0.82 + 0.28 * diff) + vec3(1.0, 0.72, 0.48) * spec * 0.18;
    slab_col = mix(slab_col, hazard_lit, clamp(orange_mask + inner_datum + edge_rail * 0.85, 0.0, 1.0));

    // Cast concrete tie-rod snap-cone holes (symmetrical architectural detail outside label center)
    if (tie_cones) {
        float cone_x = min(0.11, 0.5 * sw * 0.56 * 0.78);
        vec2 c1 = sloc - vec2(-cone_x, 0.855 + pop_out * 0.5);
        vec2 c2 = sloc - vec2(cone_x, 0.855 + pop_out * 0.5);
        float d_cone = min(length(c1), length(c2));
        float cone_rim = 1.0 - smoothstep(0.015, 0.024, d_cone);
        float cone_core = 1.0 - smoothstep(0.007, 0.013, d_cone);
        float cone_sh = 1.0 - smoothstep(0.008, 0.019, min(length(c1 - sun2 * 0.006), length(c2 - sun2 * 0.006)));
        slab_col = mix(slab_col, slab_col * 0.62, cone_rim * 0.65);
        slab_col = mix(slab_col, shadow_ink * 0.45, cone_sh * 0.55);
        slab_col = mix(slab_col, mix(shadow_ink * 0.35, accent * 0.75, h), cone_core * 0.88);
    }

    // Crisp dark architectural outline on outer cantilever edge so concrete reads sharply on white desktops
    float edge_ink = smoothstep(-0.014, 0.0, d_outer_fin) + bevel_joint * 0.45;
    slab_col = mix(slab_col, shadow_ink * 0.55, clamp(edge_ink * 0.72, 0.0, 0.82));

    lay(o, slab_col, cover(d_slab) * open_fade);

    // Subtle warm hazard-orange architectural slit glow on picked wedge
    float slit_glow = exp(-max(d_outer_fin, 0.0) * 18.0) * h_pop * cant_step;
    o.rgb += accent * slit_glow * 0.34 * open_fade * outer_fade;

    // Deep recessed brutalist concrete oculus core (0.0 .. 0.415)
    float d_oculus = (r - oculus_r) * sc;
    if (d_oculus < 0.03) {
        // Dark cast-concrete cylindrical drum interior with subtle architectural skylight shading
        float drum_wall = smoothstep(0.30, oculus_r, r);
        float drum_sh = smoothstep(-0.3, 0.7, -sun_wall) * drum_wall;
        vec3 well_col = shadow_ink * (0.76 + 0.14 * agg_fbm) * (1.0 - 0.38 * drum_sh);
        // Subtle cast-iron inner chamfer bezel
        float iron_ring = smoothstep(0.375, 0.388, r) * (1.0 - smoothstep(0.408, 0.416, r));
        well_col = mix(well_col, shadow_ink * 1.45 + vec3(0.08, 0.09, 0.10) * diff, iron_ring);
        // Crisp dark outer seam framing the oculus drum
        float oculus_lip = smoothstep(oculus_r - 0.012, oculus_r, r);
        well_col = mix(well_col, vec3(0.03, 0.035, 0.04), oculus_lip * 0.85);
        lay(o, well_col, cover(d_oculus) * open_fade);
    }

    // Recessed hazard-orange architectural progress arc seated in the oculus iron cove
    float prog_cov = progress_arc(p, 0.396 * sc, 0.016 * sc);
    float pulse = 0.94 + 0.06 * sin(time * max(speed, 0.0) * 3.0);
    vec3 prog_col = accent * (1.08 * pulse);
    lay(o, prog_col, prog_cov * open_fade);
    o.rgb += accent * prog_cov * 0.24 * open_fade;

    // Clean unused guard check: keep d_overall and d_step_ring active via subtle ambient occlusion rim
    float ao_rim = exp(-abs(d_overall) * 36.0) * 0.06 * (1.0 - cover(d_step_ring) * 0.5);
    o.rgb *= (1.0 - ao_rim * open_fade);

    return o;
}
