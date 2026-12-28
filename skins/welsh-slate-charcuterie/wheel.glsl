const float PI = 3.14159265;
const float OPEN_TURN = 0.3927;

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

float sdRoundBox(vec2 p, vec2 b, float rad) {
    vec2 q = abs(p) - b;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
}

// Hand-cleft polygonal slate radius adapting smoothly to count (2..12)
// Uses 2x facets when count < 5 so low counts remain an artisan polygonal slab.
float slatePolyRadius(float a, float turn, float nSlices) {
    float sides = nSlices < 5.0 ? nSlices * 2.0 : nSlices;
    float seg = TAU / max(sides, 4.0);
    // Align flat stone facets cleanly with Gyre slice 0 at top (+Y, clockwise)
    float cwTop = 0.5 * PI - a - turn;
    float localA = mod(cwTop + 0.5 * seg, seg) - 0.5 * seg;
    float polyR = 0.995 / max(cos(localA), 0.72);
    // Periodic hand-knapped stone edge micro-chips (zero -PI/+PI seam!)
    vec2 dir = vec2(cos(a), sin(a));
    float chip1 = (noise(dir * 9.5 + vec2(2.1, -3.4)) - 0.5) * 0.026;
    float chip2 = (noise(dir * 22.0 + vec2(-5.7, 4.3)) - 0.5) * 0.011;
    return polyR + chip1 + chip2;
}

