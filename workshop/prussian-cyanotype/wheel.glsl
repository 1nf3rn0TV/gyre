float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, (abs(v.x) + abs(v.y) < 0.0001) ? 1.0 : v.x);
}

// Prussian-blue cyanotype blueprint sheet backdrop matching [page]
vec3 ground(vec2 p) {
    float r = length(p);
    float wash = fbm(p * 1.85 + vec2(1.7, -0.9));
    vec3 col = mix(prussian * 0.94, prussian * 0.68, smoothstep(0.15, 1.95, r));
    col *= 0.92 + 0.16 * wash;
    // Whisper-fine architectural millimeter blueprint grid
    vec2 gMajor = abs(fract(p * 3.0 + 0.5) - 0.5);
    vec2 gMinor = abs(fract(p * 15.0 + 0.5) - 0.5);
    float lineMaj = 1.0 - smoothstep(0.004, 0.011, min(gMajor.x, gMajor.y));
    float lineMin = 1.0 - smoothstep(0.014, 0.032, min(gMinor.x, gMinor.y));
    col = mix(col, chalk, (lineMaj * 0.08 + lineMin * 0.03) * clamp(grid_alpha, 0.0, 1.5));
    return clamp(col, 0.0, 1.0);
}

// Exact Euclidean SDF for an annular drafting sector centered on +y
float sdDraftSector(vec2 lp, float r0, float r1, float hw, float roundR) {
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

// Crisp architectural drafting arrowhead pointing in +x direction with tip at (0,0)
float sdArrowhead(vec2 p, float len, float halfH) {
    vec2 q = vec2(-p.x, abs(p.y));
    float dBack = q.x - len;
    float dTip = -q.x;
    // Side slope from (0,0) to (len, halfH)
    vec2 n = normalize(vec2(-halfH, len));
    float dSide = dot(q, n);
    return max(max(dBack, dTip), dSide);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float appear = smoothstep(0.0, 0.14, open);
    float openBloom = mix(0.26, 1.0, clamp(open, 0.0, 1.14));
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);
    float t = time * speed;

    // Exact match to [wheel]: open_turn = 0.5236, twist = 0.0
    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(p, turn);

    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float edgeTaper = smoothstep(0.0, 0.14, 1.0 - u);
    float heatMix = clamp(s.heat, 0.0, 1.0);

    vec2 q = p / max(openBloom, 0.08);
    float qr = length(q);
    float qa = safe_atan(q);
    vec2 lp = vec2(qr * sin(s.angle), qr * cos(s.angle));

    // Symmetric divider coordinates (identical from both adjacent slices -> zero seam)
    float divAng = abs(s.angle) - halfW;
    vec2 dp = vec2(qr * sin(divAng), qr * cos(divAng));

    // Check ambient active pick across all slices
    float anyHeat = 0.0;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        anyHeat = max(anyHeat, clamp(heat(float(i)), 0.0, 1.0));
    }

    // Subtle organic ferric-cyanide chemical exposure wash (continuous Cartesian, zero s.id seam)
    float chemWash = fbm(q * 2.4 + vec2(-0.6, 1.1));
    float paperGrain = (noise(q * 52.0) - 0.5) * 0.015;

    // Silhouette: Precision circular cyanotype drafting sheet with architectural cardinal tab notches
    float sheetR = 1.048;
    // Four subtle clean compass registration tabs at 0/90/180/270 deg (continuous 4*qa, zero seam!)
    float cardWave = cos((qa + turn) * 4.0);
    float tabBump = 0.022 * smoothstep(0.92, 0.995, cardWave);
    float dSheet = qr - (sheetR + tabBump);

    vec4 o = vec4(0.0);

    // 1. Crisp architectural plate drop shadow (clean separation on both #000 and #fff desktops)
    vec2 shP = q - vec2(0.016, -0.026);
    float shLen = length(shP);
    float shD = max(shLen - (sheetR + 0.005), 0.0);
    float shCov = exp(-sq(shD / 0.070)) * (1.0 - smoothstep(1.00, 1.42, shLen));
    lay(o, vec3(0.01, 0.05, 0.11), shCov * 0.34 * fadeOut * appear);

    // 2. Deep Prussian-blue cyanotype paper body
    float sheetCov = cover(dSheet);
    if (sheetCov > 0.001) {
        vec3 baseBlue = prussian * (0.86 + 0.22 * chemWash);
        // Subtle darker cyanotype exposure vignette toward outer perimeter
        baseBlue = mix(baseBlue * 1.08, baseBlue * 0.80, smoothstep(0.35, 1.06, qr));
        baseBlue += vec3(paperGrain);

        // Ultra-clean architectural blueprint grid (whisper-quiet over label bed)
        if (grid_alpha > 0.001) {
            vec2 gMaj = abs(fract(q * 4.0 + 0.5) - 0.5);
            vec2 gMin = abs(fract(q * 20.0 + 0.5) - 0.5);
            float lMaj = 1.0 - smoothstep(0.004, 0.010 + px * 2.0, min(gMaj.x, gMaj.y));
            float lMin = 1.0 - smoothstep(0.014, 0.032 + px * 4.0, min(gMin.x, gMin.y));
            float gridMask = smoothstep(0.41, 0.44, qr) * (1.0 - smoothstep(0.99, 1.01, qr));
            baseBlue = mix(baseBlue, chalk, (lMaj * 0.10 + lMin * 0.038) * grid_alpha * gridMask);
        }

        // Crisp double technical border framing the circular blueprint plate
        float borderOut = 1.0 - smoothstep(0.0022, 0.0048 + px, abs(qr - 1.028));
        float borderIn = 1.0 - smoothstep(0.0016, 0.0036 + px, abs(qr - 1.006));
        baseBlue = mix(baseBlue, chalk, borderOut * 0.72 + borderIn * 0.36);

        // Subtle cyanotype paper outer rim edge highlight (reads cleanly on #000 desktop)
        float edgeLip = 1.0 - smoothstep(0.001, 0.006 + px, abs(dSheet));
        baseBlue = mix(baseBlue, mix(chalk, accent, 0.45), edgeLip * 0.42);

        // Fine polar degree graduation ticks tucked inside the double technical border
        float rotA = qa + turn;
        float degPhase = fract(rotA * 72.0 / TAU + 0.5) - 0.5;
        float degDist = abs(degPhase) * (TAU / 72.0) * qr;
        float degTick = (1.0 - smoothstep(0.0016, 0.0034 + px, degDist))
            * smoothstep(1.006, 1.010, qr) * (1.0 - smoothstep(1.024, 1.028, qr));
        baseBlue = mix(baseBlue, chalk, degTick * 0.45);

        // Clean drafting compass construction arcs (continuous geometry, zero s.id seam!)
        if (compass_arcs) {
            float c1 = abs(length(q - vec2(0.32, 0.22)) - 0.68);
            float c2 = abs(length(q - vec2(-0.28, -0.24)) - 0.72);
            float c3 = abs(qr - 0.875);
            // Delicate dashed compass stroke pattern along continuous angle
            float dash = smoothstep(0.35, 0.55, sin(qa * 48.0 + qr * 16.0));
            float arc1 = (1.0 - smoothstep(0.0016, 0.0034 + px, c1)) * (0.45 + 0.55 * dash);
            float arc2 = (1.0 - smoothstep(0.0016, 0.0034 + px, c2)) * (0.45 + 0.55 * dash);
            float arc3 = 1.0 - smoothstep(0.0016, 0.0034 + px, c3);
            float fieldMask = smoothstep(0.42, 0.44, qr) * (1.0 - smoothstep(0.985, 1.00, qr));
            baseBlue = mix(baseBlue, chalk, clamp(arc1 * 0.16 + arc2 * 0.14 + arc3 * 0.26, 0.0, 0.45) * fieldMask);
        }

        lay(o, clamp(baseBlue, 0.0, 1.0), sheetCov * appear);
    }

    // 3. Picked Drafting Sector: Crisp Luminous Chalk-White / Cyan Architectural Plate
    if (heatMix > 0.001) {
        float insetAng = min(0.042, halfW * 0.12);
        float dPick = sdDraftSector(lp, 0.452, 0.872, max(halfW - insetAng, 0.04), 0.014);
        float pickCov = cover(dPick) * heatMix;
        if (pickCov > 0.001) {
            // High-luminance calm chalk-cyan drafting fill (>12:1 contrast with #072038 text_picked!)
            vec3 pickFill = mix(chalk, mix(accent, vec3(1.0), 0.52), 0.34);
            pickFill += vec3(paperGrain * 0.6);
            // Crisp architectural framing outline and outer-margin 45-degree technical hatching
            float outerRimHatch = smoothstep(0.822, 0.832, qr) * (1.0 - smoothstep(0.864, 0.872, qr));
            float hatchWave = 1.0 - smoothstep(0.005, 0.014 + px, abs(fract((lp.x + lp.y) * 26.0) - 0.5) / 26.0);
            pickFill = mix(pickFill, prussian, hatchWave * outerRimHatch * 0.28);
            // Razor-thin double technical inner frame inside picked sector
            float frameLine = 1.0 - smoothstep(0.0016, 0.0036 + px, abs(dPick + 0.014));
            pickFill = mix(pickFill, prussian, frameLine * 0.34);
            lay(o, clamp(pickFill, 0.0, 1.0), pickCov * appear);
        }
        // Subtle cyan architectural drafting glow along the outer edge of the active sector
        float edgeGlow = exp(-sq(max(dPick, 0.0) / 0.028)) * heatMix * edgeTaper;
        o.rgb += accent * edgeGlow * 0.22 * fadeOut * appear;
    }

    // 4. Razor-Thin White Architectural Witness Lines, Dimension Arcs & Arrowheads
    // Radial witness divider hairlines (symmetric at dividers -> ZERO seam)
    float witBand = smoothstep(0.425, 0.435, qr) * (1.0 - smoothstep(0.978, 0.986, qr));
    float witLine = (1.0 - smoothstep(0.0016, 0.0034 + px, abs(dp.x))) * witBand;
    lay(o, chalk, witLine * 0.54 * appear);

    // Minimal survey crosshairs neatly positioned at divider intersections (r = 0.455 and r = 0.875)
    vec2 chIn = abs(dp - vec2(0.0, 0.455));
    float crossIn = max(
        (1.0 - smoothstep(0.0016, 0.0034 + px, chIn.x)) * (1.0 - smoothstep(0.015, 0.019, chIn.y)),
        (1.0 - smoothstep(0.0016, 0.0034 + px, chIn.y)) * (1.0 - smoothstep(0.015, 0.019, chIn.x))
    );
    vec2 chOut = abs(dp - vec2(0.0, 0.875));
    float crossOut = max(
        (1.0 - smoothstep(0.0016, 0.0034 + px, chOut.x)) * (1.0 - smoothstep(0.018, 0.022, chOut.y)),
        (1.0 - smoothstep(0.0016, 0.0034 + px, chOut.y)) * (1.0 - smoothstep(0.018, 0.022, chOut.x))
    );
    lay(o, chalk, clamp(crossIn + crossOut, 0.0, 1.0) * 0.78 * appear);

    // Concentric dimension arc at r = 0.942 with precision double-ended arrowheads pointing to dividers
    float dimR = 0.942;
    float arrowMargin = min(0.024 / dimR, halfW * 0.16);
    float arcSpan = 1.0 - smoothstep(halfW - arrowMargin - 0.015, halfW - arrowMargin, abs(s.angle));
    // Clean break in the very middle of the dimension line for editorial blueprint poise
    float midBreak = smoothstep(0.022, 0.036, abs(s.angle) * dimR);
    float dimArc = (1.0 - smoothstep(0.0016, 0.0034 + px, abs(qr - dimR))) * arcSpan * midBreak;

    // Arrowheads at both ends of each slice's dimension arc (symmetric in |s.angle|!)
    float tipAng = halfW - 0.012 / dimR;
    vec2 tipP = vec2((abs(s.angle) - tipAng) * dimR, qr - dimR);
    float dArrow = sdArrowhead(tipP, 0.034, 0.0095);
    float arrowCov = cover(dArrow) * step(0.0, halfW - 0.045);

    // Tiny centered architectural tick diamond at the midpoint of each slice's dimension arc
    vec2 midP = abs(vec2(s.angle * dimR, qr - dimR));
    float dMidTick = (midP.x + midP.y) - 0.010;
    float midTickCov = cover(dMidTick);

    float dimMask = clamp(dimArc * 0.68 + arrowCov * 0.92 + midTickCov * 0.75, 0.0, 1.0);
    vec3 dimCol = mix(chalk, accent, heatMix * edgeTaper * 0.75);
    lay(o, dimCol, dimMask * (0.68 + 0.32 * heatMix * edgeTaper) * appear);

    // Subtle animated drafting reticle pulse along the active slice's dimension arc
    if (heatMix > 0.001) {
        float sweep = sin(t * 2.2) * (halfW * 0.72);
        float dPulse = length(vec2((s.angle - sweep) * dimR, qr - dimR));
        float pulseGlow = exp(-sq(dPulse / 0.026)) * heatMix * edgeTaper;
        o.rgb += accent * pulseGlow * 0.42 * fadeOut * appear;
    }

    // 5. Central Architectural Title-Block Reticle (r = 0.0..0.42, >14:1 contrast for text_center)
    float dHub = qr - 0.422;
    float hubCov = cover(dHub);
    if (hubCov > 0.001) {
        vec3 hubCol = prussian * (0.72 + 0.14 * chemWash) + vec3(paperGrain * 0.6);
        // Subtle radial focus tint when any sector is hovered
        hubCol += accent * anyHeat * 0.04;
        // Double precision technical compass ring framing the central title block (outside 0.0..0.40)
        float ring1 = 1.0 - smoothstep(0.0020, 0.0044 + px, abs(qr - 0.418));
        float ring2 = 1.0 - smoothstep(0.0016, 0.0034 + px, abs(qr - 0.400));
        hubCol = mix(hubCol, chalk, ring1 * 0.80 + ring2 * 0.44);
        // Four tiny peripheral crosshair ticks at hub rim (leaving r = 0..0.37 completely calm!)
        float hubCross = (1.0 - smoothstep(0.0016, 0.0034 + px, min(abs(q.x), abs(q.y))))
            * smoothstep(0.372, 0.378, qr) * (1.0 - smoothstep(0.398, 0.402, qr));
        hubCol = mix(hubCol, chalk, hubCross * 0.56);
        lay(o, clamp(hubCol, 0.0, 1.0), hubCov * appear);
    }

    // 6. Integrated Luminous Cyan Blueprint Progress Arc between double hub rings
    float prog = progress_arc(p, 0.409 * openBloom, 0.014 * openBloom);
    if (prog > 0.001) {
        lay(o, mix(accent, chalk, 0.22), prog * appear);
        o.rgb += accent * prog * 0.22 * appear;
    }

    return o;
}
