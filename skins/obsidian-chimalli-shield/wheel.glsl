float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) < 0.00001 ? 0.00001 : 0.0));
}

vec3 ground(vec2 p) {
    float r = length(p);
    float stone = noise(p * 12.0) * 0.55 + noise(p * 28.0) * 0.45;
    vec3 basalt = mix(vec3(0.044, 0.066, 0.062), vec3(0.028, 0.040, 0.042), smoothstep(0.0, 1.9, r));
    basalt += vec3(0.015, 0.022, 0.020) * (stone - 0.5);
    // Faint carved temple step-grid
    float gx = step(0.92, abs(sin(p.x * 8.0))) + step(0.92, abs(sin(p.y * 8.0)));
    basalt += accent * 0.012 * clamp(gx, 0.0, 1.0) * (1.0 - smoothstep(0.5, 2.2, r));
    return basalt;
}

// Iridescent Quetzal emerald-turquoise-gold feather spectrum
vec3 quetzal_irid(float angle_shift, float sheen_amt) {
    vec3 em = quetzal;
    vec3 teal = vec3(0.05, 0.72, 0.76);
    vec3 gold_green = mix(quetzal, accent, 0.55);
    float s1 = 0.5 + 0.5 * sin(angle_shift * 3.2);
    float s2 = 0.5 + 0.5 * cos(angle_shift * 4.7 + 1.1);
    vec3 base = mix(em, teal, s1 * 0.65 * sheen_amt);
    base = mix(base, gold_green, s2 * 0.42 * sheen_amt);
    return base;
}

// Evaluate one layer of radiating ceremonial feathers around the Chimalli perimeter
void eval_plume_layer(
    vec2 p,
    float num_feathers,
    float ang_offset,
    float base_r,
    float len_top,
    float len_apron,
    float sway_phase,
    float t,
    out float mask,
    out float barb_tex,
    out float rachis,
    out float along,
    out float fid
) {
    float r = length(p);
    float a = safe_atan(p.y, p.x);
    // Lower ceremonial apron feathers sweep longer at the bottom (-PI/2)
    float lower_weight = 1.0 - smoothstep(-0.85, 0.15, sin(a));
    float breeze = sin(t * 2.1 + a * 3.0 + sway_phase) * 0.032 * smoothstep(base_r, base_r + 0.45, r);
    float a_sway = a + breeze + ang_offset;

    // Periodic angular feather cell (integer count -> zero -PI/+PI seam)
    float cell_f = (a_sway / TAU + 1.5) * num_feathers;
    fid = floor(mod(cell_f, num_feathers));
    float f_local = fract(cell_f) - 0.5;
    float jitter = hash(vec2(fid, sway_phase * 7.3));

    float f_len = mix(len_top, len_apron, lower_weight) + (jitter - 0.5) * 0.075;
    float tip_r = base_r + f_len;
    along = clamp((r - base_r) / max(f_len, 0.05), 0.0, 1.0);

    // Tapered lance-shaped feather width profile
    float half_w = mix(0.47, 0.14, pow(max(along, 0.0), 1.45)) * (0.86 + 0.28 * sin(along * 3.14159));
    // Subtle notch slits along feather vanes
    float notch = step(0.78, fract(along * 7.0 + jitter)) * 0.08 * smoothstep(0.25, 0.85, along);
    float edge_x = abs(f_local) - (half_w - notch);
    float d_x = edge_x * (TAU * r / num_feathers);
    float d_tip = r - tip_r;
    float d_base = base_r - 0.06 - r;

    // Rounded feather tip cap
    float tip_round = length(vec2(f_local * 0.85, max(along - 0.82, 0.0) * 4.5)) - 0.48;
    float d_feather = max(max(d_x, d_tip), max(d_base, tip_round * 0.06));
    mask = cover(d_feather);

    // Angled feather barbs sweeping outward from the central rachis spine
    float barb_coord = (along * 26.0 - abs(f_local) * 9.5);
    barb_tex = 0.5 + 0.5 * sin(barb_coord * TAU * 0.35);
    rachis = 1.0 - smoothstep(0.025, 0.075, abs(f_local));
}

