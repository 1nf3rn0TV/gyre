float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

vec3 cast_bronze(vec3 base_col, vec2 dir, vec2 ldir, float r, float spec_str) {
    float aniso = abs(dot(dir, vec2(-ldir.y, ldir.x)));
    float sheen = pow(max(1.0 - aniso, 0.0), 3.0);
    float patina = 0.94 + 0.06 * sin(r * 195.0);
    float top_l = 0.62 + 0.38 * dot(dir, ldir);
    vec3 col = base_col * patina * (0.62 + 0.46 * top_l);
    col += mix(base_col, vec3(1.0, 0.95, 0.80), 0.65) * sheen * spec_str;
    return col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.027, 0.067, 0.102);
    float vig = 1.0 - smoothstep(0.18, 1.85, r);
    vec3 col = base * (0.70 + 0.38 * vig);
    float mist = fbm(p * 3.2);
    col += vec3(0.018, 0.042, 0.060) * (mist - 0.45);
    float chart_ring = 1.0 - smoothstep(0.0, 0.006, abs(r - 1.32));
    col += vec3(0.10, 0.22, 0.30) * chart_ring * 0.25;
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
    float taper = 1.0 - u * u;

    float a = safe_atan(q.x, q.y) - turn;
    float t = time * speed;
    float aa = max(1.4 / max(radius, 1.0), 0.003);

    vec2 raw_l = mix(vec2(-0.48, 0.87), mouse * 0.78 + vec2(-0.18, 0.65), mouse_on * 0.62);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);
    float fade_out = 1.0 - smoothstep(1.30, 1.64, raw_r);

    // Signed angular offset across slice dividers for astragal buttresses
    float edge_ang = 0.5 * s.width - abs(s.angle);
    float div_dist = edge_ang * safe_r;
    float signed_edge = (s.angle >= 0.0 ? -edge_ang : edge_ang);

    // Coastal sea-mist wisp texture for volumetric searchlight beam
    float sea_mist = fbm(q * 2.6 + vec2(t * 0.16, -t * 0.10));

    // 1. Soft nocturnal coastal drop shadow under lantern gallery
    float d_sh = raw_r - 1.10;
    float sh_alpha = (1.0 - smoothstep(-0.04, 0.34, d_sh)) * 0.48 * fade_out * vis;
    lay(o, vec3(0.012, 0.028, 0.045), sh_alpha);

    // 2. Four cardinal maritime compass sighting vanes protruding cleanly at N/E/S/W (r = 1.03 .. 1.155)
    float card_a = mod(a + 0.78539816, 1.57079633) - 0.78539816;
    float vane_hw = mix(0.088, 0.018, smoothstep(1.03, 1.155, r));
    float d_vane = max((abs(card_a) - vane_hw) * safe_r, max(1.02 - r, r - 1.155)) - 0.006;
    float vane_cov = cover(d_vane);
    if (vane_cov > 0.001) {
        vec3 vcol = cast_bronze(bronze * 1.10, dir, ldir, r, 0.55);
        float v_ridge = 1.0 - smoothstep(0.0, 0.010, abs(card_a) * safe_r);
        vcol += vec3(1.0, 0.94, 0.76) * v_ridge * 0.32;
        lay(o, vcol, vane_cov * vis);
    }

    // 3. Cast-bronze maritime lantern gallery bezel + protruding astragal finial buttresses on dividers
    float butt_hw = mix(0.046, 0.024, smoothstep(1.02, 1.122, r));
    float d_butt = max((abs(signed_edge) - butt_hw) * safe_r, max(0.99 - r, r - 1.120)) - 0.009;
    float gallery_r = 1.044 + 0.016 * h_pop * taper;
    float d_gallery = min(max(0.946 - r, r - gallery_r), d_butt);
    float gal_cov = cover(d_gallery);
    if (gal_cov > 0.001) {
        float u_g = clamp((r - 0.946) / 0.100, 0.0, 1.0);
        vec3 gcol = cast_bronze(bronze, dir, ldir, r, 0.58);
        gcol *= 0.70 + 0.42 * sin(u_g * 3.14159265);
        // Subtle verdigris sea-salt patina settled in recessed gallery groove
        float groove = 1.0 - smoothstep(0.0, 0.012, abs(r - 0.996));
        gcol = mix(gcol, fog_tint * 0.65, groove * 0.36);
        // Compass degree notches engraved on bronze lantern ring
        float deg_t = smoothstep(0.88, 0.98, cos(a * 72.0)) * smoothstep(0.962, 0.970, r) * (1.0 - smoothstep(1.024, 1.032, r));
        gcol = mix(gcol, vec3(0.95, 0.90, 0.74), deg_t * 0.42);
        // Illuminated golden bezel wash on picked sector
        gcol = mix(gcol, mix(accent, vec3(1.0, 0.96, 0.84), 0.35), h * taper * 0.45);
        // Inner & outer bronze chamfer highlights
        float in_l = 1.0 - smoothstep(0.0, 0.009, abs(r - 0.952));
        float out_l = 1.0 - smoothstep(0.0, 0.009, abs(d_gallery + 0.007));
        gcol += vec3(1.0, 0.95, 0.78) * (in_l * 0.36 + out_l * 0.26);
        // Miniature bronze bolt on each astragal buttress
        vec2 bolt_p = vec2(signed_edge * 1.076, r - 1.076);
        float bolt_m = cover(length(bolt_p) - 0.015);
        gcol = mix(gcol, vec3(0.96, 0.88, 0.64), bolt_m * 0.55);
        lay(o, gcol, gal_cov * vis);
    }

    // 4. Stepped Catadioptric Concentric Fresnel Prism Rings Bending backdrop() (r = 0.415 .. 0.950)
    float d_lens = max(0.415 - r, r - 0.950);
    float lens_cov = cover(d_lens);
    if (lens_cov > 0.001) {
        // 6 dramatic concentric sawtooth catadioptric prism tiers across r = 0.415 .. 0.950
        float u_lens = clamp((r - 0.415) / 0.535, 0.0, 1.0);
        float tier_pos = u_lens * 6.0;
        float tier_f = fract(tier_pos);

        // Sawtooth optical prism deflection + subtle chromatic RGB dispersion
        float prism_slope = (tier_f - 0.44) * 0.25 * clamp(prism_bend, 0.0, 2.0);
        vec3 bg_warm = backdrop(p + dir * (prism_slope * 1.12), 0.04);
        vec3 bg_cool = backdrop(p + dir * (prism_slope * 0.88), 0.06);
        vec3 bg_disp = vec3(bg_warm.r, 0.5 * (bg_warm.g + bg_cool.g), bg_cool.b);

        // Deep Atlantic crown flint-glass optical base (high contrast >9:1 for #f2f8fc text over #000 AND #fff desktops!)
        float step_shade = 0.56 + 0.44 * smoothstep(0.08, 0.86, tier_f);
        vec3 glass_base = mix(vec3(0.025, 0.068, 0.108), sea_glass * 1.15, step_shade);
        // Blend refracted desktop with controlled flint-glass transmission so bright desktops never wash out text
        vec3 prism_col = mix(glass_base, bg_disp * vec3(0.32, 0.52, 0.64) + glass_base * 0.55, 0.34);

        // Dramatic total-internal-reflection (TIR) step risers & chromatic edge caustics
        float riser_glint = 1.0 - smoothstep(0.0, 0.095, tier_f);
        float riser_shadow = 1.0 - smoothstep(0.88, 1.0, tier_f);
        float step_dark = smoothstep(0.88, 0.98, tier_f);
        prism_col *= 1.0 - 0.36 * step_dark;

        // Directional optical glint curving along every concentric glass prism ring
        float ring_spec = pow(max(0.5 + 0.5 * dot(dir, ldir), 0.0), 4.0);
        vec3 tir_col = mix(fog_tint * 1.65, vec3(0.82, 0.96, 1.0), 0.58);
        prism_col += tir_col * riser_glint * (0.28 + 0.26 * ring_spec);
        // Subtle warm golden chromatic edge on opposite step edge
        prism_col += accent * (1.0 - riser_shadow) * 0.06 * clamp(prism_bend, 0.0, 2.0);

        // Subtle label-band contrast polish on unpicked glass so #f2f8fc text stays laser-sharp
        float lbl_band = smoothstep(0.58, 0.66, r) * (1.0 - smoothstep(0.76, 0.84, r));
        prism_col = mix(prism_col, prism_col * 0.72 + vec3(0.015, 0.042, 0.068), lbl_band * 0.45);

        // Picked sector: blazing incandescent Fresnel prism lamp ignition (>12:1 contrast for #10171d text_picked)
        vec3 lit_prism = mix(vec3(1.0, 0.97, 0.86), accent, 0.34);
        lit_prism *= 0.90 + 0.12 * smoothstep(0.06, 0.85, tier_f);
        lit_prism += vec3(1.0, 0.99, 0.94) * riser_glint * 0.24;
        // Crisp warm prism step delineation even when blazing bright
        lit_prism = mix(lit_prism, bronze * 1.25, step_dark * 0.22);

        vec3 final_lens = mix(prism_col, lit_prism, h);

        // Inner & outer bronze bezel contact shadows
        float lens_ao = smoothstep(0.415, 0.455, r) * (1.0 - smoothstep(0.910, 0.950, r));
        final_lens *= mix(0.72, 1.0, lens_ao);

        lay(o, final_lens, lens_cov * vis);
    }

    // 5. Cast-bronze radial astragal prism dividers holding the stepped glass arcs (r = 0.415 .. 0.950)
    float ast_span = smoothstep(0.405, 0.425, r) * (1.0 - smoothstep(0.942, 0.960, r));
    if (ast_span > 0.001) {
        float ast_sh = (1.0 - smoothstep(0.007, 0.025, div_dist)) * ast_span;
        lay(o, vec3(0.010, 0.024, 0.040), ast_sh * 0.55 * vis);

        float ast_w = mix(0.014, 0.011, smoothstep(0.42, 0.95, r));
        float ast_cov = cover(div_dist - ast_w) * ast_span;
        if (ast_cov > 0.001) {
            float ridge = 1.0 - clamp(div_dist / max(ast_w, 0.001), 0.0, 1.0);
            vec3 ast_col = cast_bronze(mix(bronze * 0.82, accent * 1.05, ridge * 0.65), dir, ldir, r, 0.62);
            // Tiny clamping rivets where prism rings meet the astragal rib
            float rivet_r = abs(fract((r - 0.415) / 0.535 * 6.0) - 0.5);
            float rivet = (1.0 - smoothstep(0.0, 0.14, rivet_r)) * (1.0 - smoothstep(0.0, 0.008, div_dist));
            ast_col += vec3(0.98, 0.92, 0.72) * rivet * 0.25;
            lay(o, ast_col, ast_cov * vis);
        }
    }

    // 6. Center Bronze Bullseye Condenser Collar & Deep Optical Core (r = 0.0 .. 0.428)
    float d_hub_bez = max(0.386 - r, r - 0.428);
    float hub_bez_cov = cover(d_hub_bez);
    if (hub_bez_cov > 0.001) {
        float u_hb = clamp((r - 0.386) / 0.042, 0.0, 1.0);
        vec3 hb_col = cast_bronze(bronze * 1.06, dir, ldir, r, 0.64);
        hb_col *= 0.72 + 0.40 * sin(u_hb * 3.14159265);
        float hi = 1.0 - smoothstep(0.0, 0.008, abs(r - 0.408));
        hb_col += vec3(1.0, 0.96, 0.80) * hi * 0.32;
        lay(o, hb_col, hub_bez_cov * vis);
    }

    // Blazing beacon-gold progress arc nestled in the bullseye collar
    float prog_cov = progress_arc(p, 0.408 * op_scale, 0.018 * op_scale);
    if (prog_cov > 0.001) {
        vec3 prog_col = mix(accent, vec3(1.0, 0.98, 0.88), 0.50);
        lay(o, prog_col, prog_cov * vis);
        o.rgb += accent * prog_cov * 0.42 * open_c * fade_out;
    }

    // Opaque deep nocturnal bullseye condenser chamber (0.0 .. 0.390, zero s.id, >14:1 contrast for #fff7e0 text_center)
    float core_cov = cover(r - 0.390);
    if (core_cov > 0.001) {
        float diop_rings = 0.94 + 0.06 * sin(r * 115.0);
        vec3 core = vec3(0.022, 0.048, 0.075) * diop_rings;
        // Curved flint-glass bullseye meniscus sheen near perimeter (keeps center 0.0..0.32 ultra-clean & dark)
        float menisc = exp(-length(q - ldir * 0.24) * 5.2) * smoothstep(0.18, 0.38, r);
        core += mix(fog_tint, vec3(0.88, 0.96, 1.0), 0.5) * menisc * 0.16;
        // Subtle warm oil-wick lantern halo right along the inner bronze rim
        float rim_warm = smoothstep(0.325, 0.388, r);
        core += accent * rim_warm * 0.14;
        lay(o, core, core_cov * vis);
    }

    // 7. Blazing Rotating Coastal Searchlight Beam Cutting Through Sea Mist (Zero Divider Clipping!)
    float bp = clamp(beam_power, 0.0, 2.0);
    if (bp > 0.01) {
        float s_step = TAU / max(count, 2.0);
        float hover_beam = 0.0;
        float any_heat = 0.0;

        // Evaluate hovered Fresnel sector searchlight beams globally so cones flow cleanly beyond dividers
        for (int i = 0; i < 12; i++) {
            if (float(i) >= count) {
                break;
            }
            float hi = clamp(heat(float(i)), 0.0, 1.0);
            any_heat = max(any_heat, hi);
            if (hi > 0.01) {
                float sa = float(i) * s_step;
                // Gentle dynamic maritime sweep sway around hovered beacon sector when rotating sweep is on
                float sway = beacon_sweep ? sin(t * 2.1 + float(i) * 0.7) * 0.18 * hi : 0.0;
                float da = safe_atan(sin(a - (sa + sway)), cos(a - (sa + sway)));
                // Collimated lighthouse beam widening gracefully outward into the coastal mist
                float cone_w = 0.18 + 0.19 * smoothstep(0.95, 1.62, r);
                float cone = exp(-sq(da / max(cone_w, 0.01)));
                // Fine collimated optical light rays inside the beam
                float rays = 0.80 + 0.20 * cos(da * 28.0);
                float reach = smoothstep(0.88, 1.04, r) * (1.0 - smoothstep(1.22, 1.64, raw_r));
                hover_beam += hi * cone * rays * reach;
            }
        }

        // Continuous rotating peripheral lighthouse sweep beam (subtle at rest, intensifies on hover!)
        float rot_beam = 0.0;
        if (beacon_sweep) {
            float sweep_a = t * 0.82;
            float da1 = safe_atan(sin(a - sweep_a), cos(a - sweep_a));
            float da2 = safe_atan(sin(a - (sweep_a + 3.14159265)), cos(a - (sweep_a + 3.14159265)));
            float beam_w = 0.16 + 0.16 * smoothstep(0.98, 1.62, r);
            float b_reach = smoothstep(0.95, 1.08, r) * (1.0 - smoothstep(1.24, 1.64, raw_r));
            rot_beam = (exp(-sq(da1 / beam_w)) + 0.45 * exp(-sq(da2 / beam_w))) * b_reach * (0.22 + 0.55 * any_heat);
        }

        float mist_mod = 0.78 + 0.44 * sea_mist;
        vec3 beam_col = mix(accent, vec3(1.0, 0.98, 0.90), 0.48) * hover_beam * 0.88;
        beam_col += mix(fog_tint, accent, 0.65) * rot_beam * 0.42;
        o.rgb += beam_col * mist_mod * bp * open_c * fade_out;
    }

    return o;
}
