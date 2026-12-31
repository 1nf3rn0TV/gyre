float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, (abs(v.x) + abs(v.y) < 0.0001) ? 1.0 : v.x);
}

// Heavyweight museum cotton rag paper backdrop matching [page]
vec3 ground(vec2 p) {
    float r = length(p);
    vec2 lamp = normalize(vec2(-0.58, 0.81));
    float key = dot(p, lamp) * 0.032;
    vec3 col = mix(cotton_col * 0.99, cotton_col * 0.92, smoothstep(0.15, 1.95, r)) + vec3(key);
    float fiber = (fbm(p * 14.0) - 0.5) * 0.016 * clamp(paper_grain, 0.0, 1.5);
    return clamp(col + vec3(fiber), 0.0, 1.0);
}

// Exact Euclidean SDF for a rounded letterpress ink bed centered on +y
float sdLetterpressSector(vec2 lp, float r0, float r1, float hw, float roundR) {
    float ir0 = r0 + roundR;
    float ir1 = max(r1 - roundR, ir0 + 0.001);
    float ihw = max(hw - roundR / max(0.5 * (r0 + r1), 0.25), 0.005);
    vec2 q = vec2(abs(lp.x), lp.y);
    float r = length(q);
    vec2 sc = vec2(sin(ihw), cos(ihw));
    float dRay = q.x * sc.y - q.y * sc.x;
    float d;
    if (dRay > 0.0) {
        float proj = clamp(dot(q, sc), ir0, ir1);
        d = length(q - sc * proj);
    } else {
        d = max(max(r - ir1, ir0 - r), dRay);
    }
    return d - roundR;
}

// Authentic 6-dot Braille bitmask for letters A..L (slices 0..11)
// Bits: 0=top-L, 1=mid-L, 2=bot-L, 3=top-R, 4=mid-R, 5=bot-R
int braillePattern(int idx) {
    if (idx == 0) { return 1; }   // A: 1
    if (idx == 1) { return 3; }   // B: 1,2
    if (idx == 2) { return 9; }   // C: 1,4
    if (idx == 3) { return 25; }  // D: 1,4,5
    if (idx == 4) { return 17; }  // E: 1,5
    if (idx == 5) { return 11; }  // F: 1,2,4
    if (idx == 6) { return 27; }  // G: 1,2,4,5
    if (idx == 7) { return 19; }  // H: 1,2,5
    if (idx == 8) { return 10; }  // I: 2,4
    if (idx == 9) { return 26; }  // J: 2,4,5
    if (idx == 10) { return 5; }  // K: 1,3
    return 7;                     // L: 1,2,3
}

// Sculpted hemispherical raised Braille cell height & analytic 2D gradient
// Oriented cleanly as 3 tangential dots x 2 radial rows in the outer tactile band (r = 0.815..0.875)
vec3 evalBrailleCell(vec2 lp, int sliceIdx, float dotR) {
    int mask = braillePattern(sliceIdx);
    float maxH = 0.0;
    vec2 grad = vec2(0.0);
    float spX = 0.029;
    float spY = 0.029;
    vec2 origin = vec2(0.0, 0.844);

    // 6-dot tactile Braille array cleanly tucked outside label_radius
    for (int k = 0; k < 6; k++) {
        // Test bit k using integer division/modulo (strict GLSL 4.50 safe)
        int shifted = mask;
        if (k == 1) { shifted = mask / 2; }
        else if (k == 2) { shifted = mask / 4; }
        else if (k == 3) { shifted = mask / 8; }
        else if (k == 4) { shifted = mask / 16; }
        else if (k == 5) { shifted = mask / 32; }
        if (shifted - (shifted / 2) * 2 == 0) {
            continue;
        }
        int colIdx = k - (k / 3) * 3;
        int rowIdx = k / 3;
        vec2 c = origin + vec2((float(colIdx) - 1.0) * spX, (0.5 - float(rowIdx)) * spY);
        vec2 d = lp - c;
        float dist2 = dot(d, d);
        float r2 = dotR * dotR;
        if (dist2 < r2) {
            // Smooth hemispherical dome profile with subtle soft paper shoulder
            float u = clamp(dist2 / max(r2, 0.00001), 0.0, 1.0);
            float h = sqrt(max(1.0 - u, 0.0));
            // Smooth out very base rim to avoid infinite gradient right at perimeter
            float soft = smoothstep(0.0, 0.22, 1.0 - u);
            float domeH = h * soft;
            if (domeH > maxH) {
                maxH = domeH;
                grad = -d / max(dotR * max(h, 0.24), 0.001) * soft;
            }
        }
    }
    return vec3(maxH, grad);
}

