const float PI = 3.14159265;
const float OPEN_TURN = 0.5236;

float sq(float x) { return x * x; }

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 1e-5 ? 1e-5 : x);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

vec3 macaronFlavor(float id) {
    float k = mod(floor(id + 0.5), 3.0);
    if (k < 0.5) {
        return pistachio_col;
    }
    if (k < 1.5) {
        return raspberry_col;
    }
    return cocoa_col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Velvet Parisian patisserie ribbon-box linen backdrop
    float weave = sin(p.x * 42.0) * sin(p.y * 42.0) * 0.025;
    float softNoise = fbm(p * 2.8);
    vec3 plumDeep = vec3(0.118, 0.075, 0.098);
    vec3 plumSoft = vec3(0.185, 0.118, 0.145);
    vec3 col = mix(plumDeep, plumSoft, softNoise * 0.65) + weave;
    // Delicate gold-tinted patisserie salon spotlight
    float halo = exp(-sq(r * 0.82)) * 0.24;
    col += vec3(0.18, 0.12, 0.09) * halo;
    col *= 0.78 + 0.22 * (1.0 - smoothstep(0.65, 2.2, r));
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68) {
        return o;
    }

    float vis = smoothstep(0.0, 0.14, open);
    if (vis <= 0.001) {
        return o;
    }

    float openVis = clamp(open, 0.0, 1.0);
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);
    float t = time * speed;

    vec2 ps = p / mix(0.84, 1.0, clamp(open, 0.0, 1.08));
    float rs = length(ps);
    float as = safe_atan(ps.y, ps.x);
    vec2 dirs = vec2(cos(as), sin(as));

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(ps, turn);
    float heatMix = clamp(s.heat, 0.0, 1.0);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    // Smooth scallop dome arch tapering cleanly to 0 at slice boundaries
    float taper = cos(u * 1.5707963);
    float pop = s.heat * 0.052 * taper;

    // Patisserie display case warm studio key light steered by mouse
    vec2 lightXY = mix(vec2(-0.44, 0.56), clamp(mouse * 0.78, vec2(-1.0), vec2(1.0)), mouse_on * 0.8);
    vec3 lightDir = normalize(vec3(lightXY, 0.80));

    // --- 1. Scalloped macaron wreath geometry (adapts to ANY count 2..12) ---
    float scallopLift = 0.068 * pow(max(taper, 0.0), 0.78);
    float shellOuterR = 0.962 + scallopLift + pop;
    float shellInnerR = 0.402;

    // Ruffled meringue "feet" (pieds) protruding beneath the smooth domed shell edge
    float frillFreq = clamp(count * 6.0, 18.0, 60.0);
    float frillPhase = (s.angle / halfW) * PI * 4.0;
    float feetNoise = noise(vec2(cos(as), sin(as)) * 22.0 + vec2(rs * 18.0, 3.1));
    float feetRuffle = 0.015 * sin(frillPhase) + 0.012 * cos(frillPhase * 2.0 + 1.1) + (feetNoise - 0.5) * 0.022;
    float feetOuterR = shellOuterR + 0.056 * (0.42 + 0.58 * taper) + feetRuffle;

    // Soft Parisian box shadow underneath scalloped wreath
    float shD = rs - (feetOuterR + 0.02);
    float dropShadow = (1.0 - smoothstep(-0.08, 0.24, shD)) * 0.46 * openVis * fadeOut;
    lay(o, vec3(0.06, 0.025, 0.035), dropShadow);

    // --- 2. Dark chocolate ganache piping cushion peeking between shells ---
    float dFeet = rs - feetOuterR;
    float feetCov = cover(dFeet);
    vec3 flavorCol = macaronFlavor(s.id);
    // Picked flavor shifts to radiant champagne gold-leaf patisserie shell (tapered at valleys)
    vec3 activeFlavor = mix(flavorCol, accent, heatMix * smoothstep(0.0, 0.18, 1.0 - u));

    if (feetCov > 0.001) {
        // Porous, airy baked meringue "feet" texture
        float pore1 = noise(ps * 46.0 + vec2(4.2, -3.1));
        float pore2 = noise(ps * 88.0 - vec2(1.9, 6.7));
        float pores = smoothstep(0.28, 0.72, pore1 * 0.65 + pore2 * 0.35);

        vec3 feetBase = mix(activeFlavor * 0.84, vec3(0.98, 0.95, 0.89), 0.28);
        vec3 feetPoreCol = mix(feetBase * 0.68, ganache_col * 1.15, 0.25);
        vec3 feetCol = mix(feetPoreCol, feetBase * 1.05, pores);

        // Crevice darkening under the overhanging domed macaron cap
        float overhangAO = 1.0 - smoothstep(shellOuterR - 0.01, shellOuterR + 0.038, rs);
        feetCol *= 1.0 - 0.26 * overhangAO;

        // Visible dark ganache piping band seamlessly bridging valleys between macarons
        float valleyGanache = smoothstep(0.84, 0.99, u);
        feetCol = mix(feetCol, ganache_col * 1.15, valleyGanache);

        lay(o, feetCol, feetCov * vis);
    }

    // --- 3. Smooth satin-domed macaron meringue shell petals ---
    // Physical separation valley between adjacent macarons (count 2..12)
    float arcFromEdge = (halfW - abs(s.angle)) * max(rs, 0.001);
    float seamHalf = mix(0.017, 0.012, clamp((count - 2.0) / 10.0, 0.0, 1.0));
    float dShellOuter = rs - shellOuterR;
    float dShellInner = shellInnerR - rs;
    float dShellSide = seamHalf - arcFromEdge;

    float roundR = 0.046;
    vec2 qCorner = vec2(max(dShellOuter + roundR, 0.0), max(dShellSide + roundR, 0.0));
    float dShell = max(max(dShellOuter, dShellInner), max(dShellSide, length(qCorner) - roundR));
    float shellCov = cover(dShell);

    if (shellCov > 0.001) {
        float radialT = clamp((rs - shellInnerR) / max(shellOuterR - shellInnerR, 0.001), 0.0, 1.0);
        // Sculpted domed almond-meringue curvature normal
        float domeR = (radialT - 0.50) * 1.65;
        float domeA = (s.angle / halfW) * 0.85;
        vec2 domeGrad = dirs * domeR + vec2(-dirs.y, dirs.x) * domeA;
        vec3 shellN = normalize(vec3(domeGrad * 0.42, 0.90));

        float diff = 0.62 + 0.38 * max(dot(shellN, lightDir), 0.0);
        float satinSpec = pow(max(dot(shellN, lightDir), 0.0), 18.0);
        // Fine almond-flour eggshell micro-texture
        float almondGrain = fbm(ps * 16.0 + vec2(2.3, -4.1));

        // Unpicked pastel shell with delicate warm satin glow
        vec3 pastelShade = flavorCol * (0.90 + 0.14 * diff + 0.06 * (almondGrain - 0.5));
        // Soft glossy eggshell rim shoulder highlight (kept soft across label band)
        float labelBand = exp(-sq((rs - 0.69) / 0.15));
        pastelShade += vec3(1.0, 0.98, 0.95) * satinSpec * (0.28 - 0.12 * labelBand);

        // Picked gilded shell: brushed 24k gold-leaf sheen & sparkling foil flecks
        vec3 goldBase = mix(accent * 0.94, vec3(0.99, 0.89, 0.55), 0.36 * diff);
        if (gold_leaf) {
            float foilN = noise(ps * 28.0 + vec2(sin(t * 0.9) * 0.4, cos(t * 0.7) * 0.4));
            float foilN2 = noise(ps * 54.0 - vec2(t * 0.3, -t * 0.2));
            float flake = smoothstep(0.62, 0.82, foilN * 0.6 + foilN2 * 0.4);
            float glint = pow(max(dot(normalize(shellN + vec3((foilN - 0.5) * 0.5, (foilN2 - 0.5) * 0.5, 0.0)), lightDir), 0.0), 22.0);
            goldBase = mix(goldBase, vec3(1.0, 0.96, 0.76), flake * 0.34);
            goldBase += vec3(1.0, 0.92, 0.62) * glint * 0.48 * (1.0 - 0.45 * labelBand);
        }

        vec3 shellCol = mix(pastelShade, goldBase, heatMix);

        // Subtle toasted-meringue edge warmth & crisp inner ganache trim line
        float edgeShade = 1.0 - smoothstep(0.0, 0.052, -dShell);
        shellCol = mix(shellCol, mix(shellCol * 0.78, ganache_col * 1.4, 0.25), edgeShade * 0.55);

        // Delicate confectioner's powdered sugar dusting on outer shell shoulders
        if (sugar_dust > 0.01) {
            float s1 = hash(floor(ps * 135.0));
            float s2 = noise(ps * 36.0 + vec2(7.1, -2.6));
            float shoulderMask = smoothstep(0.66, 0.96, radialT) * (1.0 - 0.7 * labelBand);
            float sugarSpecks = step(0.84, s1) * smoothstep(0.35, 0.80, s2) * shoulderMask * clamp(sugar_dust, 0.0, 1.5);
            float softDust = smoothstep(0.45, 0.88, s2) * shoulderMask * 0.18 * clamp(sugar_dust, 0.0, 1.5);
            shellCol = mix(shellCol, vec3(1.0, 0.99, 0.97), clamp(sugarSpecks * 0.72 + softDust, 0.0, 0.78));
        }

        lay(o, shellCol, shellCov * vis);
    }

    // --- 4. Fluted Parisian doily lace & dark Valrhona cocoa ganache center (0.0..0.415) ---
    // Continuous radial geometry (NEVER using s.id inside the center medallion!)
    float doilyR = 0.412 + 0.013 * cos(as * 24.0);
    float dDoily = rs - doilyR;
    float doilyCov = cover(dDoily);
    if (doilyCov > 0.001) {
        vec3 doilyCol = mix(vec3(0.95, 0.90, 0.82), accent, 0.48);
        float scallopShade = 0.84 + 0.16 * cos(as * 24.0);
        lay(o, doilyCol * scallopShade, doilyCov * vis);
    }

    float coreR = 0.376;
    float dCore = rs - coreR;
    float coreCov = cover(dCore);
    if (coreCov > 0.001) {
        // Silky piped dark chocolate ganache spiral rosette (periodic & seam-free!)
        float piping = 0.5 + 0.5 * sin(6.0 * as + rs * 22.0);
        float gNoise = fbm(ps * 7.5 + vec2(-3.2, 5.1));
        vec3 gDark = ganache_col * 0.78;
        vec3 gRich = ganache_col * 1.38;
        vec3 coreCol = mix(gDark, gRich, (0.45 * piping + 0.35 * gNoise) * smoothstep(0.05, 0.34, rs));
        // Glossy tempered-chocolate specular highlight
        vec3 chocN = normalize(vec3(dirs * (0.28 * sin(6.0 * as + rs * 22.0)), 0.95));
        float chocSpec = pow(max(dot(chocN, lightDir), 0.0), 26.0);
        coreCol += vec3(0.45, 0.30, 0.24) * chocSpec * smoothstep(0.14, 0.36, rs);
        // Fine metallic gold pastry ring inlaid at edge of ganache core
        float goldRing = exp(-sq((rs - 0.352) / 0.009));
        coreCol = mix(coreCol, accent * 1.06, goldRing * 0.86);
        lay(o, coreCol, coreCov * vis);
    }

    // --- 5. Progress arc (molten 24k gold patisserie ribbon) ---
    float prog = progress_arc(ps, 0.388, 0.022);
    if (prog > 0.001) {
        vec3 progCol = mix(accent, vec3(1.0, 0.95, 0.74), 0.42);
        lay(o, progCol, prog * 0.96 * vis);
        o.rgb += accent * prog * 0.22 * openVis * vis;
    }

    // --- 6. Gold-leaf shimmer sparkles drifting near picked macaron ---
    if (gold_leaf && heatMix > 0.001) {
        float shimmerWave = 0.5 + 0.5 * sin(t * 3.4 + rs * 16.0 + as * 4.0);
        float halo = exp(-sq((rs - (feetOuterR + 0.03)) / 0.12)) * heatMix * taper * fadeOut * openVis;
        o.rgb += accent * halo * (0.20 + 0.14 * shimmerWave);
    }

    return o;
}