// Protruding hand-carved slate serving paddle handle on the left (-X)
// Stays cleanly inside r <= 1.38 with a punched hanging hole ringed in brass.
float sdSlatePaddle(vec2 p, out float dHole) {
    vec2 q = rot2(0.08) * p;
    vec2 hCenter = vec2(-1.14, 0.0);
    float dBox = sdRoundBox(q - hCenter, vec2(0.16, 0.088), 0.048);
    // Slight chiseled stone edge roughness on paddle
    float chip = (noise(q * 19.0 + vec2(1.4, -2.8)) - 0.5) * 0.010;
    dHole = length(q - vec2(-1.225, 0.0)) - 0.042;
    return max(dBox + chip, -dHole);
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Dark candlelit bistro oak tabletop
    float grain = fbm(vec2(p.x * 2.4, p.y * 5.2));
    vec3 darkOak = vec3(0.066, 0.072, 0.086);
    vec3 warmOak = vec3(0.125, 0.104, 0.088);
    vec3 col = mix(darkOak, warmOak, grain * 0.65);
    // Distant warm bistro candlelight glow from upper-left
    float cGlow = exp(-sq(length(p - vec2(-0.55, 0.52)) * 0.78));
    col += vec3(0.22, 0.12, 0.045) * cGlow * 0.55;
    col *= 0.75 + 0.25 * (1.0 - smoothstep(0.65, 2.2, r));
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
    float pop = s.heat * 0.026 * taper;

    // Warm flickering bistro candle steered gently by mouse
    float flicker = 0.94 + 0.06 * sin(t * 5.2) * cos(t * 3.1 + 0.7);
    vec2 candleXY = mix(vec2(-0.52, 0.58), clamp(mouse * 0.85, vec2(-1.0), vec2(1.0)), mouse_on * 0.8);
    vec3 lightDir = normalize(vec3(candleXY, 0.72));
    vec3 candleTint = mix(vec3(0.86, 0.88, 0.95), vec3(1.0, 0.74, 0.42), clamp(candle_warmth * 0.72, 0.0, 1.0));

    // --- 1. Unified polygonal Welsh slate board + left paddle handle SDF ---
    float polyR = slatePolyRadius(as, turn, count);
    float dPoly = rs - (polyR + pop);
    float dHole = 1.0;
    float dPaddle = sdSlatePaddle(ps, dHole);
    float dBoard = smin(dPoly, dPaddle, 0.055);
    // Keep hanging hole punched cleanly through the paddle
    dBoard = max(dBoard, -dHole);

    // Cast stone slab drop shadow onto bistro table
    vec2 pSh = ps - vec2(0.038, -0.048);
    float rSh = length(pSh);
    float aSh = safe_atan(pSh.y, pSh.x);
    float dShHole = 1.0;
    float dShBoard = max(smin(rSh - slatePolyRadius(aSh, turn, count), sdSlatePaddle(pSh, dShHole), 0.055), -dShHole);
    float dropShadow = (1.0 - smoothstep(-0.04, 0.20, dShBoard)) * 0.56 * openVis * fadeOut;
    lay(o, vec3(0.02, 0.02, 0.025), dropShadow);

    // --- 2. Hand-cleft Welsh slate surface & terraced fractured bevels ---
    float boardCov = cover(dBoard);
    if (boardCov > 0.001) {
        // Sedimentary mineral cleavage planes (angled strata, continuous across board)
        vec2 strataUV = rot2(0.42) * ps;
        float cleftBase = fbm(vec2(strataUV.x * 3.8, strataUV.y * 8.2));
        float cleftFine = fbm(vec2(strataUV.x * 11.0 + cleftBase * 1.4, strataUV.y * 22.0));
        // Stepped stone cleavage terraces (distinct crisp sedimentary fracture ridges)
        float terrace = floor(cleftBase * 5.0) / 5.0;
        float ledge = smoothstep(0.0, 0.22, fract(cleftBase * 5.0));

        // Perturbed slate normal catching raking bistro candlelight
        vec2 cleftSlope = vec2(cleftFine - 0.5, (ledge - 0.5) * 0.7);
        float edgeBevel = smoothstep(-0.085, -0.004, dBoard);
        // Chipped multi-step edge bevel along outer stone cut
        float edgeStep = smoothstep(0.25, 0.75, fract(edgeBevel * 3.0 + cleftFine * 0.5));
        vec3 slateN = normalize(vec3(cleftSlope * 0.48 + dirs * edgeBevel * (0.45 + 0.35 * edgeStep), 0.84));

        float diff = max(dot(slateN, lightDir), 0.0);
        float micaSpec = pow(max(dot(slateN, lightDir), 0.0), 24.0) * (0.35 + 0.65 * cleftFine);
        // Fine mineral mica sparkle on cleaved Welsh slate
        float micaSpark = step(0.91, hash(floor(ps * 120.0))) * pow(max(dot(slateN, lightDir), 0.0), 6.0);

        vec3 stoneDark = slate_col * 0.66;
        vec3 stoneMid = slate_col * 1.06;
        vec3 stoneEdge = slate_col * 1.48 + vec3(0.04, 0.05, 0.06);
        vec3 stoneCol = mix(stoneDark, stoneMid, 0.35 + 0.45 * terrace + 0.20 * cleftFine);
        // Lighter cleaved mineral edge strata around the hand-knapped perimeter
        stoneCol = mix(stoneCol, stoneEdge, edgeBevel * (0.42 + 0.35 * edgeStep));

        // Warm bistro candlelight illumination across dark slate
        float labelBand = exp(-sq((rs - 0.68) / 0.16));
        stoneCol = stoneCol * (0.58 + 0.58 * diff * flicker) * mix(vec3(1.0), candleTint, 0.42 * candle_warmth);
        stoneCol += candleTint * (micaSpec * 0.22 + micaSpark * 0.32) * (1.0 - 0.45 * labelBand) * flicker;

        // Picked slice: warm candlelit honey-brass pool on the slate wedge (tapers to 0 at u = 1.0)!
        float inWedge = smoothstep(0.39, 0.42, rs) * (1.0 - smoothstep(polyR + pop - 0.04, polyR + pop + 0.02, rs));
        float wedgeMask = heatMix * inWedge * smoothstep(0.0, 0.14, 1.0 - u);
        vec3 warmBrassPool = mix(accent * 0.88, vec3(0.98, 0.84, 0.52), 0.35 + 0.32 * diff);
        warmBrassPool *= 0.92 + 0.12 * cleftFine;
        stoneCol = mix(stoneCol, warmBrassPool, wedgeMask);

        // Brass hanging grommet lining the punched paddle hole
        float grommet = exp(-sq((dHole - 0.014) / 0.012));
        if (grommet > 0.01) {
            vec3 gCol = mix(accent * 0.55, accent * 1.25, 0.5 + 0.5 * dot(dirs, candleXY));
            stoneCol = mix(stoneCol, gCol, grommet * 0.92);
        }

        lay(o, stoneCol, boardCov * vis);
    }

    // --- 3. Gleaming stretched brass cheese-wire slice dividers & tension rivets ---
    // Adapts cleanly to EVERY count 2..12 via physical arc distance to divider!
    float inSliceSpan = smoothstep(0.36, 0.395, rs) * (1.0 - smoothstep(polyR - 0.06, polyR - 0.02, rs));
    float arcDist = (halfW - abs(s.angle)) * max(rs, 0.001);
    float wireHalfW = 0.0085;
    // Soft cast wire shadow on slate slightly offset from candle
    float wireShadow = exp(-sq((arcDist - 0.013) / 0.011)) * inSliceSpan * 0.48 * vis;
    lay(o, vec3(0.03, 0.025, 0.02), wireShadow);

    float wireCov = cover(arcDist - wireHalfW) * inSliceSpan;
    if (wireCov > 0.001) {
        // Cylindrical brass wire specular highlight (seam-free across wire centerline)
        float cyl = clamp(arcDist / wireHalfW, 0.0, 1.0);
        float cylProfile = sqrt(max(1.0 - sq(cyl), 0.0));
        float wireSheen = 0.45 + 0.55 * cylProfile;
        float wireGlint = pow(max(cylProfile, 0.0), 8.0) * (0.6 + 0.4 * sin(rs * 18.0 - dot(dirs, candleXY) * 4.0));
        vec3 wireCol = mix(accent * 0.52, accent * 1.18, wireSheen) + vec3(1.0, 0.94, 0.78) * wireGlint * 0.58;
        lay(o, wireCol, wireCov * vis);
    }

    // Miniature forged brass tension pins anchoring each cheese wire at outer rim
    // AND subtle fig / aged-cheese garnishes tucked outside the label band
    float pinR = 0.905;
    float rivetScale = min(1.0, 7.0 / max(count, 1.0));
    vec2 pinLocal = vec2(arcDist, rs - pinR);
    float dPin = length(pinLocal) - 0.024 * rivetScale;
    float pinCov = cover(dPin) * boardCov;
    if (pinCov > 0.001) {
        vec2 pn = pinLocal / max(0.024 * rivetScale, 0.001);
        float pLight = 0.5 + 0.5 * dot(normalize(vec3(pn, 0.75)), lightDir);
        vec3 pinCol = mix(accent * 0.48, vec3(1.0, 0.91, 0.66), pLight);
        lay(o, pinCol, pinCov * vis);
    }

    if (garnish_on) {
        // Place small halved figs & crystalline aged-cheese wedges cleanly at outer rim shoulder (r ~ 0.875)
        float gScale = min(1.0, 6.5 / max(count, 1.0));
        float gR = 0.875 + pop * 0.6;
        vec2 gPos = vec2(s.angle * rs, rs - gR);
        float isFig = step(0.5, mod(floor(s.id + 0.5), 2.0));

        if (isFig > 0.5) {
            // Miniature halved dark-aubergine bistro fig with ruby seed center
            vec2 fq = gPos / max(gScale, 0.35);
            float dFig = length(vec2(fq.x * 1.15, fq.y)) - 0.056;
            float figCov = cover(dFig * gScale) * boardCov;
            if (figCov > 0.001) {
                float fr = length(vec2(fq.x * 1.15, fq.y)) / 0.056;
                float seedDots = 0.5 + 0.5 * sin(safe_atan(fq.y, fq.x) * 9.0) * sin(fr * 14.0);
                vec3 figSkin = fig_col * 0.42;
                vec3 figPith = vec3(0.92, 0.84, 0.74);
                vec3 figPulp = mix(fig_col * 1.25, vec3(0.92, 0.28, 0.36), 0.45 + 0.35 * seedDots);
                vec3 fCol = mix(figPulp, figPith, smoothstep(0.62, 0.82, fr));
                fCol = mix(fCol, figSkin, smoothstep(0.80, 0.95, fr));
                fCol += vec3(0.95, 0.78, 0.68) * pow(max(1.0 - fr, 0.0), 4.0) * 0.22;
                lay(o, fCol, figCov * vis);
            }
        } else {
            // Miniature golden aged-cheese triangular wedge with natural rind
            vec2 cq = gPos / max(gScale, 0.35);
            float dCheese = max(max(abs(cq.x) - 0.058 + cq.y * 0.45, cq.y - 0.044), -cq.y - 0.042);
            float chCov = cover(dCheese * gScale) * boardCov;
            if (chCov > 0.001) {
                float crystals = step(0.86, hash(floor(ps * 150.0)));
                vec3 chCol = mix(cheese_col * 0.88, cheese_col * 1.12, 0.5 + 0.5 * cq.y / 0.05);
                // Aged rustic ochre rind along outer back of cheese wedge
                chCol = mix(chCol, vec3(0.54, 0.35, 0.16), smoothstep(0.026, 0.042, cq.y));
                chCol += vec3(1.0, 0.96, 0.85) * crystals * 0.28;
                lay(o, chCol, chCov * vis);
            }
        }
    }

    // --- 4. Forged dark slate & inlaid brass bistro center medallion (0.0..0.39) ---
    // Continuous circular texture (NEVER using s.id inside center core!)
    float coreR = 0.388;
    float dCore = rs - coreR;
    float coreCov = cover(dCore);
    if (coreCov > 0.001) {
        float cGrain = fbm(ps * 12.0 + vec2(3.7, -6.1));
        vec3 coreCol = mix(slate_col * 0.56, slate_col * 0.84, cGrain * 0.65);
        // Double inlaid burnished brass bistro bezel rings
        float brassOuter = exp(-sq((rs - 0.376) / 0.011));
        float brassInner = exp(-sq((rs - 0.342) / 0.007));
        float brassSheen = 0.65 + 0.35 * max(dot(dirs, candleXY), -0.4);
        vec3 brassCol = mix(accent * 0.68, vec3(1.0, 0.92, 0.68), brassSheen);
        coreCol = mix(coreCol, brassCol, clamp(brassOuter * 0.92 + brassInner * 0.62, 0.0, 1.0));
        lay(o, coreCol, coreCov * vis);
    }

    // --- 5. Progress arc (glowing brass wire inlaid around center hub) ---
    float prog = progress_arc(ps, 0.375, 0.022);
    if (prog > 0.001) {
        vec3 progCol = mix(accent, vec3(1.0, 0.94, 0.72), 0.45);
        lay(o, progCol, prog * 0.96 * vis);
        o.rgb += accent * prog * 0.24 * openVis * vis * flicker;
    }

    // --- 6. Warm bistro candlelight halo around board edge ---
    float candleHalo = exp(-sq((rs - polyR) / 0.16)) * (0.14 + 0.18 * heatMix * taper) * candle_warmth * flicker * fadeOut * openVis;
    o.rgb += vec3(0.95, 0.58, 0.22) * candleHalo;

    return o;
}
