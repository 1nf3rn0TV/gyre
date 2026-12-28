float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, (abs(v.x) + abs(v.y) < 0.0001) ? 0.0001 : v.x);
}

// Thin-film photonic-crystal interference palette tuned between gold, teal, and sapphire
vec3 frustuleIridescence(float phase, vec3 goldCol, vec3 tealCol) {
    float c1 = 0.5 + 0.5 * cos(phase);
    float c2 = 0.5 + 0.5 * cos(phase + 2.15);
    float c3 = 0.5 + 0.5 * cos(phase + 4.35);
    vec3 sapph = vec3(0.16, 0.48, 0.88);
    vec3 col = mix(tealCol, goldCol, c1);
    col = mix(col, sapph, c2 * 0.34);
    col += goldCol * sq(c3) * 0.22;
    return col;
}

// Darkfield microscope condenser slide background
vec3 ground(vec2 p) {
    float r = length(p);
    float t = time * speed * 0.2;
    float field = 1.0 - smoothstep(0.25, 1.85, r);
    float dust = fbm(p * 3.4 + vec2(t * 0.25, -t * 0.18));
    vec3 col = mix(slide_bg * 0.65, slide_bg * 1.45 + teal_shift * 0.045, field);
    // Faint darkfield optical lens flare ring
    float ring = exp(-sq((r - 1.28) / 0.18)) * 0.065;
    col += mix(teal_shift, accent, 0.42) * ring * (0.6 + 0.4 * dust);
    // Subtle suspended microscope slide micro-specks
    float speck = smoothstep(0.88, 0.99, noise(p * 26.0 + vec2(t * 0.15, 0.0)));
    col += accent * speck * 0.09 * field;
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

    // Exact match to [wheel]: open_turn = 0.3142, twist = 0.0
    float turn = (1.0 - open) * 0.3142;
    Slice s = slice_at(p, turn);

    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float edgeTaper = cos(u * 1.5707963);
    float heatMix = clamp(s.heat, 0.0, 1.0);
    float pop = max(s.heat, 0.0) * edgeTaper;

    vec2 q = p / max(openBloom, 0.05);
    float qr = length(q);
    float qa = safe_atan(q);
    vec2 qDir = q / max(qr, 0.0001);

    // Oblique darkfield condenser illumination reacting to mouse
    vec2 lamp = mix(vec2(0.55 * cos(t * 0.35), 0.55 * sin(t * 0.35)), mouse * 0.9, clamp(mouse_on, 0.0, 1.0));
    vec3 lightDir = normalize(vec3(lamp, 0.72));
    vec3 viewDir = vec3(0.0, 0.0, 1.0);
    vec3 halfVec = normalize(lightDir + viewDir);

    // --- Sculpted Centric Diatom Frustule Silhouette ---
    // Alternating raised/undulating valve lobes with C1-smooth crenulated margin beads
    float lobeArch = 0.032 * cos(u * 3.14159265);
    float crenulation = 0.009 * cos(u * 12.5663706);
    float valveR = 0.955 + lobeArch + crenulation + pop * 0.042;
    float dValve = qr - valveR;

    // Outer optical micrometer index tabs protruding past the vernier stage at each slice axis
    float tabAng = abs(s.angle) * qr;
    float tabBand = max(abs(qr - 1.135) - 0.042, tabAng - 0.022);
    float dTab = tabBand - 0.006;

    // Floating vernier optical ring around frustule
    float vernierR = 1.095;
    float dVernierRing = abs(qr - vernierR) - 0.048;

    vec4 o = vec4(0.0);

    // 1. Darkfield Phase-Contrast Optical Halo (authentic Fresnel bright/dark edge ring)
    float haloOuter = exp(-sq((qr - (valveR + 0.075)) / 0.145)) * fadeOut * openClamped;
    float haloSharp = exp(-sq((qr - (valveR + 0.026)) / 0.022)) * fadeOut * openClamped;
    float haloDark = exp(-sq((qr - (valveR + 0.048)) / 0.032)) * fadeOut * openClamped;
    lay(o, slide_bg * 0.3, haloDark * 0.58);
    float phaseAngle = dot(qDir, normalize(lamp + vec2(0.001, 0.0))) * 2.2 + t * 0.55;
    vec3 haloCol = frustuleIridescence(phaseAngle, accent, teal_shift);
    o.rgb += haloCol * (haloOuter * 0.24 + haloSharp * 0.42) * halo_glow;

    // 2. Subtle Darkfield Specimen Slide Rim & Vernier Caliper Scale
    if (vernier_on) {
        // Semi-transparent optical reticle glass rim
        float vRingCov = cover(dVernierRing) * fadeOut;
        if (vRingCov > 0.001) {
            vec3 glassTint = mix(slide_bg, teal_shift * 0.22, 0.28);
            lay(o, glassTint, vRingCov * 0.44 * openClamped);
        }

        // Precision 60-division vernier sub-ticks + count-aligned major radial ticks
        float rotA = qa + turn;
        float finePhase = fract(rotA * 60.0 / TAU + 0.5) - 0.5;
        float fineDist = abs(finePhase) * (TAU / 60.0) * qr;
        float fineTick = (1.0 - smoothstep(0.0025, 0.0055 + px, fineDist))
            * smoothstep(1.052, 1.060, qr) * (1.0 - smoothstep(1.095, 1.103, qr));

        float midPhase = fract(rotA * 12.0 / TAU + 0.5) - 0.5;
        float midDist = abs(midPhase) * (TAU / 12.0) * qr;
        float midTick = (1.0 - smoothstep(0.0035, 0.007 + px, midDist))
            * smoothstep(1.048, 1.056, qr) * (1.0 - smoothstep(1.124, 1.132, qr));

        // Major slice-aligned caliper hairline & protruding pointer bead
        float majorTick = (1.0 - smoothstep(0.0045, 0.009 + px, tabAng))
            * smoothstep(1.032, 1.040, qr) * (1.0 - smoothstep(1.148, 1.158, qr));
        float tabCov = cover(dTab) * fadeOut;

        float tickAlpha = clamp(fineTick * 0.52 + midTick * 0.72 + majorTick * 0.95, 0.0, 1.0) * fadeOut * openClamped;
        vec3 tickCol = mix(teal_shift * 0.9 + vec3(0.18), accent, clamp(majorTick + heatMix * edgeTaper * 0.65, 0.0, 1.0));
        lay(o, tickCol, tickAlpha * 0.86);

        if (tabCov > 0.001) {
            vec3 tabCol = mix(slide_bg * 1.5 + teal_shift * 0.28, accent, 0.25 + 0.65 * heatMix);
            lay(o, tabCol, tabCov * 0.88 * openClamped);
            float tabRim = exp(-sq(dTab / max(0.008, 1.2 * px)));
            o.rgb += mix(teal_shift, accent, heatMix) * tabRim * 0.35 * fadeOut * openClamped;
        }

        // Crisp concentric micrometer hairline circles
        float hairInner = exp(-sq((qr - 1.048) / max(0.005, 1.0 * px))) * fadeOut;
        float hairOuter = exp(-sq((qr - 1.140) / max(0.005, 1.0 * px))) * fadeOut;
        lay(o, mix(teal_shift, accent, 0.35), (hairInner * 0.45 + hairOuter * 0.30) * openClamped);
    }

    // 3. Sculpted Symmetry-Grooved Diatom Frustule Body
    float valveCov = cover(dValve);
    if (valveCov > 0.001) {
        // Actinoptychus alternating raised/recessed sector undulation (even vs odd slice relief)
        float parity = mod(s.id, 2.0) * 2.0 - 1.0;
        float sectorWave = cos(u * 1.5707963);
        float heightSector = 0.08 * parity * sq(sectorWave);

        // Fine concentric striae & beaded silica puncta (areolae rows)
        float ringFreq = 34.0;
        float angFreq = max(floor(18.0 / max(count * 0.14, 0.5)), 6.0);
        float striaeR = sin(qr * ringFreq * 3.14159265);
        float striaeA = cos(u * angFreq * 3.14159265);
        float puncta = smoothstep(-0.15, 0.65, striaeR * striaeA);
        float concentricGroove = 0.5 + 0.5 * cos(qr * 52.0);

        // Hyaline costae (sculpted smooth silica ribs along slice borders and central spine)
        float dividerDist = abs(abs(s.angle) - halfW) * qr;
        float costaEdge = 1.0 - smoothstep(0.008, 0.032, dividerDist);
        float costaMid = (1.0 - smoothstep(0.004, 0.016, abs(s.angle) * qr)) * smoothstep(0.42, 0.58, qr) * (1.0 - smoothstep(0.82, 0.94, qr));
        float marginCollar = smoothstep(0.84, 0.95, qr);

        // 3D normal from sector undulation, radial ribs, and micro-puncta
        vec2 tangDir = vec2(-qDir.y, qDir.x);
        float dH_dr = (cos(qr * ringFreq * 3.14159265) * 0.22 + marginCollar * 0.45);
        float dH_dt = (-2.0 * sectorWave * sin(u * 1.5707963) * sign(s.angle + 0.00001) * parity * 0.35 + costaEdge * 0.28 + striaeA * 0.14);
        vec3 nValve = normalize(vec3(qDir * dH_dr + tangDir * dH_dt, 1.0));

        float ndl = clamp(dot(nValve, lightDir), 0.0, 1.0);
        float spec = pow(max(dot(nValve, halfVec), 0.0), 36.0);
        float broadSpec = pow(max(dot(nValve, halfVec), 0.0), 8.0);
        float fresnel = pow(max(1.0 - clamp(nValve.z, 0.0, 1.0), 0.0), 2.4);

        // Structural thin-film diffraction phase
        float diffPhase = qr * 8.5 + dot(nValve.xy, lamp) * 5.2 + heightSector * 14.0 + t * 0.45;
        vec3 irid = frustuleIridescence(diffPhase, accent, teal_shift);

        // Unpicked darkfield frustule: deep velvet slide-teal/indigo floor with golden-teal sculpted ribs
        vec3 darkFloor = mix(slide_bg * 1.15, mix(slide_bg, teal_shift * 0.28, 0.35), 0.35 + 0.35 * ndl);
        // Sculpted areolae shimmer softly outside label center, preserving high text contrast (>10:1)
        float labelQuiet = exp(-sq((qr - 0.68) / 0.15));
        float detailWeight = (0.36 + 0.64 * (1.0 - labelQuiet * 0.72)) * clamp(iridescence, 0.0, 1.6);

        vec3 col = darkFloor;
        col += irid * puncta * (0.14 + 0.16 * broadSpec) * detailWeight;
        col += mix(teal_shift, accent, 0.55) * concentricGroove * 0.05 * detailWeight;

        // Luminous darkfield hyaline ribs (costae) & crenulated frustule margin
        vec3 costaCol = mix(teal_shift, accent, 0.55 + 0.35 * cos(diffPhase));
        col = mix(col, costaCol * (0.58 + 0.55 * broadSpec), costaEdge * 0.85);
        col += costaCol * costaMid * 0.26 * (1.0 - labelQuiet * 0.65);
        col = mix(col, mix(col, irid * 0.78, 0.52), marginCollar * (0.45 + 0.45 * puncta));

        // Crystalline phase-contrast rim along valve perimeter
        float rimLine = exp(-sq(dValve / max(0.015, 1.8 * px)));
        col += mix(accent, vec3(1.0, 0.96, 0.82), 0.45) * (rimLine * 0.62 + spec * 0.52 * detailWeight + fresnel * 0.16);

        // Picked sector: oblique darkfield flash illuminates valve into radiant golden-amber diffraction
        vec3 pickedCol = mix(accent, mix(accent, vec3(1.0, 0.94, 0.72), 0.36), 0.30 + 0.45 * broadSpec);
        pickedCol = mix(pickedCol, irid * 1.12, 0.22 * clamp(iridescence, 0.0, 1.5));
        pickedCol += vec3(0.24, 0.19, 0.08) * (puncta * 0.38 + costaEdge * 0.45);
        float pickMask = heatMix * smoothstep(0.385, 0.415, qr) * smoothstep(0.0, 0.08, 1.0 - u);
        col = mix(col, pickedCol, pickMask * 0.94);

        lay(o, col, valveCov * 0.97 * openClamped);
    }

    // 4. Central Hyaline Area / Diatom Nodule (r < 0.39, strictly continuous, zero s.id!)
    float coreR = 0.388;
    float dCore = qr - coreR;
    float coreCov = cover(dCore);
    if (coreCov > 0.001) {
        float cNorm = clamp(qr / coreR, 0.0, 1.0);
        // Subtle Airy-disk phase rings inside darkfield central nodule (continuous polar coords)
        float airy = 0.5 + 0.5 * cos(cNorm * 22.0 - t * 0.8);
        float micro = noise(vec2(cos(qa), sin(qa)) * 4.0 + vec2(cNorm * 2.5, 0.0));
        vec3 coreCol = mix(slide_bg * 0.72, slide_bg * 1.35 + teal_shift * 0.06, sq(cNorm));
        coreCol += mix(teal_shift, accent, 0.45) * airy * 0.045 * smoothstep(0.30, 0.95, cNorm) * (0.7 + 0.3 * micro);

        // Subtle curved glass ocular sheen
        float cRim = smoothstep(0.76, 1.0, cNorm);
        coreCol += mix(teal_shift, accent, 0.5) * sq(cRim) * 0.24;

        lay(o, coreCol, coreCov * 0.98 * openClamped);
    }

    // Beaded silica pearl collar ringing the central hyaline eye (continuous, no s.id!)
    float collarRing = exp(-sq((qr - coreR) / max(0.013, 1.5 * px)));
    float pearlBeads = 0.5 + 0.5 * cos((qa + turn) * 36.0);
    vec3 collarCol = mix(teal_shift, accent, 0.45 + 0.45 * pearlBeads);
    lay(o, collarCol, collarRing * (0.68 + 0.28 * pearlBeads) * openClamped);

    // 5. Illuminated Progress Arc in the central hyaline bezel groove
    float prog = progress_arc(p, coreR * openBloom, 0.022 * openBloom);
    if (prog > 0.001) {
        vec3 progCol = mix(accent, vec3(1.0, 0.97, 0.84), 0.35);
        lay(o, progCol, prog * 0.96 * openClamped);
        o.rgb += accent * prog * 0.30 * openClamped;
    }

    return o;
}
