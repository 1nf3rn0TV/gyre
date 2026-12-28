float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) < 0.00001 ? 0.00001 : 0.0));
}

vec3 ground(vec2 p) {
    float r = length(p);
    float soot = noise(p * 11.0) * 0.55 + noise(p * 27.0) * 0.45;
    vec3 iron = mix(vec3(0.056, 0.044, 0.052), vec3(0.032, 0.028, 0.035), smoothstep(0.0, 1.9, r));
    iron += vec3(0.016, 0.012, 0.014) * (soot - 0.5);
    iron += ember * 0.024 * exp(-r * 1.55);
    return iron;
}

// Sweeping curved dorsal dragon-spine silhouette around outer Ouroboros ring (strictly periodic)
float spine_outer_r(float ang, out float spine_phase, out float is_crest) {
    float n_spines = 24.0;
    float f = fract((ang / TAU + 1.0) * n_spines);
    // Asymmetric swept shark-fin dragon spine curving clockwise
    float fin = pow(max(1.0 - f, 0.0), 1.65) * smoothstep(0.0, 0.22, f);
    spine_phase = f;

    // Crowned Ouroboros jaw/horn clasp near 12 o'clock (ang ~ PI/2)
    float top_ang = abs(sin((ang - 1.5707963) * 0.5));
    float horn_pair = exp(-sq((top_ang - 0.14) * 14.0)) * 0.15;
    is_crest = smoothstep(0.03, 0.10, horn_pair);
    return 1.02 + 0.18 * fin + horn_pair;
}

// Overlapping imbricated dragon-scale lattice (periodic in angle -> zero -PI/+PI seam)
void eval_dragon_scales(float ang, float r, out float scale_dome, out float seam_crack, out float copper_edge, out float rivet_dot) {
    float rows = 5.0;
    float cols = 24.0;
    float r_norm = clamp((r - 0.42) / 0.62, 0.0, 1.0);
    float row_f = r_norm * rows;
    float row_i = floor(row_f);
    float v = fract(row_f);

    // Stagger odd rows by half a scale width
    float col_f = (ang / TAU + 1.0) * cols + 0.5 * mod(row_i, 2.0);
    float u = fract(col_f) - 0.5;

    // Pointed armored dragon-scale shield curve
    float shield_curve = 0.72 * (1.0 - 1.85 * sq(u));
    float d_edge = v - shield_curve;

    // Check overlap with scale from row above
    float seam_a = abs(d_edge);
    float seam_b = abs(abs(u) - 0.46) * 0.65;
    float min_seam = min(seam_a, seam_b);

    seam_crack = 1.0 - smoothstep(0.03, 0.13, min_seam);
    copper_edge = (1.0 - smoothstep(0.08, 0.22, abs(d_edge - 0.09))) * (1.0 - seam_crack);
    scale_dome = clamp(1.0 - sq(u * 1.45) - sq((v - 0.36) * 1.35), 0.0, 1.0);

    // Tiny clockwork copper rivet centered near base of each scale
    float d_riv = length(vec2(u * 1.5, v - 0.26));
    rivet_dot = 1.0 - smoothstep(0.08, 0.15, d_riv);
}

