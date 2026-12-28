float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) + abs(y) < 0.00001 ? 1.0 : x);
}

// Rounded annular wedge tile SDF in local slice coordinates (r, s.angle)
// Smooth rounded corners + scalloped outer crown, guaranteed strictly inside its slice sector
float sd_mahjong_tile(float r, float sang, float half_w, float r_in, float r_out_base, float gap_arc, float cr) {
    float safe_r = max(r, 0.25);
    float u = clamp(abs(sang) / max(half_w, 0.0001), 0.0, 1.0);
    float scallop = 0.044 * cos(u * 1.5707963);
    float r_out = r_out_base + scallop;
    float edge_arc = (half_w - abs(sang)) * safe_r - gap_arc;
    float d_side = -edge_arc;
    float d_in = r_in - r;
    float d_out = r - r_out;
    float d_rad = max(d_in, d_out);
    vec2 q = vec2(d_side + cr, d_rad + cr);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - cr;
}

vec3 jade_material(vec3 base_j, vec2 uv, vec2 dir, vec2 ldir, float dome_h) {
    float vein = fbm(uv * 3.8);
    float cloud = noise(uv * 8.5 + vec2(vein * 1.4, -vein * 1.1));
    vec3 deep_j = base_j * 0.56;
    vec3 translucent_j = mix(base_j * 1.24, vec3(0.42, 0.84, 0.64), 0.28);
    vec3 col = mix(deep_j, translucent_j, smoothstep(0.24, 0.82, vein * 0.65 + cloud * 0.35));
    // Subsurface nephrite glow toward thin beveled edges
    float ndl = 0.5 + 0.5 * dot(dir, ldir);
    float sss = pow(max(1.0 - dome_h, 0.0), 2.0) * (0.45 + 0.55 * ndl);
    col += mix(base_j, vec3(0.55, 0.95, 0.72), 0.45) * sss * 0.32;
    col *= 0.78 + 0.30 * ndl;
    col += vec3(0.92, 1.0, 0.95) * pow(max(ndl, 0.0), 10.0) * 0.26;
    return col;
}

