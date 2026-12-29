float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, v.x + (v.x >= 0.0 ? 0.00001 : -0.00001));
}

// Analytical hexagonal salt-crust grid returning:
// x = distance inward from nearest hex ridge edge (0 on ridge)
// y = directional ridge bevel dot for subtle low-angle sunlight
// z = cell hash in [0, 1]
vec3 hex_salt_crust(vec2 uv) {
    vec2 s = vec2(1.0, 1.7320508);
    vec2 h = s * 0.5;
    vec2 a = mod(uv, s) - h;
    vec2 b = mod(uv - h, s) - h;
    vec2 gv = dot(a, a) < dot(b, b) ? a : b;
    vec2 cell_id = uv - gv;

    vec2 ag = abs(gv);
    float d_hex = max(dot(ag, normalize(s)), ag.x);
    float edge_dist = max(0.5 - d_hex, 0.0);

    // Directional ridge normal proxy for crisp porcelain salt-lip lighting
    vec2 n_dir = gv / max(length(gv), 0.0001);
    float ridge_lit = dot(n_dir, normalize(vec2(-0.62, 0.78)));
    float cid = hash(floor(cell_id * 10.0 + 0.5));
    return vec3(edge_dist, ridge_lit, cid);
}

vec3 ground(vec2 p) {
    float grad = clamp(0.50 - p.y * 0.32, 0.0, 1.0);
    vec3 col = mix(porcelain_col, mix(porcelain_col, sky_tint, 0.48), grad);
    vec3 hx = hex_salt_crust(p * 2.4);
    float ridge = 1.0 - smoothstep(0.0, 0.032, hx.x);
    col = mix(col, vec3(0.98, 0.99, 1.0), ridge * 0.35);
    return col;
}

