float sq(float x) {
    return x * x;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 sky_top = vec3(0.032, 0.062, 0.125);
    vec3 sky_low = vec3(0.058, 0.088, 0.155);
    vec3 col = mix(sky_low, sky_top, clamp(p.y * 0.5 + 0.5, 0.0, 1.0));
    float halo = 1.0 - smoothstep(0.20, 1.85, r);
    col += vec3(0.036, 0.054, 0.092) * halo;
    vec2 sg = p * 18.0;
    vec2 sid = floor(sg);
    vec2 sf = fract(sg) - 0.5;
    float sh = hash(sid + vec2(3.7, 11.9));
    if (sh > 0.87) {
        float tw = 0.55 + 0.45 * sin(time * 2.1 + sh * 40.0);
        col += vec3(0.76, 0.89, 1.0) * (1.0 - smoothstep(0.0, 0.10, length(sf))) * tw * 0.55;
    }
    return clamp(col, 0.0, 1.0);
}

float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) + abs(y) < 0.00001 ? 0.00001 : 0.0));
}

vec2 safe_norm(vec2 v) {
    float l = length(v);
    return l > 0.0001 ? v / l : vec2(0.0, 1.0);
}

float sd_round_box(vec2 q, vec2 b, float rad) {
    vec2 d = abs(q) - b + vec2(rad);
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - rad;
}

float plinth_half_width(float y) {
    // Turned wooden base profile from y = -0.89 (top collar) down to y = -1.36 (flared foot)
    float u = clamp((-0.89 - y) / 0.47, 0.0, 1.0);
    float base_w = mix(0.53, 0.68, smoothstep(0.0, 1.0, u));
    float cove = -0.052 * sin(u * 3.14159);
    float lip_top = 0.036 * exp(-sq((u - 0.08) / 0.08));
    float bead_mid = 0.024 * exp(-sq((u - 0.58) / 0.07));
    float lip_bot = 0.030 * exp(-sq((u - 0.90) / 0.09));
    return base_w + cove + lip_top + bead_mid + lip_bot;
}

float sd_plinth(vec2 q) {
    float hw = plinth_half_width(q.y);
    float dx = abs(q.x) - hw;
    float collar_y = -0.908 + 0.038 * sq(clamp(q.x / 0.54, -1.0, 1.0));
    float dy_top = q.y - collar_y;
    float dy_bot = (-1.36) - q.y;
    float dy = max(dy_top, dy_bot);
    return max(dx, dy);
}

float snow_flake_layer(vec2 uv, float scale, float t_fall, float seed, vec2 m_swirl) {
    vec2 g = (uv + m_swirl) * scale;
    g.y += t_fall;
    g.x += sin(g.y * 0.65 + seed + t_fall * 0.35) * 0.42;
    vec2 id = floor(g);
    vec2 f = fract(g) - 0.5;
    float h = hash(id + vec2(seed, seed * 1.9));
    if (h < 0.66) {
        return 0.0;
    }
    vec2 jitter = (vec2(hash(id + vec2(7.3, 2.9)), hash(id + vec2(4.1, 13.7))) - 0.5) * 0.56;
    float d = length(f - jitter);
    float sz = mix(0.055, 0.135, hash(id + vec2(11.1, 5.4)));
    float flake = 1.0 - smoothstep(sz * 0.22, sz, d);
    float sparkle = 0.65 + 0.35 * sin(time * 3.0 + h * 38.0);
    return flake * sparkle;
}

