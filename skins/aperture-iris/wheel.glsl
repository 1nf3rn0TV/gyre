float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 0.00001 ? (x < 0.0 ? -0.00001 : 0.00001) : x);
}

vec2 rot2(vec2 v, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

float sd_hex(vec2 p, float r) {
    vec2 q = abs(p);
    return max(q.x * 0.8660254 + q.y * 0.5, q.y) - r;
}

vec3 anodized_metal(vec3 base_col, vec2 dir, vec2 ldir, float r, float spec_str, float grain_val) {
    float aniso = abs(dot(dir, vec2(-ldir.y, ldir.x)));
    float sheen = pow(max(1.0 - aniso, 0.0), 4.0);
    float lathe = 0.95 + 0.05 * sin(r * 260.0);
    float top_l = 0.62 + 0.38 * dot(dir, ldir);
    vec3 col = base_col * lathe * (0.64 + 0.44 * top_l) * (0.93 + 0.14 * grain_val);
    col += mix(base_col, vec3(0.95, 0.97, 1.0), 0.72) * sheen * spec_str;
    return col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.051, 0.059, 0.075);
    float vig = 1.0 - smoothstep(0.22, 1.85, r);
    vec3 col = base * (0.72 + 0.34 * vig);
    float tex = fbm(p * 4.2);
    col += vec3(0.012, 0.015, 0.020) * (tex - 0.5);
    float framing = 1.0 - smoothstep(0.0, 0.006, abs(r - 1.32));
    float ticks = smoothstep(0.92, 0.99, cos(safe_atan(p.x, p.y) * 24.0)) * smoothstep(1.26, 1.30, r) * (1.0 - smoothstep(1.34, 1.38, r));
    col += vec3(0.18, 0.15, 0.10) * clamp(framing * 0.35 + ticks * 0.5, 0.0, 1.0) * (1.0 - smoothstep(1.35, 1.75, r));
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68) {
        return o;
    }

    float open_c = clamp(open, 0.0, 1.0);
    float vis = smoothstep(0.0, 0.12, open);
    if (vis <= 0.001) {
        return o;
    }

    // Mechanical iris opens dynamically with `open`; keep barrel crisp and stable near open=1
    float body_scale = mix(0.62, 1.0, smoothstep(0.0, 0.85, open_c)) + max(open - 1.0, 0.0) * 0.045;
    vec2 q = p / max(body_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    // Exact match to [wheel]: open_turn = 0.6283, twist = 0.42
    float turn = (1.0 - open) * 0.6283 + 0.42 * (length(p) - 0.7);
    Slice s = slice_at(p, turn);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float taper = 1.0 - u * u;

    float barrel_turn = (1.0 - open) * 0.6283;
    float a = safe_atan(q.x, q.y) - barrel_turn;
    float aa = max(1.4 / max(radius, 1.0), 0.003);

    vec2 raw_l = mix(vec2(-0.56, 0.82), mouse * 0.82 + vec2(-0.18, 0.62), mouse_on * 0.65);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);
    float fade_out = 1.0 - smoothstep(1.36, 1.64, raw_r);

    // Seamless bead-blasted micro-texture in Cartesian space (zero branch-cut)
    float bead = fbm(q * 11.5);

    // 1. Soft studio drop shadow beneath cinema lens barrel
    float d_sh = raw_r - 1.10;
    float sh_alpha = (1.0 - smoothstep(-0.04, 0.34, d_sh)) * 0.48 * fade_out * vis;
    lay(o, vec3(0.015, 0.018, 0.025), sh_alpha);

    // 2. Protruding stainless bayonet mounting lugs (3x at 120 deg) & cinema focus/aperture grip ears
    float lug_a = mod(a + 1.04719755, 2.09439510) - 1.04719755;
    float d_bayonet = max((abs(lug_a) - 0.165) * safe_r, max(1.02 - r, r - 1.132)) - 0.012;
    float bay_cov = cover(d_bayonet);
    if (bay_cov > 0.001) {
        vec3 steel_base = vec3(0.62, 0.66, 0.72);
        vec3 bay_col = anodized_metal(steel_base, dir, ldir, r, 0.62, bead);
        float bevel = 1.0 - smoothstep(-0.018, 0.0, d_bayonet);
        bay_col *= 0.72 + 0.32 * bevel;
        float rim_hi = 1.0 - smoothstep(0.0, 0.010, abs(d_bayonet + 0.006));
        bay_col += vec3(0.95, 0.97, 1.0) * rim_hi * 0.30;
        // Countersunk mounting screw in each bayonet ear
        vec2 sc_p = vec2(lug_a * 1.088, r - 1.088);
        float sc_r = length(sc_p);
        float sc_m = cover(sc_r - 0.018);
        float sc_slot = 1.0 - smoothstep(0.002, 0.005, abs(sc_p.x * 0.707 - sc_p.y * 0.707));
        bay_col = mix(bay_col, mix(vec3(0.32, 0.35, 0.40), vec3(0.06, 0.07, 0.09), sc_slot), sc_m);
        lay(o, bay_col, bay_cov * vis);
    }

    // Tactile top cinema aperture finger-tab ear at 12 o'clock (hosts iconic red index dot)
    float top_a = safe_atan(sin(a), cos(a));
    float tab_hw = mix(0.145, 0.095, smoothstep(1.03, 1.155, r));
    float d_tab = max((abs(top_a) - tab_hw) * safe_r, max(1.01 - r, r - 1.155)) - 0.014;
    float tab_cov = cover(d_tab);
    if (tab_cov > 0.001) {
        vec3 tcol = anodized_metal(barrel * 1.25, dir, ldir, r, 0.45, bead);
        float ridge = 1.0 - smoothstep(0.0, 0.012, abs(d_tab + 0.008));
        tcol += vec3(0.70, 0.75, 0.84) * ridge * 0.25;
        if (red_dot) {
            vec2 dot_p = vec2(top_a * 1.095, r - 1.095);
            float dot_r = length(dot_p);
            float dot_bezel = cover(dot_r - 0.032);
            float dot_fill = cover(dot_r - 0.025);
            float dot_hi = 1.0 - smoothstep(0.0, 0.012, length(dot_p - vec2(-0.007, 0.008)));
            tcol = mix(tcol, vec3(0.74, 0.77, 0.82), dot_bezel);
            vec3 ruby = vec3(0.86, 0.09, 0.12) * (0.72 + 0.35 * (1.0 - clamp(dot_r / 0.025, 0.0, 1.0)));
            ruby += vec3(1.0, 0.78, 0.78) * dot_hi * 0.75;
            tcol = mix(tcol, ruby, dot_fill);
        }
        lay(o, tcol, tab_cov * vis);
    }

    // 3. Machined knurled outer focus/aperture grip barrel (r = 0.955 .. 1.072)
    float knurl_wave = cos(a * 72.0);
    float knurl_bump = 0.014 * clamp(knurling, 0.0, 1.5) * smoothstep(-0.2, 0.75, knurl_wave);
    float outer_barrel_r = 1.058 + knurl_bump + 0.016 * h_pop * taper;
    float d_barrel = max(0.950 - r, r - outer_barrel_r);
    float barrel_cov = cover(d_barrel);
    if (barrel_cov > 0.001) {
        float knurl_shade = 0.5 + 0.5 * sin(a * 72.0);
        float grip_band = smoothstep(1.022, 1.032, r);
        vec3 b_base = mix(barrel * 1.05, barrel * (0.68 + 0.62 * knurl_shade), grip_band * clamp(knurling, 0.0, 1.0));
        vec3 bcol = anodized_metal(b_base, dir, ldir, r, 0.38, bead);

        // Stepped recessed f-stop engraving ring (r = 0.956 .. 1.024)
        float ring_groove = 1.0 - smoothstep(0.0, 0.006, abs(r - 1.024));
        bcol = mix(bcol, vec3(0.04, 0.045, 0.055), ring_groove * 0.85);

        // Engraved f-stop calibration ticks (adapts cleanly to any count + 60 fine index marks)
        float stop_tick = 1.0 - smoothstep(0.004, 0.010, abs(s.angle) * safe_r);
        float half_tick = smoothstep(0.88, 0.98, cos(a * 36.0));
        float fine_tick = smoothstep(0.90, 0.98, cos(a * 72.0));
        float eng_band = smoothstep(0.964, 0.972, r) * (1.0 - smoothstep(1.012, 1.020, r));
        float fine_band = smoothstep(0.972, 0.978, r) * (1.0 - smoothstep(1.000, 1.008, r));

        // Depth-of-field hyperfocal colored scale arcs on barrel
        float dof_arc = (1.0 - smoothstep(0.0, 0.005, abs(r - 0.964))) * smoothstep(0.2, 0.5, abs(sin(a * 2.0)));
        vec3 dof_col = mix(coat_cyan, accent, smoothstep(-0.3, 0.3, sin(a * 3.0)));
        bcol = mix(bcol, dof_col, dof_arc * 0.55);

        // Crisp white/amber lacquer-filled f-stop ticks
        vec3 tick_c = mix(vec3(0.90, 0.88, 0.82), accent * 1.25, clamp(stop_tick + h * 0.8, 0.0, 1.0));
        float tick_m = clamp(stop_tick * eng_band * 0.95 + half_tick * eng_band * 0.55 + fine_tick * fine_band * 0.45, 0.0, 1.0);
        bcol = mix(bcol, tick_c, tick_m * 0.88);

        // Highlight picked f-stop bevel detent
        bcol = mix(bcol, mix(accent, vec3(1.0, 0.94, 0.76), 0.32), h * taper * (1.0 - grip_band) * 0.32);

        // Machined silver filter-thread inner chamfer lip (r = 0.954)
        float silver_lip = 1.0 - smoothstep(0.0, 0.009, abs(r - 0.954));
        bcol = mix(bcol, vec3(0.76, 0.80, 0.86) * (0.75 + 0.35 * dot(dir, ldir)), silver_lip * 0.85);
        lay(o, bcol, barrel_cov * vis);
    }

    // 4. Center Multi-Coated Aspherical Optical Glass Lens Element (visible through iris opening)
    // Dynamic aperture opening radius: closes tightly at open=0, opens to 0.418 at open=1
    float iris_inner_r = mix(0.14, 0.418, smoothstep(0.08, 0.96, open_c)) + max(open - 1.0, 0.0) * 0.015;
    float glass_cov = cover(r - (iris_inner_r + 0.025));
    if (glass_cov > 0.001) {
        float nr = clamp(r / max(iris_inner_r, 0.05), 0.0, 1.0);
        // Spherical barrel-lens distortion of backdrop()
        vec2 refr_p = p * (0.72 + 0.22 * sq(nr));
        vec3 bg_lens = backdrop(refr_p, 0.07);

        // Deep dark multi-coated optical glass throat (guarantees high contrast for text_center on #000 and #fff)
        vec3 cavity = vec3(0.020, 0.026, 0.042);
        // Subtle internal anti-reflection baffle rings inside barrel depth
        float baffle = 1.0 - smoothstep(0.0, 0.010, abs(fract(nr * 3.5) - 0.5) * 0.14);
        cavity += vec3(0.018, 0.022, 0.032) * baffle * smoothstep(0.35, 0.95, nr);

        // Blend refracted desktop softly (~16%) so bright white desktops never wash out text_center
        vec3 glass_col = mix(cavity, bg_lens * vec3(0.45, 0.55, 0.72) * 0.38 + cavity, 0.24);

        // Curved Zeiss/Leica multi-layer AR coating reflections (teal + violet crescents reacting to mouse)
        vec2 coat_c1 = ldir * 0.18;
        vec2 coat_c2 = -ldir * 0.21;
        float arc1 = (1.0 - smoothstep(0.02, 0.14, abs(length(q - coat_c1) - 0.27))) * smoothstep(0.0, 0.7, dot(dir, ldir));
        float arc2 = (1.0 - smoothstep(0.02, 0.12, abs(length(q - coat_c2) - 0.24))) * smoothstep(0.0, 0.7, dot(dir, -ldir));
        float fresnel_g = pow(max(nr, 0.0), 3.0);
        glass_col += coat_cyan * (arc1 * 0.22 + fresnel_g * 0.10) * (0.55 + 0.45 * clamp(flare_amt, 0.0, 1.5));
        glass_col += coat_violet * (arc2 * 0.24 + fresnel_g * 0.09) * (0.55 + 0.45 * clamp(flare_amt, 0.0, 1.5));

        // Inner bevel shadow cast by overlapping iris blade tips onto glass
        float throat_ao = smoothstep(iris_inner_r - 0.055, iris_inner_r + 0.005, r);
        glass_col *= 1.0 - 0.55 * throat_ao;

        lay(o, glass_col, glass_cov * vis);
    }

    // 5. Twisted Overlapping Matte-Black Anodized Aperture Shutter Blades (r = iris_inner_r .. 0.954)
    // Slight polygonal chord lift per blade tip (tapered to 0 at divider u=1 so blades never shear)
    float chord_lift = 0.016 * taper * (1.0 - 0.35 * open_c);
    float blade_in = iris_inner_r - chord_lift;
    float d_blades = max(blade_in - r, r - 0.954);
    float blades_cov = cover(d_blades);
    if (blades_cov > 0.001) {
        // Overlapping shingle geometry: s.angle goes from -0.5*width (leading raised edge) to +0.5*width (tucked under edge)
        float lead_dist = (s.angle + 0.5 * s.width) * safe_r;
        float tuck_dist = (0.5 * s.width - s.angle) * safe_r;
        float across = clamp((s.angle / max(s.width, 0.0001)) + 0.5, 0.0, 1.0);

        // Matte-black micro-bead anodized steel base with subtle stamped mechanical rib
        float blade_tilt = 0.88 + 0.20 * across;
        float stamped_rib = 1.0 - smoothstep(0.003, 0.012, abs(r - 0.545));
        vec3 dark_blade = anodized_metal(barrel * 0.82 * blade_tilt, dir, ldir, r, 0.18, bead);
        dark_blade *= 0.94 + 0.08 * stamped_rib;
        // Faint multi-coated cyan/violet bounce reflection along outer concave blade edge
        dark_blade += mix(coat_cyan, coat_violet, 0.5 + 0.5 * dot(dir, ldir)) * smoothstep(0.84, 0.95, r) * 0.06;

        // Picked blade: illuminated warm golden brushed-brass studio backlight (high contrast for #161108 text_picked)
        vec3 lit_base = mix(accent, vec3(0.98, 0.92, 0.74), 0.48);
        vec3 lit_blade = anodized_metal(lit_base, dir, ldir, r, 0.34, bead);
        lit_blade = mix(lit_blade, vec3(0.97, 0.88, 0.64), 0.32);

        vec3 blade_col = mix(dark_blade, lit_blade, h);

        // Cast drop-shadow from the neighboring blade overlapping onto our tucked edge
        float overlap_sh = 1.0 - smoothstep(0.004, 0.048, tuck_dist);
        blade_col *= mix(1.0, 0.42, overlap_sh * (1.0 - 0.55 * h));

        // Crisp machined specular bevel glint along the raised leading blade edge
        float lead_bevel = 1.0 - smoothstep(0.001, 0.011, lead_dist);
        vec3 edge_spec = mix(vec3(0.62, 0.68, 0.78), vec3(1.0, 0.96, 0.84), 0.45 + 0.45 * h);
        blade_col = mix(blade_col, edge_spec, lead_bevel * 0.58);

        // Micro razor seam line separating overlapping leaves
        float seam_d = min(lead_dist, tuck_dist);
        float seam_dark = 1.0 - smoothstep(0.001, 0.005 + aa, seam_d);
        blade_col = mix(blade_col, vec3(0.025, 0.028, 0.036), seam_dark * 0.82);

        // Machined pivot-pin dimple tucked near outer track of each blade (r = 0.885, slightly off-center)
        vec2 pin_p = vec2((s.angle + 0.16 * s.width) * 0.885, r - 0.885);
        float pin_r = length(pin_p);
        float pin_m = cover(pin_r - 0.018);
        float pin_ring = 1.0 - smoothstep(0.0, 0.005, abs(pin_r - 0.017));
        vec3 pin_col = mix(vec3(0.28, 0.31, 0.36), vec3(0.58, 0.46, 0.22), h);
        blade_col = mix(blade_col, pin_col, pin_m * 0.72);
        blade_col += vec3(0.75, 0.78, 0.85) * pin_ring * 0.22;

        // Crisp beveled inner cutting tip of every aperture blade
        float tip_hi = 1.0 - smoothstep(0.0, 0.011, abs(r - (blade_in + 0.005)));
        blade_col += mix(vec3(0.58, 0.66, 0.76), vec3(1.0, 0.94, 0.78), h) * tip_hi * 0.36;

        // Outer barrel overhang ambient occlusion
        float outer_ao = smoothstep(0.915, 0.954, r);
        blade_col *= 1.0 - 0.32 * outer_ao;

        lay(o, blade_col, blades_cov * vis);
    }

    // 6. Optical focus-scale progress arc nested along the iris aperture rim
    float prog_r = (iris_inner_r + 0.004) * body_scale;
    float prog_cov = progress_arc(p, prog_r, 0.016 * body_scale);
    if (prog_cov > 0.001) {
        vec3 prog_col = mix(accent, coat_cyan, 0.35);
        lay(o, prog_col, prog_cov * vis);
        o.rgb += prog_col * prog_cov * 0.35 * open_c * fade_out;
    }

    // 7. Polychromatic Multi-Coated Optical Lens Flare & Anamorphic Streak
    if (flare_amt > 0.01) {
        float drift = time * speed * 0.35;
        vec2 auto_src = vec2(cos(drift + 0.9), sin(drift + 0.9)) * 0.72;
        vec2 flare_src = mix(auto_src, clamp(mouse, vec2(-1.1), vec2(1.1)) * 0.85, mouse_on * 0.85);
        float fl_scale = flare_amt * 0.24 * open_c * fade_out;

        // Hexagonal optical ghost bokeh discs aligned on the lens axis
        vec2 g1_p = q - flare_src * 0.38;
        vec2 g2_p = q + flare_src * 0.52;
        vec2 g3_p = q + flare_src * 0.92;
        float g1 = (1.0 - smoothstep(0.0, 0.045, sd_hex(rot2(g1_p, 0.3), 0.095))) * smoothstep(0.04, 0.11, length(g1_p));
        float g2 = (1.0 - smoothstep(0.0, 0.035, sd_hex(rot2(g2_p, -0.4), 0.125))) * smoothstep(0.07, 0.14, length(g2_p));
        float g3 = 1.0 - smoothstep(0.0, 0.045, sd_hex(rot2(g3_p, 0.2), 0.065));

        // Subtle horizontal anamorphic cyan lens streak across center optical glass
        float anam = exp(-abs(q.y - flare_src.y * 0.18) * 32.0) * exp(-abs(q.x) * 1.9) * (1.0 - smoothstep(0.32, 0.98, r));

        // Keep flare gentle over the text label ring (r = 0.58..0.86) so contrast remains crisp
        float label_guard = 1.0 - 0.65 * smoothstep(0.55, 0.66, r) * (1.0 - smoothstep(0.78, 0.90, r));
        vec3 flare_col = coat_cyan * (g1 * 0.65 + anam * 0.75) + coat_violet * (g2 * 0.60) + accent * (g3 * 0.70);
        o.rgb += flare_col * fl_scale * label_guard;
    }

    return o;
}
