float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) < 0.00001 ? 0.00001 : 0.0));
}

float sq(float x) {
    return x * x;
}

// Physically inspired thin-film Newton/Marangoni spectral interference
vec3 thin_film_rgb(float opd) {
    vec3 invLambda = vec3(1.538, 1.880, 2.222);
    vec3 ph = TAU * (opd * invLambda + film_phase);
    return 0.5 + 0.5 * cos(ph);
}

float bubble_outer_r(float ang, float au, float hPop, vec2 radialDir, vec2 mouseDir, float mWeight) {
    // Elastic foam blister dome per slice with delicate Plateau-border indentations
    float blister = 0.992 + 0.036 * cos(au * 1.5707963);
    // Gentle capillary breathing wobble
    float wobble = 0.016 * sin(ang * 2.0 + time * 1.35) + 0.011 * cos(ang * 3.0 - time * 1.05);
    // Subtle elastic dimple where the mouse nears the membrane
    float mDimple = -0.022 * pow(max(dot(radialDir, mouseDir), 0.0), 8.0) * mWeight;
    // Pressurized iridescent blister swell on picked slice
    float swell = 0.072 * hPop * cos(au * 1.5707963);
    return blister + wobble + mDimple + swell;
}

vec3 ground(vec2 p) {
    float r = length(p);
    float ang = safe_atan(p.x, p.y);
    // Darkroom optical bench with faint swirling iridescent caustic rings
    float eddy = fbm(p * 2.3 + vec2(time * 0.07, -time * 0.09));
    vec3 darkBench = vec3(0.035, 0.028, 0.072) * (0.88 + 0.24 * eddy);
    float ring1 = exp(-sq((r - 0.88 - 0.08 * sin(ang * 2.0 + time * 0.4)) / 0.26));
    vec3 caustic = thin_film_rgb(0.45 + 0.65 * eddy + r * 0.25) * ring1 * 0.14;
    vec3 col = darkBench + caustic;
    col *= 1.0 - 0.35 * smoothstep(0.65, 2.1, r);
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
    float openTurn = (1.0 - open) * 0.28;
    float turn = (1.0 - open) * 0.28 + 0.22 * (length(p) - 0.7);

    Slice s = slice_at(p, turn);
    vec2 q = p / oscale;
    float rq = s.r / oscale;
    float halfW = max(s.width * 0.5, 0.05);
    float u = clamp(s.angle / halfW, -1.0, 1.0);
    float au = abs(u);
    float h = clamp(s.heat, 0.0, 1.0);
    float hPop = max(s.heat, 0.0);

    vec2 radialDir = p / max(rRaw, 0.0001);
    float ang = safe_atan(p.x, p.y);
    float angPer = 0.5 + 0.35 * sin(ang) + 0.22 * cos(ang * 2.0);

    float mLen = length(mouse);
    vec2 mouseDir = mLen > 0.001 ? mouse / mLen : vec2(0.0, 1.0);
    float mWeight = mouse_on * smoothstep(0.10, 0.85, mLen);
    vec2 mouseQ = mouse / oscale;

    float outerR = bubble_outer_r(ang, au, hPop, radialDir, mouseDir, mWeight);
    float innerRimR = 0.398;
    float coreR = 0.354;

    float dOuter = (rq - outerR) * oscale;
    float dInnerRim = (rq - innerRimR) * oscale;
    float dCore = (rq - coreR) * oscale;

    // 1. Delicate prismatic caustic halo shadow around the soap-bubble perimeter
    float haloDist = max(dOuter, 0.0);
    float outerHalo = (1.0 - smoothstep(0.0, 0.16, haloDist)) * fadeOut * openVis;
    if (outerHalo > 0.001) {
        vec3 haloTint = mix(bubble_tint * 0.7, thin_film_rgb(angPer + time * 0.12), 0.32 + 0.28 * h);
        lay(o, haloTint, outerHalo * 0.38);
    }

    // 2. Orbiting iridescent satellite bubbles & micro-droplets (circular in untwisted polar space)
    float dropAura = 0.0;
    if (micro_bubbles && rq > 1.02 && rRaw < 1.66) {
        float nC = max(count, 2.0);
        float segW = TAU / nC;
        float orbHalfW = segW * 0.5;
        float rawA = mod(ang - openTurn + orbHalfW, TAU);
        float orbId = mod(floor(rawA / segW), nC);
        float orbAng = mod(rawA, segW) - orbHalfW;
        float orbHeat = clamp(heat(orbId), 0.0, 1.0);

        // Primary satellite soap bubble per slice
        float angOff1 = sin(time * 0.75 + orbId * 2.17) * orbHalfW * 0.42;
        float rOrb1 = 1.21 + 0.055 * cos(time * 0.95 + orbId * 1.63) + 0.055 * orbHeat;
        vec2 c1 = vec2((orbAng - angOff1) * rq, rq - rOrb1);
        float rad1 = 0.048 + 0.015 * orbHeat;
        float d1 = (length(c1) - rad1) * oscale;

        // Secondary medium iridescent droplet
        float angOff2 = cos(time * 1.15 - orbId * 2.71) * orbHalfW * 0.68;
        float rOrb2 = 1.34 + 0.042 * sin(time * 1.25 - orbId * 1.91) + 0.035 * orbHeat;
        vec2 c2 = vec2((orbAng - angOff2) * rq, rq - rOrb2);
        float rad2 = 0.025 + 0.008 * orbHeat;
        float d2 = (length(c2) - rad2) * oscale;

        // Fine mist micro-bead
        float angOff3 = sin(time * 1.55 + orbId * 3.41) * orbHalfW * 0.78;
        float rOrb3 = 1.13 + 0.035 * sin(time * 1.7 + orbId * 0.89);
        vec2 c3 = vec2((orbAng - angOff3) * rq, rq - rOrb3);
        float rad3 = 0.014;
        float d3 = (length(c3) - rad3) * oscale;

        // Render whichever satellite bubble covers this pixel with full 3D soap-film shading
        vec2 localC = c1 / max(rad1, 0.001);
        float dBest = d1;
        if (d2 < dBest) {
            dBest = d2;
            localC = c2 / max(rad2, 0.001);
        }
        if (d3 < dBest) {
            dBest = d3;
            localC = c3 / max(rad3, 0.001);
        }
        float bMask = cover(dBest) * fadeOut;
        if (bMask > 0.001) {
            float lr2 = dot(localC, localC);
            float lz = sqrt(max(1.0 - lr2, 0.0001));
            float bFres = pow(max(1.0 - lz, 0.0), 2.2);
            vec3 bFilm = thin_film_rgb(0.65 * lz + orbId * 0.23 + time * 0.14);
            float bGlint = exp(-dot(localC - vec2(-0.34, 0.36), localC - vec2(-0.34, 0.36)) * 18.0);
            vec3 bCol = mix(bubble_tint * 0.65, bFilm, 0.35 + 0.55 * bFres) + vec3(1.0) * bGlint * 0.92;
            lay(o, bCol, bMask * (0.48 + 0.48 * bFres + 0.35 * bGlint));
        }
        dropAura = (1.0 - smoothstep(0.0, 0.055, max(dBest, 0.0))) * (0.22 + 0.42 * orbHeat) * fadeOut * openVis;
    }

    // 3. Main iridescent soap-bubble prism lens membrane
    float lensMask = cover(dOuter) * (1.0 - cover(dInnerRim));
    if (lensMask > 0.001) {
        // Curved spherical-cap bubble dome normal (steep glossy rim, gentle lens dome)
        float domeT = clamp((rq - innerRimR) / max(outerR - innerRimR, 0.10), 0.0, 1.0);
        float domeSlope = pow(domeT, 1.55) * 0.72 + (1.0 - domeT) * 0.18;
        vec2 domeNxy = radialDir * domeSlope;

        // Swirling Marangoni convection eddies warping soap-film thickness
        float swirlSpin = time * 0.32 * swirl_flow;
        float cs = cos(swirlSpin);
        float sn = sin(swirlSpin);
        vec2 qSpin = vec2(q.x * cs - q.y * sn, q.x * sn + q.y * cs);
        float eddyA = fbm(qSpin * 2.4 + vec2(0.7, -1.3));
        float eddyB = fbm(qSpin * 4.2 + vec2(eddyA * 1.8 * swirl_flow, -eddyA * 1.4 * swirl_flow));

        // Mouse wake stirring local film thickness into luminous rainbow ripples
        float mDist = length(q - mouseQ);
        float mouseStir = exp(-mDist * 2.5) * mWeight * (0.45 + 0.35 * sin(mDist * 14.0 - time * 3.8));

        // Optical path difference (OPD) = 2 * n * thickness * cos(theta)
        float zDome = sqrt(max(1.0 - min(dot(domeNxy, domeNxy), 0.94), 0.06));
        float thickness = 0.55 + 0.85 * eddyB * swirl_flow + 0.38 * domeT + 0.42 * mouseStir + 0.22 * sin(s.angle * 3.0 + rq * 4.5);
        float opd = thickness * (0.55 + 0.45 * zDome);
        vec3 filmCol = thin_film_rgb(opd);
        vec3 filmShift = thin_film_rgb(opd + 0.26);

        // Curved prism lens refraction of backdrop() with chromatic dispersion (3 calls total)
        float refrAmp = (0.048 * lens_power) * (0.45 + 0.75 * domeT);
        vec2 refrVec = -domeNxy * refrAmp + vec2(eddyA - 0.5, eddyB - 0.5) * 0.018 * lens_power;
        float dispK = 0.28 * lens_power * (1.0 + 0.6 * h);
        float bgR = backdrop(p + refrVec * (1.0 + dispK), 0.10).r;
        float bgG = backdrop(p + refrVec, 0.14).g;
        float bgB = backdrop(p + refrVec * (1.0 - dispK), 0.20).b;
        vec3 refrBg = vec3(bgR, bgG, bgB);

        // Fresnel reflectivity + studio window specular highlights on curved bubble dome
        float fresnel = pow(max(1.0 - zDome, 0.0), 2.3);
        vec3 nrm = normalize(vec3(domeNxy, zDome));
        vec2 lPos = mouse_on > 0.5 ? normalize(mouse + vec2(0.0001, 0.0)) : vec2(-0.58, 0.81);
        vec3 lDir1 = normalize(vec3(lPos * 0.68, 0.73));
        vec3 lDir2 = normalize(vec3(-lPos * 0.55, 0.83));
        vec3 hVec1 = normalize(lDir1 + vec3(0.0, 0.0, 1.0));
        vec3 hVec2 = normalize(lDir2 + vec3(0.0, 0.0, 1.0));
        float spec1 = pow(max(dot(nrm, hVec1), 0.0), 34.0);
        float spec2 = pow(max(dot(nrm, hVec2), 0.0), 16.0);

        // Label-zone optical polarization keeps white text razor-sharp over BOTH #000000 & #ffffff
        float labelZone = exp(-sq((rq - 0.72) / 0.16));
        float bgMix = 0.14 * (1.0 - 0.45 * labelZone);
        if (desktop) {
            bgMix *= 0.68;
        }
        float filmLumCap = mix(0.46, 0.18, labelZone);
        vec3 unpickedBubble = bubble_tint * (0.72 + 0.25 * eddyA)
                            + refrBg * bgMix
                            + filmCol * (filmLumCap + 0.42 * fresnel)
                            + filmShift * (0.14 * mouseStir);
        // Glossy curved specular glints (gentler over text center, blazing near rim)
        unpickedBubble += vec3(0.95, 0.98, 1.0) * (spec1 * 0.65 + spec2 * 0.24) * (1.0 - 0.58 * labelZone);

        // Curved liquid-meniscus Plateau borders along twisted slice dividers
        float dDivArc = (halfW - abs(s.angle)) * rq;
        float plateauCore = 1.0 - smoothstep(max(0.004, px), max(0.015, px * 3.0), dDivArc);
        float plateauGlow = exp(-sq((dDivArc - 0.020) / 0.014)) * (1.0 - 0.45 * labelZone);
        unpickedBubble = mix(unpickedBubble, mix(filmShift, vec3(0.96, 0.98, 1.0), 0.55), plateauCore * 0.68);
        unpickedBubble += filmCol * plateauGlow * 0.35;

        // Picked bubble wedge: pressurized luminous iridescent opal-prism swell!
        vec3 pastelFilm = mix(vec3(0.84, 0.90, 0.98), filmCol, 0.34);
        vec3 pickedBubble = mix(pastelFilm, mix(accent, vec3(1.0, 0.94, 0.99), 0.66), 0.44);
        pickedBubble += refrBg * 0.14 + vec3(1.0) * (spec1 * 0.42 + fresnel * 0.26);
        // Guarantee luminous high-key opal surface over both #000000 and #ffffff for dark text_picked
        pickedBubble = clamp(pickedBubble, vec3(0.68, 0.76, 0.88), vec3(1.0, 0.98, 1.0));
        // Crisp tinted violet-prism Plateau rib outlines the picked wedge cleanly
        pickedBubble = mix(pickedBubble, mix(bubble_tint, accent, 0.45), plateauCore * 0.58);

        vec3 bubbleCol = mix(unpickedBubble, pickedBubble, h);

        // Razor-thin prismatic soap-meniscus outer rim ring
        float rimBand = 1.0 - smoothstep(0.0, max(0.026, px * 3.5), outerR - rq);
        vec3 rimPrism = mix(filmCol, vec3(1.0), 0.48 + 0.25 * h);
        bubbleCol = mix(bubbleCol, rimPrism, rimBand * 0.82);

        // Strong optical opacity so dark polarized backing holds contrast cleanly on white desktops
        float memAlpha = desktop ? 0.97 : 0.94;
        lay(o, bubbleCol, lensMask * memAlpha);
    }

    // 4. Midnight-pearl optical aperture center (0.0..0.398) - solid high-contrast center
    float rimMask = cover(dInnerRim);
    if (rimMask > 0.001) {
        // Curved iridescent mother-of-pearl meniscus bezel (0.354..0.398)
        float rT = clamp((rq - coreR) / max(innerRimR - coreR, 0.001), 0.0, 1.0);
        float rArch = sin(rT * 3.14159265);
        vec3 pearlFilm = thin_film_rgb(angPer + rT * 0.45 + time * 0.15);
        vec3 bezelCol = mix(bubble_tint * 1.4, mix(pearlFilm, vec3(0.92, 0.95, 1.0), 0.42), 0.42 + 0.36 * rArch);

        // Deep velvety darkroom indigo aperture core (0.0..0.354) for >16:1 contrast with pearl text_center
        float coreMask = cover(dCore);
        float microSheen = noise(p * 24.0 / oscale);
        vec3 coreCol = mix(bubble_tint * 0.45, vec3(0.032, 0.024, 0.070), 0.62) * (0.90 + 0.20 * microSheen);
        coreCol += pearlFilm * (0.055 * smoothstep(0.20, 0.35, rq));

        vec3 centerCol = mix(bezelCol, coreCol, coreMask);
        float innerEdge = 1.0 - smoothstep(max(0.004, px), max(0.011, px * 2.5), abs(rq - coreR));
        centerCol = mix(centerCol, mix(pearlFilm, vec3(1.0), 0.55), innerEdge * 0.78);

        lay(o, centerCol, rimMask);
    }

    // 5. Iridescent surface-tension progress arc gliding inside the pearl bezel
    float progCov = progress_arc(p, 0.376 * oscale, 0.018 * oscale);
    if (progCov > 0.001) {
        vec3 progPrism = mix(accent, thin_film_rgb(angPer + time * 0.25), 0.48);
        vec3 progCol = mix(progPrism, vec3(1.0), 0.32);
        lay(o, progCol, progCov);
        o.rgb += progPrism * progCov * 0.34 * fadeOut * openVis;
    }

    // 6. Picked blister prismatic rainbow caustic bloom & droplet shimmer
    float causticAura = (1.0 - smoothstep(0.0, 0.24, haloDist)) * hPop * fadeOut * openVis;
    if (causticAura > 0.001 || dropAura > 0.001) {
        vec3 auraCol = mix(accent, thin_film_rgb(angPer + 0.3 + time * 0.2), 0.55);
        o.rgb += auraCol * (causticAura * 0.40 + dropAura * 0.34);
    }

    return o;
}
