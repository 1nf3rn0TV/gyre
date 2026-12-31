float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 0.0001) ? 1.0 : x);
}

// Signed distance to a line segment AB.
float sd_seg(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float t = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * t);
}

// Signed distance to a sculpted fountain-pen nib spear silhouette pointing +y.
float sd_nib_crest(vec2 q) {
    vec2 p = vec2(abs(q.x), q.y);
    // Narrow base shoulder at y = -0.044, widest wing at y = -0.010, sharp point at y = +0.054
    float dTop = sd_seg(p, vec2(0.0, 0.054), vec2(0.036, -0.006));
    float dSide = sd_seg(p, vec2(0.036, -0.006), vec2(0.022, -0.044));
    float dBase = sd_seg(p, vec2(0.022, -0.044), vec2(0.0, -0.036));
    float d = min(dTop, min(dSide, dBase));
    // Inside sign test via half-planes
    float hTop = dot(p - vec2(0.0, 0.054), normalize(vec2(0.060, 0.036)));
    float hSide = dot(p - vec2(0.036, -0.006), normalize(vec2(0.038, -0.014)));
    float hBase = (-0.036 - p.y) - p.x * (0.008 / 0.022);
    float sgn = max(hTop, max(hSide, hBase));
    return sgn < 0.0 ? -d : d;
}

// Deep Prussian desk-blotter ground for preview page.
vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.035, 0.082, 0.149);
    float sheen = exp(-sq(length(p - vec2(-0.48, 0.56))) * 1.1) * 0.045;
    float vig = smoothstep(0.35, 1.75, r) * 0.024;
    return clamp(base + vec3(sheen * 0.72, sheen * 0.88, sheen * 1.15) - vig, 0.0, 1.0);
}

