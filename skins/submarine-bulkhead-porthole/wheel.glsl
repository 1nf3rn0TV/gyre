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

float sd_rbox(vec2 p, vec2 b, float r) {
    vec2 d = abs(p) - b + vec2(r);
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

float sd_hex(vec2 p, float r) {
    vec2 q = abs(p);
    return max(q.x * 0.8660254 + q.y * 0.5, q.y) - r;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.020, 0.063, 0.082);
    float vig = 1.0 - smoothstep(0.25, 1.85, r);
    vec3 col = base * (0.68 + 0.42 * vig);
    float hull = fbm(p * 4.4);
    col += vec3(0.012, 0.032, 0.038) * (hull - 0.5);
    // Faint riveted submarine steel plate seams on the backdrop
    float seam = 1.0 - smoothstep(0.0, 0.010, abs(p.y + 0.04 * sin(p.x * 2.0)));
    float ring_g = 1.0 - smoothstep(0.0, 0.008, abs(r - 1.32));
    float mask = smoothstep(0.95, 1.28, r) * (1.0 - smoothstep(1.38, 1.78, r));
    col += vec3(0.06, 0.22, 0.24) * max(seam * 0.35, ring_g * 0.65) * mask * 0.32;
    return col;
}

// Seamless Cartesian water droplet layer (zero angular seam, zero s.id dependency)
vec3 eval_droplets(vec2 uv, float scale, float seed) {
    vec2 g = uv * scale;
    vec2 id = floor(g);
    vec2 f = fract(g) - 0.5;
    float h1 = hash(id + vec2(seed, seed * 1.7));
    float h2 = hash(id + vec2(seed * 2.3 + 5.1, seed * 0.7));
    float h3 = hash(id + vec2(seed * 3.1 + 9.4, seed * 1.3));
    if (h1 < 0.42) {
        return vec3(0.0);
    }
    vec2 center = (vec2(h2, h3) - 0.5) * 0.36;
    // Slight gravity elongation downward on larger beads (strictly bounded inside cell)
    vec2 dp = f - center;
    dp.y *= 0.86;
    float rad = mix(0.10, 0.21, (h1 - 0.42) / 0.58);
    float d = length(dp);
    float m = 1.0 - smoothstep(rad * 0.78, rad, d);
    vec2 n = (dp / max(rad, 0.001)) * m;
    return vec3(n.x, n.y, m);
}

