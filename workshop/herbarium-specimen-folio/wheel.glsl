const float OPEN_TURN = 0.2618;
const float R_OUT = 1.000;
const float R_RULE_IN = 0.950;
const float R_CORE = 0.415;

float sq(float x) {
    return x * x;
}

float safe_atan(vec2 q) {
    return atan(q.y, abs(q.x) + abs(q.y) < 0.00001 ? 0.00001 : q.x);
}

float sd_box(vec2 p, vec2 b) {
    vec2 q = abs(p) - b;
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0);
}

vec3 ground(vec2 p) {
    vec3 base = vec3(0.078, 0.114, 0.094);
    float weave_x = sin(p.x * 160.0) * 0.5 + 0.5;
    float weave_y = sin(p.y * 160.0) * 0.5 + 0.5;
    float cloth = (weave_x * 0.5 + weave_y * 0.5 - 0.5) * 0.012;
    vec2 grid_f = abs(fract(p * 2.5 + 0.5) - 0.5);
    float rule_g = 1.0 - smoothstep(0.0, 0.006, min(grid_f.x, grid_f.y));
    float vig = smoothstep(0.2, 2.2, length(p));
    vec3 col = base + vec3(cloth) + vec3(0.020, 0.028, 0.022) * rule_g;
    col *= 1.0 - 0.18 * vig;
    return col;
}

float ginkgo_sdf(vec2 local_ar, float fan_hw) {
    // local_ar.x = signed slice angle, local_ar.y = radius
    float r = local_ar.y;
    float a = local_ar.x;
    float r_base = 0.778;
    float r_span = 0.148;
    float t = clamp((r - r_base) / r_span, 0.0, 1.0);
    // Fan expands cleanly from petiole base to twin-lobed outer rim
    float half_w = fan_hw * (0.14 + 0.86 * smoothstep(0.0, 0.82, t));
    float an = abs(a) / max(half_w, 0.0001);

    // Classic biloba central cleft notch and subtle scalloped margin
    float cleft = 0.026 * exp(-sq(an / 0.17));
    float scallop = 0.0045 * cos(an * 15.70796) * smoothstep(0.15, 0.95, an);
    float dome = 0.014 * (1.0 - sq(min(an, 1.0)));
    float r_top = 0.922 + dome - cleft + scallop;

    float d_top = r - r_top;
    float d_bot = r_base - r;
    float d_side = (abs(a) - half_w) * max(r, 0.5);
    float d_leaf = max(max(d_top, d_bot), d_side);

    // Delicate inner petiole stem below label zone
    float stem_r = clamp(r, 0.436, 0.506);
    float stem_curve = 0.012 * sin((stem_r - 0.436) * 42.0);
    float d_stem = length(vec2((a - stem_curve) * max(r, 0.45), r - stem_r)) - 0.0042;
    return min(d_leaf, d_stem);
}

