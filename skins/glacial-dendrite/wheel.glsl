float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) < 0.00001 ? 0.00001 : 0.0));
}

float sq(float x) {
    return x * x;
}

vec2 hash2(vec2 p) {
    return vec2(
        hash(p + vec2(1.13, 2.71)),
        hash(p + vec2(5.47, 3.19))
    );
}

// Cellular cleavage fracture field returning vec2(edgeDist, cellId)
vec2 ice_fracture(vec2 uv) {
    vec2 g = floor(uv);
    vec2 f = fract(uv);
    float d1 = 8.0;
    float d2 = 8.0;
    float id = 0.0;
    for (int y = 0; y < 3; y++) {
        for (int x = 0; x < 3; x++) {
            vec2 off = vec2(float(x) - 1.0, float(y) - 1.0);
            vec2 rnd = hash2(g + off);
            vec2 diff = off + 0.18 + 0.64 * rnd - f;
            float d = dot(diff, diff);
            if (d < d1) {
                d2 = d1;
                d1 = d;
                id = rnd.x;
            } else if (d < d2) {
                d2 = d;
            }
        }
    }
    return vec2(sqrt(d2) - sqrt(d1), id);
}

float crystal_outer_r(float au, float heatPop) {
    // Sharp central dendritic spear sloping cleanly to crystalline clefts
    float spear = 0.845 + 0.305 * pow(max(1.0 - au, 0.0), 1.65);
    // Symmetric chevron crystal side-spurs along the dendritic blade
    float barb1 = 0.088 * max(1.0 - abs(au - 0.36) / 0.14, 0.0);
    float barb2 = 0.056 * max(1.0 - abs(au - 0.68) / 0.12, 0.0);
    float barb3 = 0.026 * max(1.0 - abs(au - 0.88) / 0.07, 0.0);
    return spear + barb1 + barb2 + barb3 + 0.068 * heatPop * (1.0 - au * au);
}

