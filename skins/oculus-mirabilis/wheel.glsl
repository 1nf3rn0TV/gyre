float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return (abs(x) + abs(y) < 0.00001) ? 0.0 : atan(y, x + 0.000001);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.039, 0.055, 0.082);
    vec3 mid = vec3(0.068, 0.088, 0.125);
    float vig = exp(-r * r * 0.45);
    vec3 col = mix(base, mid, vig * 0.65);
    float mist = fbm(p * 1.4 + vec2(0.0, time * 0.03));
    col += lid_col * (0.022 * mist * vig);
    float grain = (hash(floor(p * 260.0)) - 0.5) * 0.015;
    return max(col + vec3(grain), vec3(0.0));
}

float sdAlmond(vec2 p, float w, float h) {
    vec2 q = abs(p);
    float yc = (w * w - h * h) / (2.0 * max(h, 0.001));
    float rad = yc + h;
    if (q.y * w < (q.x - w) * yc) {
        return length(q - vec2(w, 0.0));
    }
    return length(q - vec2(0.0, -yc)) - rad;
}

float lashes_mask(vec2 q, float w, float h, float rim_w, float lmax, float px) {
    if (lmax <= 0.005) {
        return 0.0;
    }
    float sy = (q.y >= 0.0) ? 1.0 : -1.0;
    float yc = (w * w - h * h) / (2.0 * max(h, 0.001));
    float rad = yc + h + rim_w * 0.85;
    vec2 v = q - vec2(0.0, -sy * yc);
    float rv = length(v);
    float dr = rv - rad;
    float side_scale = (sy > 0.0) ? 1.12 : 0.72;
    float len_cap = lmax * side_scale;
    if (dr < -0.04 || dr > len_cap + 0.05) {
        return 0.0;
    }
    float ang = safe_atan(v.x, sy * v.y);
    float max_ang = safe_atan(w, yc) * 0.93;
    if (abs(ang) > max_ang + 0.14) {
        return 0.0;
    }
    float t = clamp(dr / max(len_cap, 0.001), 0.0, 1.0);
    float count_lashes = (sy > 0.0) ? 19.0 : 15.0;
    float span = 2.0 * max_ang;
    float step_a = span / max(count_lashes, 1.0);
    float u = (ang + max_ang) / max(step_a, 0.001);
    float idx0 = floor(u);
    float best = 0.0;
    for (int i = 0; i < 3; i++) {
        float idx = idx0 + float(i) - 1.0;
        if (idx >= 0.0 && idx <= count_lashes) {
            float a0 = -max_ang + (idx + 0.5) * step_a;
            float norm_x = a0 / max(max_ang, 0.001);
            float arch = 1.0 - 0.62 * norm_x * norm_x;
            float jitter = 0.84 + 0.26 * hash(vec2(idx + 3.1, sy + 7.4));
            float this_len = len_cap * arch * jitter;
            float lt = clamp(dr / max(this_len, 0.001), 0.0, 1.0);
            float sway = 0.016 * sin(time * 1.15 + idx * 1.37 + sy * 2.0) * lt * lt;
            float curl = 0.13 * norm_x * lt * lt + sway;
            float da = abs(ang - (a0 + curl)) * rv;
            float half_w = mix(0.0145, 0.0018, pow(max(lt, 0.0001), 0.78));
            float tip_fade = 1.0 - smoothstep(0.86, 1.0, dr / max(this_len, 0.001));
            float root_fade = smoothstep(-0.025, 0.008, dr);
            float m = (1.0 - smoothstep(half_w - px, half_w + px * 1.4, da)) * tip_fade * root_fade;
            best = max(best, m);
        }
    }
    return best;
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }
    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float sc = mix(0.32, 1.0, smoothstep(0.0, 1.0, open)) + max(open - 1.0, 0.0) * 0.35;
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);
    float env = (1.0 - smoothstep(1.30, 1.63, r)) * vis;

    float turn = (1.0 - open) * 0.3491;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);

    vec2 gaze_raw = gaze_track ? clamp(mouse, vec2(-1.0), vec2(1.0)) * mouse_on : vec2(0.0);
    float gaze_len = length(gaze_raw);
    vec2 gaze = (gaze_len > 1.0) ? (gaze_raw / max(gaze_len, 0.001)) : gaze_raw;
    vec2 pupil_off = gaze * 0.055;

    float w_eye = 1.28;
    float h_eye = 0.94;
    float rim_w = 0.072;
    float d_inner = sdAlmond(q, w_eye, h_eye);
    float d_outer = sdAlmond(q, w_eye + rim_w, h_eye + rim_w);

    vec4 o = vec4(0.0);

    // Soft ambient shadow & surrealist aura outside the eye
    float shadow_d = max(d_outer, 0.0);
    float drop = exp(-shadow_d * 5.2) * (desktop ? 0.56 : 0.42) * env;
    lay(o, vec3(0.015, 0.018, 0.028), drop);

    // Delicate golden surrealist outer rays around the eyelid
    float ang_g = safe_atan(q.x, q.y);
    float ray_wave = pow(max(0.5 + 0.5 * cos(ang_g * 24.0 - time * 0.35), 0.0), 4.0);
    float aura = exp(-shadow_d * 3.8) * (0.12 + 0.14 * ray_wave) * env;
    o.rgb += accent * aura * 0.42;

    // Sculpted radiating metallic eyelashes
    float lash_m = lashes_mask(q, w_eye, h_eye, rim_w, lash_len, px) * env;
    if (lash_m > 0.001) {
        float lash_grad = clamp((rq - 0.96) / max(lash_len + 0.25, 0.01), 0.0, 1.0);
        vec3 lash_base = mix(lid_col * 0.62, lid_col * 1.25 + vec3(0.14, 0.09, 0.02), lash_grad);
        float glint = pow(max(0.5 + 0.5 * sin(ang_g * 12.0 + time * 1.1 + dot(gaze, normalize(q + vec2(0.0001))) * 3.0), 0.0), 3.0);
        lash_base += accent * glint * 0.28;
        lay(o, lash_base, lash_m);
    }

    // Corner gold cabochon tear-duct finials at left & right almond tips
    vec2 q_tip = vec2(abs(q.x) - (w_eye + rim_w * 0.72), q.y);
    float d_finial = length(q_tip) - 0.068;
    float finial_m = cover(d_finial) * vis;
    if (finial_m > 0.001) {
        vec2 fn = q_tip / 0.068;
        float fz = sqrt(max(1.0 - dot(fn, fn), 0.0));
        vec3 n3 = normalize(vec3(fn, fz + 0.001));
        vec3 ldir = normalize(vec3(-0.45 + gaze.x * 0.25, 0.65 + gaze.y * 0.2, 0.72));
        float diff = max(dot(n3, ldir), 0.0);
        float spec = pow(max(dot(reflect(-ldir, n3), vec3(0.0, 0.0, 1.0)), 0.0), 22.0);
        vec3 fin_col = lid_col * (0.38 + 0.72 * diff) + vec3(1.0, 0.94, 0.76) * spec * 0.75;
        lay(o, fin_col, finial_m);
    }

    // Outer sculpted beveled antique-gold eyelid bezel
    float lid_m = cover(d_outer) * vis;
    if (lid_m > 0.001) {
        float t_rim = clamp(-d_outer / max(rim_w, 0.001), 0.0, 1.0);
        float profile = sin(t_rim * 3.14159265);
        float crease = smoothstep(0.32, 0.50, t_rim) * (1.0 - smoothstep(0.50, 0.68, t_rim));
        float hammered = noise(q * 18.0) * 0.14;
        float top_lit = 0.55 + 0.45 * clamp(q.y / max(h_eye, 0.1), -1.0, 1.0);
        float spec_rim = pow(max(profile, 0.0), 4.0) * (0.45 + 0.55 * top_lit);
        vec3 lid_c = lid_col * (0.34 + 0.62 * profile + hammered) * (0.78 + 0.26 * top_lit);
        lid_c = mix(lid_c, lid_col * 0.28, crease * 0.52);
        lid_c += vec3(1.0, 0.95, 0.78) * spec_rim * 0.34;
        float rim_edge = 1.0 - smoothstep(0.0, px * 3.2, abs(d_outer + 0.006));
        lid_c = mix(lid_c, lid_col * 0.24, rim_edge * 0.55);
        lay(o, lid_c, lid_m);
    }

    // Interior eye cavity: pearlescent sclera + circular fibrous iris + tracking pupil
    float eye_m = cover(d_inner) * vis;
    if (eye_m > 0.001) {
        // Sclera base (visible in the left/right almond corners)
        float lid_ao = smoothstep(0.0, 0.18, -d_inner);
        float upper_shadow = smoothstep(-0.35, 0.85, q.y);
        float vein_n = noise(q * vec2(5.5, 11.0) + vec2(0.0, 2.3));
        float veins = smoothstep(0.68, 0.82, vein_n) * smoothstep(0.84, 1.24, abs(q.x));
        vec3 sclera = vec3(0.88, 0.84, 0.76);
        sclera = mix(vec3(0.58, 0.52, 0.46), sclera, 0.35 + 0.65 * lid_ao);
        sclera *= (1.0 - 0.26 * upper_shadow * (1.0 - 0.4 * lid_ao));
        sclera = mix(sclera, vec3(0.76, 0.42, 0.34), veins * 0.28);
        // Wet lower tear meniscus shimmer
        float meniscus = exp(-abs(d_inner + 0.025) * 45.0) * (1.0 - smoothstep(-0.55, 0.15, q.y));
        sclera += vec3(1.0, 0.98, 0.92) * meniscus * 0.35;
        lay(o, sclera, eye_m);

        // Iris circular disc (0.37 .. 0.90)
        float r_iris = 0.905;
        float d_iris = rq - r_iris;
        float iris_m = cover(d_iris) * eye_m;

        // Soft limbal drop shadow cast onto sclera
        float iris_ao = exp(-max(d_iris, 0.0) * 18.0) * 0.42 * eye_m;
        lay(o, vec3(0.06, 0.08, 0.12), iris_ao);

        if (iris_m > 0.001) {
            // Gaze-warped iris stroma coordinates
            vec2 q_gaze = q - pupil_off * (1.0 - smoothstep(0.38, 0.90, rq));
            float rg = length(q_gaze);
            float ang_iris = safe_atan(q_gaze.x, q_gaze.y) - turn;
            float rn = clamp((rg - 0.37) / 0.535, 0.0, 1.0);

            // Fibrous radial iris strands (2 fbm calls total, 100% periodic with zero -PI/+PI seam)
            vec2 dir_i = vec2(cos(ang_iris), sin(ang_iris));
            float warp_f = fbm(dir_i * 2.6 + vec2(time * 0.06, -time * 0.05));
            vec2 dir_w = rot2(dir_i, warp_f * 0.34);
            float fibers = fbm(dir_w * (7.8 + rn * 1.45) + vec2(rn * 0.85, -rn * 0.65));
            float fine_strands = 0.5 + 0.5 * sin(ang_iris * 42.0 + warp_f * 11.0 + rn * 5.0);
            float fiber_sig = mix(fibers, fine_strands, 0.38) * fiber_depth;

            // Collarette zigzag ring around r = 0.48
            float coll_r = 0.485 + 0.028 * sin(ang_iris * max(count, 2.0) * 2.0 + warp_f * 3.5);
            float collarette = exp(-abs(rg - coll_r) * 32.0);

            // Limbal dark ring around outer edge of iris
            float limbal = smoothstep(0.76, 0.905, rq);
            float inner_velvet = 1.0 - smoothstep(0.37, 0.46, rq);

            // Unpicked rich dark iris pigment keeping strong contrast for bright text
            vec3 iris_deep = iris_col * 0.24;
            vec3 iris_mid = iris_col * 0.58 + vec3(0.02, 0.05, 0.07);
            vec3 iris_hi = iris_col * 0.92 + vec3(0.08, 0.14, 0.15);
            vec3 u_col = mix(iris_deep, iris_mid, clamp(0.32 + 0.58 * fiber_sig, 0.0, 1.0));
            u_col = mix(u_col, iris_hi, collarette * 0.42);
            u_col = mix(u_col, iris_col * 0.14 + vec3(0.02, 0.03, 0.05), limbal * 0.85);
            u_col = mix(u_col, vec3(0.04, 0.05, 0.08), inner_velvet * 0.55);

            // Subtle dark shading near label_radius so unpicked text stays razor-crisp
            float label_band = exp(-sq((rq - 0.675) / 0.14));
            u_col *= mix(1.0, 0.76, label_band);

            // Illuminated molten-gold picked iris wedge
            vec3 gold_lo = accent * 0.72 + vec3(0.14, 0.06, 0.0);
            vec3 gold_hi = min(accent * 1.24 + vec3(0.24, 0.18, 0.06), vec3(1.0));
            vec3 p_col = mix(gold_lo, gold_hi, clamp(0.45 + 0.55 * fiber_sig, 0.0, 1.0));
            p_col = mix(p_col, vec3(1.0, 0.96, 0.80), collarette * 0.55);
            p_col = mix(p_col, accent * 0.55, limbal * 0.55);

            // Slice boundary seam (golden crypt hairline adapting to any count 2..12)
            float half_w = 0.5 * max(s.width, 0.001);
            float seam_dist = (half_w - abs(s.angle)) * rq;
            float seam_dark = 1.0 - smoothstep(0.0, 0.016, seam_dist);
            float seam_gold = 1.0 - smoothstep(0.0, 0.0065, seam_dist);
            float wedge_mask = smoothstep(0.003, 0.014, seam_dist);

            vec3 iris_final = mix(u_col, p_col, h * wedge_mask);
            iris_final = mix(iris_final, vec3(0.04, 0.05, 0.08), seam_dark * 0.58 * (1.0 - 0.5 * h));
            iris_final = mix(iris_final, lid_col * (0.95 + 0.45 * h), seam_gold * 0.78);

            // Surrealist outer iris jewel pips centered on every slice
            float mid_arc = abs(s.angle) * rq;
            float d_pip = length(vec2(mid_arc, rq - 0.855)) - 0.018;
            float pip_m = cover(d_pip);
            iris_final = mix(iris_final, mix(lid_col * 1.1, vec3(1.0, 0.96, 0.82), h), pip_m);

            // Upper eyelid cast shadow over top of iris
            float lid_cast = smoothstep(0.62, 0.94, q.y) * 0.34 * (1.0 - 0.45 * h);
            iris_final *= (1.0 - lid_cast);

            // Subtle convex corneal glass backdrop reflection (1 backdrop call)
            vec2 cornea_uv = p * 0.88 + gaze * 0.08;
            vec3 env_refl = backdrop(cornea_uv, 0.42);
            float fresnel = pow(clamp(rq / r_iris, 0.0, 1.0), 3.0);
            iris_final += env_refl * (0.06 + 0.10 * fresnel) * (1.0 - 0.5 * label_band);

            lay(o, iris_final, iris_m);

            // Additive warm golden radiance on picked iris wedge
            float pick_glow = hp * iris_m * wedge_mask * (0.14 + 0.16 * collarette + 0.10 * fine_strands);
            o.rgb += accent * pick_glow * 0.45;
        }

        // Crisp inner golden limbal bezel around iris edge
        float d_limbal_ring = abs(rq - r_iris) - 0.009;
        lay(o, lid_col * 0.85, cover(d_limbal_ring) * eye_m * 0.78);
    }

    // Solid dark velvet-obsidian pupil backing (0.0 .. 0.385) for crystal-clear center text
    float r_pupil = 0.385;
    float d_pupil = rq - r_pupil;
    float pupil_m = cover(d_pupil) * vis;
    if (pupil_m > 0.001) {
        // Inner dilating gaze void tracks mouse smoothly while outer collar keeps text backed
        float r_gaze = length(q - pupil_off);
        float dilate = 0.25 + 0.025 * sin(time * 1.2) - 0.03 * gaze_len;
        float void_m = 1.0 - smoothstep(dilate - 0.06, dilate + 0.08, r_gaze);
        vec3 pupil_edge = mix(vec3(0.055, 0.075, 0.105), iris_col * 0.22, 0.45);
        vec3 pupil_core = vec3(0.024, 0.028, 0.044);
        vec3 p_base = mix(pupil_edge, pupil_core, 0.35 + 0.65 * void_m);

        // Subtle golden occult crosshair ring near pupil margin (leaves center text untouched)
        float reticle = exp(-abs(r_gaze - 0.31) * 90.0) * 0.28;
        p_base += lid_col * reticle;

        // Dual wet corneal catchlights shifted cleanly toward upper-left margin
        vec2 c1 = q - (vec2(-0.18, 0.21) + pupil_off * 0.65);
        vec2 c2 = q - (vec2(0.19, -0.17) + pupil_off * 0.45);
        float glint1 = exp(-dot(c1, c1) * 190.0) * 0.48;
        float glint2 = exp(-dot(c2, c2) * 380.0) * 0.30;
        p_base += vec3(0.95, 0.96, 1.0) * (glint1 + glint2) * smoothstep(0.14, 0.26, rq);

        lay(o, p_base, pupil_m * (desktop ? 0.99 : 0.97));
    }

    // Fine sculpted gold collarette ring framing the pupil
    float d_pup_rim = abs(rq - r_pupil) - 0.009;
    lay(o, lid_col * 0.95, cover(d_pup_rim) * vis * 0.90);

    // Progress arc integrated as golden meridian halo on the pupil rim
    float prog_m = progress_arc(p, 0.392 * sc, 0.012 * sc) * vis;
    lay(o, mix(accent, vec3(1.0, 0.96, 0.80), 0.35), prog_m);
    o.rgb += accent * prog_m * 0.35;

    // Inner bevel crease along eyelid opening for sculpted 3D depth
    float inner_lip = exp(-abs(d_inner) * 65.0) * vis;
    lay(o, vec3(0.05, 0.035, 0.02), inner_lip * 0.65);

    o.a = clamp(o.a, 0.0, 1.0);
    return o;
}