float ginkgo_veins(vec2 local_ar, float fan_hw) {
    float r = local_ar.y;
    float an = local_ar.x / max(fan_hw, 0.0001);
    float t = clamp((r - 0.778) / 0.148, 0.0, 1.0);
    // Dichotomous radiating veins doubling in frequency toward margin
    float v1 = abs(sin(an * 18.84955 + 0.18 * sin(t * 6.28318)));
    float v2 = abs(sin(an * 37.69911 - 0.12 * t));
    float primary = 1.0 - smoothstep(0.0, 0.24, v1);
    float secondary = (1.0 - smoothstep(0.0, 0.26, v2)) * smoothstep(0.28, 0.78, t);
    float ribs = max(primary * 0.85, secondary * 0.55);
    return ribs * smoothstep(0.0, 0.18, t) * (1.0 - smoothstep(0.88, 1.0, t));
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    float appear = smoothstep(0.0, 0.14, open);
    if (r > 1.68 || appear <= 0.0001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(p, turn);

    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);
    float d_div = sin(max(half_w - abs(s.angle), 0.0)) * r;

    float h = clamp(s.heat, 0.0, 1.0);
    float ang = safe_atan(p);
    vec2 rad_dir = p / max(r, 0.0001);
    vec2 light_dir = normalize(vec2(-0.56, 0.83));

    // Soft museum sheet drop shadow so paper lifts cleanly on both light and dark desktops
    vec2 p_sh = p - vec2(0.014, -0.022);
    float d_sh = length(p_sh) - R_OUT;
    float sh_alpha = (1.0 - smoothstep(-0.02, 0.16, d_sh)) * 0.34 * appear * fade_out;
    lay(o, vec3(0.03, 0.05, 0.04), sh_alpha);

    // Subtle crisp ambient contact shadow around rim
    float rim_contact = (1.0 - smoothstep(0.0, 0.032, r - R_OUT)) * smoothstep(R_OUT - 0.01, R_OUT, r);
    lay(o, vec3(0.04, 0.06, 0.05), rim_contact * 0.22 * appear * fade_out);

    // Base warm rag paper disc (r <= R_OUT)
    float disc_m = cover(r - R_OUT);
    if (disc_m > 0.0001) {
        // Restrained cotton-rag cold-press paper texture (periodic in polar space)
        vec2 p_tex = p * 18.0;
        float n1 = noise(p_tex) - 0.5;
        float n2 = noise(p_tex * 2.7 + vec2(11.3, 4.7)) - 0.5;
        float fiber = (n1 * 0.65 + n2 * 0.35) * 0.042 * paper_grain;
        float warm_vig = smoothstep(0.42, 0.99, r) * 0.055;
        float lit = dot(rad_dir, light_dir) * 0.018;

        vec3 rag = paper_col * (1.0 - warm_vig + lit) + vec3(fiber * 1.05, fiber * 0.98, fiber * 0.84);
        rag = clamp(rag, 0.0, 1.0);

        // Clean specimen interior mask (bounded inside ink rules and radial dividers)
        float in_bed_r = cover(r - (R_RULE_IN - 0.004)) * cover((R_CORE + 0.006) - r);
        float in_bed_div = cover(0.0048 - d_div);
        float bed_mask = in_bed_r * in_bed_div;

        // Forest-emerald botanical wash on picked sector (calm, high-contrast for text_picked)
        float pick_fill = h * bed_mask;
        // Subtle watercolor capillary edge tint near sector borders (away from label center)
        float edge_cap = (1.0 - smoothstep(0.0, 0.055, d_div)) + smoothstep(0.87, 0.945, r) + (1.0 - smoothstep(0.42, 0.48, r));
        vec3 emerald_bed = mix(accent, accent * 0.78, clamp(edge_cap * 0.35, 0.0, 0.45));
        emerald_bed += vec3(fiber * 0.55) + vec3(0.02, 0.035, 0.025) * dot(rad_dir, light_dir);

        vec3 surf = mix(rag, emerald_bed, pick_fill);

        // Subtle embossed pressed ginkgo fan-leaf specimen per slice (clear of label_radius)
        float fan_hw = min(0.36 * s.width, 0.29);
        vec2 lar = vec2(s.angle, r);
        float d_leaf = ginkgo_sdf(lar, fan_hw);
        float leaf_fill = cover(d_leaf) * bed_mask;

        if (leaf_fill > 0.0001 && vein_depth > 0.001) {
            // Directional blind-emboss relief via tight analytical offset
            vec2 off_ar = vec2(s.angle - 0.0045, r + 0.0045);
            float d_leaf_hi = ginkgo_sdf(off_ar, fan_hw);
            float emboss_edge = clamp((d_leaf_hi - d_leaf) * 32.0, -1.0, 1.0) * vein_depth;
            float veins = ginkgo_veins(lar, fan_hw) * vein_depth;

            // Unpicked: muted sage botanical wash + blind emboss into paper
            vec3 sage_wash = mix(surf, sage_col, clamp(0.18 * vein_depth, 0.0, 0.32));
            sage_wash += vec3(0.045, 0.042, 0.032) * emboss_edge;
            sage_wash = mix(sage_wash, mix(sage_col, ink_col, 0.35), clamp(veins * 0.24, 0.0, 0.42));

            // Picked: pale gilded sage-parchment botanical silhouette on deep emerald
            vec3 picked_leaf = mix(surf, mix(paper_col, sage_col, 0.42), clamp(0.16 * vein_depth, 0.0, 0.28));
            picked_leaf += vec3(0.05, 0.06, 0.04) * emboss_edge;
            picked_leaf = mix(picked_leaf, mix(paper_col, vec3(0.84, 0.78, 0.56), 0.45), clamp(veins * 0.34, 0.0, 0.50));

            surf = mix(surf, mix(sage_wash, picked_leaf, h), leaf_fill);
        }

        // Crisp subtle leaf outline hairline
        float leaf_line = (1.0 - smoothstep(0.0, 0.0032 + px, abs(d_leaf))) * bed_mask * clamp(vein_depth, 0.0, 1.0);
        vec3 outline_col = mix(mix(sage_col, ink_col, 0.42), mix(paper_col, sage_col, 0.3), h);
        surf = mix(surf, outline_col, leaf_line * 0.32);

        // Outer margin emerald-gold indicator ribbon on picked slice (tapered cleanly to 0 at dividers)
        float margin_band = cover(r - (R_OUT - 0.012)) * cover((R_RULE_IN + 0.008) - r);
        float margin_pick = margin_band * h * edge_taper;
        vec3 margin_hi = mix(accent, vec3(0.76, 0.67, 0.42), 0.28);
        surf = mix(surf, margin_hi, margin_pick * 0.88);

        // Archival thin iron-gall ink rules (completely symmetric and slice-independent)
        float rule_outer = 1.0 - smoothstep(0.0022, 0.0046 + px, abs(r - (R_OUT - 0.004)));
        float rule_inner = 1.0 - smoothstep(0.0018, 0.0040 + px, abs(r - R_RULE_IN));
        float rule_div = (1.0 - smoothstep(0.0016, 0.0038 + px, d_div)) * cover(r - R_RULE_IN) * cover(R_CORE - r);

        // Fine archival registration ticks in outer margin at each divider
        float reg_tick = (1.0 - smoothstep(0.0014, 0.0034 + px, d_div))
            * cover(r - (R_OUT - 0.014)) * cover((R_RULE_IN + 0.012) - r);

        // Subtle mid-margin reference dots on each slice midline (tapered inside slice)
        float ink_rules = max(max(rule_outer, rule_inner), max(rule_div, reg_tick * 0.78));
        surf = mix(surf, ink_col, clamp(ink_rules * 0.86, 0.0, 1.0));

        // Neat archival gummed linen mounting tape tabs straddling outer & inner borders
        if (linen_tabs) {
            float tab_hw = min(0.068, 0.28 * s.width * R_RULE_IN);
            vec2 tab_top_p = vec2(s.angle * R_RULE_IN, r - (R_RULE_IN - 0.002));
            float d_tab_top = sd_box(tab_top_p, vec2(tab_hw, 0.0145));

            float tab_bot_hw = min(0.044, 0.26 * s.width * 0.440);
            vec2 tab_bot_p = vec2(s.angle * 0.440, r - 0.440);
            float d_tab_bot = sd_box(tab_bot_p, vec2(tab_bot_hw, 0.0105));

            float d_tab = min(d_tab_top, d_tab_bot);
            float tab_m = cover(d_tab) * cover(0.008 - d_div);
            float tab_sh = (1.0 - smoothstep(0.0, 0.010, d_tab - 0.001)) * (1.0 - tab_m) * cover(0.008 - d_div);

            // Soft contact shadow under linen tape
            surf = mix(surf, ink_col * 0.75, tab_sh * 0.20);

            if (tab_m > 0.0001) {
                float lw_a = sin(s.angle * 420.0) * 0.5 + 0.5;
                float lw_r = sin(r * 460.0) * 0.5 + 0.5;
                float linen_tex = (lw_a * 0.5 + lw_r * 0.5 - 0.5) * 0.045;
                vec3 tape_col = mix(paper_col, vec3(0.84, 0.78, 0.64), 0.48) + vec3(linen_tex);
                // Semi-translucent gummed archival tape shows faint ink rule through it
                vec3 tape_blend = mix(surf, tape_col, 0.80);
                float tab_edge = 1.0 - smoothstep(0.0, 0.0024 + px, abs(d_tab));
                tape_blend = mix(tape_blend, mix(ink_col, tape_col, 0.55), tab_edge * 0.55);
                surf = mix(surf, tape_blend, tab_m);
            }
        }

        // Crisp dark iron-gall outer edge stroke so paper never washes out on white desktops
        float edge_stroke = 1.0 - smoothstep(0.0, 0.0042 + px, abs(r - (R_OUT - 0.0015)));
        surf = mix(surf, ink_col, edge_stroke * 0.88);

        lay(o, surf, disc_m * appear);
    }

    // Center archival specimen seal medallion (0.0 .. R_CORE, 100% opaque for text_center)
    float core_m = cover(r - R_CORE);
    if (core_m > 0.0001) {
        vec3 seal_dark = mix(ink_col, accent * 0.42, 0.42);
        float seal_rad = smoothstep(0.0, R_CORE, r);
        float seal_tex = (noise(p * 26.0) - 0.5) * 0.022 * paper_grain;
        vec3 core_col = seal_dark * (1.06 - 0.14 * seal_rad) + vec3(seal_tex);
        core_col += vec3(0.022, 0.032, 0.026) * dot(rad_dir, light_dir);

        // Crisp double archival seal rules framing the center well
        float seal_rim = 1.0 - smoothstep(0.0022, 0.0045 + px, abs(r - (R_CORE - 0.004)));
        float seal_in = 1.0 - smoothstep(0.0016, 0.0036 + px, abs(r - (R_CORE - 0.026)));
        vec3 rule_cream = mix(paper_col, vec3(0.86, 0.79, 0.60), 0.35);

        // Fine botanical compass hairlines tucked neatly between r=0.365 and r=0.386
        float tick_band = cover(r - 0.386) * cover(0.368 - r);
        float ticks = smoothstep(0.92, 0.99, abs(cos(ang * 12.0))) * tick_band;

        core_col = mix(core_col, rule_cream, clamp(seal_rim * 0.85 + seal_in * 0.55 + ticks * 0.28, 0.0, 1.0));
        lay(o, core_col, core_m * appear);
    }

    // Integrated archival brass-parchment progress arc along the specimen seal collar
    float prog = progress_arc(p, R_CORE - 0.015, 0.013);
    if (prog > 0.0001) {
        vec3 prog_col = mix(paper_col, vec3(0.88, 0.77, 0.46), 0.55);
        lay(o, prog_col, prog * appear);
    }

    return o;
}
