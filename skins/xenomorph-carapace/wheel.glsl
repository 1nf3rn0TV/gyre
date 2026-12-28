vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = mix(vec3(0.022, 0.034, 0.038), vec3(0.012, 0.017, 0.020), smoothstep(0.0, 1.5, r));
    // Subtle biomechanical ribbed corridor relief in deep dark slate-obsidian
    float arch = 0.5 + 0.5 * sin(p.x * 11.0 + sin(p.y * 4.5) * 0.8);
    float ribs = 0.5 + 0.5 * sin(p.y * 28.0 + p.x * 4.0);
    float tex = noise(p * 3.8 + vec2(1.7, -2.3));
    col += vec3(0.012, 0.022, 0.024) * arch * ribs * 0.55;
    col += vec3(0.006, 0.026, 0.018) * tex * (1.0 - smoothstep(0.15, 1.5, r)) * 0.65;
    return col;
}

float sq(float x) {
    return x * x;
}

float safe_ang(vec2 v) {
    vec2 q = length(v) < 0.0001 ? vec2(0.0, 1.0) : v;
    return atan(q.x, q.y + 0.000001);
}

// Ridged anatomical rib profile (sharp bone crest, deep wet sinew groove)
float ridge_wave(float x) {
    float s = abs(sin(x));
    return 1.0 - pow(max(s, 0.0), 0.72);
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

    float sc = mix(0.46, 1.0, open);
    vec2 q = p / max(sc, 0.001);
    float qr = length(q);
    float ang = safe_ang(q);

    Slice s = slice_at(p, (1.0 - open) * 0.42 + 0.18 * (length(p) - 0.7));
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);
    float u = clamp(abs(s.angle) / max(0.5 * s.width, 0.0001), 0.0, 1.0);
    float taper = 1.0 - u * u;
    float signed_u = clamp(s.angle / max(0.5 * s.width, 0.0001), -1.0, 1.0);

    // Wet specular light tracks cursor like a flashlight over dark alien chitin
    vec3 light_pos = vec3(-0.38, 0.56, 0.92);
    if (mouse_on > 0.5) {
        light_pos = vec3(clamp(mouse.x * 1.15, -1.2, 1.2), clamp(mouse.y * 1.15, -1.2, 1.2), 0.82);
    }
    vec3 ldir = normalize(light_pos - vec3(q, 0.0));
    vec3 rim_dir = normalize(vec3(0.45, -0.58, 0.42));

    // 1. Sculpted twin-spined xenomorph carapace silhouette (non-circular vertebral lobes per slice)
    // Each sector arches out into twin curved dorsal horns with a central vertebra notch
    float horn_crest = exp(-sq((abs(signed_u) - 0.46) / 0.24)) * 0.095;
    float central_arch = (1.0 - sq(u)) * 0.042;
    float valley_dip = 0.048 * pow(max(u, 0.0), 3.0);
    float spine_tip = exp(-sq((abs(signed_u) - 0.48) / 0.075)) * 0.045;
    float flex_pop = 0.068 * h_pop * taper;
    float outer_r = 0.955 + central_arch + horn_crest + spine_tip - valley_dip + flex_pop;
    float inner_r = 0.415;

    float d_outer = qr - outer_r;
    float d_inner = inner_r - qr;
    float d_carapace = max(d_outer, d_inner);
    float carapace_mask = cover(d_carapace);

    // Subtle sinew webbing bridging the outer horn valleys
    float tendon_web_r = 0.985 + 0.035 * h_pop * taper;
    float d_web = max(qr - tendon_web_r, inner_r - qr);
    float web_fibers = ridge_wave(u * 14.0 + qr * 26.0);
    float web_mask = cover(d_web) * (1.0 - carapace_mask) * smoothstep(0.32, 0.85, web_fibers);

    // Deep glossy drop shadow so the obsidian exoskeleton anchors cleanly on white desktops
    float sh_mask = (1.0 - smoothstep(-0.01, 0.13, d_outer)) * smoothstep(inner_r - 0.05, inner_r + 0.02, qr);
    lay(o, vec3(0.01, 0.015, 0.016), sh_mask * (desktop ? 0.68 : 0.48) * fade_in * outer_fade);

    // Lay stretched translucent-dark tendon webbing between outer spine tips
    vec3 web_col = mix(chitin * 0.65, bio_teal * 0.35, 0.18 + 0.35 * h * taper);
    lay(o, web_col, web_mask * 0.86 * fade_in * outer_fade);

    // 2. Anatomical Biomechanical Heightfield: ribs, tracheae pipes, and stretched tendons
    // Seamless periodic organic grain (never uses raw atan branch cut)
    vec2 per_ang = vec2(cos(ang), sin(ang));
    float org_fbm = fbm(per_ang * 2.6 + vec2(qr * 4.2, -qr * 2.8));
    float fine_fbm = fbm(q * 6.5 + vec2(org_fbm * 0.85, 2.3));

    // Curved transverse ribcage ridges sweeping across each carapace plate
    float rib_phase = (qr - 0.42) * 38.0 - 2.6 * sq(u) + org_fbm * 1.45;
    float ribs = ridge_wave(rib_phase);
    float rib_grad_r = sin(rib_phase) * 0.85;

    // Longitudinal sinew tendon cords radiating down the carapace flanks
    float cord_freq = max(s.width * 7.5, 4.0);
    float tendon_phase = signed_u * cord_freq + 0.65 * sin(qr * 11.0 + org_fbm * 2.2);
    float tendons = ridge_wave(tendon_phase);
    float tendon_grad_a = sin(tendon_phase) * 0.72;

    // Interlocking tracheal conduit tube tucked along each slice divider seam
    float div_d = max(0.5 * s.width - abs(s.angle), 0.0) * max(qr, 0.35);
    float pipe_mask = 1.0 - smoothstep(0.012, 0.044, div_d);
    float pipe_rings = ridge_wave(qr * 68.0 + 0.8 * sin(t_flow * 0.6));
    float seam_cleft = 1.0 - smoothstep(0.002, 0.014, div_d);

    // Dome curvature of each sculpted lobe + smooth saddle around label_radius = 0.70
    float label_saddle = exp(-sq((qr - 0.70) / 0.135)) * (1.0 - smoothstep(0.45, 0.88, u));
    float plate_dome = sqrt(max(1.0 - clamp(sq((qr - 0.71) / 0.36) * 0.62 + sq(u) * 0.55, 0.0, 0.96), 0.04));

    // Analytical biomechanical surface normal
    vec2 rad_v = q / max(qr, 0.0001);
    vec2 tan_v = vec2(-rad_v.y, rad_v.x);
    float relief_amp = rib_depth * (0.85 - 0.48 * label_saddle);
    vec2 n_xy = rad_v * ((qr - 0.70) * 1.35 + rib_grad_r * 0.42 * relief_amp);
    n_xy += tan_v * (signed_u * 0.95 + tendon_grad_a * 0.32 * relief_amp);
    n_xy += (vec2(org_fbm, fine_fbm) - 0.5) * 0.24;
    vec3 surf_n = normalize(vec3(n_xy, 1.08));

    // Dual-lobe wet obsidian specular (oily graphite sheen + razor-sharp wet clearcoat highlight)
    vec3 hvec = normalize(ldir + vec3(0.0, 0.0, 1.0));
    float ndl = max(dot(surf_n, ldir), 0.0);
    float ndv = max(surf_n.z, 0.001);
    float fresnel = pow(max(1.0 - ndv, 0.0), 3.0);
    float spec_broad = pow(max(dot(surf_n, hvec), 0.0), 14.0) * 0.38;
    float spec_wet = pow(max(dot(surf_n, hvec), 0.0), 76.0) * 1.35 * wet_gloss;
    float rim_spec = pow(max(dot(surf_n, normalize(rim_dir + vec3(0.0, 0.0, 1.0))), 0.0), 18.0) * 0.42;

    // 3. Pulsing Acid-Lime / Teal Bioluminescent Sacs embedded in organic alveoli sockets
    float beat_a = 0.5 + 0.5 * sin(t_flow * 2.5 - qr * 5.0);
    float beat_b = 0.5 + 0.5 * sin(t_flow * 5.0 - qr * 8.0 + 1.2);
    float pulse = bio_pulse ? (0.62 + 0.26 * beat_a + 0.12 * pow(max(beat_b, 0.0), 3.0)) : 0.85;

    // Twin outer dorsal bio-sacs nestled near the twin horn crests + inner collar sac
    vec2 sac_outer_p = vec2((abs(signed_u) - 0.45) * 1.55, (qr - 0.90) * 5.8);
    float sac_outer_d = length(sac_outer_p);
    float sac_outer = 1.0 - smoothstep(0.18, 0.50, sac_outer_d);
    float sac_outer_rim = exp(-sq((sac_outer_d - 0.46) / 0.12));

    vec2 sac_inner_p = vec2(signed_u * 2.2, (qr - 0.495) * 7.2);
    float sac_inner_d = length(sac_inner_p);
    float sac_inner = 1.0 - smoothstep(0.16, 0.48, sac_inner_d);

    // Fine glowing bioluminescent capillary veins branching from sacs along rib valleys
    float vein_net = (1.0 - ribs) * smoothstep(0.32, 0.72, org_fbm) * (1.0 - 0.75 * label_saddle * (1.0 - h));
    float sac_field = clamp(sac_outer + sac_inner * 0.92, 0.0, 1.0);
    vec3 bio_grad = mix(bio_teal, accent, clamp(0.45 + 0.40 * smoothstep(0.50, 0.92, qr) + 0.25 * h, 0.0, 1.0));

    // Unpicked obsidian carapace: wet dark bone-graphite with subtle resting bio-sac glow
    float ao = clamp(0.34 + 0.44 * ribs + 0.22 * tendons, 0.0, 1.0) * (0.62 + 0.38 * plate_dome);
    vec3 obs_base = chitin * (0.48 + 0.62 * ao * (0.45 + 0.55 * ndl));
    // Cool wet slate-teal speculars & crisp rim Fresnel (defines shape over pitch-black desktops!)
    obs_base += mix(vec3(0.42, 0.54, 0.58), vec3(0.86, 0.98, 0.94), 0.55) * (spec_broad + spec_wet * (0.52 + 0.48 * (1.0 - label_saddle)));
    obs_base += mix(bio_teal, vec3(0.55, 0.72, 0.76), 0.65) * (fresnel * 0.26 + rim_spec * 0.22) * (1.0 - 0.55 * label_saddle);

    // Pipe conduit details along dividers
    vec3 pipe_col = chitin * (0.35 + 0.55 * pipe_rings) + vec3(0.55, 0.68, 0.66) * spec_wet * 0.45 * pipe_rings;
    obs_base = mix(obs_base, pipe_col, pipe_mask * 0.82);

    // Resting bioluminescent sacs & faint subsurface capillary seepage
    vec3 unpicked_col = mix(obs_base, bio_grad * (0.68 + 0.32 * pulse), sac_field * (0.76 + 0.16 * pulse));
    unpicked_col += bio_grad * (sac_outer_rim * 0.24 + vein_net * 0.16) * pulse;

    // 4. Picked Sector Ignition: Bioluminescent sacs erupt, flooding the carapace with vivid acid-lime/teal luminescence!
    // Luminous backlit fluid under dark delicate rib webbing gives >11:1 contrast for dark obsidian text_picked
    float ignite_core = 0.76 + 0.16 * pulse + 0.14 * label_saddle;
    vec3 lit_fluid = mix(bio_teal, accent, 0.68 + 0.22 * label_saddle);
    lit_fluid = mix(lit_fluid, vec3(0.92, 1.0, 0.76), 0.32 * label_saddle + 0.25 * sac_field + 0.18 * spec_wet);
    // Rib ridges cast crisp translucent cartilage shadow striations over the blazing sac fluid
    float rib_webbing = (1.0 - ribs) * (0.28 - 0.16 * label_saddle);
    vec3 picked_col = lit_fluid * (ignite_core - rib_webbing);
    picked_col += vec3(0.95, 1.0, 0.88) * spec_wet * 0.32;

    vec3 body_col = mix(unpicked_col, picked_col, h);

    // Deep glossy divider cleft & razor wet chitin rim highlight
    body_col = mix(body_col, vec3(0.015, 0.025, 0.024), seam_cleft * (1.0 - 0.45 * h) * 0.90);
    float outer_bevel = exp(-sq((d_outer + 0.012) / 0.018));
    body_col += mix(vec3(0.42, 0.58, 0.56), accent, 0.35 + 0.55 * h) * outer_bevel * (0.42 + 0.45 * h);

    lay(o, body_col, carapace_mask * 0.97 * fade_in);

    // Volumetric bioluminescent bloom from sacs & ignited picked sector
    float sac_bloom = carapace_mask * (sac_field * (0.34 + 0.55 * h) * pulse + h_pop * (0.32 * (1.0 - 0.55 * label_saddle) + 0.45 * outer_bevel));
    o.rgb += bio_grad * sac_bloom * 0.58 * open_fade * outer_fade;

    // 5. Central Biomechanical Cranial Dome (0.0..0.415) - continuous seamless radial ribs (ZERO s.id!)
    float hub_r = 0.414;
    float hub_mask = cover(qr - hub_r);
    float hub_dome = sqrt(max(1.0 - sq(min(qr / hub_r, 0.99)), 0.02));
    // Continuous toroidal ribbed tracheal collar around outer edge of cranial hub (0.33..0.414)
    float collar_zone = smoothstep(0.30, 0.36, qr);
    float collar_ribs = ridge_wave(ang * 18.0 + sin(qr * 32.0) * 0.4);
    float hub_ring_grooves = ridge_wave(qr * 48.0);
    vec3 hub_n = normalize(vec3(q * (1.65 + 0.55 * collar_zone * collar_ribs), max(hub_dome, 0.25)));
    float hub_ndl = max(dot(hub_n, ldir), 0.0);
    float hub_spec = pow(max(dot(hub_n, hvec), 0.0), 64.0) * wet_gloss;

    // Deep dark wet obsidian center keeps text_center (#e6fff0) at >15:1 contrast over both black and white desktops
    vec3 hub_col = chitin * (0.36 + 0.34 * hub_ndl * hub_dome);
    hub_col = mix(hub_col, chitin * (0.55 + 0.45 * collar_ribs * hub_ring_grooves), collar_zone * 0.72);
    hub_col += vec3(0.65, 0.85, 0.80) * hub_spec * (0.35 + 0.55 * collar_zone);

    // Glowing bioluminescent suture ring sealing the cranial aperture
    float suture = exp(-sq((qr - 0.382) / 0.010));
    float inner_ring = exp(-sq((qr - 0.412) / max(0.008, px * 2.2)));
    hub_col += mix(bio_teal, accent, 0.42) * suture * 0.42 * pulse;

    lay(o, hub_col, hub_mask * 0.985 * fade_in);
    lay(o, mix(bio_teal, accent, 0.55), clamp(inner_ring * 0.82, 0.0, 1.0) * fade_in);

    // 6. Progress arc: Pulsing acid-lime capillary vein around cranial aperture
    float prog = progress_arc(q, 0.412, 0.017);
    vec3 prog_col = mix(accent, vec3(0.92, 1.0, 0.82), 0.38);
    lay(o, prog_col, prog * fade_in);
    o.rgb += bio_grad * (prog * 0.68 + inner_ring * 0.30 * pulse) * open_fade * outer_fade;

    // Subtle outer bio-vapor aura fading cleanly before r = 1.65
    float aura = exp(-sq((qr - (outer_r + 0.04)) / 0.09)) * (0.16 + 0.42 * h * taper) * pulse;
    o.rgb += bio_grad * aura * 0.44 * open_fade * outer_fade;

    return o;
}