// Mirror-polished rhodium-silver metallic shading.
vec3 shade_rhodium(float ang, float lit, vec3 baseRho) {
    float spec1 = pow(max(0.5 + 0.5 * cos(2.0 * (ang + 0.55)), 0.0), 3.0);
    float spec2 = pow(max(0.5 + 0.5 * cos(2.0 * (ang - 0.95)), 0.0), 6.0);
    vec3 col = baseRho * (0.68 + 0.34 * lit);
    col = mix(col, vec3(0.97, 0.985, 1.0), clamp(spec1 * 0.38 + spec2 * 0.25, 0.0, 0.65));
    return clamp(col, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    float appear = smoothstep(0.0, 0.14, open);
    if (r > 1.68 || appear <= 0.0001) {
        return vec4(0.0);
    }

    vec4 o = vec4(0.0);
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);

    vec2 keyDir = normalize(vec2(-0.54, 0.84));
    if (mouse_on > 0.001) {
        vec2 mDir = normalize(mouse + vec2(-0.001, 0.001));
        keyDir = normalize(mix(keyDir, mDir, 0.22 * clamp(mouse_on, 0.0, 1.0)));
    }

    float turn = (1.0 - open) * 0.3491;
    Slice s = slice_at(p, turn);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float edgeTaper = smoothstep(0.0, 0.15, 1.0 - u);
    float h = clamp(s.heat, 0.0, 1.0);
    float hClean = h * edgeTaper;

    float worldAng = safe_atan(p.x, p.y);
    float dialAng = worldAng - turn;
    vec2 radialDir = p / max(r, 0.0001);
    float rimLit = 0.5 + 0.5 * dot(radialDir, keyDir);

    float divDist = r * sin(max(halfW - abs(s.angle), 0.0));
    vec2 lp = vec2(r * sin(s.angle), r * cos(s.angle));

    // --- 1. Soft Ink-Tinted Studio Drop Shadow ---
    float shR = length(p - vec2(0.016, -0.026));
    float softSh = (1.0 - smoothstep(0.97, 1.24, shR)) * 0.36;
    float tightSh = (1.0 - smoothstep(1.018, 1.068, r)) * 0.35;
    lay(o, vec3(0.012, 0.024, 0.045), max(softSh, tightSh) * fadeOut * appear);

    // --- 2. Gleaming Rhodium-Silver Outer Cap Band (r = 0.964..1.032) ---
    float outerMask = cover(r - 1.032);
    vec3 rhoCol = shade_rhodium(dialAng, rimLit, rhodium_col);
    // Dual fine engraved fountain-pen cap-band grooves
    float capGrooveA = cover(abs(r - 1.010) - 0.0028);
    float capGrooveB = cover(abs(r - 0.982) - 0.0028);
    rhoCol = mix(rhoCol, resin_col * 0.55, max(capGrooveA, capGrooveB) * 0.85);
    // Crisp dark outer hairline so the silver band pops on #ffffff desktops
    float outerEdge = smoothstep(1.026, 1.032, r);
    rhoCol = mix(rhoCol, vec3(0.06, 0.10, 0.16), outerEdge * 0.72);
    lay(o, clamp(rhoCol, 0.0, 1.0), outerMask * appear);

    // --- 3. Deep Midnight Prussian-Blue Precious-Resin Body (r = 0.428..0.964) ---
    float bodyMask = cover(r - 0.964);
    // Translucent multi-coat lacquer depth: slightly richer core, deep indigo edge
    float radialDepth = smoothstep(0.43, 0.96, r);
    vec3 resinBase = mix(resin_col * 1.06, resin_col * 0.68, radialDepth * 0.58);

    // Soft glass-coat lacquer dome reflection (restrained so text stays >12:1 legible)
    float softbox = exp(-sq(length(p - keyDir * 0.52) / 0.62)) * 0.085 * lacquer_gloss;
    float rimPolish = pow(max(dot(radialDir, keyDir), 0.0), 3.0) * smoothstep(0.84, 0.96, r) * 0.11 * lacquer_gloss;
    float microDepth = (0.5 + 0.5 * cos(2.0 * dialAng)) * 0.022 * lacquer_gloss;
    vec3 faceCol = resinBase + vec3(0.55, 0.74, 1.0) * (softbox + rimPolish) + resin_col * microDepth;

    // Subtle lacquer shadow inside the rhodium outer cap band
    float innerRimAO = smoothstep(0.938, 0.964, r) * 0.34;
    faceCol *= (1.0 - innerRimAO);

    // --- 4. Lustrous Gold-Sheen Ink Glow on Picked Slice ---
    // Keeps the picked label bed deep rich indigo-garnet so pale-gold text_picked (#fff1be)
    // stays effortlessly legible (>11:1) while edges and nib filigree gleam like gold-sheening ink.
    float sectorZone = cover(0.008 - divDist) * cover(max(0.434 - r, r - 0.958));
    if (hClean > 0.002) {
        float shimmer = 0.90 + 0.10 * sin(time * (1.5 + speed * 1.2) - r * 5.0);
        float sAmt = clamp(sheen_level, 0.0, 1.5);
        // Velvety dark-gold iridescent under-wash kept dark over label_radius = 0.655
        float outerPool = smoothstep(0.75, 0.94, r);
        float innerPool = 1.0 - smoothstep(0.44, 0.55, r);
        float edgePool = 1.0 - smoothstep(0.008, 0.055, divDist);
        float sheenMask = clamp(outerPool * 0.78 + innerPool * 0.72 + edgePool * 0.42 + 0.12, 0.0, 1.0);
        vec3 deepGoldSheen = mix(resin_col * 1.1, accent * 0.58, 0.52);
        faceCol = mix(faceCol, deepGoldSheen, hClean * sheenMask * 0.55 * sectorZone * min(sAmt, 1.2));

        // Crisp liquid-gold ink meniscus lines at outer and inner sector borders
        float outerMeniscus = exp(-sq((r - 0.946) / 0.015)) * hClean * shimmer;
        float innerMeniscus = exp(-sq((r - 0.446) / 0.014)) * hClean * shimmer;
        float borderSheen = exp(-sq((divDist - 0.010) / 0.012)) * smoothstep(0.007, 0.013, divDist) * h * shimmer;
        float centerCalm = 1.0 - smoothstep(0.50, 0.57, r) * (1.0 - smoothstep(0.74, 0.81, r));
        vec3 goldBright = mix(accent, vec3(1.0, 0.93, 0.72), 0.34);
        faceCol += accent * (outerMeniscus * 0.54 + innerMeniscus * 0.46) * sectorZone * sAmt;
        faceCol += goldBright * (outerMeniscus * 0.24 + borderSheen * 0.22 * centerCalm) * sectorZone * sAmt;
    }

    // --- 5. Whisper-Fine Rhodium Slice Dividers & Inner Studs (Symmetric, Seam-Free) ---
    float divLine = cover(divDist - 0.0034) * cover(max(0.436 - r, r - 0.958));
    faceCol = mix(faceCol, rhoCol * 0.72, divLine * 0.78);

    // Subtle rhodium divider finial beads at r = 0.456 (symmetric on divider rays)
    float divEndDist = length(vec2(divDist, r - 0.456));
    float divBead = cover(divEndDist - 0.0085);
    faceCol = mix(faceCol, rhoCol * 0.92, divBead * 0.88);

    // --- 6. Gleaming Rhodium-Silver Nib Filigree, Breather Hole & Nib Slit (r = 0.83..0.945) ---
    if (nib_filigree) {
        // Scale nib ornament gracefully for tight slice counts (count up to 12)
        float maxChord = 0.88 * sin(halfW);
        float nibScale = clamp(maxChord / 0.145, 0.62, 1.0);
        vec2 nq = (lp - vec2(0.0, 0.884)) / nibScale;

        float nibD = sd_nib_crest(nq) * nibScale;
        float nibMask = cover(nibD) * edgeTaper;
        // Subtle bevel shading across the rhodium nib wings
        float wingTilt = clamp(-nq.x * 8.0 + nq.y * 4.0, -0.5, 0.5);
        vec3 nibMetal = mix(rhoCol, mix(accent, vec3(1.0, 0.95, 0.80), 0.35), hClean * 0.45);
        nibMetal *= (0.94 + 0.18 * wingTilt);
        // Fine dark recessed outline around nib crest for crisp contrast
        float nibOutline = cover(nibD - 0.0038) * (1.0 - nibMask) * edgeTaper;
        faceCol = mix(faceCol, resin_col * 0.35, nibOutline * 0.75);
        faceCol = mix(faceCol, nibMetal, nibMask * 0.96);

        // Engraved scroll filigree hairlines hugging the nib contour inside the wings
        float scrollD = abs(nibD + 0.0085 * nibScale) - 0.0022 * nibScale;
        float scrollMask = cover(scrollD) * step(nq.y, 0.022) * step(-0.032, nq.y) * nibMask;
        faceCol = mix(faceCol, resin_col * 0.55, scrollMask * 0.65);

        // Crisp radial nib slit running from breather hole (y = -0.012) to nib tip (y = +0.052)
        float slitD = sd_seg(nq, vec2(0.0, -0.012), vec2(0.0, 0.052)) * nibScale;
        float slitMask = cover(slitD - 0.0024) * nibMask;
        // Pinpoint circular breather hole at y = -0.012
        float holeD = (length(nq - vec2(0.0, -0.012)) - 0.0095) * nibScale;
        float holeMask = cover(holeD) * nibMask;
        vec3 inkSlitCol = mix(resin_col * 0.32, mix(accent, vec3(1.0, 0.92, 0.66), 0.42), hClean);
        faceCol = mix(faceCol, inkSlitCol, max(slitMask, holeMask) * 0.96);

        // Delicate flanking rhodium filigree accent arcs near r = 0.862
        float arcSpan = min(halfW * 0.46, 0.145);
        float filiArc = cover(abs(r - 0.860) - 0.0026) * cover(abs(s.angle) - arcSpan) * (1.0 - cover(nibD - 0.009));
        vec3 filiCol = mix(rhoCol * 0.82, accent * 1.05, hClean * 0.75);
        faceCol = mix(faceCol, filiCol, filiArc * 0.78 * edgeTaper);
    }

    lay(o, clamp(faceCol, 0.0, 1.0), bodyMask * appear);

    // --- 7. Twin Rhodium Collar Rings & Gold Ink Progress Arc (r = 0.400..0.434) ---
    float collarMask = cover(r - 0.434);
    vec3 colMetal = shade_rhodium(dialAng, rimLit, rhodium_col);
    float trackSlot = cover(abs(r - 0.417) - 0.0095);
    colMetal = mix(colMetal, resin_col * 0.48, trackSlot * 0.95);

    float pArc = progress_arc(p, 0.417, 0.011);
    vec3 goldProg = mix(accent, vec3(1.0, 0.92, 0.68), 0.30);
    colMetal = mix(colMetal, goldProg, pArc);
    lay(o, clamp(colMetal, 0.0, 1.0), collarMask * appear);

    // --- 8. Midnight Prussian-Black Finial Center Hub (r = 0.0..0.400) ---
    // Calm deep lacquer finial giving >16:1 contrast for text_center on both #000 and #fff desktops
    float hubMask = cover(r - 0.400);
    float domeGrad = (1.0 - sq(clamp(r / 0.400, 0.0, 1.0))) * 0.038;
    float domeSpec = exp(-sq(length(p - keyDir * 0.18) / 0.28)) * 0.042 * lacquer_gloss;
    vec3 hubCol = resin_col * (0.58 + domeGrad) + vec3(0.48, 0.68, 0.95) * domeSpec;
    // Delicate engraved rhodium inner fillet at r = 0.378 (clear of centre text)
    float innerFillet = cover(abs(r - 0.378) - 0.0026);
    hubCol = mix(hubCol, rhoCol * 0.72, innerFillet * 0.56);
    hubCol *= (1.0 - smoothstep(0.382, 0.400, r) * 0.28);
    lay(o, clamp(hubCol, 0.0, 1.0), hubMask * appear);

    // --- 9. Subtle Lustrous Gold-Sheen Breather-Hole & Progress Gleam ---
    vec3 addGlow = vec3(0.0);
    if (hClean > 0.002) {
        float sAmt = clamp(sheen_level, 0.0, 1.5);
        float nibGleam = exp(-sq(length(lp - vec2(0.0, 0.876)) / 0.044)) * hClean * sAmt;
        addGlow += accent * nibGleam * 0.34;
    }
    if (pArc > 0.001) {
        addGlow += accent * pArc * 0.24;
    }
    o.rgb += addGlow * appear * fadeOut;

    return o;
}