// Smooth blind-debossed letterpress U-groove profile (height + derivative)
vec2 debossGroove(float dist, float halfW) {
    float x = abs(dist) / max(halfW, 0.0001);
    if (x >= 2.2) {
        return vec2(0.0);
    }
    // Crisp pressed trough in center with delicate raised paper displacement shoulder outside
    float trough = -exp(-sq(x * 1.35));
    float shoulder = 0.22 * exp(-sq((x - 1.32) * 2.1));
    float dt = 2.0 * 1.35 * 1.35 * x * exp(-sq(x * 1.35));
    float ds = -0.22 * 2.0 * 2.1 * 2.1 * (x - 1.32) * exp(-sq((x - 1.32) * 2.1));
    float sgn = (dist >= 0.0) ? 1.0 : -1.0;
    return vec2(trough + shoulder, (dt + ds) * sgn / max(halfW, 0.0001));
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float appear = smoothstep(0.0, 0.14, open);
    float openBloom = mix(0.28, 1.0, clamp(open, 0.0, 1.14));
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);
    float t = time * speed;

    // Exact match to [wheel]: open_turn = 0.2618, twist = 0.0
    float turn = (1.0 - open) * 0.2618;
    Slice s = slice_at(p, turn);

    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float edgeTaper = smoothstep(0.0, 0.14, 1.0 - u);
    float heatMix = clamp(s.heat, 0.0, 1.0);

    vec2 q = p / max(openBloom, 0.08);
    float qr = length(q);
    float qa = safe_atan(q);
    vec2 qDir = q / max(qr, 0.0001);
    vec2 lp = vec2(qr * sin(s.angle), qr * cos(s.angle));

    // Symmetric divider coordinates (identical from both adjacent slices -> zero seam)
    float divAng = abs(s.angle) - halfW;
    vec2 dp = vec2(qr * sin(divAng), qr * cos(divAng));
    float divDist = qr * sin(divAng);

    // Single-source museum studio raking light (capped mouse offset + guarded normalize -> NaN-proof)
    vec2 driftRaw = vec2(-0.56 + 0.06 * sin(t * 0.45), 0.78 + 0.04 * cos(t * 0.35));
    vec2 driftBase = driftRaw / max(length(driftRaw), 0.0001);
    vec2 mCap = mouse / max(length(mouse), 1.0);
    vec2 lampXY = driftBase + mCap * (0.34 * clamp(mouse_on, 0.0, 1.0));
    vec2 lightDir2 = lampXY / max(length(lampXY), 0.0001);
    vec3 lightDir3 = normalize(vec3(lightDir2 * 0.78, 0.62));

    // Transform light direction into current slice's local frame for Braille shadow offset
    float ca = cos(s.angle);
    float sa = sin(s.angle);
    // Notice: q = R(center) * lp, so to shift lp along world lightDir2, rotate lightDir2 by slice frame
    // Using radial/tangential basis directly from qDir and tangent tDir (exact & sign-proof!):
    vec2 rHat = qDir;
    vec2 tHat = vec2(rHat.y, -rHat.x);
    // Local slice basis rotated by -s.angle from (tHat, rHat)
    vec2 sliceY = rHat * ca - tHat * sa;
    vec2 sliceX = rHat * sa + tHat * ca;
    vec2 lightLocal = vec2(dot(lightDir2, sliceX), dot(lightDir2, sliceY));

    // Heavyweight 600gsm cotton rag texture (continuous Cartesian, zero s.id seam!)
    float gScale = clamp(paper_grain, 0.0, 1.5);
    float cottonFbm = (fbm(q * 16.0) - 0.5) * 0.018 * gScale;
    float cottonFine = (noise(q * 64.0) - 0.5) * 0.013 * gScale;
    float cottonMicro = cottonFbm + cottonFine;

    // Tactile circular letterpress cotton coaster silhouette (r = 0.992)
    float discR = 0.992;
    float dDisc = qr - discR;

    vec4 o = vec4(0.0);

    // 1. Soft single-source gallery shadow cast by heavyweight cotton disc
    vec2 shP = q + lightDir2 * 0.026;
    float shLen = length(shP);
    float shD = max(shLen - discR, 0.0);
    float shCov = exp(-sq(shD / 0.068)) * (1.0 - smoothstep(0.96, 1.42, shLen));
    lay(o, mix(shadow_tint * 0.42, vec3(0.08, 0.09, 0.11), 0.55), shCov * 0.30 * fadeOut * appear);

    // Crisp quiet outer contact rim shadow so warm ivory cotton separates cleanly on #ffffff desktop
    float contactRim = cover(dDisc - 0.011) * (1.0 - cover(dDisc + 0.002));
    lay(o, shadow_tint * 0.58, contactRim * 0.42 * fadeOut * appear);

    // 2. Heavyweight Cotton Paper Body with Sculpted Debossed Rings, Grooves & Embossed Braille
    float discCov = cover(dDisc);
    if (discCov > 0.001) {
        // Accumulate 2D surface height gradient in world coordinates for unified single-source lighting!
        vec2 worldGrad = vec2(0.0);
        float ao = 1.0;

        // a) Pillowed heavyweight cotton outer bevel (r = 0.945..0.992)
        float bevelT = smoothstep(0.940, 0.992, qr);
        worldGrad += -qDir * (bevelT * 0.85 * emboss_depth);

        // b) Blind-debossed concentric rings (r = 0.415 around hub, r = 0.916 outer border)
        vec2 grInner = debossGroove(qr - 0.415, 0.011);
        vec2 grOuter = debossGroove(qr - 0.916, 0.012);
        float ringSlope = (grInner.y + grOuter.y) * 0.010 * emboss_depth;
        worldGrad += qDir * ringSlope;
        ao *= 1.0 + clamp(grInner.x + grOuter.x, -1.0, 0.2) * 0.10 * emboss_depth;

        // c) Blind-debossed radial divider grooves (symmetric at dividers -> ZERO seam!)
        float grooveSpan = smoothstep(0.428, 0.448, qr) * (1.0 - smoothstep(0.888, 0.906, qr));
        vec2 grDiv = debossGroove(divDist, 0.010);
        // Divider normal points along tHat * sign(s.angle)
        float sideSgn = (s.angle >= 0.0) ? 1.0 : -1.0;
        worldGrad += (tHat * sideSgn) * (grDiv.y * 0.0085 * grooveSpan * emboss_depth);
        ao *= 1.0 + clamp(grDiv.x, -1.0, 0.2) * 0.08 * grooveSpan * emboss_depth;

        // d) Sculpted hemispherical raised Braille dots & delicate single-source cast shadows
        float dotCastShadow = 0.0;
        float dotHeight = 0.0;
        if (braille_dots) {
            float dotR = 0.0115;
            // Only evaluate inside the tactile outer band where Braille cells reside
            if (qr > 0.78 && qr < 0.91 && abs(lp.x) < 0.09 && lp.y > 0.77) {
                int sIdx = int(mod(floor(s.id + 0.5), 12.0));
                vec3 bHere = evalBrailleCell(lp, sIdx, dotR);
                dotHeight = bHere.x;
                // Convert local Braille gradient to world gradient via exact (sliceX, sliceY) basis
                worldGrad += (sliceX * bHere.y + sliceY * bHere.z) * (0.72 * emboss_depth);

                // Two crisp analytic raking-light shadow taps cast opposite lightLocal
                vec3 bSh1 = evalBrailleCell(lp + lightLocal * 0.0085, sIdx, dotR);
                vec3 bSh2 = evalBrailleCell(lp + lightLocal * 0.0175, sIdx, dotR);
                float rawSh = max(bSh1.x * 0.85, bSh2.x * 0.52);
                // Shadow appears only on the flat paper beside the raised hemisphere
                dotCastShadow = clamp(rawSh * (1.0 - smoothstep(0.05, 0.35, dotHeight)), 0.0, 1.0);
            }

            // Plus delicate tactile cardinal blind-embossed rim dots at r = 0.954 (continuous 4*qa, zero seam!)
            float cardPhase = mod((qa + turn) * 4.0 / TAU + 0.5, 1.0) - 0.5;
            vec2 cardD = vec2(cardPhase * (TAU / 4.0) * 0.954, qr - 0.954);
            float cardR2 = 0.011 * 0.011;
            float cd2 = dot(cardD, cardD);
            if (cd2 < cardR2) {
                float cu = clamp(cd2 / cardR2, 0.0, 1.0);
                float ch = sqrt(max(1.0 - cu, 0.0)) * smoothstep(0.0, 0.22, 1.0 - cu);
                vec2 cGrad = -cardD / max(0.011 * max(ch, 0.24), 0.001) * 0.65 * emboss_depth;
                worldGrad += (tHat * (-cGrad.x) + qDir * cGrad.y);
            }
        }

        // e) Clean inset Indigo Letterpress highlight bed on picked sector (ZERO seam!)
        float indigoMask = 0.0;
        if (heatMix > 0.001) {
            float insetAng = min(0.044, halfW * 0.13);
            float dInk = sdLetterpressSector(lp, 0.448, 0.890, max(halfW - insetAng, 0.04), 0.022);
            indigoMask = cover(dInk) * heatMix;
            // Subtle letterpress bite depression at the perimeter of the inked plate
            float biteSlope = exp(-sq(dInk / 0.009)) * heatMix * 0.18 * emboss_depth;
            float biteDir = smoothstep(0.60, 0.72, qr) * 2.0 - 1.0;
            worldGrad += qDir * biteSlope * biteDir * edgeTaper;
        }

        // Compute studio 3D surface normal & single-source matte cotton lighting
        vec3 nrm = normalize(vec3(-worldGrad.x, -worldGrad.y, 1.0));
        float ndl = dot(nrm, lightDir3);
        float baseNdl = lightDir3.z;
        // Subtle raking-light differential shading (preserves clean cotton brightness while sculpting relief)
        float reliefDiff = (ndl - baseNdl) * 0.42;

        // Soft matte paper albedo transitioning cleanly to deep Letterpress Indigo on picked slice
        vec3 basePaper = cotton_col + vec3(cottonMicro);
        // Subtle warm recessed tint on central plateau (calm bed for text_center)
        float centerRecess = cover(qr - 0.408);
        basePaper = mix(basePaper, cotton_col * 0.968 + vec3(cottonMicro * 0.8), centerRecess);

        // Deep refined Letterpress Indigo (>10:1 contrast with #f7f4ec text_picked!)
        vec3 indigoInk = accent * (0.94 + 0.10 * cottonFine * 8.0);
        vec3 albedo = mix(basePaper, indigoInk, indigoMask);

        // Apply crisp single-source studio relief light & ambient occlusion
        vec3 litHighlight = mix(vec3(1.0, 0.995, 0.985), vec3(0.76, 0.84, 0.96), indigoMask * 0.75);
        vec3 litShadow = mix(shadow_tint, accent * 0.32, indigoMask);

        vec3 col = albedo * ao;
        col = mix(col, litHighlight, clamp(reliefDiff, 0.0, 0.45));
        col = mix(col, litShadow, clamp(-reliefDiff * 1.15, 0.0, 0.48));

        // Delicate single-source raking cast shadow beside each raised Braille hemisphere
        col = mix(col, litShadow * 0.86, dotCastShadow * 0.42 * emboss_depth);

        // Crisp subtle catchlight crowning the top of each raised Braille hemisphere
        if (dotHeight > 0.01) {
            float crown = smoothstep(0.35, 0.95, dotHeight) * clamp(ndl, 0.0, 1.0);
            col = mix(col, mix(vec3(1.0), vec3(0.84, 0.90, 0.98), indigoMask * 0.6), crown * 0.24 * emboss_depth);
        }

        // Ultra-clean cotton edge rim light
        float rimCatch = (1.0 - smoothstep(0.002, 0.010 + px, abs(dDisc))) * max(dot(qDir, lightDir2), 0.0);
        col += vec3(0.055) * rimCatch;

        lay(o, clamp(col, 0.0, 1.0), discCov * appear);
    }

    // 3. Integrated Indigo Letterpress Progress Arc nestled inside the debossed inner ring
    float prog = progress_arc(p, 0.415 * openBloom, 0.015 * openBloom);
    if (prog > 0.001) {
        lay(o, mix(accent, vec3(0.35, 0.52, 0.82), 0.14), prog * appear);
    }

    return o;
}
