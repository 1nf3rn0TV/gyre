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

float sd_box(vec2 p, vec2 b) {
    vec2 q = abs(p) - b;
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0);
}

// Sharp Constructivist thrust arrow pointing along +X
float sd_arrow(vec2 p, float shaftLen, float shaftHalfW, float headLen, float headHalfW) {
    float dShaft = sd_box(p - vec2(-shaftLen * 0.5, 0.0), vec2(shaftLen * 0.5, shaftHalfW));
    // Isosceles triangular arrowhead from x = 0 to x = headLen
    vec2 hp = vec2(p.x, abs(p.y));
    float slope = headHalfW / max(headLen, 0.001);
    float dSlope = (hp.y - headHalfW + slope * hp.x) / sqrt(1.0 + slope * slope);
    float dBack = -hp.x;
    float dTip = hp.x - headLen;
    float dHead = max(max(dSlope, dBack), dTip);
    return min(dShaft, dHead);
}

// Trapezoidal industrial cogwheel profile locked cleanly to slice_at (3 teeth per slice, valley at seams)
float cog_profile(float sliceAngle, float halfW) {
    float normA = sliceAngle / max(halfW, 0.0001); // -1..+1 across each slice
    float ph = fract(normA * 1.5 + 0.5) - 0.5;
    float w = abs(ph);
    // Crisp flat-topped trapezoidal gear tooth
    return 1.0 - smoothstep(0.18, 0.28, w);
}

