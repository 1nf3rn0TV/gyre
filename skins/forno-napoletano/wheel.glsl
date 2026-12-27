vec3 ground(vec2 p) {
    float r = length(p);
    float plank = sin(p.y * 14.0 + noise(p * 2.5) * 1.6);
    float grain = noise(vec2(p.x * 18.0, p.y * 3.5));
    vec3 walnut = vec3(0.095, 0.062, 0.048);
    vec3 soot = vec3(0.055, 0.036, 0.028);
    vec3 col = mix(soot, walnut, 0.45 + 0.35 * grain + 0.12 * plank);
    float flour = smoothstep(0.68, 0.95, noise(p * 9.0 + vec2(3.1, 1.7))) * 0.07;
    col += vec3(0.95, 0.88, 0.76) * flour * (1.0 - smoothstep(0.5, 1.6, r));
    col *= 1.0 - 0.38 * smoothstep(0.25, 1.55, r);
    return col;
}

float pizza_outer_r(float ang) {
    float w1 = sin(ang * 5.0 + 0.4) * 0.016;
    float w2 = cos(ang * 11.0 - 0.9) * 0.011;
    float w3 = sin(ang * 17.0 + 1.3) * 0.006;
    return 1.045 + w1 + w2 + w3;
}

float basil_leaf_sdf(vec2 q, float tilt, float sc) {
    float c = cos(tilt);
    float sn = sin(tilt);
    vec2 r = vec2(c * q.x - sn * q.y, sn * q.x + c * q.y) / max(sc, 0.0001);
    float pinch = 1.0 + 0.55 * r.x * r.x;
    vec2 e = vec2(r.x * 0.72, r.y * 1.45 * pinch);
    return (length(e) - 1.0) * sc * 0.65;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return o;
    }

    float sc = max(open, 0.001);
    vec2 wp = p / sc;
    float r = length(wp);
    float open_a = smoothstep(0.02, 0.32, open);

    float turn = (1.0 - open) * 0.3927;
    Slice s = slice_at(wp, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float hw = s.width * 0.5;

    // Local slice coordinates: +x along slice centerline, y perpendicular
    vec2 sloc = vec2(r * cos(s.angle), r * sin(s.angle));
    vec2 light_dir = normalize(vec2(-0.55, 0.78) + mouse * 0.42 * mouse_on);

    // Pull distance for picked slice
    float pull = h_pop * slide_out * smoothstep(0.25, 1.0, open);
    vec2 q = vec2(sloc.x - pull, sloc.y);
    float rq = length(q);

    // Exact signed distance to straight wedge cut walls in q-space
    vec2 wall_n = vec2(-sin(hw), cos(hw));
    float d_wall = dot(vec2(q.x, abs(q.y)), wall_n);

    // Continuous baked-pie coordinates (seamless across unpicked seams, gliding outward with pulled slice)
    vec2 rdir = wp / max(r, 0.0001);
    vec2 wp_baked = wp - rdir * pull;
    float world_ang = atan(wp.y, wp.x + 0.00001);
    float baked_ang = atan(wp_baked.y, wp_baked.x + 0.00001);
    float r_crust_out = pizza_outer_r(baked_ang);
    float r_crust_in = 0.865 + 0.014 * sin(baked_ang * 9.0 + 1.1);

    // Peel board underneath the pizza (visible in exposed V-gap when slice slides out)
    float r_peel = 1.02;
    float d_peel = r - r_peel;

    // Ambient drop shadow on desktop / ground
    float shadow_r = max(r_peel, r_crust_out + pull * 0.85);
    float shadow_d = length(wp - vec2(0.028, -0.042)) - shadow_r;
    float drop_a = (1.0 - smoothstep(-0.04, 0.24, shadow_d)) * 0.52 * open_a;
    drop_a *= (1.0 - smoothstep(1.38, 1.64, r_raw));
    lay(o, vec3(0.03, 0.015, 0.01), drop_a);

    // Warm brick-oven hearth glow halo behind wheel
    if (oven_glow) {
        float breath = 0.88 + 0.12 * sin(time * speed * 2.2 + world_ang * 2.0);
        float halo = (1.0 - smoothstep(0.88, 1.56, r_raw)) * smoothstep(0.65, 1.02, r_raw);
        float ember_boost = 0.24 + 0.42 * h_pop;
        vec3 ember_c = mix(vec3(0.95, 0.32, 0.08), accent, 0.35 + 0.35 * h);
        o.rgb += ember_c * halo * ember_boost * breath * open_a * (1.0 - smoothstep(1.42, 1.64, r_raw));
    }

    // Wooden pizza peel bed revealed underneath pulled slice
    float peel_mask = cover(d_peel) * open_a;
    if (peel_mask > 0.001) {
        float wgrain = noise(vec2(wp.x * 22.0, wp.y * 4.5 + sin(wp.x * 5.0) * 0.5));
        vec3 peel_col = mix(vec3(0.24, 0.15, 0.095), vec3(0.36, 0.24, 0.15), wgrain);
        float rim_burn = smoothstep(0.85, 1.02, r);
        peel_col = mix(peel_col, vec3(0.11, 0.065, 0.04), rim_burn * 0.65);
        // Flour dust on wooden peel
        float dust = smoothstep(0.62, 0.92, noise(wp * 14.0 + vec2(1.4, 2.8)));
        peel_col = mix(peel_col, vec3(0.86, 0.78, 0.66), dust * 0.16);
        // Cast shadow from the lifted pulled slice onto the peel
        float lift_sh = (1.0 - smoothstep(-0.02, 0.08, d_wall)) * smoothstep(0.01, 0.10, pull);
        peel_col *= 1.0 - 0.55 * lift_sh;
        lay(o, peel_col, peel_mask);
    }

    // Stretchy melted mozzarella strands bridging the exposed gap when slice pulls out
    if (h_pop > 0.04 && d_wall > -0.01 && d_wall < 0.13 && r > 0.40 && r < 0.87) {
        float strand_t = r * 26.0 + s.id * 3.7;
        float strand_wave = abs(sin(strand_t + sin(d_wall * 18.0) * 0.45));
        float thickness = mix(0.22, 0.06, clamp(d_wall / 0.12, 0.0, 1.0));
        float strand_m = (1.0 - smoothstep(thickness * 0.5, thickness, strand_wave));
        strand_m *= smoothstep(0.0, 0.02, d_wall) * (1.0 - smoothstep(0.04, 0.12, d_wall));
        strand_m *= smoothstep(0.04, 0.35, h_pop) * open_a;
        vec3 cheese_str = vec3(0.98, 0.91, 0.74) * (0.85 + 0.15 * sin(strand_t * 2.0));
        lay(o, cheese_str, strand_m * 0.82);
    }

    // Main pizza slice SDF (in pulled-slice coordinates q)
    float cut_gap = mix(0.0055, 0.0025, h);
    float d_slice_rad = max(0.37 - rq, rq - r_crust_out);
    float d_slice = max(d_slice_rad, d_wall + cut_gap);
    float slice_mask = cover(d_slice) * open_a;

    // Subtle lifted outer shadow cast right beneath the pulled slice edge
    if (pull > 0.005) {
        vec2 q_sh = q - vec2(0.018, -0.024) * clamp(pull / 0.11, 0.0, 1.3);
        float rq_sh = length(q_sh);
        float dw_sh = dot(vec2(q_sh.x, abs(q_sh.y)), wall_n);
        float ds_sh = max(max(0.37 - rq_sh, rq_sh - r_crust_out), dw_sh + cut_gap);
        float sh_a = (1.0 - smoothstep(-0.01, 0.075, ds_sh)) * (1.0 - slice_mask) * 0.48 * h * open_a;
        sh_a *= (1.0 - smoothstep(1.38, 1.62, r_raw));
        lay(o, vec3(0.03, 0.012, 0.008), sh_a);
    }

    if (slice_mask > 0.001) {
        // Shared organic baked-pie texture coordinates (seamless when closed, moving with pulled slice!)
        vec2 p_tex = wp_baked;
        float n_crust = fbm(p_tex * 6.5);
        float n_blister = fbm(p_tex * 15.0 + vec2(4.2, 2.1));
        float n_sauce = fbm(p_tex * 9.5 + vec2(1.1, 7.4));

        // 1. Sauce and mozzarella body (0.37 .. r_crust_in)
        float crust_blend = smoothstep(r_crust_in - 0.035, r_crust_in + 0.022, rq);

        // Rich glossy San Marzano tomato base
        vec3 deep_sauce = sauce_col * (0.72 + 0.42 * n_sauce);
        // Oregano and crushed tomato pulp micro-specks
        float pulp = smoothstep(0.58, 0.85, n_blister);
        deep_sauce = mix(deep_sauce, sauce_col * 1.28 + vec3(0.06, 0.015, 0.0), pulp * 0.32);
        float herb_fleck = smoothstep(0.84, 0.94, noise(p_tex * 42.0));
        deep_sauce = mix(deep_sauce, vec3(0.11, 0.22, 0.09), herb_fleck * 0.45);

        // Fior di latte mozzarella islands arranged cleanly around outer & inner sauce collars
        // (kept clear of label_radius = 0.69 so text contrast stays ultra-crisp!)
        float u_out = (rq - 0.805) / 0.055;
        float u_in = (rq - 0.475) / 0.048;
        float outer_ring = exp(-u_out * u_out);
        float inner_ring = exp(-u_in * u_in);
        float moz_zone = max(outer_ring, inner_ring * 0.85);
        float moz_field = (n_crust * 0.65 + n_blister * 0.35) * moz_zone;
        float moz_mask = smoothstep(0.32, 0.44, moz_field) * (1.0 - crust_blend);
        float moz_brown = smoothstep(0.42, 0.56, moz_field * (0.75 + 0.45 * n_blister));
        vec3 moz_col = mix(vec3(0.96, 0.91, 0.79), vec3(0.82, 0.54, 0.24), moz_brown * 0.55);

        // Picked slice transforms into warm golden melted-cheese & oven-lamp radiance
        // (contrasting sharply with dark espresso text_picked = #240f08!)
        vec3 picked_body = mix(accent, vec3(0.96, 0.83, 0.52), 0.35 + 0.30 * n_sauce);
        picked_body = mix(picked_body, vec3(0.84, 0.42, 0.14), smoothstep(0.55, 0.88, n_blister) * 0.28);
        // Subtle warm tomato swirl edge peeking near crust on picked slice
        picked_body = mix(picked_body, sauce_col * 1.35 + accent * 0.35, smoothstep(0.76, 0.86, rq) * 0.32);

        vec3 body_col = mix(deep_sauce, moz_col, moz_mask * 0.88);
        body_col = mix(body_col, picked_body, h * 0.94);

        // Fresh emerald basil leaves tucked cleanly outside the label zone (rq ~ 0.79)
        if (basil_on) {
            float leaf_ang = (fract(sin(s.id * 19.3 + 2.1) * 437.5) - 0.5) * min(hw * 0.85, 0.32);
            vec2 leaf_pos = vec2(0.795 * cos(leaf_ang), 0.795 * sin(leaf_ang));
            float tilt = 0.65 + sin(s.id * 4.1) * 0.5;
            float d_leaf = basil_leaf_sdf(q - leaf_pos, tilt, 0.056);
            float leaf_m = cover(d_leaf) * (1.0 - crust_blend);
            // Soft leaf shadow on sauce
            float d_leaf_sh = basil_leaf_sdf(q - leaf_pos - vec2(0.010, -0.012), tilt, 0.058);
            body_col *= 1.0 - 0.32 * (1.0 - smoothstep(-0.005, 0.025, d_leaf_sh)) * (1.0 - leaf_m);
            float vein = abs(sin((q.x - leaf_pos.x) * 45.0 + (q.y - leaf_pos.y) * 28.0));
            vec3 basil_c = mix(vec3(0.09, 0.31, 0.12), vec3(0.22, 0.52, 0.19), 0.5 + 0.35 * n_blister);
            basil_c += vec3(0.08, 0.14, 0.04) * (1.0 - smoothstep(0.0, 0.25, vein));
            body_col = mix(body_col, basil_c, leaf_m * 0.92);
        }

        // Glossy olive-oil specular sheen tracking mouse across sauce and cheese
        float n_sx = noise((p_tex + vec2(0.018, 0.0)) * 9.5 + vec2(1.1, 7.4));
        float n_sy = noise((p_tex + vec2(0.0, 0.018)) * 9.5 + vec2(1.1, 7.4));
        vec2 n_oil = normalize(vec2(n_sx - n_sauce, n_sy - n_sauce) * 14.0 + vec2(0.0001, 0.0001));
        vec2 surf_n = normalize(vec2(wp.x, wp.y) * 0.15 + n_oil * 0.45);
        float oil_spec = pow(max(dot(surf_n, light_dir), 0.0), 10.0);
        float glaze_spot = smoothstep(0.45, 0.85, n_sauce);
        body_col += vec3(1.0, 0.90, 0.72) * oil_spec * glaze_spot * (0.22 + 0.18 * h);

        // 2. Sculpted puffy Neapolitan cornicione crust (r_crust_in .. r_crust_out)
        float crust_w = max(r_crust_out - r_crust_in, 0.05);
        float ct = clamp((rq - r_crust_in) / crust_w, 0.0, 1.0);
        // Pillow-domed cross-section profile
        float ct_s = ct * 2.0 - 1.0;
        float dome = sqrt(max(1.0 - ct_s * ct_s, 0.0001));
        float dome_slope = -ct_s;

        // Blister dome height field
        float blister_h = smoothstep(0.42, 0.82, n_blister);
        vec2 radial_dir = wp / max(r, 0.0001);
        vec3 n_crust_3d = normalize(vec3(
            radial_dir * (dome_slope * 0.85 + (n_crust - 0.5) * 0.45),
            max(dome, 0.25)
        ));
        vec3 l3 = normalize(vec3(light_dir * 0.72, 0.70));
        float diff_c = max(dot(n_crust_3d, l3), 0.0);
        float rim_c = pow(max(1.0 - dome, 0.0), 2.2);

        vec3 dough_light = vec3(0.89, 0.68, 0.41);
        vec3 dough_baked = vec3(0.68, 0.39, 0.18);
        vec3 crust_col = mix(dough_baked, dough_light, 0.35 + 0.65 * diff_c);
        crust_col = mix(crust_col, vec3(0.95, 0.87, 0.72), smoothstep(0.62, 0.90, n_crust) * 0.24);

        // Authentic leopardazione charred bubbles controlled by crust_char
        float char_spots = smoothstep(0.58 - 0.14 * crust_char, 0.80 - 0.08 * crust_char, n_blister * 0.72 + n_crust * 0.38);
        float char_amt = clamp(char_spots * crust_char * (0.45 + 0.65 * dome), 0.0, 0.94);
        vec3 char_col = vec3(0.085, 0.052, 0.042);
        crust_col = mix(crust_col, char_col, char_amt);
        // Crisp blister highlight on edges of dough bubbles
        float bubble_spec = pow(max(dot(n_crust_3d, normalize(l3 + vec3(0.0, 0.0, 1.0))), 0.0), 16.0);
        crust_col += vec3(0.98, 0.82, 0.55) * bubble_spec * blister_h * 0.28;
        // Soft flour dust + golden oven kiss on picked crust
        crust_col += accent * h * 0.16 * (0.4 + 0.6 * dome);
        crust_col *= 0.78 + 0.22 * (1.0 - rim_c * 0.6);

        // Combine pizza body and puffy crust
        vec3 pizza_col = mix(body_col, crust_col, crust_blend);

        // Crisp bevel and AO along each cut slice wall
        float edge_ao = 1.0 - smoothstep(-0.026, -0.002, d_wall + cut_gap);
        pizza_col *= 0.82 + 0.18 * edge_ao;
        // Golden crispy edge catchlight on the pulled-out slice wall
        float edge_glint = (1.0 - smoothstep(0.0, 0.018, abs(d_wall + cut_gap))) * h;
        pizza_col += vec3(1.0, 0.88, 0.60) * edge_glint * 0.35;

        // Inner collar shadow around central trivet
        float inner_ao = smoothstep(0.37, 0.43, rq);
        pizza_col *= 0.76 + 0.24 * inner_ao;

        lay(o, pizza_col, slice_mask);
    }

    // Center cast-iron / terracotta hearth medallion (0.0 .. 0.39)
    // Solid deep dark backing guarantees >14:1 contrast for text_center on both #000 and #fff desktops
    float d_hub = r - 0.39;
    float hub_sh = (1.0 - smoothstep(-0.01, 0.055, d_hub)) * open_a;
    lay(o, vec3(0.02, 0.01, 0.008), hub_sh * 0.52);

    float hub_m = cover(d_hub) * open_a;
    if (hub_m > 0.001) {
        float iron_grain = noise(wp * 34.0) * 0.5 + noise(wp * 72.0) * 0.5;
        vec3 iron_base = vec3(0.105, 0.072, 0.058) + vec3(0.032, 0.024, 0.018) * iron_grain;
        // Subtle radial cast-iron lathe shading tracking mouse
        float hub_rn = r / 0.39;
        float hub_dome = sqrt(max(1.0 - hub_rn * hub_rn * 0.35, 0.001));
        vec2 hub_n = (wp / 0.39) * 0.35;
        float hub_spec = pow(max(dot(normalize(vec3(hub_n, hub_dome)), normalize(vec3(light_dir * 0.5, 0.86))), 0.0), 12.0);
        iron_base += vec3(0.24, 0.17, 0.12) * hub_spec * 0.35;
        // Warm brass inlay ring inside cast-iron trivet
        float ring_d = abs(r - 0.352) - 0.007;
        float ring_m = cover(ring_d);
        vec3 brass = mix(vec3(0.68, 0.48, 0.22), accent, 0.55);
        iron_base = mix(iron_base, brass, ring_m * 0.85);
        // Outer cast-iron lip bevel
        float lip = smoothstep(0.365, 0.39, r);
        iron_base = mix(iron_base, vec3(0.24, 0.16, 0.11), lip * 0.55);
        lay(o, iron_base, hub_m);
    }

    // Progress arc glowing like wood-fired embers around the trivet collar
    float prog = progress_arc(wp, 0.398, 0.013) * open_a;
    if (prog > 0.001) {
        vec3 prog_col = mix(vec3(1.0, 0.52, 0.16), accent, 0.55);
        lay(o, prog_col, prog);
        o.rgb += prog_col * prog * 0.42;
    }

    // Subtle desktop edge darkening safety if pixel alpha low
    if (desktop) {
        float rim_guard = cover(r - 0.39) * open_a;
        o.a = max(o.a, rim_guard);
    }

    return o;
}
