#define PI 3.14159265

float zl_octagram(vec2 p, float rad) {
    // 8-pointed Rub el Hizb star SDF (union of axis-aligned and 45-deg squares)
    vec2 a = abs(p);
    float sq1 = max(a.x, a.y) - rad;
    float sq2 = max(abs(p.x + p.y), abs(p.x - p.y)) * 0.7071068 - rad;
    return min(sq1, sq2);
}

float zl_arch_radius(float ang, float sw) {
    // Scalloped Moorish multifoil ogival arch crest per slice
    float u = abs(ang) / max(sw * 0.5, 0.0001);
    float ogive = 0.125 * (1.0 - smoothstep(0.0, 0.72, u)) * (1.0 - 0.35 * u);
    float cusp1 = 0.045 * exp(-((u - 0.42) * 5.2) * ((u - 0.42) * 5.2));
    float cusp2 = 0.032 * exp(-((u - 0.74) * 6.0) * ((u - 0.74) * 6.0));
    float dip = -0.025 * smoothstep(0.88, 1.0, u);
    return 1.00 + ogive + cusp1 + cusp2 + dip;
}

vec4 zl_mosaic(vec2 uv) {
    // Returns (tile_id_code 0..3, grout_mask, dome_height, cell_jitter)
    vec2 id = floor(uv);
    vec2 g = fract(uv) - 0.5;
    float parity = mod(id.x + id.y, 2.0);
    float d_star = zl_octagram(g, 0.255);

    // Interlocking diamond petals along cell edges
    vec2 eg = fract(uv + 0.5) - 0.5;
    float d_cross = (abs(eg.x) + abs(eg.y)) * 0.7071068 - 0.23;

    // Strapwork rib separating stars and crosses
    float d_tile = min(abs(d_star), abs(d_cross));
    float d_inner_star = zl_octagram(g, 0.125);
    float edge_d = min(d_tile, abs(d_inner_star));

    float grout = 1.0 - smoothstep(0.016, 0.042, edge_d);
    float dome = smoothstep(0.015, 0.14, edge_d);

    // Assign authentic 4-color Zellij glaze palette code:
    // 0.0 = cobalt, 1.0 = ochre, 2.0 = turquoise, 3.0 = bone
    float code = 3.0;
    if (d_inner_star < 0.0) {
        code = (parity > 0.5) ? 1.0 : 2.0;
    } else if (d_star < 0.0) {
        code = (parity > 0.5) ? 0.0 : 3.0;
    } else if (d_cross < 0.0) {
        code = (parity > 0.5) ? 2.0 : 0.0;
    } else {
        code = 3.0;
    }
    float jitter = hash(id + vec2(code * 3.7, 1.3));
    return vec4(code, grout, dome, jitter);
}

vec3 zl_palette(float code) {
    if (code < 0.5) {
        return cobalt;
    }
    if (code < 1.5) {
        return accent;
    }
    if (code < 2.5) {
        return turquoise;
    }
    return bone;
}

