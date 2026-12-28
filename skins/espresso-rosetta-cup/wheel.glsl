const float PI = 3.14159265;
const float OPEN_TURN = 0.6283;

float sq(float x) { return x * x; }

float safe_atan(float y, float x) {
    return atan(y, abs(x) < 1e-5 ? 1e-5 : x);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

float smin(float a, float b, float k) {
    float h = clamp(0.5 + 0.5 * (b - a) / max(k, 0.0001), 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

float sdCapsule(vec2 p, vec2 a, vec2 b, float rad) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * h) - rad;
}

// Sculpted protruding top-down porcelain demitasse handle on the right side (+X)
// Stays cleanly inside r <= 1.38 for crisp solid edges before fadeOut.
float sdCupHandle(vec2 p, out vec2 hLocal) {
    // Slightly angled barista handle orientation
    vec2 q = rot2(-0.10) * p;
    hLocal = q;
    // Tapered sculptural ear-handle: thicker crest near outer tip, sleek flared neck
    float neck = sdCapsule(q, vec2(0.96, 0.0), vec2(1.27, 0.0), 0.088);
    // Subtle pinched ceramic waist for authentic top-down porcelain profile
    float pinch = 0.016 * sin(clamp((q.x - 1.02) / 0.28, 0.0, 1.0) * PI);
    float dHandle = neck + pinch;
    return dHandle;
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Dark oiled-walnut espresso bar tabletop
    float grain = fbm(vec2(p.x * 1.9, p.y * 6.4) + vec2(sin(p.y * 2.2) * 0.25, 0.0));
    vec3 walnutDark = vec3(0.082, 0.048, 0.034);
    vec3 walnutWarm = vec3(0.145, 0.084, 0.056);
    vec3 col = mix(walnutDark, walnutWarm, grain * 0.72);
    // Warm overhead pendant lamp pool
    float lamp = exp(-sq(length(p - vec2(-0.22, 0.26)) * 0.72));
    col += vec3(0.14, 0.085, 0.045) * lamp;
    col *= 0.76 + 0.24 * (1.0 - smoothstep(0.6, 2.2, r));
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

    // Gentle scale-in with open spring
    vec2 ps = p / mix(0.86, 1.0, clamp(open, 0.0, 1.06));
    float rs = length(ps);
    float as = safe_atan(ps.y, ps.x);
    vec2 dirs = vec2(cos(as), sin(as));

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(ps, turn);
    float heatMix = clamp(s.heat, 0.0, 1.0);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float taper = cos(u * 1.5707963);

    // Cafe warm lamp light steered subtly by mouse
    vec2 lampXY = mix(vec2(-0.48, 0.56), clamp(mouse * 0.75, vec2(-1.0), vec2(1.0)), mouse_on * 0.8);
    vec3 lightDir = normalize(vec3(lampXY, 0.78));

    // --- 1. Porcelain cup body + protruding side handle unified SDF ---
    float cupOuterR = 1.045;
    float cupInnerR = 0.905;
    vec2 hLocal = vec2(0.0);
    float dHandle = sdCupHandle(ps, hLocal);
    float dCupCircle = rs - cupOuterR;
    // Smooth ceramic kiln-fired junction between cup wall and handle
    float dCupBody = smin(dCupCircle, dHandle, 0.075);

    // Soft cast drop shadow beneath cup and protruding handle
    vec2 pSh = ps - vec2(0.045, -0.055);
    vec2 hShLocal = vec2(0.0);
    float dShBody = smin(length(pSh) - cupOuterR, sdCupHandle(pSh, hShLocal), 0.075);
    float dropShadow = (1.0 - smoothstep(-0.06, 0.24, dShBody)) * 0.54 * openVis * fadeOut;
    lay(o, vec3(0.03, 0.015, 0.01), dropShadow);

    // --- 2. Glazed porcelain cup rim & protruding side handle shading ---
    float bodyCov = cover(dCupBody);
    if (bodyCov > 0.001) {
        // Determine whether pixel is on handle wing or circular cup lip
        float onHandle = smoothstep(cupOuterR - 0.03, cupOuterR + 0.05, rs);

        // Circular lip torus normal
        float rimMid = 0.5 * (cupOuterR + cupInnerR);
        float rimHalf = 0.5 * (cupOuterR - cupInnerR);
        float rimT = clamp((rs - rimMid) / max(rimHalf, 0.001), -1.0, 1.0);
        vec3 rimN = normalize(vec3(dirs * rimT * 0.82, sqrt(max(1.0 - sq(rimT * 0.82), 0.05))));

        // Sculpted handle ridge normal (subtle curved ceramic spine + thumb bevel)
        float hy = clamp(hLocal.y / 0.095, -1.0, 1.0);
        float hx = clamp((hLocal.x - 1.15) / 0.24, -1.0, 1.0);
        // Subtle recessed thumb flute along handle center
        float thumbGroove = exp(-sq(hy * 3.2)) * smoothstep(1.04, 1.18, hLocal.x) * (1.0 - smoothstep(1.26, 1.36, hLocal.x));
        vec2 handleSlope = rot2(0.10) * vec2(hx * 0.45, hy * 0.85 - hy * thumbGroove * 0.35);
        vec3 handleN = normalize(vec3(handleSlope, 0.72));

        vec3 ceramicN = normalize(mix(rimN, handleN, onHandle));
        float diff = max(dot(ceramicN, lightDir), 0.0);
        float spec = pow(max(dot(reflect(-lightDir, ceramicN), vec3(0.0, 0.0, 1.0)), 0.0), 34.0);
        float rimSpec = pow(max(dot(ceramicN, lightDir), 0.0), 12.0);

        // Warm ivory porcelain shading with subtle cool underside bounce
        vec3 porcShadow = porcelain_col * vec3(0.62, 0.58, 0.55);
        vec3 porcLit = mix(porcelain_col, vec3(1.0, 0.99, 0.96), 0.25);
        vec3 porcCol = mix(porcShadow, porcLit, 0.32 + 0.68 * diff);
        // Subtle gold-rimmed espresso demitasse trim hairline near outer lip
        float goldPin = exp(-sq((rs - (cupOuterR - 0.022)) / 0.007)) * (1.0 - onHandle);
        porcCol = mix(porcCol, vec3(0.82, 0.66, 0.34), goldPin * 0.72);
        // Gentle espresso-stain warmth along inner ceramic lip
        float innerWarm = (1.0 - smoothstep(cupInnerR, cupInnerR + 0.032, rs)) * (1.0 - onHandle);
        porcCol = mix(porcCol, mix(crema_col, porcelain_col, 0.48), innerWarm * 0.45);
        // Glossy ceramic kiln glaze catchlight
        porcCol += vec3(1.0, 0.97, 0.92) * (spec * 0.62 + rimSpec * 0.14);
        // Soft crease AO where handle meets cup wall
        float joinAO = exp(-sq((hLocal.x - 1.01) / 0.055)) * exp(-sq(hLocal.y / 0.11)) * onHandle;
        porcCol *= 1.0 - 0.16 * joinAO;

        lay(o, porcCol, bodyCov * vis);
    }

    // --- 3. Silky espresso crema & swirling latte-art rosetta interior ---
    float dLiquid = rs - cupInnerR;
    float liqCov = cover(dLiquid);
    if (liqCov > 0.001) {
        // Dramatic steamed-milk vortex swirl driven by `open` animation
        float swirlSpin = (1.0 - clamp(open, 0.0, 1.08)) * 2.4 * (1.0 - 0.45 * rs);
        vec2 pSwirl = rot2(swirlSpin + sin(t * 0.55) * 0.025) * ps;

        // Domain-warped micro-foam tiger striping (continuous across whole cup)
        float n1 = fbm(pSwirl * 3.8 + vec2(t * 0.05, -t * 0.04));
        float n2 = fbm(pSwirl * 8.2 + vec2(n1 * 1.4, -n1 * 1.1));
        float tiger = smoothstep(0.32, 0.72, n2);

        // Rich espresso crema base (dark enough at label_radius for >10:1 ivory text contrast)
        vec3 cremaDeep = roast_col * 0.95;
        vec3 cremaMid = crema_col;
        vec3 cremaGolden = mix(crema_col * 1.55, vec3(0.68, 0.38, 0.16), 0.38);
        vec3 baseCrema = mix(cremaDeep, cremaMid, 0.35 + 0.55 * n1);
        baseCrema = mix(baseCrema, cremaGolden, tiger * 0.32 * foam_detail);

        // Latte-art rosetta leaf feathering per slice (adapts cleanly to count 2..12)
        float radialT = clamp((rs - 0.39) / max(cupInnerR - 0.39, 0.001), 0.0, 1.0);
        // Feathered barista pour waves curving outward from center along each slice petal
        float featherWave = sin(radialT * 11.5 - u * 4.2 + n1 * 1.8 * foam_detail);
        // Delicate cream-milk rosetta ribbon tracing the outer rim and slice borders (leaves label center clean & dark!)
        float borderRibbon = smoothstep(0.76, 0.96, u) * smoothstep(0.05, 0.25, radialT) * (1.0 - smoothstep(0.84, 1.0, radialT));
        float crownArch = exp(-sq((rs - (0.835 + 0.028 * taper + 0.012 * featherWave)) / 0.028)) * smoothstep(0.0, 0.35, taper);
        float innerCurl = exp(-sq((rs - (0.435 + 0.018 * taper)) / 0.020));
        float foamLace = clamp(borderRibbon * 0.42 + crownArch * 0.78 + innerCurl * 0.55, 0.0, 1.0);
        foamLace *= clamp(foam_detail, 0.0, 1.25);

        // Keep unpicked label band deep velvety espresso crema for high contrast with ivory text
        float labelBand = exp(-sq((rs - 0.66) / 0.15));
        vec3 unpickedCol = mix(baseCrema, accent * 0.84, foamLace * (1.0 - 0.62 * labelBand));
        // Subtle barista cocoa-dusting line right on slice seam
        float seamLine = smoothstep(0.94, 1.0, u);
        unpickedCol = mix(unpickedCol, roast_col * 0.72, seamLine * 0.55);

        // Picked slice: lush poured velvety steamed-milk rosetta bloom!
        float swirlVeins = 0.5 + 0.5 * sin((radialT * 15.0 - sq(u) * 5.2) + n1 * 2.6);
        vec3 milkVelvet = mix(accent * 0.92, vec3(0.99, 0.96, 0.90), 0.35 + 0.35 * swirlVeins);
        // Feathered caramel-crema outline framing the poured milk petal
        float petalEdge = smoothstep(0.78, 0.97, u) + smoothstep(0.85, 0.99, radialT);
        vec3 pickedCol = mix(milkVelvet, cremaGolden * 0.95, clamp(petalEdge, 0.0, 1.0) * 0.35);

        // Smooth tapered milk bloom mask on hover (zero edge shear at u = 1.0!)
        float bloomMask = heatMix * smoothstep(0.0, 0.16, 1.0 - u);
        vec3 liqCol = mix(unpickedCol, pickedCol, bloomMask);

        // Wet espresso meniscus & soft porcelain inner wall shadow
        float wallShadow = smoothstep(cupInnerR - 0.11, cupInnerR, rs);
        liqCol *= 1.0 - 0.38 * wallShadow;
        float meniscus = exp(-sq((rs - (cupInnerR - 0.014)) / 0.014));
        vec3 menN = normalize(vec3(-dirs * 0.65, 0.76));
        float menSpec = pow(max(dot(menN, lightDir), 0.0), 20.0);
        liqCol += vec3(0.98, 0.88, 0.72) * meniscus * (0.14 + 0.42 * menSpec);

        // Glossy micro-crema oil sheen steered by mouse
        vec3 liqN = normalize(vec3((n2 - 0.5) * 0.16, (n1 - 0.5) * 0.16, 0.98));
        float liqSpec = pow(max(dot(liqN, lightDir), 0.0), 28.0);
        liqCol += vec3(0.96, 0.85, 0.70) * liqSpec * (0.22 - 0.12 * labelBand);

        lay(o, liqCol, liqCov * vis);
    }

    // --- 4. Deep ristretto center core with poured-milk tulip ring (0.0..0.385) ---
    // Continuous radial texture (zero s.id dependence in center core!)
    float coreR = 0.385;
    float dCore = rs - coreR;
    float coreCov = cover(dCore);
    if (coreCov > 0.001) {
        float coreSwirl = (1.0 - openVis) * 2.2 + rs * 3.6;
        vec2 pc = rot2(coreSwirl) * ps;
        float cf = fbm(pc * 6.5 + vec2(2.4, -1.7));
        vec3 coreCol = mix(roast_col * 0.88, crema_col * 0.82, cf * 0.42);
        // Subtle latte-art milk collar framing the ristretto medallion
        float collar = exp(-sq((rs - 0.355) / 0.016));
        float innerHalo = exp(-sq((rs - 0.326) / 0.011));
        coreCol = mix(coreCol, accent * 0.92, collar * 0.78);
        coreCol = mix(coreCol, crema_col * 1.35, innerHalo * 0.48);
        // Soft glossy sheen at upper-left of medallion
        float sheen = exp(-sq(length(ps - vec2(-0.11, 0.13)) / 0.22));
        coreCol += vec3(0.14, 0.09, 0.05) * sheen;
        lay(o, coreCol, coreCov * vis);
    }

    // --- 5. Progress arc (warm crema-milk pour ring) ---
    float prog = progress_arc(ps, 0.382, 0.022);
    if (prog > 0.001) {
        vec3 progCol = mix(accent, vec3(1.0, 0.94, 0.82), 0.45);
        lay(o, progCol, prog * 0.96 * vis);
        o.rgb += accent * prog * 0.18 * openVis * vis;
    }

    // --- 6. Rising cafe steam wisps (additive, gentle, fades cleanly before 1.65) ---
    if (steam_on) {
        vec2 stUV = vec2(p.x * 2.6 + sin(p.y * 2.4 - t * 0.9) * 0.32, p.y * 1.5 - t * 0.55);
        float sFlow = fbm(stUV);
        float ribbon1 = exp(-sq((p.x + 0.26 + sin(p.y * 3.1 - t * 1.1) * 0.14) / 0.16));
        float ribbon2 = exp(-sq((p.x - 0.22 + cos(p.y * 2.7 - t * 0.85) * 0.15) / 0.18));
        float steamShape = (ribbon1 * 0.65 + ribbon2 * 0.55) * smoothstep(0.38, 0.78, sFlow);
        float verticalEnv = smoothstep(-0.65, 0.35, p.y) * (1.0 - smoothstep(0.75, 1.52, r));
        float steamAmt = steamShape * verticalEnv * fadeOut * openVis * 0.13;
        o.rgb += vec3(1.0, 0.96, 0.90) * steamAmt;
    }

    return o;
}