vec4 wheel(vec2 p) {
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float op = clamp(open, 0.0, 1.35);
    float op01 = clamp(open, 0.0, 1.0);
    float vis = smoothstep(0.0, 0.22, op01);
    if (vis <= 0.001) {
        return vec4(0.0);
    }

    float sc = max(0.22 + 0.78 * op, 0.01);
    vec2 q = p / sc;
    float r = length(q);
    float ang = safe_atan(q.x, q.y);
    vec2 rdir = safe_norm(q);

    Slice s = slice_at(p, (1.0 - open) * 0.30);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float taper = 1.0 - sq(u);

    float t = time * speed;
    float fade_outer = 1.0 - smoothstep(1.40, 1.65, r_raw);
    float fade_solid = 1.0 - smoothstep(1.56, 1.65, r_raw);

    vec2 m_dir = mouse_on > 0.5 ? safe_norm(mouse) : vec2(-0.52, 0.78);
    vec3 ldir = normalize(vec3(m_dir.x * 0.60, m_dir.y * 0.60, 0.78));

    float dome_r = 1.028 + 0.010 * hp * taper;
    float d_globe = r - dome_r;
    float d_base = sd_plinth(q);
    float d_sil = min(d_globe, d_base);

    // 3D curved glass hemisphere normal & backdrop() refraction (2 calls max total)
    float u_r = min(r / 1.035, 0.999);
    float dome_z = sqrt(max(1.0 - sq(u_r), 0.0));
    vec3 n_dome = normalize(vec3(q.x / 1.035, q.y / 1.035, max(dome_z, 0.08)));
    float fresnel = pow(max(1.0 - dome_z, 0.0), 2.4);

    // Curved glass liquid lens shift + stronger outer rim refraction
    vec2 refr_inner = -rdir * (0.048 + 0.065 * sq(u_r)) * refraction;
    vec2 refr_rim = -rdir * (0.145 * sq(u_r)) * refraction;
    vec3 bg_inner = backdrop(p + refr_inner, 0.22);
    vec3 bg_rim = backdrop(p + refr_rim, 0.08);

    vec4 o = vec4(0.0);

    // Soft tabletop contact shadow under walnut plinth + spherical glass drop shadow
    float d_foot_sh = length(vec2((q.x) * 0.92, (q.y + 1.36) * 3.8)) - 0.68;
    float foot_sh = (1.0 - smoothstep(0.0, 0.22, d_foot_sh)) * (desktop ? 0.62 : 0.45) * fade_outer * vis;
    lay(o, vec3(0.02, 0.025, 0.04), foot_sh);

    float d_globe_sh = length(q - vec2(0.024, -0.032)) - 1.036;
    float globe_sh = exp(-max(d_globe_sh, 0.0) * 14.0) * (1.0 - smoothstep(0.0, 0.22, d_globe_sh));
    globe_sh *= (desktop ? 0.52 : 0.38) * fade_outer * vis;
    lay(o, vec3(0.02, 0.03, 0.055), globe_sh);

    // Glass Snowglobe Interior & Thick Curved Rim
    float cov_globe = cover(d_globe * sc) * vis;
    if (cov_globe > 0.001) {
        // Rich twilight alpine sky dome softly tinted with refracted backdrop
        float sky_grad = smoothstep(-0.75, 0.85, q.y);
        vec3 twilight = mix(sky_col * 1.18, sky_col * 0.58 + vec3(0.02, 0.03, 0.07), sky_grad);
        float nebula_mist = (fbm(q * 3.2 + vec2(t * 0.06, -t * 0.04)) - 0.5) * 0.07;
        twilight += vec3(0.04, 0.08, 0.14) * nebula_mist;

        // Controlled liquid glass refraction keeping >8:1 text contrast over pure white desktops
        float label_calm = exp(-sq((r - 0.69) / 0.125));
        float refr_mix = mix(0.20, 0.10, label_calm) * clamp(refraction, 0.0, 1.0);
        vec3 unpicked = mix(twilight, bg_inner * vec3(0.32, 0.46, 0.66) + twilight * 0.42, refr_mix);

        // Distant alpine winter stars inside twilight dome
        vec2 st_g = q * 15.0;
        vec2 st_id = floor(st_g);
        vec2 st_f = fract(st_g) - 0.5;
        float st_h = hash(st_id + vec2(5.1, 17.4));
        if (st_h > 0.84) {
            float st_tw = 0.55 + 0.45 * sin(t * 2.4 + st_h * 44.0);
            float st_pt = 1.0 - smoothstep(0.0, 0.10, length(st_f));
            unpicked += vec3(0.84, 0.94, 1.0) * st_pt * st_tw * (0.48 - 0.25 * label_calm);
        }

        // Picked slice: warm lantern-lit frosted snowglow (>10:1 contrast with dark text_picked)
        vec3 picked = mix(vec3(0.96, 0.90, 0.78), mix(accent, vec3(1.0, 0.96, 0.88), 0.62), 0.52);
        picked += glass_tint * 0.12 * (1.0 - label_calm);

        float rim_h = mix(h, h * taper, smoothstep(0.925, 0.965, r));
        vec3 col = mix(unpicked, picked, rim_h);

        // Frosted crystalline slice mullions adapting cleanly to count 2..12
        float div_d = max(half_w - abs(s.angle), 0.0) * max(r, 0.35);
        float in_slices = smoothstep(0.405, 0.420, r) * (1.0 - smoothstep(0.935, 0.955, r));
        float div_frost = (1.0 - smoothstep(0.002, 0.015, div_d)) * in_slices;
        float div_core = (1.0 - smoothstep(0.001, 0.0055, div_d)) * in_slices;
        col = mix(col, mix(glass_tint * 0.62, vec3(0.92, 0.97, 1.0), 0.45 + 0.40 * h), div_frost * 0.58);
        col += vec3(0.84, 0.95, 1.0) * div_core * 0.34;

        // 360-degree Twilight Alpine Mountain & Snow-Dusted Pine Rim (periodic -> zero branch cut)
        if (pine_rim) {
            float mtn_ridge = 0.878 - 0.048 * abs(sin(ang * 5.0 + 0.4)) - 0.028 * abs(cos(ang * 11.0 - 0.8));
            float mtn_mask = smoothstep(mtn_ridge - 0.008, mtn_ridge + 0.008, r) * (1.0 - smoothstep(0.955, 0.975, r));
            float snow_cap = smoothstep(mtn_ridge - 0.005, mtn_ridge + 0.025, r) * (1.0 - smoothstep(mtn_ridge + 0.025, mtn_ridge + 0.052, r));
            vec3 mtn_col = mix(vec3(0.06, 0.11, 0.21), vec3(0.76, 0.86, 0.96), snow_cap * 0.72);
            col = mix(col, mtn_col, mtn_mask * (0.85 - 0.45 * h));

            // Serrated alpine spruce trees ringing the glass rim (integer angular frequency)
            float tree_p = fract(ang * 18.0 / 6.2831853);
            float tree_id = floor(ang * 18.0 / 6.2831853);
            float tree_x = abs(tree_p - 0.5) * 2.0;
            float tree_h = 0.055 + 0.032 * hash(vec2(mod(tree_id + 18.0, 18.0), 4.2));
            float branch_tiers = 0.012 * sin(r * 190.0);
            float tree_base = 0.948;
            float tree_top = tree_base - tree_h;
            float tree_t = clamp((r - tree_top) / max(tree_h, 0.01), 0.0, 1.0);
            float tree_cov = step(tree_x, tree_t * 0.88 + branch_tiers) * smoothstep(tree_top - 0.005, tree_top + 0.005, r) * (1.0 - smoothstep(tree_base, tree_base + 0.012, r));
            float snow_dust = smoothstep(0.35, 0.85, sin(r * 190.0) * 0.5 + 0.5) * (1.0 - tree_t * 0.45);
            vec3 pine_c = mix(vec3(0.04, 0.10, 0.14), vec3(0.84, 0.92, 0.99), snow_dust * 0.55);
            col = mix(col, pine_c, tree_cov * (0.92 - 0.35 * h));

            // Tiny warm golden alpine chalet windows along the snowline
            float win_p = abs(fract(ang * 6.0 / 6.2831853 + 0.25) - 0.5);
            float win_d = length(vec2(win_p * 0.45, (r - 0.926) * 2.8));
            float win_glow = 1.0 - smoothstep(0.012, 0.036, win_d);
            col = mix(col, mix(accent, vec3(1.0, 0.95, 0.78), 0.55), win_glow * 0.92);
        }

        // Multi-layer Snowflakes stirred in a vortex wake by mouse
        if (snow_amount > 0.01) {
            vec2 m_swirl = vec2(0.0);
            if (mouse_on > 0.5) {
                vec2 dm = q - mouse;
                float md = length(dm);
                vec2 tang = vec2(-dm.y, dm.x) / max(md, 0.06);
                float wake = exp(-md * 2.2) * 0.32;
                m_swirl = tang * wake + dm * wake * 0.35;
            }
            float sn_bg = snow_flake_layer(q, 8.8, t * 0.42, 1.3, m_swirl * 0.55);
            float sn_mid = snow_flake_layer(q, 5.6, t * 0.68, 6.7, m_swirl * 0.95);
            float sn_fg = snow_flake_layer(q, 3.6, t * 0.96, 13.4, m_swirl * 1.45);
            float sn_zone = smoothstep(0.38, 0.48, r) * (1.0 - smoothstep(0.93, 1.01, r));
            float sn_tot = (sn_bg * 0.48 + sn_mid * 0.68 + sn_fg * 0.85) * sn_zone * snow_amount;
            float sn_damp = mix(1.0, 0.52, label_calm);
            vec3 sn_col = mix(vec3(0.95, 0.98, 1.0), vec3(1.0, 0.97, 0.88), h * 0.5);
            col = mix(col, sn_col, clamp(sn_tot * sn_damp * 0.82, 0.0, 0.88));
        }

        // Thick Curved Glass Wall Lens (r = 0.92..dome_r) refracting backdrop() cleanly
        float rim_band = smoothstep(0.905, 0.965, r);
        vec3 glass_wall = mix(bg_rim * 0.62 + glass_tint * 0.38, vec3(0.09, 0.19, 0.34), 0.38);
        col = mix(col, glass_wall, rim_band * (0.62 + 0.25 * fresnel));

        // Curved studio window reflections + mouse lamp specular glint on glass sphere
        vec2 win_uv = q - vec2(-0.42, 0.46);
        float win_arc = exp(-sq((length(q) - 0.74) / 0.095))
                      * smoothstep(0.25, 0.72, dot(rdir, normalize(vec2(-0.66, 0.75))))
                      * (1.0 - smoothstep(0.0, 0.04, abs(win_uv.x - win_uv.y * 0.6) - 0.14));
        float win_bot = exp(-sq((length(q) - 0.84) / 0.055))
                      * smoothstep(0.45, 0.86, dot(rdir, normalize(vec2(0.68, -0.73))));
        vec3 hvec = normalize(ldir + vec3(0.0, 0.0, 1.0));
        float dome_spec = pow(max(dot(n_dome, hvec), 0.0), 34.0);

        col += glass_tint * (win_arc * 0.30 + win_bot * 0.22 + fresnel * 0.36) * (1.0 - 0.60 * label_calm);
        col += vec3(0.95, 0.98, 1.0) * dome_spec * 0.48 * (1.0 - 0.55 * label_calm);

        // Crisp dark glacial bevel edge so translucent glass never fades on pure white desktops
        float rim_edge = 1.0 - smoothstep(0.0, 0.0085 + px * 1.8, abs(d_globe));
        col = mix(col, mix(vec3(0.08, 0.16, 0.28), glass_tint, 0.38), rim_edge * 0.84);

        lay(o, clamp(col, 0.0, 1.0), cov_globe * 0.985);
    }

    // Turned Dark Walnut Wooden Base Plinth at bottom (y = -0.89 .. -1.36)
    float cov_base = cover(d_base * sc) * fade_solid * vis;
    if (cov_base > 0.001) {
        float hw_y = max(plinth_half_width(q.y), 0.05);
        float cyl_x = clamp(q.x / hw_y, -1.0, 1.0);
        float cyl_z = sqrt(max(1.0 - sq(cyl_x), 0.0));
        float prof_slope = (plinth_half_width(q.y + 0.015) - plinth_half_width(q.y - 0.015)) * 18.0;
        vec3 n_wood = normalize(vec3(cyl_x * 0.95, -prof_slope * 0.35, max(cyl_z, 0.18)));

        float ndl = clamp(dot(n_wood, ldir), 0.0, 1.0);
        vec3 hvec_w = normalize(ldir + vec3(0.0, 0.0, 1.0));
        float polish_spec = pow(max(dot(n_wood, hvec_w), 0.0), 22.0);

        // Rich lathe-turned walnut wood figure & horizontal grain rings
        float u_y = clamp((-0.89 - q.y) / 0.47, 0.0, 1.0);
        float grain = sin(q.y * 85.0 + noise(vec2(cyl_x * 3.8, q.y * 12.0)) * 5.2) * 0.5 + 0.5;
        float burl = (noise(vec2(cyl_x * 9.0, q.y * 28.0)) - 0.5) * 0.14;
        float top_ao = 1.0 - smoothstep(-0.97, -0.89, q.y);
        float lip_glint = exp(-sq((u_y - 0.08) / 0.05)) + exp(-sq((u_y - 0.58) / 0.045));

        vec3 w_col = walnut_col * (0.42 + 0.68 * ndl) * (0.82 + 0.28 * grain);
        w_col += walnut_col * burl;
        w_col *= 0.68 + 0.32 * top_ao;
        w_col += vec3(0.32, 0.22, 0.14) * (polish_spec * 0.55 + lip_glint * 0.12 * cyl_z);

        // Recessed brushed antique-brass nameplate centered on plinth front
        vec2 plaque_q = q - vec2(0.0, -1.14);
        float d_plaque = sd_round_box(plaque_q, vec2(0.24, 0.072), 0.018);
        float cov_plaque = 1.0 - smoothstep(-px * 1.4, px * 1.6, d_plaque);
        if (cov_plaque > 0.001) {
            float brush = (noise(vec2(plaque_q.x * 160.0, plaque_q.y * 24.0)) - 0.5) * 0.08;
            vec3 brass = mix(vec3(0.46, 0.33, 0.12), accent * 1.04, 0.45 + 0.45 * ndl) + vec3(brush);
            brass += vec3(0.42, 0.36, 0.20) * polish_spec * 0.65;
            float p_rule = 1.0 - smoothstep(0.0, 0.005 + px * 1.3, abs(d_plaque + 0.013));
            float rivet = 1.0 - smoothstep(0.007, 0.012, length(vec2(abs(plaque_q.x) - 0.195, plaque_q.y)));
            float engr = (1.0 - smoothstep(0.0, 0.004, abs(plaque_q.y))) * (1.0 - smoothstep(0.09, 0.14, abs(plaque_q.x)));
            brass = mix(brass, vec3(0.24, 0.16, 0.06), max(p_rule * 0.65, max(rivet * 0.72, engr * 0.45)));
            w_col = mix(w_col, brass, cov_plaque);
        }

        // Crisp dark walnut silhouette edge
        float b_edge = 1.0 - smoothstep(0.0, 0.006 + px * 1.6, abs(d_base));
        w_col = mix(w_col, walnut_col * 0.22, b_edge * 0.75);

        lay(o, clamp(w_col, 0.0, 1.0), cov_base * 0.995);
    }

    // Center Medallion (0.0..0.405) - spotless twilight sapphire sky for text_center (zero s.id)
    float d_hub = r - 0.405;
    float cov_hub = cover(d_hub * sc) * vis;
    if (cov_hub > 0.001) {
        float rim_halo = exp(-sq((r - 0.372) / 0.044));
        vec3 hub_col = mix(sky_col * 0.65, vec3(0.036, 0.072, 0.142), 0.55);
        hub_col += mix(glass_tint, accent, 0.32) * rim_halo * 0.16;

        // Beveled frost-and-brass inner collar at r = 0.396
        float h_ring = 1.0 - smoothstep(0.0, 0.009 + px * 1.6, abs(r - 0.396));
        hub_col = mix(hub_col, mix(glass_tint, vec3(0.95, 0.98, 1.0), 0.45), h_ring * 0.90);

        lay(o, clamp(hub_col, 0.0, 1.0), cov_hub * 0.985);
    }

    // Progress arc glowing as warm alpine lantern-gold filament around center bezel
    float prog = progress_arc(q, 0.417, 0.015) * vis;
    if (prog > 0.001) {
        lay(o, mix(accent, vec3(1.0, 0.95, 0.80), 0.30), prog * 0.98);
        o.rgb += accent * prog * 0.42 * op01 * fade_outer;
    }

    // Subtle frosty lantern aura radiating off the glass rim on hover
    float aura = exp(-max(d_sil, 0.0) * 16.0) * (1.0 - smoothstep(0.0, 0.24, d_sil));
    o.rgb += mix(glass_tint, accent, 0.38 * h * taper) * aura * (0.10 + 0.30 * hp * taper) * op01 * fade_outer * (1.0 - cov_globe) * (1.0 - cov_base);

    return o;
}
