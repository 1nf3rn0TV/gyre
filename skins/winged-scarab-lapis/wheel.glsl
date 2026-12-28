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
    float grain = noise(p * 14.0) * 0.5 + noise(p * 32.0) * 0.5;
    float band = sin(p.y * 18.0 + grain * 1.4) * 0.5 + 0.5;
    vec3 base = mix(vec3(0.035, 0.058, 0.135), vec3(0.062, 0.095, 0.205), smoothstep(0.0, 1.8, r));
    base += vec3(0.014, 0.018, 0.032) * (grain - 0.5);
    base += accent * 0.018 * smoothstep(0.82, 0.99, band) * (1.0 - smoothstep(0.6, 2.2, r));
    return base;
}

vec3 shade_gold(vec2 p, vec2 grad, vec2 light_dir, float wear) {
    vec3 n = normalize(vec3(grad * 2.2, 1.0));
    vec3 l = normalize(vec3(light_dir, 0.78));
    vec3 h = normalize(l + vec3(0.0, 0.0, 1.0));
    float diff = clamp(dot(n, l), 0.0, 1.0);
    float spec = pow(max(dot(n, h), 0.0), 28.0);
    float rim = pow(max(1.0 - n.z, 0.0), 2.0);
    float hammer = noise(p * 26.0) * 0.12 - 0.06;
    vec3 dark_gold = accent * vec3(0.36, 0.27, 0.14);
    vec3 bright_gold = mix(accent, vec3(1.0, 0.94, 0.72), 0.45);
    vec3 col = mix(dark_gold, accent, 0.35 + 0.65 * diff);
    col += bright_gold * (spec * 0.72 + rim * 0.18);
    col *= (1.0 + hammer * wear);
    return col;
}

vec3 shade_lapis(vec2 p, float vein_val, vec2 light_dir, float glint_boost) {
    float r = length(p);
    float dome_z = sqrt(max(1.0 - min(r * r * 0.45, 0.85), 0.12));
    vec3 n = normalize(vec3(p * 0.48, dome_z));
    vec3 l = normalize(vec3(light_dir, 0.85));
    vec3 h = normalize(l + vec3(0.0, 0.0, 1.0));
    float diff = clamp(dot(n, l), 0.0, 1.0);
    float spec = pow(max(dot(n, h), 0.0), 34.0);

    vec3 deep_lapis = lapis * vec3(0.45, 0.52, 0.68);
    vec3 rich_lapis = mix(deep_lapis, lapis * 1.18, 0.45 + 0.55 * diff);

    // Calcite mineral wisps
    float calcite = smoothstep(0.60, 0.84, vein_val);
    rich_lapis = mix(rich_lapis, mix(lapis, vec3(0.76, 0.82, 0.92), 0.42), calcite * 0.30);

    // Fine metallic pyrite flecks catching directional light
    vec2 cell = floor(p * 34.0);
    vec2 loc = fract(p * 34.0) - 0.5;
    float rnd = hash(cell);
    float rnd2 = hash(cell + vec2(17.3, 9.1));
    float speck_mask = step(0.84, rnd) * (1.0 - smoothstep(0.06, 0.32, length(loc - (vec2(rnd, rnd2) - 0.5) * 0.45)));
    float sparkle_ang = dot(normalize(vec2(cos(rnd * TAU), sin(rnd * TAU))), light_dir) * 0.5 + 0.5;
    float glint = speck_mask * pow(max(sparkle_ang, 0.0), 2.5) * pyrite * glint_boost;

    vec3 col = rich_lapis + vec3(0.24, 0.34, 0.55) * spec * 0.32;
    col += mix(accent, vec3(1.0, 0.93, 0.68), 0.45) * glint * 1.15;
    return col;
}

