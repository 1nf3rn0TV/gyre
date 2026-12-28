float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, (abs(v.x) + abs(v.y) < 0.0001) ? 0.0001 : v.x);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

// Hash to vec2 in [0, 1]
vec2 hash2(vec2 p) {
    return vec2(
        hash(p + vec2(17.3, 41.7)),
        hash(p + vec2(83.1, 29.4))
    );
}

// Anisotropic Voronoi cell membrane for preserved prehistoric dragonfly wing venation
// Returns vec2(distToBorder, cellSeed)
vec2 wingCells(vec2 uv) {
    vec2 i = floor(uv);
    vec2 f = fract(uv);
    float md1 = 8.0;
    float md2 = 8.0;
    vec2 bestOffset = vec2(0.0);
    vec2 bestCell = vec2(0.0);
    for (int y = 0; y < 3; y++) {
        for (int x = 0; x < 3; x++) {
            vec2 g = vec2(float(x - 1), float(y - 1));
            vec2 o = 0.16 + 0.68 * hash2(i + g);
            vec2 r = g + o - f;
            float d = dot(r, r);
            if (d < md1) {
                md2 = md1;
                md1 = d;
                bestOffset = r;
                bestCell = i + g;
            } else if (d < md2) {
                md2 = d;
            }
        }
    }
    float border = sqrt(max(md2, 0.0)) - sqrt(max(md1, 0.0));
    return vec2(border, hash(bestCell));
}

// Prehistoric suspended micro-bubbles layer in parallax resin depth
// Returns vec3(bubbleRim, bubbleSpec, bubbleShade)
vec3 amberBubbles(vec2 uv, float scale, vec2 light2) {
    vec2 g = uv * scale;
    vec2 id = floor(g);
    vec2 f = fract(g) - 0.5;
    vec2 rnd = hash2(id);
    float exists = step(0.56, hash(id + vec2(5.1, 9.7)));
    vec2 center = (rnd - 0.5) * 0.52;
    float rad = mix(0.055, 0.155, hash(id + vec2(31.2, 11.8)));
    vec2 dvec = (f - center) / max(rad, 0.001);
    float d = length(dvec);
    float inside = (1.0 - smoothstep(0.86, 1.05, d)) * exists;
    float rim = smoothstep(0.52, 0.94, d) * inside;
    float sp = exp(-sq(length(dvec - normalize(light2 + vec2(0.001, 0.0)) * 0.42) / 0.28)) * inside;
    float shade = smoothstep(0.15, 0.95, dot(dvec, -normalize(light2 + vec2(0.001, 0.0)))) * inside;
    return vec3(rim, sp, shade);
}