float shard_sdf(vec2 lp, vec2 sizeXY) {
    vec2 q = abs(lp);
    return (q.x / max(sizeXY.x, 0.001) + q.y / max(sizeXY.y, 0.001) - 1.0) * min(sizeXY.x, sizeXY.y);
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Polar night glacial sheet with slow aurora borealis ribbons
    float wave1 = fbm(vec2(p.x * 1.4 + time * 0.08, p.y * 2.2 - time * 0.05));
    float ribbon = exp(-sq((p.y + 0.25 * sin(p.x * 2.4 + time * 0.2) - 0.15) / 0.55));
    vec3 nightIce = vec3(0.026, 0.066, 0.115) * (0.85 + 0.30 * wave1);
    vec3 auroraA = mix(accent, vec3(0.24, 0.92, 0.72), 0.45);
    vec3 auroraB = vec3(0.42, 0.35, 0.92);
    vec3 aurora = mix(auroraA, auroraB, smoothstep(-0.7, 0.8, p.x)) * ribbon * (0.14 + 0.12 * wave1);
    // Micro ice-dust glints across the frozen floor
    float spark = pow(max(noise(p * 38.0 + vec2(time * 0.12, -time * 0.09)), 0.0), 7.0) * 0.35;
    vec3 col = nightIce + aurora + vec3(0.65, 0.92, 1.0) * spark;
    col *= 1.0 - 0.34 * smoothstep(0.55, 2.1, r);
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float rRaw = length(p);
    if (rRaw > 1.68) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float oscale = max(open, 0.001);
    float openVis = clamp(open, 0.0, 1.0);
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, rRaw);
    float turn = (1.0 - open) * 0.3142;

    Slice s = slice_at(p, turn);
    float rq = s.r / oscale;
    float halfW = max(s.width * 0.5, 0.05);
    float u = clamp(s.angle / halfW, -1.0, 1.0);
    float au = abs(u);
    float h = clamp(s.heat, 0.0, 1.0);
    float hPop = max(s.heat, 0.0);

    float outerR = crystal_outer_r(au, hPop);
    float innerCollarR = 0.402;
    float coreR = 0.352;

    float dOuter = (rq - outerR) * oscale;
    float dCollar = (rq - innerCollarR) * oscale;
    float dCore = (rq - coreR) * oscale;

    vec2 radialDir = p / max(rRaw, 0.0001);
    vec2 tangDir = vec2(-radialDir.y, radialDir.x);
    float lightAng = mouse_on > 0.5 ? safe_atan(mouse.x, mouse.y) : 0.78;
    vec2 lightDir = normalize(vec2(sin(lightAng), cos(lightAng)) + vec2(0.0001, 0.0));

    // 1. Cold glacial cast shadow underneath crystal spikes
    vec2 shOff = vec2(0.015, -0.024) * oscale;
    Slice sSh = slice_at(p - shOff, turn);
    float auSh = clamp(abs(sSh.angle) / max(sSh.width * 0.5, 0.05), 0.0, 1.0);
    float dSh = (sSh.r / oscale - crystal_outer_r(auSh, max(sSh.heat, 0.0))) * oscale;
    float shAlpha = (1.0 - smoothstep(-0.015, 0.14, dSh)) * 0.52 * fadeOut * openVis;
    lay(o, vec3(0.015, 0.042, 0.082), shAlpha);

    // 2. Orbiting shattered ice micro-shards hovering past dendritic tips
    float shardGlow = 0.0;
    if (ice_shards && rq > 1.05 && rRaw < 1.66) {
        float drift = sin(time * 1.35 + s.id * 2.13) * 0.022;
        float tipDist = outerR + 0.115 + 0.045 * hPop + drift;
        vec2 lp1 = vec2(s.angle * rq, rq - tipDist);
        float dShard1 = shard_sdf(lp1, vec2(0.026, 0.072)) * oscale;

        float sideSign = u >= 0.0 ? 1.0 : -1.0;
        float sideAng = s.angle - sideSign * halfW * 0.52;
        float sideDist = outerR + 0.068 + 0.032 * hPop - drift * 0.7;
        vec2 lp2 = vec2(sideAng * rq, rq - sideDist);
        // Tilt secondary crystal splinter outward
        float ca = 0.866;
        float sa = 0.5 * sideSign;
        vec2 lp2r = vec2(lp2.x * ca - lp2.y * sa, lp2.x * sa + lp2.y * ca);
        float dShard2 = shard_sdf(lp2r, vec2(0.018, 0.046)) * oscale;

        float shardD = min(dShard1, dShard2);
        float shardMask = cover(shardD) * fadeOut;
        if (shardMask > 0.001) {
            float facetLit = 0.62 + 0.38 * dot(radialDir, lightDir);
            vec3 shardCol = mix(vec3(0.38, 0.72, 0.94), vec3(0.92, 0.99, 1.0), 0.42 + 0.45 * h);
            shardCol = shardCol * facetLit + accent * (0.35 * h + 0.15 * dispersion);
            lay(o, shardCol, shardMask * 0.92);
        }
        shardGlow = (1.0 - smoothstep(0.0, 0.065, max(shardD, 0.0))) * (0.18 + 0.48 * hPop) * fadeOut * openVis;
    }

    // 3. Main faceted dendritic ice crystal arms with RGB chromatic dispersion
    float crystalMask = cover(dOuter) * (1.0 - cover(dCollar));
    if (crystalMask > 0.001) {
        // Crystalline fracture cleavage network & faceted growth ridges
        vec2 frac = ice_fracture(p * 5.8 / oscale + vec2(s.id * 0.71, -s.id * 0.43));
        float crackEdge = 1.0 - smoothstep(0.012, 0.055, frac.x);
        float chevPhase = rq * 7.5 - au * 2.8;
        float chevron = fract(chevPhase) - 0.5;
        float ridgeStep = smoothstep(0.0, 0.08, abs(chevron));

        // 3D crystal facet normal: central spear spine + chevron side-bevels + cleavage tilt
        float spineSign = smoothstep(-0.08, 0.08, u) * 2.0 - 1.0;
        float edgeBevel = smoothstep(0.0, 0.14, outerR - rq);
        vec2 facetSlope = tangDir * (spineSign * 0.52 + (frac.y - 0.5) * 0.34)
                        + radialDir * ((1.0 - edgeBevel) * 0.75 + chevron * 0.42);
        vec3 nrm = normalize(vec3(facetSlope * facet_relief, 1.0));

        // RGB chromatic dispersion bending backdrop() at 3 distinct refractive indices
        vec2 mouseParallax = mouse_on * clamp(mouse - p, vec2(-0.5), vec2(0.5)) * 0.045;
        vec2 refrVec = nrm.xy * (0.048 + 0.022 * facet_relief) + mouseParallax;
        float dispSpread = 0.34 * dispersion * (1.0 + 0.65 * h);

        float bgR = backdrop(p + refrVec * (1.0 + dispSpread), 0.10).r;
        float bgG = backdrop(p + refrVec, 0.15).g;
        float bgB = backdrop(p + refrVec * (1.0 - dispSpread), 0.22).b;
        vec3 dispersed = vec3(bgR, bgG, bgB);

        // Spectral rainbow dispersion shimmer along angled facets & crystal edges
        float fresnel = pow(max(1.0 - max(nrm.z, 0.0), 0.0), 2.4);
        float prismPhase = (dot(nrm.xy, lightDir) * 1.8 + au * 1.4 + rq * 0.9 + time * 0.22) * TAU;
        vec3 spectral = 0.5 + 0.5 * cos(prismPhase + vec3(0.0, 2.094, 4.188));

        // Lighting: directional glacial sun + diamond facet specular glint
        vec3 lDir3 = normalize(vec3(lightDir * 0.72, 0.69));
        float ndl = max(dot(nrm, lDir3), 0.0);
        vec3 halfV = normalize(lDir3 + vec3(0.0, 0.0, 1.0));
        float spec = pow(max(dot(nrm, halfV), 0.0), 28.0);
        float microGlint = pow(max(noise(p * 42.0 / oscale + vec2(time * 0.3, -time * 0.2)), 0.0), 6.0);

        // Label-zone optical depth protection so white text pops on BOTH black & white desktops
        float labelZone = exp(-sq((rq - 0.72) / 0.16));
        vec3 deepBase = mix(ice_core, vec3(0.045, 0.135, 0.235), 0.45);
        vec3 transScale = vec3(0.085, 0.155, 0.245) * (1.0 - 0.28 * labelZone);
        if (desktop) {
            transScale *= 0.80;
        }
        vec3 unpickedIce = deepBase * (0.48 + 0.38 * ndl) + dispersed * transScale;
        // Chromatic prism caustics strongest near tips, edges, and fractures (away from text center)
        float edgePrism = (1.0 - 0.62 * labelZone) * (0.28 * fresnel + 0.22 * (1.0 - edgeBevel));
        unpickedIce += spectral * edgePrism * dispersion * 0.42;
        unpickedIce += vec3(0.65, 0.92, 1.0) * (spec * 0.42 + crackEdge * 0.20 * (1.0 - 0.55 * labelZone));
        unpickedIce += vec3(0.82, 0.96, 1.0) * microGlint * 0.22 * (1.0 - 0.5 * labelZone);

        // Frost rime needles encrusting outer dendritic edges & divider clefts
        float rimeNoise = fbm(p * 18.0 / oscale + vec2(s.id * 2.1, 0.7));
        float dDivArc = (halfW - abs(s.angle)) * rq;
        float cleftFrost = 1.0 - smoothstep(0.005, 0.042, dDivArc);
        float rimFrost = 1.0 - smoothstep(0.008, 0.075, outerR - rq);
        float rimeMask = clamp((rimFrost * 0.85 + cleftFrost * 0.65) * (0.45 + 0.75 * rimeNoise) * frost_rime, 0.0, 0.92);
        // Keep frost rime subtle across label_radius so white text stays crisp
        rimeMask *= 1.0 - 0.65 * labelZone;

        // Sharp crystalline spine highlight along arm centerline (outside label zone)
        float spineLine = (1.0 - smoothstep(0.0, 0.016, abs(s.angle) * rq)) * (1.0 - 0.72 * labelZone);
        unpickedIce += vec3(0.55, 0.86, 1.0) * spineLine * 0.24;
        unpickedIce = mix(unpickedIce, vec3(0.82, 0.95, 1.0) * (0.72 + 0.28 * ndl), rimeMask * 0.68);

        // Deep icy cleft divider shadow between adjacent arms
        float cleftCut = 1.0 - smoothstep(max(0.004, px), max(0.013, px * 2.8), dDivArc);
        unpickedIce = mix(unpickedIce, vec3(0.02, 0.08, 0.16), cleftCut * 0.78);

        // Picked crystal arm: total internal reflection aurora-diamond ignition!
        vec3 diamondCore = mix(vec3(0.82, 0.96, 1.0), mix(accent, vec3(1.0), 0.52), 0.52);
        vec3 pickedIce = diamondCore * (0.86 + 0.16 * ndl + 0.10 * ridgeStep);
        pickedIce += spectral * (0.20 * dispersion * (0.35 + 0.65 * fresnel));
        pickedIce += vec3(1.0) * (spec * 0.35 + crackEdge * 0.24);
        // Ensure picked crystal stays luminous over both black and white desktops for dark text_picked
        pickedIce = clamp(pickedIce, vec3(0.62, 0.84, 0.94), vec3(1.0, 1.0, 1.0));
        // Dark sapphire facet divider frame keeps picked arm crisp against neighbors
        pickedIce = mix(pickedIce, vec3(0.10, 0.32, 0.48), cleftCut * 0.65);

        vec3 iceCol = mix(unpickedIce, pickedIce, h);
        // Razor-sharp frost bevel rim along outer dendritic silhouette
        float bevelRim = 1.0 - smoothstep(0.0, max(0.018, px * 3.0), outerR - rq);
        iceCol = mix(iceCol, mix(vec3(0.88, 0.98, 1.0), accent, 0.35 * h), bevelRim * (0.55 + 0.35 * h));

        lay(o, iceCol, crystalMask);
    }

    // 4. Abyssal glacier crystal core & faceted frost collar (0.0..0.402) - solid readable center
    float collarMask = cover(dCollar);
    if (collarMask > 0.001) {
        float ang = safe_atan(p.x, p.y);
        // Faceted crystalline collar around core
        float colT = clamp((rq - coreR) / max(innerCollarR - coreR, 0.001), 0.0, 1.0);
        float colFacet = sin(colT * 3.14159265);
        float hexCut = 0.5 + 0.5 * cos((ang - turn) * max(count, 2.0));
        vec3 collarCol = mix(vec3(0.16, 0.42, 0.62), vec3(0.76, 0.94, 1.0), 0.38 + 0.36 * colFacet + 0.18 * hexCut);
        collarCol *= 0.72 + 0.32 * dot(radialDir, lightDir);

        // Deep opaque glacier abyssal core (0.0..0.352) for >14:1 contrast with ice-white text_center
        float coreMask = cover(dCore);
        float coreSpark = noise(p * 26.0 / oscale);
        float innerStar = 0.5 + 0.5 * cos((ang - turn) * max(count, 2.0));
        vec3 abyssCol = mix(ice_core * 0.36, vec3(0.022, 0.062, 0.118), 0.58);
        abyssCol *= 0.88 + 0.24 * coreSpark;
        abyssCol += accent * (0.045 * smoothstep(0.18, 0.35, rq) * (0.6 + 0.4 * innerStar));

        vec3 centerCol = mix(collarCol, abyssCol, coreMask);
        // Crisp frost ring seam at core boundary
        float seam = 1.0 - smoothstep(max(0.004, px), max(0.011, px * 2.5), abs(rq - coreR));
        centerCol = mix(centerCol, vec3(0.74, 0.94, 1.0), seam * 0.78);

        lay(o, centerCol, collarMask);
    }

    // 5. Bioluminescent glacier progress arc nestled in the faceted frost collar
    float progCov = progress_arc(p, 0.377 * oscale, 0.018 * oscale);
    if (progCov > 0.001) {
        vec3 progCol = mix(accent, vec3(0.95, 1.0, 1.0), 0.38);
        lay(o, progCol, progCov);
        o.rgb += accent * progCov * 0.32 * fadeOut * openVis;
    }

    // 6. Picked crystal aurora halo & floating shard resonance glow
    float auraDist = max(dOuter, 0.0);
    float auroraHalo = (1.0 - smoothstep(0.0, 0.26, auraDist)) * hPop * fadeOut * openVis;
    if (auroraHalo > 0.001 || shardGlow > 0.001) {
        vec3 auroraCol = mix(accent, vec3(0.55, 0.85, 1.0), 0.35);
        o.rgb += auroraCol * (auroraHalo * 0.44 + shardGlow * 0.38);
    }

    return o;
}
