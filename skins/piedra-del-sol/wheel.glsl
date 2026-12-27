#define PI 3.14159265

float az_step_fret(vec2 u) {
    // Stepped xicalcoliuhqui geometric relief block in local cell coordinates
    vec2 a = abs(u);
    float outer_box = max(a.x - 0.42, a.y - 0.36);
    float step_cut = max(a.x - 0.25, a.y - 0.20);
    float inner_peg = max(a.x - 0.11, a.y - 0.10);
    float terrace = min(max(outer_box, -step_cut), inner_peg);
    return 1.0 - smoothstep(-0.025, 0.025, terrace);
}

float az_solar_rim(float ang, float sw) {
    // Stepped Aztec sun-ray tooth at slice center + stepped terrace flanks
    float u = abs(ang) / max(sw * 0.5, 0.0001);
    float ray_tip = 0.14 * max(0.0, 1.0 - u * 2.8);
    float step1 = 0.055 * (1.0 - smoothstep(0.32, 0.37, u));
    float step2 = 0.032 * (1.0 - smoothstep(0.64, 0.69, u));
    float notch = -0.028 * smoothstep(0.86, 0.94, u);
    return 1.00 + ray_tip + step1 + step2 + notch;
}

vec3 ground(vec2 p) {
    float r = length(p);
    float ang = atan(p.y, abs(p.x) < 0.00001 ? 0.00001 : p.x);
    float rings = smoothstep(0.03, 0.06, abs(fract(r * 2.2) - 0.5));
    float rads = smoothstep(0.02, 0.05, abs(fract(ang * 12.0 / TAU) - 0.5));
    float masonry = rings * rads;
    float grain = noise(p * 11.0) * 0.5 + noise(p * 27.0) * 0.5;
    vec3 dark_stone = basalt * 0.28 + vec3(0.03, 0.024, 0.02);
    vec3 torch_pool = vec3(0.20, 0.10, 0.03) * exp(-r * r * 1.15) * (0.65 + 0.35 * torch_heat);
    vec3 col = dark_stone * (0.78 + 0.22 * masonry) * (0.88 + 0.24 * grain);
    col += torch_pool;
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

    Slice s = slice_at(p, (1.0 - open) * 0.5236);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float sw = max(s.width, 0.0001);

    // Subtle outward stone slab elevation when picked (tapers smoothly to 0 at dividers)
    float u_abs = abs(s.angle) / max(sw * 0.5, 0.0001);
    float pop_full = 0.022 * h_pop;
    float pop_shift = pop_full * clamp(1.0 - u_abs * u_abs, 0.0, 1.0);
    float rim_r = az_solar_rim(s.angle, sw) + pop_shift;
    float core_r = 0.382;
    float collar_r = 0.432;
    float glyph_in = 0.875 + pop_shift * 0.6;

    // Local coordinates aligned to slice centerline and nearest slice divider
    float ca = cos(s.angle);
    float sa = sin(s.angle);
    vec2 sloc = vec2(sa, ca) * r;
    float div_ang = (s.angle >= 0.0) ? (0.5 * sw - s.angle) : (-0.5 * sw - s.angle);
    vec2 dloc = vec2(sin(div_ang), cos(div_ang)) * r;

    // Flickering ceremonial torchlight + mouse-steered brazier direction
    float t = time * max(speed, 0.0);
    float flk = 1.0 + torch_heat * (
        0.16 * sin(t * 7.3 + 0.4) +
        0.11 * sin(t * 13.7 + 1.9) +
        0.07 * sin(t * 23.1 + 3.1)
    );
    vec2 torch_pos = mix(
        vec2(-0.52, 0.62) + vec2(0.06 * sin(t * 2.1), 0.05 * cos(t * 2.7)),
        mouse * 1.15,
        mouse_on * 0.65
    );
    vec2 ldir2 = normalize(torch_pos - q + vec2(0.0001, 0.0001));
    vec3 ldir = normalize(vec3(ldir2.x * 0.72, ldir2.y * 0.72, 0.69));
    vec3 rim_light_dir = normalize(vec3(-ldir.x, -ldir.y, 0.45));

    // Monolith cast shadow on desktop / ground
    float shadow_d = (r - rim_r - 0.03) * sc;
    float drop_sh = (1.0 - smoothstep(-0.04, 0.24, shadow_d)) * 0.62 * open_fade * outer_fade;
    lay(o, vec3(0.03, 0.02, 0.015), drop_sh);

    // Subtle warm brazier halo behind monolith
    float halo_band = exp(-max(r - rim_r, 0.0) * 6.5) * (0.14 + 0.26 * h_pop) * torch_heat;
    vec3 halo_col = mix(vec3(0.85, 0.36, 0.08), accent, 0.45 + 0.35 * h) * flk;
    o.rgb += halo_col * halo_band * outer_fade * open_fade * 0.55;

    // Volcanic basalt stone texture (2 fbm calls + micro pores, continuous across obsidian core)
    float stone_fbm = fbm(q * 6.5);
    float micro_grain = fbm(q * 24.0 + vec2(3.1, -2.4));
    float pores = smoothstep(0.66, 0.84, noise(q * 48.0));

    // Outer stepped monolith body SDF
    float d_monolith = (r - rim_r) * sc;
    float d_hole = (collar_r - r) * sc;
    float d_ring = max(d_monolith, d_hole);

    // V-cut radial temple channels between slices
    float div_dist = abs(dloc.x) * sc;
    float groove_w = 0.014;
    float v_channel = 1.0 - smoothstep(0.002, groove_w, div_dist);

    // Carved calendric reliefs inside outer glyph band and inner border
    float glyph_band = smoothstep(glyph_in - 0.018, glyph_in + 0.018, r) *
                       (1.0 - smoothstep(rim_r - 0.035, rim_r - 0.005, r));
    float u_slice = s.angle / max(sw * 0.5, 0.0001);
    float fret_cells = max(2.0, floor(sw * 4.2 + 0.5));
    vec2 fret_uv = vec2(
        fract((u_slice * 0.5 + 0.5) * fret_cells) - 0.5,
        (r - (glyph_in + 0.062)) / 0.115
    );
    float fret_relief = az_step_fret(fret_uv) * glyph_band;

    // Subtle radial sun-ray fluting carved into the label terrace (kept clean at label_radius)
    float terrace_mid = 1.0 - smoothstep(0.04, 0.14, abs(r - 0.675));
    float inner_fret_ring = smoothstep(0.435, 0.455, r) * (1.0 - smoothstep(0.515, 0.535, r));
    float teeth = smoothstep(0.15, 0.45, abs(fract((u_slice * 0.5 + 0.5) * max(3.0, floor(sw * 6.0))) - 0.5));
    float inner_carve = inner_fret_ring * teeth;

    // Step-lip chiselled terrace ridges
    float dl1 = (r - glyph_in) * 52.0;
    float dl2 = (r - 0.535) * 48.0;
    float ring_lip1 = exp(-dl1 * dl1);
    float ring_lip2 = exp(-dl2 * dl2);
    float outer_bevel = smoothstep(rim_r - 0.042, rim_r - 0.006, r);

    // Compute sculptural relief height & analytical normal perturbation
    float h_relief = (
        0.52 * fret_relief +
        0.34 * inner_carve +
        0.22 * ring_lip1 +
        0.16 * ring_lip2 -
        0.65 * v_channel -
        0.35 * outer_bevel +
        0.14 * (stone_fbm - 0.5) +
        0.07 * (micro_grain - 0.5) -
        0.10 * pores
    ) * relief_depth * (1.0 - 0.55 * terrace_mid);

    vec2 radial_dir = q / max(r, 0.0001);
    vec2 tang_dir = vec2(-radial_dir.y, radial_dir.x);
    float d_rad = (ring_lip1 * sign(glyph_in - r) * 0.45 +
                   ring_lip2 * sign(0.535 - r) * 0.30 -
                   outer_bevel * 0.55 +
                   (fret_relief - 0.5) * glyph_band * 0.25) * relief_depth;
    float d_tan = (v_channel * sign(div_ang + 0.00001) * 0.85 +
                   (micro_grain - 0.5) * 0.25) * relief_depth;
    vec3 N = normalize(vec3(
        radial_dir.x * d_rad + tang_dir.x * d_tan + (stone_fbm - 0.5) * 0.22,
        radial_dir.y * d_rad + tang_dir.y * d_tan + (micro_grain - 0.5) * 0.22,
        1.0
    ));

    float diff = max(dot(N, ldir), 0.0);
    float rim_fill = max(dot(N, rim_light_dir), 0.0);
    vec3 half_v = normalize(ldir + vec3(0.0, 0.0, 1.0));
    float spec = pow(max(dot(N, half_v), 0.0001), 22.0);

    // Base unpicked basalt material (dark, matte volcanic stone for crisp pale text)
    vec3 unpicked_stone = basalt * (0.72 + 0.36 * stone_fbm + 0.14 * micro_grain);
    unpicked_stone *= (1.0 - 0.26 * pores);
    vec3 torch_tint = mix(vec3(0.95, 0.80, 0.65), vec3(1.0, 0.66, 0.30), clamp(torch_heat * 0.6, 0.0, 1.0));
    vec3 unpicked_lit = unpicked_stone * (0.34 + 0.72 * diff * flk * torch_tint)
                      + turquoise * 0.08 * rim_fill
                      + vec3(0.95, 0.78, 0.52) * spec * 0.12 * flk;
    // Slight warm gold highlight along carved ridges even unpicked
    unpicked_lit += accent * 0.16 * (fret_relief * 0.65 + ring_lip1 * 0.5 + ring_lip2 * 0.35) * diff * flk;
    // Keep label terrace smooth and dark-even for crisp text contrast
    unpicked_lit = mix(unpicked_lit, unpicked_lit * 0.84, terrace_mid * 0.45);
    // Darken deep V-cut channels
    unpicked_lit *= (1.0 - 0.68 * v_channel);

    // Picked state: illuminated hammered temple gold leaf & ritual amber fire!
    vec3 gold_base = mix(accent, vec3(0.98, 0.84, 0.46), 0.38);
    vec3 picked_lit = gold_base * (0.64 + 0.36 * diff * flk)
                    * (0.90 + 0.16 * stone_fbm)
                    + vec3(1.0, 0.94, 0.76) * spec * 0.42 * flk;
    // Carved relief in gold has crisp warm-bronze shadow recesses
    picked_lit *= (0.76 + 0.26 * clamp(h_relief + 0.5, 0.0, 1.2));
    // Keep label terrace evenly bright gold so dark text_picked has high contrast
    picked_lit = mix(picked_lit, mix(accent, vec3(0.97, 0.85, 0.50), 0.52), terrace_mid * 0.52);
    picked_lit *= (1.0 - 0.58 * v_channel);

    vec3 slab_col = mix(unpicked_lit, picked_lit, h);
    // Crisp dark stone rim outline so monolith reads clearly on bright white desktops
    float outer_stroke = smoothstep(rim_r - 0.015, rim_r, r);
    slab_col = mix(slab_col, basalt * 0.25, outer_stroke * 0.75);

    lay(o, slab_col, cover(d_ring) * open_fade);

    // Turquoise cabochon inlay dots on slice midpoints (outer solar tooth) and dividers
    float tip_r = 1.227 + pop_full;
    float mid_cab_d = (length(sloc - vec2(0.0, tip_r - 0.145)) - 0.025) * sc;
    float div_cab_d = (length(dloc - vec2(0.0, 0.873)) - 0.022) * sc;
    float cab_d = min(mid_cab_d, div_cab_d);
    if (cab_d < 0.04) {
        vec2 cab_v = (mid_cab_d < div_cab_d)
            ? (sloc - vec2(0.0, tip_r - 0.145)) / 0.025
            : (dloc - vec2(0.0, 0.873)) / 0.022;
        float cab_z = sqrt(max(0.0, 1.0 - dot(cab_v, cab_v)));
        vec3 cab_n = normalize(vec3(cab_v.x, cab_v.y, max(cab_z, 0.15)));
        float cab_diff = max(dot(cab_n, ldir), 0.0);
        float cab_spec = pow(max(dot(cab_n, half_v), 0.0001), 36.0);
        // Gold bezel ring around cabochon
        float bezel_d = cab_d - 0.008 * sc;
        vec3 bezel_col = accent * (0.45 + 0.55 * diff * flk);
        lay(o, bezel_col, cover(bezel_d) * open_fade);

        float vein = noise(q * 18.0 + vec2(1.7, 1.1));
        vec3 turq_col = turquoise * (0.55 + 0.55 * cab_diff + 0.30 * h) * (0.85 + 0.25 * vein);
        turq_col += vec3(0.75, 0.98, 0.96) * cab_spec * 0.85;
        lay(o, turq_col, cover(cab_d) * open_fade);
        o.rgb += turquoise * (0.12 + 0.35 * h_pop) * exp(-max(cab_d, 0.0) * 42.0) * open_fade * outer_fade;
    }

    // Inner beaded stone collar (0.382 .. 0.432) framing the obsidian core
    float d_collar = max((r - (collar_r + 0.005)) * sc, (core_r - r) * sc);
    float beads_per = max(3.0, floor(sw * 6.0 + 0.5));
    float bead_phase = fract((s.angle / sw + 0.5) * beads_per) - 0.5;
    float bead_d = (length(vec2(bead_phase * (sw / beads_per) * 0.407, r - 0.407)) - 0.014) * sc;
    vec3 collar_col = mix(basalt * 0.55, accent * 0.72, 0.35 + 0.45 * h) * (0.5 + 0.5 * diff * flk);
    collar_col += accent * 0.28 * cover(bead_d) * (0.6 + 0.4 * flk);
    lay(o, collar_col, cover(d_collar) * open_fade);

    // Carved golden-turquoise progress arc seated in the inner calendric channel
    float prog_cov = progress_arc(p, 0.407 * sc, 0.015 * sc);
    vec3 prog_col = mix(turquoise, accent, 0.45 + 0.35 * sin(t * 3.0)) * (1.05 + 0.25 * flk);
    lay(o, prog_col, prog_cov * open_fade);
    o.rgb += prog_col * prog_cov * 0.22 * open_fade;

    // Volcanic black obsidian mirror core (0.0 .. 0.382) - opaque high contrast for text_center
    float d_core = (r - core_r) * sc;
    if (d_core < 0.03) {
        // Subtle conchoidal fracture rings and carved sun-mask halo inside obsidian
        float frac_r = sin(r * 42.0 + stone_fbm * 5.0) * 0.5 + 0.5;
        float core_rn = min(r / core_r, 0.99);
        float core_z = sqrt(max(0.05, 1.0 - core_rn * core_rn * 0.35));
        vec3 obs_n = normalize(vec3(
            q.x * 0.45 + (stone_fbm - 0.5) * 0.08,
            q.y * 0.45 + (micro_grain - 0.5) * 0.06,
            core_z
        ));
        float obs_spec = pow(max(dot(obs_n, half_v), 0.0001), 48.0);
        float obs_fresnel = pow(max(1.0 - max(obs_n.z, 0.0), 0.0001), 2.6);

        // Deep obsidian base keeps center unmistakably dark over both black and white desktops
        vec3 obs_col = vec3(0.045, 0.042, 0.048);
        if (obsidian_sheen) {
            vec3 sheen_tint = mix(vec3(0.16, 0.19, 0.22), accent * 0.35, 0.35);
            obs_col += sheen_tint * (obs_fresnel * 0.55 + frac_r * 0.06);
            obs_col += mix(vec3(0.85, 0.78, 0.66), turquoise, 0.25) * obs_spec * 0.42 * flk;
        }
        // Faint concentric gold-etched calendar ring near outer edge of core (clear of center text)
        float de = (r - 0.335) * 90.0;
        float etch_ring = exp(-de * de);
        obs_col += accent * etch_ring * (0.28 + 0.16 * flk);
        // Subtle crisp obsidian bevel rim
        float core_bevel = smoothstep(core_r - 0.025, core_r, r);
        obs_col += accent * core_bevel * 0.22;

        lay(o, obs_col, cover(d_core) * open_fade);
    }

    // Subtle picked torch-ember glint along outer ray tip
    float tip_d = length(sloc - vec2(0.0, tip_r));
    o.rgb += mix(accent, vec3(1.0, 0.72, 0.28), 0.4) * exp(-tip_d * 18.0) * h_pop * 0.38 * flk * open_fade * outer_fade;

    return o;
}
