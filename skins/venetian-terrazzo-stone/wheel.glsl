const float OPEN_TURN = 0.4363;

float sq(float x) {
    return x * x;
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

vec2 hash22(vec2 p) {
    float h1 = hash(p + vec2(1.13, 7.31));
    float h2 = hash(p * 1.37 + vec2(19.41, 3.77));
    return vec2(h1, h2);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 plaster = vec3(0.110, 0.102, 0.094);
    float cloud = (fbm(p * 2.2) - 0.5) * 0.032;
    float spot = (1.0 - smoothstep(0.0, 1.85, length(p - vec2(-0.35, 0.45)))) * 0.045;
    vec3 col = plaster + vec3(cloud) + vec3(0.045, 0.040, 0.034) * spot;
    return clamp(col, 0.0, 1.0);
}

// Irregular 5-sided angular honed marble/stone shard SDF in local chip space
float chip_polygon_sdf(vec2 q, float seed, float rad) {
    float d = -10.0;
    // 5 crisp angular facets with slight deterministic asymmetry
    float a0 = 0.0 + (hash(vec2(seed, 1.1)) - 0.5) * 0.34;
    float a1 = 1.2566 + (hash(vec2(seed, 2.2)) - 0.5) * 0.34;
    float a2 = 2.5133 + (hash(vec2(seed, 3.3)) - 0.5) * 0.34;
    float a3 = 3.7699 + (hash(vec2(seed, 4.4)) - 0.5) * 0.34;
    float a4 = 5.0265 + (hash(vec2(seed, 5.5)) - 0.5) * 0.34;

    float r0 = rad * (0.76 + 0.38 * hash(vec2(seed, 6.1)));
    float r1 = rad * (0.74 + 0.42 * hash(vec2(seed, 7.2)));
    float r2 = rad * (0.72 + 0.40 * hash(vec2(seed, 8.3)));
    float r3 = rad * (0.78 + 0.36 * hash(vec2(seed, 9.4)));
    float r4 = rad * (0.72 + 0.42 * hash(vec2(seed, 10.5)));

    d = max(d, dot(q, vec2(cos(a0), sin(a0))) - r0);
    d = max(d, dot(q, vec2(cos(a1), sin(a1))) - r1);
    d = max(d, dot(q, vec2(cos(a2), sin(a2))) - r2);
    d = max(d, dot(q, vec2(cos(a3), sin(a3))) - r3);
    d = max(d, dot(q, vec2(cos(a4), sin(a4))) - r4);
    return d;
}

// Sparingly speckled uncluttered terrazzo chips across a continuous world grid
void eval_terrazzo_chips(
    vec2 p,
    float density,
    out float chip_d,
    out float chip_kind,
    out float chip_var
) {
    float grid_scale = 6.2;
    vec2 gp = p * grid_scale;
    vec2 base_cell = floor(gp);
    float spawn_cut = clamp(0.46 * density, 0.08, 0.72);

    chip_d = 1.0;
    chip_kind = 0.0;
    chip_var = 0.5;

    for (int i = 0; i < 9; i++) {
        int ix = i - 3 * (i / 3) - 1;
        int iy = (i / 3) - 1;
        vec2 cell = base_cell + vec2(float(ix), float(iy));
        vec2 jitter = hash22(cell);
        vec2 center = cell + vec2(0.18, 0.18) + jitter * 0.64;

        // Evaluate label-ring sparsity/size at the chip center so chips are never clipped mid-polygon
        float cell_band = exp(-sq((length(center / grid_scale) - 0.690) / 0.105));
        float h_spawn = hash(cell + vec2(3.17, 11.43));
        float local_cut = spawn_cut * mix(1.0, 0.68, cell_band);
        if (h_spawn > local_cut) {
            continue;
        }

        float seed = hash(cell + vec2(27.1, 41.7)) * 97.3;
        float ang = hash(cell + vec2(5.9, 17.3)) * TAU;

        // Crisp angular chip scale: modestly sized so the honed cement breathes cleanly
        float size_rand = hash(cell + vec2(9.1, 2.7));
        float rad = mix(0.115, 0.235, sq(size_rand)) * mix(1.0, 0.72, cell_band);
        vec2 local_q = rot2(gp - center, ang);
        // Slight elongation on some marble splinters
        float stretch = mix(0.74, 1.28, hash(cell + vec2(14.2, 8.8)));
        local_q.x *= stretch;

        float d_local = chip_polygon_sdf(local_q, seed, rad) / grid_scale;
        if (d_local < chip_d) {
            chip_d = d_local;
            chip_kind = hash(cell + vec2(53.7, 19.1));
            chip_var = hash(cell + vec2(71.3, 29.4));
        }
    }
}

// Brushed Venetian brass specular shading (symmetric and continuous)
vec3 shade_brass(vec2 p, vec2 n_dir, vec2 light_dir, float sheen_amt) {
    float aniso = sin(dot(p, vec2(14.0, -9.0)) + time * speed * 0.35) * 0.5 + 0.5;
    float brush = (noise(vec2(p.x * 85.0, p.y * 18.0)) - 0.5) * 0.08;
    float lit = dot(n_dir, light_dir);
    vec3 dark_br = brass_col * 0.62;
    vec3 mid_br = brass_col * (0.98 + 0.18 * lit + brush);
    vec3 hi_br = mix(brass_col, vec3(1.0, 0.96, 0.84), 0.58);
    vec3 col = mix(dark_br, mid_br, smoothstep(-0.85, 0.45, lit));
    col = mix(col, hi_br, pow(max(lit * 0.65 + aniso * 0.35, 0.0), 3.0) * 0.55 * sheen_amt);
    return clamp(col, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r_raw = length(p);
    if (r_raw > 1.68) {
        return vec4(0.0);
    }

    float appear = smoothstep(0.0, 0.14, open);
    if (appear <= 0.0001) {
        return vec4(0.0);
    }

    float aa = max(1.25 / max(radius, 1.0), 0.0020);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r_raw);
    float sc = mix(0.89, 1.0, clamp(open, 0.0, 1.0)) + max(open - 1.0, 0.0) * 0.14;
    vec2 q = p / max(sc, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u_slice = abs(s.angle) / half_w;
    float edge_taper = smoothstep(0.0, 0.10, 1.0 - u_slice);
    float div_arc = abs(half_w - abs(s.angle)) * rq;

    vec2 light_dir = normalize(vec2(-0.68, 0.73));
    if (mouse_on > 0.01) {
        light_dir = normalize(light_dir + clamp(mouse, vec2(-1.0), vec2(1.0)) * 0.18 * mouse_on);
    }
    float sheen_on = brass_sheen ? 1.0 : 0.25;

    vec4 o = vec4(0.0);

    // 1. Crisp architectural drop shadow beneath the stone slab
    float d_sh = length(q - vec2(0.020, -0.030)) - 1.022;
    float sh_a = (1.0 - smoothstep(-0.02, 0.22, d_sh)) * 0.44 * appear * fade_out;
    lay(o, vec3(0.04, 0.035, 0.030), sh_a);

    // 2. Brushed-brass architectural perimeter trim (0.990..1.020)
    float d_outer = rq - 1.020;
    float a_outer = cover(d_outer) * appear;
    if (a_outer > 0.0001) {
        vec2 n_r = q / max(rq, 0.0001);
        vec3 trim_col = shade_brass(q, n_r, light_dir, sheen_on);
        lay(o, trim_col, a_outer);
    }

    // 3. Honed warm-cream Venetian terrazzo stone slab (0.405..0.992)
    float d_slab = rq - 0.992;
    float a_slab = cover(d_slab) * appear;
    if (a_slab > 0.0001 && rq > 0.390) {
        // Subtle honed Portland cement mineral finish (single low-amp fbm, uncluttered)
        float mineral = (fbm(q * 3.8) - 0.5) * 0.048;
        float fine_pore = (noise(q * 88.0) - 0.5) * 0.014;
        vec2 n_r = q / max(rq, 0.0001);
        float bevel_lip = smoothstep(0.968, 0.992, rq);
        float slab_lit = dot(n_r, light_dir);

        vec3 base_stone = cement_col + vec3(mineral + fine_pore);
        base_stone += vec3(0.042, 0.038, 0.032) * bevel_lip * (0.3 + 0.7 * max(slab_lit, 0.0));
        base_stone -= vec3(0.035) * bevel_lip * max(-slab_lit, 0.0);

        // Bold matte Venetian terracotta picked slab (cleanly tapered inside brass strips)
        float pick = s.heat * edge_taper;
        vec3 terra_stone = accent * (0.96 + mineral * 1.4 + fine_pore * 1.2);
        terra_stone += vec3(0.055, 0.032, 0.022) * (0.35 + 0.45 * max(slab_lit, 0.0)) * bevel_lip;

        // Evaluate uncluttered angular marble/terracotta/sage terrazzo chips
        float chip_d = 1.0;
        float chip_kind = 0.0;
        float chip_var = 0.5;
        eval_terrazzo_chips(q, chip_density, chip_d, chip_kind, chip_var);
        float chip_mask = cover(chip_d);

        // Soften chip contrast subtly inside the label bed on cream base for crisp legibility
        float label_band = exp(-sq((rq - 0.690) / 0.100));

        // Curated Venetian aggregate palette on cream cement
        vec3 chip_cream_col = vec3(0.92, 0.90, 0.85);
        if (chip_kind < 0.28) {
            // Venetian terracotta shard
            chip_cream_col = mix(accent * 1.18, vec3(0.76, 0.36, 0.24), 0.35);
        } else if (chip_kind < 0.54) {
            // Tuscan sage serpentine marble
            chip_cream_col = mix(sage_col, sage_col * 1.18, chip_var);
        } else if (chip_kind < 0.74) {
            // Warm Siena ochre marble
            chip_cream_col = mix(vec3(0.78, 0.62, 0.38), brass_col, 0.45);
        } else if (chip_kind < 0.90) {
            // Dove-grey Bardiglio marble
            chip_cream_col = vec3(0.56, 0.54, 0.50) * (0.90 + 0.20 * chip_var);
        } else {
            // Pale Carrara white marble
            chip_cream_col = vec3(0.95, 0.93, 0.89);
        }
        // Subtle mineral veining inside each honed chip
        chip_cream_col *= (0.94 + 0.12 * noise(q * 34.0 + vec2(chip_var * 9.0, 2.0)));
        // Blend slightly softer in the label band so dark text stays > 8:1 everywhere
        vec3 cream_chip_final = mix(chip_cream_col, mix(chip_cream_col, cement_col, 0.45), label_band * 0.65);

        // On the bold matte terracotta picked slab, aggregate shifts to subtle warm travertine & clay tones
        // kept controlled in luminance so ivory picked text remains > 6.5:1!
        vec3 chip_terra_col = mix(accent * 0.72, vec3(0.78, 0.58, 0.44), 0.42 + 0.25 * chip_var);
        if (chip_kind > 0.68) {
            chip_terra_col = mix(accent * 0.78, sage_col * 0.68, 0.55);
        } else if (chip_kind < 0.28) {
            chip_terra_col = accent * 0.74;
        }
        vec3 terra_chip_final = mix(chip_terra_col, mix(chip_terra_col, accent * 0.92, 0.55), label_band * 0.70);

        vec3 unpicked_surface = mix(base_stone, cream_chip_final, chip_mask * 0.92);
        vec3 picked_surface = mix(terra_stone, terra_chip_final, chip_mask * 0.84);

        vec3 slab_col = mix(unpicked_surface, picked_surface, pick);

        // Subtle honed shadow along the brass core ring & outer perimeter
        float inner_ao = (1.0 - smoothstep(0.408, 0.446, rq)) * 0.09;
        float outer_ao = smoothstep(0.962, 0.992, rq) * 0.07;
        slab_col *= (1.0 - inner_ao - outer_ao);

        lay(o, clamp(slab_col, 0.0, 1.0), a_slab);
    }

    // 4. Razor-crisp thin inlaid brushed-brass divider strips (symmetric, slice-independent)
    float in_slab = smoothstep(0.402, 0.412, rq) * (1.0 - smoothstep(0.985, 0.998, rq));
    float d_strip = div_arc - 0.0068;
    float a_strip = cover(d_strip) * in_slab * appear;
    if (a_strip > 0.0001) {
        vec2 n_r = q / max(rq, 0.0001);
        vec3 br_col = shade_brass(q, n_r, light_dir, sheen_on);
        // Subtle metallic bevel peak along strip spine
        float spine = 1.0 - clamp(div_arc / 0.007, 0.0, 1.0);
        br_col += vec3(0.08, 0.07, 0.04) * spine * sheen_on;
        lay(o, clamp(br_col, 0.0, 1.0), a_strip);
    }

    // 5. Inlaid brushed-brass central collar ring (0.396..0.416)
    float d_collar = abs(rq - 0.406) - 0.010;
    float a_collar = cover(d_collar) * appear;
    if (a_collar > 0.0001) {
        vec2 n_r = q / max(rq, 0.0001);
        vec3 col_br = shade_brass(q, n_r, light_dir, sheen_on);
        lay(o, col_br, a_collar);
    }

    // 6. Honed dark Pietra Serena Venetian slate center core (0.0..0.396, 100% opaque)
    float d_core = rq - 0.396;
    float a_core = cover(d_core) * appear;
    if (a_core > 0.0001) {
        float slate_n = (noise(q * 22.0) - 0.5) * 0.028 + (noise(q * 64.0) - 0.5) * 0.012;
        vec2 n_r = q / max(rq, 0.0001);
        float c_lit = dot(n_r, light_dir);
        vec3 slate = vec3(0.160, 0.148, 0.136) * (0.92 + 0.16 * (1.0 - rq * 1.4)) + vec3(slate_n);
        slate += vec3(0.045, 0.040, 0.034) * smoothstep(0.350, 0.396, rq) * max(c_lit, 0.0);

        // Delicate inlaid hairline brass architectural ring framing center text
        float fine_ring = cover(abs(rq - 0.336) - 0.0024) * 0.62;
        slate = mix(slate, brass_col * 0.92, fine_ring);

        lay(o, clamp(slate, 0.0, 1.0), a_core);
    }

    // 7. Progress arc inlaid seamlessly along the brushed-brass collar ring
    float prog = progress_arc(q, 0.406, 0.016) * appear;
    if (prog > 0.0001) {
        vec3 prog_col = mix(brass_col, vec3(1.0, 0.95, 0.80), 0.48);
        lay(o, prog_col, prog * 0.96);
        o.rgb += brass_col * prog * 0.14 * fade_out;
    }

    // Subtle warm terracotta outer rim accent glow on hover (strictly tapered at dividers)
    float rim_pick = smoothstep(0.996, 1.016, rq) * (1.0 - smoothstep(1.018, 1.075, rq));
    o.rgb += accent * rim_pick * s.heat * edge_taper * 0.24 * appear * fade_out;

    return o;
}
