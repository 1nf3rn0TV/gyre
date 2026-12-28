float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) < 0.00001 ? 0.00001 : 0.0));
}

float sd_segment(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * h);
}

float sd_capsule(vec2 p, vec2 a, vec2 b, float rad) {
    return sd_segment(p, a, b) - rad;
}

vec3 ground(vec2 p) {
    float r = length(p);
    float mist = noise(p * 2.6 + vec2(0.0, time * speed * 0.08)) * 0.6 + noise(p * 7.2) * 0.4;
    vec3 night = mix(vec3(0.058, 0.048, 0.042), vec3(0.028, 0.032, 0.038), smoothstep(0.0, 1.9, r));
    night += hearth * 0.038 * exp(-r * 1.45);
    night += wisp * 0.022 * (mist - 0.45) * smoothstep(0.5, 1.8, r);
    return night;
}

// Forged dark wrought-iron shading with warm hearth bounce light
vec3 shade_iron(vec2 p, vec2 grad, vec2 light_dir, float hearth_warmth) {
    float forge = noise(p * 30.0) * 0.16 - 0.08;
    vec3 n = normalize(vec3(grad * 1.8 + vec2(forge), 1.0));
    vec3 l = normalize(vec3(light_dir, 0.80));
    vec3 h = normalize(l + vec3(0.0, 0.0, 1.0));
    float diff = clamp(dot(n, l), 0.0, 1.0);
    float spec = pow(max(dot(n, h), 0.0), 22.0);
    vec3 iron_base = vec3(0.095, 0.098, 0.112) * (0.45 + 0.65 * diff);
    iron_base += vec3(0.32, 0.36, 0.42) * spec * 0.55;
    iron_base += hearth * hearth_warmth * 0.24;
    return iron_base;
}

