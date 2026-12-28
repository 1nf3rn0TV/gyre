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

float sdSegment(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * h);
}

float sdRoundBox(vec2 p, vec2 b, float rad) {
    vec2 q = abs(p) - b;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
}

// Crisp procedural Greek-key (raimongara) thunder-spiral tile in u in [0,6], v in [0,5]
float raimongaraDist(vec2 uv) {
    float d = 9.0;
    // Outer top and bottom framing rails
    d = min(d, abs(uv.y - 4.65));
    d = min(d, abs(uv.y - 0.35));
    // Interlocking square spiral fretwork segments
    d = min(d, sdSegment(uv, vec2(0.0, 1.10), vec2(1.05, 1.10)));
    d = min(d, sdSegment(uv, vec2(1.05, 1.10), vec2(1.05, 3.90)));
    d = min(d, sdSegment(uv, vec2(1.05, 3.90), vec2(4.95, 3.90)));
    d = min(d, sdSegment(uv, vec2(4.95, 3.90), vec2(4.95, 1.10)));
    d = min(d, sdSegment(uv, vec2(4.95, 1.10), vec2(6.0, 1.10)));
    d = min(d, sdSegment(uv, vec2(4.95, 1.10), vec2(2.05, 1.10)));
    d = min(d, sdSegment(uv, vec2(2.05, 1.10), vec2(2.05, 3.00)));
    d = min(d, sdSegment(uv, vec2(2.05, 3.00), vec2(3.95, 3.00)));
    d = min(d, sdSegment(uv, vec2(3.95, 3.00), vec2(3.95, 2.05)));
    d = min(d, sdSegment(uv, vec2(3.95, 2.05), vec2(3.00, 2.05)));
    return d;
}

// Crisp roasted nori seaweed sheet perched on upper-left bowl rim (r <= 1.28)
float sdNoriTab(vec2 p, out vec2 nUV) {
    vec2 center = vec2(-0.78, 0.78);
    vec2 q = rot2(-0.78) * (p - center);
    // Slight natural toasted paper curl
    q.x += sin(q.y * 12.0) * 0.008;
    nUV = q;
    return sdRoundBox(q, vec2(0.21, 0.145), 0.016);
}

