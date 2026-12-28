float sq(float x) {
    return x * x;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = mix(velvet_col * 0.65, vec3(0.032, 0.022, 0.072), clamp(r * 0.55, 0.0, 1.0));
    float a = atan(p.x, p.y + (abs(p.x) + abs(p.y) < 0.00001 ? 0.00001 : 0.0));
    float ray = pow(max(0.5 + 0.5 * cos(a * 5.0 - time * 0.35), 0.0), 6.0);
    col += mix(accent, beam_col, 0.5 + 0.5 * sin(a * 3.0 + time * 0.25)) * ray * 0.08 * (1.0 - smoothstep(0.3, 1.95, r));
    vec2 sg = p * 20.0;
    vec2 sid = floor(sg);
    vec2 sf = fract(sg) - 0.5;
    float sh = hash(sid + vec2(9.1, 4.3));
    if (sh > 0.87) {
        float tw = 0.45 + 0.55 * sin(time * 3.2 + sh * 50.0);
        col += mirror_tint * (1.0 - smoothstep(0.0, 0.11, length(sf))) * tw * 0.45;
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

vec3 prism_spectrum(float phase) {
    vec3 c = 0.55 + 0.45 * cos(phase + vec3(0.0, 2.094395, 4.188790));
    return clamp(c, 0.0, 1.0);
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

    Slice s = slice_at(p, (1.0 - open) * 0.45);
    float h = clamp(s.heat, 0.0, 1.0);
    float hp = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float taper = 1.0 - sq(u);

    float t = time * speed;
    float fade_outer = 1.0 - smoothstep(1.32, 1.64, r_raw);
    float fade_solid = 1.0 - smoothstep(1.54, 1.65, r_raw);

    // Three club spotlight directions + mouse-aimed spotlight
    vec3 sp1 = normalize(vec3(cos(t * 0.62) * 0.72, sin(t * 0.51) * 0.65, 0.75));
    vec3 sp2 = normalize(vec3(-sin(t * 0.54 + 1.2) * 0.75, cos(t * 0.47) * 0.62, 0.74));
    vec3 sp3 = normalize(vec3(sin(t * 0.41 - 0.8) * 0.58, -cos(t * 0.63) * 0.68, 0.76));
    vec2 m_dir = mouse_on > 0.5 ? safe_norm(mouse) : vec2(-0.48, 0.78);
    vec3 sp_mouse = normalize(vec3(m_dir.x * 0.72, m_dir.y * 0.72, 0.74));

    // Faceted mirrorball outer rim (periodic 36-tile faceted polygon rim + tapered hover swell)
    float facet_step = 0.009 * abs(cos(ang * 18.0 + t * 0.55));
    float ball_r = 1.015 + facet_step + 0.014 * hp * taper;
    float d_ball = r - ball_r;

    // Chrome suspension collar, spinning axle shaft, and hanging ring at top (y = 1.00..1.30)
    float d_collar = sd_round_box(q - vec2(0.0, 1.045), vec2(0.115, 0.042), 0.016);
    float d_shaft = sd_round_box(q - vec2(0.0, 1.155), vec2(0.028, 0.090), 0.008);
    float d_ring = abs(length((q - vec2(0.0, 1.255)) * vec2(1.15, 1.0)) - 0.048) - 0.014;
    float d_mount = min(min(d_collar, d_shaft), d_ring);

    vec4 o = vec4(0.0);

    // Midnight-velvet dark halo backing so prismatic beams & chrome tiles pop over pure white desktops
    float velvet_halo = exp(-max(d_ball, 0.0) * 6.8) * (1.0 - smoothstep(0.0, 0.52, d_ball));
    lay(o, velvet_col * 0.72, velvet_halo * (desktop ? 0.78 : 0.48) * fade_outer * vis);

    // Sweeping Midnight-Velvet Volumetric Disco Beams & Orbiting Square Mirror Dapples
    if (disco_beams) {
        float beam_zone = smoothstep(0.88, 1.06, r) * fade_outer;
        if (beam_zone > 0.001) {
            float b1 = pow(max(0.5 + 0.5 * cos(ang * 5.0 - t * 0.85), 0.0), 7.0);
            float b2 = pow(max(0.5 + 0.5 * cos(ang * 4.0 + t * 0.65 + 1.1), 0.0), 8.0);
            float b3 = pow(max(0.5 + 0.5 * cos(ang * 3.0 - t * 0.48 + 2.3), 0.0), 6.0);
            float m_beam = pow(max(dot(rdir, m_dir) * 0.5 + 0.5, 0.0), 10.0) * (mouse_on > 0.5 ? 1.0 : 0.35);
            float pick_beam = hp * taper * 0.95;

            vec3 beam_rgb = accent * (b1 * 0.65 + pick_beam * 0.45)
                          + beam_col * (b2 * 0.72 + m_beam * 0.55)
                          + prism_spectrum(ang * 2.0 + t * 1.1) * (b3 * 0.48 + pick_beam * 0.40);

            float radial_atten = exp(-max(r - 1.0, 0.0) * 3.2);
            float beam_amt = beam_zone * radial_atten * beam_glow * op01;
            // Subtle velvet carrier alpha + vibrant prismatic additive glow
            lay(o, velvet_col * 0.95 + beam_rgb * 0.35, clamp(beam_amt * (b1 + b2 + b3 + m_beam) * 0.35, 0.0, 0.55));
            o.rgb += beam_rgb * beam_amt * 0.68;

            // Orbiting crisp square mirror-dapple bokeh reflections cast into space
            vec3 dapple_sum = vec3(0.0);
            for (int i = 0; i < 12; i++) {
                float fi = float(i);
                float orbit_a = fi * 0.5235988 + t * (0.34 + 0.04 * mod(fi, 3.0)) * (mod(fi, 2.0) < 0.5 ? 1.0 : -1.0);
                float orbit_r = 1.12 + 0.34 * fract(fi * 0.381966 + sin(t * 0.4 + fi) * 0.06);
                vec2 dp = vec2(sin(orbit_a), cos(orbit_a)) * orbit_r;
                vec2 rel = q - dp;
                float ca = cos(orbit_a + t * 0.6);
                float sa = sin(orbit_a + t * 0.6);
                vec2 rot_r = vec2(ca * rel.x - sa * rel.y, sa * rel.x + ca * rel.y);
                float sz = 0.022 + 0.014 * fract(fi * 0.618);
                float sq_d = max(abs(rot_r.x), abs(rot_r.y)) - sz;
                float spot = 1.0 - smoothstep(-0.004, 0.012, sq_d);
                float twinkle = 0.45 + 0.55 * sin(t * 3.8 + fi * 2.7);
                dapple_sum += mix(mirror_tint, prism_spectrum(fi * 1.1 + t * 1.4), 0.55) * spot * twinkle;
            }
            o.rgb += dapple_sum * 0.72 * beam_glow * fade_outer * op01;
        }
    }

    // Chrome ceiling mounting collar, axle rod, and ring shackle
    float cov_mount = cover(d_mount * sc) * fade_solid * vis;
    if (cov_mount > 0.001) {
        float mx = clamp(q.x / 0.115, -1.0, 1.0);
        vec3 n_m = normalize(vec3(mx * 0.9, 0.25, sqrt(max(1.0 - sq(mx), 0.12))));
        float spec_m = pow(max(dot(n_m, normalize(sp_mouse + vec3(0.0, 0.0, 1.0))), 0.0), 20.0);
        float env_band = 0.45 + 0.55 * sin(mx * 7.5 + t * 1.2);
        vec3 m_col = mix(vec3(0.18, 0.20, 0.28), mirror_tint, 0.35 + 0.45 * env_band);
        m_col += mix(accent, beam_col, 0.5 + 0.5 * mx) * 0.18;
        m_col += vec3(1.0) * spec_m * 0.75;
        float m_edge = 1.0 - smoothstep(0.0, 0.005 + px * 1.5, abs(d_mount));
        m_col = mix(m_col, vec3(0.08, 0.08, 0.14), m_edge * 0.70);
        lay(o, clamp(m_col, 0.0, 1.0), cov_mount * 0.995);
    }

    // Faceted 3D Rotating Mirrorball Sphere tiled with square angled mirrors
    float cov_ball = cover(d_ball * sc) * vis;
    if (cov_ball > 0.001) {
        vec2 sph_xy = q / max(ball_r, 0.001);
        float rr = min(dot(sph_xy, sph_xy), 0.998);
        float sph_z = sqrt(max(1.0 - rr, 0.0));
        vec3 n_sph = normalize(vec3(sph_xy.x, sph_xy.y, max(sph_z, 0.06)));

        // Seamless front-hemisphere spherical latitude/longitude coordinates (zero -PI/+PI seam!)
        float lat = asin(clamp(sph_xy.y, -0.999, 0.999));
        float lon = atan(sph_xy.x, max(sph_z, 0.0001));

        float n_rows = 14.0;
        float lat_scaled = (lat / 1.5707963) * (n_rows * 0.5);
        float row_id = floor(lat_scaled);
        float row_f = fract(lat_scaled);
        float row_center_lat = ((row_id + 0.5) / (n_rows * 0.5)) * 1.5707963;
        float cols_in_row = max(floor(28.0 * cos(row_center_lat) + 0.5), 6.0);

        float lon_rot = lon + t * 0.42;
        float lon_scaled = (lon_rot / 6.2831853) * cols_in_row;
        float col_id = floor(lon_scaled);
        float col_f = fract(lon_scaled);

        // Wrap col_id modulo cols_in_row so tile hashes repeat seamlessly across full 360 rotation
        float col_wrap = mod(col_id, cols_in_row);
        if (col_wrap < 0.0) {
            col_wrap += cols_in_row;
        }
        vec2 tile_seed = vec2(row_id + 20.0, col_wrap + 1.0);

        // Crisp dark mirror-grout border between angled square mirror tiles
        float edge_x = min(col_f, 1.0 - col_f);
        float edge_y = min(row_f, 1.0 - row_f);
        float grout = 1.0 - smoothstep(0.045, 0.115, min(edge_x, edge_y));
        float bevel = 1.0 - smoothstep(0.08, 0.22, min(edge_x, edge_y));

        // Deterministic per-tile angular facet tilt (realistic hand-glued mirror squares!)
        vec2 tilt = (vec2(hash(tile_seed + vec2(1.7, 8.3)), hash(tile_seed + vec2(12.4, 3.1))) - 0.5) * 0.34;
        vec3 n_tile = normalize(n_sph + vec3(tilt.x, tilt.y, 0.0));
        vec3 refl = reflect(vec3(0.0, 0.0, -1.0), n_tile);

        // Prismatic spotlight reflections off each tilted mirror square
        float f1 = pow(max(dot(refl, sp1), 0.0), 14.0);
        float f2 = pow(max(dot(refl, sp2), 0.0), 14.0);
        float f3 = pow(max(dot(refl, sp3), 0.0), 12.0);
        float fm = pow(max(dot(refl, sp_mouse), 0.0), 16.0);

        float tile_hue = hash(tile_seed + vec2(5.9, 14.2)) * 6.2831853 + t * 0.65;
        vec3 prism_c = prism_spectrum(tile_hue);

        // Temper peak flash right behind label_radius = 0.70 so white text maintains >9:1 contrast
        float label_calm = exp(-sq((r - 0.70) / 0.135));
        float flash_gain = mix(1.0, 0.34, label_calm) * sparkle_pwr;

        // Unpicked midnight-velvet disco mirror surface
        float dark_facet = 0.14 + 0.18 * hash(tile_seed + vec2(2.1, 6.7));
        vec3 unpicked = mix(velvet_col * 0.95, velvet_col * 1.45 + mirror_tint * 0.14, dark_facet);
        unpicked += accent * f1 * 0.85 * flash_gain;
        unpicked += beam_col * f2 * 0.88 * flash_gain;
        unpicked += prism_c * (f3 * 0.72 + fm * 0.62) * flash_gain;

        // Razor-sharp incandescent mirror-tile flash when tile catches a spotlight dead-on
        float hot_flash = pow(max(max(max(f1, f2), max(f3, fm)), 0.0), 2.2);
        unpicked += vec3(0.95, 0.97, 1.0) * hot_flash * 0.95 * flash_gain;
        unpicked += mirror_tint * bevel * 0.10 * (1.0 - 0.5 * label_calm);

        // Picked sector: blazing iridescent pearl-chrome flood (>11:1 contrast with dark text_picked)
        vec3 picked = mix(mirror_tint, vec3(0.98, 0.96, 1.0), 0.62);
        picked = mix(picked, mix(accent, beam_col, 0.5 + 0.5 * sin(tile_hue)), 0.18 * (1.0 - label_calm));
        picked *= 0.88 + 0.12 * (0.5 + 0.5 * hash(tile_seed));
        picked += vec3(0.18) * hot_flash;

        vec3 col = mix(unpicked, picked, h);

        // Dark silvered grout lines separating every square mirror tile
        vec3 grout_col = mix(vec3(0.03, 0.025, 0.07), vec3(0.28, 0.22, 0.42), h * 0.65);
        col = mix(col, grout_col, grout * 0.88);

        // Sleek chrome-laser slice channel ribs adapting cleanly to count 2..12
        float div_d = max(half_w - abs(s.angle), 0.0) * max(r, 0.35);
        float in_slices = smoothstep(0.405, 0.422, r) * (1.0 - smoothstep(0.98, 1.01, r));
        float div_line = (1.0 - smoothstep(0.001, 0.0075 + px * 1.4, div_d)) * in_slices;
        vec3 rib_col = mix(mix(beam_col, mirror_tint, 0.52), accent, h * 0.65);
        col = mix(col, rib_col, div_line * 0.85);

        // Crisp spherical Fresnel edge rim & outer contour
        float rim_fres = pow(max(1.0 - sph_z, 0.0), 2.8);
        col += mix(beam_col, accent, 0.5 + 0.5 * sin(ang * 2.0 + t)) * rim_fres * 0.45 * (1.0 - 0.4 * h);
        float outer_edge = 1.0 - smoothstep(0.0, 0.008 + px * 1.7, abs(d_ball));
        col = mix(col, mix(vec3(0.10, 0.08, 0.22), mirror_tint, 0.42), outer_edge * 0.82);

        lay(o, clamp(col, 0.0, 1.0), cov_ball * 0.99);

        // Starburst specular glints popping off the brightest flashing mirror tiles near outer rim
        float glint_zone = smoothstep(0.78, 0.99, r) * (1.0 - grout);
        float glint_burst = pow(max(hot_flash, 0.0), 1.6) * glint_zone * sparkle_pwr * op01 * fade_outer;
        o.rgb += mix(vec3(1.0), prism_c, 0.38) * glint_burst * 0.72;
    }

    // Center Cosmic Velvet Core (0.0..0.405) - spotless dark midnight backing for text_center (zero s.id)
    float d_hub = r - 0.405;
    float cov_hub = cover(d_hub * sc) * vis;
    if (cov_hub > 0.001) {
        float rim_glow = exp(-sq((r - 0.372) / 0.044));
        vec3 hub_col = mix(velvet_col * 0.70, vec3(0.038, 0.028, 0.088), 0.55);
        hub_col += mix(beam_col, accent, 0.5 + 0.5 * sin(ang * 2.0 - t * 0.9)) * rim_glow * 0.22;

        // Faceted micro-mirror collar ringing r = 0.394
        float collar_spark = 0.55 + 0.45 * sin(ang * 32.0 + t * 2.2);
        float h_collar = 1.0 - smoothstep(0.0, 0.0095 + px * 1.6, abs(r - 0.395));
        hub_col = mix(hub_col, mix(mirror_tint * 0.65, vec3(0.98, 0.99, 1.0), collar_spark), h_collar * 0.92);

        lay(o, clamp(hub_col, 0.0, 1.0), cov_hub * 0.99);
    }

    // Prismatic laser-neon progress arc around center core
    float prog = progress_arc(q, 0.417, 0.015) * vis;
    if (prog > 0.001) {
        vec3 p_col = mix(beam_col, accent, 0.5 + 0.5 * sin(ang * 2.0 + t * 1.8));
        lay(o, mix(p_col, vec3(1.0), 0.25), prog * 0.98);
        o.rgb += p_col * prog * 0.55 * op01 * fade_outer;
    }

    return o;
}