// Aztec stepped-fret (xicalcoliuhqui) mosaic trim pattern (strictly periodic)
float stepped_mosaic(float ang, float band_u) {
    float seg = fract((ang / TAU + 1.0) * 18.0);
    float step_h = floor(seg * 4.0) / 4.0;
    float fret_a = step(abs(band_u - (0.18 + 0.64 * step_h)), 0.16);
    float fret_b = step(abs(seg - 0.5), 0.11) * step(0.15, band_u) * step(band_u, 0.85);
    float border = step(0.86, band_u) + step(band_u, 0.14);
    return clamp(max(max(fret_a, fret_b), border), 0.0, 1.0);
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

    vec2 m_dir = mouse_on > 0.5 ? normalize(mouse + vec2(0.0001, 0.0001)) : vec2(-0.52, 0.74);
    vec2 light_dir = normalize(mix(vec2(-0.52, 0.74), m_dir, 0.48 * mouse_on));

    vec2 ps = p / mix(0.75, 1.0, clamp(open_s, 0.0, 1.15));
    float rs = length(ps);
    float ang = safe_atan(ps.y, ps.x);

    // Slice lookup matching [wheel].open_turn = 0.5236, twist = 0.0
    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(ps, turn);
    float h_pick = clamp(s.heat, 0.0, 1.0);
    float u_div = abs(s.angle) / max(0.5 * s.width, 0.0001);
    float taper = cos(clamp(u_div, 0.0, 1.0) * 1.5707963);

    // Tapered radial lift for picked slice (zero at dividers)
    float pop_r = 0.042 * h_pick * taper;
    float shield_r = 0.96 + pop_r;
    float mirror_r = 0.39;

    // Grounded drop shadow behind feather fringe and Chimalli shield
    vec2 sh_p = ps - vec2(0.032, -0.048);
    float sh_r = length(sh_p);
    float sh_ang = safe_atan(sh_p.y, sh_p.x);
    float sh_ext = plumes_on ? mix(1.34, 1.48, 1.0 - smoothstep(-0.85, 0.15, sin(sh_ang))) : 0.99;
    float shadow_a = (1.0 - smoothstep(sh_ext - 0.14, sh_ext + 0.15, sh_r)) * 0.42 * open_c * fade_out;
    lay(o, vec3(0.01, 0.02, 0.018), shadow_a);

    // 1. Radiating Ceremonial Quetzal Emerald & Scarlet Macaw Feather Fringe
    if (plumes_on) {
        // Outer long iridescent Quetzal plumes
        float q_mask = 0.0;
        float q_barb = 0.0;
        float q_rachis = 0.0;
        float q_along = 0.0;
        float q_fid = 0.0;
        eval_plume_layer(ps, 36.0, 0.0, 0.90, 0.42, 0.58, 0.0, t, q_mask, q_barb, q_rachis, q_along, q_fid);

        if (q_mask > 0.001) {
            float view_shift = dot(vec2(cos(ang), sin(ang)), light_dir) * 2.2 + q_along * 1.9 + sin(t * 0.9) * 0.35;
            vec3 q_col = quetzal_irid(view_shift, iridescence);
            q_col *= (0.58 + 0.42 * q_barb) * mix(0.62, 1.18, smoothstep(0.0, 0.65, q_along));
            // Golden-emerald tip eye spot on every third ceremonial plume
            float eye_spot = step(0.62, fract(q_fid * 0.3333)) * smoothstep(0.66, 0.92, q_along);
            q_col = mix(q_col, mix(accent, vec3(0.22, 0.95, 0.72), 0.35), eye_spot * 0.55);
            // Bright iridescent flare on feathers aligned with the hovered slice
            q_col = mix(q_col, mix(quetzal * 1.35, accent * 1.15, 0.52), h_pick * taper * 0.62);
            // Central feather quill shaft (rachis)
            q_col = mix(q_col, mix(accent * 0.85, vec3(0.85, 0.95, 0.72), 0.4), q_rachis * 0.52);
            lay(o, q_col, q_mask * open_c);
        }

        // Inner overlapping scarlet macaw & ochre plumage collar
        float s_mask = 0.0;
        float s_barb = 0.0;
        float s_rachis = 0.0;
        float s_along = 0.0;
        float s_fid = 0.0;
        eval_plume_layer(ps, 28.0, 0.11, 0.88, 0.24, 0.36, 2.4, t, s_mask, s_barb, s_rachis, s_along, s_fid);

        if (s_mask > 0.001) {
            float is_gold_tip = smoothstep(0.68, 0.95, s_along);
            vec3 m_col = mix(scarlet * 0.55, scarlet * 1.15, 0.35 + 0.65 * s_barb);
            m_col = mix(m_col, accent * 1.08, is_gold_tip * 0.68);
            m_col *= mix(0.68, 1.08, smoothstep(0.0, 0.5, s_along));
            m_col = mix(m_col, accent * 0.95, s_rachis * 0.42);
            // Warm glow where hovered slice meets collar feathers
            m_col += accent * 0.22 * h_pick * taper;
            lay(o, m_col, s_mask * open_c);
        }
    }

    // 2. Main Chimalli Obsidian Shield Body & Stepped Gold Mosaic Trim
    float d_shield = rs - shield_r;
    float shield_mask = cover(d_shield) * open_c;
    if (shield_mask > 0.001) {
        // Periodic mineral grain for volcanic obsidian
        vec2 obs_uv = vec2(cos(ang), sin(ang)) * (1.8 + rs * 2.2);
        float obs_grain = fbm(obs_uv + vec2(1.7, -2.4));

        // Conchoidal obsidian sheen catching light_dir
        vec3 n_obs = normalize(vec3(ps * 0.62 + vec2(obs_grain - 0.5) * 0.16, 1.0));
        vec3 l = normalize(vec3(light_dir, 0.82));
        vec3 h_vec = normalize(l + vec3(0.0, 0.0, 1.0));
        float diff = clamp(dot(n_obs, l), 0.0, 1.0);
        float spec = pow(max(dot(n_obs, h_vec), 0.0), 38.0);
        float sheen_band = pow(max(dot(normalize(ps + vec2(0.0001, 0.0001)), light_dir), 0.0), 3.0);

        // Volcanic obsidian with subtle iridescent peacock-mineral glint
        vec3 obs_col = obsidian * (0.68 + 0.48 * diff);
        obs_col += mix(vec3(0.12, 0.28, 0.26), vec3(0.26, 0.16, 0.30), obs_grain) * sheen_band * 0.22 * iridescence;
        obs_col += vec3(0.55, 0.62, 0.72) * spec * 0.34;

        // Subtle etched Aztec sun-glyph arc inside each slice
        float glyph_r = abs(rs - 0.50);
        float glyph_ticks = step(0.45, cos(s.angle * 16.0)) * (1.0 - smoothstep(0.018, 0.032, glyph_r));
        obs_col = mix(obs_col, accent * 0.52, glyph_ticks * 0.28);

        // Keep label_radius band (0.65) deep smoked obsidian for >12:1 contrast with cream text
        float label_band = 1.0 - smoothstep(0.0, 0.20, abs(rs - 0.65));
        obs_col = mix(obs_col, obsidian * 0.84, label_band * 0.45 * (1.0 - h_pick));

        // Picked slice: hammered Aztec solar gold inlaid with warm amber luminescence
        float hammer = noise(ps * 28.0) * 0.10 - 0.05;
        vec3 gold_pick = mix(accent * 0.94, vec3(1.0, 0.88, 0.46), 0.34 + 0.22 * taper);
        gold_pick *= (0.86 + 0.22 * diff + hammer);
        gold_pick += vec3(0.95, 0.85, 0.55) * spec * 0.35;
        vec3 body_col = mix(obs_col, gold_pick, h_pick);

        // Raised hammered-gold radial ribs between slices (adapts to count 2..12)
        float div_dist = (0.5 * s.width - abs(s.angle)) * rs;
        float rib_mask = 1.0 - smoothstep(0.012, 0.026, div_dist);
        float rib_ao = smoothstep(0.018, 0.055, div_dist);
        body_col *= mix(0.66, 1.0, rib_ao);

        vec3 gold_frame = mix(accent * 0.52, mix(accent, vec3(1.0, 0.94, 0.68), 0.42), 0.38 + 0.62 * diff) + vec3(0.85, 0.78, 0.48) * spec * 0.48;
        body_col = mix(body_col, gold_frame, rib_mask);

        // Stepped Gold Mosaic Trim Ring (r from 0.82 to shield_r)
        float trim_in = 0.825 + pop_r * 0.75;
        float trim_mask = smoothstep(trim_in - 0.012, trim_in + 0.008, rs);
        if (trim_mask > 0.001) {
            float band_u = clamp((rs - trim_in) / max(shield_r - trim_in, 0.04), 0.0, 1.0);
            float fret = stepped_mosaic(ang, band_u);
            // Mosaic tesserae: hammered gold steps over turquoise-emerald & scarlet inlays
            float cell_alt = step(0.5, fract((ang / TAU + 1.0) * 9.0));
            vec3 tessera = mix(quetzal * 0.78, scarlet * 0.86, cell_alt * 0.45);
            tessera = mix(tessera, obsidian * 0.95, 0.28);
            tessera *= (0.65 + 0.45 * diff);
            vec3 trim_col = mix(tessera, gold_frame * 1.05, fret);
            // Crisp dark grout shadow along the inner seam of mosaic ring
            float trim_seam = 1.0 - smoothstep(0.0, 0.018, abs(rs - trim_in));
            trim_col *= (1.0 - 0.42 * trim_seam);
            body_col = mix(body_col, trim_col, trim_mask);
        }

        // Hammered golden rim edge specular
        float rim_hl = 1.0 - smoothstep(0.0, 0.020, abs(rs - shield_r));
        body_col += mix(accent, vec3(1.0, 0.94, 0.72), 0.5) * rim_hl * 0.38;

        lay(o, body_col, shield_mask);
    }

    // 3. Central Tezcatlipoca Smoked Obsidian Scrying Mirror (continuous, zero s.id seams!)
    float hub_mask = cover(rs - mirror_r) * open_c;
    if (hub_mask > 0.001) {
        float m_smoke = fbm(ps * 4.6 + vec2(t * 0.14, -t * 0.10));
        float m_nz = sqrt(max(1.0 - min(sq(rs / mirror_r) * 0.65, 0.92), 0.08));
        vec3 mn = normalize(vec3(ps * 1.35, m_nz));
        vec3 l = normalize(vec3(light_dir, 0.88));
        vec3 h_vec = normalize(l + vec3(0.0, 0.0, 1.0));
        float m_spec = pow(max(dot(mn, h_vec), 0.0), 52.0);

        // Deep glossy volcanic black glass for >15:1 centre text contrast
        vec3 mir_col = obsidian * vec3(0.42, 0.46, 0.56);
        // Ethereal emerald-violet scrying smoke strictly near the outer mirror bevel
        float smoke_ring = smoothstep(0.14, 0.34, rs);
        vec3 smoke_tint = mix(quetzal * 0.36, vec3(0.32, 0.18, 0.42), m_smoke);
        mir_col += smoke_tint * (0.28 * smoke_ring * iridescence);
        mir_col += vec3(0.75, 0.84, 0.88) * m_spec * 0.42 * smoothstep(0.10, 0.32, rs);

        // Stepped hammered-gold mirror bezel collar
        float collar = smoothstep(mirror_r - 0.044, mirror_r - 0.018, rs);
        float c_ticks = 0.85 + 0.15 * cos(ang * 24.0);
        vec3 c_gold = mix(accent * 0.58, accent * 1.15, clamp(dot(mn, l), 0.0, 1.0)) * c_ticks;
        mir_col = mix(mir_col, c_gold, collar);

        lay(o, mir_col, hub_mask);
    }

    // 4. Progress arc circling the obsidian mirror in molten Aztec gold
    float prog = progress_arc(ps, 0.405, 0.024);
    if (prog > 0.001) {
        vec3 p_col = mix(accent, vec3(1.0, 0.92, 0.58), 0.48);
        lay(o, p_col, prog * open_c);
        o.rgb += p_col * prog * 0.24 * open_c * fade_out;
    }

    // 5. Iridescent emerald-gold aura around hovered slice edge
    float pick_aura = exp(-max(d_shield, 0.0) * 9.0) * h_pick * taper * 0.30;
    o.rgb += mix(accent, quetzal * 1.25, 0.38) * pick_aura * open_c * fade_out;

    return o;
}