// Pair of tapered lacquered wood hashi (chopsticks) resting across lower-right rim (r <= 1.38)
float sdChopsticks(vec2 p, out float stickIdx, out float alongT) {
    vec2 a1 = vec2(0.62, -0.82);
    vec2 b1 = vec2(1.18, -0.60);
    vec2 a2 = vec2(0.56, -0.90);
    vec2 b2 = vec2(1.14, -0.71);

    vec2 pa1 = p - a1;
    vec2 ba1 = b1 - a1;
    float t1 = clamp(dot(pa1, ba1) / max(dot(ba1, ba1), 0.0001), 0.0, 1.0);
    float r1 = mix(0.013, 0.025, t1);
    float d1 = length(pa1 - ba1 * t1) - r1;

    vec2 pa2 = p - a2;
    vec2 ba2 = b2 - a2;
    float t2 = clamp(dot(pa2, ba2) / max(dot(ba2, ba2), 0.0001), 0.0, 1.0);
    float r2 = mix(0.013, 0.025, t2);
    float d2 = length(pa2 - ba2 * t2) - r2;

    if (d1 < d2) {
        stickIdx = 0.0;
        alongT = t1;
        return d1;
    }
    stickIdx = 1.0;
    alongT = t2;
    return d2;
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Midnight izakaya charred cedar bar counter
    float grain = fbm(vec2(p.x * 1.8, p.y * 5.8));
    vec3 cedarDark = vec3(0.068, 0.044, 0.036);
    vec3 cedarWarm = vec3(0.125, 0.072, 0.052);
    vec3 col = mix(cedarDark, cedarWarm, grain * 0.65);
    // Warm paper-lantern (chochin) glow from above
    float lantern = exp(-sq(length(p - vec2(0.0, 0.45)) * 0.72));
    col += vec3(0.22, 0.10, 0.035) * lantern * 0.65;
    col *= 0.74 + 0.26 * (1.0 - smoothstep(0.6, 2.2, r));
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

    vec2 ps = p / mix(0.85, 1.0, clamp(open, 0.0, 1.06));
    float rs = length(ps);
    float as = safe_atan(ps.y, ps.x);
    vec2 dirs = vec2(cos(as), sin(as));

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(ps, turn);
    float heatMix = clamp(s.heat, 0.0, 1.0);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float taper = cos(u * 1.5707963);

    // Warm izakaya lantern light steered gently by mouse
    vec2 lightXY = mix(vec2(-0.38, 0.56), clamp(mouse * 0.78, vec2(-1.0), vec2(1.0)), mouse_on * 0.8);
    vec3 lightDir = normalize(vec3(lightXY, 0.76));

    float bowlOuterR = 1.045;
    float bowlInnerR = 0.892;

    // --- 1. Bowl drop shadow on midnight counter ---
    float dShadow = length(ps - vec2(0.03, -0.05)) - (bowlOuterR + 0.01);
    float dropShadow = (1.0 - smoothstep(-0.06, 0.24, dShadow)) * 0.56 * openVis * fadeOut;
    lay(o, vec3(0.02, 0.01, 0.008), dropShadow);

    // --- 2. Crisp roasted nori seaweed sheet silhouette tab behind/over upper-left rim ---
    vec2 noriUV = vec2(0.0);
    float dNori = sdNoriTab(ps, noriUV);
    float noriShadow = (1.0 - smoothstep(-0.01, 0.11, dNori - 0.015)) * 0.42 * openVis * fadeOut;
    lay(o, vec3(0.02, 0.015, 0.01), noriShadow);

    float noriCov = cover(dNori);
    if (noriCov > 0.001) {
        float nTex = noise(noriUV * 42.0 + vec2(3.1, -1.7));
        float nFiber = noise(noriUV * vec2(85.0, 22.0));
        vec3 noriDark = vec3(0.032, 0.058, 0.038);
        vec3 noriGreen = vec3(0.078, 0.145, 0.075);
        vec3 noriCol = mix(noriDark, noriGreen, 0.35 * nTex + 0.45 * nFiber);
        // Subtle crisp roasted sheen across nori sheet
        float nSpec = pow(max(dot(normalize(vec3(noriUV * 0.5, 0.88)), lightDir), 0.0), 14.0);
        noriCol += vec3(0.18, 0.24, 0.14) * nSpec * 0.55;
        lay(o, noriCol, noriCov * vis);
    }

    // --- 3. Glazed ceramic ramen bowl rim with Greek-key (raimongara) fretwork ---
    float dBowl = rs - bowlOuterR;
    float bowlCov = cover(dBowl);
    if (bowlCov > 0.001) {
        float rimT = clamp((rs - bowlInnerR) / max(bowlOuterR - bowlInnerR, 0.001), 0.0, 1.0);
        // Exact integer 24 repeats around TAU -> zero -PI/+PI branch-cut seam!
        float tileU = fract((as / TAU) * 24.0) * 6.0;
        float tileV = rimT * 5.0;
        float keyD = raimongaraDist(vec2(tileU, tileV));
        float keyInk = 1.0 - smoothstep(0.19, 0.31, keyD);

        // Obsidian ceramic glaze rim with vermilion & gold-trimmed raimongara band
        vec3 ceramicDark = vec3(0.085, 0.068, 0.072);
        vec3 fretCol = mix(rim_col, accent, 0.18 + 0.25 * heatMix * taper);
        vec3 rimShade = mix(ceramicDark, fretCol, keyInk * smoothstep(0.04, 0.12, rimT) * (1.0 - smoothstep(0.90, 0.98, rimT)));

        // Subtle gold accent hairline along outer lip
        float outerPin = exp(-sq((rimT - 0.94) / 0.035));
        rimShade = mix(rimShade, accent * 0.92, outerPin * 0.58);

        // Rounded ceramic lip lighting & specular glaze catchlight
        float lipCurve = (rimT - 0.5) * 2.0;
        vec3 rimN = normalize(vec3(dirs * lipCurve * 0.72, sqrt(max(1.0 - sq(lipCurve * 0.72), 0.08))));
        float rimDiff = 0.52 + 0.48 * max(dot(rimN, lightDir), 0.0);
        float rimSpec = pow(max(dot(rimN, lightDir), 0.0), 28.0);
        rimShade = rimShade * rimDiff + vec3(1.0, 0.92, 0.80) * rimSpec * 0.52;

        lay(o, rimShade, bowlCov * vis);
    }

    // --- 4. Rich amber tonkotsu broth ripples, sesame-oil beads & narutomaki accents ---
    float dBroth = rs - bowlInnerR;
    float brothCov = cover(dBroth);
    if (brothCov > 0.001) {
        // Gentle thermal convection ripples radiating continuously across the bowl
        float rippleWave = sin(rs * 36.0 - t * 2.1) * 0.5 + 0.5;
        float bNoise = fbm(ps * 4.4 + vec2(t * 0.06, -t * 0.05));
        float noodleHint = sin(rs * 24.0 + bNoise * 5.2) * 0.5 + 0.5;

        vec3 brothDeep = broth_col * 0.62;
        vec3 brothAmber = broth_col * 1.18;
        vec3 brothCol = mix(brothDeep, brothAmber, 0.32 + 0.48 * bNoise);
        // Faint golden ramen noodle strands submerged in the rich amber broth
        float labelBand = exp(-sq((rs - 0.645) / 0.15));
        brothCol = mix(brothCol, vec3(0.68, 0.44, 0.16), noodleHint * 0.14 * (1.0 - 0.65 * labelBand));

        // Floating glistening sesame-oil beads (Voronoi-free grid hash, crisp & fast)
        vec2 oilUV = ps * 14.5 + vec2(sin(t * 0.35) * 0.25, cos(t * 0.28) * 0.25);
        vec2 oilCell = floor(oilUV);
        vec2 oilF = fract(oilUV) - 0.5;
        float oh1 = hash(oilCell);
        float oh2 = hash(oilCell + vec2(31.7, 13.3));
        vec2 oilPos = (vec2(oh1, oh2) - 0.5) * 0.48;
        float oilRad = 0.09 + 0.16 * fract(oh1 * 9.3);
        float oilMask = (1.0 - smoothstep(oilRad * 0.65, oilRad, length(oilF - oilPos))) * step(0.45, oh2);
        float oilEdge = exp(-sq((length(oilF - oilPos) - oilRad * 0.82) / 0.05)) * step(0.45, oh2);
        brothCol += vec3(0.46, 0.28, 0.08) * (oilMask * 0.28 + oilEdge * 0.55) * oil_sheen * (1.0 - 0.62 * labelBand);

        // Slice divider shimmer lines (warm scallion-oil refraction adapting to count 2..12)
        float arcFromEdge = (halfW - abs(s.angle)) * max(rs, 0.001);
        float divLine = exp(-sq(arcFromEdge / 0.011)) * smoothstep(0.39, 0.44, rs);
        brothCol = mix(brothCol, mix(accent, rim_col, 0.32), divLine * 0.42);

        // Picked slice: warm lantern-lit golden tonkotsu shimmer (tapers cleanly to 0 at u = 1.0!)
        float pickedBloom = heatMix * smoothstep(0.0, 0.14, 1.0 - u);
        vec3 pickedBroth = mix(accent * 0.92, vec3(1.0, 0.87, 0.52), 0.32 + 0.28 * rippleWave);
        pickedBroth *= 0.92 + 0.10 * bNoise;
        brothCol = mix(brothCol, pickedBroth, pickedBloom);

        // Wet broth ripple specular catchlight steered by mouse
        vec3 brothN = normalize(vec3(dirs * (rippleWave - 0.5) * 0.22 + vec2(bNoise - 0.5) * 0.14, 0.96));
        float brothSpec = pow(max(dot(brothN, lightDir), 0.0), 26.0);
        brothCol += vec3(1.0, 0.88, 0.62) * brothSpec * (0.36 * oil_sheen) * (1.0 - 0.55 * labelBand);

        // Ceramic inner bowl rim meniscus shadow
        float innerAO = smoothstep(bowlInnerR - 0.095, bowlInnerR, rs);
        brothCol *= 1.0 - 0.42 * innerAO;

        lay(o, brothCol, brothCov * vis);
    }

    // --- 5. Miniature scalloped pink-swirl narutomaki fish-cake accents at outer slice shoulders ---
    // Scales automatically with count (2..12) so they never overlap even at count = 12!
    float narScale = min(1.0, 6.2 / max(count, 1.0));
    float narR = 0.822;
    vec2 narLocal = vec2(s.angle * rs, rs - narR) / max(narScale, 0.35);
    float narAng = safe_atan(narLocal.y, narLocal.x);
    float narRad = length(narLocal);
    float scallopedR = 0.068 + 0.0065 * cos(narAng * 12.0);
    float dNaruto = (narRad - scallopedR) * narScale;
    float narCov = cover(dNaruto) * brothCov;
    if (narCov > 0.001) {
        float nr = narRad / max(scallopedR, 0.001);
        // Classic pink Archimedean spiral inside white fish cake
        float spiral = sin(nr * 14.5 - narAng);
        float pinkSwirl = smoothstep(0.35, 0.72, spiral) * smoothstep(0.06, 0.18, nr) * (1.0 - smoothstep(0.76, 0.88, nr));
        vec3 cakeWhite = vec3(0.98, 0.96, 0.91);
        vec3 cakeCol = mix(cakeWhite, naruto_pink, pinkSwirl * 0.92);
        // Subtle warm broth soak along outer scalloped edge
        cakeCol = mix(cakeCol, mix(cakeWhite, broth_col * 1.4, 0.35), smoothstep(0.84, 1.0, nr));
        // Soft dome shade
        cakeCol *= 0.88 + 0.14 * (1.0 - sq(nr));
        lay(o, cakeCol, narCov * vis);
    }

    // --- 6. Lacquered wood chopsticks (hashi) resting across lower-right bowl rim ---
    float stickIdx = 0.0;
    float alongT = 0.0;
    float dSticks = sdChopsticks(ps, stickIdx, alongT);
    float stickShadow = (1.0 - smoothstep(-0.005, 0.065, dSticks - 0.008)) * 0.45 * openVis * fadeOut;
    lay(o, vec3(0.02, 0.01, 0.008), stickShadow);

    float stickCov = cover(dSticks);
    if (stickCov > 0.001) {
        vec3 lacDark = vec3(0.10, 0.045, 0.032);
        vec3 lacRed = mix(rim_col * 0.78, vec3(0.45, 0.10, 0.07), 0.45);
        vec3 stickCol = mix(lacDark, lacRed, smoothstep(0.55, 0.82, alongT));
        // Gold-lacquer decorative band near chopstick handle
        float goldBand = exp(-sq((alongT - 0.76) / 0.035)) + exp(-sq((alongT - 0.84) / 0.022));
        stickCol = mix(stickCol, accent * 1.08, clamp(goldBand, 0.0, 1.0) * 0.92);
        float stickSpec = pow(max(1.0 - abs(dSticks) * 45.0, 0.0), 3.0);
        stickCol += vec3(0.96, 0.86, 0.70) * stickSpec * 0.24;
        lay(o, stickCol, stickCov * vis);
    }

    // --- 7. Midnight black-lacquer izakaya center medallion (0.0..0.388) ---
    // Continuous circular texture (NEVER using s.id inside center core!)
    float coreR = 0.386;
    float dCore = rs - coreR;
    float coreCov = cover(dCore);
    if (coreCov > 0.001) {
        float lacGrain = fbm(ps * 9.5 + vec2(-2.1, 4.3));
        vec3 coreCol = mix(vec3(0.072, 0.050, 0.046), vec3(0.135, 0.088, 0.072), lacGrain * 0.55);
        // Vermilion & gold double lacquer ring framing the center crest
        float vermRing = exp(-sq((rs - 0.366) / 0.014));
        float goldPin = exp(-sq((rs - 0.340) / 0.007));
        coreCol = mix(coreCol, rim_col * 1.05, vermRing * 0.92);
        coreCol = mix(coreCol, accent * 1.05, goldPin * 0.88);
        // Glossy urushi lacquer highlight
        float urushi = exp(-sq(length(ps - vec2(-0.10, 0.12)) / 0.20));
        coreCol += vec3(0.16, 0.10, 0.06) * urushi;
        lay(o, coreCol, coreCov * vis);
    }

    // --- 8. Progress arc (glowing izakaya lantern-gold ring) ---
    float prog = progress_arc(ps, 0.382, 0.022);
    if (prog > 0.001) {
        vec3 progCol = mix(accent, vec3(1.0, 0.94, 0.72), 0.42);
        lay(o, progCol, prog * 0.96 * vis);
        o.rgb += accent * prog * 0.24 * openVis * vis;
    }

    // --- 9. Rising midnight ramen steam wisps (additive, gently fades before 1.65) ---
    if (steam_wisps) {
        vec2 stUV = vec2(p.x * 2.4 + sin(p.y * 2.8 - t * 1.05) * 0.34, p.y * 1.45 - t * 0.62);
        float sN = fbm(stUV);
        float w1 = exp(-sq((p.x + 0.30 + sin(p.y * 3.0 - t * 1.15) * 0.15) / 0.16));
        float w2 = exp(-sq((p.x - 0.04 + cos(p.y * 2.6 - t * 0.92) * 0.14) / 0.18));
        float w3 = exp(-sq((p.x - 0.34 + sin(p.y * 3.3 - t * 0.78) * 0.13) / 0.15));
        float steam = (w1 * 0.58 + w2 * 0.50 + w3 * 0.52) * smoothstep(0.36, 0.78, sN);
        float env = smoothstep(-0.75, 0.35, p.y) * (1.0 - smoothstep(0.75, 1.54, r));
        o.rgb += vec3(1.0, 0.92, 0.80) * steam * env * fadeOut * openVis * 0.14;
    }

    return o;
}
