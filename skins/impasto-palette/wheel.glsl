float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, v.x + (v.x >= 0.0 ? 1e-6 : -1e-6));
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

// Smooth union for organic wooden palette kidney + ergonomic thumb-ear lobe
float smin(float a, float b, float k) {
    float h = clamp(0.5 + 0.5 * (b - a) / max(k, 0.0001), 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

// Curved wooden artist's palette outer boundary with ergonomic lower-left thumb lobe
float sd_palette_outer(vec2 p) {
    float theta = safe_atan(p);
    float r = length(p);
    // Kidney contour: broad top-right mixing lobe, gentle ergonomic waist at lower-left
    float kidneyR = 1.095
        + 0.065 * cos(theta - 0.65)
        + 0.036 * cos(2.0 * theta + 0.55)
        - 0.052 * exp(-sq(sin((theta + 1.88) * 0.5)) * 12.0);
    float dBody = r - kidneyR;

    // Extended lower-left wooden thumb-grip ear cradling the thumb-hole cleanly outside label_radius
    vec2 earP = rot2(-0.52) * (p - vec2(-0.80, -0.52));
    float dEar = length(earP * vec2(0.88, 1.18)) - 0.30;
    return smin(dBody, dEar, 0.15);
}

// Authentic elliptical artist's thumb-hole cut cleanly through the lower-left wooden lobe
float sd_thumb_hole(vec2 p) {
    vec2 tp = rot2(-0.55) * (p - vec2(-0.89, -0.58));
    return length(tp * vec2(0.86, 1.24)) - 0.125;
}

// Full palette SDF (solid wood minus cutout thumb-hole)
float sd_palette(vec2 p) {
    return max(sd_palette_outer(p), -sd_thumb_hole(p));
}

// Sculptural Van Gogh palette-knife & swirling bristle heightfield (fast analytic, no fbm!)
float impasto_height(vec2 p, float r, float theta, float hoverBoost) {
    // Swirling Starry Night flow coordinates
    float swirl = theta + 1.35 * sin(r * 4.8) + 0.35 * cos(theta * 3.0);
    vec2 flow = vec2(cos(swirl), sin(swirl)) * r;

    // Thick palette-knife broad stroke ridges & rhythmic Van Gogh impasto dash tiles
    float knife1 = sin(r * 34.0 + 3.6 * sin(theta * 4.0 + 0.8));
    float knife2 = sin(dot(p, vec2(22.0, -17.0)) + 2.4 * cos(r * 11.0));
    float dashStep = sin(theta * 24.0 + r * 9.0) * sin(r * 46.0 - 2.2 * cos(theta * 5.0));
    float ridge = abs(knife1) * 0.52 + pow(max(0.5 + 0.5 * knife2, 0.0), 1.6) * 0.32 + abs(dashStep) * 0.24;

    // Fine directional hog-bristle furrows parallel to the swirling oil stroke
    float bristle = sin(r * 108.0 + 9.0 * sin(theta * 5.0 - 0.4)) * 0.18;
    float daubNoise = noise(flow * 11.0 + vec2(3.1, 1.7)) * 0.42;

    // Sculpted rim mound where thick paint piles up around r = 0.86..1.05
    float rimMound = exp(-sq((r - 0.94) / 0.14)) * 0.88;
    float baseMound = smoothstep(0.42, 0.52, r) * (1.0 - smoothstep(1.00, 1.10, r));
    return (baseMound * (0.45 + ridge + bristle + daubNoise) + rimMound * (0.68 + 0.58 * ridge)) * (1.0 + 0.45 * hoverBoost);
}

vec3 ground(vec2 p) {
    float r = length(p);
    // Warm sunlit artist's studio walnut workbench & raw primed linen weave
    vec3 darkTable = vec3(0.118, 0.086, 0.070);
    vec3 warmLamp = vec3(0.215, 0.155, 0.112);
    vec3 col = mix(warmLamp, darkTable, smoothstep(0.15, 1.38, r));

    // Subtle woven raw linen canvas grain in the studio background
    float warp = sin(p.x * 95.0) * 0.5 + 0.5;
    float weft = sin(p.y * 95.0) * 0.5 + 0.5;
    float weave = (warp * 0.5 + weft * 0.5 - 0.5) * 0.024;
    float woodSwirl = (fbm(vec2(p.x * 3.0, p.y * 9.0)) - 0.5) * 0.045;
    col += vec3(woodSwirl * 1.1, woodSwirl * 0.85, woodSwirl * 0.62) + vec3(weave);

    // Faint stray dried cobalt and ochre paint flecks on the studio desk
    float fleck = smoothstep(0.86, 0.92, noise(p * 14.0));
    col = mix(col, mix(cobalt_col, accent, noise(p * 5.0)) * 0.42, fleck * 0.35);

    return clamp(col, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }

    float openC = clamp(open, 0.0, 1.0);
    float scaleOpen = max(open, 0.001);
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);
    float turn = (1.0 - open) * 0.42;
    float cnt = max(count, 2.0);
    float t = time * speed;

    vec4 o = vec4(0.0);

    vec2 ps = p / mix(0.32, 1.0, scaleOpen);
    float rs = length(ps);
    float theta = safe_atan(ps);

    Slice s = slice_at(ps, turn);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float hSpring = max(s.heat, 0.0);
    // Seam-safe hover pop: strictly 0.0 at slice dividers
    float seamTaper = cos(u * 1.5707963);
    float hoverPop = hSpring * 0.068 * seamTaper;

    // Studio key light direction (upper-left studio window + interactive mouse tilt)
    vec3 lightDir = normalize(vec3(
        mix(-0.52, mouse.x * 0.85, mouse_on * 0.65),
        mix(0.68, mouse.y * 0.85, mouse_on * 0.65),
        0.72
    ));
    vec3 halfVec = normalize(lightDir + vec3(0.0, 0.0, 1.0));

    // 1. Soft studio cast shadow beneath the wooden palette (including inside the thumb-hole!)
    vec2 pShad = ps - vec2(0.036, -0.052);
    float dShad = sd_palette(pShad);
    float shadAlpha = (1.0 - smoothstep(-0.04, 0.14, dShad)) * 0.56 * openC * fadeOut;
    lay(o, vec3(0.05, 0.03, 0.02), shadAlpha);

    // 2. Curved Hand-Rubbed Walnut Wooden Palette Body with Beveled Thumb-Hole
    float dPal = sd_palette(ps);
    float palMask = cover(dPal) * openC;
    if (palMask > 0.001) {
        // Flowing curved walnut wood grain
        float grainWarp = fbm(vec2(ps.x * 2.2, ps.y * 5.5));
        float woodRings = 0.5 + 0.5 * sin((ps.y * 14.0 + ps.x * 3.5 + grainWarp * 6.5));
        float finePores = noise(vec2(ps.x * 52.0, ps.y * 16.0));
        vec3 darkWalnut = wood_col * vec3(0.54, 0.44, 0.36);
        vec3 warmWalnut = wood_col * vec3(1.24, 1.06, 0.88);
        vec3 wood = mix(darkWalnut, warmWalnut, woodRings * 0.65 + finePores * 0.25);

        // Beveled 3D wood rim lighting around both the outer palette edge and thumb-hole cutout
        float bevelOut = smoothstep(-0.075, -0.004, sd_palette_outer(ps));
        float bevelHole = 1.0 - smoothstep(0.004, 0.068, sd_thumb_hole(ps));
        vec2 edgeDir = normalize(ps + vec2(1e-4, 1e-4));
        vec2 holeDir = normalize(ps - vec2(-0.89, -0.58) + vec2(1e-4, 1e-4));
        float rimLit = dot(edgeDir, lightDir.xy) * bevelOut - dot(holeDir, lightDir.xy) * bevelHole;
        wood *= (0.86 + 0.32 * rimLit);
        // Darkened hand-worn varnish bevel edge
        wood = mix(wood, darkWalnut * 0.45, max(bevelOut, bevelHole) * 0.52);

        // Soft satin linseed oil sheen on the polished walnut surface
        float woodSpec = pow(max(dot(normalize(vec3(edgeDir * (bevelOut - bevelHole) * 0.45, 0.9)), halfVec), 0.0), 16.0);
        wood += vec3(0.98, 0.88, 0.72) * woodSpec * 0.22;

        // Subtle wiped-paint patina stains along the wooden palette margin
        float patina = smoothstep(0.52, 0.85, noise(ps * 4.5 + vec2(1.2, -0.8)));
        wood = mix(wood, mix(cobalt_col, viridian_col, 0.5) * 0.55, patina * 0.16);

        lay(o, clamp(wood, 0.0, 1.0), palMask);
    }

    // 3. Thick Sculptural Palette-Knife Van Gogh Impasto Oil Paint Ridges across each slice
    // Organic paint daub envelope extending slightly out onto the walnut margin
    float paintEdgeNoise = 0.032 * sin(theta * cnt * 2.0 + 1.1) + 0.020 * cos(theta * 7.0 - 0.5);
    float rPaintOuter = 1.015 + paintEdgeNoise + hoverPop;
    // Keep paint clear of the thumb-hole bezel!
    float holeKeepout = smoothstep(0.035, 0.095, sd_thumb_hole(ps));
    float dPaint = rs - rPaintOuter;
    float paintMask = cover(dPaint) * smoothstep(0.415, 0.445, rs) * holeKeepout * palMask;

    if (paintMask > 0.001) {
        // Finite-difference 3D impasto surface normal for crisp sculptural palette-knife lighting
        float eps = 0.009;
        float h0 = impasto_height(ps, rs, theta, h);
        vec2 pxOff = ps + vec2(eps, 0.0);
        vec2 pyOff = ps + vec2(0.0, eps);
        float hx = impasto_height(pxOff, length(pxOff), safe_atan(pxOff), h);
        float hy = impasto_height(pyOff, length(pyOff), safe_atan(pyOff), h);

        // Add subtle sculptural ridge wall along slice borders so each paint dollop feels thick & piled
        float seamWall = exp(-sq((1.0 - u) * 7.5)) * 0.22 * smoothstep(0.48, 0.72, rs);
        vec3 N = normalize(vec3((h0 - hx) * 1.45 * impasto_depth, (h0 - hy) * 1.45 * impasto_depth, 0.145));

        float diff = max(dot(N, lightDir), 0.0);
        float spec = pow(max(dot(N, halfVec), 0.0), 34.0);
        float broadSpec = pow(max(dot(N, halfVec), 0.0), 9.0);
        float ao = clamp(0.62 + 0.38 * h0 - seamWall * 0.4, 0.35, 1.15);

        // Van Gogh pigment triad cycling cleanly across ANY count 2..12:
        // Cobalt Ultramarine, Viridian Emerald, and Starry Cadmium-Ochre Rim Dollops!
        float triad = mod(floor(s.id + 0.5), 3.0);
        vec3 dollopCol = cobalt_col;
        vec3 deepWellCol = mix(cobalt_col * 0.24, vec3(0.06, 0.10, 0.22), 0.55);

        if (triad > 0.5 && triad < 1.5) {
            dollopCol = viridian_col;
            deepWellCol = mix(viridian_col * 0.24, vec3(0.05, 0.14, 0.14), 0.55);
        } else if (triad >= 1.5) {
            dollopCol = accent;
            deepWellCol = vec3(0.11, 0.10, 0.16); // Deep Starry-Night Indigo-Umber glaze behind label
        }

        // Swirling Van Gogh impasto pigment streaks blending the thick outer rim dollop
        // into the deep luminous nocturnal painting well around label_radius = 0.68 (>11:1 contrast!)
        float rimZone = smoothstep(0.79, 0.95, rs);
        float labelClear = 1.0 - smoothstep(0.07, 0.20, abs(rs - 0.68));
        float streakMix = clamp((h0 - 0.55) * 0.75, 0.0, 1.0);

        vec3 unpickedPigment = mix(deepWellCol, dollopCol, rimZone * 0.92 + streakMix * 0.24 * (1.0 - 0.72 * labelClear));
        // Secondary subtle complementary Van Gogh bristle-tip streak (cadmium gold fleck in cobalt, cobalt in viridian)
        vec3 streakAccent = (triad < 0.5) ? accent : ((triad < 1.5) ? cobalt_col * 1.25 : viridian_col * 1.2);
        float tipFleck = smoothstep(1.25, 1.65, h0) * smoothstep(0.76, 0.96, rs);
        unpickedPigment = mix(unpickedPigment, streakAccent, tipFleck * 0.45);

        // Picked slice: Bold thick sculptural smear of glowing Cadmium Sunflower Gold!
        vec3 brightCadmium = mix(accent, vec3(1.0, 0.88, 0.36), 0.28 + 0.25 * streakMix);
        vec3 warmOchreEdge = mix(accent * 0.78, vec3(0.92, 0.48, 0.12), 0.38);
        vec3 pickedPigment = mix(brightCadmium, warmOchreEdge, smoothstep(0.84, 1.02, rs) * 0.45);

        vec3 pigment = mix(unpickedPigment, pickedPigment, h);

        // Directional 3D oil lighting: warm gallery key + cool sky fill in crevices
        vec3 lit = pigment * (0.48 + 0.64 * diff) * ao;
        // Cool ultramarine bounce in paint shadow crevices
        lit += vec3(0.05, 0.09, 0.16) * (1.0 - diff) * (1.0 - h * 0.6) * 0.35;

        // Wet glossy linseed-oil 3D specular highlights catching the thick impasto ridges!
        if (wet_sheen) {
            float sheenMult = mix(1.0, 1.25, h) * impasto_depth;
            lit += vec3(1.0, 0.97, 0.89) * (spec * 0.78 + broadSpec * 0.14) * sheenMult;
        }

        // Subtle thick paint cast shadow right beneath the outer oil mound rim
        float paintShadow = smoothstep(rPaintOuter - 0.032, rPaintOuter, rs);
        lit *= (1.0 - 0.32 * paintShadow);

        lay(o, clamp(lit, 0.0, 1.0), paintMask * 0.97);

        // Subtle palette-knife valley furrow between slices (keeps wood peeking darkly at dividers)
        float distSeam = (halfW - abs(s.angle)) * rs;
        float knifeGroove = cover(distSeam - 0.011) * smoothstep(0.45, 0.50, rs) * paintMask;
        lay(o, wood_col * 0.36, knifeGroove * 0.78);
    }

    // 4. Progress Arc: thick glistening tube-squeezed oil paint bead at r = 0.436
    float progTrack = cover(abs(rs - 0.436) - 0.019) * openC;
    lay(o, wood_col * 0.38, progTrack * 0.75);
    float pArc = progress_arc(ps, 0.436, 0.015) * openC;
    if (pArc > 0.001) {
        // Cylindrical 3D highlight along the squeezed paint ribbon
        float tubeProfile = 1.0 - clamp(abs(rs - 0.436) / 0.015, 0.0, 1.0);
        float tubeSpec = pow(max(tubeProfile, 0.0), 4.0);
        vec3 tubeCol = mix(accent * 0.85, vec3(1.0, 0.96, 0.78), tubeSpec * 0.72);
        lay(o, tubeCol, pArc);
    }

    // 5. Center Brass & Umber Linseed-Oil Dipper Cup (r <= 0.40, strictly independent of s.id!)
    float dCupRim = rs - 0.405;
    float dCupWell = rs - 0.368;
    float cupRimMask = cover(dCupRim) * openC;
    if (cupRimMask > 0.001) {
        // Brushed antiqued studio brass bezel around the oil dipper cup
        vec2 cDir = normalize(ps + vec2(1e-4, 1e-4));
        float brassSpec = pow(max(0.5 + 0.5 * dot(cDir, lightDir.xy), 0.0), 3.0);
        vec3 brass = mix(vec3(0.42, 0.30, 0.14), vec3(0.92, 0.78, 0.44), 0.35 + 0.65 * brassSpec);
        lay(o, brass, cupRimMask);
    }

    float cupWellMask = cover(dCupWell) * openC;
    if (cupWellMask > 0.001) {
        // Deep glossy walnut-amber linseed oil well (high contrast >14:1 with cream text_center!)
        vec3 oilWell = mix(vec3(0.16, 0.10, 0.06), vec3(0.08, 0.05, 0.03), smoothstep(0.04, 0.36, rs));
        // Gentle concentric meniscus reflection in the oil cup (independent of s.id!)
        float ripple = 0.5 + 0.5 * sin(rs * 36.0 - t * 1.4);
        float meniscus = smoothstep(0.28, 0.36, rs) * (0.5 + 0.5 * dot(normalize(ps + vec2(1e-4, 1e-4)), lightDir.xy));
        oilWell += vec3(0.32, 0.22, 0.10) * meniscus * 0.45;
        oilWell += vec3(0.04, 0.03, 0.02) * ripple * (1.0 - smoothstep(0.12, 0.34, rs));
        // Soft curved specular glint drifting toward mouse
        float mGlint = exp(-sq(length(ps - mix(vec2(-0.14, 0.15), mouse * 0.28, mouse_on * 0.5))) * 48.0);
        oilWell += vec3(0.85, 0.75, 0.55) * mGlint * 0.16;
        lay(o, clamp(oilWell, 0.0, 1.0), cupWellMask);
    }

    // Warm golden impasto rim highlight when hovered
    float pickGlow = exp(-sq(rs - rPaintOuter) * 120.0) * h * seamTaper * openC * fadeOut;
    o.rgb += accent * pickGlow * 0.20;

    return o;
}