vec3 shade_cabochon(vec2 local_p, float rad, vec3 gem_col, vec2 light_dir) {
    vec2 q = local_p / max(rad, 0.001);
    float q2 = dot(q, q);
    float nz = sqrt(max(1.0 - min(q2, 0.98), 0.02));
    vec3 n = normalize(vec3(q * 0.92, nz));
    vec3 l = normalize(vec3(light_dir, 0.85));
    vec3 h = normalize(l + vec3(0.0, 0.0, 1.0));
    float diff = clamp(dot(n, l), 0.0, 1.0);
    float spec = pow(max(dot(n, h), 0.0), 42.0);
    float bounce = smoothstep(-0.3, 0.8, dot(q, -light_dir)) * 0.28;
    vec3 col = gem_col * (0.34 + 0.72 * diff) + gem_col * bounce;
    col += vec3(1.0, 0.96, 0.88) * spec * 0.78;
    return col;
}

// Wing SDF and cloisonne feather tier evaluator (mirrored left/right)
void eval_wings(vec2 p, float open_f, out float d_wing, out float tier_id, out float cloison_line, out float feather_idx, out vec2 cell_uv) {
    d_wing = 10.0;
    tier_id = 0.0;
    cloison_line = 0.0;
    feather_idx = 0.0;
    cell_uv = vec2(0.0);

    vec2 q = vec2(abs(p.x), p.y);
    // Gentle upward royal pectoral arch as x extends outward
    float arch = 0.24 * smoothstep(0.68, 1.50, q.x) - 0.05 * smoothstep(1.15, 1.55, q.x);
    // Slight wing fold during open animation
    float span = mix(0.62, 1.0, clamp(open_f, 0.0, 1.08));
    vec2 w = vec2((q.x - 0.72) / max(span, 0.2), q.y - arch);

    // Outer tapered wing silhouette envelope (cleanly inside r < 1.54 even on open overshoot)
    float u = clamp(w.x / 0.72, 0.0, 1.0);
    float top_edge = 0.33 * (1.0 - 0.28 * sq(u)) + 0.045 * sin(u * 3.14159);
    float bot_edge = -0.33 * (1.0 - 0.72 * pow(max(u, 0.0), 1.35));

    // Scalloped primary feather tips along lower/outer edge
    float plume_wave = 7.0;
    float p_coord = clamp((w.x * 1.12 - w.y * 0.38) * plume_wave, 0.0, plume_wave);
    float p_idx = floor(p_coord);
    float p_frac = fract(p_coord);
    float tip_scallop = 0.040 * sin(p_frac * 3.14159) * smoothstep(0.18, 0.55, u);

    float d_top = w.y - top_edge;
    float d_bot = (bot_edge - tip_scallop) - w.y;
    float d_right = w.x - (0.72 + 0.028 * sin(clamp((w.y - bot_edge) / max(top_edge - bot_edge, 0.05), 0.0, 1.0) * 18.84));
    float d_left = -w.x - 0.08;

    // Smooth rounded wing outer tip
    float env = max(max(d_top, d_bot), max(d_right, d_left));
    float tip_cap = length(vec2(max(w.x - 0.60, 0.0) * 1.35, (w.y - 0.04) * 1.15)) - 0.24;
    d_wing = max(env, tip_cap - 0.09);

    // Three cloisonne tiers from top shoulder down to primary flight feathers
    float rel_y = clamp((top_edge - w.y) / max(top_edge - bot_edge, 0.06), 0.0, 1.0);
    float t_lo = 0.0;
    float t_hi = 0.28;
    if (rel_y < 0.28) {
        tier_id = 1.0; // Shoulder lapis coverts
        t_lo = 0.0;
        t_hi = 0.28;
    } else if (rel_y < 0.56) {
        tier_id = 2.0; // Turquoise / carnelian middle coverts
        t_lo = 0.28;
        t_hi = 0.56;
    } else {
        tier_id = 3.0; // Sweeping primary flight feathers
        t_lo = 0.56;
        t_hi = 1.0;
    }

    float tier_seam1 = abs(rel_y - 0.28);
    float tier_seam2 = abs(rel_y - 0.56);
    float tier_seam = min(tier_seam1, tier_seam2);

    // Feather rib lines radiating smoothly along the wing sweep (aligned with integer cell bounds)
    float rib_freq = tier_id < 1.5 ? 11.0 : (tier_id < 2.5 ? 9.0 : 7.0);
    float sweep = (w.x - 0.14 * (rel_y - 0.35)) * rib_freq;
    float s_frac = fract(sweep);
    float rib_dist = min(s_frac, 1.0 - s_frac) / rib_freq;
    feather_idx = floor(sweep);
    cell_uv = vec2(s_frac - 0.5, (rel_y - t_lo) / max(t_hi - t_lo, 0.01) - 0.5);

    float gold_rib = 1.0 - smoothstep(0.007, 0.017, rib_dist);
    float gold_tier = 1.0 - smoothstep(0.018, 0.042, tier_seam);
    float gold_border = 1.0 - smoothstep(0.014, 0.032, abs(d_wing));
    cloison_line = clamp(max(max(gold_rib, gold_tier), gold_border), 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float open_c = clamp(open, 0.0, 1.0);
    float open_s = max(open, 0.001);
    float px = 1.0 / max(radius, 1.0);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float t = time * speed;

    // Interactive museum spotlight following mouse gently
    vec2 m_dir = mouse_on > 0.5 ? normalize(mouse + vec2(0.0001, 0.0001)) : vec2(-0.55, 0.72);
    vec2 light_dir = normalize(mix(vec2(-0.55, 0.72), m_dir, 0.45 * mouse_on));

    // Scale coordinates gently during open animation
    vec2 ps = p / mix(0.74, 1.0, clamp(open_s, 0.0, 1.15));
    float rs = length(ps);

    // Slice lookup matching [wheel].open_turn = 0.5236, twist = 0.0
    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(ps, turn);
    float h_pick = clamp(s.heat, 0.0, 1.0);
    float u_div = abs(s.angle) / max(0.5 * s.width, 0.0001);
    float taper = cos(clamp(u_div, 0.0, 1.0) * 1.5707963);

    // Compute wing geometry
    float d_wing = 10.0;
    float tier_id = 0.0;
    float cloison_line = 0.0;
    float feather_idx = 0.0;
    vec2 cell_uv = vec2(0.0);
    if (wings_on) {
        eval_wings(ps, open_s, d_wing, tier_id, cloison_line, feather_idx, cell_uv);
    }

    // Top solar Aten disc and twin scarab golden horns
    vec2 sun_pos = vec2(0.0, 1.13);
    float d_sun = length(ps - sun_pos) - 0.135;
    vec2 horn_p = vec2(abs(ps.x), ps.y);
    float d_horn = sd_capsule(horn_p, vec2(0.11, 0.99), vec2(0.18, 1.13), 0.026);
    d_horn = min(d_horn, sd_capsule(horn_p, vec2(0.18, 1.13), vec2(0.13, 1.24), 0.020));

    // Bottom royal shen-ring clasp
    vec2 shen_p = ps - vec2(0.0, -1.11);
    float d_shen_ring = abs(length(shen_p) - 0.088) - 0.026;
    float d_shen_bar = sd_capsule(ps, vec2(-0.11, -1.20), vec2(0.11, -1.20), 0.022);
    float d_shen = min(d_shen_ring, d_shen_bar);

    // Tapered radial lift for picked slice (zero at dividers)
    float pop_r = 0.045 * h_pick * taper;
    float outer_r = 1.02 + pop_r;
    float inner_r = 0.395;
    float d_disc = rs - outer_r;

    // Combined silhouette distance for grounded temple drop shadow
    float d_all = min(d_disc, min(d_sun, min(d_horn, d_shen)));
    if (wings_on) {
        d_all = min(d_all, d_wing);
    }
    vec2 sh_p = ps - vec2(0.03, -0.045);
    float d_sh_disc = length(sh_p) - 1.03;
    float d_sh_wing = 10.0;
    if (wings_on) {
        float tmp1 = 0.0;
        float tmp2 = 0.0;
        float tmp3 = 0.0;
        vec2 tmp4 = vec2(0.0);
        eval_wings(sh_p, open_s, d_sh_wing, tmp1, tmp2, tmp3, tmp4);
    }
    float d_shadow = min(d_sh_disc, d_sh_wing);
    float shadow_a = (1.0 - smoothstep(-0.02, 0.19, d_shadow)) * 0.44 * open_c * fade_out;
    lay(o, vec3(0.01, 0.02, 0.05), shadow_a);

    // 1. Feathered cloisonne sun-wings behind the central bezel
    if (wings_on) {
        float wing_mask = cover(d_wing) * open_c;
        if (wing_mask > 0.001) {
            float vein_w = fbm(ps * 5.5 + vec2(3.1, 1.7));
            float parity = mod(abs(feather_idx), 2.0);
            vec3 wing_gem = vec3(0.0);
            if (tier_id < 1.5) {
                wing_gem = shade_lapis(ps * 1.1, vein_w, light_dir, 0.85);
            } else if (tier_id < 2.5) {
                vec3 mid_col = parity < 0.5 ? turquoise : carnelian;
                wing_gem = shade_cabochon(cell_uv * 0.24, 0.14, mid_col, light_dir);
            } else {
                vec3 prim_col = parity < 0.5 ? lapis * 1.08 : mix(turquoise, lapis, 0.42);
                wing_gem = shade_lapis(ps * 1.25, vein_w, light_dir, 0.70);
                wing_gem = mix(wing_gem, shade_cabochon(cell_uv * 0.22, 0.15, prim_col, light_dir), 0.55);
            }

            // Sympathetic golden glint across wings when hovering any slice
            float wing_glow = 0.0;
            for (int i = 0; i < 12; i++) {
                if (float(i) >= count) {
                    break;
                }
                wing_glow = max(wing_glow, clamp(heat(float(i)), 0.0, 1.0));
            }
            wing_gem += accent * 0.12 * wing_glow * (1.0 - smoothstep(0.7, 1.48, abs(ps.x)));

            // Gold cloisonne wire partitions & beveled outer wing rim
            vec2 w_grad = normalize(vec2(ps.x, ps.y - 0.12) + vec2(0.0001, 0.0001));
            vec3 w_gold = shade_gold(ps * 1.2, w_grad * (0.4 + 0.6 * cloison_line), light_dir, 0.9);
            float bevel_ao = smoothstep(0.0, 0.055, -d_wing);
            vec3 wing_col = mix(wing_gem * (0.72 + 0.28 * bevel_ao), w_gold, cloison_line);
            lay(o, wing_col, wing_mask);
        }
    }

    // 2. Top Aten solar disc, horns, and bottom shen clasp
    float fin_gold_mask = cover(min(d_horn, d_shen)) * open_c;
    if (fin_gold_mask > 0.001) {
        vec2 fg_grad = normalize(ps + vec2(0.0001, 0.0001));
        lay(o, shade_gold(ps * 1.6, fg_grad, light_dir, 1.0), fin_gold_mask);
    }
    float sun_bezel = cover(d_sun - 0.028) * open_c;
    if (sun_bezel > 0.001) {
        vec2 s_loc = ps - sun_pos;
        vec2 s_grad = normalize(s_loc + vec2(0.0001, 0.0001));
        lay(o, shade_gold(ps * 1.8, s_grad, light_dir, 0.8), sun_bezel);
        float sun_gem = cover(d_sun + 0.012) * open_c;
        vec3 aten_col = shade_cabochon(s_loc, 0.125, carnelian * 1.12, light_dir);
        aten_col += vec3(0.45, 0.22, 0.04) * (0.5 + 0.5 * sin(t * 2.1)) * (1.0 - smoothstep(0.0, 0.12, length(s_loc)));
        lay(o, aten_col, sun_gem);
    }

    // 3. Main Pectoral Disc: Lapis tablets, gold cloisons, and turquoise/carnelian rim bezels
    float disc_mask = cover(d_disc) * open_c;
    if (disc_mask > 0.001) {
        // Periodic angular coordinate (zero -PI/+PI seam)
        float ang = safe_atan(ps.y, ps.x);
        vec2 ring_uv = vec2(cos(ang), sin(ang)) * (1.6 + rs * 2.1);
        float lapis_vein = fbm(ring_uv + vec2(2.3, -1.4));

        // Base deep lapis tablet for unpicked slices (high contrast for cream text)
        vec3 tablet_col = shade_lapis(ps, lapis_vein, light_dir, 1.0);
        // Deepen gently around label_radius (0.70) to guarantee crisp readability
        float label_band = 1.0 - smoothstep(0.0, 0.22, abs(rs - 0.70));
        tablet_col = mix(tablet_col, tablet_col * 0.78, label_band * (1.0 - h_pick));

        // Subtle cartouche engraved frame inside each slice
        float div_dist = (0.5 * s.width - abs(s.angle)) * rs;
        float inner_frame_r = min(abs(rs - 0.455), abs(rs - 0.915));
        float cartouche_line = (1.0 - smoothstep(0.005, 0.013, min(inner_frame_r, abs(div_dist - 0.036)))) *
            step(0.450, rs) * step(rs, 0.920) * step(0.032, div_dist);
        tablet_col = mix(tablet_col, accent * 0.85, cartouche_line * 0.42);

        // Picked slice: illuminates into radiant hammered solar gold
        vec2 sl_grad = normalize(ps + vec2(0.0001, 0.0001)) * 0.35 + vec2(sin(s.angle * 3.0), cos(rs * 9.0)) * 0.15;
        vec3 solar_gold = mix(accent * 1.06, vec3(0.99, 0.87, 0.48), 0.36 + 0.16 * taper);
        solar_gold = mix(solar_gold * 0.86, solar_gold, 0.55 + 0.45 * clamp(dot(normalize(vec3(sl_grad, 1.0)), normalize(vec3(light_dir, 0.8))), 0.0, 1.0));
        float sun_ray = 0.5 + 0.5 * cos(s.angle * 10.0) * sin(rs * 18.0 - t * 1.4);
        solar_gold += vec3(0.08, 0.05, 0.01) * sun_ray * taper;
        tablet_col = mix(tablet_col, solar_gold, h_pick);

        // Raised gold outer rim bezel, inner collar, and radial cloison dividers
        float rim_band = smoothstep(0.915 + pop_r, 0.935 + pop_r, rs);
        float collar_band = 1.0 - smoothstep(0.422, 0.442, rs);
        float div_wire = 1.0 - smoothstep(0.011, 0.024, div_dist);
        float gold_struct = clamp(max(max(rim_band, collar_band), div_wire), 0.0, 1.0);

        // Bevel AO next to gold ribs
        float rib_ao = smoothstep(0.016, 0.055, div_dist) * smoothstep(0.425, 0.475, rs) * (1.0 - smoothstep(0.875 + pop_r, 0.925 + pop_r, rs));
        tablet_col *= mix(0.68, 1.0, rib_ao);

        vec2 rim_grad = normalize(ps + vec2(0.0001, 0.0001));
        vec3 frame_gold = shade_gold(ps * 1.4, rim_grad * (0.5 + 0.5 * rim_band), light_dir, 0.9);
        vec3 wheel_col = mix(tablet_col, frame_gold, gold_struct);

        // Alternating turquoise and carnelian bezel gems set into the outer rim per slice
        float gem_r = 0.968 + pop_r * 0.85;
        vec2 gem_local = vec2(s.angle * gem_r, rs - gem_r);
        float gem_rad = min(0.036, 0.24 * s.width * gem_r);
        float d_gem = length(gem_local) - gem_rad;
        float gem_seat = 1.0 - smoothstep(0.0, 0.014, abs(d_gem));
        wheel_col = mix(wheel_col, frame_gold * 1.12, gem_seat * 0.7);
        if (d_gem < 0.005) {
            float is_carn = mod(s.id, 2.0);
            vec3 g_tint = is_carn > 0.5 ? carnelian : turquoise;
            g_tint = mix(g_tint, vec3(1.0, 0.78, 0.35), h_pick * 0.28);
            vec3 g_col = shade_cabochon(gem_local, gem_rad, g_tint, light_dir);
            wheel_col = mix(wheel_col, g_col, cover(d_gem));
        }

        // Outer metallic gold chamfer lip
        float edge_hl = 1.0 - smoothstep(0.0, 0.022, abs(rs - outer_r));
        wheel_col += mix(accent, vec3(1.0, 0.95, 0.75), 0.5) * edge_hl * 0.32;

        lay(o, wheel_col, disc_mask);
    }

    // 4. Central Royal Scarab Carapace Medallion (continuous, zero s.id seams!)
    float hub_r = inner_r + 0.012;
    float hub_mask = cover(rs - hub_r) * open_c;
    if (hub_mask > 0.001) {
        float hub_vein = fbm(ps * 4.5 + vec2(-1.8, 2.6));
        vec3 hub_col = shade_lapis(ps * 1.35, hub_vein, light_dir, 0.75);
        // Darken core center so centre text has crisp contrast over any desktop
        hub_col *= mix(0.54, 0.82, smoothstep(0.08, 0.36, rs));

        // Sculpted scarab carapace relief (elytra wing-cases + pronotum arch)
        float elytra_oval = length(vec2(ps.x * 1.22, (ps.y + 0.04) * 1.02)) - 0.30;
        float suture = (1.0 - smoothstep(0.004, 0.014, abs(ps.x))) * (1.0 - smoothstep(-0.02, 0.06, ps.y)) * (1.0 - smoothstep(-0.03, 0.02, elytra_oval));
        float pronotum_arc = (1.0 - smoothstep(0.005, 0.016, abs((ps.y - 0.06) + 0.55 * sq(ps.x)))) * (1.0 - smoothstep(-0.02, 0.02, elytra_oval));
        float carapace_rim = 1.0 - smoothstep(0.005, 0.016, abs(elytra_oval));
        float scarab_gold = clamp(max(max(suture, pronotum_arc), carapace_rim) * 0.45, 0.0, 1.0);
        // Keep central text corridor calm and clear
        float center_clear = smoothstep(0.14, 0.29, rs);
        hub_col = mix(hub_col, accent * 0.75, scarab_gold * (0.28 + 0.72 * center_clear));

        // Raised golden collar bezel around scarab
        float bezel_w = smoothstep(hub_r - 0.046, hub_r - 0.022, rs);
        vec2 hb_grad = normalize(ps + vec2(0.0001, 0.0001));
        hub_col = mix(hub_col, shade_gold(ps * 1.8, hb_grad, light_dir, 0.9), bezel_w);

        lay(o, hub_col, hub_mask);
    }

    // 5. Progress arc hugging the scarab bezel
    float prog = progress_arc(ps, 0.415, 0.022);
    if (prog > 0.001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.92, 0.62), 0.55);
        lay(o, prog_col, prog * open_c);
        o.rgb += prog_col * prog * 0.24 * open_c * fade_out;
    }

    // 6. Soft solar aura glow around picked slice and Aten sun disc
    float sun_aura = exp(-max(d_sun, 0.0) * 9.5) * 0.22 * (0.75 + 0.25 * sin(t * 2.1));
    float pick_aura = exp(-max(d_disc, 0.0) * 10.0) * h_pick * taper * 0.28;
    o.rgb += mix(accent, vec3(1.0, 0.82, 0.36), 0.4) * (sun_aura + pick_aura) * open_c * fade_out;

    return o;
}
