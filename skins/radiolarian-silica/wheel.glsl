float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, (abs(v.x) + abs(v.y) < 0.0001) ? 0.0001 : v.x);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

// Smooth minimum for fused silica junctions
float smin(float a, float b, float k) {
    float h = clamp(0.5 + 0.5 * (b - a) / max(k, 0.0001), 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

// Tapered capsule SDF from a to b with radii ra and rb
float sdUnevenCapsule(vec2 p, vec2 a, vec2 b, float ra, float rb) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float l2 = max(dot(ba, ba), 0.0001);
    float h = clamp(dot(pa, ba) / l2, 0.0, 1.0);
    return length(pa - ba * h) - mix(ra, rb, h);
}

// Continuous hexagonal geodesic pore lattice on dome-projected coordinates
// Returns vec3(distToCellCenter, edgeDist, cellHash)
vec3 hexLattice(vec2 q) {
    vec2 r = vec2(1.0, 1.7320508);
    vec2 h = r * 0.5;
    vec2 a = mod(q, r) - h;
    vec2 b = mod(q - h, r) - h;
    vec2 gv = (dot(a, a) < dot(b, b)) ? a : b;
    vec2 id = q - gv;
    float dCenter = length(gv);
    vec2 av = abs(gv);
    float hexD = max(av.x, dot(av, normalize(r)));
    float edgeD = 0.5 - hexD;
    float ch = hash(floor(id * 2.0 + 0.5));
    return vec3(dCenter, edgeD, ch);
}

// Deep ocean lithographic plate backdrop
vec3 ground(vec2 p) {
    float r = length(p);
    float drift = time * speed * 0.14;
    vec2 dir = p / max(r, 0.001);
    float caustic = fbm(p * 1.9 + vec2(drift, -drift * 0.65));
    float vignette = 1.0 - smoothstep(0.15, 1.95, r);
    vec3 deep = abyss * 0.62;
    vec3 mid = mix(abyss, silica * 0.35, 0.16);
    vec3 col = mix(deep, mid, vignette * (0.65 + 0.35 * caustic));
    // Faint Haeckel pelagic plankton motes
    float grain = noise(p * 18.0 + vec2(drift * 0.4, 0.0));
    float mote = smoothstep(0.84, 0.98, grain) * vignette * 0.14;
    col += accent * mote * 0.45;
    // Subtle submerged caustic arc
    float ripple = sin(r * 14.0 - drift * 4.0 + caustic * 3.2) * 0.5 + 0.5;
    col += silica * sq(ripple) * 0.035 * vignette * (0.5 + 0.5 * dir.y);
    return col;
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float openClamped = clamp(open, 0.0, 1.0);
    float openBloom = mix(0.24, 1.0, clamp(open, 0.0, 1.18));
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);
    float t = time * speed;

    // Exact match to [wheel]: open_turn = 0.4189, twist = 0.0
    float turn = (1.0 - open) * 0.4189;
    Slice s = slice_at(p, turn);

    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    // Taper hover pop smoothly to 0 at slice borders so seams never tear
    float edgeTaper = 1.0 - sq(u);
    float heatMix = clamp(s.heat, 0.0, 1.0);
    float pop = max(s.heat, 0.0) * edgeTaper;

    // Scaled working coordinates that settle cleanly to 1.0 when open == 1.0
    vec2 q = p / max(openBloom, 0.05);
    float qr = length(q);
    float qa = safe_atan(q);
    vec2 qDir = q / max(qr, 0.0001);

    // Local coordinates aligned with current slice centerline (y along radius, x across slice)
    float localX = qr * sin(s.angle);
    float localY = qr * cos(s.angle);
    vec2 lp = vec2(localX, localY);

    // Dynamic microscope studio lamp driven by mouse
    vec2 lamp2 = mix(vec2(-0.48, 0.62), mouse * 0.85, clamp(mouse_on, 0.0, 1.0));
    vec3 lightDir = normalize(vec3(lamp2, 0.92));
    vec3 viewDir = vec3(0.0, 0.0, 1.0);
    vec3 halfVec = normalize(lightDir + viewDir);

    // --- Silhouette SDF: Geodesic silica dome + scalloped corona + protruding spines ---
    float scallop = 0.026 * cos(u * 3.14159265) + 0.014 * cos(u * 6.2831853);
    float domeRadius = 0.965 + scallop + pop * 0.038;
    float dDome = qr - domeRadius;

    // Primary needle-like translucent silica spine protruding along each slice center
    float spineTip = 1.31 + pop * 0.085 + 0.015 * sin(t * 1.4 + s.id * 1.7);
    float dMainSpine = sdUnevenCapsule(lp, vec2(0.0, 0.86), vec2(0.0, spineTip), 0.052, 0.006);

    // Flanking secondary corona spicules along slice ribs (symmetric at +/- halfW)
    float sideAng = abs(s.angle) - halfW;
    vec2 sp = vec2(qr * sin(sideAng), qr * cos(sideAng));
    float dSubSpine = sdUnevenCapsule(sp, vec2(0.0, 0.84), vec2(0.0, 1.11), 0.030, 0.005);

    // Fuse dome and spines smoothly like biological opaline silica
    float dSpines = min(dMainSpine, dSubSpine);
    float dBody = smin(dDome, dSpines, 0.048);

    // Central medullary capsule (inner endoplasm sphere)
    float coreR = 0.388;
    float dCore = qr - coreR;

    // --- 3D Spherical Dome Projection & Dual-Layer Geodesic Lattice ---
    float domeR2 = min(sq(qr / 1.04), 0.92);
    float domeZ = sqrt(max(0.001, 1.0 - domeR2));
    vec3 domeN = normalize(vec3(q * 0.92, domeZ));

    // Spherical stereographic projection for continuous curved glass-sponge pores (no s.id seam!)
    vec2 domeUV = (q / (0.62 + 0.55 * domeZ)) * (3.6 * lattice);
    vec2 domeUVRot = rot2(turn + t * 0.025) * domeUV;
    vec3 hex1 = hexLattice(domeUVRot);
    vec3 hex2 = hexLattice(rot2(0.5236) * domeUVRot * 1.85 + vec2(0.37, 0.21));

    // Pore rim relief & strut mask (thick glassy bridges between concave fenestrations)
    float poreRadius = mix(0.28, 0.34, clamp(hex1.z, 0.0, 1.0)) * smoothstep(0.36, 0.52, qr) * (1.0 - smoothstep(0.86, 1.02, qr));
    float poreD = hex1.x - poreRadius;
    float inPore = 1.0 - smoothstep(-0.04, 0.04, poreD);
    float poreRim = exp(-sq((poreD - 0.025) / 0.055));
    float subStrut = 1.0 - smoothstep(0.02, 0.11, hex2.y);

    // Fluted axial ridges along the protruding silica spines
    float spineMask = smoothstep(0.90, 1.02, qr) * cover(dSpines - 0.02);
    float spineFlute = cos(clamp(localX / max(0.048 * (1.35 - qr), 0.008), -1.5, 1.5) * 4.2);
    float axialFilament = exp(-sq(localX / max(0.011 * (1.38 - qr * 0.55), 0.004))) * smoothstep(0.84, 1.28, qr);
    float subFilament = exp(-sq(sp.x / 0.008)) * smoothstep(0.84, 1.09, qr);

    // Perturbed silica surface normal combining spherical dome, pore microlens, and spine flutes
    vec2 poreGrad = normalize(qDir + vec2(sin(hex1.z * TAU), cos(hex1.z * TAU)) * 0.35);
    vec2 spineTangent = vec2(-qDir.y, qDir.x);
    vec3 nSilica = normalize(
        domeN
        + vec3(poreGrad * (poreRim * 0.32 - inPore * 0.18), 0.0)
        + vec3(spineTangent * spineFlute * spineMask * 0.42, 0.0)
    );

    // --- Optical Bioglass Refraction via backdrop() (2 calls total) ---
    float refrAmt = 0.095 * refraction;
    vec2 refractUV = p - nSilica.xy * refrAmt * (1.0 + 0.55 * inPore + 0.45 * spineMask);
    vec3 bgRefract = backdrop(refractUV, 0.018 + 0.022 * (1.0 - inPore));
    vec3 bgSoft = backdrop(p - domeN.xy * refrAmt * 0.45, 0.075);

    // Chromatic opal dispersion tint along high-curvature Fresnel rims
    float ndv = clamp(dot(nSilica, viewDir), 0.0, 1.0);
    float fresnel = pow(max(1.0 - ndv, 0.0), 3.0);
    float spec = pow(max(dot(nSilica, halfVec), 0.0), 42.0);
    float softSpec = pow(max(dot(nSilica, halfVec), 0.0), 10.0);
    vec3 opalShift = 0.5 + 0.5 * cos(vec3(0.0, 2.094, 4.188) + fresnel * 4.4 + dot(nSilica.xy, lamp2) * 2.5);

    vec4 o = vec4(0.0);

    // 1. Deep pelagic soft shadow & translucent caustic under-glow (outer faded by fadeOut)
    float shadowMask = (1.0 - smoothstep(-0.04, 0.24, dBody)) * fadeOut * openClamped;
    lay(o, abyss * 0.25, shadowMask * 0.52);

    float outerHalo = exp(-sq(max(dBody, 0.0) / 0.14)) * fadeOut * openClamped;
    if (biolum) {
        o.rgb += mix(silica, accent, 0.6) * outerHalo * (0.14 + 0.16 * heatMix * edgeTaper);
    }

    // 2. Main Radiolarian Silica Glass Dome & Protruding Spines
    float bodyCov = cover(dBody);
    if (bodyCov > 0.001) {
        // Optical density engineered for >7:1 text contrast on both #000000 and #ffffff desktops
        float ringZone = smoothstep(0.42, 0.54, qr) * (1.0 - smoothstep(0.84, 0.96, qr));
        float refrMix = mix(0.22, 0.34, inPore) * (1.0 - 0.35 * ringZone) + 0.20 * spineMask;
        refrMix = clamp(refrMix, 0.10, 0.48);

        // Deep pelagic bioglass interior color + refracted desktop
        vec3 deepGlass = mix(abyss * 0.85, abyss * 1.35 + silica * 0.09, domeZ);
        vec3 poreGlass = mix(deepGlass, bgRefract * mix(vec3(0.55, 0.82, 0.90), silica, 0.5), refrMix);
        vec3 strutCol = mix(abyss * 1.15, silica * 0.58, 0.38 + 0.30 * fresnel);

        // Blend struts over concave refracting pores
        vec3 col = mix(strutCol, poreGlass, inPore * 0.72);
        col = mix(col, mix(col, silica * 0.62, 0.25), subStrut * (1.0 - inPore) * 0.45);

        // Radial silica rib dividers between slices (subtle structural buttresses)
        float ribDist = abs(abs(s.angle) - halfW) * qr;
        float ribLine = 1.0 - smoothstep(0.006, 0.022, ribDist);
        float ribHighlight = 1.0 - smoothstep(0.0, 0.008, ribDist);
        col = mix(col, silica * 0.42, ribLine * 0.55 * smoothstep(0.39, 0.46, qr));
        col += silica * ribHighlight * 0.28 * (0.4 + 0.6 * softSpec);

        // Protruding silica spines: luminous glassy translucent needles bending backdrop()
        vec3 spineGlass = mix(bgRefract * (silica * 0.95), silica * 0.88, 0.36 + 0.44 * fresnel);
        spineGlass += opalShift * fresnel * 0.22;
        spineGlass += mix(silica, accent, 0.55) * (axialFilament * 0.42 + subFilament * 0.28);
        col = mix(col, spineGlass, spineMask);

        // Pore rim glassy specular catchlights + structural iridescence
        col += silica * poreRim * (0.14 + 0.24 * softSpec) * (1.0 - spineMask);
        col += opalShift * fresnel * (0.12 + 0.16 * spineMask);

        // Darken label annulus slightly when unpicked so white text is effortless on #ffffff desktop
        float pickEdge = smoothstep(0.0, 0.10, 1.0 - u);
        float labelBand = exp(-sq((qr - 0.69) / 0.16));
        col = mix(col, mix(abyss * 0.82, col * 0.62, 0.55), labelBand * (1.0 - heatMix * pickEdge) * 0.62);

        // Picked slice: luminous bioluminescent aqua-pearl excitation (high contrast with dark text_picked!)
        float pulse = 0.5 + 0.5 * sin(qr * 12.0 - t * 3.8);
        vec3 pickedBase = mix(accent, silica, 0.26 + 0.16 * domeZ);
        pickedBase = mix(pickedBase, bgSoft * 0.25 + pickedBase * 0.85, 0.14);
        pickedBase += vec3(0.18, 0.24, 0.22) * (poreRim * 0.55 + softSpec * 0.45);
        if (biolum) {
            pickedBase += accent * axialFilament * (0.45 + 0.35 * pulse);
        }
        float pickMask = heatMix * smoothstep(0.385, 0.415, qr) * pickEdge;
        col = mix(col, pickedBase, pickMask * 0.92);

        // Crisp beveled outer rim light & microscopic specular glints
        float outerRim = exp(-sq(dBody / max(0.018, 2.0 * px)));
        col += mix(silica, vec3(1.0), 0.45) * (spec * 0.68 + outerRim * (0.34 + 0.26 * heatMix * edgeTaper));

        // Translucent alpha: solid in dome for crisp labels, slightly glassier at outer spine tips
        float bodyAlpha = bodyCov * mix(0.96, 0.84, spineMask * smoothstep(1.02, 1.30, qr)) * openClamped;
        lay(o, col, bodyAlpha);
    }

    // 3. Geodesic Corona Ring & Anchoring Nodes at r ~ 0.95
    float coronaRing = exp(-sq((qr - 0.945 - pop * 0.025) / 0.014)) * cover(dDome - 0.02);
    lay(o, mix(silica, accent, 0.35 + 0.45 * heatMix * edgeTaper), coronaRing * 0.48 * openClamped);

    // 4. Central Medullary Capsule (r < 0.388, strictly continuous, zero s.id!)
    float coreCov = cover(dCore);
    if (coreCov > 0.001) {
        float cNorm = clamp(qr / coreR, 0.0, 1.0);
        float cZ = sqrt(max(0.001, 1.0 - sq(cNorm) * 0.86));
        vec3 cN = normalize(vec3(q / coreR * 0.78, cZ));

        // Continuous radial protoplasmic striations using periodic unit circle (no seam, no s.id!)
        vec2 angUV = vec2(cos(qa), sin(qa));
        float endoTex = noise(angUV * 3.8 + vec2(cNorm * 2.4, t * 0.12));
        float concentric = 0.5 + 0.5 * sin(cNorm * 18.0 - t * 1.1 + endoTex * 1.8);

        // Deep bathypelagic dark indigo-teal capsule interior for crisp text_center contrast
        vec3 coreBase = mix(abyss * 0.55, abyss * 1.05, cZ * 0.65 + 0.35 * endoTex);
        coreBase = mix(coreBase, bgSoft * (abyss * 1.6 + vec3(0.06, 0.14, 0.18)), 0.14);
        coreBase += mix(silica, accent, 0.5) * concentric * 0.055 * smoothstep(0.18, 0.92, cNorm);

        // Pearlescent Fresnel glass membrane around capsule perimeter
        float cFresnel = pow(max(1.0 - clamp(dot(cN, viewDir), 0.0, 1.0), 0.0), 2.6);
        float cSpec = pow(max(dot(cN, halfVec), 0.0), 34.0);
        coreBase += mix(silica, accent, 0.35) * cFresnel * 0.48;
        coreBase += vec3(0.88, 0.98, 1.0) * cSpec * 0.32 * smoothstep(0.35, 0.95, cNorm);

        lay(o, coreBase, coreCov * 0.97 * openClamped);
    }

    // Double-beveled silica collar separating medullary capsule from outer lattice
    float collar = exp(-sq((qr - coreR) / max(0.014, 1.6 * px)));
    lay(o, mix(silica, accent, 0.25 + 0.35 * heatMix * edgeTaper), collar * 0.85 * openClamped);

    // 5. Progress Arc nestled along the medullary silica collar
    float prog = progress_arc(p, coreR * openBloom, 0.022 * openBloom);
    if (prog > 0.001) {
        vec3 progCol = mix(accent, vec3(0.95, 1.0, 1.0), 0.32);
        lay(o, progCol, prog * 0.96 * openClamped);
        o.rgb += accent * prog * 0.28 * openClamped;
    }

    // 6. Bioluminescent tip pearls along spine apexes (subtle additive sparkle)
    if (biolum) {
        float tipDist = length(lp - vec2(0.0, spineTip - 0.015));
        float tipGlow = exp(-sq(tipDist / 0.065)) * fadeOut * openClamped;
        o.rgb += mix(silica, accent, 0.65) * tipGlow * (0.28 + 0.42 * heatMix);
    }

    return o;
}