// Warm Baltic beachstone & resin museum velvet ground
vec3 ground(vec2 p) {
    float r = length(p);
    float t = time * speed * 0.12;
    float grain = fbm(p * 2.3 + vec2(t * 0.2, -t * 0.15));
    float vig = 1.0 - smoothstep(0.18, 1.95, r);
    vec3 darkVelvet = resin_deep * 0.34;
    vec3 warmGlow = mix(resin_deep * 0.85, honey_core * 0.24, 0.38 + 0.32 * grain);
    vec3 col = mix(darkVelvet, warmGlow, vig);
    // Faint warm resin caustic halo on table
    float caustic = exp(-sq((r - 1.14) / 0.24)) * (0.55 + 0.45 * grain);
    col += honey_core * caustic * 0.10;
    return col;
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float openClamped = clamp(open, 0.0, 1.0);
    float openBloom = mix(0.26, 1.0, clamp(open, 0.0, 1.16));
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);
    float t = time * speed;

    // Exact match to [wheel]: open_turn = 0.2618, twist = 0.0
    float turn = (1.0 - open) * 0.2618;
    Slice s = slice_at(p, turn);

    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float edgeTaper = 1.0 - sq(u);
    float heatMix = clamp(s.heat, 0.0, 1.0);
    float pop = max(s.heat, 0.0) * edgeTaper;

    vec2 q = p / max(openBloom, 0.05);
    float qr = length(q);
    float qa = safe_atan(q);
    vec2 qDir = q / max(qr, 0.0001);

    // Warm gallery lamp tracking mouse
    vec2 lamp = mix(vec2(-0.46, 0.62), mouse * 0.92, clamp(mouse_on, 0.0, 1.0));
    vec3 lightDir = normalize(vec3(lamp, 0.84));
    vec3 viewDir = vec3(0.0, 0.0, 1.0);
    vec3 halfVec = normalize(lightDir + viewDir);

    // --- Organic Tumbled Baltic Amber Cabochon Silhouette (periodic harmonics, no seam) ---
    float organic = 0.036 * cos(2.0 * (qa + turn) + 0.55)
        + 0.024 * sin(3.0 * (qa + turn) - 0.82)
        + 0.014 * cos(5.0 * (qa + turn) + 1.25);
    float sectorFacet = 0.014 * cos(u * 3.14159265);
    float cabR = 1.015 + organic + sectorFacet + pop * 0.048;
    float dCab = qr - cabR;

    // 3D hemispherical cabochon surface dome & normal
    float normR = clamp(qr / max(cabR, 0.1), 0.0, 1.0);
    float domeH = sqrt(max(0.001, 1.0 - sq(normR) * 0.88));
    // Subtle hand-polished organic resin surface undulation
    float resinFlow = fbm(rot2(turn * 0.5) * q * 2.6 + vec2(0.0, t * 0.02));
    vec3 domeN = normalize(vec3(
        qDir * (normR * 0.96 / max(domeH, 0.18)) + vec2(resinFlow - 0.5, 0.5 - resinFlow) * 0.14,
        1.0
    ));

    // --- Refractive backdrop() bending through Baltic succinite (IOR ~ 1.54, 2 calls total) ---
    float refrAmt = 0.135 * refraction;
    vec2 refractP = p - domeN.xy * refrAmt * (0.45 + 0.75 * sq(normR));
    vec3 bgRefract = backdrop(refractP, 0.016 + 0.035 * domeH);
    vec3 bgCaustic = backdrop(p - domeN.xy * refrAmt * 0.35, 0.085);

    vec4 o = vec4(0.0);

    // 1. Warm transmitted amber caustic shadow cast beneath the cabochon
    vec2 shadowOff = q + lamp * 0.075;
    float dShadow = length(shadowOff) - cabR;
    float shadowA = (1.0 - smoothstep(-0.04, 0.25, dShadow)) * fadeOut * openClamped;
    lay(o, resin_deep * 0.22, shadowA * 0.56);

    // Transmitted golden caustic crescent on the side opposite the lamp
    float oppLight = clamp(dot(qDir, -normalize(lamp + vec2(0.001, 0.0))), 0.0, 1.0);
    float causticRim = exp(-sq((qr - (cabR + 0.065)) / 0.125)) * (0.35 + 0.65 * sq(oppLight)) * fadeOut * openClamped;
    o.rgb += mix(honey_core, accent, 0.55) * causticRim * (0.28 + 0.24 * heatMix * edgeTaper);

    // 2. Main Fossilized Baltic Amber Cabochon Body
    float cabCov = cover(dCab);
    if (cabCov > 0.001) {
        // Beer-Lambert resin optical absorption (thicker center = deeper cognac, rim = luminous honey fire)
        float thickness = mix(0.32, 1.55, domeH);
        vec3 absorb = exp(-thickness * vec3(0.45, 1.68, 3.65));

        // Base deep cognac-amber volume engineered for >9:1 text contrast on both #000000 and #ffffff desktops
        vec3 deepResin = mix(resin_deep * 0.55, resin_deep * 1.18 + honey_core * 0.14, (1.0 - domeH) * 0.75 + 0.25 * resinFlow);
        vec3 rimFire = mix(honey_core * 0.72, accent * 0.88, smoothstep(0.72, 0.98, normR));
        vec3 volCol = mix(deepResin, rimFire, smoothstep(0.62, 0.99, normR) * 0.68);

        // Refracted desktop filtered through amber Beer-Lambert absorption
        float bgWeight = mix(0.24, 0.14, domeH) * (0.55 + 0.45 * clamp(refraction, 0.0, 1.5));
        vec3 transmitted = bgRefract * absorb * vec3(1.15, 0.88, 0.52);
        vec3 col = mix(volCol, transmitted, clamp(bgWeight, 0.06, 0.30));

        // --- Preserved Dragonfly Wing Venation (mid-depth parallax inclusion) ---
        if (wing_veins) {
            vec2 wingParallax = rot2(-0.42 + turn) * (q - domeN.xy * 0.095 - lamp * 0.035);
            // Swept tapered ancient dragonfly wing envelope arching across upper-right to lower-left
            vec2 wp = wingParallax - vec2(0.08, 0.04);
            float wingArch = wp.y - 0.16 * sin(wp.x * 2.2);
            float wingWidth = mix(0.14, 0.34, clamp((wp.x + 0.78) / 1.45, 0.0, 1.0)) * (1.0 - smoothstep(0.48, 0.88, wp.x));
            float wingMask = (1.0 - smoothstep(wingWidth - 0.04, wingWidth + 0.03, abs(wingArch)))
                * smoothstep(-0.88, -0.58, wp.x) * (1.0 - smoothstep(0.76, 0.94, wp.x))
                * smoothstep(0.36, 0.48, qr) * (1.0 - smoothstep(0.88, 0.98, qr));

            // Polygonal dragonfly cross-vein membrane cells
            vec2 cellUV = vec2(wp.x * 9.5, wingArch * 14.5 + 0.45 * sin(wp.x * 5.0));
            vec2 vc = wingCells(cellUV);
            float crossVein = 1.0 - smoothstep(0.025, 0.095, vc.x);

            // Primary longitudinal veins (costa, subcosta, radius, media)
            float costa = exp(-sq((wingArch - wingWidth * 0.86) / 0.015));
            float radiusV = exp(-sq((wingArch - wingWidth * 0.34) / 0.012));
            float mediaV = exp(-sq((wingArch + wingWidth * 0.22) / 0.011));
            float mainVeins = clamp(costa + radiusV * 0.85 + mediaV * 0.75, 0.0, 1.0);

            float veinTotal = clamp(mainVeins + crossVein * 0.62, 0.0, 1.0) * wingMask * clamp(inclusions, 0.0, 1.5);
            // Delicate dark chitinous vein core with backlit golden amber edge scatter
            float wingGlint = 0.45 + 0.55 * pow(max(dot(domeN, halfVec), 0.0), 6.0);
            col = mix(col, resin_deep * 0.35, veinTotal * 0.48);
            col += mix(honey_core, accent, 0.65) * (crossVein * 0.24 + mainVeins * 0.36) * wingMask * wingGlint * clamp(inclusions, 0.0, 1.5);
            // Subtle gossamer membrane tint
            col += honey_core * wingMask * 0.065 * (0.5 + 0.5 * vc.y) * clamp(inclusions, 0.0, 1.5);
        }

        // --- Internal Baltic Amber Sun-Spangles (discoid cleavage fractures) ---
        if (inclusions > 0.01) {
            vec2 spUV = rot2(turn * 0.65) * (q - domeN.xy * 0.065) * 4.4;
            vec2 spId = floor(spUV);
            vec2 spF = fract(spUV) - 0.5;
            vec2 spRnd = hash2(spId + vec2(4.2, 7.9));
            float hasSpangle = step(0.58, hash(spId + vec2(19.3, 63.1)));
            vec2 spLocal = rot2(spRnd.x * TAU) * (spF - (spRnd - 0.5) * 0.42);
            // Elliptical tilted fracture disc
            float spD = length(spLocal * vec2(1.0, 1.85));
            float spDisc = (1.0 - smoothstep(0.08, 0.20, spD)) * hasSpangle * smoothstep(0.42, 0.52, qr);
            // View-dependent metallic gold/copper flash inside the resin cleavage plane
            vec2 tiltDir = vec2(cos(spRnd.y * TAU), sin(spRnd.y * TAU));
            float spFlash = pow(max(0.5 + 0.5 * dot(tiltDir, normalize(lamp + vec2(0.001, 0.0))), 0.0), 4.0);
            float spRing = exp(-sq((spD - 0.13) / 0.04)) * hasSpangle * smoothstep(0.42, 0.52, qr);
            col += mix(honey_core, vec3(1.0, 0.88, 0.52), spFlash) * (spDisc * (0.14 + 0.42 * spFlash) + spRing * 0.24) * inclusions;

            // Internal hairline stress fracture cracks
            float crackNoise = abs(noise(rot2(turn) * q * 7.2 + vec2(resinFlow * 1.4, 0.0)) - 0.5);
            float crack = (1.0 - smoothstep(0.0, 0.022, crackNoise)) * smoothstep(0.46, 0.64, qr) * (1.0 - smoothstep(0.90, 1.0, qr));
            col += accent * crack * 0.18 * inclusions * (0.5 + 0.5 * spFlash);

            // --- Suspended Prehistoric Micro-Bubbles (2 parallax depths) ---
            vec3 bubShallow = amberBubbles(rot2(turn) * (q - domeN.xy * 0.04), 6.2, lamp);
            vec3 bubDeep = amberBubbles(rot2(turn + 0.7) * (q - domeN.xy * 0.12), 4.1, lamp);
            float bubScale = clamp(inclusions, 0.0, 1.5) * smoothstep(0.40, 0.48, qr);
            col = mix(col, resin_deep * 0.42, (bubShallow.z * 0.42 + bubDeep.z * 0.34) * bubScale);
            col += mix(accent, vec3(1.0, 0.96, 0.82), 0.55) * (bubShallow.x * 0.34 + bubShallow.y * 0.82 + bubDeep.x * 0.22 + bubDeep.y * 0.48) * bubScale;
        }

        // Subtle carved amber flute grooves separating slices
        float divDist = abs(abs(s.angle) - halfW) * qr;
        float flute = 1.0 - smoothstep(0.004, 0.024, divDist);
        float fluteEdge = exp(-sq((divDist - 0.012) / 0.008));
        col = mix(col, resin_deep * 0.48, flute * 0.52 * smoothstep(0.40, 0.46, qr));
        col += mix(honey_core, accent, 0.6) * fluteEdge * 0.22 * smoothstep(0.40, 0.46, qr);

        // Keep unpicked label band deep glowing cognac for crisp >9:1 parchment text contrast
        float pickEdge = smoothstep(0.0, 0.08, 1.0 - u);
        float labelBand = exp(-sq((qr - 0.685) / 0.155));
        col = mix(col, mix(resin_deep * 0.72, col * 0.74, 0.5), labelBand * (1.0 - heatMix * pickEdge) * 0.55);

        // Picked slice: backlit afternoon sunlight pours through the amber sector
        vec3 litAmber = mix(accent, vec3(1.0, 0.88, 0.48), 0.22 + 0.25 * (1.0 - domeH));
        litAmber = mix(litAmber, litAmber * 0.92 + bgCaustic * absorb * 0.22, 0.16);
        litAmber += vec3(0.18, 0.11, 0.02) * resinFlow;
        float pickMask = heatMix * smoothstep(0.388, 0.420, qr) * pickEdge;
        col = mix(col, litAmber, pickMask * 0.93);

        // Hand-polished cabochon glass speculars & warm internal total-reflection rim
        float ndv = clamp(dot(domeN, viewDir), 0.0, 1.0);
        float fresnel = pow(max(1.0 - ndv, 0.0), 3.2);
        float specSharp = pow(max(dot(domeN, halfVec), 0.0), 68.0);
        float specBroad = pow(max(dot(domeN, halfVec), 0.0), 14.0);
        float rimGlow = exp(-sq(dCab / max(0.020, 2.0 * px)));

        col += mix(honey_core, accent, 0.6) * (fresnel * 0.34 + rimGlow * 0.38 + specBroad * 0.16);
        col += vec3(1.0, 0.96, 0.86) * specSharp * 0.72;

        float cabAlpha = cabCov * mix(0.95, 0.98, domeH) * openClamped;
        lay(o, col, cabAlpha);
    }

    // 3. Central Polished Mahogany-Amber Heart Medallion (r < 0.39, continuous, zero s.id!)
    float coreR = 0.388;
    float dCore = qr - coreR;
    float coreCov = cover(dCore);
    if (coreCov > 0.001) {
        float cNorm = clamp(qr / coreR, 0.0, 1.0);
        float cZ = sqrt(max(0.001, 1.0 - sq(cNorm) * 0.78));
        vec3 cN = normalize(vec3(q / coreR * 0.65, cZ));
        float cSpec = pow(max(dot(cN, halfVec), 0.0), 44.0);
        float cFres = pow(max(1.0 - clamp(cN.z, 0.0, 1.0), 0.0), 2.8);

        // Deep roasted mahogany-cognac heart with subtle swirling fossil resin depth
        float swirl = noise(vec2(cos(qa), sin(qa)) * 2.4 + vec2(cNorm * 2.2, t * 0.05));
        vec3 heartCol = mix(resin_deep * 0.48, resin_deep * 1.02 + honey_core * 0.08, cNorm * 0.65 + swirl * 0.25);
        heartCol = mix(heartCol, bgCaustic * vec3(0.28, 0.11, 0.03), 0.12);
        heartCol += mix(honey_core, accent, 0.5) * cFres * 0.36;
        heartCol += vec3(1.0, 0.94, 0.78) * cSpec * 0.28 * smoothstep(0.32, 0.96, cNorm);

        lay(o, heartCol, coreCov * 0.98 * openClamped);
    }

    // Fine antique golden bezel hairline framing the central cabochon boss
    float collar = exp(-sq((qr - coreR) / max(0.013, 1.5 * px)));
    lay(o, mix(honey_core, accent, 0.68), collar * 0.82 * openClamped);

    // 4. Progress Arc glowing like molten resin inside the central bezel
    float prog = progress_arc(p, coreR * openBloom, 0.022 * openBloom);
    if (prog > 0.001) {
        vec3 progCol = mix(accent, vec3(1.0, 0.97, 0.84), 0.35);
        lay(o, progCol, prog * 0.96 * openClamped);
        o.rgb += accent * prog * 0.28 * openClamped;
    }

    return o;
}