// Aged Soviet newsprint letterpress texture
float newsprint_grain(vec2 p) {
    float coarse = fbm(p * 8.5);
    float fine = noise(p * 64.0);
    float fibers = noise(vec2(p.x * 90.0, p.y * 16.0)) * 0.5 + noise(vec2(p.x * 14.0, p.y * 85.0)) * 0.5;
    return ((coarse - 0.5) * 0.45 + (fine - 0.5) * 0.35 + (fibers - 0.5) * 0.30) * grain_amt;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = newsprint;

    // Stark El Lissitzky asymmetric diagonal poster planes in the background
    vec2 d1 = rot2(-0.56) * p;
    vec2 d2 = rot2(0.44) * (p - vec2(0.45, -0.35));
    float blackPlane = 1.0 - smoothstep(-0.008, 0.008, d1.y + 0.62);
    float redWedge = (1.0 - smoothstep(-0.008, 0.008, abs(d2.y) - 0.14)) *
                     smoothstep(-0.85, -0.83, d2.x) * (1.0 - smoothstep(0.65, 0.67, d2.x));
    col = mix(col, mix(newsprint, ink_black, 0.14), blackPlane);
    col = mix(col, mix(newsprint, accent, 0.22), redWedge);

    // Subtle mechanical drafting grid lines
    vec2 grid = abs(fract(p * 3.5 + 0.5) - 0.5);
    float gLine = 1.0 - smoothstep(0.006, 0.015, min(grid.x, grid.y));
    col = mix(col, ink_black, gLine * 0.06);

    // Aged yellowed paper vignette & newsprint fibers
    float vig = smoothstep(0.35, 1.55, r);
    col = mix(col, col * vec3(0.90, 0.85, 0.74), vig * 0.55);
    float g = newsprint_grain(p);
    col += vec3(g * 0.14, g * 0.125, g * 0.10);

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
    float turn = (1.0 - open) * (-0.5236);
    float cnt = max(count, 2.0);
    float t = time * speed;

    vec4 o = vec4(0.0);

    vec2 ps = p / mix(0.30, 1.0, scaleOpen);
    float rs = length(ps);
    float theta = safe_atan(ps);
    float grain = newsprint_grain(ps);

    Slice s = slice_at(ps, turn);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float hSpring = max(s.heat, 0.0);
    // Seam-safe hover pop: strictly 0.0 at slice dividers (u == 1.0)
    float seamTaper = cos(u * 1.5707963);
    float hoverPop = hSpring * 0.085 * seamTaper;

    // 1. Hard Constructivist offset poster drop shadow (stark geometric offset)
    vec2 pShad = ps - vec2(0.044, -0.048);
    float rShad = length(pShad);
    Slice sShad = slice_at(pShad, turn);
    float cogShad = cog_profile(sShad.angle, 0.5 * sShad.width);
    float dShad = rShad - (0.975 + cog_depth * cogShad);
    lay(o, ink_black, cover(dShad - 0.015) * 0.42 * openC * fadeOut);

    // 2. Asymmetric Diagonal Avant-Garde Poster Beams & Thrust Wedge (behind the cogwheel)
    // Iconic El Lissitzky crimson diagonal thrust wedge piercing at -32 deg
    float mouseNudge = mouse_on * clamp(dot(mouse, vec2(0.848, -0.530)), -0.6, 0.6) * 0.04;
    vec2 qWedge = rot2(0.56) * ps;
    float dRedWedge = sd_arrow(qWedge - vec2(0.76 + mouseNudge, 0.0), 1.65, 0.135, 0.54, 0.26);
    float redWedgeMask = cover(dRedWedge) * openC * fadeOut;
    if (redWedgeMask > 0.001) {
        vec3 wCol = accent + vec3(grain * 0.10);
        // Crisp black border along the wedge edge
        float wEdge = 1.0 - cover(dRedWedge + 0.016);
        wCol = mix(wCol, ink_black, wEdge * 0.85);
        lay(o, clamp(wCol, 0.0, 1.0), redWedgeMask * 0.97);
    }

    // Counter-diagonal structural black iron poster girder bar at +58 deg
    vec2 qBar = rot2(-1.02) * ps;
    float dBlackBar = sd_box(qBar - vec2(-0.08, 0.0), vec2(1.22, 0.115));
    float barMask = cover(dBlackBar) * openC * fadeOut;
    if (barMask > 0.001) {
        // Bold cream drafting ticks notched into the protruding black girder ends
        float tick = step(0.55, fract(qBar.x * 14.0)) * smoothstep(0.96, 1.02, abs(qBar.x));
        float barStrip = 1.0 - smoothstep(0.012, 0.022, abs(abs(qBar.y) - 0.075));
        vec3 bCol = mix(ink_black, newsprint, max(tick * 0.25, barStrip * 0.85));
        bCol += vec3(grain * 0.08);
        lay(o, clamp(bCol, 0.0, 1.0), barMask * 0.98);
    }

    // Print registration crosshairs (+) positioned cleanly in the asymmetric margin
    vec2 regPos = rot2(0.56) * ps - vec2(-1.16, 0.34);
    float dCross = min(sd_box(regPos, vec2(0.055, 0.009)), sd_box(regPos, vec2(0.009, 0.055)));
    float dRegRing = abs(length(regPos) - 0.036) - 0.008;
    lay(o, ink_black, cover(min(dCross, dRegRing)) * 0.85 * openC * fadeOut);

    // 3. Industrial Cogwheel Outer Silhouette
    float tooth = cog_profile(s.angle, halfW);
    float rRim = 0.965 + cog_depth * tooth + hoverPop;
    float dWheel = rs - rRim;
    float wheelMask = cover(dWheel) * openC;

    if (wheelMask > 0.001) {
        // Outer industrial iron-black cog rim collar
        float outerCollar = 1.0 - cover(rs - (0.935 + hoverPop));
        float isAlt = mod(floor(s.id + 0.5), 2.0);

        // Local slice coordinates: x radial from center, y tangential across slice
        vec2 sl = vec2(rs, s.angle * rs);
        // Asymmetric diagonal Constructivist slash inside each slice
        float diagCut = (sl.x - 0.69) * 0.58 + sl.y * (isAlt > 0.5 ? 0.92 : -0.92);

        // Unpicked slice: aged newsprint cream with stark geometric corner blocks & red stripes,
        // keeping the label_radius = 0.69 placard cleanly bright cream (>13:1 contrast with black ink!)
        vec3 baseCream = newsprint;
        float cornerBlock = smoothstep(0.145, 0.155, abs(diagCut)) * smoothstep(0.82, 0.92, rs);
        float innerTri = smoothstep(0.16, 0.17, diagCut) * (1.0 - smoothstep(0.54, 0.57, rs));
        vec3 accentBlockCol = mix(ink_black, accent, isAlt);
        vec3 unpickedCol = mix(baseCream, accentBlockCol, cornerBlock * 0.92);
        unpickedCol = mix(unpickedCol, accent, innerTri * 0.88);

        // Crisp geometric Constructivist corner rule line framing the cream placard
        float ruleLine = (1.0 - smoothstep(0.005, 0.011, abs(rs - 0.855))) * (1.0 - step(0.75, u));
        unpickedCol = mix(unpickedCol, ink_black, ruleLine * 0.85);

        // Subtle red architectural bar on alternate outer slice rims
        float outerAccent = smoothstep(0.865, 0.875, rs) * (1.0 - smoothstep(0.915, 0.925, rs));
        unpickedCol = mix(unpickedCol, mix(accent, ink_black, isAlt), outerAccent * 0.88);

        // Picked slice: Stark Agitprop Crimson banner with black mechanical corner triangles & kinetic arrows
        vec3 pickedCol = mix(accent, accent * 0.88, smoothstep(0.45, 0.96, rs));
        float pCorner = smoothstep(0.20, 0.21, abs(diagCut)) * smoothstep(0.84, 0.94, rs);
        pickedCol = mix(pickedCol, ink_black, pCorner * 0.95);
        // High-contrast crisp cream inner architectural border on picked slice
        float pickFrame = 1.0 - smoothstep(0.006, 0.013, abs(rs - 0.885));
        pickedCol = mix(pickedCol, newsprint, pickFrame * 0.92);

        vec3 sliceCol = mix(unpickedCol, pickedCol, h);

        // Kinetic Constructivist geometric thrust arrows embedded in the outer slice zone
        if (arrows_on) {
            float march = fract(t * 0.65) * 0.06 * h;
            vec2 arrP = vec2(rs - (0.875 + march + hoverPop * 0.55), s.angle * rs);
            float dArr = sd_arrow(arrP, 0.055, 0.016, 0.058, 0.044);
            float arrMask = cover(dArr) * smoothstep(0.55, 0.62, rs);
            vec3 arrCol = mix(accent, newsprint, h);
            // Only show bold outer arrow clearly above the label zone
            sliceCol = mix(sliceCol, arrCol, arrMask * mix(0.78, 0.96, h) * smoothstep(0.78, 0.83, rs));
        }

        // Apply outer iron-black cog rim collar
        vec3 cogRimCol = mix(ink_black, accent, h * 0.82 * tooth);
        sliceCol = mix(sliceCol, cogRimCol, outerCollar * 0.96);

        // Letterpress ink mottling + aged newsprint fiber grain
        float inkMottle = (noise(ps * 46.0) - 0.5) * 0.06 * grain_amt;
        sliceCol += vec3(grain * 0.14 + inkMottle, grain * 0.125 + inkMottle * 0.9, grain * 0.10 + inkMottle * 0.8);

        lay(o, clamp(sliceCol, 0.0, 1.0), wheelMask);

        // 4. Stark Black Geometric Slice Dividers
        float distSeam = (halfW - abs(s.angle)) * rs;
        float divMask = cover(distSeam - 0.016) * smoothstep(0.41, 0.43, rs) * wheelMask;
        lay(o, ink_black, divMask);

        // Crisp red registration needle along divider when hovered
        float divRed = cover(distSeam - 0.005) * smoothstep(0.46, 0.50, rs) * h * wheelMask;
        lay(o, newsprint, divRed * 0.90);
    }

    // 5. Kinetic external thrust chevron leaping out of the hovered slice
    if (arrows_on && h > 0.02) {
        float thrust = (0.04 + 0.05 * sin(t * 4.0) * 0.5) * h;
        vec2 extArr = vec2(rs - (1.06 + hoverPop + thrust), s.angle * rs);
        float dExt = sd_arrow(extArr, 0.08, 0.026, 0.085, 0.068);
        float extBorder = cover(dExt - 0.012) * h * openC * fadeOut;
        float extFill = cover(dExt) * h * openC * fadeOut;
        lay(o, ink_black, extBorder * 0.92);
        lay(o, accent, extFill * 0.98);
    }

    // 6. Progress Arc: industrial factory pressure-dial gauge at r = 0.445
    float progBg = cover(abs(rs - 0.445) - 0.025) * openC;
    lay(o, ink_black, progBg * 0.96);
    float progInner = cover(abs(rs - 0.445) - 0.016) * openC;
    lay(o, newsprint * 0.88, progInner * 0.95);
    float pArc = progress_arc(ps, 0.445, 0.016) * openC;
    if (pArc > 0.001) {
        // Mechanical segmented notches along the crimson progress gauge
        float seg = smoothstep(0.06, 0.14, abs(fract(theta * 18.0 / TAU) - 0.5));
        lay(o, mix(ink_black, accent, seg), pArc);
    }

    // 7. Center Carbon-Black Industrial Stamp Medallion (r <= 0.40, strictly independent of s.id!)
    // Inner miniature counter-rotating gear ring around the hub
    float innerCog = 1.0 - smoothstep(0.20, 0.30, abs(fract((theta + t * 0.18) * 16.0 / TAU) - 0.5));
    float centerR = 0.398 + 0.018 * innerCog;
    float dCenter = rs - centerR;
    lay(o, ink_black, cover(dCenter) * openC);

    // Bold crimson poster ring framed inside the black stamp
    float dRedRing = abs(rs - 0.366) - 0.014;
    lay(o, accent, cover(dRedRing) * openC);

    // Inner carbon-black center disc (high contrast >15:1 with cream text_center!)
    float coreMask = cover(rs - 0.348) * openC;
    if (coreMask > 0.001) {
        vec3 coreCol = ink_black + vec3(grain * 0.06);
        // Subtle diagonal Constructivist hairlines etched across the dark stamp (kept ultra-low contrast)
        float diagLine = 1.0 - smoothstep(0.006, 0.014, abs((ps.x + ps.y) * 0.707));
        coreCol = mix(coreCol, vec3(0.24, 0.21, 0.19), diagLine * 0.32);
        // Mouse spotlight glint on press ink
        float mHit = mouse_on * (1.0 - smoothstep(0.0, 0.42, length(ps - mouse)));
        coreCol += vec3(0.05, 0.04, 0.03) * mHit;
        lay(o, clamp(coreCol, 0.0, 1.0), coreMask);
    }

    return o;
}
