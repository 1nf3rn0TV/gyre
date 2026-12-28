float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, v.x + (v.x >= 0.0 ? 1e-6 : -1e-6));
}

// Brushed antiqued gold leaf shading with directional mouse sheen
vec3 mucha_gold(vec2 p, float microN) {
    vec2 lightPos = mix(vec2(-0.55, 0.78), mouse, mouse_on * 0.65);
    vec2 toL = normalize(lightPos - p + vec2(1e-4, 1e-4));
    vec2 dir = normalize(p + vec2(1e-4, 1e-4));
    float aniso = 0.5 + 0.5 * dot(vec2(-dir.y, dir.x), toL);
    float spec = pow(max(aniso, 0.0), 3.0) * gold_sheen;
    vec3 darkBronze = accent * vec3(0.56, 0.48, 0.36);
    vec3 brightChampagne = mix(accent, vec3(1.0, 0.96, 0.82), 0.62);
    vec3 col = mix(darkBronze, accent, 0.52 + 0.38 * microN);
    col = mix(col, brightChampagne, clamp(spec * 0.68, 0.0, 0.85));
    return col;
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

// 3D-shaded pearlescent nacre bead placed along a ring (100% branch-cut seamless for any angleOffset)
vec4 pearl_bead(vec2 p, float ringR, float beadCount, float beadRad, float angleOffset) {
    vec2 pRot = rot2(-angleOffset) * p;
    float a = safe_atan(pRot);
    float sector = TAU / max(beadCount, 1.0);
    float idx = floor(a / sector + 0.5);
    float centerA = idx * sector;
    vec2 cRot = vec2(cos(centerA), sin(centerA)) * ringR;
    vec2 d = rot2(angleOffset) * (pRot - cRot);
    float dist = length(d);
    float alpha = cover(dist - beadRad);
    if (alpha <= 0.001) {
        return vec4(0.0);
    }
    vec2 n2 = d / max(beadRad, 0.0001);
    float nz = sqrt(max(1.0 - dot(n2, n2), 0.0));
    vec3 N = normalize(vec3(n2, nz));
    vec3 L = normalize(vec3(mix(-0.45, mouse.x, mouse_on * 0.45), mix(0.65, mouse.y, mouse_on * 0.45), 0.85));
    vec3 H = normalize(L + vec3(0.0, 0.0, 1.0));
    float diff = max(dot(N, L), 0.0);
    float spec = pow(max(dot(N, H), 0.0), 28.0);
    float fres = pow(max(1.0 - nz, 0.0), 2.2);

    vec3 base = mix(vec3(0.76, 0.72, 0.68), vec3(0.99, 0.96, 0.90), 0.35 + 0.65 * diff);
    // Subtle sage-rose nacre iridescence near the pearl rim
    base = mix(base, mix(sage_col, peach_col, 0.5 + 0.5 * n2.x), fres * 0.35);
    base += vec3(1.0, 0.98, 0.92) * spec * 0.85;
    // Soft dark setting bezel right around the bead base
    float bezel = smoothstep(beadRad * 0.72, beadRad, dist);
    base = mix(base, plum_col * 0.45, bezel * 0.45);
    return vec4(base, alpha);
}

// Continuous scalloped Art Nouveau ogee petal arch radius, seamless across dividers
float nouveau_arch_radius(float u) {
    // Ogee pointed petal crown at u=0, gentle twin cheek lobes, pinched cusp at u=1
    float crown = pow(max(1.0 - u, 0.0), 1.65) * 0.135;
    float cheek = sin(u * 3.14159265) * 0.048;
    float cusp = 1.0 - smoothstep(0.78, 1.0, u);
    return 0.955 + crown + cheek * cusp;
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 deepPlum = vec3(0.114, 0.078, 0.110);
    vec3 warmUmber = vec3(0.176, 0.125, 0.155);
    vec3 sageMist = mix(deepPlum, sage_col * 0.28, 0.38);

    // Soft Parisian poster atmospheric gradient
    vec3 col = mix(warmUmber, deepPlum, smoothstep(0.18, 1.35, r));
    col = mix(col, sageMist, smoothstep(-0.8, 0.9, p.y) * 0.35);

    // Subtle lithographic stone grain
    float litho = (noise(p * 36.0) - 0.5) * 0.028 + (fbm(p * 4.5) - 0.5) * 0.032;
    col += vec3(litho * 1.05, litho * 0.96, litho * 0.90);

    // Faint gilded Byzantine Mucha halo arcs in the distant poster wall
    vec2 hp = p - vec2(0.0, 0.08);
    float hr = length(hp);
    float halo1 = exp(-sq(hr - 0.92) * 320.0);
    float halo2 = exp(-sq(hr - 1.18) * 180.0);
    float a = safe_atan(hp);
    float mosaic = 0.55 + 0.45 * sin(a * 28.0);
    col += accent * (halo1 * 0.14 + halo2 * 0.10 * mosaic);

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
    float turn = (1.0 - open) * 0.5236;
    float cnt = max(count, 2.0);
    float t = time * speed;

    vec4 o = vec4(0.0);

    vec2 ps = p / mix(0.32, 1.0, scaleOpen);
    float rs = length(ps);
    float theta = safe_atan(ps);
    vec2 angUV = vec2(cos(theta), sin(theta));
    float lithoNoise = noise(ps * 28.0);
    float microGold = noise(angUV * 5.0 + ps * 6.0);

    Slice s = slice_at(ps, turn);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float hSpring = max(s.heat, 0.0);
    float seamTaper = cos(u * 1.5707963);
    float hoverPop = hSpring * 0.088 * seamTaper;

    // 1. Soft lithograph drop shadow behind the botanical arch & crescent halo
    float shadR = length(ps - vec2(0.018, -0.032));
    float shadAlpha = (1.0 - smoothstep(0.95, 1.38, shadR)) * 0.42 * openC * fadeOut;
    lay(o, vec3(0.07, 0.03, 0.06), shadAlpha);

    // 2. Flowing Alphonse Mucha Crescent Halo (elevated lunette crown framing the upper arch)
    // Eccentric halo shifted gently upward so it forms an authentic crescent thicker at the top
    vec2 pHalo = ps - vec2(0.0, 0.088);
    float rHalo = length(pHalo);
    float haloOuterR = 1.235;
    float haloInnerR = 1.025;
    // Crescent tapers organically around the lower semicircle while crowning the upper arch
    float crownWeight = smoothstep(-0.75, 0.55, ps.y / max(rs, 0.001));
    float dHaloOuter = rHalo - mix(1.06, haloOuterR, crownWeight);
    float dHaloInner = mix(0.98, haloInnerR, crownWeight) - rHalo;
    float dHalo = max(dHaloOuter, dHaloInner);
    float haloMask = cover(dHalo) * openC * fadeOut;

    if (haloMask > 0.001) {
        vec3 goldCol = mucha_gold(ps, microGold);
        // Dark ink engraved contour framing the golden crescent halo
        float haloEdge = 1.0 - cover(dHalo + 0.014);
        // Byzantine sunburst mosaic compartments inside the crescent band
        float hAng = safe_atan(pHalo);
        float tileAng = abs(fract(hAng * 18.0 / TAU) - 0.5);
        float tileLine = smoothstep(0.41, 0.48, tileAng);
        float tileR = smoothstep(0.025, 0.045, abs(rHalo - 1.132));

        vec3 haloTint = mix(peach_col, sage_col, 0.5 + 0.5 * sin(hAng * 3.0 + t * 0.35));
        vec3 haloCol = mix(haloTint * 0.92, goldCol, 0.36 + 0.48 * tileLine + 0.25 * (1.0 - tileR));
        // Rich gilded botanical filigree wave inside the crescent
        float waveF = abs(rHalo - (1.130 + 0.036 * sin(hAng * 12.0)));
        float waveLine = 1.0 - smoothstep(0.007, 0.015, waveF);
        haloCol = mix(haloCol, goldCol * 1.12, waveLine * 0.85);
        haloCol = mix(haloCol, plum_col * 0.55, haloEdge * 0.78);
        lay(o, haloCol, haloMask * 0.95);
    }

    // Pearl beading nestled along the outer crescent halo crown
    if (pearls_on && rs > 0.96 && rs < 1.38) {
        vec4 haloPearl = pearl_bead(pHalo, 1.196, 36.0, 0.022, t * 0.04);
        lay(o, haloPearl.rgb, haloPearl.a * crownWeight * openC * fadeOut);
    }

    // 3. Sculptural Art Nouveau Ogee Botanical Arch Slices
    float rArch = nouveau_arch_radius(u) + hoverPop;
    float dArchOuter = rs - rArch;
    float archMask = cover(dArchOuter) * openC;
    vec3 goldCol = mucha_gold(ps, microGold);
    vec3 inkPlum = plum_col * 0.42;

    if (archMask > 0.001) {
        // Soft pastel lithograph gradient across each unpicked botanical arch:
        // creamy peach-ivory inner heart -> luminous pastel sage mid-band -> warm gold-peach outer arch
        float radialT = clamp((rs - 0.42) / max(rArch - 0.42, 0.001), 0.0, 1.0);
        float sliceAlt = 0.5 + 0.5 * sin(s.id * 2.0944 + 0.4);
        vec3 softPeach = mix(peach_col, vec3(0.985, 0.945, 0.895), 0.38);
        vec3 softSage = mix(sage_col, vec3(0.92, 0.96, 0.90), 0.34);

        vec3 unpickedBase = mix(softPeach, softSage, smoothstep(0.15, 0.88, radialT) * (0.55 + 0.45 * sliceAlt));
        // Subtle blush plum watercolor shadow tucked only near the outer rim & inner collar
        float outerShade = smoothstep(0.74, 0.98, radialT);
        unpickedBase = mix(unpickedBase, mix(peach_col, plum_col, 0.24), outerShade * 0.35);

        // Delicate Art Nouveau botanical stem & twin leaf silhouettes framing the outer arch crown
        // Kept gently recessed so the label_radius = 0.695 zone stays luminous & ultra-readable (>9:1)
        float labelClear = 1.0 - smoothstep(0.06, 0.19, abs(rs - 0.695));
        float leafWave = abs(u - (0.36 + 0.16 * sin(radialT * 6.2832 - 0.5)));
        float leafVine = (1.0 - smoothstep(0.025, 0.065, leafWave)) * smoothstep(0.62, 0.86, radialT);
        unpickedBase = mix(unpickedBase, sage_col * 0.78, leafVine * 0.42 * (1.0 - 0.75 * labelClear));

        // Inner Gothic-Nouveau pointed arch gold tracery framing the slice label
        float innerArchR = rArch - 0.072 - 0.025 * sq(u);
        float innerArchLine = 1.0 - smoothstep(0.005, 0.012, abs(rs - innerArchR));
        unpickedBase = mix(unpickedBase, goldCol, innerArchLine * 0.78);

        // Delicate stone-lithograph stipple & warm paper tooth
        float stipple = (lithoNoise - 0.5) * 0.042;
        unpickedBase += vec3(stipple, stipple * 0.96, stipple * 0.90);

        // Picked slice: Sumptuous Velvet Plum & Gilded Byzantine Mosaic
        vec3 deepVelvet = mix(plum_col, vec3(0.18, 0.07, 0.16), 0.28);
        vec3 pickedCol = mix(deepVelvet * 1.22, deepVelvet * 0.85, radialT);
        // Shimmering gold mosaic arches & radiating botanical rays on picked slice
        float pRay = 0.5 + 0.5 * cos(s.angle * 16.0);
        float pMosaic = smoothstep(0.68, 0.92, radialT) * smoothstep(0.45, 0.85, pRay);
        pickedCol = mix(pickedCol, goldCol * 0.95, pMosaic * 0.42 * (1.0 - 0.8 * labelClear));
        pickedCol = mix(pickedCol, goldCol * 1.18, innerArchLine * 0.95);
        // Soft warm rose-gold aura breathing behind the picked slice
        float pickGlow = (1.0 - smoothstep(0.0, 0.34, abs(rs - 0.695))) * (0.9 + 0.1 * sin(t * 2.5));
        pickedCol += accent * pickGlow * 0.09 * h;

        vec3 sliceCol = mix(unpickedBase, pickedCol, h);

        // Mouse-reactive luminous gold-rose sheen across the lithograph paper
        float mGlow = mouse_on * (1.0 - smoothstep(0.04, 0.52, length(ps - mouse)));
        sliceCol += mix(vec3(0.06, 0.05, 0.03), accent * 0.16, h) * mGlow;

        lay(o, clamp(sliceCol, 0.0, 1.0), archMask * 0.985);

        // 4. Sinuous Whiplash Gold Linework along outer arch rim & dividers
        // Outer gilded arch border with fine dark sepia-plum litho keyline
        float rimBand = (1.0 - cover(dArchOuter + 0.030)) * archMask;
        float rimInnerGold = (1.0 - cover(dArchOuter + 0.023)) * cover(dArchOuter + 0.008) * archMask;
        lay(o, inkPlum, rimBand * 0.82);
        lay(o, goldCol, rimInnerGold * 0.98);

        // Sinuous whiplash double-stemmed gold vines flanking every slice divider
        float distSeam = (halfW - abs(s.angle)) * rs;
        float radialMask = smoothstep(0.40, 0.45, rs) * (1.0 - smoothstep(rArch - 0.035, rArch, rs));
        // Primary central gold stem with gentle organic thickness taper
        float stemW = 0.009 + 0.005 * sin(radialT * 3.14159265);
        float stemInk = cover(distSeam - (stemW + 0.006)) * radialMask * archMask;
        float stemGold = cover(distSeam - stemW) * radialMask * archMask;
        lay(o, inkPlum, stemInk * 0.78);
        lay(o, goldCol, stemGold * 0.98);

        // Whiplash S-curve secondary tendril curling away from the divider into the outer corners
        float whiplashOffset = 0.022 + 0.028 * pow(max(radialT, 0.0), 1.8) * (0.6 + 0.4 * sin(radialT * 10.5));
        float tendrilD = abs(distSeam - whiplashOffset) - 0.0045;
        float tendrilMask = cover(tendrilD) * smoothstep(0.55, 0.78, rs) * (1.0 - smoothstep(rArch - 0.06, rArch - 0.02, rs)) * archMask;
        lay(o, goldCol, tendrilMask * 0.76);

        // Stylized Art Nouveau golden trefoil/lotus bud crowning each divider cusp (symmetric across seam)
        float cuspR = nouveau_arch_radius(1.0) - 0.042;
        float budDist = length(vec2(distSeam, (rs - cuspR) * 1.15));
        float budGold = cover(budDist - 0.022) * archMask;
        float budHeart = cover(budDist - 0.011) * archMask;
        lay(o, inkPlum, cover(budDist - 0.027) * archMask * 0.75);
        lay(o, goldCol, budGold);
        lay(o, mix(peach_col, accent, 0.35), budHeart);
    }

    // 5. Progress Arc: gilded Art Nouveau ribbon at r = 0.436
    float progBg = cover(abs(rs - 0.436) - 0.017) * openC;
    lay(o, inkPlum, progBg * 0.65);
    float pArc = progress_arc(ps, 0.436, 0.012) * openC;
    if (pArc > 0.001) {
        vec3 pGold = mix(goldCol, vec3(1.0, 0.96, 0.80), 0.35 + 0.15 * sin(t * 2.2));
        lay(o, pGold, pArc);
    }

    // 6. Center Velvet Plum & Gold Cameo Medallion (r <= 0.40, strictly independent of s.id!)
    float dCenterOuter = rs - 0.408;
    float dCenterGold = rs - 0.395;
    float dCenterWell = rs - 0.362;
    lay(o, inkPlum, cover(dCenterOuter) * openC);
    lay(o, goldCol, cover(dCenterGold) * openC);

    float wellMask = cover(dCenterWell) * openC;
    if (wellMask > 0.001) {
        vec3 cPlum = mix(plum_col * 0.74, plum_col * 0.48, smoothstep(0.04, 0.36, rs));
        // Subtle radial Art Nouveau rosette sun-petals engraved gently in the center cameo
        float cPetals = 0.5 + 0.5 * cos(theta * 12.0);
        float cRing = 1.0 - smoothstep(0.004, 0.012, abs(rs - (0.312 + 0.012 * cPetals)));
        cPlum = mix(cPlum, goldCol, cRing * 0.55);
        // Gentle warm mouse candlelight inside the cameo
        float cLit = mouse_on * (1.0 - smoothstep(0.0, 0.42, length(ps - mouse)));
        cPlum += accent * cLit * 0.11;
        cPlum += vec3((lithoNoise - 0.5) * 0.025);
        lay(o, clamp(cPlum, 0.0, 1.0), wellMask);
    }

    // Inner ring of pearlescent nacre beads framing the center cameo
    if (pearls_on && rs > 0.34 && rs < 0.46) {
        vec4 innerPearl = pearl_bead(ps, 0.380, 24.0, 0.017, -t * 0.06);
        lay(o, innerPearl.rgb, innerPearl.a * openC);
    }

    // Soft gilded bloom along the picked ogee petal arch
    float pickRimGlow = exp(-sq(rs - rArch) * 140.0) * h * seamTaper * openC * fadeOut;
    o.rgb += accent * pickRimGlow * 0.24;

    return o;
}