// Procedural toothed clockwork brass gear SDF (continuous, zero s.id dependence)
float gear_mask_eval(vec2 p, float r_outer, float r_inner, float teeth, float rot) {
    float r = length(p);
    float a = safe_atan(p.y, p.x) + rot;
    float tooth = clamp(sin(a * teeth) * 2.2, -1.0, 1.0) * 0.5 + 0.5;
    float r_tooth = r_outer + tooth * 0.036;
    float ring = max(r - r_tooth, r_inner - r);
    // Cut 6 mechanical spokes out of the gear web
    float web = max(r - (r_outer - 0.042), (r_inner + 0.032) - r);
    float d_hole = max(web, (0.22 - abs(sin(a * 3.0))) * max(r, 0.05));
    float d_gear = max(ring, -d_hole);
    return cover(d_gear);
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

    vec2 m_dir = mouse_on > 0.5 ? normalize(mouse + vec2(0.0001, 0.0001)) : vec2(-0.54, 0.72);
    vec2 light_dir = normalize(mix(vec2(-0.54, 0.72), m_dir, 0.45 * mouse_on));

    vec2 ps = p / mix(0.75, 1.0, clamp(open_s, 0.0, 1.15));
    float rs = length(ps);
    float ang = safe_atan(ps.y, ps.x);

    // Slice lookup matching [wheel].open_turn = 0.6283, [wheel].twist = 0.14
    float turn = (1.0 - open) * 0.6283 + 0.14 * (r - 0.7);
    Slice s = slice_at(p, turn);
    float h_pick = clamp(s.heat, 0.0, 1.0);
    float u_div = abs(s.angle) / max(0.5 * s.width, 0.0001);
    float taper = cos(clamp(u_div, 0.0, 1.0) * 1.5707963);

    // Tapered radial expansion on hover (zero at slice dividers -> zero seam shear)
    float pop_r = 0.040 * h_pick * taper;

    float spine_phase = 0.0;
    float is_crest = 0.0;
    float outer_r = spine_outer_r(ang, spine_phase, is_crest) + pop_r;
    float body_r = 1.015 + pop_r;
    float hub_r = 0.405;
    float d_serpent = rs - outer_r;

    // Grounded dark forge shadow
    vec2 sh_p = ps - vec2(0.032, -0.048);
    float tmp_ph = 0.0;
    float tmp_cr = 0.0;
    float d_sh = length(sh_p) - spine_outer_r(safe_atan(sh_p.y, sh_p.x), tmp_ph, tmp_cr);
    float shadow_a = (1.0 - smoothstep(-0.02, 0.19, d_sh)) * 0.46 * open_c * fade_out;
    lay(o, vec3(0.012, 0.008, 0.010), shadow_a);

    // 1. Exterior Clockwork Escape Gear peeking behind dorsal spines
    if (gears_on) {
        float g_ext = gear_mask_eval(ps, 1.09, 0.96, 28.0, t * 0.35) * open_c;
        if (g_ext > 0.001) {
            float g_diff = 0.45 + 0.55 * clamp(dot(normalize(ps + vec2(0.0001)), light_dir), 0.0, 1.0);
            vec3 g_col = mix(copper * 0.42, copper * 0.98, g_diff);
            g_col += ember * 0.28 * h_pick * taper * forge_heat;
            lay(o, g_col, g_ext);
        }
    }

    // 2. Main Coiled Ouroboros Dragon-Scale Body & Serrated Dorsal Spines
    float serpent_mask = cover(d_serpent) * open_c;
    if (serpent_mask > 0.001) {
        // Periodic lava turbulence noise
        vec2 lava_uv = vec2(cos(ang), sin(ang)) * (2.2 + rs * 2.5);
        float lava_n = fbm(lava_uv + vec2(t * 0.25, -t * 0.18));
        float pulse = 0.72 + 0.28 * sin(t * 2.8 + lava_n * 4.5);

        // Localized furnace proximity heat around mouse + picked slice heat
        float m_prox = mouse_on * exp(-length(p - mouse) * 2.8) * 0.55;
        float local_heat = clamp(h_pick * (0.45 + 0.55 * taper) + m_prox * 0.5, 0.0, 1.0) * forge_heat;

        float scale_dome = 0.0;
        float seam_crack = 0.0;
        float copper_edge = 0.0;
        float rivet_dot = 0.0;
        eval_dragon_scales(ang - 0.14 * (rs - 0.7), rs, scale_dome, seam_crack, copper_edge, rivet_dot);

        // Metallic lighting on beveled obsidian dragon scales
        vec3 l = normalize(vec3(light_dir, 0.82));
        vec3 h_vec = normalize(l + vec3(0.0, 0.0, 1.0));
        vec3 n_scale = normalize(vec3(ps * 0.52 + vec2(cos(ang * 24.0), sin(rs * 35.0)) * 0.18, 1.0));
        float diff = clamp(dot(n_scale, l), 0.0, 1.0);
        float spec = pow(max(dot(n_scale, h_vec), 0.0), 34.0);

        // Dark volcanic obsidian plate with brushed copper rim and rivet
        vec3 plate_col = obsidian * (0.58 + 0.62 * diff) * (0.76 + 0.24 * scale_dome);
        plate_col += vec3(0.36, 0.40, 0.52) * spec * 0.34;

        // Oxidized copper scale lip & rivets
        vec3 cop_lit = mix(copper * 0.45, mix(copper, accent, 0.35), 0.38 + 0.62 * diff) + vec3(0.95, 0.78, 0.58) * spec * 0.42;
        plate_col = mix(plate_col, cop_lit, clamp(copper_edge * 0.62 + rivet_dot * 0.75, 0.0, 1.0));

        // Keep unpicked label_radius (0.71) calm dark obsidian so cream text has >12:1 contrast
        float label_band = 1.0 - smoothstep(0.0, 0.20, abs(rs - 0.71));
        plate_col = mix(plate_col, obsidian * 0.85, label_band * 0.42 * (1.0 - h_pick));

        // Picked slice: heated forge-copper and molten gold scale-plate (>9:1 contrast with dark text_picked)
        vec3 forged_plate = mix(accent * 0.92, vec3(1.0, 0.82, 0.40), 0.32 + 0.24 * scale_dome + 0.14 * taper);
        forged_plate *= (0.85 + 0.20 * diff);
        plate_col = mix(plate_col, forged_plate, h_pick);

        // Furnace-ember lava veins glowing intensely between overlapping scales on hover
        float rest_smolder = 0.14 * pulse * forge_heat;
        float vein_intensity = clamp(rest_smolder + local_heat * 1.15 * pulse, 0.0, 1.45);
        vec3 lava_col = mix(ember * 0.75, vec3(1.0, 0.90, 0.46), clamp(local_heat * 0.72 + lava_n * 0.32, 0.0, 1.0));
        // Keep lava veins vivid along seams without muddying text readability on picked slice
        float vein_weight = seam_crack * mix(1.0, 0.62, label_band * h_pick);
        plate_col = mix(plate_col, lava_col * (0.45 + 0.75 * vein_intensity), clamp(vein_weight * (0.35 + 0.65 * local_heat), 0.0, 0.92));

        // Serrated obsidian-and-copper dorsal spines outside body_r
        float is_spine = smoothstep(body_r - 0.025, body_r + 0.012, rs);
        if (is_spine > 0.001) {
            float spine_ridge = 1.0 - smoothstep(0.0, 0.32, abs(spine_phase - 0.24));
            vec3 sp_obs = obsidian * (0.52 + 0.68 * diff) + vec3(0.45, 0.48, 0.58) * spec * 0.45;
            vec3 sp_cop = mix(cop_lit, accent * 1.12, is_crest * 0.45);
            // Copper edge bevel along leading serrated spine edge + obsidian core
            vec3 sp_col = mix(sp_obs, sp_cop, clamp(spine_ridge * 0.85 + is_crest * 0.45, 0.0, 1.0));
            // Incandescent furnace rim along spine root when slice is hovered (tapered to 0 at dividers)
            float spine_heat = clamp(h_pick * taper + m_prox * 0.5, 0.0, 1.0) * forge_heat;
            vec3 sp_lava = mix(ember * 0.75, vec3(1.0, 0.90, 0.46), clamp(spine_heat * 0.72 + lava_n * 0.32, 0.0, 1.0));
            float spine_root = 1.0 - smoothstep(0.0, 0.06, max(rs - body_r, 0.0));
            sp_col += sp_lava * spine_root * (0.22 + 0.78 * spine_heat) * forge_heat;
            plate_col = mix(plate_col, sp_col, is_spine);
        }

        // Raised riveted copper slice dividers (adapts cleanly to count 2..12)
        float div_dist = (0.5 * s.width - abs(s.angle)) * rs;
        float div_rib = (1.0 - smoothstep(0.011, 0.024, div_dist)) * (1.0 - is_spine);
        float div_ao = smoothstep(0.018, 0.052, div_dist);
        plate_col *= mix(1.0, mix(0.68, 1.0, div_ao), 1.0 - is_spine);
        plate_col = mix(plate_col, cop_lit * 1.05, div_rib);
        // Glowing ember seam flashing right along the divider edge of hovered slice
        float div_ember = (1.0 - smoothstep(0.018, 0.036, div_dist)) * (1.0 - div_rib) * (1.0 - is_spine);
        plate_col += lava_col * div_ember * local_heat * 0.65;

        lay(o, plate_col, serpent_mask);
    }

    // 3. Central Clockwork Furnace Escapement Hub (continuous, zero s.id seams!)
    float hub_mask = cover(rs - hub_r) * open_c;
    if (hub_mask > 0.001) {
        float h_grain = noise(ps * 20.0) * 0.08 - 0.04;
        vec3 hub_col = obsidian * vec3(0.55, 0.56, 0.64) + vec3(h_grain);

        // Counter-rotating recessed copper escapement gear around outer hub rim
        if (gears_on) {
            float inner_gear = gear_mask_eval(ps, 0.365, 0.255, 16.0, -t * 0.55);
            vec3 ig_col = mix(copper * 0.40, copper * 0.85, 0.5 + 0.5 * clamp(dot(normalize(ps + vec2(0.0001)), light_dir), 0.0, 1.0));
            hub_col = mix(hub_col, ig_col, inner_gear * 0.62);
        }

        // Keep center r < 0.26 calm, dark blackened gunmetal for >15:1 centre text contrast
        float core_plate = 1.0 - smoothstep(0.24, 0.29, rs);
        hub_col = mix(hub_col, vec3(0.052, 0.054, 0.070), core_plate * 0.82);

        // Outer beveled copper collar with subtle furnace-glow recess
        float collar = smoothstep(hub_r - 0.046, hub_r - 0.016, rs);
        float collar_glow = 1.0 - smoothstep(0.004, 0.016, abs(rs - (hub_r - 0.048)));
        float c_diff = 0.45 + 0.55 * clamp(dot(normalize(ps + vec2(0.0001)), light_dir), 0.0, 1.0);
        hub_col = mix(hub_col, mix(copper * 0.48, copper * 1.12, c_diff), collar);
        hub_col += ember * collar_glow * 0.45 * forge_heat;

        lay(o, hub_col, hub_mask);
    }

    // 4. Progress arc circling the clockwork escapement in molten forge lava
    float prog = progress_arc(ps, 0.415, 0.024);
    if (prog > 0.001) {
        vec3 p_col = mix(ember, accent, 0.52);
        lay(o, p_col, prog * open_c);
        o.rgb += p_col * prog * 0.32 * open_c * fade_out;
    }

    // 5. Incandescent forge heat aura radiating off hovered spines
    float heat_halo = exp(-max(d_serpent, 0.0) * 8.5) * (0.08 + 0.34 * h_pick * taper) * forge_heat;
    o.rgb += mix(ember, accent, 0.38) * heat_halo * open_c * fade_out;

    return o;
}