vec3 bone_ivory_material(vec3 base_iv, vec2 uv, vec2 dir, vec2 ldir, float dome_h) {
    float grain = noise(uv * vec2(18.0, 4.5)) * 0.6 + noise(uv * vec2(42.0, 10.0)) * 0.4;
    vec3 col = mix(base_iv * 0.93, base_iv * 1.05, grain);
    // Warm bone translucency along tactile pillow bevel
    float ndl = 0.5 + 0.5 * dot(dir, ldir);
    col *= 0.88 + 0.16 * ndl;
    col = mix(col * 0.92, col, smoothstep(0.0, 0.42, dome_h));
    // Soft polished satin specular reflection
    float spec = pow(max(ndl, 0.0), 8.0) * (0.35 + 0.65 * (1.0 - dome_h));
    col += vec3(1.0, 0.99, 0.94) * spec * 0.20;
    return col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.043, 0.102, 0.078);
    float vig = 1.0 - smoothstep(0.22, 1.92, r);
    vec3 col = base * (0.68 + 0.46 * vig);
    // Woven emerald mahjong baize table felt
    float felt = fbm(p * 7.5);
    float weave = sin(p.x * 160.0) * sin(p.y * 160.0) * 0.010;
    col += vec3(0.014, 0.032, 0.022) * (felt - 0.45) + vec3(weave);
    // Subtle gold silk table border frame
    float frame = 1.0 - smoothstep(0.0, 0.008, abs(r - 1.34));
    float frame2 = 1.0 - smoothstep(0.0, 0.005, abs(r - 1.38));
    col += vec3(0.32, 0.26, 0.12) * clamp(frame * 0.45 + frame2 * 0.25, 0.0, 1.0);
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68) {
        return o;
    }

    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return o;
    }

    float op_scale = mix(0.32, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.08;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;
    float turn = (1.0 - open) * 0.5236;
    float a = safe_atan(q.x, q.y) - turn;
    float t = time * speed;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float pop_taper = cos(u * 1.5707963);

    vec2 raw_l = mix(vec2(-0.48, 0.88), mouse * 0.72 + vec2(-0.18, 0.80), mouse_on * 0.55);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    float fade_out = 1.0 - smoothstep(1.38, 1.64, raw_r);
    float open_fade = clamp(open, 0.0, 1.0);

    // Rigid physical radial hover lift (zero bending, zero seam tear because tiles have real gaps)
    float lift_amt = min(h_pop, 1.35) * 0.042 * tile_lift;
    float tile_gap = (count >= 10.0) ? 0.015 : 0.022;
    float corner_r = (count >= 10.0) ? 0.044 : 0.062;

    // 1. Soft seamless table drop shadow beneath wreath + elevated shadow for any lifted tile
    float base_sh = (1.0 - smoothstep(0.96, 1.34, length(q + ldir * 0.036))) * 0.44 * fade_out * vis;
    lay(o, vec3(0.014, 0.030, 0.022), base_sh);

    float lifted_sh = 0.0;
    float step_w = TAU / max(count, 2.0);
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float fi = float(i);
        float hi = clamp(heat(fi), 0.0, 1.0);
        if (hi > 0.01) {
            float ca = fi * step_w;
            vec2 sh_p = q + ldir * (0.045 * hi * tile_lift);
            float sh_pr = length(sh_p);
            float sh_pa = safe_atan(sh_p.x, sh_p.y) - turn;
            float da = mod(sh_pa - ca + 3.14159265, TAU) - 3.14159265;
            float d_sh_i = sd_mahjong_tile(sh_pr, da, 0.5 * step_w, 0.45 + 0.042 * hi * tile_lift, 1.05 + 0.042 * hi * tile_lift, tile_gap * 0.65, corner_r);
            lifted_sh = max(lifted_sh, (1.0 - smoothstep(-0.02, 0.12, d_sh_i)) * hi * 0.50);
        }
    }
    if (lifted_sh > 0.001) {
        lay(o, vec3(0.010, 0.024, 0.018), lifted_sh * fade_out * vis);
    }

    // 2. Subtle woven baize felt wreath collar bridging tiles and centre disc (r = 0.36 .. 0.53)
    float d_baize = r - 0.530;
    float baize_cov = cover(d_baize);
    if (baize_cov > 0.001) {
        float b_weave = 0.96 + 0.04 * sin(q.x * 140.0) * sin(q.y * 140.0);
        vec3 bcol = baize * b_weave * (0.85 + 0.22 * (1.0 - smoothstep(0.36, 0.530, r)));
        lay(o, bcol, baize_cov * 0.94 * vis);
    }

    // Tight crisp per-tile contact shadow tucked cleanly inside each tile gap (zero divider seam)
    float d_tile_contact = sd_mahjong_tile(
        r,
        s.angle,
        half_w,
        0.436 + lift_amt,
        1.054 + lift_amt,
        max(tile_gap - 0.005, 0.010),
        corner_r + 0.008
    );
    float contact_sh = (1.0 - smoothstep(-0.006, 0.009, d_tile_contact)) * 0.38 * fade_out * vis;
    lay(o, vec3(0.012, 0.026, 0.020), contact_sh);

    // 3. Lower Imperial Jade backing slab (thick dual-layered bamboo/jade Mahjong tile base!)
    float jade_rim = 0.036 + 0.008 * h * tile_lift;
    float d_jade = sd_mahjong_tile(
        r,
        s.angle,
        half_w,
        0.436 + lift_amt,
        1.010 + lift_amt + jade_rim,
        max(tile_gap - 0.004, 0.010),
        corner_r + 0.006
    );
    float jade_cov = cover(d_jade);
    if (jade_cov > 0.001) {
        float j_dome = clamp(-d_jade / 0.048, 0.0, 1.0);
        vec2 j_uv = vec2(cos(a), sin(a)) * r * 1.4;
        vec3 jcol = jade_material(jade, j_uv, dir, ldir, j_dome);
        // Sculpted chamfer rim along outer jade thickness
        float j_lip = 1.0 - smoothstep(0.0, 0.016, abs(d_jade + 0.012));
        jcol += vec3(0.62, 0.94, 0.76) * j_lip * (0.24 + 0.28 * h);
        // Subtle dovetail-joint shadow line where jade meets upper bone-ivory face
        float dove_ao = 1.0 - smoothstep(0.0, 0.038, abs(d_jade + 0.032));
        jcol *= 1.0 - dove_ao * 0.24;
        lay(o, jcol, jade_cov * vis);
    }

    // 4. Upper sculpted Bone-Ivory tile face (transforms to gilded imperial-jade winning tile on hover)
    float d_face = sd_mahjong_tile(
        r,
        s.angle,
        half_w,
        0.454 + lift_amt,
        1.008 + lift_amt,
        tile_gap + 0.012,
        corner_r
    );
    float face_cov = cover(d_face);
    if (face_cov > 0.001) {
        float bevel_w = 0.052;
        float dome_h = smoothstep(0.0, bevel_w, -d_face);
        vec2 f_uv = vec2(s.angle * 1.6, r * 1.8);

        // Unpicked: smooth warm polished bone-ivory face (>13:1 contrast with dark #1b1610 text)
        vec3 iv_col = bone_ivory_material(ivory, f_uv, dir, ldir, dome_h);
        // Soft tactile pillow bevel shadow around the curved bone shoulder
        float shoulder_hi = (1.0 - smoothstep(0.0, 0.018, abs(d_face + 0.022))) * (0.45 + 0.55 * (0.5 + 0.5 * dot(dir, ldir)));
        iv_col += vec3(1.0, 0.99, 0.94) * shoulder_hi * 0.22;

        // Picked: lustrous imperial-jade winning tile face (>10:1 contrast with #fff7de text_picked)
        // Framed by a gleaming bone-ivory beveled shoulder so the dual-layer craft stays visible!
        vec2 pj_uv = vec2(cos(a), sin(a)) * r * 1.5;
        vec3 win_jade = jade_material(jade * 0.72, pj_uv, dir, ldir, dome_h);
        // Calm deep jade center under label_radius = 0.69 for razor-sharp white-gold text_picked
        float label_zone = smoothstep(0.55, 0.63, r - lift_amt) * (1.0 - smoothstep(0.76, 0.85, r - lift_amt));
        win_jade = mix(win_jade, jade * 0.64, label_zone * 0.52);
        // Gleaming bone-ivory bevel lip framing the lifted winning tile
        float iv_frame = 1.0 - smoothstep(0.018, 0.036, -d_face);
        vec3 picked_col = mix(win_jade, iv_col * 1.04, iv_frame * 0.88);

        vec3 col = mix(iv_col, picked_col, h);

        // Crisp engraved suit border & corner fretwork well outside the label zone
        if (suit_border) {
            float d_border_outer = abs(d_face + 0.048);
            float d_border_inner = abs(d_face + 0.068);
            float b_outer = 1.0 - smoothstep(0.002, 0.007, d_border_outer);
            float b_inner = 1.0 - smoothstep(0.002, 0.006, d_border_inner);
            float border_m = clamp(b_outer * 0.92 + b_inner * 0.52, 0.0, 1.0);

            // Traditional alternating bamboo-emerald & vermilion-crimson engraved suit ink
            float suit_par = mod(s.id, 2.0);
            vec3 ink_unpicked = mix(jade * 0.82, accent * 0.94, suit_par);
            vec3 ink_picked = vec3(0.95, 0.82, 0.46);
            vec3 engrave_col = mix(ink_unpicked, ink_picked, h);
            col = mix(col, engrave_col, border_m * 0.86);

            // Carved miniature Mahjong circle/dot (tongzi) & bamboo pip accents near outer/inner tile margins
            vec2 top_pip = vec2(s.angle * 0.92, (r - lift_amt) - 0.918);
            float pr = length(top_pip);
            float pip_ring = (1.0 - smoothstep(0.002, 0.006, abs(pr - 0.026))) + cover(pr - 0.011);
            vec2 bot_pip = vec2(s.angle * 0.535, (r - lift_amt) - 0.535);
            float br = length(bot_pip);
            float bot_m = (1.0 - smoothstep(0.002, 0.005, abs(br - 0.016))) + cover(br - 0.007);
            float pips = clamp(pip_ring + bot_m, 0.0, 1.0);
            vec3 pip_col = mix(mix(accent * 0.95, jade * 0.85, suit_par), vec3(0.98, 0.88, 0.56), h);
            col = mix(col, pip_col, pips * 0.82);
        }

        // Tactile ambient occlusion along tile bottom bevel lip
        float edge_ao = smoothstep(-0.002, 0.018, -d_face);
        col *= 0.88 + 0.12 * edge_ao;

        lay(o, col, face_cov * vis);
    }

    // 5. Central carved imperial-jade & bone-ivory East-Wind dealer medallion (r = 0.0 .. 0.430, zero s.id)
    float d_outer_rim = max(0.376 - r, r - 0.428);
    float rim_cov = cover(d_outer_rim);
    if (rim_cov > 0.001) {
        float u_r = clamp((r - 0.376) / 0.052, 0.0, 1.0);
        float dome_r = sin(u_r * 3.14159265);
        vec3 rim_col = bone_ivory_material(ivory * 0.98, vec2(cos(a), sin(a)) * r * 2.0, dir, ldir, dome_r);
        // Crimson lacquer engraved key-fret ticks around ivory collar
        float key_t = smoothstep(0.75, 0.92, cos(a * 24.0)) * smoothstep(0.392, 0.400, r) * (1.0 - smoothstep(0.410, 0.418, r));
        rim_col = mix(rim_col, accent * 0.92, key_t * 0.58);
        lay(o, rim_col, rim_cov * vis);
    }

    // Vermilion-gold lacquer progress arc inlaid neatly into the bone-ivory centre collar
    float prog_cov = progress_arc(p, 0.402 * op_scale, 0.019 * op_scale);
    if (prog_cov > 0.001) {
        vec3 pcol = mix(accent, vec3(0.98, 0.84, 0.46), 0.55);
        lay(o, pcol, prog_cov * vis);
        o.rgb += vec3(0.98, 0.78, 0.36) * prog_cov * 0.35 * open_fade;
    }

    // Opaque deep imperial-jade centre dealer puck (guarantees >13:1 contrast for #fff6de text_center)
    float core_cov = cover(r - 0.380);
    if (core_cov > 0.001) {
        vec2 c_uv = vec2(cos(a), sin(a)) * r * 1.4;
        vec3 core_col = jade_material(jade * 0.48, c_uv, dir, ldir, 1.0 - smoothstep(0.24, 0.38, r));
        // Subtle inlaid gold silk circle & 4 cardinal wind ticks well outside centre text
        float g_ring = 1.0 - smoothstep(0.002, 0.006, abs(r - 0.346));
        float wind_ticks = smoothstep(0.94, 0.99, cos(a * 4.0)) * smoothstep(0.328, 0.336, r) * (1.0 - smoothstep(0.352, 0.360, r));
        core_col = mix(core_col, vec3(0.92, 0.80, 0.46), clamp(g_ring * 0.58 + wind_ticks * 0.78, 0.0, 1.0));
        core_col *= 0.86 + 0.14 * (1.0 - smoothstep(0.26, 0.38, r));
        lay(o, core_col, core_cov * vis);
    }

    // 6. Subtle lantern rim shimmer lifting the hovered winning tile
    float lift_glow = (1.0 - smoothstep(0.0, 0.055, abs(d_jade))) * h * pop_taper * open_fade * fade_out;
    float breathe = 0.88 + 0.12 * sin(t * 2.4);
    o.rgb += mix(jade * 1.35, vec3(0.96, 0.86, 0.50), 0.55) * lift_glow * 0.32 * breathe;

    return o;
}
