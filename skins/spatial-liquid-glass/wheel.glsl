const float OPEN_TURN = 0.2094;

float sq(float x) {
    return x * x;
}

// Count-adaptive rounded annular sector SDF (clean for count 2..12)
float sd_sector_tile(float r, float ang, float half_w, float r_in, float r_out, float gap, float cr) {
    float div_ang = max(half_w - abs(ang), 0.0);
    float d_div = r * sin(div_ang);
    float avail_w = max(r_in * sin(min(half_w, 1.25)) - gap, 0.008);
    float max_cr = max(0.004, min(0.42 * avail_w, 0.44 * (r_out - r_in)));
    float rad = min(cr, max_cr);
    float dr = max((r_in + rad) - r, r - (r_out - rad));
    float dw = (gap + rad) - d_div;
    vec2 q = vec2(dr, dw);
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Serene spatial twilight gradient with soft atmospheric bokeh for glass refraction preview
    float grad = clamp(p.y * 0.45 + 0.5, 0.0, 1.0);
    vec3 sky = mix(vec3(0.055, 0.075, 0.125), vec3(0.105, 0.155, 0.245), grad);
    float orb1 = exp(-sq(length(p - vec2(-0.68, 0.52)) * 1.15));
    float orb2 = exp(-sq(length(p - vec2(0.74, -0.44)) * 1.05));
    sky += vec3(0.16, 0.28, 0.46) * orb1 * 0.55;
    sky += vec3(0.22, 0.16, 0.36) * orb2 * 0.45;
    sky *= (1.0 - 0.18 * smoothstep(0.6, 1.85, r));
    return clamp(sky, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float appear = smoothstep(0.0, 0.14, open);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);

    float inv_scale = 1.0 / max(mix(0.86, 1.0, clamp(open, 0.0, 1.0)), 0.01);
    vec2 q = p * inv_scale;
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(q, turn);
    float half_w = max(0.5 * s.width, 0.001);
    float h = clamp(s.heat, 0.0, 1.0);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.22, 1.0 - u);

    vec2 e_r = q / max(rq, 0.0001);

    // Live mouse-driven specular light & grazing lens sweep (smoothly falls back to studio angle)
    float drift = time * 0.32 * speed;
    vec2 auto_light = vec2(cos(drift + 2.15), sin(drift + 2.15)) * 0.72;
    vec2 light_pt = mix(auto_light, clamp(mouse, vec2(-1.15), vec2(1.15)), mouse_on);
    vec2 ldir = normalize(light_pt + vec2(-0.0001, 0.0002));
    vec2 sweep_dir = normalize(vec2(ldir.y, -ldir.x));
    float sweep_pos = dot(light_pt * 0.38, ldir);
    float lens_sweep = exp(-sq((dot(q, ldir) - sweep_pos) * 2.6)) *
        (0.55 + 0.45 * exp(-sq(dot(q, sweep_dir) * 1.1)));

    // Continuous smooth slice hover sheen for seamless bevel glow across dividers
    float bevel_hover = 0.0;
    float slice_step = TAU / max(count, 2.0);
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float hi = clamp(heat(float(i)), 0.0, 1.0);
        if (hi > 0.005) {
            float sa = float(i) * slice_step + turn;
            vec2 rim_pt = vec2(sin(sa), cos(sa)) * 0.965;
            bevel_hover += hi * exp(-sq(length(q - rim_pt) * 3.6));
        }
    }

    vec4 o = vec4(0.0);

    // Geometry constants: outer floating optical glass ring + detached central floating glass lens
    float ring_in = 0.428;
    float ring_out = 0.992;
    float core_r = 0.386;

    // 1. Airy soft spatial drop shadow (anchors glass cleanly on #ffffff desktops)
    vec2 q_sh = q - vec2(0.0, -0.024);
    float r_sh = length(q_sh);
    float d_ring_sh = max(ring_in - r_sh, r_sh - ring_out);
    float d_core_sh = r_sh - core_r;
    float sh_ring = (1.0 - smoothstep(-0.02, 0.14, d_ring_sh)) * 0.24 * fade_out;
    float sh_core = (1.0 - smoothstep(-0.01, 0.10, d_core_sh)) * 0.22 * fade_out;
    lay(o, vec3(0.02, 0.03, 0.05), max(sh_ring, sh_core) * appear);

    // Unified optical glass refraction sampling (at most 3 backdrop() calls total!)
    float d_ring = max(ring_in - rq, rq - ring_out);
    float d_core = rq - core_r;
    float ring_cov = cover(d_ring);
    float core_cov = cover(d_core);

    if (ring_cov > 0.001 || core_cov > 0.001) {
        // Compute curved 3D convex bevel radial slope for both outer ring and inner lens
        // Split strictly at midpoint of the air gap (0.407) so AA edges never hit a step() seam!
        float is_ring = step(0.407, rq);
        float bevel_w = 0.068;
        float out_slope = smoothstep(ring_out - bevel_w, ring_out, rq) * is_ring;
        float in_slope = (1.0 - smoothstep(ring_in, ring_in + bevel_w, rq)) * is_ring;
        float core_slope = smoothstep(core_r - bevel_w * 0.90, core_r, rq) * (1.0 - is_ring);

        float bevel_mag = clamp(out_slope + in_slope + core_slope, 0.0, 1.0);
        float slope_sign = (out_slope + core_slope) - in_slope;
        vec2 refr_vec = e_r * slope_sign * bevel_mag * 0.065 * refraction;

        // Primary deeply frosted optical refraction + subtle bevel dispersion
        vec3 bg_main = backdrop(p + refr_vec, 0.26 * frost);
        vec3 bg_refr = bg_main;
        if (prismatic && bevel_mag > 0.05) {
            vec3 bg_r = backdrop(p + refr_vec * 1.24, 0.14 * frost);
            vec3 bg_b = backdrop(p + refr_vec * 0.76, 0.14 * frost);
            vec3 disp = vec3(bg_r.r, bg_main.g, bg_b.b);
            bg_refr = mix(bg_main, disp, bevel_mag * 0.78);
        }

        // Smooth curved Fresnel factor
        float fresnel = pow(max(bevel_mag, 0.0), 2.1);

        // Adaptive dark frosted glass absorption: crystal-calm >10:1 label legibility on BOTH #000 and #fff!
        float bg_lum = dot(bg_refr, vec3(0.2126, 0.7152, 0.0722));
        float frost_tint_w = mix(0.70, 0.86, bg_lum);
        // Crystal-refractive clarity along the curved Fresnel bevel, serene deep frost on label bed
        float bed_weight = mix(frost_tint_w, frost_tint_w * 0.62, fresnel);
        vec3 glass = mix(bg_refr * 0.36, tint_col, bed_weight);

        // Whisper-fine frosted optical micro-diffusion
        float micro_frost = (noise(q * 92.0) - 0.5) * 0.010 * frost;
        glass += vec3(micro_frost);

        // Smooth curved Fresnel specular bevel reflection (tracks mouse cleanly!)
        float spec_dir_sign = (rq < 0.407) ? 1.0 : ((rq > 0.70) ? 1.0 : -1.0);
        float spec_align = dot(e_r * spec_dir_sign, ldir);
        float spec_hi = pow(max(spec_align * 0.5 + 0.5, 0.0), 4.0);
        float spec_opp = pow(max(-spec_align * 0.5 + 0.5, 0.0), 5.0) * 0.42;
        vec3 bevel_shine = rim_col * fresnel * (0.14 + 0.56 * spec_hi + 0.24 * spec_opp);

        // Subtle pure-white grazing specular lens sweep across the glass surface (calm over text!)
        glass += rim_col * lens_sweep * (0.060 + 0.24 * fresnel);

        // 2. Outer Frosted Optical Glass Ring (r = 0.428..0.992)
        if (ring_cov > 0.001) {
            vec3 ring_col = glass + bevel_shine;

            // Whisper-fine refractive glass creases dividing slices (strictly slice-independent!)
            float div_ang = max(half_w - abs(s.angle), 0.0);
            float d_div = rq * sin(div_ang);
            float in_interior = smoothstep(ring_in + 0.022, ring_in + 0.045, rq) *
                (1.0 - smoothstep(ring_out - 0.045, ring_out - 0.022, rq));
            float crease = (1.0 - smoothstep(0.0, 1.35 * px, d_div)) * in_interior;
            ring_col += rim_col * crease * 0.13;

            // Elevated Liquid-Glass Picked Pill inside divider-separated sector (zero seam!)
            float d_pill = sd_sector_tile(rq, s.angle, half_w, ring_in + 0.022, ring_out - 0.022, 0.012, 0.042);
            float pill_cov = cover(d_pill);
            if (h > 0.002 && pill_cov > 0.001) {
                // Calm rich luminous frost tint keeping pure-white text_picked at >11:1 contrast
                vec3 picked_tint = mix(tint_col, accent, 0.20);
                vec3 pill_col = mix(ring_col, picked_tint + bg_refr * 0.06, 0.58 * h);
                // Razor-crisp optical inner specular rim framing the picked liquid-glass capsule
                float pill_rim = (1.0 - smoothstep(0.0, 2.0 * px, abs(d_pill + 0.005))) *
                    smoothstep(0.0, 0.004, -d_pill);
                float pill_glow = exp(-sq(max(-d_pill, 0.0) * 28.0)) * smoothstep(0.0, 0.003, -d_pill);
                float pill_lit = 0.55 + 0.45 * (dot(e_r, ldir) * 0.5 + 0.5);
                pill_col += mix(rim_col, accent, 0.22) * (pill_rim * 0.62 + pill_glow * 0.16) * pill_lit * h;
                ring_col = mix(ring_col, pill_col, pill_cov);
            }

            // Continuous bevel catch-light from hovered slice(s) + crisp outer/inner optical glass hairlines
            ring_col += mix(rim_col, accent, 0.35) * bevel_hover * fresnel * 0.38;
            float outer_hair = 1.0 - smoothstep(0.0, 1.5 * px, abs(rq - (ring_out - 0.003)));
            float inner_hair = 1.0 - smoothstep(0.0, 1.4 * px, abs(rq - (ring_in + 0.003)));
            ring_col += rim_col * (outer_hair * (0.38 + 0.42 * spec_hi) + inner_hair * (0.28 + 0.32 * spec_opp));
            // Subtle dark outer glass-edge definition for sharp silhouette on pure #ffffff desktops
            float outer_def = smoothstep(ring_out - 2.2 * px, ring_out, rq);
            ring_col = mix(ring_col, tint_col * 0.85, outer_def * 0.42);

            lay(o, clamp(ring_col, 0.0, 1.0), ring_cov * appear);
        }

        // 3. Detached Floating Center Optical Glass Lens (r = 0.0..0.386, calm bed for text_center)
        if (core_cov > 0.001) {
            vec3 core_col = mix(glass, tint_col * 0.92 + bg_refr * 0.08, 0.35) + bevel_shine * 1.08;
            float core_hair = 1.0 - smoothstep(0.0, 1.5 * px, abs(rq - (core_r - 0.003)));
            core_col += rim_col * core_hair * (0.36 + 0.48 * spec_hi);
            float core_def = smoothstep(core_r - 2.2 * px, core_r, rq);
            core_col = mix(core_col, tint_col * 0.85, core_def * 0.38);

            lay(o, clamp(core_col, 0.0, 1.0), core_cov * appear);
        }
    }

    // 4. Weightless Floating Spatial Progress Arc in the Air Gap (r = 0.407)
    float prog_r = 0.407;
    float track_a = (1.0 - smoothstep(0.004, 0.004 + 1.3 * px, abs(rq - prog_r))) * 0.24;
    lay(o, rim_col, track_a * appear);

    float pa = progress_arc(q, prog_r, 0.013);
    if (pa > 0.001) {
        vec3 pa_col = mix(accent, rim_col, 0.48);
        lay(o, pa_col, pa * 0.94 * appear);
        o.rgb += mix(accent, rim_col, 0.35) * pa * 0.32 * appear * fade_out;
    }

    // 5. Crisp Pure-White Specular Edge Glint (tapered cleanly at dividers + continuous mouse sparkle)
    float outer_glint = exp(-sq((rq - ring_out) * 44.0)) *
        (pow(max(dot(e_r, ldir), 0.0), 8.0) * 0.42 + h * edge_taper * 0.22);
    o.rgb += rim_col * outer_glint * appear * fade_out;

    return o;
}
