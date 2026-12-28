vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = mix(vec3(0.032, 0.038, 0.068), vec3(0.020, 0.025, 0.048), smoothstep(0.0, 1.6, r));
    float dust = noise(p * 2.1 + vec2(3.4, -1.8)) * 0.65 + noise(p * 4.7 - vec2(2.2, 4.1)) * 0.35;
    col += mix(vec3(0.014, 0.024, 0.045), vec3(0.055, 0.032, 0.010), dust) * 0.35 * (1.0 - smoothstep(0.3, 1.9, r));

    vec2 g1 = p * 20.0;
    vec2 id1 = floor(g1);
    vec2 f1 = fract(g1) - 0.5;
    float h1 = hash(id1 + vec2(7.1, 13.3));
    if (h1 > 0.86) {
        vec2 off = vec2(hash(id1 + vec2(19.2, 3.7)), hash(id1 + vec2(5.9, 27.1))) - 0.5;
        float d = length(f1 - off * 0.6);
        float tw = 0.55 + 0.45 * sin(time * 1.5 + h1 * 42.0);
        vec3 scol = mix(vec3(0.78, 0.88, 1.0), vec3(1.0, 0.88, 0.66), fract(h1 * 19.7));
        col += scol * (1.0 - smoothstep(0.0, 0.10, d)) * tw * 0.65;
    }

    vec2 g2 = p * 36.0 + vec2(11.3, 5.7);
    vec2 id2 = floor(g2);
    vec2 f2 = fract(g2) - 0.5;
    float h2 = hash(id2 + vec2(41.2, 9.8));
    if (h2 > 0.90) {
        col += vec3(0.80, 0.86, 0.98) * (1.0 - smoothstep(0.0, 0.08, length(f2))) * 0.38;
    }
    return col;
}

float sq(float x) {
    return x * x;
}