// Hand-carved charred-birch lantern timber outline (organic fluted bark rim)
float lantern_outer_r(float ang) {
    float bark_flute = 0.018 * cos(ang * 12.0) + 0.008 * sin(ang * 24.0 + 0.7);
    float crown_flare = 0.022 * pow(max(sin(ang), 0.0), 4.0) + 0.016 * pow(max(-sin(ang), 0.0), 4.0);
    return 1.025 + bark_flute + crown_flare;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float open_c = clamp(open, 0.0, 1.0);
    float open_s = max(open, 0.001);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float t = time * speed;

    // Warm organic candle/hearth flicker modulation
    float flk_raw = sin(t * 5.7) * 0.45 + sin(t * 11.3 + 1.4) * 0.32 + sin(t * 18.9 + 2.6) * 0.23;
    float flk = 1.0 + flk_raw * 0.14 * flicker;

    vec2 m_dir = mouse_on > 0.5 ? normalize(mouse + vec2(0.0001, 0.0001)) : vec2(-0.48, 0.76);
    vec2 light_dir = normalize(mix(vec2(-0.48, 0.76), m_dir, 0.45 * mouse_on));

    vec2 ps = p / mix(0.76, 1.0, clamp(open_s, 0.0, 1.14));
    float rs = length(ps);
    float ang = safe_atan(ps.y, ps.x);

    // Slice lookup matching [wheel].open_turn = 0.4363, twist = 0.0
    float turn = (1.0 - open) * 0.4363;
    Slice s = slice_at(ps, turn);
    float h_pick = clamp(s.heat, 0.0, 1.0);
    float u_div = abs(s.angle) / max(0.5 * s.width, 0.0001);
    float taper = cos(clamp(u_div, 0.0, 1.0) * 1.5707963);

    // Tapered radial lift for picked lantern pane (zero at dividers)
    float pop_r = 0.036 * h_pick * taper;
    float outer_r = lantern_outer_r(ang) + pop_r;
    float inner_r = 0.385;
    float d_body = rs - outer_r;

    // Wrought-iron top hanging loop, arched crown yoke, and curly side volutes
    vec2 loop_c = vec2(0.0, 1.355);
    float d_loop = abs(length(ps - loop_c) - 0.155) - 0.030;
    float d_neck = sd_capsule(ps, vec2(0.0, 1.01), vec2(0.0, 1.21), 0.044);
    vec2 qp = vec2(abs(ps.x), ps.y);
    float d_yoke = sd_capsule(qp, vec2(0.04, 1.15), vec2(0.24, 1.04), 0.026);
    float d_curl = abs(length(qp - vec2(0.275, 1.095)) - 0.052) - 0.017;
    // Bottom forged-iron finial drop (pinecone spire)
    float d_finial = sd_capsule(ps, vec2(0.0, -1.01), vec2(0.0, -1.25), mix(0.046, 0.012, clamp((-1.01 - ps.y) / 0.24, 0.0, 1.0)));
    float d_fin_ring = length(ps - vec2(0.0, -1.08)) - 0.058;
    float d_iron = min(min(d_loop, d_neck), min(min(d_yoke, d_curl), min(d_finial, d_fin_ring)));

    // Grounded lantern shadow
    vec2 sh_p = ps - vec2(0.03, -0.045);
    float d_sh = length(sh_p) - lantern_outer_r(safe_atan(sh_p.y, sh_p.x)) - 0.01;
    float shadow_a = (1.0 - smoothstep(-0.02, 0.20, d_sh)) * 0.44 * open_c * fade_out;
    lay(o, vec3(0.012, 0.010, 0.008), shadow_a);

    // 1. Wrought-iron hanging loop & bottom finial
    float iron_mask = cover(d_iron) * open_c;
    if (iron_mask > 0.001) {
        vec2 i_grad = normalize(vec2(ps.x, ps.y - 1.18) + vec2(0.0001, 0.0001));
        float warm_b = exp(-max(rs - 0.98, 0.0) * 3.8) * flk;
        vec3 i_col = shade_iron(ps * 1.5, i_grad, light_dir, warm_b);
        // Rivet highlights on crown yoke
        float rivet = 1.0 - smoothstep(0.012, 0.024, length(qp - vec2(0.15, 1.09)));
        i_col += vec3(0.35, 0.32, 0.28) * rivet;
        lay(o, i_col, iron_mask);
    }

    // 2. Carved Charred-Birch Timber Frame & Flickering Amber Hearth Panes
    float body_mask = cover(d_body) * open_c;
    if (body_mask > 0.001) {
        // Periodic wood grain domain (zero -PI/+PI seam)
        vec2 bark_uv = vec2(cos(ang), sin(ang)) * (2.6 + rs * 3.2);
        float grain = fbm(bark_uv + vec2(0.7, 3.1));
        float char_cracks = smoothstep(0.58, 0.80, noise(bark_uv * 3.4));
        float birch_scar = smoothstep(0.74, 0.90, sin(rs * 36.0 + grain * 5.0) * 0.5 + 0.5) * smoothstep(0.52, 0.78, grain);

        // Slice window geometry (adapts cleanly to count 2..12)
        float div_dist = (0.5 * s.width - abs(s.angle)) * rs;
        float frame_outer = outer_r - 0.095;
        float frame_inner = inner_r + 0.068;
        float mullion_half = 0.032;

        float d_pane_r = max(frame_inner - rs, rs - frame_outer);
        float d_pane_a = mullion_half - div_dist;
        // Softly arched top window silhouette
        float arch_d = max(d_pane_r, d_pane_a);
        float is_pane = 1.0 - smoothstep(-0.012, 0.014, arch_d);
        float bevel_edge = 1.0 - smoothstep(0.0, 0.036, abs(arch_d));

        // Charred-birch timber material
        vec3 wood_n = normalize(vec3(ps * 0.55 + vec2(grain - 0.5) * 0.35, 1.0));
        vec3 l = normalize(vec3(light_dir, 0.82));
        float w_diff = clamp(dot(wood_n, l), 0.0, 1.0);
        vec3 wood_col = birch * (0.48 + 0.68 * w_diff);
        wood_col = mix(wood_col, vec3(0.04, 0.032, 0.028), char_cracks * 0.65);
        // Pale silver-birch bark lenticels surviving the char
        wood_col = mix(wood_col, vec3(0.46, 0.39, 0.33), birch_scar * 0.32);
        // Warm amber hearth light catching inner beveled window frames
        wood_col += hearth * bevel_edge * (0.28 + 0.36 * h_pick * taper) * flk;

        // Wrought-iron corner rivets around the outer timber rim
        float rivet_r = outer_r - 0.048;
        vec2 rev_p = vec2((0.5 * s.width - abs(s.angle)) * rivet_r, rs - rivet_r);
        float rivet_m = 1.0 - smoothstep(0.015, 0.024, length(rev_p));
        wood_col = mix(wood_col, shade_iron(ps * 2.2, normalize(rev_p + vec2(0.0001)), light_dir, 0.5), rivet_m);

        // Frosted amber hearth pane behind carved mullions
        float flame_n = fbm(ps * 5.2 - vec2(0.0, t * 0.55));
        float radial_heat = 1.0 - smoothstep(0.42, 0.94, rs);
        // Unpicked pane: deep smoky-amber parchment with flickering warm hearth core (>9:1 contrast with cream text)
        vec3 pane_dark = vec3(0.145, 0.068, 0.022);
        vec3 pane_warm = hearth * vec3(0.42, 0.25, 0.11) * flk;
        vec3 pane_unpicked = mix(pane_dark, pane_warm, clamp(0.28 + 0.45 * radial_heat + 0.32 * flame_n, 0.0, 1.0));
        // Subtle parchment fiber & carved wood-shadow vignette inside window edges
        float pane_vignette = 1.0 - smoothstep(-0.065, -0.005, arch_d);
        pane_unpicked *= (0.68 + 0.32 * pane_vignette);

        // Picked pane: stoked hearth blaze in bright molten amber-gold (>9.5:1 contrast with dark text_picked)
        vec3 pane_blaze = mix(accent * 0.96, vec3(1.0, 0.87, 0.48), clamp(0.32 + 0.34 * radial_heat + 0.24 * flame_n, 0.0, 1.0));
        pane_blaze *= (0.86 + 0.16 * flk);
        // Rising warm ember flecks inside the stoked window
        float ember_spark = smoothstep(0.76, 0.92, noise(ps * 18.0 - vec2(0.0, t * 2.4)));
        pane_blaze += vec3(0.18, 0.10, 0.02) * ember_spark;

        vec3 pane_col = mix(pane_unpicked, pane_blaze, h_pick);
        vec3 disc_col = mix(wood_col, pane_col, is_pane);

        // Outer charred rim highlight from moonlight & hearth (tapered across dividers)
        float rim_hl = 1.0 - smoothstep(0.0, 0.024, abs(rs - outer_r));
        disc_col += mix(wisp * 0.35, accent * 0.65, h_pick * taper) * rim_hl * 0.36;

        lay(o, disc_col, body_mask);
    }

    // 3. Central Wrought-Iron & Charred Brazier Hub (continuous, zero s.id seams!)
    float hub_mask = cover(rs - inner_r) * open_c;
    if (hub_mask > 0.001) {
        vec2 hub_grad = normalize(ps + vec2(0.0001, 0.0001));
        vec3 hub_col = vec3(0.068, 0.044, 0.032);
        // Soft concentric wood-grain lathe rings
        float lathe = 0.5 + 0.5 * sin(rs * 55.0 + noise(ps * 8.0) * 1.4);
        hub_col += birch * 0.26 * lathe;
        // Forged iron collar & glowing ember slit strictly around the outer perimeter
        float collar = smoothstep(inner_r - 0.058, inner_r - 0.022, rs);
        float ember_slit = 1.0 - smoothstep(0.005, 0.018, abs(rs - (inner_r - 0.052)));
        hub_col = mix(hub_col, shade_iron(ps * 1.9, hub_grad, light_dir, 0.75 * flk), collar);
        hub_col += hearth * ember_slit * 0.55 * flk;
        lay(o, hub_col, hub_mask);
    }

    // 4. Progress arc circling the brazier in glowing cyan-amber spirit fire
    float prog = progress_arc(ps, 0.405, 0.022);
    if (prog > 0.001) {
        vec3 p_col = mix(wisp, accent, 0.45);
        lay(o, p_col, prog * open_c);
        o.rgb += p_col * prog * 0.28 * open_c * fade_out;
    }

    // 5. Warm flickering hearth aura spilling around the lantern
    float hearth_halo = exp(-max(d_body, 0.0) * 6.5) * (0.14 + 0.24 * h_pick * taper) * flk;
    o.rgb += mix(hearth, accent, 0.42) * hearth_halo * open_c * fade_out;

    // 6. Hovering Cyan Willow-Wisp Spirit Motes drifting around the lantern
    if (wisps_on) {
        vec3 wisp_accum = vec3(0.0);
        for (int i = 0; i < 10; i++) {
            float fi = float(i);
            float seed = fi * 1.6180339;
            float orbit_a = seed * TAU + t * (0.28 + 0.14 * sin(fi * 2.3)) * (mod(fi, 2.0) < 0.5 ? 1.0 : -1.0);
            float orbit_r = 1.12 + 0.26 * (0.5 + 0.5 * sin(t * 0.72 + fi * 1.9));
            vec2 mote_pos = vec2(cos(orbit_a), sin(orbit_a)) * orbit_r;
            // Gentle figure-eight vertical float
            mote_pos.y += 0.07 * sin(t * 1.45 + fi * 2.7);
            // Subtle attraction toward cursor when hovering nearby
            if (mouse_on > 0.5) {
                vec2 to_m = mouse - mote_pos;
                float md = length(to_m);
                mote_pos += to_m * (0.16 * exp(-md * 1.8));
            }

            float dm = length(p - mote_pos);
            float pulse = 0.62 + 0.38 * sin(t * 3.2 + fi * 2.1);
            float core = exp(-sq(dm * 42.0)) * 1.15;
            float halo = exp(-dm * 12.5) * 0.34;
            // Faint trailing spirit tail behind orbit motion
            vec2 vel_dir = vec2(-sin(orbit_a), cos(orbit_a)) * (mod(fi, 2.0) < 0.5 ? 1.0 : -1.0);
            float d_tail = sd_segment(p, mote_pos, mote_pos - vel_dir * 0.11);
            float tail = exp(-d_tail * 26.0) * 0.28;

            vec3 m_col = mix(wisp, vec3(0.86, 1.0, 0.98), clamp(core, 0.0, 1.0));
            wisp_accum += m_col * (core + halo + tail) * pulse;
        }
        o.rgb += wisp_accum * open_c * fade_out;
    }

    return o;
}
