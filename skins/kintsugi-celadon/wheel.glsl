float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) < 0.00001 ? 0.00001 : 0.0));
}

float sq(float x) {
    return x * x;
}

vec2 hash2(vec2 p) {
    return vec2(
        hash(p + vec2(2.31, 4.17)),
        hash(p + vec2(7.13, 1.89))
    );
}

// Fine Song-dynasty celadon glaze crazing network (kan'nyu)
float glaze_craze(vec2 uv) {
    vec2 g = floor(uv);
    vec2 f = fract(uv);
    float d1 = 8.0;
    float d2 = 8.0;
    for (int y = 0; y < 3; y++) {
        for (int x = 0; x < 3; x++) {
            vec2 off = vec2(float(x) - 1.0, float(y) - 1.0);
            vec2 rnd = hash2(g + off);
            vec2 diff = off + 0.16 + 0.68 * rnd - f;
            float d = dot(diff, diff);
            if (d < d1) {
                d2 = d1;
                d1 = d;
            } else if (d < d2) {
                d2 = d;
            }
        }
    }
    return sqrt(d2) - sqrt(d1);
}

// Hand-thrown porcelain plate silhouette with artisanal wobble, shard steps, and kake gold rim chips
float ceramic_outer_r(float ang, float au, float sliceId, float heatPop) {
    float wobble = pottery_wobble * (
        0.018 * sin(ang * 3.0 + 0.72) +
        0.013 * cos(ang * 5.0 - 1.18) +
        0.008 * sin(ang * 7.0 + 2.35)
    );
    // Slight artisanal re-joined shard offset & gold-mended rim chip (kake) at fracture seams
    float shardStep = (hash(vec2(sliceId, 3.91)) - 0.5) * 0.026 * pottery_wobble;
    float rimNotch = -0.026 * exp(-sq((1.0 - au) / 0.09));
    // Subtle hand-molded flute wave along each shard rim
    float lipCurve = 0.014 * cos(au * 1.5707963);
    return 1.015 + wobble + shardStep + rimNotch + lipCurve + 0.050 * heatPop;
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Charred Japanese cedar (shou sugi ban) tea-table wood grain
    float grainWave = fbm(vec2(p.x * 2.2, p.y * 10.5 + sin(p.x * 3.4) * 0.6));
    float fineWood = noise(vec2(p.x * 7.0, p.y * 46.0));
    vec3 cedar = vec3(0.088, 0.074, 0.062) * (0.80 + 0.34 * grainWave + 0.08 * fineWood);
    // Soft museum gallery spotlight pooling gently around the porcelain disc
    float spot = exp(-r * r * 0.82);
    vec3 col = cedar + vec3(0.068, 0.062, 0.052) * spot;
    col *= 1.0 - 0.34 * smoothstep(0.65, 2.1, r);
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
    float turn = (1.0 - open) * 0.1745;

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

    float lightAng = mouse_on > 0.5 ? safe_atan(mouse.x, mouse.y) : -0.68;
    vec2 lightDir = normalize(vec2(sin(lightAng), cos(lightAng)) + vec2(0.0001, 0.0));

    float outerR = ceramic_outer_r(ang, au, s.id, hPop);
    float innerCollarR = 0.402;
    float sealCoreR = 0.354;

    float dOuter = (rq - outerR) * oscale;
    float dCollar = (rq - innerCollarR) * oscale;
    float dSealCore = (rq - sealCoreR) * oscale;

    // 1. Warm ceramic contact & floating shadow beneath the hand-thrown porcelain plate
    vec2 shOff = vec2(0.018, -0.028) * oscale;
    Slice sSh = slice_at(p - shOff, turn);
    float shAng = safe_atan((p - shOff).x, (p - shOff).y);
    float auSh = clamp(abs(sSh.angle) / max(sSh.width * 0.5, 0.05), 0.0, 1.0);
    float outerSh = ceramic_outer_r(shAng, auSh, sSh.id, max(sSh.heat, 0.0));
    float dSh = (sSh.r / oscale - outerSh) * oscale;
    float shAlpha = (1.0 - smoothstep(-0.02, 0.15, dSh)) * 0.54 * fadeOut * openVis;
    lay(o, vec3(0.032, 0.026, 0.020), shAlpha);

    // 2. Glazed Song celadon porcelain shards repaired with raised Kintsugi gold veins
    float discMask = cover(dOuter) * (1.0 - cover(dCollar));
    if (discMask > 0.001) {
        // Organic wheel-thrown pottery concentric throwing grooves & glaze pooling
        float glazeCloud = fbm(q * 3.6 + vec2(s.id * 1.13, -s.id * 0.77));
        float throwRing = sin(rq * 82.0 + glazeCloud * 2.2) * 0.5 + 0.5;
        float rimT = clamp((rq - innerCollarR) / max(outerR - innerCollarR, 0.10), 0.0, 1.0);

        // Subtle curved plate lip dome normal for ceramic clear-coat specular reflection
        float lipSlope = (rimT - 0.52) * 0.55 + (throwRing - 0.5) * 0.06;
        vec3 nrm = normalize(vec3(radialDir * lipSlope, 1.0));
        vec3 lDir3 = normalize(vec3(lightDir * 0.64, 0.77));
        vec3 hVec = normalize(lDir3 + vec3(0.0, 0.0, 1.0));
        float ndl = max(dot(nrm, lDir3), 0.0);
        float glazeSpec = pow(max(dot(nrm, hVec), 0.0), 32.0);
        float glazeSoft = pow(max(dot(nrm, hVec), 0.0), 8.0);

        // Single backdrop() call for subtle authentic glassy clear-coat ceramic reflection
        vec3 bgCoat = backdrop(p + nrm.xy * 0.08, 0.42);

        // Fine hairline celadon glaze crazing (kan'nyu) with deeper jade glaze pooling
        float crazeD = glaze_craze(q * 7.8 + vec2(s.id * 0.53, 1.17));
        float crazeLine = (1.0 - smoothstep(0.015, 0.065, crazeD)) * glaze_crazing;
        float labelZone = exp(-sq((rq - 0.72) / 0.16));

        // Base misty jade celadon porcelain color (opaque high-contrast light glaze for sumi-ink text)
        vec3 deepJade = celadon * vec3(0.72, 0.84, 0.80);
        vec3 paleLip = mix(celadon, vec3(0.88, 0.93, 0.89), 0.34);
        vec3 baseGlaze = mix(deepJade, celadon, 0.55 + 0.30 * glazeCloud + 0.15 * throwRing);
        // Subtle paler glaze thinning at the rolled porcelain lip & kiln warmth near foot
        baseGlaze = mix(baseGlaze, paleLip, smoothstep(0.78, 0.98, rimT) * 0.55);
        // Translucent deeper jade tint in hairline crazing fissures (softened gently over label center)
        baseGlaze = mix(baseGlaze, deepJade * 0.76, crazeLine * (0.44 - 0.20 * labelZone));
        // Apply warm museum directional lighting + glassy ceramic clear-coat specular
        vec3 unpickedShard = baseGlaze * (0.82 + 0.24 * ndl)
                           + vec3(0.96, 0.99, 0.96) * (glazeSpec * 0.22 + glazeSoft * 0.06)
                           + (bgCoat - baseGlaze) * 0.06;
        // Clamp porcelain surface firmly in light readable range over both black & white desktops
        unpickedShard = clamp(unpickedShard, vec3(0.54, 0.64, 0.59), vec3(0.96, 0.98, 0.96));

        // Picked porcelain shard: heated by molten-gold kiln luster into warm luminous spun-gold celadon!
        vec3 gildedBody = mix(celadon, mix(accent, vec3(1.0, 0.93, 0.70), 0.54), 0.78);
        vec3 pickedShard = gildedBody * (0.88 + 0.20 * ndl + 0.08 * throwRing)
                         + vec3(1.0, 0.96, 0.82) * (glazeSpec * 0.28);
        pickedShard = mix(pickedShard, accent * 0.85, crazeLine * 0.26 * (1.0 - 0.5 * labelZone));
        pickedShard = clamp(pickedShard, vec3(0.68, 0.56, 0.28), vec3(1.0, 0.96, 0.78));

        vec3 shardCol = mix(unpickedShard, pickedShard, h);

        // --- Raised Kintsugi Molten-Gold Fracture Veins ---
        // Shared seam angle ensures jagged crack matches seamlessly across adjacent shards!
        float sideSign = s.angle >= 0.0 ? 1.0 : -1.0;
        float seamAng = ang - s.angle + sideSign * halfW;
        vec2 seamDir = vec2(sin(seamAng), cos(seamAng));
        float jag = (noise(seamDir * 3.8 + vec2(rq * 6.2, 1.4)) - 0.5) * 0.044
                  + (noise(seamDir * 7.6 - vec2(rq * 13.5, 2.9)) - 0.5) * 0.018;
        float jagEnv = smoothstep(0.39, 0.52, rq) * smoothstep(0.0, 0.12, 1.015 - rq);
        float signedEdge = (halfW - abs(s.angle)) * rq * sideSign;
        float dMainCrack = abs(signedEdge - jag * jagEnv);

        // Secondary delicate tributary Kintsugi branch cracks curving gracefully away from label center
        float branchSeed = hash(vec2(s.id, 6.73));
        float branchSide = branchSeed > 0.5 ? 1.0 : -1.0;
        float b1Target = 0.905 + 0.035 * sin(u * 4.2 + s.id * 1.9) + (noise(q * 11.0) - 0.5) * 0.022;
        float dBranch1 = abs(rq - b1Target) + smoothstep(0.15, 0.92, abs(u - branchSide * 0.58)) * 0.16;
        float b2Target = 0.505 + 0.032 * cos(u * 3.8 - s.id * 2.3) + (noise(q * 12.5 + vec2(3.1)) - 0.5) * 0.018;
        float dBranch2 = abs(rq - b2Target) + smoothstep(0.12, 0.85, abs(u + branchSide * 0.50)) * 0.14;

        // Gold-mended kake rim chip patch right at the outer fracture notch
        float dKake = length(vec2((halfW - abs(s.angle)) * rq, outerR - rq)) - 0.028;

        // Combine primary fracture vein, fine gold tributaries, and kake rim fill
        float mainHalfW = (0.0165 + 0.005 * noise(q * 18.0)) * crack_width;
        float subHalfW = 0.009 * crack_width;

        float mainProf = clamp(1.0 - dMainCrack / max(mainHalfW, 0.002), 0.0, 1.0);
        float sub1Prof = clamp(1.0 - dBranch1 / max(subHalfW, 0.002), 0.0, 1.0);
        float sub2Prof = clamp(1.0 - dBranch2 / max(subHalfW, 0.002), 0.0, 1.0);
        float kakeProf = clamp(1.0 - max(dKake, 0.0) / 0.014, 0.0, 1.0);

        float veinProf = max(max(mainProf, kakeProf), max(sub1Prof, sub2Prof) * 0.88);
        float veinMask = smoothstep(0.06, 0.32, veinProf);

        // Dark red-black urushi raw lacquer shadow edge hugging each gold vein
        float urushiBorder = smoothstep(0.0, 0.24, max(
            clamp(1.0 - dMainCrack / max(mainHalfW * 1.55, 0.003), 0.0, 1.0),
            max(clamp(1.0 - dBranch1 / max(subHalfW * 1.6, 0.003), 0.0, 1.0),
                clamp(1.0 - dBranch2 / max(subHalfW * 1.6, 0.003), 0.0, 1.0)) * 0.8
        )) * (1.0 - veinMask);

        // Check adjacent shard heat so the shared fracture seam ignites brightly on BOTH sides
        float nC = max(count, 2.0);
        float neighId = mod(floor(s.id + 0.5) + sideSign + nC, nC);
        float seamHeat = max(h, clamp(heat(neighId), 0.0, 1.0) * smoothstep(0.0, 0.08, max(0.08 - dMainCrack, 0.0)));

        // 3D raised hammered maki-e 24k gold vein shading
        float domeRidge = sqrt(max(veinProf, 0.0));
        float goldDust = noise(q * 64.0 + vec2(1.7, -2.9));
        float veinSpec = pow(max(dot(radialDir, lightDir) * 0.5 + 0.5, 0.0), 6.0);
        vec3 solidGold = mix(vec3(0.72, 0.52, 0.16), accent, 0.55 + 0.30 * domeRidge);
        solidGold += vec3(1.0, 0.95, 0.72) * (0.28 * domeRidge * veinSpec + 0.14 * goldDust);

        // Molten kiln-gold ignition pulse flowing along veins of the picked shard!
        float moltenWave = 0.72 + 0.28 * sin(rq * 15.0 - time * 4.4 + s.id * 1.3);
        float ignite = kiln_ignition ? seamHeat : seamHeat * 0.35;
        vec3 moltenGold = mix(accent, vec3(1.0, 0.96, 0.76), 0.48 + 0.42 * domeRidge * moltenWave);
        vec3 goldCol = mix(solidGold, moltenGold, ignite);

        // Composite urushi lacquer rim, raised gold veins, and warm kiln glow bleeding onto glaze
        shardCol = mix(shardCol, vec3(0.18, 0.09, 0.05), urushiBorder * 0.65);
        float heatBleed = exp(-dMainCrack * 28.0) * ignite * (1.0 - 0.55 * labelZone);
        shardCol += accent * heatBleed * 0.32;
        shardCol = mix(shardCol, goldCol, veinMask);

        // Subtle golden-brown stoneware lip rim edging the outer rim of the porcelain disc
        float outerLip = 1.0 - smoothstep(0.0, max(0.022, px * 3.0), outerR - rq);
        vec3 lipRimCol = mix(vec3(0.46, 0.38, 0.28), accent, 0.32 + 0.55 * h);
        shardCol = mix(shardCol, lipRimCol, outerLip * 0.72);

        lay(o, shardCol, discMask);
    }

    // 3. Recessed unglazed dark stoneware kiln-seal center & gold collar (0.0..0.402)
    float collarMask = cover(dCollar);
    if (collarMask > 0.001) {
        // Raised Kintsugi gold lacquer collar framing the center stoneware seal (0.354..0.402)
        float colT = clamp((rq - sealCoreR) / max(innerCollarR - sealCoreR, 0.001), 0.0, 1.0);
        float colArch = sin(colT * 3.14159265);
        float colDust = noise(q * 58.0);
        vec3 goldCollar = mix(vec3(0.52, 0.36, 0.12), accent, 0.45 + 0.42 * colArch);
        goldCollar += vec3(1.0, 0.94, 0.72) * (0.20 * colArch * max(dot(radialDir, lightDir), 0.0) + 0.08 * colDust);

        // Unglazed dark iron-stoneware clay center medallion (0.0..0.354) - high contrast for ivory text_center
        float sealMask = cover(dSealCore);
        float clayGrain = noise(q * 48.0);
        float wheelGroove = sin(rq * 110.0) * 0.03;
        vec3 clayCol = vec3(0.105, 0.086, 0.072) * (0.88 + 0.22 * clayGrain + wheelGroove);
        // Subtle incised potter's stamp ring near outer edge of stoneware medallion
        float stampRing = 1.0 - smoothstep(max(0.004, px), max(0.010, px * 2.4), abs(rq - 0.312));
        clayCol = mix(clayCol, vec3(0.055, 0.044, 0.036), stampRing * 0.65);

        vec3 centerCol = mix(goldCollar, clayCol, sealMask);
        float urushiSeam = 1.0 - smoothstep(max(0.004, px), max(0.011, px * 2.5), abs(rq - sealCoreR));
        centerCol = mix(centerCol, vec3(0.22, 0.11, 0.05), urushiSeam * 0.72);

        lay(o, centerCol, collarMask);
    }

    // 4. Molten-gold Kintsugi progress arc inlaid inside the raised gold collar
    float progCov = progress_arc(p, 0.378 * oscale, 0.019 * oscale);
    if (progCov > 0.001) {
        vec3 progCol = mix(accent, vec3(1.0, 0.97, 0.80), 0.48);
        lay(o, progCol, progCov);
        o.rgb += accent * progCov * 0.32 * fadeOut * openVis;
    }

    // 5. Warm molten kiln-gold ember halo rising from the picked porcelain shard
    if (kiln_ignition) {
        float emberHalo = (1.0 - smoothstep(0.0, 0.24, max(dOuter, 0.0))) * hPop * fadeOut * openVis;
        if (emberHalo > 0.001) {
            float spark = 0.75 + 0.25 * noise(q * 18.0 - vec2(0.0, time * 2.2));
            vec3 emberCol = mix(accent, vec3(1.0, 0.72, 0.28), 0.42);
            o.rgb += emberCol * emberHalo * 0.42 * spark;
        }
    }

    return o;
}