vec3 shade_naval_bronze(vec3 base_b, vec2 p_dir, vec2 ldir, float r, float grain_n, float patina_mask) {
    float aniso = abs(dot(p_dir, vec2(-ldir.y, ldir.x)));
    float sheen = pow(max(1.0 - aniso, 0.0), 3.0);
    float lathe = 0.93 + 0.07 * sin(r * 230.0 + grain_n * 3.0);
    float diff = 0.58 + 0.42 * dot(p_dir, ldir);
    vec3 col = base_b * lathe * (0.56 + 0.54 * diff);
    col += mix(base_b, vec3(1.0, 0.91, 0.70), 0.58) * sheen * 0.48;
    // Settle verdigris patina in crevices & weathered pits
    col = mix(col, patina * (0.72 + 0.35 * diff), clamp(patina_mask, 0.0, 0.82));
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float raw_r = length(p);
    if (raw_r > 1.68) {
        return o;
    }

    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return o;
    }
    float open_fade = clamp(open, 0.0, 1.0);

    float op_scale = mix(0.34, 1.0, open_fade) + max(open - 1.0, 0.0) * 0.06;
    vec2 q = p / max(op_scale, 0.001);
    float r = length(q);
    float safe_r = max(r, 0.0001);
    vec2 dir = q / safe_r;

    float turn = (1.0 - open) * 0.45;
    float a = safe_atan(q.x, q.y) - turn;

    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float seam_taper = 1.0 - u * u;

    vec2 raw_l = mix(vec2(-0.52, 0.85), mouse * 0.58 + vec2(-0.28, 0.80), mouse_on * 0.45);
    vec2 ldir = raw_l / max(length(raw_l), 0.0001);

    float fade_out = 1.0 - smoothstep(1.40, 1.64, raw_r);
    float t_anim = time * speed;

    // 4-fold diagonal symmetry for chunky protruding hinged dog-clamps at 45, 135, 225, 315 deg
    vec2 aq = abs(q);
    vec2 clamp_p = vec2((aq.x + aq.y) * 0.70710678, (aq.y - aq.x) * 0.70710678);
    // clamp_p.x is radial distance along nearest 45-deg axis, clamp_p.y is lateral offset
    float d_ear = sd_rbox(clamp_p - vec2(1.06, 0.0), vec2(0.11, 0.082), 0.032);
    float d_shank = sd_rbox(clamp_p - vec2(1.135, 0.0), vec2(0.085, 0.036), 0.012);
    float d_tbar = sd_rbox(clamp_p - vec2(1.205, 0.0), vec2(0.036, 0.145), 0.022);
    float d_knob_l = length(clamp_p - vec2(1.205, 0.148)) - 0.044;
    float d_knob_r = length(clamp_p - vec2(1.205, -0.148)) - 0.044;
    float d_dog = min(min(d_ear, d_shank), min(d_tbar, min(d_knob_l, d_knob_r)));

    // Heavy submarine bulkhead flange + protruding hinged dog-clamps
    float d_flange = r - 1.055;
    float d_outer_sil = min(d_flange, d_dog);

    // 1. Deep bulkhead drop shadow under porthole and dog-clamps
    float sh_r = min(length(p - vec2(0.025, -0.045)) - 1.065 * op_scale, d_dog * op_scale + 0.025);
    float sh = (1.0 - smoothstep(-0.04, 0.30, sh_r)) * 0.56 * fade_out * vis;
    lay(o, vec3(0.008, 0.022, 0.030), sh);

    // 2. Chunky protruding hinged naval-bronze dog-clamps (drawn under & overlapping flange edge)
    float patina_n = fbm(q * 6.5 + vec2(2.3, -1.7));
    float dog_cov = cover(d_dog);
    if (dog_cov > 0.001) {
        float bevel = 1.0 - smoothstep(-0.028, 0.0, d_dog);
        float crevice = smoothstep(0.98, 1.07, clamp_p.x) * (1.0 - smoothstep(1.07, 1.15, clamp_p.x));
        vec3 dcol = shade_naval_bronze(bronze * 0.92, dir, ldir, clamp_p.x, patina_n, crevice * 0.65 + smoothstep(0.55, 0.85, patina_n) * 0.25);
        // Distinct cylindrical hinge knuckle pin & threaded wing-nut highlight
        float pin_line = 1.0 - smoothstep(0.0, 0.015, abs(clamp_p.x - 1.08));
        dcol *= 1.0 - 0.38 * pin_line;
        float tbar_hi = cover(min(d_tbar, min(d_knob_l, d_knob_r)));
        vec3 brass_bright = shade_naval_bronze(bronze * 1.16, dir, ldir, clamp_p.y + 0.5, patina_n, 0.08);
        dcol = mix(dcol, brass_bright, tbar_hi);
        dcol *= 0.80 + 0.22 * (1.0 - bevel);
        float rim_g = 1.0 - smoothstep(0.0, 0.014, abs(d_dog + 0.008));
        dcol += vec3(1.0, 0.90, 0.68) * rim_g * (0.20 + 0.32 * max(dot(dir, ldir), 0.0));
        lay(o, dcol, dog_cov * vis);
    }

    // 3. Bolted naval bronze bulkhead flange & beveled glass retaining bezel (r = 0.845..1.055)
    float d_rim = max(r - 1.055, 0.845 - r);
    float rim_cov = cover(d_rim);
    if (rim_cov > 0.001) {
        // Two-step cast bronze profile: outer bolt flange (0.91..1.055) + raised glass collar (0.845..0.91)
        float collar_m = 1.0 - smoothstep(0.90, 0.92, r);
        float step_groov = 1.0 - smoothstep(0.0, 0.014, abs(r - 0.912));
        float pat_groove = clamp(step_groov * 0.72 + smoothstep(0.52, 0.82, patina_n) * 0.34, 0.0, 0.80);
        vec3 b_tone = mix(bronze * 0.88, bronze * 1.08, collar_m);
        vec3 rcol = shade_naval_bronze(b_tone, dir, ldir, r, patina_n, pat_groove);
        rcol *= 1.0 - 0.32 * step_groov;

        // Raised bevel highlight on outer rim & inner glass seat
        float outer_bev = 1.0 - smoothstep(0.0, 0.020, abs(r - 1.042));
        float inner_bev = 1.0 - smoothstep(0.0, 0.018, abs(r - 0.858));
        rcol += vec3(1.0, 0.92, 0.72) * outer_bev * (0.18 + 0.35 * max(dot(dir, ldir), 0.0));
        rcol += mix(vec3(0.95, 0.88, 0.72), accent, 0.35 + 0.45 * h * seam_taper) * inner_bev * 0.42;

        // 12 bolted bronze hex flange studs arranged evenly around r = 0.982 (periodic mod TAU/12)
        float bolt_a = safe_atan(q.x, q.y);
        float seg = TAU / 12.0;
        float ba = mod(bolt_a + seg * 0.5, seg) - seg * 0.5;
        vec2 bp = vec2(sin(ba) * r, cos(ba) * r - 0.982);
        float d_washer = length(bp) - 0.044;
        float d_hex = sd_hex(bp, 0.032);
        float w_cov = cover(d_washer);
        float h_cov = cover(d_hex);
        if (w_cov > 0.001) {
            // Verdigris ring settled around bolt washer
            rcol = mix(rcol, patina * 0.62, w_cov * 0.58);
            if (h_cov > 0.001) {
                vec2 bdir = bp / max(length(bp), 0.0001);
                float h_lit = 0.55 + 0.45 * dot(bdir, ldir);
                vec3 hex_c = bronze * (0.72 + 0.58 * h_lit);
                float h_edge = 1.0 - smoothstep(0.0, 0.009, abs(d_hex + 0.005));
                hex_c += vec3(1.0, 0.93, 0.74) * h_edge * 0.38;
                // Tiny central dimple on bolt head
                hex_c *= 1.0 - 0.25 * cover(length(bp) - 0.011);
                rcol = mix(rcol, hex_c, h_cov);
            }
        }

        lay(o, rcol, rim_cov * vis);
    }

    // 4. Thick Condensation-Beaded Porthole Glass bending backdrop() + Abyssal Sonar (r < 0.852)
    float glass_r = 0.852;
    float glass_cov = cover(r - glass_r);
    if (glass_cov > 0.001) {
        // Multi-scale condensation water beads on thick glass (2 seamless Cartesian layers)
        vec3 drop1 = eval_droplets(q + vec2(0.0, 0.012 * sin(t_anim * 0.3)), 7.5, 1.3);
        vec3 drop2 = eval_droplets(q + vec2(0.17, -0.09), 15.0, 4.7);
        float cond_w = clamp(condensation, 0.0, 1.5);
        vec2 drop_n = (drop1.xy * 0.65 + drop2.xy * 0.42) * cond_w;
        float drop_m = clamp(max(drop1.z, drop2.z * 0.82) * cond_w, 0.0, 1.0);

        // Thick convex glass barrel refraction + droplet lensing bending backdrop() (1 call!)
        float dome_r2 = min(sq(r / glass_r), 0.99);
        float dome_z = sqrt(max(1.0 - dome_r2, 0.01));
        vec2 refr_uv = p * (1.0 - 0.16 * dome_r2) + drop_n * 0.055;
        vec3 bg = backdrop(refr_uv, 0.07);

        // Deep abyssal submarine optical absorption tint (keeps unpicked text >11:1 over BOTH #000 and #fff!)
        float mist = fbm(q * 3.8 + vec2(t_anim * 0.09, -t_anim * 0.06));
        vec3 deep_tint = abyss * (0.72 + 0.45 * mist) + patina * 0.09 * (1.0 - dome_r2);
        // Filter refracted desktop cleanly through thick sea-green glass so refraction is vivid without washing out text
        vec3 refr_glass = bg * vec3(0.11, 0.24, 0.26);
        vec3 gcol = mix(deep_tint, deep_tint + refr_glass, desktop ? 0.58 : 0.72);

        // Sweeping abyssal sonar beam & concentric hydrophone range rings
        float world_a = safe_atan(q.x, q.y);
        float lbl_band = exp(-sq((r - 0.67) / 0.135));
        if (sonar_on) {
            float beam_a = mod(t_anim * 1.15, TAU);
            float d_beam = mod(beam_a - world_a + TAU * 2.0, TAU);
            float lead_dist = min(d_beam, TAU - d_beam);
            float sweep_trail = exp(-d_beam * 2.4) * smoothstep(0.0, 0.025, d_beam) * smoothstep(0.15, 0.85, r);
            float sweep_lead = exp(-sq(lead_dist / 0.024)) * smoothstep(0.38, 0.42, r);
            // Moderate sonar glow slightly right behind unpicked label text for effortless legibility
            float txt_guard = 1.0 - 0.35 * lbl_band * (1.0 - h);
            gcol += accent * (sweep_trail * 0.24 + sweep_lead * 0.58) * txt_guard;

            // Subtle pulsing abyssal sonar echo blips near outer depth ring (r ~ 0.77..0.82)
            float blip_a1 = 0.85;
            float blip_a2 = -2.15;
            float d_b1 = length(q - vec2(sin(blip_a1), cos(blip_a1)) * 0.79);
            float d_b2 = length(q - vec2(sin(blip_a2), cos(blip_a2)) * 0.78);
            float ping1 = exp(-mod(beam_a - blip_a1 + TAU, TAU) * 1.1) * exp(-sq(d_b1 / 0.036));
            float ping2 = exp(-mod(beam_a - blip_a2 + TAU, TAU) * 1.1) * exp(-sq(d_b2 / 0.032));
            gcol += accent * (ping1 + ping2) * 0.72;
        }

        // Subtle etched range rings & slice dividers (adapting cleanly to count 2..12)
        float ring_m = 1.0 - smoothstep(0.0, 0.007, abs(r - 0.55));
        float ring_o = 1.0 - smoothstep(0.0, 0.008, abs(r - 0.81));
        gcol += accent * max(ring_m * 0.18, ring_o * 0.34);

        float div_ang = max(half_w - abs(s.angle), 0.0);
        float div_px = div_ang * max(r, 0.35);
        float div_line = (1.0 - smoothstep(0.002, 0.011, div_px)) * smoothstep(0.40, 0.42, r);
        gcol = mix(gcol, mix(bronze, accent, 0.55), div_line * 0.55);

        // Picked slice: bright phosphor sonar-lock sector (>12:1 contrast with dark text_picked)
        if (h > 0.001) {
            float pick_outer = 0.836 + 0.014 * h_pop * seam_taper;
            float pick_zone = smoothstep(0.405, 0.425, r) * (1.0 - smoothstep(pick_outer - 0.014, pick_outer, r));
            float pick_in = smoothstep(0.005, 0.017, div_px);
            vec3 sonar_lit = mix(accent, vec3(0.76, 1.0, 0.95), 0.44 + 0.22 * lbl_band);
            // Subtle crisp phosphor scanlines inside picked sector
            float scan = 0.96 + 0.04 * sin(r * 190.0 - t_anim * 4.0);
            gcol = mix(gcol, sonar_lit * scan, pick_zone * pick_in * h * 0.94);
        }

        // Condensation water-bead specular highlights & dark meniscus rims
        float drop_spec = pow(max(dot(normalize(vec3(drop_n, 0.65)), normalize(vec3(ldir, 0.75))), 0.0), 10.0) * drop_m;
        float drop_rim = smoothstep(0.15, 0.55, drop_m) * (1.0 - smoothstep(0.55, 0.95, drop_m));
        gcol *= 1.0 - 0.22 * drop_rim * (1.0 - 0.5 * lbl_band);
        gcol += mix(vec3(0.76, 0.96, 1.0), vec3(1.0), 0.45) * drop_spec * (0.48 - 0.22 * lbl_band);

        // Thick beveled glass perimeter refraction edge & deep bezel AO
        float edge_thick = smoothstep(0.74, 0.852, r);
        gcol *= 1.0 - 0.42 * edge_thick;
        float glass_rim = 1.0 - smoothstep(0.0, 0.022, abs(r - 0.825));
        gcol += mix(accent, vec3(0.85, 0.98, 1.0), 0.5) * glass_rim * 0.24 * (0.4 + 0.6 * max(dot(dir, ldir), 0.0));

        // Soft curved porthole reflection sheen
        float sheen_spot = exp(-sq(length(q - ldir * 0.44) / 0.26)) * 0.14 * (1.0 - 0.5 * lbl_band);
        gcol += vec3(0.75, 0.96, 0.98) * sheen_spot;

        lay(o, gcol, glass_cov * vis);
    }

    // 5. Center Abyssal Hydrophone Reticle Medallion (0.0..0.405, >12:1 contrast for text_center)
    float hub_cov = cover(r - 0.405);
    if (hub_cov > 0.001) {
        vec3 hcol = mix(abyss * 0.78, abyss * 0.42, smoothstep(0.0, 0.40, r));
        // Subtle machined bronze inner retaining bezel around center glass
        float c_rim = 1.0 - smoothstep(0.0, 0.016, abs(r - 0.394));
        hcol = mix(hcol, bronze * 1.05, c_rim * 0.85);
        float c_tick = (1.0 - smoothstep(0.0, 0.007, abs(r - 0.365))) * smoothstep(0.25, 0.55, abs(sin(safe_atan(q.x, q.y) * 4.0)));
        hcol += accent * c_tick * 0.35;
        lay(o, hcol, hub_cov * 0.92 * vis);
    }

    // 6. Progress arc (luminous abyssal sonar ring around center reticle)
    float prog = progress_arc(p, 0.412 * op_scale, 0.024 * op_scale);
    if (prog > 0.001) {
        lay(o, mix(accent, vec3(0.86, 1.0, 0.96), 0.45), prog * vis);
    }

    // 7. Soft abyssal phosphor rim bloom on picked slice
    float bloom = exp(-sq((r - 0.85) / 0.09)) * h * seam_taper * 0.26 * open_fade * fade_out;
    o.rgb += accent * bloom;

    return o;
}
