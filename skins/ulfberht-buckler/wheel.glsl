#define PI 3.14159265

float vk_seg(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * h);
}

float vk_rune_glyph(vec2 uv, float seed) {
    // Crisp Elder-Futhark geometric rune built from stave + angular branches in [-0.5, 0.5]^2
    float idx = floor(mod(seed, 6.0));
    float d = 1.0;
    if (idx < 0.5) {
        // Algiz: central stave + twin upper branches
        d = min(d, vk_seg(uv, vec2(0.0, -0.38), vec2(0.0, 0.38)));
        d = min(d, vk_seg(uv, vec2(0.0, 0.04), vec2(-0.26, 0.36)));
        d = min(d, vk_seg(uv, vec2(0.0, 0.04), vec2(0.26, 0.36)));
    } else if (idx < 1.5) {
        // Ansuz: left stave + two downward-sloping diagonal twigs
        d = min(d, vk_seg(uv, vec2(-0.14, -0.38), vec2(-0.14, 0.38)));
        d = min(d, vk_seg(uv, vec2(-0.14, 0.34), vec2(0.22, 0.10)));
        d = min(d, vk_seg(uv, vec2(-0.14, 0.06), vec2(0.22, -0.18)));
    } else if (idx < 2.5) {
        // Tiwaz: spear stave + sharp chevron apex
        d = min(d, vk_seg(uv, vec2(0.0, -0.38), vec2(0.0, 0.38)));
        d = min(d, vk_seg(uv, vec2(0.0, 0.38), vec2(-0.26, 0.10)));
        d = min(d, vk_seg(uv, vec2(0.0, 0.38), vec2(0.26, 0.10)));
    } else if (idx < 3.5) {
        // Raido: stave + angular upper loop + diagonal leg
        d = min(d, vk_seg(uv, vec2(-0.16, -0.38), vec2(-0.16, 0.38)));
        d = min(d, vk_seg(uv, vec2(-0.16, 0.36), vec2(0.20, 0.14)));
        d = min(d, vk_seg(uv, vec2(0.20, 0.14), vec2(-0.16, -0.04)));
        d = min(d, vk_seg(uv, vec2(-0.10, -0.02), vec2(0.22, -0.36)));
    } else if (idx < 4.5) {
        // Othala: diamond crown + crossed lower legs
        d = min(d, vk_seg(uv, vec2(0.0, 0.38), vec2(0.24, 0.08)));
        d = min(d, vk_seg(uv, vec2(0.0, 0.38), vec2(-0.24, 0.08)));
        d = min(d, vk_seg(uv, vec2(-0.24, 0.08), vec2(0.22, -0.36)));
        d = min(d, vk_seg(uv, vec2(0.24, 0.08), vec2(-0.22, -0.36)));
    } else {
        // Sowilo: lightning bolt rune
        d = min(d, vk_seg(uv, vec2(-0.18, 0.38), vec2(0.18, 0.06)));
        d = min(d, vk_seg(uv, vec2(0.18, 0.06), vec2(-0.18, -0.06)));
        d = min(d, vk_seg(uv, vec2(-0.18, -0.06), vec2(0.18, -0.38)));
    }
    return d;
}

float vk_peen_dimples(vec2 p) {
    // Hammered iron forge-peen cellular dimple pattern
    vec2 g = floor(p);
    vec2 f = fract(p);
    float best = 1.0;
    for (int i = 0; i < 9; i++) {
        float ox = float(i - (i / 3) * 3) - 1.0;
        float oy = float(i / 3) - 1.0;
        vec2 o = vec2(ox, oy);
        vec2 pt = vec2(hash(g + o), hash(g + o + vec2(17.3, 9.1)));
        float d = length(o + pt - f);
        best = min(best, d);
    }
    return best;
}