vec3 ground(vec2 p) {
    // Nasrid courtyard glazed mosaic dusk floor with sunlit mashrabiya dapple
    vec4 m = zl_mosaic(p * 3.0);
    vec3 tile = zl_palette(m.x) * 0.26 + cobalt * 0.12;
    vec3 grout_col = vec3(0.07, 0.09, 0.14);
    vec3 col = mix(tile, grout_col, m.y * 0.75);
    float beam = sin(p.x * 3.2 + p.y * 2.4 + 0.6) * sin(p.x * 2.1 - p.y * 3.4);
    float sun_patch = smoothstep(0.15, 0.85, beam * 0.5 + 0.5);
    col += accent * 0.09 * sun_patch * exp(-dot(p, p) * 0.45);
    col *= (0.72 + 0.28 * exp(-dot(p, p) * 0.35));
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68 || open <= 0.001) {
        return o;
    }

    float sc = max(open, 0.001);
    float open_fade = smoothstep(0.0, 0.20, open);
    float outer_fade = 1.0 - smoothstep(1.36, 1.64, raw_r);
    vec2 q = p / sc;
    float r = length(q);

    Slice s = slice_at(p, (1.0 - open) * 0.4189);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float sw = max(s.width, 0.0001);

    float u_abs = abs(s.angle) / max(sw * 0.5, 0.0001);
    float pop_full = 0.026 * h_pop;
    float pop_r = pop_full * clamp(1.0 - u_abs * u_abs, 0.0, 1.0);
    float arch_r = zl_arch_radius(s.angle, sw) + pop_r;
    float core_r = 0.395;
    float collar_r = 0.448;

    // Local coordinates aligned to slice centerline and divider
    float ca = cos(s.angle);
    float sa = sin(s.angle);
    vec2 sloc = vec2(sa, ca) * r;
    float div_ang = (s.angle >= 0.0) ? (0.5 * sw - s.angle) : (-0.5 * sw - s.angle);
    vec2 dloc = vec2(sin(div_ang), cos(div_ang)) * r;

    // Courtyard afternoon sun tracking softly with mouse
    float t = time * max(speed, 0.0);
    vec2 sun2 = normalize(mix(
        vec2(-0.56, 0.82),
        mouse * 1.15 + vec2(-0.15, 0.25),
        mouse_on * 0.62
    ) + vec2(0.0001, 0.0001));
    vec3 sun_dir = normalize(vec3(sun2.x * 0.68, sun2.y * 0.68, 0.73));
    vec3 half_v = normalize(sun_dir + vec3(0.0, 0.0, 1.0));

    // Soft warm terracotta drop shadow behind the rosette
    float d_rosette = (r - arch_r) * sc;
    float d_shadow = (r - arch_r - 0.024) * sc;
    float drop_sh = (1.0 - smoothstep(-0.03, 0.22, d_shadow)) * 0.56 * open_fade * outer_fade;
    lay(o, vec3(0.03, 0.04, 0.08), drop_sh);

    // Subtle sunlit gold aura on hovered Moorish arch crest
    float crest_glow = exp(-max(r - arch_r, 0.0) * 10.0) * h_pop;
    o.rgb += mix(accent, bone, 0.35) * crest_glow * 0.32 * open_fade * outer_fade;

    // Ceramic glaze micro-craquelure (2 fbm calls total; glaze_var continuous across central fountain)
    float glaze_var = fbm(q * 9.0 + vec2(0.5, -0.8));
    float craquelure = fbm(q * 28.0 + vec2(2.3, 4.1));

    // Zellij star mosaic evaluated in local slice-symmetrical coordinates (adapts to any count 2..12)
    vec2 mosaic_uv = vec2(sloc.x * 5.6, (sloc.y - 0.42) * 5.6);
    vec4 mz = zl_mosaic(mosaic_uv);
    vec3 tile_col = zl_palette(mz.x);
    float tile_grout = mz.y;
    float tile_dome = mz.z;
    float tile_jit = mz.w;

    // Hand-cut ceramic kiln glaze normal: each hand-set tile has tiny artisan tilt + glossy dome
    vec2 radial_dir = q / max(r, 0.0001);
    vec2 tilt = (vec2(tile_jit, fract(tile_jit * 13.7)) - 0.5) * 0.24;
    float rim_bevel = smoothstep(arch_r - 0.045, arch_r - 0.005, r);
    vec3 N_tile = normalize(vec3(
        tilt.x + radial_dir.x * rim_bevel * 0.55 + (glaze_var - 0.5) * 0.14,
        tilt.y + radial_dir.y * rim_bevel * 0.55 + (craquelure - 0.5) * 0.12,
        0.82 + 0.35 * tile_dome
    ));
    float diff_t = max(dot(N_tile, sun_dir), 0.0);
    float spec_t = pow(max(dot(N_tile, half_v), 0.0001), 42.0) * glaze_gloss;
    float fres_t = pow(max(1.0 - max(N_tile.z, 0.0), 0.0001), 2.4);

    // Optional animated Moorish courtyard mashrabiya sun dapple
    float dapple = 1.0;
    if (sun_dapple) {
        vec2 dp = q * 4.2 + vec2(sin(t * 0.45) * 0.35, cos(t * 0.38) * 0.28);
        float lat = sin(dp.x + dp.y) * sin(dp.x - dp.y);
        dapple = 0.88 + 0.24 * smoothstep(-0.2, 0.65, lat);
    }

    // Lit Zellij ceramic tilework + recessed warm-gypsum grout joints
    vec3 glazed_tile = tile_col * (0.58 + 0.52 * diff_t) * (0.88 + 0.24 * tile_jit) * dapple;
    glazed_tile += mix(vec3(1.0, 0.96, 0.88), bone, 0.35) * spec_t * (0.52 * tile_dome);
    glazed_tile += mix(turquoise, accent, 0.5) * fres_t * 0.14 * glaze_gloss;
    vec3 grout_col = vec3(0.18, 0.16, 0.15) * (0.7 + 0.4 * diff_t);
    vec3 mosaic_col = mix(glazed_tile, grout_col, tile_grout * 0.90);

    // Inlaid Nasrid pointed cartouche at label_radius (0.69) for high-contrast label clarity
    float half_w_lim = max(0.06, min(0.24, 0.69 * sin(min(sw * 0.42, 1.15))));
    vec2 c_rel = vec2(sloc.x / half_w_lim, (r - 0.69 - pop_full * 0.45) / 0.145);
    // Pointed Moorish almond / lobed cartouche SDF
    float c_dist = length(c_rel * vec2(1.0, 1.0 + 0.18 * abs(c_rel.x))) - 0.88;
    float in_cartouche = 1.0 - smoothstep(-0.06, 0.04, c_dist);
    float cart_frame = smoothstep(-0.14, -0.05, c_dist) * (1.0 - smoothstep(0.03, 0.11, c_dist));
    float cart_grout = exp(-((c_dist + 0.04) * 32.0) * ((c_dist + 0.04) * 32.0));

    // Unpicked cartouche: deep glossy Fez royal cobalt glaze (high contrast for bone-white text)
    vec3 N_cart = normalize(vec3(
        c_rel.x * 0.18 + (glaze_var - 0.5) * 0.08,
        c_rel.y * 0.18 + (craquelure - 0.5) * 0.06,
        1.0
    ));
    float diff_c = max(dot(N_cart, sun_dir), 0.0);
    float spec_c = pow(max(dot(N_cart, half_v), 0.0001), 38.0) * glaze_gloss;

    vec3 unpicked_cart = cobalt * (0.52 + 0.34 * diff_c) * (0.94 + 0.12 * glaze_var);
    unpicked_cart += vec3(0.75, 0.88, 1.0) * spec_c * 0.24;

    // Picked cartouche: sunlit warm glazed bone-ivory ceramic (high contrast for dark cobalt text_picked)
    vec3 picked_cart = mix(bone, vec3(0.99, 0.94, 0.82), 0.32) * (0.86 + 0.18 * diff_c) * (0.96 + 0.08 * glaze_var);
    picked_cart += vec3(1.0, 0.96, 0.85) * spec_c * 0.34;
    vec3 cart_fill = mix(unpicked_cart, picked_cart, h);

    // Gilded ochre-and-bone braided strapwork border around cartouche
    vec3 frame_col = mix(bone * 0.92, accent * 1.18, 0.45 + 0.45 * h) * (0.72 + 0.35 * diff_c);
    frame_col += vec3(1.0, 0.95, 0.80) * spec_c * 0.45;

    // Combine mosaic field with inlaid cartouche
    vec3 wheel_col = mosaic_col;
    // Brighten outer mosaic crown subtly on picked slice with warm courtyard gold
    wheel_col = mix(wheel_col, wheel_col * 1.18 + accent * 0.18, h * 0.65);
    wheel_col = mix(wheel_col, frame_col, cart_frame * 0.95);
    wheel_col = mix(wheel_col, cart_fill, in_cartouche);
    wheel_col = mix(wheel_col, grout_col * 0.7, cart_grout * 0.55);

    // Braided ceramic divider ribs between slices
    float div_rib = 1.0 - smoothstep(0.006, 0.017, abs(dloc.x));
    float div_grout = 1.0 - smoothstep(0.015, 0.025, abs(dloc.x));
    float braid = 0.5 + 0.5 * sin(r * 58.0);
    vec3 rib_col = mix(bone * 0.86, accent * 1.08, braid * (0.35 + 0.55 * h)) * (0.68 + 0.38 * diff_t);
    wheel_col = mix(wheel_col, grout_col * 0.65, div_grout * 0.72);
    wheel_col = mix(wheel_col, rib_col, div_rib * 0.92);

    // Gilded terracotta + deep cobalt outer arch trim (readable over both black and white desktops)
    float outer_trim = smoothstep(arch_r - 0.036, arch_r - 0.022, r);
    float outer_ink = smoothstep(arch_r - 0.014, arch_r, r);
    vec3 trim_col = mix(accent * 0.92, vec3(1.0, 0.84, 0.45), h * 0.55) * (0.65 + 0.45 * diff_t);
    wheel_col = mix(wheel_col, trim_col, outer_trim * 0.92);
    wheel_col = mix(wheel_col, cobalt * 0.30, outer_ink * 0.85);

    float d_body = max(d_rosette, (collar_r - r) * sc);
    lay(o, wheel_col, cover(d_body) * open_fade);

    // Turquoise glazed jewel cabochon at each ogival arch apex
    float apex_r = 1.125 + pop_full;
    float apex_d = (length(sloc - vec2(0.0, apex_r - 0.052)) - 0.024) * sc;
    if (apex_d < 0.035) {
        vec2 av = (sloc - vec2(0.0, apex_r - 0.052)) / 0.024;
        float az = sqrt(max(0.0, 1.0 - dot(av, av)));
        vec3 an = normalize(vec3(av.x, av.y, max(az, 0.2)));
        float aspec = pow(max(dot(an, half_v), 0.0001), 44.0) * glaze_gloss;
        vec3 jew = mix(turquoise, accent * 1.25, h * 0.55) * (0.65 + 0.55 * max(dot(an, sun_dir), 0.0));
        jew += vec3(0.92, 1.0, 0.98) * aspec * 0.9;
        lay(o, bone * 0.85, cover(apex_d - 0.007 * sc) * open_fade);
        lay(o, jew, cover(apex_d) * open_fade);
    }

    // Inner muqarnas braided ceramic collar (0.395 .. 0.448)
    float d_collar = max((r - (collar_r + 0.005)) * sc, (core_r - r) * sc);
    float star_ring = 0.5 + 0.5 * sin((s.angle / sw) * TAU * 2.0);
    vec3 collar_col = mix(cobalt * 0.65, mix(turquoise, accent, star_ring), 0.48) * (0.72 + 0.38 * diff_c);
    collar_col = mix(collar_col, bone * 0.9, smoothstep(0.432, 0.445, r) * 0.7);
    lay(o, collar_col, cover(d_collar) * open_fade);

    // Sunlit ochre-gold progress arc seated around the fountain rim
    float prog_cov = progress_arc(p, 0.412 * sc, 0.015 * sc);
    vec3 prog_col = mix(accent, bone, 0.25 + 0.15 * sin(t * 2.8)) * 1.15;
    lay(o, prog_col, prog_cov * open_fade);
    o.rgb += accent * prog_cov * 0.22 * open_fade;

    // Central Nasrid courtyard fountain basin (0.0 .. 0.395) - deep cobalt for crisp text_center
    float d_core = (r - core_r) * sc;
    if (d_core < 0.03) {
        // 8-pointed golden Rub el Hizb star border inside the dark fountain medallion
        float d_fstar = zl_octagram(q, 0.265);
        float star_rim = exp(-((d_fstar) * 48.0) * ((d_fstar) * 48.0));
        // Gentle courtyard fountain water shimmer
        float rip = sin(r * 36.0 - t * 2.4 + glaze_var * 3.0) * 0.5 + 0.5;
        vec3 basin_col = cobalt * 0.34 + vec3(0.015, 0.035, 0.075);
        basin_col += turquoise * 0.07 * rip * smoothstep(0.10, 0.36, r);
        basin_col += accent * 0.48 * star_rim;
        // Bone-ivory fountain curb bezel
        float curb = smoothstep(core_r - 0.022, core_r - 0.008, r);
        basin_col = mix(basin_col, mix(bone * 0.82, accent, 0.35), curb * 0.72);
        lay(o, basin_col, cover(d_core) * open_fade);
    }

    return o;
}
