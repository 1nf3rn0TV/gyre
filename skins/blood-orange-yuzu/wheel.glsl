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

float smin(float a, float b, float k) {
    float h = clamp(0.5 + 0.5 * (b - a) / max(k, 0.0001), 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

float sdSegment(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * h);
}

// Citrus botanical leaf attached to upper-right rind rim
float sdCitrusLeaf(vec2 p, float openVal, float sway, out vec2 leafUV) {
    vec2 anchor = vec2(0.68, 0.75);
    vec2 q = p - anchor;
    float fold = mix(-0.45, 0.0, clamp(openVal, 0.0, 1.0)) + sway;
    q = rot2(-0.76 + fold) * q;
    float sc = max(0.35 + 0.65 * clamp(openVal, 0.0, 1.1), 0.01);
    q /= sc;
    // Pointed almond leaf via intersection of two offset arcs
    float len = 0.34;
    float mid = len * 0.5;
    float rad = 0.245;
    float d1 = length(q - vec2(mid, -0.155)) - rad;
    float d2 = length(q - vec2(mid, 0.155)) - rad;
    float dLeaf = max(d1, d2) * sc;
    leafUV = vec2(clamp(q.x / len, 0.0, 1.0), q.y / 0.11);
    return dLeaf;
}

float sdCitrusStem(vec2 p, float openVal, float sway) {
    vec2 a = vec2(0.60, 0.68);
    vec2 b = vec2(0.71, 0.78) + vec2(sway * 0.04, -sway * 0.03);
    float d = sdSegment(p, a, b) - 0.022 * clamp(openVal, 0.2, 1.0);
    return d;
}

// Organic dimpled outer radius of blood orange cross-section
float rindProfile(float a) {
    return 1.032
        + 0.011 * sin(3.0 * a + 0.4)
        + 0.007 * cos(5.0 * a - 1.2)
        + 0.004 * sin(8.0 * a + 2.1);
}

// Packed teardrop citrus juice vesicles inside a wedge
// Returns (cellRidge, cellDome, cellRand)
vec3 pulpVesicles(vec2 segXY, float radialT, float depthAmt) {
    // Chevron slant toward center core like real citrus juice sacs
    float slant = 0.42 * (1.0 - 0.35 * radialT);
    vec2 uv = vec2(segXY.x * 16.5, (segXY.y - abs(segXY.x) * slant) * 19.5);
    vec2 fl = floor(uv);
    vec2 fr = fract(uv) - 0.5;

    float minD = 9.0;
    float secD = 9.0;
    float cid = 0.0;
    for (int iy = 0; iy < 3; iy++) {
        for (int ix = 0; ix < 3; ix++) {
            vec2 off = vec2(float(ix) - 1.0, float(iy) - 1.0);
            vec2 cell = fl + off;
            float h1 = hash(cell);
            float h2 = hash(cell + vec2(17.3, 41.9));
            vec2 ctr = off + vec2(h1 - 0.5, h2 - 0.5) * 0.62;
            vec2 diff = ctr - fr;
            // Elongate vesicles into plump teardrop juice beads
            diff.x *= 1.28;
            diff.y *= 0.86;
            float d = length(diff);
            if (d < minD) {
                secD = minD;
                minD = d;
                cid = h1;
            } else if (d < secD) {
                secD = d;
            }
        }
    }
    float membrane = clamp((secD - minD) * 2.4, 0.0, 1.0);
    float dome = clamp(1.0 - minD * 1.42, 0.0, 1.0);
    return vec3(mix(1.0, membrane, clamp(depthAmt, 0.0, 1.0)), dome * depthAmt, cid);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec2 woodUV = vec2(p.x * 2.1, p.y * 5.8);
    float grain = fbm(woodUV + vec2(0.0, sin(p.x * 2.6) * 0.35));
    vec3 baseWood = vec3(0.102, 0.043, 0.051);
    vec3 warmTone = vec3(0.185, 0.068, 0.064);
    vec3 col = mix(baseWood, warmTone, grain * 0.65);
    // Warm Sicilian sunlight vignette
    float glow = exp(-sq(r * 0.85)) * 0.28;
    col += vec3(0.24, 0.08, 0.04) * glow;
    float vig = 1.0 - smoothstep(0.65, 2.2, r);
    col *= 0.72 + 0.28 * vig;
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
    float openSpring = max(open, 0.001);
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);
    float t = time * speed;
    float a = safe_atan(p.y, p.x);
    vec2 dir = vec2(cos(a), sin(a));

    // Scale coordinate gently with open animation
    vec2 ps = p / mix(0.84, 1.0, clamp(open, 0.0, 1.08));
    float rs = length(ps);
    float as = safe_atan(ps.y, ps.x);
    vec2 dirs = vec2(cos(as), sin(as));

    float turn = (1.0 - open) * OPEN_TURN;
    Slice s = slice_at(ps, turn);
    float heatMix = clamp(s.heat, 0.0, 1.0);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    // Taper radial pop cleanly to 0 at slice pith dividers
    float taper = cos(u * 1.5707963);
    float pop = s.heat * 0.036 * taper;

    // Mouse-driven studio sunlight vector
    vec2 lightXY = mix(vec2(-0.42, 0.58), clamp(mouse * 0.75, vec2(-1.0), vec2(1.0)), mouse_on * 0.82);
    vec3 lightDir = normalize(vec3(lightXY, 0.76));

    // --- 1. Tabletop contact shadow & citrus juice droplets ---
    float rindR = rindProfile(as);
    float shD = rs - (rindR + 0.02);
    float shadow = (1.0 - smoothstep(-0.08, 0.26, shD)) * 0.48 * openVis * fadeOut;
    lay(o, vec3(0.05, 0.015, 0.018), shadow);

    // Occasional glistening citrus droplets around outer rim (9 exact periodic slots)
    vec2 periodicN = vec2(cos(as), sin(as));
    float dropSlot = floor(mod(as + PI, TAU) / (TAU / 9.0));
    float dropSeed = hash(vec2(dropSlot, 11.7));
    float dAngle = mod(as + PI, TAU / 9.0) - PI / 9.0;
    float dRad = 1.15 + 0.14 * sin(dropSlot * 4.3 + 1.2);
    vec2 dropPos = vec2(cos(as - dAngle), sin(as - dAngle)) * dRad;
    float dropR = 0.016 + 0.012 * fract(sin(dropSlot * 19.1) * 437.5);
    float dDrop = length(ps - dropPos) - dropR * openVis;
    float dropMask = cover(dDrop) * fadeOut * step(0.18, dropSeed) * smoothstep(1.06, 1.12, rs);
    if (dropMask > 0.001) {
        vec2 dn = (ps - dropPos) / max(dropR, 0.001);
        float dSpec = pow(max(dot(normalize(vec3(dn, 0.85)), lightDir), 0.0), 18.0);
        vec3 dropCol = mix(pulp_col * 1.35, accent * 1.2, 0.45) + vec3(1.0, 0.94, 0.82) * dSpec * 0.95;
        lay(o, dropCol, dropMask * 0.85 * vis);
    }

    // --- 2. Botanical citrus leaf & woody stem tab (non-circular silhouette) ---
    float leafSway = sin(t * 1.45) * 0.032 + mouse_on * (mouse.x * 0.03);
    float dStem = sdCitrusStem(ps, openSpring, leafSway);
    vec2 leafUV = vec2(0.0);
    float dLeaf = sdCitrusLeaf(ps, openSpring, leafSway, leafUV);
    float leafShadow = (1.0 - smoothstep(-0.02, 0.12, min(dLeaf, dStem) - 0.01)) * 0.32 * openVis * fadeOut;
    lay(o, vec3(0.03, 0.02, 0.01), leafShadow);

    float stemCov = cover(dStem);
    if (stemCov > 0.001) {
        vec3 stemCol = mix(vec3(0.24, 0.19, 0.10), vec3(0.42, 0.36, 0.19), 0.5 + 0.5 * ps.y);
        lay(o, stemCol, stemCov * vis);
    }
    float leafCov = cover(dLeaf);
    if (leafCov > 0.001) {
        float midrib = exp(-sq(leafUV.y * 9.5));
        float veins = exp(-sq(fract((leafUV.x * 6.5 - abs(leafUV.y) * 1.4)) - 0.5) * 32.0) * smoothstep(0.08, 0.3, leafUV.x);
        vec3 leafDark = vec3(0.075, 0.255, 0.115);
        vec3 leafBright = vec3(0.205, 0.485, 0.195);
        float leafCurve = clamp(1.0 - sq(leafUV.y * 0.95), 0.0, 1.0);
        vec3 leafCol = mix(leafDark, leafBright, 0.35 + 0.45 * leafUV.x + 0.2 * leafCurve);
        leafCol = mix(leafCol, vec3(0.56, 0.72, 0.34), midrib * 0.52 + veins * 0.18);
        vec3 leafN = normalize(vec3(leafUV.y * 0.45, -0.25, 0.88));
        float leafSpec = pow(max(dot(leafN, lightDir), 0.0), 22.0);
        leafCol += vec3(0.88, 0.98, 0.76) * leafSpec * 0.48;
        lay(o, leafCol, leafCov * vis);
    }

    // --- 3. Dimpled zesty outer exocarp rind ---
    float dOuter = rs - (rindR + pop * 0.42);
    float outerCov = cover(dOuter);

    // Periodic dimple oil-gland texture around rind
    vec2 rindTexUV = periodicN * 14.0 + vec2(rs * 18.0, rs * 12.0);
    float dimple = noise(rindTexUV) * 0.65 + noise(rindTexUV * 2.1 + 4.3) * 0.35;
    float rindBevel = smoothstep(rindR - 0.07, rindR + 0.01, rs);
    vec3 rindDeep = rind_col * 0.58;
    vec3 rindZest = mix(rind_col, vec3(1.0, 0.56, 0.14), 0.28 + 0.22 * heatMix * taper);
    vec3 rindShade = mix(rindZest, rindDeep, rindBevel * 0.62);
    // Oil-gland specular dots on the zesty skin
    vec3 rindN = normalize(vec3(dirs * (0.45 + 0.35 * rindBevel), 0.78));
    float rindLight = 0.52 + 0.48 * max(dot(rindN, lightDir), 0.0);
    float oilGlint = pow(max(dimple, 0.0), 4.0) * pow(max(dot(rindN, lightDir), 0.0), 8.0);
    rindShade = rindShade * (0.86 + 0.24 * dimple) * rindLight + vec3(1.0, 0.88, 0.66) * oilGlint * 0.55;
    lay(o, rindShade, outerCov * vis);

    // --- 4. Crisp white fibrous albedo pith ring ---
    float pithOutR = rindR - 0.062 + pop * 0.38;
    float dPithOuter = rs - pithOutR;
    float pithOuterCov = cover(dPithOuter);
    float pithGrain = fbm(ps * 11.0 + vec2(3.1, 7.4));
    vec3 pithBase = mix(pith_col * 0.88, pith_col * 1.03, pithGrain);
    // Soft shadow right inside rind edge
    float rindLipAO = smoothstep(pithOutR - 0.03, pithOutR, rs);
    pithBase *= 1.0 - 0.14 * rindLipAO;
    lay(o, pithBase, pithOuterCov * vis);

    // --- 5. Juicy backlit blood-orange / yuzu segments with pith ribs ---
    // Physical arc distance from nearest slice pith divider (adapts cleanly to count 2..12)
    float arcFromEdge = (halfW - abs(s.angle)) * max(rs, 0.001);
    float ribHalfW = mix(0.024, 0.017, clamp((count - 2.0) / 10.0, 0.0, 1.0));
    float segOuterR = pithOutR - 0.048 + pop;
    float segInnerR = 0.385;

    // Rounded triangular citrus segment SDF in radial + arc-width space
    float dSegOuter = rs - segOuterR;
    float dSegInner = segInnerR - rs;
    float dSegSide = ribHalfW - arcFromEdge;
    float cornerR = 0.042;
    vec2 qOut = vec2(max(dSegOuter + cornerR, 0.0), max(dSegSide + cornerR, 0.0));
    float dSegOutCorner = length(qOut) - cornerR;
    float dSegMain = max(max(dSegOuter, dSegInner), dSegSide);
    float dSeg = max(dSegMain, dSegOutCorner);
    // Softly round inner tip toward pith hub too
    vec2 qIn = vec2(max(dSegInner + 0.032, 0.0), max(dSegSide + 0.032, 0.0));
    dSeg = max(dSeg, length(qIn) - 0.032);

    float segCov = cover(dSeg);
    if (segCov > 0.001) {
        float radialT = clamp((rs - segInnerR) / max(segOuterR - segInnerR, 0.001), 0.0, 1.0);
        // Physical segment coords keep vesicle size consistent for ANY count 2..12
        vec2 segXY = vec2(s.angle * rs, rs);
        vec3 ves = pulpVesicles(segXY, radialT, vesicle_depth);
        float membrane = ves.x;
        float dome = ves.y;
        float cellR = ves.z;

        // Blood-orange ruby-garnet anthocyanin mottling (deeper ruby toward outer edge & veins)
        float rubyMottle = fbm(ps * 5.2 + vec2(1.7, -2.3));
        vec3 deepRuby = pulp_col * 0.56;
        vec3 richCrimson = pulp_col * 1.12;
        vec3 tangerineEdge = mix(pulp_col * 1.35, rind_col * 0.92, 0.42);
        vec3 unpickedPulp = mix(deepRuby, richCrimson, 0.38 + 0.42 * rubyMottle + 0.20 * cellR);
        // Subtle ruby-to-blood-amber gradient near pith wall
        unpickedPulp = mix(unpickedPulp, tangerineEdge, smoothstep(0.68, 1.0, radialT) * 0.34);
        // Ensure strong dark ruby backing in label band for crisp ivory text (>8:1)
        float labelBand = exp(-sq((rs - 0.655) / 0.16));
        unpickedPulp = mix(unpickedPulp, pulp_col * 0.76, labelBand * 0.32);

        // Picked state transforms slice into luminous backlit sunlit yuzu-honey segment!
        vec3 yuzuCore = mix(accent, vec3(1.0, 0.91, 0.58), 0.32 + 0.25 * cellR);
        vec3 yuzuRim = mix(accent * 0.85, vec3(0.96, 0.58, 0.16), 0.38);
        vec3 pickedPulp = mix(yuzuCore, yuzuRim, smoothstep(0.55, 1.0, radialT) * 0.42);
        vec3 segCol = mix(unpickedPulp, pickedPulp, heatMix);

        // Translucent juice-sac membrane lines and plump backlit glow
        vec3 memTint = mix(vec3(0.98, 0.72, 0.68), vec3(1.0, 0.98, 0.86), heatMix);
        segCol = mix(segCol * 0.86, segCol * 1.14, membrane);
        segCol = mix(segCol, memTint, (1.0 - membrane) * 0.14 * clamp(vesicle_depth, 0.0, 1.2));

        // Wet curved surface specular & backlit translucency
        if (backlit_juice) {
            float subsurf = (0.35 + 0.65 * dome) * (0.45 + 0.55 * (1.0 - radialT));
            float breath = 0.92 + 0.08 * sin(t * 1.7 + radialT * 4.0);
            segCol += mix(vec3(0.24, 0.04, 0.05), vec3(0.26, 0.20, 0.05), heatMix) * subsurf * breath * 0.55;

            vec2 cellTilt = vec2(s.angle * 1.4, radialT - 0.5) + (vec2(cellR, fract(cellR * 7.3)) - 0.5) * 0.45;
            vec3 wetN = normalize(vec3(cellTilt, 0.82));
            float wetSpec = pow(max(dot(wetN, lightDir), 0.0), 26.0) * (0.4 + 0.6 * dome);
            float labelDamp = 1.0 - 0.55 * labelBand;
            segCol += vec3(1.0, 0.95, 0.86) * wetSpec * (0.58 + 0.32 * heatMix) * labelDamp;
        }

        // Crisp recessed juice shadow right next to the white pith ribs
        float wallAO = 1.0 - smoothstep(0.0, 0.055, -dSeg);
        segCol *= 1.0 - 0.28 * wallAO * (1.0 - 0.45 * heatMix);

        lay(o, segCol, segCov * vis);
    }

    // Subtle crisp pith highlight on divider ribs between segments
    float ribBand = pithOuterCov * (1.0 - segCov) * smoothstep(0.36, 0.41, rs);
    if (ribBand > 0.001) {
        float ribSpec = pow(max(dot(normalize(vec3(dirs * 0.35, 0.92)), lightDir), 0.0), 10.0);
        o.rgb += vec3(0.14, 0.12, 0.09) * ribSpec * ribBand * openVis * vis;
    }

    // --- 6. Central fibrous citrus pith core medallion (0.0..0.385) ---
    // Continuous circular texture (NEVER using s.id inside the center core!)
    float coreR = 0.378;
    float dCore = rs - coreR;
    float coreCov = cover(dCore);
    if (coreCov > 0.001) {
        float coreFiber = fbm(ps * 14.0 + vec2(-5.2, 2.8));
        float radialRays = 0.5 + 0.5 * cos(rs * 34.0 + coreFiber * 3.5);
        vec3 coreCol = mix(pith_col * 0.91, pith_col * 1.04, 0.55 * coreFiber + 0.25 * radialRays);
        // Subtle recessed center dimple & soft bevel around outer pith edge
        float dimpleCenter = smoothstep(0.0, 0.34, rs);
        coreCol *= 0.94 + 0.06 * dimpleCenter;
        float coreRim = smoothstep(coreR - 0.045, coreR, rs);
        coreCol = mix(coreCol, pith_col * 0.82, coreRim * 0.42);
        // Delicate warm rim ring separating pith hub from pulp tips
        float innerRing = exp(-sq((rs - 0.348) / 0.010));
        coreCol = mix(coreCol, mix(pulp_col, rind_col, 0.45), innerRing * 0.35);
        lay(o, coreCol, coreCov * vis);
    }

    // --- 7. Progress arc (glistening yuzu-nectar ring around pith core) ---
    float prog = progress_arc(ps, 0.368, 0.022);
    if (prog > 0.001) {
        vec3 progCol = mix(rind_col, accent, 0.65);
        lay(o, progCol, prog * 0.96 * vis);
        o.rgb += accent * prog * 0.22 * openVis * vis;
    }

    // --- 8. Subtle sunlit backlit rim aura on picked slice ---
    if (backlit_juice && heatMix > 0.001) {
        float aura = exp(-sq((rs - (rindR + 0.04)) / 0.14)) * heatMix * taper * fadeOut * openVis;
        o.rgb += accent * aura * 0.28;
    }

    return o;
}