vec3 ground(vec2 p) {
    // Cold northern forge slate floor with subtle Damascus sheen and hearth frost glow
    float r = length(p);
    float w1 = noise(p * 4.5);
    float w2 = noise(p * 11.0 + vec2(w1 * 2.2, -w1 * 1.8));
    float ripple = 0.5 + 0.5 * sin((p.x * 5.0 + p.y * 3.2) + w2 * 6.5);
    vec3 col = iron_rim * 0.45 + steel * (0.14 + 0.10 * ripple);
    col += accent * 0.08 * exp(-r * r * 1.35) * (0.65 + 0.35 * rune_glow);
    col *= (0.76 + 0.24 * exp(-r * r * 0.4));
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

    Slice s = slice_at(p, (1.0 - open) * 0.3927);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float sw = max(s.width, 0.0001);

    // Local coordinates aligned to slice centerline and nearest spoke/clasp divider
    float ca = cos(s.angle);
    float sa = sin(s.angle);
    vec2 sloc = vec2(sa, ca) * r;
    float div_ang = (s.angle >= 0.0) ? (0.5 * sw - s.angle) : (-0.5 * sw - s.angle);
    vec2 dloc = vec2(sin(div_ang), cos(div_ang)) * r;

    // Cold Nordic twilight key light + mouse-reactive blade reflection
    float t = time * max(speed, 0.0);
    vec2 l2 = normalize(mix(vec2(-0.58, 0.81), mouse * 1.15, mouse_on * 0.68) + vec2(0.0001, 0.0001));
    vec3 ldir = normalize(vec3(l2.x * 0.70, l2.y * 0.70, 0.71));
    vec3 half_v = normalize(ldir + vec3(0.0, 0.0, 1.0));
    vec3 rim_l = normalize(vec3(-l2.x * 0.8, -l2.y * 0.8, 0.52));

    // Buckler silhouette: hammered iron rim + projecting divider rim-clasps + midpoint battle-studs
    float u_abs = abs(s.angle) / max(sw * 0.5, 0.0001);
    float rim_inner = 0.895;
    float rim_base = 1.038 + 0.016 * h_pop * clamp(1.0 - u_abs * u_abs, 0.0, 1.0);
    // Projecting forged iron rim-binding clasp wrapping over every slice divider
    float clasp_w = min(0.056, 0.45 * sw * 0.45);
    float d_clasp = max(abs(dloc.x) - clasp_w, dloc.y - 1.112);
    float d_clasp_in = 0.878 - dloc.y;
    float d_clasp_box = max(d_clasp, d_clasp_in);
    // Mid-slice forged iron knuckle tab protruding slightly on outer rim
    float tab_w = min(0.070, 0.45 * sw * 0.55);
    float d_tab = max(abs(sloc.x) - tab_w, sloc.y - (1.078 + 0.022 * h_pop));
    // Subtle hand-forged organic hammer unevenness on the iron rim edge
    float edge_forge = (noise(q * 18.0) - 0.5) * 0.010;
    float d_rim_circle = r - (rim_base + edge_forge);
    float d_shield_outer = min(d_rim_circle, min(d_clasp_box, max(d_tab, 0.92 - r)));

    float umbo_r = 0.368;
    float flange_r = 0.422;

    // Heavy iron buckler drop shadow
    float drop_sh = (1.0 - smoothstep(-0.03, 0.24, (d_shield_outer - 0.02) * sc)) * 0.62 * open_fade * outer_fade;
    lay(o, vec3(0.02, 0.03, 0.045), drop_sh);

    // Cold frost-rune halo radiating from picked slice edge
    float frost_halo = exp(-max(d_shield_outer, 0.0) * 9.0) * (0.10 + 0.42 * h_pop) * rune_glow;
    o.rgb += accent * frost_halo * 0.48 * open_fade * outer_fade;

    // Folded Damascus steel domain-warped contour grain (3 fbm calls total)
    float fd = fold_density;
    float f1 = fbm(q * (4.8 * fd) + vec2(s.id * 1.1, 0.4));
    float f2 = fbm(q * (8.2 * fd) + vec2(f1 * 1.85, -f1 * 1.45));
    float f3 = fbm(q * 24.0 + vec2(2.1, -1.7));

    // Acid-etched pattern-welded Damascus steel wave bands
    float wave_arg = (sloc.y * 22.0 + sloc.x * 11.0) * fd + f1 * 6.8 + f2 * 5.2;
    float damascus_raw = sin(wave_arg + sin(wave_arg * 0.5 + f2 * 3.0) * 1.4);
    float damascus_band = smoothstep(-0.45, 0.55, damascus_raw);
    float micro_etch = smoothstep(-0.3, 0.6, sin(wave_arg * 2.5));
    float damascus = damascus_band * 0.72 + micro_etch * 0.28;

    // Hammer-peen dimples for iron rim and umbo boss
    float peen = hammer_marks ? vk_peen_dimples(q * 19.0) : 0.45;
    float peen_shade = 0.82 + 0.34 * smoothstep(0.08, 0.68, peen);

    // Steel blade field normal + brushed metallic anisotropy
    vec2 radial_dir = q / max(r, 0.0001);
    vec2 tang_dir = vec2(-radial_dir.y, radial_dir.x);
    float blade_bevel = smoothstep(rim_inner - 0.035, rim_inner, r) - smoothstep(flange_r, flange_r + 0.035, r);
    vec3 N_steel = normalize(vec3(
        radial_dir.x * (blade_bevel * 0.32 + (f2 - 0.5) * 0.16) + tang_dir.x * (damascus_raw * 0.14),
        radial_dir.y * (blade_bevel * 0.32 + (f2 - 0.5) * 0.16) + tang_dir.y * (damascus_raw * 0.14),
        1.0
    ));
    float diff_s = max(dot(N_steel, ldir), 0.0);
    float spec_s = pow(max(dot(N_steel, half_v), 0.0001), 34.0);
    // Anisotropic radial-tangential sheen across folded steel
    float aniso = pow(max(1.0 - abs(dot(tang_dir, normalize(l2))), 0.0001), 6.0);

    // Keep label zone (r ~ 0.67) crisp and legible while preserving rich Damascus folds
    float label_zone = 1.0 - smoothstep(0.04, 0.15, abs(r - 0.67));
    float band_contrast = mix(damascus, 0.45 + 0.25 * damascus, label_zone * 0.55);

    // Unpicked Damascus steel wedge: dark acid-etched forged steel (high contrast for frost-white text)
    vec3 dark_iron = steel * 0.56;
    vec3 bright_nickel = steel * 1.48 + vec3(0.14, 0.18, 0.23);
    vec3 unpicked_steel = mix(dark_iron, bright_nickel, band_contrast * 0.72);
    unpicked_steel *= (0.48 + 0.60 * diff_s) * (0.90 + 0.16 * f3);
    unpicked_steel += vec3(0.76, 0.88, 0.98) * (spec_s * 0.36 + aniso * 0.12 * band_contrast);
    unpicked_steel += accent * 0.08 * max(dot(N_steel, rim_l), 0.0);

    // Picked Damascus steel wedge: frost-tempered silver-ice steel blade (high contrast for dark text_picked)
    vec3 frost_low = mix(vec3(0.66, 0.84, 0.95), accent, 0.22);
    vec3 frost_hi = vec3(0.92, 0.97, 1.0);
    vec3 picked_steel = mix(frost_low, frost_hi, band_contrast * 0.75);
    picked_steel *= (0.78 + 0.26 * diff_s);
    picked_steel += vec3(1.0, 1.0, 1.0) * (spec_s * 0.42 + aniso * 0.16);

    vec3 blade_col = mix(unpicked_steel, picked_steel, h);

    // Forged iron radial reinforcing ribs along slice dividers
    float spoke_w = 0.017;
    float d_spoke = abs(dloc.x) - spoke_w;
    float in_spoke = 1.0 - smoothstep(-0.004, 0.005, d_spoke);
    float spoke_ridge = 1.0 - smoothstep(0.0, spoke_w, abs(dloc.x));
    vec3 spoke_col = iron_rim * (0.70 + 0.52 * diff_s * spoke_ridge) * peen_shade
                   + vec3(0.55, 0.68, 0.80) * spec_s * 0.24 * spoke_ridge;
    spoke_col += accent * 0.22 * h * (1.0 - spoke_ridge);
    blade_col = mix(blade_col, spoke_col, in_spoke * 0.94);

    float d_blade = max((r - rim_inner - 0.01) * sc, (flange_r - r) * sc);
    lay(o, blade_col, cover(d_blade) * open_fade);

    // Outer hammered-iron rim + projecting clasps + carved glowing ice-blue geometric rim runes
    float d_rim_band = max(d_shield_outer, rim_inner - r) * sc;
    float rim_norm_r = (r - rim_inner) / max(rim_base - rim_inner, 0.0001);
    float rim_dome = sin(clamp(rim_norm_r, 0.0, 1.0) * PI);
    vec3 N_rim = normalize(vec3(
        radial_dir.x * ((rim_norm_r - 0.5) * 0.85) + (f3 - 0.5) * 0.22,
        radial_dir.y * ((rim_norm_r - 0.5) * 0.85) + (peen_shade - 1.0) * 0.45,
        0.85
    ));
    float diff_r = max(dot(N_rim, ldir), 0.0);
    float spec_r = pow(max(dot(N_rim, half_v), 0.0001), 28.0);

    vec3 rim_col = iron_rim * (0.52 + 0.66 * diff_r) * peen_shade * (0.85 + 0.25 * rim_dome);
    rim_col += vec3(0.68, 0.82, 0.94) * spec_r * 0.34;
    // Highlight forged iron clasp brackets slightly brighter cold iron
    float is_clasp = 1.0 - smoothstep(-0.005, 0.005, d_clasp_box);
    rim_col = mix(rim_col, rim_col * 1.28 + vec3(0.06, 0.08, 0.11), is_clasp * 0.75);

    // Carved geometric rim runes seated along the hammered iron band (adapts cleanly to any count 2..12)
    float rune_arc_len = sw * 0.965;
    float runes_per_slice = max(1.0, floor(rune_arc_len / 0.135));
    float u_slice = (s.angle / sw) + 0.5;
    float margin_mask = smoothstep(0.10, 0.16, u_slice) * (1.0 - smoothstep(0.84, 0.90, u_slice));
    float u_in = clamp((u_slice - 0.12) / 0.76, 0.0, 0.9999);
    float rune_slot = floor(u_in * runes_per_slice);
    vec2 rune_uv = vec2(
        fract(u_in * runes_per_slice) - 0.5,
        (r - 0.966) / 0.108
    );
    float rune_box = smoothstep(-0.46, -0.40, rune_uv.y) * (1.0 - smoothstep(0.40, 0.46, rune_uv.y)) * margin_mask;
    float d_rune = vk_rune_glyph(rune_uv, rune_slot + s.id * 3.0);
    float rune_stroke = (1.0 - smoothstep(0.032, 0.068, d_rune)) * rune_box;
    float rune_bloom = exp(-d_rune * 12.0) * rune_box;

    float rune_pulse = 0.88 + 0.12 * sin(t * 2.8 + s.id * 1.4 + rune_slot * 0.9);
    float rune_power = (0.34 + 1.05 * h) * rune_glow * rune_pulse;
    vec3 rune_col = mix(accent, vec3(0.88, 0.98, 1.0), clamp(0.25 + 0.45 * h, 0.0, 0.85));
    rim_col = mix(rim_col, rim_col * 0.35, rune_stroke * 0.65);
    rim_col += rune_col * rune_stroke * rune_power * 1.15;
    rim_col += accent * rune_bloom * rune_power * 0.32;

    // Crisp forged dark iron edge contour so buckler separates sharply on white desktops
    float outer_edge = smoothstep(-0.015, 0.0, d_shield_outer);
    rim_col = mix(rim_col, vec3(0.04, 0.055, 0.075), outer_edge * 0.75);

    lay(o, rim_col, cover(d_rim_band) * open_fade);
    o.rgb += accent * (rune_stroke * 0.48 + rune_bloom * 0.18) * rune_power * cover(d_rim_band) * open_fade * outer_fade;

    // Forged round-head iron rivets along divider clasps and inner blade spoke bosses
    float riv1 = length(dloc - vec2(0.0, 1.015)) - 0.022;
    float riv2 = length(dloc - vec2(0.0, 0.865)) - 0.017;
    float riv3 = length(dloc - vec2(0.0, 0.468)) - 0.016;
    float riv_mid = length(sloc - vec2(0.0, 1.046 + 0.016 * h_pop)) - 0.020;
    float d_riv = min(min(riv1, riv2), min(riv3, riv_mid)) * sc;
    if (d_riv < 0.025) {
        vec2 rv = vec2(0.0);
        if (riv1 <= riv2 && riv1 <= riv3 && riv1 <= riv_mid) {
            rv = (dloc - vec2(0.0, 1.015)) / 0.022;
        } else if (riv2 <= riv3 && riv2 <= riv_mid) {
            rv = (dloc - vec2(0.0, 0.865)) / 0.017;
        } else if (riv3 <= riv_mid) {
            rv = (dloc - vec2(0.0, 0.468)) / 0.016;
        } else {
            rv = (sloc - vec2(0.0, 1.046 + 0.016 * h_pop)) / 0.020;
        }
        float rz = sqrt(max(0.0, 1.0 - dot(rv, rv)));
        vec3 rn = normalize(vec3(rv.x, rv.y, max(rz, 0.2)));
        float rdiff = max(dot(rn, ldir), 0.0);
        float rspec = pow(max(dot(rn, half_v), 0.0001), 40.0);
        vec3 riv_col = (iron_rim * 1.4 + vec3(0.08, 0.10, 0.12)) * (0.45 + 0.72 * rdiff)
                     + vec3(0.85, 0.94, 1.0) * rspec * 0.75;
        lay(o, vec3(0.03, 0.04, 0.05), cover(d_riv - 0.006 * sc) * open_fade * 0.75);
        lay(o, riv_col, cover(d_riv) * open_fade);
    }

    // Riveted iron umbo flange (0.368 .. 0.422)
    float d_flange = max((r - (flange_r + 0.005)) * sc, (umbo_r - r) * sc);
    vec3 flange_col = iron_rim * (0.55 + 0.55 * diff_s) * peen_shade + vec3(0.45, 0.58, 0.70) * spec_s * 0.25;
    lay(o, flange_col, cover(d_flange) * open_fade);

    // Frost-blue runic progress arc inset along the umbo flange
    float prog_cov = progress_arc(p, 0.395 * sc, 0.015 * sc);
    vec3 prog_col = mix(accent, vec3(0.88, 0.98, 1.0), 0.30);
    lay(o, prog_col, prog_cov * open_fade);
    o.rgb += accent * prog_cov * 0.30 * (0.7 + 0.3 * rune_glow) * open_fade;

    // Domed hemispherical hammered-iron shield boss (umbo, 0.0 .. 0.368) - dark & high contrast for text_center
    float d_umbo = (r - umbo_r) * sc;
    if (d_umbo < 0.03) {
        vec2 uv_u = q / umbo_r;
        float r2 = min(dot(uv_u, uv_u), 0.98);
        float uz = sqrt(max(0.02, 1.0 - r2));
        vec3 N_umbo = normalize(vec3(
            uv_u.x * 0.78 + (peen_shade - 1.0) * 0.18,
            uv_u.y * 0.78 + (f3 - 0.5) * 0.14,
            uz
        ));
        float u_diff = max(dot(N_umbo, ldir), 0.0);
        float u_spec = pow(max(dot(N_umbo, half_v), 0.0001), 36.0);
        float u_fres = pow(max(1.0 - max(N_umbo.z, 0.0), 0.0001), 2.8);

        // Dark forged-iron dome guarantees crisp readability for frost-white text_center on any desktop
        vec3 umbo_col = iron_rim * (0.34 + 0.36 * u_diff) * (0.90 + 0.16 * peen_shade);
        umbo_col += accent * 0.14 * u_fres * (0.6 + 0.4 * rune_glow);
        umbo_col += vec3(0.72, 0.86, 0.98) * u_spec * 0.32;
        // Subtle etched circular runic groove near outer shoulder of umbo
        float dg = (r - 0.332) * 85.0;
        umbo_col += accent * exp(-dg * dg) * 0.28 * (0.5 + 0.5 * rune_glow);
        lay(o, umbo_col, cover(d_umbo) * open_fade);
    }

    return o;
}
