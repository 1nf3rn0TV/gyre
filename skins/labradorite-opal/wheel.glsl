float sq(float x) {
    return x * x;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 slate = vec3(0.047, 0.059, 0.078);
    vec3 shadow = vec3(0.022, 0.028, 0.038);
    vec3 col = mix(slate, shadow, smoothstep(0.18, 1.55, r));

    // Cleft metamorphic slate grain with faint mica sheen
    float g = fbm(p * vec2(2.6, 5.4) + vec2(0.8, -1.5));
    col += vec3(0.024, 0.032, 0.044) * smoothstep(0.42, 0.76, g) * (1.0 - smoothstep(0.55, 1.65, r));
    return col;
}

vec3 opal_voronoi_fire(vec2 q, vec2 light_tilt, vec3 peacock, vec3 emerald, vec3 fire_col) {
    // Crisp 3x3 Voronoi silica-sphere cell clusters for Australian Black Opal fire flecks
    vec2 cell = floor(q);
    vec2 frac_p = fract(q);
    float best_d = 8.0;
    vec2 best_id = vec2(0.0);

    for (int ix = 0; ix < 3; ix++) {
        for (int iy = 0; iy < 3; iy++) {
            vec2 off = vec2(float(ix - 1), float(iy - 1));
            vec2 cid = cell + off;
            vec2 rnd = vec2(hash(cid + vec2(1.3, 5.7)), hash(cid + vec2(9.2, 2.8)));
            vec2 diff = off + 0.15 + 0.70 * rnd - frac_p;
            float d2 = dot(diff, diff);
            if (d2 < best_d) {
                best_d = d2;
                best_id = cid;
            }
        }
    }

    float h1 = hash(best_id + vec2(4.1, 7.3));
    float h2 = hash(best_id + vec2(11.7, 3.1));
    // Each polygonal silica domain flashes at its own narrow Bragg viewing angle
    vec2 domain_dir = normalize(vec2(cos(h1 * TAU), sin(h1 * TAU)));
    float align = dot(domain_dir, light_tilt);
    float flash = pow(max(align, 0.0), 6.0) * smoothstep(0.52, 0.92, h2);
    float cell_edge = 1.0 - smoothstep(0.16, 0.42, best_d);

    // Spectral black opal fire: peacock-blue, emerald-green, fiery-orange
    vec3 fcol = mix(peacock, emerald, smoothstep(0.20, 0.55, h1));
    fcol = mix(fcol, fire_col * 1.25, smoothstep(0.62, 0.88, h1));
    return fcol * flash * cell_edge;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.0001) {
        return o;
    }

    float pop = max(open, 0.001);
    float open_glow = clamp(open, 0.0, 1.0);
    float r_u = r / pop;
    float px = 1.0 / max(radius, 1.0);
    float outer_fade = 1.0 - smoothstep(1.38, 1.65, r);

    // Slice field matching [wheel].open_turn = 0.48 and twist = 0.0
    Slice s = slice_at(p, (1.0 - open) * 0.48);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(s.angle / half_w, -1.0, 1.0);
    float abs_u = abs(u);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float arch_env = max(cos(u * 1.5707963), 0.0);

    vec2 rad_dir = p / max(r, 0.0001);
    vec2 tan_dir = vec2(rad_dir.y, -rad_dir.x);

    float turn = (1.0 - open) * 0.48;
    float ct = cos(turn);
    float st = sin(turn);
    vec2 p_rot = vec2(ct * p.x + st * p.y, -st * p.x + ct * p.y) / pop;

    // Shared FBM calls (strictly <= 5 total including ground)
    float f_stone = fbm(p_rot * 4.4 + vec2(2.1, -1.3));
    float f_slate = fbm(p_rot * vec2(6.5, 11.0) + vec2(-3.2, 1.9));
    float f_vein = fbm(p_rot * 8.2 + vec2(f_stone * 1.2, -f_stone * 0.9));

    // Artisan Bezel-Set Cabochon Silhouette:
    // Hammered bezel prong claws grip symmetrically at every divider (abs_u -> 1.0),
    // while domed scalloped cabochon lobes swell cleanly between prongs on hover!
    float prong_lug = 0.072 * pow(max(smoothstep(0.74, 1.0, abs_u), 0.0), 1.5);
    float lobe_arch = 0.026 * arch_env;
    float bezel_outer_r = 1.025 + lobe_arch + prong_lug + 0.056 * h_pop * arch_env;
    float gem_outer_r = 0.935 + 0.022 * arch_env + 0.052 * h_pop * arch_env;
    float inner_r = 0.398;
    float d_outer = r_u - bezel_outer_r;

    // Soft velvet-slate jewel drop shadow
    float shad = (1.0 - smoothstep(-0.04, 0.24, d_outer)) * outer_fade * vis;
    lay(o, vec3(0.010, 0.014, 0.020), shad * (desktop ? 0.68 : 0.48));

    // Spectral peacock & opal-fire aura around hovered cabochon lobe
    if (h_pop > 0.01) {
        float aura = exp(-max(d_outer, 0.0) * 13.5) * h_pop * arch_env * outer_fade * open_glow;
        vec3 aura_c = mix(schiller_col, opal_fire, 0.32 + 0.25 * sin(u * 3.14159 + time * speed));
        o.rgb += aura_c * aura * 0.40;
    }

    // Mouse-driven optical angle for labradorescence & black opal fire
    vec2 lamp = mix(vec2(-0.52, 0.68), mouse, 0.88 * mouse_on);
    vec2 light_xy = lamp - p;
    vec2 light_tilt = normalize(light_xy + vec2(0.001, 0.001));
    vec3 ldir = normalize(vec3(light_xy, 0.88));
    vec3 vdir = normalize(vec3((mouse - p) * (0.72 * mouse_on), 1.0));
    vec3 hdir = normalize(ldir + vdir);

    // 1. Bezel Setting + Domed Labradorite & Black Opal Cabochon Ring
    float d_ring = max(d_outer, inner_r - r_u);
    float ring_cov = cover(d_ring) * vis;
    if (ring_cov > 0.0001) {
        float label_zone = 1.0 - smoothstep(0.10, 0.22, abs(r_u - 0.68));
        float gem_span = max(gem_outer_r - inner_r, 0.01);
        float rn = clamp((r_u - inner_r) / gem_span, 0.0, 1.0);

        // Smooth convex cabochon dome normal + subtle internal plagioclase twin planes
        float dome_r = (rn - 0.50) * 1.15;
        float dome_u = u * 0.48;
        vec3 gem_nrm = normalize(vec3(rad_dir * dome_r + tan_dir * dome_u, 0.86));

        float ndl = clamp(dot(gem_nrm, ldir), 0.0, 1.0);
        float ndv = clamp(dot(gem_nrm, vdir), 0.0, 1.0);
        float cab_spec = pow(max(dot(gem_nrm, hdir), 0.0), 58.0);
        float cab_gloss = pow(max(dot(gem_nrm, hdir), 0.0), 14.0);
        float fres = pow(max(1.0 - ndv, 0.0), 2.4);

        // Subtle curved glass environment sheen from backdrop
        vec3 env_sheen = backdrop(p + gem_nrm.xy * 0.08, 0.06);

        // --- Labradorite Plagioclase Lamellar Schiller (mouse-shifting peacock-blue -> emerald -> gold-orange!) ---
        vec2 twin_vec = normalize(vec2(0.82, 0.57));
        float lamella = sin(dot(p_rot, twin_vec) * 28.0 + f_stone * 6.5);
        float bragg_dot = dot(normalize(gem_nrm.xy + twin_vec * 0.35), light_tilt);
        float drift = 0.08 * sin(time * 0.65 * speed + f_stone * 4.0);
        float schiller_wave = clamp(0.50 + 0.50 * bragg_dot + (f_stone - 0.5) * 0.55 + drift, 0.0, 1.0);
        float schiller_band = pow(max(sin(schiller_wave * 3.14159265), 0.0), 2.1) * (0.58 + 0.42 * smoothstep(-0.3, 0.7, lamella));

        vec3 emerald = mix(accent, vec3(0.02, 0.88, 0.52), 0.55);
        vec3 schiller_hue = mix(vec3(0.08, 0.32, 0.96), schiller_col, smoothstep(0.15, 0.48, schiller_wave));
        schiller_hue = mix(schiller_hue, emerald, smoothstep(0.45, 0.76, schiller_wave));
        schiller_hue = mix(schiller_hue, opal_fire * 1.18, smoothstep(0.76, 0.96, schiller_wave));

        // --- Black Opal Voronoi Spectral Fire Flecks ---
        vec3 opal_spark = vec3(0.0);
        if (opal_flecks) {
            opal_spark = opal_voronoi_fire(p_rot * 13.5 + vec2(0.4, -0.7), light_tilt, schiller_col, emerald, opal_fire);
            opal_spark += opal_voronoi_fire(p_rot * 21.0 + vec2(-2.3, 4.1), normalize(light_tilt + vec2(0.35, -0.25)), accent, opal_fire, vec3(1.0, 0.84, 0.22)) * 0.65;
        }

        // Fine feldspar cleavage micro-fracture veins
        float cleavage = (1.0 - smoothstep(0.0, 0.032, abs(f_vein - 0.50))) * 0.32;
        float fp = clamp(flash_power, 0.0, 2.0);

        // Unpicked cabochon: smoky charcoal-indigo stone flashing electric peacock-blue, emerald & fire
        vec3 stone_body = mix(vec3(0.045, 0.058, 0.082), vec3(0.095, 0.120, 0.160), ndl * 0.65 + 0.25 * f_stone);
        stone_body = mix(stone_body, env_sheen * 0.35, fres * 0.18);
        vec3 unpicked_gem = stone_body;
        unpicked_gem += schiller_hue * schiller_band * 0.62 * fp * (1.0 - 0.56 * label_zone);
        unpicked_gem += opal_spark * 0.95 * fp * (1.0 - 0.54 * label_zone);
        unpicked_gem += mix(schiller_col, vec3(0.85, 0.95, 1.0), 0.55) * cleavage * (1.0 - 0.5 * label_zone);
        unpicked_gem += vec3(0.82, 0.94, 1.0) * cab_spec * 0.72 * (1.0 - 0.55 * label_zone);
        unpicked_gem += schiller_hue * cab_gloss * 0.16 * fp * (1.0 - 0.60 * label_zone);
        // Lock deep smoky contrast behind #f4f9ff label text
        unpicked_gem = mix(unpicked_gem, min(unpicked_gem, vec3(0.11, 0.16, 0.22)), label_zone * 0.65);

        // Picked cabochon: blazing backlit opal-peacock-champagne fire cabochon!
        vec3 lit_opal = mix(vec3(0.76, 0.96, 0.95), mix(schiller_hue * 1.15, vec3(1.0, 0.90, 0.72), 0.52), 0.50 + 0.35 * schiller_band);
        vec3 picked_gem = mix(lit_opal * 0.88, lit_opal * 1.08, 0.45 + 0.55 * ndl);
        picked_gem += opal_spark * 0.45 * fp * (1.0 - 0.45 * label_zone);
        picked_gem += vec3(0.28, 0.30, 0.32) * cab_spec * 0.65;

        vec3 col = mix(unpicked_gem, picked_gem, h);

        // Delicate blackened-silver bezel wire dividing each cabochon sector (seamless across divider)
        float div_d = (half_w - abs(s.angle)) * r_u;
        float wire_w = 0.015;
        float wire_cov = 1.0 - smoothstep(wire_w * 0.55, wire_w, div_d);
        float wire_hi = 1.0 - smoothstep(0.0, wire_w * 0.55, div_d);
        vec3 wire_col = mix(slate_col * 0.75, vec3(0.66, 0.72, 0.78), wire_hi * (0.60 + 0.35 * ndl));
        col = mix(col, wire_col, wire_cov * 0.94);

        // --- Outer Hammered Charcoal Slate Bezel Frame & Prong Claws ---
        float in_bezel = smoothstep(gem_outer_r - 0.014, gem_outer_r + 0.008, r_u);
        float bezel_seat = 1.0 - smoothstep(0.0, 0.016, abs(r_u - gem_outer_r));
        if (in_bezel > 0.001) {
            vec3 sl_nrm = normalize(vec3(rad_dir * 0.45 + tan_dir * ((f_slate - 0.5) * 0.65), 0.88));
            float sl_ndl = clamp(dot(sl_nrm, ldir), 0.0, 1.0);
            float sl_spec = pow(max(dot(sl_nrm, hdir), 0.0), 26.0);

            vec3 bezel_col = mix(slate_col * 0.55, slate_col * 1.32, sl_ndl);
            bezel_col *= (0.86 + 0.28 * f_slate);
            // Burnished silver-slate sheen on the raised prong claws clutching the stone
            float on_prong = smoothstep(0.76, 0.96, abs_u);
            bezel_col = mix(bezel_col, mix(slate_col * 1.45, vec3(0.70, 0.76, 0.82), 0.42), on_prong * (0.45 + 0.45 * sl_ndl));
            bezel_col += vec3(0.38, 0.44, 0.52) * sl_spec * (0.45 + 0.55 * on_prong);
            bezel_col = mix(bezel_col, mix(bezel_col, accent * 0.92, 0.25), h * arch_env);

            col = mix(col, bezel_col, in_bezel * 0.99);
        }
        // Bright burnished inner bezel seat ring kissing the cabochon edge
        col = mix(col, mix(vec3(0.62, 0.70, 0.78), accent, 0.35 + 0.40 * h * arch_env), bezel_seat * 0.88);

        lay(o, col, ring_cov * 0.99);

        // Additive fire-opal & cabochon specular flash on hovered stone
        if (h > 0.01) {
            float fire_glow = (cab_spec * 0.65 + length(opal_spark) * 0.48) * (1.0 - in_bezel) * h * ring_cov * outer_fade * open_glow;
            o.rgb += mix(schiller_hue, opal_fire, 0.45) * fire_glow * 0.38;
        }
    }

    // Crisp slate bezel outer edge glint
    float rim_glint = (1.0 - smoothstep(0.0, max(px * 2.6, 0.009), abs(d_outer))) * vis * outer_fade;
    lay(o, mix(slate_col * 1.85, accent * 0.95, 0.28 + 0.42 * h * arch_env), rim_glint * 0.85);

    // 2. Center Charcoal Slate Medallion Core (0.0 .. 0.398, zero s.id!)
    float d_core = r_u - inner_r;
    float core_cov = cover(d_core) * vis;
    if (core_cov > 0.0001) {
        vec3 core_col = mix(vec3(0.055, 0.068, 0.086), vec3(0.086, 0.104, 0.128), smoothstep(0.0, inner_r, r_u));
        core_col *= (0.90 + 0.20 * f_slate);
        // Subtle peacock-blue schiller inlay hugging only the outer 0.33..0.398 bezel groove
        float inlay_band = smoothstep(0.32, 0.392, r_u);
        float inlay_flash = 0.5 + 0.5 * dot(rad_dir, light_tilt);
        core_col += mix(schiller_col, opal_fire, 0.25) * sq(inlay_band) * inlay_flash * 0.28 * clamp(flash_power, 0.0, 1.5);
        lay(o, core_col, core_cov * 0.99);
    }

    // Burnished inner slate bezel collar & spectral progress_arc
    float inner_bezel = (1.0 - smoothstep(0.004, 0.016, abs(d_core))) * vis;
    lay(o, mix(vec3(0.55, 0.64, 0.72), accent, 0.52), inner_bezel * 0.90);

    float prog = progress_arc(p, 0.398 * pop, 0.017) * vis;
    if (prog > 0.0001) {
        vec3 prog_col = mix(schiller_col, mix(accent, opal_fire, 0.30), 0.52);
        lay(o, mix(prog_col, vec3(1.0, 0.98, 0.95), 0.30), prog * 0.99);
        o.rgb += mix(schiller_col, opal_fire, 0.38) * prog * 0.36 * outer_fade * open_glow;
    }

    return o;
}
