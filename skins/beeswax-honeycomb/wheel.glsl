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

// Smooth minimum for thick viscous liquid honey drips
float smin(float a, float b, float k) {
    float h = clamp(0.5 + 0.5 * (b - a) / max(k, 0.0001), 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

// Tapered hanging honey tear capsule
float sdCapsule(vec2 p, vec2 a, vec2 b, float ra, float rb) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float l2 = max(dot(ba, ba), 0.0001);
    float h = clamp(dot(pa, ba) / l2, 0.0, 1.0);
    return length(pa - ba * h) - mix(ra, rb, h);
}

// Hexagonal distance (unit flat-topped hex inradius = 0.5)
float hexDist(vec2 p) {
    vec2 a = abs(p);
    return max(a.x, dot(a, vec2(0.5, 0.8660254)));
}

// Exact hexagonal comb grid
// Returns vec4(localUV.x, localUV.y, centerWorldDist, hexInradiusDist)
vec4 hexComb(vec2 q, float scale) {
    vec2 s = q * scale;
    vec2 r = vec2(1.0, 1.7320508);
    vec2 h = r * 0.5;
    vec2 a = mod(s, r) - h;
    vec2 b = mod(s - h, r) - h;
    vec2 gv = (dot(a, a) < dot(b, b)) ? a : b;
    vec2 cellCenter = (s - gv) / max(scale, 0.001);
    float hd = hexDist(gv);
    return vec4(gv.x, gv.y, length(cellCenter), hd);
}

// Smooth hex-cluster outer silhouette built from quantized outer comb cells
float combClusterSDF(vec2 q, float scale, float targetR) {
    vec2 s = q * scale;
    vec2 r = vec2(1.0, 1.7320508);
    vec2 h = r * 0.5;
    vec2 a = mod(s, r) - h;
    vec2 b = mod(s - h, r) - h;
    vec2 gv = (dot(a, a) < dot(b, b)) ? a : b;
    vec2 id = s - gv;
    float bestD = 10.0;
    // Check 7-cell local hex neighborhood to build a true jagged hexagonal-cluster edge
    for (int i = 0; i < 7; i++) {
        vec2 off = vec2(0.0);
        if (i == 1) { off = vec2(1.0, 0.0); }
        else if (i == 2) { off = vec2(-1.0, 0.0); }
        else if (i == 3) { off = vec2(0.5, 0.8660254); }
        else if (i == 4) { off = vec2(-0.5, 0.8660254); }
        else if (i == 5) { off = vec2(0.5, -0.8660254); }
        else if (i == 6) { off = vec2(-0.5, -0.8660254); }
        vec2 cid = id + off;
        vec2 cWorld = cid / max(scale, 0.001);
        float cR = length(cWorld);
        float cAng = safe_atan(cWorld);
        // Organic wild-comb variation around cluster perimeter (periodic, zero seam)
        float wildLimit = targetR + 0.055 * cos(3.0 * cAng + 0.4) + 0.032 * sin(5.0 * cAng - 0.9);
        if (cR < wildLimit) {
            float dHex = (hexDist(s - cid) - 0.535) / max(scale, 0.001);
            bestD = min(bestD, dHex);
        }
    }
    return bestD;
}

// Warm apiary cedar-and-beeswax backdrop
vec3 ground(vec2 p) {
    float r = length(p);
    float t = time * speed * 0.14;
    float grain = fbm(p * 2.6 + vec2(0.0, -t * 0.18));
    float vig = 1.0 - smoothstep(0.16, 1.95, r);
    vec3 deepWood = propolis * 0.42;
    vec3 warmWax = mix(propolis * 0.95, wax_col * 0.25, 0.40 + 0.35 * grain);
    vec3 col = mix(deepWood, warmWax, vig);
    float pool = exp(-sq((r - 1.10) / 0.24)) * (0.55 + 0.45 * grain);
    col += accent * pool * 0.065;
    return col;
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float openClamped = clamp(open, 0.0, 1.0);
    float openBloom = mix(0.25, 1.0, clamp(open, 0.0, 1.16));
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);
    float t = time * speed;

    // Exact match to [wheel]: open_turn = 0.1745, twist = 0.0
    float turn = (1.0 - open) * 0.1745;
    Slice s = slice_at(p, turn);

    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float edgeTaper = 1.0 - sq(u);
    float heatMix = clamp(s.heat, 0.0, 1.0);
    float pop = max(s.heat, 0.0) * edgeTaper;

    vec2 q = p / max(openBloom, 0.05);
    float qr = length(q);
    float qa = safe_atan(q);
    vec2 qDir = q / max(qr, 0.0001);

    // Warm golden-hour apiary sun lamp reacting to mouse
    vec2 lamp = mix(vec2(-0.45, 0.68), mouse * 0.92, clamp(mouse_on, 0.0, 1.0));
    vec3 lightDir = normalize(vec3(lamp, 0.85));
    vec3 viewDir = vec3(0.0, 0.0, 1.0);
    vec3 halfVec = normalize(lightDir + viewDir);

    // --- Hexagonal Raw Beeswax Comb Cluster Silhouette ---
    float cScale = 4.65 * comb_scale;
    vec2 qRot = rot2(turn) * q;
    vec4 hc = hexComb(qRot, cScale);
    float dCluster = combClusterSDF(qRot, cScale, 0.915);

    // Blend subtle continuous backing bridge inside cluster so no tiny pinhole opens at cluster joints
    float dCombBase = smin(dCluster, qr - (0.935 + pop * 0.036), 0.035);

    // --- Viscous Golden Honey Drips Oozing Down the Bottom Edge (gravity = -y!) ---
    float dDrips = 10.0;
    if (drips_on) {
        // 4 thick viscous honey tears hanging cleanly from the lower comb edge (y < -0.6)
        float sway1 = 0.045 * sin(t * 0.95);
        float sway2 = 0.055 * sin(t * 0.78 + 1.9);
        float sway3 = 0.040 * sin(t * 1.12 + 3.7);
        float sway4 = 0.038 * sin(t * 0.86 + 5.1);

        // Neck + bulbous hanging droplet bead for each drip (stays crisp inside r < 1.40)
        float d1 = smin(
            sdCapsule(q, vec2(-0.42, -0.78), vec2(-0.43, -1.10 - sway1), 0.068, 0.032),
            length(q - vec2(-0.43, -1.15 - sway1)) - 0.064,
            0.040
        );
        float d2 = smin(
            sdCapsule(q, vec2(-0.11, -0.86), vec2(-0.11, -1.21 - sway2), 0.080, 0.036),
            length(q - vec2(-0.11, -1.26 - sway2)) - 0.072,
            0.045
        );
        float d3 = smin(
            sdCapsule(q, vec2(0.24, -0.82), vec2(0.25, -1.13 - sway3), 0.070, 0.033),
            length(q - vec2(0.25, -1.18 - sway3)) - 0.063,
            0.040
        );
        float d4 = smin(
            sdCapsule(q, vec2(0.54, -0.68), vec2(0.56, -0.99 - sway4), 0.058, 0.028),
            length(q - vec2(0.56, -1.03 - sway4)) - 0.052,
            0.036
        );

        // Thick pooled meniscus collar along the underside of the comb
        float bottomLip = sdCapsule(q, vec2(-0.56, -0.76), vec2(0.56, -0.76), 0.12, 0.12);
        dDrips = smin(min(min(d1, d2), min(d3, d4)), bottomLip, 0.065);
    }

    // --- Hex Cell Relief, Meniscus & Surface Normals ---
    vec2 cellLocal = hc.xy;
    float cellEdgeD = 0.5 - hc.w;
    float cellSeed = hash(floor((qRot * cScale - cellLocal) * 2.0 + 0.5));
    float waxBump = fbm(qRot * 12.0);

    // Raised raw beeswax cell walls + concave liquid honey meniscus clinging up inside each wall
    float waxWall = 1.0 - smoothstep(0.055, 0.118, cellEdgeD);
    float meniscusBand = exp(-sq((cellEdgeD - 0.145) / 0.045));
    float cellPool = smoothstep(0.11, 0.19, cellEdgeD);

    // 3D normal: concave liquid honey meniscus bends inward toward each hex center!
    vec2 cellDir = cellLocal / max(length(cellLocal), 0.001);
    float meniscusSlope = (meniscusBand * 0.62 - waxWall * 0.35) * clamp(viscosity, 0.0, 1.5);
    vec2 rotCellDir = rot2(-turn) * cellDir;
    vec3 nComb = normalize(vec3(
        rotCellDir * meniscusSlope + qDir * (0.28 * qr) + vec2(waxBump - 0.5, 0.5 - waxBump) * 0.14,
        1.0
    ));

    // --- Optical Honey Refraction via backdrop() (2 calls total) ---
    float refrStrength = 0.075 * clamp(viscosity, 0.0, 1.5);
    vec3 bgHoney = backdrop(p - nComb.xy * refrStrength, 0.026);
    vec3 bgSoft = backdrop(p - qDir * 0.028, 0.075);

    vec4 o = vec4(0.0);

    // 1. Soft apiary drop shadow beneath comb cluster and hanging honey drips
    float dAll = min(dCombBase, dDrips);
    float shadowA = (1.0 - smoothstep(-0.04, 0.22, dAll)) * fadeOut * openClamped;
    lay(o, propolis * 0.22, shadowA * 0.56);

    // 2. Hanging Glistening Honey Drips (drawn behind/fusing into comb rim)
    if (drips_on) {
        float dripCov = cover(dDrips) * fadeOut;
        if (dripCov > 0.001) {
            // Smooth liquid teardrop dome normal approximated from signed distance gradient
            float dripDepth = clamp(-dDrips / 0.085, 0.0, 1.0);
            float dripZ = sqrt(max(0.001, 1.0 - sq(1.0 - dripDepth)));
            vec2 dripSide = vec2(sin(q.x * 18.0), -0.35);
            vec3 nDrip = normalize(vec3(dripSide * (1.0 - dripDepth) * 0.85, max(dripZ, 0.25)));

            float dSpec = pow(max(dot(nDrip, halfVec), 0.0), 48.0);
            float dBroad = pow(max(dot(nDrip, halfVec), 0.0), 10.0);
            float dFres = pow(max(1.0 - clamp(nDrip.z, 0.0, 1.0), 0.0), 2.5);

            // Translucent golden clover honey refracting backdrop()
            vec3 honeyAbsorb = mix(vec3(0.45, 0.18, 0.02), accent, 0.58 + 0.32 * (1.0 - dripDepth));
            vec3 dripCol = mix(honeyAbsorb, bgHoney * vec3(1.15, 0.78, 0.22), 0.34);
            dripCol += accent * (dFres * 0.42 + dBroad * 0.28);
            // Glistening wet specular ribbon down each droplet
            float wetRibbon = exp(-sq((dripDepth - 0.62) / 0.16)) * (0.45 + 0.55 * clamp(dot(nDrip, lightDir), 0.0, 1.0));
            dripCol += vec3(1.0, 0.96, 0.80) * (dSpec * 0.92 + wetRibbon * 0.36) * clamp(viscosity, 0.2, 1.5);

            lay(o, dripCol, dripCov * 0.90 * openClamped);
        }
    }

    // 3. Main Raw Beeswax Honeycomb Cluster
    float combCov = cover(dCombBase);
    if (combCov > 0.001) {
        float spec = pow(max(dot(nComb, halfVec), 0.0), 40.0);
        float broadSpec = pow(max(dot(nComb, halfVec), 0.0), 9.0);
        float ndl = clamp(dot(nComb, lightDir), 0.0, 1.0);

        // Dark sticky propolis crust hugging the raw outer rim of the comb cluster
        float propolisRim = 1.0 - smoothstep(-0.105, -0.022, dCombBase);
        float outerCrust = 1.0 - smoothstep(-0.048, 0.005, dCombBase);

        // Deep wildflower/buckwheat honey interior pool (engineered for >10:1 label legibility on black & white desktops)
        float fillLevel = 0.62 + 0.38 * cellSeed;
        vec3 deepHoney = mix(propolis * 0.85, mix(propolis * 1.35, wax_col * 0.48, 0.55), fillLevel * 0.65 + 0.35 * ndl);
        vec3 refractedPool = mix(deepHoney, bgHoney * vec3(0.75, 0.46, 0.12), 0.20 * cellPool);

        // Raw beeswax hexagonal walls with subtle organic waxy granulation
        vec3 rawWax = mix(propolis * 1.45, wax_col * (0.62 + 0.28 * waxBump), 0.56 + 0.26 * ndl);
        vec3 col = mix(refractedPool, rawWax, waxWall * 0.86);

        // Glistening golden liquid honey meniscus ring clinging up inside each hex wall
        float meniscusSheen = (0.32 + 0.68 * broadSpec) * clamp(viscosity, 0.0, 1.5);
        col += mix(wax_col, accent, 0.65) * meniscusBand * 0.26 * meniscusSheen;
        col += vec3(1.0, 0.95, 0.78) * spec * (0.58 * meniscusBand + 0.34 * cellPool) * clamp(viscosity, 0.0, 1.5);

        // Subtle dark propolis-wax divider veins separating the radial slices
        float divDist = abs(abs(s.angle) - halfW) * qr;
        float divRib = 1.0 - smoothstep(0.006, 0.024, divDist);
        col = mix(col, propolis * 0.68, divRib * 0.68 * smoothstep(0.40, 0.46, qr));
        col += wax_col * exp(-sq((divDist - 0.015) / 0.008)) * 0.18 * smoothstep(0.40, 0.46, qr);

        // Dark resinous propolis outer border crust
        vec3 propCol = mix(propolis * 0.62, propolis * 1.35 + wax_col * 0.14, waxBump * 0.65 + 0.35 * ndl);
        col = mix(col, propCol, propolisRim * 0.78);
        col = mix(col, propolis * 0.48, outerCrust * 0.72);
        // Glossy resin sheen on propolis edge
        col += mix(wax_col, accent, 0.45) * exp(-sq(dCombBase / max(0.014, 1.6 * px))) * (0.28 + 0.32 * broadSpec);

        // Keep unpicked label ring rich dark chestnut-honey so cream text pops >10:1
        float pickEdge = smoothstep(0.0, 0.08, 1.0 - u);
        float labelBand = exp(-sq((qr - 0.68) / 0.16));
        col = mix(col, mix(propolis * 0.82, col * 0.66, 0.52), labelBand * (1.0 - heatMix * pickEdge) * 0.56);

        // Picked slice: sunlit liquid clover-honey glow fills every hex cell (high contrast with dark text_picked!)
        vec3 pickedPool = mix(accent, vec3(1.0, 0.89, 0.48), 0.24 + 0.26 * fillLevel);
        pickedPool = mix(pickedPool, pickedPool * 0.90 + bgSoft * vec3(0.45, 0.30, 0.06), 0.12);
        vec3 pickedWall = mix(wax_col * 1.18, vec3(1.0, 0.92, 0.66), 0.45);
        vec3 pickedCol = mix(pickedPool, pickedWall, waxWall * 0.52);
        pickedCol += vec3(0.22, 0.18, 0.05) * (meniscusBand * 0.48 + spec * 0.55);
        // Keep thin dark propolis outer edge framing the picked slice cleanly
        pickedCol = mix(pickedCol, mix(propolis * 1.15, wax_col * 0.65, 0.4), outerCrust * 0.75);

        float pickMask = heatMix * smoothstep(0.388, 0.418, qr) * pickEdge;
        col = mix(col, pickedCol, pickMask * 0.95);

        lay(o, col, combCov * 0.97 * openClamped);
    }

    // 4. Central Sealed Beeswax & Dark Propolis Medallion (r < 0.388, continuous, zero s.id!)
    float coreR = 0.388;
    float dCore = qr - coreR;
    float coreCov = cover(dCore);
    if (coreCov > 0.001) {
        float cNorm = clamp(qr / coreR, 0.0, 1.0);
        float cZ = sqrt(max(0.001, 1.0 - sq(cNorm) * 0.76));
        vec3 cN = normalize(vec3(q / coreR * 0.62, cZ));
        float cSpec = pow(max(dot(cN, halfVec), 0.0), 28.0);

        // Subtle continuous embossed mini-hex wax seal impression inside dark propolis core
        vec4 cHex = hexComb(qRot, cScale * 1.35);
        float cSeal = 1.0 - smoothstep(0.06, 0.14, 0.5 - cHex.w);
        vec3 coreCol = mix(propolis * 0.58, propolis * 1.15 + wax_col * 0.08, cNorm * 0.65 + waxBump * 0.25);
        coreCol += wax_col * cSeal * 0.085 * smoothstep(0.28, 0.95, cNorm);
        coreCol += accent * cSpec * 0.18 * smoothstep(0.35, 0.95, cNorm);

        lay(o, coreCol, coreCov * 0.98 * openClamped);
    }

    // Beveled golden raw-beeswax collar around the central seal
    float collar = exp(-sq((qr - coreR) / max(0.015, 1.6 * px)));
    lay(o, mix(wax_col, accent, 0.48 + 0.22 * heatMix * edgeTaper), collar * 0.90 * openClamped);

    // 5. Molten Honey Progress Arc nestled around the central beeswax seal
    float prog = progress_arc(p, coreR * openBloom, 0.023 * openBloom);
    if (prog > 0.001) {
        vec3 progCol = mix(accent, vec3(1.0, 0.97, 0.82), 0.35);
        lay(o, progCol, prog * 0.97 * openClamped);
        o.rgb += accent * prog * 0.28 * openClamped;
    }

    return o;
}