float safe_ang(vec2 v) {
    vec2 q = length(v) < 0.0001 ? vec2(0.0, 1.0) : v;
    return atan(q.x, q.y + 0.000001);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

// Flat-top hexagonal lattice returning: xy = local coords, z = edge distance (0 at hex border), w = cell hash
vec4 hex_grid(vec2 p) {
    vec2 s = vec2(1.0, 1.7320508);
    vec2 h = s * 0.5;
    vec2 a = mod(p, s) - h;
    vec2 b = mod(p - h, s) - h;
    vec2 gv = dot(a, a) < dot(b, b) ? a : b;
    vec2 id = p - gv;
    vec2 ap = abs(gv);
    float edge_d = 0.5 - max(dot(ap, normalize(s)), ap.x);
    float cid = hash(floor(id * 2.0 + 0.5));
    return vec4(gv, edge_d, cid);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float open_fade = clamp(open, 0.0, 1.0);
    float fade_in = smoothstep(0.0, 0.24, open);
    float outer_fade = 1.0 - smoothstep(1.36, 1.64, r);
    float t_flow = time * speed;

    float sc = mix(0.45, 1.0, open);
    vec2 q = p / max(sc, 0.001);
    float qr = length(q);
    float ang = safe_ang(q);

    Slice s = slice_at(p, (1.0 - open) * 0.5236);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float taper = 1.0 - u * u;

    // Mouse steering vector for directional solar reflection and truss tilt
    vec2 ldir = normalize(vec2(-0.42, 0.68));
    if (mouse_on > 0.5) {
        vec2 mdir = mouse;
        float ml = length(mdir);
        if (ml > 0.02) {
            ldir = normalize(mix(ldir, mdir / ml, 0.65));
        }
    }

    // 1. Inclined orbital megastructure trusses & orbiting collector statites (behind and extending past outer belt)
    if (orbital_rings) {
        float ring_body = 0.0;
        float ring_glow = 0.0;
        float drone_glow = 0.0;
        for (int i = 0; i < 3; i++) {
            float fi = float(i);
            float tilt = 0.42 + fi * 1.0472 + t_flow * (0.045 - fi * 0.015);
            vec2 rq = rot2(tilt) * q;
            float rx = 1.19 + 0.035 * fi;
            float ry = 0.54 + 0.14 * fi;
            vec2 ep = vec2(rq.x / rx, rq.y / ry);
            float el = length(ep);
            float approx_d = abs(el - 1.0) * min(rx, ry);
            float back_mask = smoothstep(0.90, 1.03, qr);

            float truss = (1.0 - smoothstep(0.006, 0.017, approx_d)) * back_mask;
            float strut_tick = 0.55 + 0.45 * sin(safe_ang(ep) * 28.0 + fi * 2.0);
            ring_body = max(ring_body, truss * (0.65 + 0.35 * strut_tick));
            ring_glow += exp(-sq(approx_d / 0.022)) * back_mask * 0.32;

            // Orbiting collector statite beacons along each orbital plane
            for (int j = 0; j < 2; j++) {
                float orb_a = t_flow * (0.38 + 0.12 * fi) * (j == 0 ? 1.0 : -0.82) + fi * 2.1 + float(j) * 3.14159;
                vec2 dp = vec2(cos(orb_a) * rx, sin(orb_a) * ry);
                float dd = length(rq - dp);
                float statite = exp(-sq(dd / 0.026)) * smoothstep(0.88, 1.00, qr);
                drone_glow += statite * 0.85;
            }
        }
        vec3 truss_col = mix(vec3(0.18, 0.14, 0.08), accent, 0.62);
        lay(o, vec3(0.02, 0.025, 0.04), clamp(ring_body * 0.95, 0.0, 1.0) * 0.72 * fade_in * outer_fade);
        lay(o, truss_col, clamp(ring_body, 0.0, 1.0) * 0.88 * fade_in * outer_fade);
        o.rgb += mix(plasma_col, accent, 0.65) * (ring_glow * 0.38 + drone_glow * 0.75) * open_fade * outer_fade;
    }

    // 2. Faceted Dyson collector array silhouette (stepped trapezoidal solar-sail wings per slice)
    // Wing flares gently along slice center and deploys smoothly on hover, tapered to 0 at dividers
    float wing_profile = smoothstep(0.18, 0.82, 1.0 - u);
    float outer_wing_step = 0.048 * wing_profile * (1.0 - smoothstep(0.75, 0.98, u));
    float notch = 0.018 * exp(-sq(u / 0.12));
    float outer_r = 0.975 + outer_wing_step - notch + 0.055 * h_pop * taper;
    float inner_r = 0.435;

    // Slight faceted outer rim silhouette using 6-fold collector truss chamfer per sector
    float facet_wave = 0.008 * cos(u * 6.2831853) * taper;
    outer_r += facet_wave;

    float d_outer = qr - outer_r;
    float d_inner = inner_r - qr;
    float d_ring = max(d_outer, d_inner);
    float ring_mask = cover(d_ring);

    // Crisp drop-shadow halo framing the megastructure against bright white desktops
    float frame_shadow = (1.0 - smoothstep(-0.01, 0.11, d_outer)) * smoothstep(inner_r - 0.05, inner_r + 0.02, qr);
    lay(o, vec3(0.015, 0.020, 0.032), frame_shadow * (desktop ? 0.66 : 0.44) * fade_in * outer_fade);

    // 3. Interlocking golden photovoltaic hexagonal panel lattice
    vec2 hex_uv = rot2(t_flow * 0.025) * q * hex_scale;
    vec4 hx = hex_grid(hex_uv);
    float hex_edge = hx.z;
    float hex_id = hx.w;
    float rail_mask = 1.0 - smoothstep(0.035, 0.095, hex_edge);
    float cell_bevel = smoothstep(0.06, 0.18, hex_edge) * (1.0 - smoothstep(0.20, 0.36, hex_edge));

    // Per-hex micro-tilted mirror normal for realistic faceted solar-panel glints
    vec2 tile_tilt = vec2(hash(vec2(hex_id * 37.1, 11.3)), hash(vec2(hex_id * 19.7, 53.9))) - 0.5;
    vec3 hnorm = normalize(vec3(hx.xy * 0.42 + tile_tilt * 0.38, 0.88));
    vec3 lvec = normalize(vec3(ldir, 0.58));
    vec3 hvec = normalize(lvec + vec3(0.0, 0.0, 1.0));
    float spec_hex = pow(max(dot(hnorm, hvec), 0.0), 18.0);
    float diff_hex = max(dot(hnorm, lvec), 0.0);

    // Subtle silicon wafer micro-grid inside each photovoltaic hexagon
    float wafer_lines = 1.0 - smoothstep(0.0, 0.12, abs(fract(hx.x * 4.0) - 0.5));
    float cell_tone = 0.72 + 0.28 * hex_id;

    // Unpicked solar panel: deep dark photovoltaic silicon with crisp golden titanium hex frames
    vec3 gold_metal = mix(accent, vec3(1.0, 0.93, 0.72), 0.32 * diff_hex + 0.55 * spec_hex);
    vec3 gold_shadow = accent * vec3(0.42, 0.32, 0.14);
    vec3 rail_col = mix(gold_shadow, gold_metal, 0.45 + 0.55 * diff_hex);

    // Keep label_radius = 0.72 well-shielded dark silicon on unpicked slices for > 11:1 text contrast
    float label_band = exp(-sq((qr - 0.72) / 0.13));
    vec3 cell_dark = panel_col * (0.62 + 0.32 * cell_tone);
    cell_dark += mix(vec3(0.04, 0.08, 0.14), accent * 0.24, 0.35) * wafer_lines * 0.24;
    cell_dark += accent * spec_hex * (0.28 - 0.12 * label_band);
    cell_dark += accent * cell_bevel * 0.12;

    float rail_weight = rail_mask * (0.86 - 0.34 * label_band);
    vec3 unpicked_col = mix(cell_dark, rail_col, rail_weight);

    // 4. Radial plasma energy conduits along slice centers & toroidal bus rings
    float center_d = abs(s.angle) * max(qr, 0.35);
    float conduit_trough = 1.0 - smoothstep(0.012, 0.030, center_d);
    float conduit_core = 1.0 - smoothstep(0.002, 0.010, center_d);
    float conduit_span = smoothstep(inner_r + 0.01, inner_r + 0.06, qr) * (1.0 - smoothstep(outer_r - 0.06, outer_r - 0.01, qr));
    float conduit_mask = conduit_span * (1.0 - 0.82 * label_band * (1.0 - 0.45 * h));

    // Animated outward plasma packets surging from the star core into the collector
    float surge_wave = 0.5 + 0.5 * sin(qr * 28.0 - t_flow * (3.2 + 5.0 * h));
    float surge_pulse = pow(max(surge_wave, 0.0), 3.0);

    // Toroidal energy collector manifold rings at inner and outer collector edges
    float inner_manifold = exp(-sq((qr - (inner_r + 0.032)) / 0.016));
    float outer_manifold = exp(-sq((qr - (outer_r - 0.028)) / 0.016));

    // Unpicked conduits show subtle warm golden-amber power trace
    unpicked_col = mix(unpicked_col, vec3(0.05, 0.06, 0.09), conduit_trough * conduit_mask * 0.72);
    unpicked_col += mix(plasma_col, accent, 0.6) * conduit_core * conduit_mask * (0.28 + 0.32 * surge_pulse);
    unpicked_col = mix(unpicked_col, rail_col, clamp(inner_manifold * 0.55 + outer_manifold * 0.65, 0.0, 1.0));

    // 5. Picked Sector: Energized solar-gold collector array fed by blazing plasma surge!
    // Bright golden metallic collector face guarantees high (>10:1) contrast with dark text_picked
    vec3 picked_cell = mix(accent, vec3(1.0, 0.94, 0.74), 0.36 + 0.28 * label_band + 0.22 * spec_hex);
    picked_cell = mix(picked_cell, mix(plasma_col, accent, 0.55), 0.18 * (1.0 - cell_tone));
    vec3 picked_rail = mix(accent * 0.65, vec3(1.0, 0.97, 0.86), 0.55 + 0.35 * diff_hex);
    vec3 picked_col = mix(picked_cell, picked_rail, rail_mask * 0.68);
    picked_col = mix(picked_col, vec3(1.0, 0.98, 0.88), conduit_core * conduit_span * (0.42 + 0.45 * surge_pulse) * (1.0 - 0.65 * label_band));

    // Structural gilded bevel borders along slice dividers (works cleanly for count 2..12)
    float div_d = max(0.5 * s.width - abs(s.angle), 0.0) * max(qr, 0.35);
    float div_seam = 1.0 - smoothstep(0.005, 0.020, div_d);
    float div_bevel = 1.0 - smoothstep(0.002, 0.011, abs(div_d - 0.016));

    vec3 sector_col = mix(unpicked_col, picked_col, h);
    sector_col = mix(sector_col, vec3(0.03, 0.04, 0.06), div_seam * (1.0 - 0.55 * h) * 0.86);
    sector_col = mix(sector_col, gold_metal, div_bevel * (0.55 + 0.42 * h));

    // Crisp outer chamfered golden truss lip
    float rim_bevel = 1.0 - smoothstep(0.002, 0.022, abs(d_outer + 0.012));
    sector_col = mix(sector_col, mix(gold_metal, vec3(1.0, 0.96, 0.84), 0.35 * h), rim_bevel * 0.88);

    lay(o, sector_col, ring_mask * 0.97 * fade_in);

    // Plasma feed bloom rushing from inner star core into the picked sector (kept mild at label band)
    float picked_feed = ring_mask * h_pop * (0.35 * conduit_core * conduit_span * (0.5 + 0.5 * surge_pulse) + 0.24 * outer_manifold + 0.28 * inner_manifold);
    o.rgb += mix(plasma_col, accent, 0.62) * picked_feed * (1.0 - 0.45 * label_band) * open_fade * outer_fade;

    // 6. Blazing Miniature Star Core (0.0..0.39) - continuous periodic solar photosphere (ZERO s.id!)
    // Bright luminous solar-gold core provides >12:1 contrast for dark obsidian text_center
    float star_r = 0.382;
    float star_mask = cover(qr - star_r);

    // Periodic seamless angular sampling so zero -PI/+PI branch cut can occur
    vec2 star_dir = vec2(cos(ang - t_flow * 0.14), sin(ang - t_flow * 0.14));
    vec2 gran_uv = q * 4.6 + star_dir * 0.35 + vec2(t_flow * 0.18, -t_flow * 0.13);
    float gran1 = fbm(gran_uv);
    float gran2 = fbm(gran_uv * 2.1 - vec2(gran1 * 1.15, t_flow * 0.22));
    float convect = clamp(0.45 * gran1 + 0.55 * gran2, 0.0, 1.0);

    // Limb darkening kept bright enough for ultra-crisp dark text_center everywhere in 0.0..0.36
    float limb = smoothstep(0.0, star_r, qr);
    vec3 star_hot = vec3(1.0, 0.96, 0.82);
    vec3 star_mid = mix(accent, vec3(1.0, 0.86, 0.52), 0.55);
    vec3 star_edge = mix(plasma_col, accent, 0.72);
    vec3 star_col = mix(star_mid, star_hot, clamp(0.48 + 0.42 * convect - 0.22 * sq(limb), 0.0, 1.0));
    star_col = mix(star_col, star_edge, smoothstep(0.68, 1.0, limb) * 0.55);

    // Magnetic coronal filaments arcing cleanly around the equatorial containment ring
    float containment_d = abs(qr - 0.408);
    float collar_mask = cover(containment_d - 0.024);
    float collar_vents = 0.5 + 0.5 * cos(ang * 24.0 + t_flow * 0.45);
    vec3 collar_col = mix(vec3(0.08, 0.07, 0.06), gold_metal, 0.48 + 0.25 * diff_hex);
    collar_col += mix(plasma_col, accent, 0.5) * pow(max(collar_vents, 0.0), 4.0) * 0.45 * corona_power;

    lay(o, star_col, star_mask * 0.995 * fade_in);
    lay(o, collar_col, collar_mask * 0.97 * fade_in);

    // Blazing solar coronal flare halo radiating from the containment vents into the inner gap
    float corona_ring = exp(-sq((qr - 0.408) / 0.042));
    float rays = 0.68 + 0.32 * sin(ang * 8.0 - t_flow * 1.4 + gran1 * 3.5);
    float flare_ring = exp(-sq((qr - 0.390) / max(0.011, px * 2.4)));
    o.rgb += mix(plasma_col, accent, 0.64) * (corona_ring * 0.38 * rays + flare_ring * 0.45) * corona_power * open_fade * outer_fade;

    // 7. Progress arc riding along the Dyson magnetic containment collar
    float prog = progress_arc(q, 0.408, 0.016);
    vec3 prog_col = mix(accent, vec3(1.0, 0.98, 0.90), 0.55);
    lay(o, prog_col, prog * fade_in);
    o.rgb += mix(plasma_col, accent, 0.55) * prog * 0.65 * open_fade * outer_fade;

    // Blazing plasma transfer bridge arcing from the star vents directly into the picked sector conduit
    float feed_bridge = exp(-sq(center_d / 0.016)) * smoothstep(0.385, 0.410, qr) * (1.0 - smoothstep(0.455, 0.495, qr)) * h_pop * taper;
    o.rgb += mix(accent, vec3(1.0, 0.96, 0.80), 0.50) * feed_bridge * (0.75 + 0.45 * surge_pulse) * open_fade * outer_fade;

    // Subtle outer solar wind shimmer fading smoothly before r = 1.65
    float wind = exp(-sq((qr - (outer_r + 0.04)) / 0.08)) * (0.20 + 0.35 * h * taper);
    o.rgb += mix(plasma_col, accent, 0.70) * wind * 0.42 * corona_power * open_fade * outer_fade;

    return o;
}
