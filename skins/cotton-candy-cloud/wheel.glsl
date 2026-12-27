float safe_atan(float y, float x) {
    return (abs(x) + abs(y) < 0.00001) ? 0.0 : atan(y, x + 0.000001);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, s, -s, c);
}

float smin(float a, float b, float k) {
    float h = max(k - abs(a - b), 0.0) / max(k, 0.0001);
    return min(a, b) - h * h * k * 0.25;
}

float sd_star4(vec2 p, float r, float sharpness) {
    vec2 ap = abs(p);
    float s1 = pow(max(ap.x, 0.0001), sharpness) + pow(max(ap.y, 0.0001), sharpness);
    return pow(max(s1, 0.0001), 1.0 / max(sharpness, 0.01)) - r;
}

vec3 ground(vec2 p) {
    float r = length(p);
    float drift = 0.5 + 0.5 * sin(p.x * 1.4 - p.y * 1.1 + time * 0.25);
    vec3 cream = vec3(0.992, 0.949, 0.973);
    vec3 blush = mix(cream, cotton_pink, 0.22);
    vec3 sky = mix(cream, sky_mint, 0.22);
    vec3 col = mix(blush, sky, drift);
    float soft_cloud = fbm(p * 1.7 + vec2(time * 0.04, -time * 0.02));
    col = mix(col, vec3(1.0, 0.985, 0.995), smoothstep(0.35, 0.80, soft_cloud) * 0.35);
    col = mix(col, mix(vec3(0.95, 0.91, 0.98), cream, 0.5), smoothstep(0.4, 1.6, r) * 0.22);
    return col;
}

float cloud_sdf(vec2 q) {
    float d = length(q) - 0.66;
    float c_safe = max(count, 2.0);
    float step_a = TAU / c_safe;
    float base_rad = clamp(0.33 * sin(0.5 * step_a) + 0.168, 0.22, 0.385);
    float low_c = 1.0 - smoothstep(2.0, 5.0, count);

    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float fi = float(i);
        float a = fi * step_a;
        vec2 dir = vec2(sin(a), cos(a));
        float hi = clamp(heat(fi), 0.0, 1.35);
        float bob = 0.010 * sin(time * 1.85 + fi * 1.42);
        float lr = 0.655 + 0.046 * hi + bob;
        float rad = base_rad + 0.028 * hi;
        float di = length(q - dir * lr) - rad;
        d = smin(d, di, 0.13);

        if (low_c > 0.01) {
            float a_l = a - 0.35 * step_a;
            float a_r = a + 0.35 * step_a;
            float sub_r = mix(0.05, 0.255, low_c);
            float d_sub1 = length(q - vec2(sin(a_l), cos(a_l)) * 0.66) - sub_r;
            float d_sub2 = length(q - vec2(sin(a_r), cos(a_r)) * 0.66) - sub_r;
            d = smin(d, min(d_sub1, d_sub2), 0.135);
        }
    }
    return d;
}

