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

// Crisp Ben-Day halftone screen dot field: returns 0..1 coverage for dot radius fillRatio
float benday_dots(vec2 p, float freq, float angle, float fillRatio) {
    vec2 rp = rot2(angle) * p * freq;
    vec2 cell = fract(rp) - 0.5;
    float d = length(cell);
    float rad = clamp(fillRatio, 0.0, 0.62);
    float aa = max(freq * (1.0 / max(radius, 1.0)) * 1.1, 0.025);
    return 1.0 - smoothstep(rad - aa, rad + aa, d);
}

// Continuous jagged comic starburst radius locked cleanly to slice_at u (0 at center, 1 at divider)
float comic_burst_radius(float u, float theta) {
    // Dramatic comic explosion spike: crisp pointed central spike + secondary shoulder jag
    float mainSpike = 1.0 - u;
    float sharpPeak = pow(max(mainSpike, 0.0), 1.35);
    float shoulder = max(0.0, 1.0 - abs(u - 0.62) * 4.2) * 0.42;

    // Continuous global comic asymmetry so the silhouette feels hand-drawn & explosive
    float asym = 0.048 * sin(3.0 * theta + 0.55) + 0.032 * cos(5.0 * theta - 0.9);
    return 0.955 + 0.225 * sharpPeak + 0.115 * shoulder + asym;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 cream = vec3(0.957, 0.925, 0.847);
    vec3 warmEdge = vec3(0.905, 0.855, 0.755);
    vec3 col = mix(cream, warmEdge, smoothstep(0.25, 1.45, r));

    // Subtle vintage newsprint paper fiber grain
    float grain = (noise(p * 42.0) - 0.5) * 0.032 + (fbm(p * 6.5) - 0.5) * 0.026;
    col += vec3(grain, grain * 0.92, grain * 0.78);

    // Classic giant Pop-Art Ben-Day studio dots framing the background corners
    float outerFade = smoothstep(0.55, 1.45, r);
    float dCyan = benday_dots(p + vec2(0.03, 0.02), 7.5, 0.42, 0.34 * outerFade);
    float dYel = benday_dots(p - vec2(0.02, 0.03), 7.5, -0.35, 0.28 * outerFade);
    col = mix(col, mix(cream, pop_cyan, 0.28), dCyan * 0.45);
    col = mix(col, mix(cream, pop_yellow, 0.36), dYel * 0.35);

    // Subtle radial comic action burst lines on the page wall
    float ang = safe_atan(p);
    float rays = smoothstep(0.76, 0.96, sin(ang * 24.0) * 0.5 + 0.5);
    col = mix(col, vec3(0.84, 0.78, 0.66), rays * outerFade * 0.22);

    return clamp(col, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float openC = clamp(open, 0.0, 1.0);
    float scaleOpen = max(open, 0.001);
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);
    float turn = (1.0 - open) * 0.48;
    float cnt = max(count, 2.0);
    float t = time * speed;

    vec4 o = vec4(0.0);

    // Scaled coordinate for springy comic pop-in entrance
    vec2 ps = p / mix(0.28, 1.0, scaleOpen);
    float rs = length(ps);
    float theta = safe_atan(ps);

    Slice s = slice_at(ps, turn);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float hSpring = max(s.heat, 0.0);
    // Seam-safe hover pop: strictly 0.0 at slice dividers (u == 1.0) so boundaries never tear
    float seamTaper = cos(u * 1.5707963);
    float hoverPop = hSpring * 0.115 * seamTaper;

    // 1. Offset Pop-Art comic halftone drop shadow (behind the starburst)
    vec2 pShad = ps - vec2(0.052, -0.058);
    float rShad = length(pShad);
    Slice sShad = slice_at(pShad, turn);
    float uShad = clamp(abs(sShad.angle) / max(0.5 * sShad.width, 0.0001), 0.0, 1.0);
    float rBurstShad = comic_burst_radius(uShad, safe_atan(pShad));
    float dShad = rShad - (rBurstShad + 0.02);
    float shadMask = cover(dShad - 0.025) * openC * fadeOut;
    if (shadMask > 0.001) {
        float shadDots = benday_dots(pShad, 22.0 / max(dot_size, 0.35), 0.7854, 0.46);
        float solidCore = cover(dShad + 0.03);
        float shadInk = max(solidCore * 0.58, shadDots * 0.72) * shadMask;
        lay(o, ink_col, shadInk * 0.72);
    }

    // 2. Floating kinetic comic ink burst chips outside the starburst tips (locked to slice_at!)
    float chipPulse = 0.022 * sin(t * 2.6 + floor(s.id + 0.5) * 2.1);
    float chipR = comic_burst_radius(u, theta) + 0.145 + chipPulse + hoverPop * 0.65;
    float chipRadial = abs(rs - chipR) - (0.042 * (1.0 - smoothstep(0.0, 0.22, u)));
    float chipAng = (u - 0.14) * rs * 0.7;
    float dChip = max(chipRadial, chipAng);
    float chipOut = cover(dChip - 0.016) * fadeOut * openC;
    float chipIn = cover(dChip + 0.003) * fadeOut * openC;
    if (chipOut > 0.001) {
        vec3 chipFill = mix(pop_yellow, accent, h);
        lay(o, ink_col, chipOut * 0.96);
        lay(o, chipFill, chipIn * 0.98);
    }

    // 3. Main Jagged Comic Explosion Starburst Silhouette
    float rBurst = comic_burst_radius(u, theta) + hoverPop;
    // Slight brush-ink hand-drawn line weight variation around the perimeter
    float inkWeight = 0.030 + 0.007 * sin(theta * 7.0 + 1.2);
    float dOuter = rs - rBurst;
    float dInner = rs - (rBurst - inkWeight);

    // Subtle CMYK print misregistration ghost peek on the outer comic rim
    vec2 pCyanOff = ps + vec2(0.012, -0.010);
    float rCyanOff = length(pCyanOff);
    Slice sCyan = slice_at(pCyanOff, turn);
    float uCyan = clamp(abs(sCyan.angle) / max(0.5 * sCyan.width, 0.0001), 0.0, 1.0);
    float dMisreg = rCyanOff - comic_burst_radius(uCyan, safe_atan(pCyanOff));
    float misregBand = cover(dMisreg) * (1.0 - cover(dOuter - 0.004)) * openC * fadeOut;
    lay(o, pop_cyan, misregBand * 0.55);

    // Heavy comic black ink outer silhouette
    float outerCover = cover(dOuter) * openC;
    lay(o, ink_col, outerCover);

    // 4. Primary Cyan / Yellow / Crimson Comic Panels inside the starburst
    float panelMask = cover(dInner) * openC;
    if (panelMask > 0.001) {
        // Cycle cleanly across Pop-Art primary triad for ANY count 2..12
        float triad = mod(floor(s.id + 0.5), 3.0);
        vec3 baseVivid = pop_yellow;
        vec3 labelTint = vec3(1.0, 0.955, 0.62);
        vec3 dotCol = accent;
        float dotAngle = 0.5236;

        if (triad > 0.5 && triad < 1.5) {
            baseVivid = pop_cyan;
            labelTint = vec3(0.68, 0.935, 1.0);
            dotCol = vec3(0.03, 0.42, 0.78);
            dotAngle = 0.2618;
        } else if (triad >= 1.5) {
            baseVivid = mix(accent, vec3(1.0, 0.48, 0.55), 0.35);
            labelTint = vec3(1.0, 0.80, 0.82);
            dotCol = accent;
            dotAngle = 1.0472;
        }

        // Radial comic Ben-Day fade: high-contrast bright tint at label_radius,
        // rich saturated primary color & bold halftone dots surging toward the jagged tips
        float labelZone = 1.0 - smoothstep(0.08, 0.24, abs(rs - 0.69));
        float tipGrad = smoothstep(0.68, rBurst - 0.04, rs);
        vec3 unpickedCol = mix(baseVivid, labelTint, 0.68 * labelZone + 0.22 * (1.0 - tipGrad));

        // Mouse-reactive Ben-Day dot swelling
        float mDist = length(ps - mouse);
        float mReact = mouse_on * (1.0 - smoothstep(0.05, 0.58, mDist));

        // Chunky Ben-Day halftone dots across the panel (finer/lighter right behind text for crisp >8:1 readability)
        float dotFreq = 21.0 / max(dot_size, 0.35);
        float dotFill = mix(0.24, 0.46, tipGrad) + 0.09 * mReact - 0.14 * labelZone;
        float dots = benday_dots(ps, dotFreq, dotAngle, dotFill);
        unpickedCol = mix(unpickedCol, dotCol, dots * mix(0.55, 0.88, tipGrad) * (1.0 - 0.45 * labelZone));

        // Secondary crisp white comic specular sheen dots near the outer shoulders
        float hiDots = benday_dots(ps + vec2(0.015, 0.015), dotFreq * 0.85, dotAngle + 0.78, 0.22 * smoothstep(0.78, 1.02, rs));
        unpickedCol = mix(unpickedCol, vec3(1.0, 0.99, 0.95), hiDots * 0.38);

        // Picked slice: punchy deep comic crimson with bold yellow Ben-Day rim & screaming white speedlines
        vec3 pickedBase = mix(accent, vec3(0.58, 0.05, 0.13), 0.28);
        float pDotFill = mix(0.10, 0.44, smoothstep(0.72, rBurst - 0.02, rs)) + 0.08 * mReact;
        float pDots = benday_dots(ps, dotFreq * 0.9, 0.7854, pDotFill);
        vec3 pickedCol = mix(pickedBase, pop_yellow, pDots * 0.85 * smoothstep(0.70, 0.96, rs));

        // Bright golden burst flash edge along outer tips when picked
        float rimFlash = smoothstep(rBurst - 0.16, rBurst - 0.03, rs) * h;
        pickedCol = mix(pickedCol, pop_yellow, rimFlash * 0.48);

        vec3 panelCol = mix(unpickedCol, pickedCol, h);

        // Radial comic action speedlines (locked to slice_at & animated along rays)
        if (speedlines) {
            float rayPhase = sin((s.angle / halfW) * 3.14159265 * 6.0 + sin(rs * 7.0 - t * 3.2) * 0.25);
            float raySharp = smoothstep(0.76, 0.94, rayPhase);
            float rayPulse = 0.55 + 0.45 * sin(rs * 18.0 - t * 5.0 + s.id * 1.7);
            float outerRays = raySharp * smoothstep(0.76, 1.04, rs) * rayPulse;
            // On unpicked: crisp black ink speedlines near tips; on picked: electric white-yellow speedlines
            vec3 lineCol = mix(ink_col, vec3(1.0, 0.98, 0.86), h);
            float lineAlpha = mix(0.42, 0.65, h) * outerRays * (1.0 - 0.72 * labelZone);
            panelCol = mix(panelCol, lineCol, lineAlpha);
        }

        // Subtle vintage newsprint texture over printed ink
        float paperGrain = (noise(ps * 58.0) - 0.5) * 0.045;
        panelCol += vec3(paperGrain);

        // Crisp inner white comic highlight keyline near the black ink outline
        float innerRimHighlight = smoothstep(rBurst - inkWeight - 0.032, rBurst - inkWeight - 0.012, rs) *
                                  (1.0 - smoothstep(rBurst - inkWeight - 0.012, rBurst - inkWeight + 0.002, rs));
        panelCol = mix(panelCol, vec3(1.0, 0.99, 0.94), innerRimHighlight * mix(0.45, 0.82, h));

        lay(o, clamp(panelCol, 0.0, 1.0), panelMask);

        // 5. Heavy Hand-Inked Black Gutter Dividers between slices
        float distToSeam = (halfW - abs(s.angle)) * rs;
        float divW = 0.018 + 0.004 * smoothstep(0.45, 1.05, rs);
        float divMask = cover(distToSeam - divW) * smoothstep(0.39, 0.42, rs) * panelMask;
        lay(o, ink_col, divMask);

        // Crisp offset yellow/white flash accent along picked slice borders
        float pickBorder = cover(abs(distToSeam - (divW + 0.012)) - 0.007) * smoothstep(0.44, 0.50, rs) * h * panelMask;
        lay(o, pop_yellow, pickBorder * 0.92);
    }

    // 6. Progress Arc: chunky ink-bordered comic action meter at r = 0.435
    float progOuter = cover(abs(rs - 0.438) - 0.029) * openC;
    lay(o, ink_col, progOuter * 0.92);
    float progTrack = cover(abs(rs - 0.438) - 0.017) * openC;
    lay(o, vec3(0.95, 0.92, 0.84), progTrack * 0.92);
    float pArc = progress_arc(ps, 0.438, 0.017) * openC;
    if (pArc > 0.001) {
        float arcDots = benday_dots(ps, 34.0, 0.7854, 0.34);
        vec3 arcCol = mix(pop_yellow, accent, 0.35 + 0.65 * arcDots);
        lay(o, arcCol, pArc);
    }

    // 7. Center Comic Speech-Burst Medallion (r <= 0.40, strictly independent of s.id!)
    // Tiny continuous multi-point badge scallop around r = 0.402
    float badgeR = 0.402 + 0.014 * abs(sin(theta * 8.0 + 0.3));
    float dCenterOuter = rs - badgeR;
    float dCenterInner = rs - (badgeR - 0.026);
    float centerInk = cover(dCenterOuter) * openC;
    float centerFill = cover(dCenterInner) * openC;

    lay(o, ink_col, centerInk);
    if (centerFill > 0.001) {
        vec3 cPaper = vec3(1.0, 0.972, 0.865);
        // Subtle comic yellow halftone ring hugging only the outer rim of the center badge
        float cRim = smoothstep(0.24, 0.37, rs);
        float cDots = benday_dots(ps, 24.0 / max(dot_size, 0.35), 0.7854, 0.36 * cRim);
        vec3 cCol = mix(cPaper, pop_yellow, cDots * 0.65);

        // Gentle mouse-reactive warm sheen in the center badge
        float cMouse = mouse_on * (1.0 - smoothstep(0.0, 0.45, length(ps - mouse)));
        cCol = mix(cCol, vec3(1.0, 0.995, 0.94), cMouse * 0.25);

        // Fine dashed comic inner ink ring at r = 0.335
        float ringDash = smoothstep(0.1, 0.3, sin(theta * 18.0));
        float innerRing = cover(abs(rs - 0.338) - 0.0045) * ringDash;
        cCol = mix(cCol, ink_col, innerRing * 0.35);

        lay(o, cCol, centerFill);
    }

    // Subtle crisp additive burst sparkle on picked slice outer spike (clamped by openC & fadeOut)
    float spikeGlow = exp(-sq(rs - rBurst) * 95.0) * h * seamTaper * openC * fadeOut;
    o.rgb += pop_yellow * spikeGlow * 0.22;

    return o;
}