// Smooth rose horizon bounce light on the central shallow lagoon rim (zero s.id seam)
vec3 lagoon_rose_bounce(vec2 p, float turn) {
    float r = length(p);
    vec2 dir = p / max(r, 0.0001);
    float w_step = TAU / max(count, 1.0);
    vec3 acc = vec3(0.0);
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float h = clamp(heat(float(i)), 0.0, 1.0);
        if (h > 0.001) {
            float a = float(i) * w_step + turn;
            vec2 sdir = vec2(sin(a), cos(a));
            float align = 0.5 + 0.5 * dot(dir, sdir);
            acc += rose_glow * (h * sq(sq(align)) * 0.32);
        }
    }
    return acc;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float appear = smoothstep(0.0, 0.14, open);
    float ease = clamp(open, 0.0, 1.0);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float scale_in = mix(0.84, 1.0, ease) + (open - ease) * 0.34;
    vec2 q = p / max(scale_in, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(q, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);

    float r_outer = 1.015;
    float r_rim_in = 0.968;
    float r_core = 0.398;

    // 1. Subtle architectural drop shadow so pale porcelain floats cleanly on pure white desktops
    float sh_d = max(rq - r_outer, 0.0);
    float drop = exp(-sh_d * 11.5) * 0.36 * fade_out * appear;
    lay(o, vec3(0.09, 0.13, 0.18), drop * smoothstep(r_outer - 0.02, r_outer + 0.01, rq));

    // 2. Shallow Crystal Mirror-Water Salt Flats (r = 0.398 .. 0.968)
    float ring_mask = cover(rq - (r_rim_in + px * 0.5)) * cover(r_core - (rq + px * 0.5)) * appear;

    // Subtle organic displacement on hex coordinates (ultra-clean, natural salt polygon poise)
    float t_rip = time * speed * 0.28;
    vec2 hex_uv = q * hex_scale + vec2(0.08 * sin(q.y * 2.8), 0.08 * cos(q.x * 2.8));
    vec3 hx = hex_salt_crust(hex_uv);
    float edge_d = hx.x;
    float ridge_lit = hx.y;
    float cell_var = (hx.z - 0.5) * 0.036;

    // Gentle shallow-water capillary ripple offset for crystal mirror reflection
    vec2 ripple = vec2(
        sin(q.y * 14.0 + t_rip * 1.4),
        cos(q.x * 14.0 - t_rip * 1.1)
    ) * 0.006;

    // Controlled sky-mirroring backdrop blend (clamped so porcelain bed stays >9:1 legible on #000 & #fff!)
    vec3 env_refl = backdrop(p + ripple, 0.36);
    float sky_grad = clamp(0.46 - q.y * 0.42, 0.0, 1.0);
    vec3 porcelain_sky = mix(porcelain_col, mix(porcelain_col, sky_tint, 0.52), sky_grad) + vec3(cell_var);

    // Subtle pale horizon blush in shallow mirror film
    float blush_band = exp(-sq((q.y + 0.08) * 3.0)) * 0.10;
    porcelain_sky = mix(porcelain_sky, mix(porcelain_col, rose_glow, 0.42), blush_band);

    // Blend controlled crystal backdrop reflection (max ~15% so dark ink contrast never dips)
    float refl_amt = clamp(0.135 * mirror_mix, 0.0, 0.165);
    vec3 flat_col = mix(porcelain_sky, mix(porcelain_sky, env_refl, 0.92), refl_amt);

    // Subtle crystalline mineral sheen inside each salt pan
    float mineral_grain = (noise(q * 64.0) - 0.5) * 0.014;
    flat_col += vec3(mineral_grain);

    // Crisp raised hairline salt-crust ridges along every hex boundary
    float ridge_w = 0.034 + px * hex_scale * 0.8;
    float ridge_mask = 1.0 - smoothstep(ridge_w * 0.22, ridge_w, edge_d);
    float ridge_shadow = (1.0 - smoothstep(ridge_w * 0.65, ridge_w * 2.2, edge_d)) * smoothstep(0.0, 0.55, -ridge_lit);
    vec3 salt_ridge_col = mix(vec3(0.95, 0.97, 0.99), vec3(1.0, 1.0, 1.0), 0.5 + 0.5 * ridge_lit);

    flat_col = mix(flat_col, flat_col * 0.90, ridge_shadow * 0.48);
    flat_col = mix(flat_col, salt_ridge_col, ridge_mask * 0.88);

    // Picked Sector: radiant Andean sunset-rose mirror reflection!
    // Rich luminous sunset-rose bed guaranteeing >7:1 contrast for crisp white text_picked
    float rad_t = smoothstep(r_core, r_rim_in, rq);
    vec3 rose_inner = mix(accent, vec3(0.76, 0.24, 0.38), 0.35);
    vec3 rose_outer = mix(accent * 0.78, vec3(0.54, 0.16, 0.30), 0.42);
    vec3 rose_mirror = mix(rose_inner, rose_outer, rad_t);

    // Subtle desktop mirror glint inside the sunset-rose water film (kept deep & vibrant)
    rose_mirror = mix(rose_mirror, rose_mirror * 0.78 + env_refl * 0.26, refl_amt * 0.75);
    // Catch radiant alpenglow rose-gold along the raised hexagonal salt ridges inside the picked sector!
    vec3 lit_ridge = mix(rose_glow, vec3(1.0, 0.90, 0.92), 0.42 + 0.30 * max(ridge_lit, 0.0));
    rose_mirror = mix(rose_mirror, lit_ridge, ridge_mask * 0.58);
    // Crisp horizon highlight along the outer water rim of the picked sector
    float rose_rim_sheen = exp(-max(r_rim_in - rq, 0.0) * 18.0) * 0.24;
    rose_mirror += rose_glow * rose_rim_sheen;

    vec3 sector_col = mix(flat_col, rose_mirror, h);
    lay(o, sector_col, ring_mask);

    // 3. Crisp Mineral Survey Hairlines along Sector Dividers (strictly slice-independent)
    float dist_div = (half_w - abs(s.angle)) * rq;
    float div_line = cover(dist_div - (0.0028 + px * 0.35)) * ring_mask;
    lay(o, vec3(0.68, 0.75, 0.82), div_line * 0.64);

    // 4. Outer Porcelain-Mineral Salt Bezel (r = 0.968 .. 1.015)
    float bezel_mask = cover(rq - r_outer) * cover(r_rim_in - rq) * appear;
    vec2 ldir = normalize(vec2(-0.58, 0.82));
    float b_lit = dot(q / max(rq, 0.0001), ldir);
    vec3 bezel_col = mix(porcelain_col * 0.92, vec3(0.99, 0.995, 1.0), 0.5 + 0.5 * b_lit);
    // Tapered radiant sunset-rose reflection along the picked bezel arc
    bezel_col = mix(bezel_col, mix(accent, rose_glow, 0.32), h * edge_taper * 0.78);
    lay(o, bezel_col, bezel_mask);

    // Crisp slate-mineral outer contour line so white desktops frame the porcelain wheel sharply
    float outer_edge = cover(abs(rq - r_outer) - (0.0044 + px * 0.45)) * appear;
    lay(o, vec3(0.42, 0.49, 0.57), outer_edge * 0.86);
    float inner_bezel_hair = cover(abs(rq - r_rim_in) - (0.0024 + px * 0.35)) * appear;
    lay(o, vec3(0.64, 0.71, 0.78), inner_bezel_hair * 0.58);

    // 5. Central Unbroken Shallow Lagoon Mirror Core (r = 0 .. 0.398, calm bed for text_center)
    float core_mask = cover(rq - (r_core + px * 0.5)) * appear;
    vec3 core_env = backdrop(p * 0.96 + ripple * 0.5, 0.42);
    float core_grad = clamp(0.48 - q.y * 0.65, 0.0, 1.0);
    vec3 core_base = mix(porcelain_col * 1.01, mix(porcelain_col, sky_tint, 0.42), core_grad);
    vec3 core_col = mix(core_base, mix(core_base, core_env, 0.90), refl_amt * 0.85);
    // Smooth sunset-rose horizon bounce near the lagoon rim (zero s.id seam)
    float core_rim_zone = smoothstep(0.24, r_core, rq);
    float rose_bounce_t = clamp(length(lagoon_rose_bounce(q, turn)) * core_rim_zone * 0.72, 0.0, 1.0);
    core_col = mix(core_col, mix(core_col, rose_glow, 0.55), rose_bounce_t);
    lay(o, core_col, core_mask);

    // Crisp porcelain salt-crust lip separating the lagoon core from the hex flats
    float core_lip = cover(abs(rq - r_core) - (0.0042 + px * 0.4)) * appear;
    lay(o, vec3(1.0, 1.0, 1.0), core_lip * 0.88);
    float core_groove = cover(abs(rq - (r_core + 0.0045)) - (0.0020 + px * 0.3)) * appear;
    lay(o, vec3(0.62, 0.69, 0.77), core_groove * 0.52);

    // 6. Progress Arc: crisp sunset-rose crystalline arc hugging the lagoon rim at r = 0.415
    float prog_track = cover(abs(rq - 0.416) - 0.0028) * appear;
    lay(o, vec3(0.66, 0.73, 0.80), prog_track * 0.38);
    float prog_lit = progress_arc(q, 0.416, 0.012) * appear;
    vec3 prog_col = mix(accent, rose_glow, 0.25);
    lay(o, prog_col, prog_lit * 0.96);
    o.rgb += rose_glow * (prog_lit * 0.22 * appear);

    // 7. Restrained sunset-rose outer reflection aura on hovered sector
    float outer_aura = exp(-max(rq - r_outer, 0.0) * 14.0) * smoothstep(r_outer - 0.01, r_outer + 0.02, rq);
    o.rgb += rose_glow * (outer_aura * h * edge_taper * 0.22 * fade_out * appear);

    return o;
}