vec3 rainbow_pastel(float t) {
    vec3 c = 0.5 + 0.5 * cos(TAU * (t + vec3(0.0, 0.33, 0.67)));
    return mix(vec3(0.98, 0.96, 1.0), c, 0.58);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return o;
    }

    float fade_open = smoothstep(0.0, 0.22, open);
    if (fade_open <= 0.001) {
        return o;
    }

    float sc = max(open, 0.001);
    float turn = (1.0 - open) * -0.32;
    vec2 q_unrot = p / sc;
    vec2 q = rot2(turn) * q_unrot;
    float qr = length(q);
    float ang = safe_atan(q.x, q.y);

    Slice s = slice_at(p, (1.0 - open) * -0.32);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);

    vec2 m_loc = rot2(turn) * (mouse / sc);
    vec2 light_pos = mix(vec2(-0.55, 0.82), m_loc * 0.85 + vec2(-0.2, 0.45), mouse_on * 0.65);
    vec2 ldir = (light_pos - q) / max(length(light_pos - q), 0.0001);

    float d_cloud = cloud_sdf(q);
    float d_shad = cloud_sdf(q - vec2(0.0, -0.042));
    float edge_fade = 1.0 - smoothstep(1.26, 1.64, r_raw);

    float soft_shad = (1.0 - smoothstep(-0.04, 0.25, d_shad)) * 0.32 * fade_open * edge_fade;
    vec3 shad_col = mix(vec3(0.46, 0.35, 0.58), vec3(0.26, 0.18, 0.36), desktop ? 0.55 : 0.18);
    lay(o, shad_col, soft_shad);

    float sticker_rim = cover((d_cloud - 0.018) * sc) * fade_open;
    if (sticker_rim > 0.001) {
        vec3 rim_col = mix(vec3(0.76, 0.63, 0.86), accent * 0.82, h * 0.55);
        lay(o, rim_col, sticker_rim * 0.96);
    }

    float cloud_mask = cover(d_cloud * sc) * fade_open;
    vec3 light_add = vec3(0.0);

    if (cloud_mask > 0.001) {
        vec2 eps = vec2(0.008, 0.0);
        vec2 grad = vec2(
            cloud_sdf(q + eps.xy) - cloud_sdf(q - eps.xy),
            cloud_sdf(q + eps.yx) - cloud_sdf(q - eps.yx)
        );
        vec2 n2 = grad / max(length(grad), 0.0001);

        float pillow_t = clamp(-d_cloud / 0.30, 0.0, 1.0);
        float pillow_z = sqrt(max(1.0 - pow(1.0 - pillow_t, 2.0), 0.02));
        float dist_div = max(0.5 * s.width - abs(s.angle), 0.0) * qr;
        float crease = (1.0 - smoothstep(0.0, 0.068, dist_div)) * smoothstep(0.42, 0.52, qr);

        vec2 slice_tang = vec2(cos(ang), -sin(ang)) * sign(s.angle + 0.00001);
        vec3 n_surf = normalize(vec3(
            n2 * (1.0 - pillow_t) * 0.88 - slice_tang * crease * 0.34,
            max(pillow_z, 0.28)
        ));

        vec3 l3 = normalize(vec3(ldir * 0.78, 0.82));
        vec3 v3 = vec3(0.0, 0.0, 1.0);
        float ndl = max(dot(n_surf, l3), 0.0);
        float fres = pow(max(1.0 - max(dot(n_surf, v3), 0.0), 0.0), 2.3);
        float half_spec = max(dot(n_surf, normalize(l3 + v3)), 0.0);

        float cotton_blend = 0.5 + 0.5 * sin(ang * 1.0 + q.x * 1.4 - q.y * 0.9 + time * 0.35);
        vec3 marshmallow = vec3(0.996, 0.965, 0.988);
        vec3 pastel_mix = mix(mix(marshmallow, cotton_pink, 0.44), mix(marshmallow, sky_mint, 0.44), cotton_blend);

        float fluff_tex = fbm(q * 4.5 + vec2(0.0, time * 0.08));
        vec3 cloud_col = mix(pastel_mix * 0.92, vec3(1.0, 0.985, 0.996), 0.40 + 0.40 * ndl + 0.12 * fluff_tex);

        vec3 bounce_low = mix(cotton_pink, vec3(0.84, 0.78, 0.98), 0.5) * (1.0 - ndl) * 0.26;
        cloud_col = mix(cloud_col, cloud_col * 0.88 + bounce_low, 0.65);
        cloud_col *= (1.0 - crease * 0.10);

        vec3 pearl_irid = rainbow_pastel(fres * 0.72 + dot(n_surf.xy, ldir) * 0.22 + time * 0.09);
        cloud_col = mix(cloud_col, pearl_irid, fres * 0.46 * pearl_sheen);
        cloud_col += vec3(1.0, 0.98, 1.0) * pow(half_spec, 14.0) * 0.22 * pearl_sheen;

        float sugar_cell = hash(floor(q * 58.0 + vec2(0.5)));
        float sugar_twinkle = pow(max(sin(time * 3.8 + sugar_cell * 41.0), 0.0), 10.0) * step(0.91, sugar_cell);
        cloud_col += vec3(1.0, 0.98, 1.0) * sugar_twinkle * 0.35 * pearl_sheen;

        float lobe_zone = smoothstep(0.415, 0.455, qr) * smoothstep(0.012, 0.042, dist_div);
        float jelly_mix = h * lobe_zone;

        if (jelly_mix > 0.001) {
            vec3 jelly_core = accent * 0.76;
            vec3 jelly_edge = mix(accent, vec3(1.0, 0.72, 0.88), 0.42);
            vec3 jelly_sub = mix(jelly_core, jelly_edge, pow(1.0 - pillow_t, 1.35) * 0.75 + 0.22 * ndl);

            float slice_center_ang = ang - s.angle;
            vec2 lobe_dir = vec2(sin(slice_center_ang), cos(slice_center_ang));
            vec2 lobe_perp = vec2(lobe_dir.y, -lobe_dir.x);
            vec2 lobe_center = lobe_dir * (0.67 + 0.03 * hp);
            vec2 loc = q - lobe_center;
            float lu = dot(loc, lobe_perp);
            float lv = dot(loc, lobe_dir);

            vec2 gloss_shift = (m_loc - lobe_center) * 0.04 * mouse_on;
            vec2 gp1 = vec2(lu + 0.065 - gloss_shift.x, lv - 0.145 - gloss_shift.y);
            float d_gloss1 = length(gp1 * vec2(1.0, 2.35)) - 0.072;
            float wet_cap1 = 1.0 - smoothstep(-0.012, 0.018, d_gloss1);

            vec2 gp2 = vec2(lu - 0.095 - gloss_shift.x * 0.7, lv - 0.115 - gloss_shift.y * 0.7);
            float d_gloss2 = length(gp2) - 0.022;
            float wet_cap2 = 1.0 - smoothstep(-0.005, 0.012, d_gloss2);

            float wet_rim = pow(half_spec, 26.0) * (0.45 + 0.55 * fres);
            float clear_lbl = smoothstep(0.06, 0.14, abs(lv));

            vec3 jelly_col = jelly_sub;
            jelly_col += vec3(1.0, 0.94, 0.98) * (wet_cap1 * 0.72 + wet_cap2 * 0.65) * jelly_gloss * clear_lbl;
            jelly_col += vec3(1.0, 0.92, 0.97) * wet_rim * 0.55 * jelly_gloss;
            jelly_col += mix(accent, vec3(1.0, 0.82, 0.94), 0.5) * fres * 0.42;

            cloud_col = mix(cloud_col, jelly_col, jelly_mix * 0.97);
            light_add += mix(accent, vec3(1.0, 0.75, 0.90), 0.45) * fres * jelly_mix * 0.30 * cloud_mask;
        }

        float piping_d = abs(qr - 0.432);
        float bead_n = max(count * 3.0, 18.0);
        float bead_a = fract((ang / TAU + 0.5) * bead_n) - 0.5;
        float bead_d = length(vec2(bead_a * (TAU * 0.432 / bead_n), qr - 0.434)) - 0.020;
        float bead_mask = 1.0 - smoothstep(-0.004, 0.008, bead_d);
        vec3 bead_col = mix(vec3(1.0, 0.97, 0.99), mix(cotton_pink, sky_mint, 0.5), 0.30) * (0.85 + 0.25 * ndl);
        cloud_col = mix(cloud_col, bead_col, bead_mask * 0.92);
        cloud_col = mix(cloud_col, vec3(0.86, 0.77, 0.93), (1.0 - smoothstep(0.004, 0.012, piping_d)) * 0.45);

        float hub_mask = 1.0 - smoothstep(0.398, 0.418, qr);
        if (hub_mask > 0.001) {
            float hub_dome = sqrt(max(1.0 - (qr / 0.42) * (qr / 0.42), 0.0));
            vec3 hub_col = mix(vec3(0.988, 0.942, 0.978), vec3(1.0, 0.988, 0.996), 0.45 + 0.45 * hub_dome);
            hub_col = mix(hub_col, rainbow_pastel(qr * 1.4 + time * 0.1), (1.0 - hub_dome) * 0.20 * pearl_sheen);
            cloud_col = mix(cloud_col, hub_col, hub_mask);
        }

        lay(o, cloud_col, cloud_mask);
    }

    float prog = progress_arc(p, 0.416 * sc, 0.014 * sc) * fade_open;
    if (prog > 0.001) {
        vec3 glaze = mix(accent, rainbow_pastel(ang / TAU + time * 0.25), 0.35);
        lay(o, mix(glaze, vec3(1.0, 0.95, 0.98), 0.22), prog);
        light_add += glaze * prog * 0.42;
    }

    if (star_charms) {
        float c_safe = max(count, 2.0);
        float step_a = TAU / c_safe;
        for (int i = 0; i < 12; i++) {
            if (float(i) >= count) {
                break;
            }
            float fi = float(i);
            float sa = (fi + 0.5) * step_a;
            float bob = 0.032 * sin(time * 2.1 + fi * 1.9);
            float hi = clamp(heat(fi), 0.0, 1.0);
            float sr = 1.06 + 0.05 * mod(fi, 2.0) + bob + 0.04 * hi;
            vec2 spos = vec2(sin(sa), cos(sa)) * sr;
            vec2 sp = rot2(time * 0.55 * (mod(fi, 2.0) > 0.5 ? 1.0 : -1.0) + fi) * (q - spos);
            float star_sz = (0.056 + 0.018 * mod(fi + 1.0, 2.0)) * (1.0 + 0.22 * hi);
            float d_st = sd_star4(sp, star_sz, 0.58);

            float twink = 0.65 + 0.35 * sin(time * 3.6 + fi * 2.7);
            float star_rim = cover((d_st - 0.010) * sc) * fade_open * edge_fade;
            float star_fill = cover(d_st * sc) * fade_open * edge_fade;
            vec3 charm_col = mix(vec3(1.0, 0.91, 0.55), mix(cotton_pink, sky_mint, mod(fi, 2.0)), 0.38);
            charm_col = mix(charm_col, vec3(1.0, 0.98, 0.90), 0.35 * twink);

            lay(o, vec3(0.75, 0.62, 0.85), star_rim * 0.90);
            lay(o, charm_col, star_fill);

            float glow_st = exp(-max(d_st, 0.0) * 18.0) * (0.28 + 0.25 * twink + 0.35 * hi);
            light_add += charm_col * glow_st * fade_open * edge_fade;
        }
    }

    o.rgb += light_add * edge_fade * fade_open;
    return o;
}
