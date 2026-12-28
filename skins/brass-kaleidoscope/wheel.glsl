float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

// Faceted asymmetric diamond/gem shard SDF
float sd_shard(vec2 p, vec2 sz, float cut_bias) {
    vec2 q = abs(p);
    float d1 = q.x * sz.y + q.y * sz.x - sz.x * sz.y;
    float d2 = max(q.x - sz.x * cut_bias, q.y - sz.y * 0.88);
    return max(d1 / max(length(sz), 0.001), d2);
}

vec3 turned_brass(vec3 base_col, vec2 dir, vec2 ldir, float r, float spec_str) {
    float aniso = abs(dot(dir, vec2(-ldir.y, ldir.x)));
    float sheen = pow(max(1.0 - aniso, 0.0), 3.0);
    float lathe = 0.94 + 0.06 * sin(r * 240.0);
    float top_l = 0.64 + 0.36 * dot(dir, ldir);
    vec3 col = base_col * lathe * (0.60 + 0.48 * top_l);
    col += mix(base_col, vec3(1.0, 0.96, 0.82), 0.70) * sheen * spec_str;
    return col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.055, 0.047, 0.078);
    float vig = 1.0 - smoothstep(0.20, 1.85, r);
    vec3 col = base * (0.72 + 0.36 * vig);
    float tex = fbm(p * 4.0);
    col += vec3(0.018, 0.014, 0.026) * (tex - 0.5);
    // Faint optical prism halo behind kaleidoscope tube
    float ring = 1.0 - smoothstep(0.0, 0.015, abs(r - 1.28));
    col += vec3(0.18, 0.14, 0.08) * ring * 0.22;
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68) {
        return o;
    }

    float open_c = clamp(open, 0.0, 1.0);
    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return o;
    }

    float op_scale = mix(0.34, 1.0, open_c) + max(open - 1.0, 0.0) * 0.07;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.5236, twist = 0.0
    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(p, turn);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    float a = safe_atan(q.x, q.y) - turn;
    float t = time * speed * clamp(tumble, 0.0, 2.0);
    float aa = max(1.4 / max(radius, 1.0), 0.003);

    vec2 raw_l = mix(vec2(-0.50, 0.86), mouse * 0.78 + vec2(-0.18, 0.65), mouse_on * 0.62);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);
    float fade_out = 1.0 - smoothstep(1.36, 1.64, raw_r);

    // Signed angular offset across slice dividers for seamless circular brass bosses
    float edge_ang = 0.5 * s.width - abs(s.angle);
    float div_dist = edge_ang * safe_r;
    float signed_edge = (s.angle >= 0.0 ? -edge_ang : edge_ang);

    // 1. Soft architectural drop shadow under brass kaleidoscope crown
    float d_sh = raw_r - 1.12;
    float sh_alpha = (1.0 - smoothstep(-0.04, 0.34, d_sh)) * 0.48 * fade_out * vis;
    lay(o, vec3(0.02, 0.015, 0.030), sh_alpha);

    // 2. Victorian brass crown finial jewel tabs protruding at each slice center (safely inside slice)
    float lug_hw = min(0.105, s.width * 0.22);
    float lug_reach = 1.132 + 0.040 * h_pop;
    float lug_taper = mix(lug_hw, lug_hw * 0.48, smoothstep(0.99, lug_reach, r));
    float d_lug = max((abs(s.angle) - lug_taper) * safe_r, max(0.98 - r, r - lug_reach)) - 0.012;
    float lug_cov = cover(d_lug);
    if (lug_cov > 0.001) {
        vec3 lcol = turned_brass(mix(brass, accent * 1.12, h * 0.65), dir, ldir, r, 0.58);
        float l_rim = 1.0 - smoothstep(0.0, 0.011, abs(d_lug + 0.007));
        lcol += vec3(1.0, 0.95, 0.76) * l_rim * (0.28 + 0.35 * h);
        // Faceted finial gem cabochon alternating across slice index (safely inside lug)
        float gem_idx = mod(s.id, 4.0);
        vec3 fin_gem = garnet;
        if (gem_idx > 2.5) {
            fin_gem = emerald;
        } else if (gem_idx > 1.5) {
            fin_gem = accent;
        } else if (gem_idx > 0.5) {
            fin_gem = sapphire;
        }
        vec2 fp = vec2(s.angle * 1.072, r - (1.072 + 0.020 * h_pop));
        float fr = length(fp);
        float f_bez = cover(fr - 0.029);
        float f_stone = cover(fr - 0.019);
        float f_spec = 1.0 - smoothstep(0.0, 0.010, length(fp - vec2(-0.006, 0.006)));
        lcol = mix(lcol, brass * 0.55, f_bez * 0.80);
        lcol = mix(lcol, fin_gem * (0.65 + 0.45 * h) + vec3(1.0, 0.96, 0.92) * f_spec * 0.85, f_stone);
        lay(o, lcol, lug_cov * vis);
    }

    // 3. Turned knurled Victorian brass barrel with divider rotation thumbscrews (r = 0.946 .. 1.052)
    // Symmetrical divider thumbscrew knobs (independent of h_pop so dividers never shear)
    vec2 boss_p = vec2(signed_edge * 1.055, r - 1.055);
    float d_boss = length(boss_p) - 0.044;
    float knurl = 0.007 * smoothstep(-0.2, 0.7, cos(a * 64.0));
    float d_barrel = min(max(0.946 - r, r - (1.044 + knurl)), d_boss);
    float barrel_cov = cover(d_barrel);
    if (barrel_cov > 0.001) {
        float u_b = clamp((r - 0.946) / 0.100, 0.0, 1.0);
        float dome = sin(u_b * 3.14159265);
        vec3 bcol = turned_brass(brass, dir, ldir, r, 0.62);
        bcol *= 0.72 + 0.40 * dome;
        // Beaded Victorian ornamental fillet band at r = 0.996
        float beads = smoothstep(0.2, 0.85, cos(a * 72.0)) * (1.0 - smoothstep(0.0, 0.014, abs(r - 0.996)));
        bcol += vec3(0.96, 0.86, 0.56) * beads * 0.25;
        // Inner and outer chamfer gleams
        float in_lip = 1.0 - smoothstep(0.0, 0.009, abs(r - 0.952));
        float out_lip = 1.0 - smoothstep(0.0, 0.009, abs(r - 1.036));
        bcol += vec3(1.0, 0.95, 0.78) * (in_lip * 0.36 + out_lip * 0.26);
        // Boss thumbscrew knurled cap shading
        float boss_m = cover(d_boss);
        if (boss_m > 0.001) {
            float br = length(boss_p) / 0.044;
            float b_dome = sqrt(max(1.0 - sq(clamp(br, 0.0, 1.0)), 0.0));
            vec3 kcol = turned_brass(brass * 1.12, dir, ldir, r, 0.68) * (0.68 + 0.45 * b_dome);
            float pin_c = cover(length(boss_p) - 0.014);
            kcol = mix(kcol, vec3(0.24, 0.17, 0.06), pin_c * 0.65);
            bcol = mix(bcol, kcol, boss_m);
        }
        lay(o, bcol, barrel_cov * vis);
    }

    // 4. TRUE Radial Mirror-Symmetry Kaleidoscope Optical Chamber (r = 0.415 .. 0.950)
    float d_chamber = max(0.415 - r, r - 0.950);
    float ch_cov = cover(d_chamber);
    if (ch_cov > 0.001) {
        // Dihedral mirror coordinate: abs(s.angle) reflects seamlessly across BOTH centerlines AND dividers!
        // Normalize angle to canonical wedge [0 .. 0.52] so jewel density stays lush for ANY count 2..12
        float mirror_u = abs(s.angle) / max(0.5 * s.width, 0.0001);
        float fold_ang = mirror_u * 0.52359878;
        vec2 kp = vec2(cos(fold_ang), sin(fold_ang)) * r;

        // Shift the tumbling jewel chamber smoothly with mouse tilt + gentle time drift
        vec2 m_shift = clamp(mouse, vec2(-1.1), vec2(1.1)) * 0.16 * mouse_on;
        float m_twist = (mouse.x * 0.55 - mouse.y * 0.42) * mouse_on;

        // Deep obsidian-velvet optical tube ground
        vec3 jewel_accum = vec3(0.032, 0.028, 0.052);
        vec3 jewel_lit = vec3(0.0);
        float facet_spec = 0.0;

        // Tumble 7 faceted translucent jewel shards (garnet, sapphire, citrine, emerald) inside the mirror wedge
        for (int i = 0; i < 7; i++) {
            float fi = float(i);
            float phase = fi * 1.71 + 0.42;
            float orbit_r = 0.48 + 0.43 * fract(fi * 0.381966 + 0.12);
            float orbit_a = 0.08 + 0.42 * (0.5 + 0.5 * sin(t * (0.34 + 0.07 * fi) + phase + m_twist));
            vec2 center_j = vec2(cos(orbit_a), sin(orbit_a)) * orbit_r + m_shift * (0.45 + 0.12 * fi);
            float spin_j = t * (0.48 - 0.09 * mod(fi, 3.0)) * (mod(fi, 2.0) < 0.5 ? 1.0 : -1.0) + phase + m_twist * 1.4;
            vec2 jp = rot2(kp - center_j, spin_j);
            vec2 jsz = vec2(0.115 + 0.025 * sin(fi * 2.3), 0.072 + 0.018 * cos(fi * 1.9));

            float dj = sd_shard(jp, jsz, 0.72);
            float jcov = 1.0 - smoothstep(-0.008, 0.008, dj);
            if (jcov > 0.001) {
                // Select gemstone color: garnet, sapphire, citrine (accent), emerald
                vec3 gcol = garnet;
                float cm = mod(fi, 4.0);
                if (cm > 2.5) {
                    gcol = emerald;
                } else if (cm > 1.5) {
                    gcol = accent;
                } else if (cm > 0.5) {
                    gcol = sapphire;
                }

                // Multi-plane internal crystal pavilion facets
                float f1 = smoothstep(-0.02, 0.02, jp.x + jp.y * 0.65);
                float f2 = smoothstep(-0.02, 0.02, jp.x * 0.5 - jp.y);
                float table_f = 1.0 - smoothstep(0.0, 0.035, abs(dj + 0.028));
                float facet_val = 0.42 + 0.30 * f1 + 0.24 * f2 + 0.26 * table_f;

                // Crisp refractive bright bevel edge on every jewel shard
                float rim_g = 1.0 - smoothstep(0.0, 0.012, abs(dj + 0.004));
                vec3 shard_c = gcol * facet_val + mix(gcol, vec3(1.0, 0.98, 0.94), 0.72) * rim_g * 0.55;

                // Translucent jewel layering (stained-glass overlap!)
                jewel_accum = mix(jewel_accum, jewel_accum * 0.35 + shard_c * 0.78, jcov * 0.84);
                jewel_lit += shard_c * jcov * 0.42;
                facet_spec += rim_g * jcov * 0.35;
            }
        }

        // Secondary delicate silver-filigree mandala geometry etched across the mirror wedge
        float filigree = (1.0 - smoothstep(0.0, 0.008, abs(sin(kp.x * 26.0 + t * 0.3) * sin(kp.y * 26.0 - t * 0.25)))) * 0.14;
        jewel_accum += mix(brass, vec3(1.0, 0.94, 0.78), 0.4) * filigree;

        // Contrast discipline on unpicked slices: keep jewel facets rich & dark through the label band (r=0.60..0.82)
        // so #fff6de text maintains >9:1 contrast while inner/outer crystal rings blaze vividly!
        float label_zone = smoothstep(0.56, 0.65, r) * (1.0 - smoothstep(0.77, 0.86, r));
        vec3 dark_chamber = jewel_accum * mix(0.68, 0.24, label_zone) + vec3(0.016, 0.012, 0.026);
        dark_chamber += vec3(0.88, 0.84, 0.98) * facet_spec * mix(0.22, 0.05, label_zone);

        // Picked slice: warm golden sunlight flooding the backlit mirror chamber (>11:1 contrast for #1a1204 text_picked)
        vec3 prism_tint = mix(vec3(0.99, 0.95, 0.82), clamp(jewel_lit * 0.55 + accent * 0.55, vec3(0.70), vec3(1.0)), 0.30);
        vec3 lit_chamber = mix(prism_tint, vec3(0.99, 0.93, 0.74), 0.52 + 0.25 * label_zone);
        lit_chamber += vec3(1.0, 0.98, 0.90) * facet_spec * 0.22 * (1.0 - label_zone * 0.65);

        vec3 chamber_col = mix(dark_chamber, lit_chamber, h);

        // Subtle optical tube depth vignette at inner & outer brass bezels
        float tube_ao = smoothstep(0.415, 0.455, r) * (1.0 - smoothstep(0.905, 0.950, r));
        chamber_col *= mix(0.68, 1.0, tube_ao);

        // Optional crisp glass-mirror seam reflections along the dihedral symmetry axes
        if (mirror_glint) {
            float center_seam = (1.0 - smoothstep(0.0, 0.005 + aa, abs(s.angle) * safe_r)) * (1.0 - label_zone * 0.75);
            vec3 seam_c = mix(vec3(0.85, 0.78, 0.62), vec3(0.42, 0.30, 0.08), h);
            chamber_col = mix(chamber_col, seam_c, center_seam * 0.28);
        }

        lay(o, chamber_col, ch_cov * vis);
    }

    // 5. Sleek brass mirror-frame spokes dividing every slice (r = 0.415 .. 0.950)
    float spoke_span = smoothstep(0.405, 0.425, r) * (1.0 - smoothstep(0.942, 0.960, r));
    if (spoke_span > 0.001) {
        float sp_sh = (1.0 - smoothstep(0.006, 0.022, div_dist)) * spoke_span;
        lay(o, vec3(0.02, 0.015, 0.030), sp_sh * 0.52 * vis);

        float sp_w = 0.010;
        float sp_cov = cover(div_dist - sp_w) * spoke_span;
        if (sp_cov > 0.001) {
            float ridge = 1.0 - clamp(div_dist / sp_w, 0.0, 1.0);
            vec3 sp_col = turned_brass(mix(brass * 0.85, accent * 1.18, ridge), dir, ldir, r, 0.65);
            lay(o, sp_col, sp_cov * vis);
        }
    }

    // 6. Center Brass Eyepiece Bezel & Deep Velvet Optical Core (r = 0.0 .. 0.426)
    float d_eye_bez = max(0.382 - r, r - 0.426);
    float eye_cov = cover(d_eye_bez);
    if (eye_cov > 0.001) {
        float u_e = clamp((r - 0.382) / 0.044, 0.0, 1.0);
        vec3 ecol = turned_brass(brass * 1.06, dir, ldir, r, 0.64);
        ecol *= 0.72 + 0.40 * sin(u_e * 3.14159265);
        float e_hi = 1.0 - smoothstep(0.0, 0.008, abs(r - 0.404));
        ecol += vec3(1.0, 0.96, 0.80) * e_hi * 0.30;
        lay(o, ecol, eye_cov * vis);
    }

    // Citrine progress arc embedded in brass eyepiece bezel
    float prog_cov = progress_arc(p, 0.404 * op_scale, 0.017 * op_scale);
    if (prog_cov > 0.001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.97, 0.84), 0.48);
        lay(o, prog_col, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.38 * open_c * fade_out;
    }

    // Opaque deep velvet optical eyepiece core (0.0 .. 0.386, zero s.id, >15:1 contrast for #fff4d6 text_center)
    float core_cov = cover(r - 0.386);
    if (core_cov > 0.001) {
        float baffle = 0.94 + 0.06 * sin(r * 110.0);
        vec3 core = vec3(0.036, 0.030, 0.054) * baffle;
        // Subtle convex eyepiece glass glint near top edge
        float eye_glint = exp(-length(q - ldir * 0.23) * 5.6) * smoothstep(0.16, 0.37, r);
        core += mix(vec3(0.95, 0.90, 0.78), sapphire, 0.35) * eye_glint * 0.16;
        // Delicate brass hairline ring inside eyepiece
        float hairline = 1.0 - smoothstep(0.0, 0.005, abs(r - 0.360));
        core += brass * hairline * 0.24;
        lay(o, core, core_cov * vis);
    }

    // 7. Prismatic jewel sparkle aura softly emanating outside hovered sector
    float prism_halo = 0.0;
    float s_step = TAU / max(count, 2.0);
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float hi = clamp(heat(float(i)), 0.0, 1.0);
        if (hi > 0.01) {
            float sa = float(i) * s_step + turn;
            vec2 sc = vec2(sin(sa), cos(sa)) * 0.88;
            prism_halo += hi * exp(-length(q - sc) * 3.4) * smoothstep(0.94, 1.12, r);
        }
    }
    o.rgb += mix(accent, vec3(1.0, 0.92, 0.72), 0.35) * prism_halo * 0.38 * open_c * fade_out;

    return o;
}
