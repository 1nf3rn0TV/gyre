float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, (abs(v.x) + abs(v.y) < 0.0001) ? 0.0001 : v.x);
}

// Velvety dark emerald-indigo aviary backdrop
vec3 ground(vec2 p) {
    float r = length(p);
    float t = time * speed * 0.15;
    float sway = fbm(p * 2.1 + vec2(t * 0.3, -t * 0.2));
    float vig = 1.0 - smoothstep(0.18, 1.95, r);
    vec3 darkBase = vec3(0.025, 0.055, 0.062);
    vec3 lush = mix(emerald * 0.24, sapphire * 0.26, 0.45 + 0.35 * sway);
    vec3 col = mix(darkBase, lush, vig * 0.78);
    // Faint iridescent pollen shimmer
    float glint = smoothstep(0.84, 0.99, noise(p * 14.0 + vec2(0.0, t * 0.35)));
    col += mix(accent, magenta_sheen, sway) * glint * 0.08 * vig;
    return col;
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float openClamped = clamp(open, 0.0, 1.0);
    float openBloom = mix(0.24, 1.0, clamp(open, 0.0, 1.18));
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);
    float t = time * speed;

    // Exact match to [wheel]: open_turn = 0.5236, twist = 0.14
    float turn = (1.0 - open) * 0.5236 + 0.14 * (length(p) - 0.7);
    Slice s = slice_at(p, turn);

    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    // Smooth cosine taper at plume edges so hover pop never tears slice boundaries
    float edgeTaper = cos(u * 1.5707963);
    float heatMix = clamp(s.heat, 0.0, 1.0);
    float pop = max(s.heat, 0.0) * edgeTaper;

    vec2 q = p / max(openBloom, 0.05);
    float qr = length(q);
    float qa = safe_atan(q);
    vec2 qDir = q / max(qr, 0.0001);
    vec2 qTang = vec2(-qDir.y, qDir.x);

    // Directional studio sheen lamp driven by mouse
    vec2 lamp = mix(vec2(-0.42, 0.65), mouse * 0.95, clamp(mouse_on, 0.0, 1.0));
    vec3 lightDir = normalize(vec3(lamp, 0.82));
    vec3 viewDir = vec3(0.0, 0.0, 1.0);
    vec3 halfVec = normalize(lightDir + viewDir);

    // --- Plume Silhouette with Plush Overlapping Barbed Fringe ---
    // Rounded peacock feather crest per slice
    float plumeArch = 0.155 * pow(max(edgeTaper, 0.0), 0.72);
    float baseTip = 0.97 + plumeArch + pop * 0.068;

    // Swept herringbone barb coordinate flowing outward from each slice's central rachis
    float barbSign = (s.angle >= 0.0) ? 1.0 : -1.0;
    float barbDensity = mix(18.0, 34.0, clamp((plumage - 0.4) / 1.1, 0.0, 1.0));
    float breeze = 0.025 * edgeTaper * sin(t * 1.6 + s.id * 1.3 + qr * 3.5);
    float barbCoord = (qr * 1.35 - abs(s.angle) * (1.25 + 0.45 / max(halfW, 0.18)) + breeze) * barbDensity;
    float barbWave = sin(barbCoord);
    float barbFine = sin(barbCoord * 2.7 + 0.8);

    // Barbed feathery tips extending organically into plush fringe up to r ~ 1.28
    float fringeFreq = 26.0 * max(halfW / 0.39, 0.55);
    float tipBarb = 0.5 + 0.5 * sin(s.angle * fringeFreq + 0.45 * sin(s.angle * fringeFreq * 0.37 + s.id));
    float tipNotch = pow(max(tipBarb, 0.0), 1.6) * smoothstep(0.0, 0.18, 1.0 - u);
    float fringeReach = (0.045 + 0.092 * tipNotch) * (0.42 + 0.58 * edgeTaper);
    float outerEdge = baseTip + fringeReach;
    float dPlume = qr - outerEdge;

    // Soft fluffy feather-down barbule wisp alpha near outer fringe
    float inFringe = smoothstep(baseTip - 0.04, outerEdge + 0.01, qr);
    float barbSeparation = smoothstep(-0.35, 0.45, barbWave + 0.35 * barbFine);
    float plumeAlphaRaw = cover(dPlume) * mix(1.0, 0.48 + 0.52 * barbSeparation, inFringe);

    vec4 o = vec4(0.0);

    // 1. Plush velvety drop shadow underneath the fanned plumage
    float shadowD = qr - (baseTip + 0.03);
    float shadowA = (1.0 - smoothstep(-0.04, 0.24, shadowD)) * fadeOut * openClamped;
    lay(o, vec3(0.015, 0.028, 0.035), shadowA * 0.58);

    // 2. Main Overlapping Barbed Peacock Plumes
    if (plumeAlphaRaw > 0.001) {
        // Fine barb strand relief and micro-barbule sheen normal
        float barbStrand = 0.5 + 0.5 * barbWave;
        float barbule = 0.5 + 0.5 * barbFine;
        float strandTex = mix(barbStrand, barbule, 0.35);

        // Anisotropic silk barb normal tilted along the herringbone barb direction
        vec2 barbDir = normalize(qDir * 0.78 + qTang * (barbSign * 0.62));
        vec2 acrossBarb = vec2(-barbDir.y, barbDir.x);
        vec3 nPlume = normalize(vec3(
            acrossBarb * (cos(barbCoord) * 0.36 * plumage) + qDir * (0.18 * (qr - 0.65)),
            1.0
        ));

        // Anisotropic Marschner-like silk sheen along feather barbules
        float anisoDot = abs(dot(normalize(vec3(barbDir, 0.25)), halfVec));
        float silkBand = pow(max(1.0 - anisoDot, 0.0), 5.5);
        float spec = pow(max(dot(nPlume, halfVec), 0.0), 26.0);
        float viewTilt = dot(nPlume.xy, lamp) * 2.2 + (qr - 0.68) * 3.8 + (shimmer_on ? sin(t * 1.1 + qr * 4.0) * 0.35 : 0.0);

        // Structural iridescence zones along each plume
        vec3 deepEmerald = emerald * 0.24;
        vec3 richEmerald = emerald * 0.92;
        vec3 deepSapphire = sapphire * 0.42;
        vec3 brightSapphire = sapphire * 1.45 + vec3(0.04, 0.18, 0.32);

        // Outer mini-ocellus eye-spot perched in the crest of each plume (scales cleanly for count 2..12)
        vec2 eyeCenter = vec2(0.0, 0.96 + pop * 0.045);
        float eyeScale = clamp(halfW / 0.38, 0.62, 1.25);
        vec2 ep = vec2((s.angle / max(halfW, 0.001)) * 1.08, (qr - eyeCenter.y) / (0.132 * eyeScale));
        float eyeR = length(ep * vec2(1.12, 1.0));
        // Subtle kidney-notch indent on lower side of peacock eye-spot (strict edge0 < edge1)
        float lowerIndent = 1.0 - smoothstep(-0.55, 0.15, ep.y);
        float kidneyR = eyeR + 0.12 * exp(-sq(ep.x / 0.38)) * lowerIndent;

        float inEyeCore = 1.0 - smoothstep(0.32, 0.46, kidneyR);
        float inEyeTeal = (1.0 - smoothstep(0.56, 0.70, eyeR)) * (1.0 - inEyeCore);
        float inEyeBronze = (1.0 - smoothstep(0.76, 0.94, eyeR)) * (1.0 - smoothstep(0.50, 0.64, eyeR));
        float inEyeMagenta = (1.0 - smoothstep(0.92, 1.12, eyeR)) * (1.0 - smoothstep(0.72, 0.88, eyeR));

        // Base velvety plume coloration engineered for high label readability at label_radius = 0.69
        float labelZone = exp(-sq((qr - 0.69) / 0.17));
        vec3 baseVelvet = mix(deepEmerald, deepSapphire, 0.32 + 0.26 * sq(u));
        vec3 iridMid = mix(richEmerald, brightSapphire, 0.5 + 0.5 * sin(viewTilt));
        iridMid = mix(iridMid, magenta_sheen * 0.75, sq(0.5 + 0.5 * cos(viewTilt * 1.4 + 1.2)) * 0.38);

        vec3 col = mix(baseVelvet, iridMid * 0.44, 0.36 + 0.32 * strandTex);
        // Keep unpicked label ring lush dark emerald-indigo so cream text stays >10:1
        float pickEdge = smoothstep(0.0, 0.08, 1.0 - u);
        col = mix(col, baseVelvet * 0.85, labelZone * (1.0 - heatMix * pickEdge) * 0.65);

        // Paint the jewel-like miniature peacock ocellus on each plume crest
        vec3 eyeCol = col;
        eyeCol = mix(eyeCol, magenta_sheen * (0.78 + 0.32 * silkBand), inEyeMagenta * 0.82);
        eyeCol = mix(eyeCol, accent * (0.82 + 0.35 * silkBand), inEyeBronze * 0.88);
        eyeCol = mix(eyeCol, mix(emerald * 1.25, vec3(0.15, 0.85, 0.78), 0.55), inEyeTeal * 0.92);
        eyeCol = mix(eyeCol, sapphire * 0.34 + vec3(0.02, 0.03, 0.10), inEyeCore * 0.96);
        // Glossy indigo glint inside mini-ocellus pupil
        float pupilGlint = exp(-sq(length(ep - vec2(-0.14, 0.16)) / 0.18)) * inEyeCore;
        eyeCol += mix(vec3(0.35, 0.62, 1.0), magenta_sheen, 0.35) * pupilGlint * 0.55;
        col = mix(col, eyeCol, smoothstep(0.78, 0.88, qr));

        // Luminous bronze-emerald iridescent outer barb fringe
        vec3 fringeCol = mix(accent * 0.88, mix(emerald * 1.35, magenta_sheen, 0.42 + 0.42 * sin(viewTilt)), 0.45 * strandTex);
        col = mix(col, fringeCol, inFringe * 0.76);

        // Slender bronze-tinted central quill shaft (rachis) fading gently under text
        float rachis = 1.0 - smoothstep(0.004, 0.013, abs(s.angle) * qr);
        col = mix(col, mix(accent * 0.65, emerald * 0.5, 0.35), rachis * 0.52 * (1.0 - labelZone * 0.68));

        // Soft overlapping plumage shadow tucked along slice seam
        float seamShade = smoothstep(0.84, 1.0, u);
        col *= (1.0 - seamShade * 0.46);
        float seamHighlight = exp(-sq((u - 0.94) / 0.055)) * smoothstep(0.45, 0.95, qr);
        col += mix(emerald, accent, 0.5) * seamHighlight * 0.22;

        // Anisotropic silk shimmer across every barbule
        float sheenAmt = (shimmer_on ? 1.0 : 0.45) * (0.12 + 0.24 * (1.0 - labelZone * 0.65));
        vec3 sheenTint = mix(emerald * 1.4, mix(accent, magenta_sheen, 0.45 + 0.45 * sin(viewTilt)), 0.58);
        col += sheenTint * (silkBand * sheenAmt + spec * 0.22) * (0.55 + 0.45 * strandTex);

        // Picked plume: structural crystals tilt into blazing gilded bronze-gold with sapphire/magenta spark
        vec3 pickedBase = mix(accent, vec3(0.98, 0.84, 0.46), 0.24 + 0.30 * silkBand);
        pickedBase = mix(pickedBase, mix(pickedBase, emerald * 1.35 + vec3(0.25, 0.30, 0.08), 0.24), sq(u) * 0.65);
        pickedBase += vec3(0.18, 0.14, 0.06) * strandTex;
        // Preserve vibrant jewel eye-spot contrast even on picked plume tip
        vec3 pickedTip = mix(pickedBase, eyeCol * 1.15 + accent * 0.16, smoothstep(0.84, 0.96, qr) * 0.75);
        float pickMask = heatMix * smoothstep(0.385, 0.418, qr) * pickEdge;
        col = mix(col, pickedTip, pickMask * 0.94);

        lay(o, col, plumeAlphaRaw * 0.98 * openClamped);
    }

    // 3. Central Royal Sapphire Ocellus Heart (r < 0.39, continuous, zero s.id!)
    float coreR = 0.388;
    float dCore = qr - coreR;
    float coreCov = cover(dCore);
    if (coreCov > 0.001) {
        float cNorm = clamp(qr / coreR, 0.0, 1.0);
        // Continuous velvety feather-barbs radiating smoothly around central medallion
        vec2 angUV = vec2(cos(qa), sin(qa));
        float radialSilk = 0.5 + 0.5 * sin(cNorm * 28.0 + noise(angUV * 5.0) * 2.5);
        float cZ = sqrt(max(0.001, 1.0 - sq(cNorm) * 0.82));
        vec3 cN = normalize(vec3(q / coreR * 0.72, cZ));
        float cSpec = pow(max(dot(cN, halfVec), 0.0), 22.0);

        // Deep plush royal-indigo pupil -> turquoise-emerald iris -> bronze halo
        vec3 heartDeep = mix(vec3(0.025, 0.04, 0.13), sapphire * 0.42, cNorm * 0.75);
        vec3 irisRing = mix(emerald * 1.15, vec3(0.10, 0.68, 0.64), 0.45);
        vec3 coreCol = mix(heartDeep, irisRing * 0.72, smoothstep(0.74, 0.92, cNorm));
        coreCol = mix(coreCol, magenta_sheen * 0.52, exp(-sq((cNorm - 0.72) / 0.085)) * 0.45);
        coreCol += mix(sapphire * 1.5, emerald * 1.2, cNorm) * radialSilk * 0.055 * smoothstep(0.25, 0.95, cNorm);
        coreCol += vec3(0.55, 0.78, 0.98) * cSpec * 0.16 * smoothstep(0.35, 0.95, cNorm);

        lay(o, coreCol, coreCov * 0.99 * openClamped);
    }

    // Hammered bronze-gold filigree collar ringing the central ocellus heart
    float collar = exp(-sq((qr - coreR) / max(0.015, 1.6 * px)));
    float collarSheen = 0.5 + 0.5 * cos((qa + turn) * 24.0 + dot(qDir, lamp) * 3.0);
    lay(o, mix(accent * 0.82, vec3(1.0, 0.92, 0.66), collarSheen * 0.45), collar * 0.92 * openClamped);

    // 4. Progress Arc nestled in the bronze ocellus collar
    float prog = progress_arc(p, coreR * openBloom, 0.023 * openBloom);
    if (prog > 0.001) {
        vec3 progCol = mix(accent, vec3(1.0, 0.96, 0.82), 0.35);
        lay(o, progCol, prog * 0.97 * openClamped);
        o.rgb += accent * prog * 0.28 * openClamped;
    }

    // 5. Subtle iridescent dust aura around outer plume tips on hover
    if (shimmer_on) {
        float aura = exp(-sq(max(dPlume, 0.0) / 0.11)) * fadeOut * openClamped;
        float auraHeat = heatMix * edgeTaper;
        vec3 auraCol = mix(emerald, mix(accent, magenta_sheen, 0.5 + 0.5 * sin(qa * 3.0 + t)), 0.5 + 0.4 * auraHeat);
        o.rgb += auraCol * aura * (0.10 + 0.22 * auraHeat);
    }

    return o;
}
