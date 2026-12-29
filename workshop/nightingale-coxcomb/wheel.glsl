float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, (abs(v.x) + abs(v.y) < 0.0001) ? 1.0 : v.x);
}

// Editorial dark slate-ink archival paper backdrop matching [page]
vec3 ground(vec2 p) {
    float r = length(p);
    vec3 col = mix(slate_paper * 1.05, slate_paper * 0.68, smoothstep(0.15, 1.95, r));
    // Whisper-subtle polar editorial coordinate circles
    float ring = 1.0 - smoothstep(0.003, 0.010, abs(fract(r * 2.2) - 0.5) / 2.2);
    col += vec3(0.12, 0.16, 0.22) * ring * 0.14 * (1.0 - smoothstep(0.3, 1.8, r));
    float tooth = (noise(p * 44.0) - 0.5) * 0.012;
    return clamp(col + vec3(tooth), 0.0, 1.0);
}

// Exact Euclidean SDF for a rounded Coxcomb polar-area wedge centered on +y
float sdPolarWedge(vec2 lp, float r0, float r1, float hw, float roundR) {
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

// Refined statistical baseline profile giving each slice authentic rose-chart variation
// while keeping label_radius (0.655) generously inside every wedge
float coxcombBaseRadius(float idx, float total) {
    float ph = idx / max(total, 1.0);
    float wave = 0.5 + 0.5 * sin(ph * TAU * 2.0 + 0.75) * cos(ph * TAU + 0.35);
    return 0.835 + 0.088 * wave;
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

    // Exact match to [wheel]: open_turn = 0.3491, twist = 0.0
    float turn = (1.0 - open) * 0.3491;
    Slice s = slice_at(p, turn);

    vec2 q = p / max(openBloom, 0.08);
    float qr = length(q);
    float qa = safe_atan(q);

    // Continuous wheel angle for exact multi-wedge SDF rendering (zero divider seam!)
    float wheelAng = s.angle + s.id * s.width;
    float paperTooth = (noise(q * 50.0) - 0.5) * 0.011;
    float subtleWash = (fbm(q * 2.2 + vec2(0.8, -0.5)) - 0.5) * 0.025;

    // Crisp editorial slate colors
    vec3 ringInk = vec3(0.32, 0.40, 0.50);
    vec3 tickInk = vec3(0.46, 0.55, 0.66);

    // Gather max heat for subtle hub coordination
    float anyHeat = 0.0;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        anyHeat = max(anyHeat, clamp(heat(float(i)), 0.0, 1.0));
    }

    vec4 o = vec4(0.0);

    // 1. Clean studio shadow beneath dark slate chart disc (reads on both #000 and #fff desktops)
    vec2 shWorld = vec2(0.016, -0.026);
    vec2 shP = q - shWorld;
    float shLen = length(shP);
    float shCov = exp(-sq(max(shLen - 1.055, 0.0) / 0.078)) * (1.0 - smoothstep(1.00, 1.46, shLen));
    lay(o, vec3(0.02, 0.03, 0.05), shCov * 0.34 * fadeOut * appear);

    // 2. Dark Slate-Ink Archival Chart Disc (r = 0.0..1.055)
    float discR = 1.055;
    float dDisc = qr - discR;
    float discCov = cover(dDisc);
    if (discCov > 0.001) {
        vec3 baseSlate = mix(slate_paper * 1.12, slate_paper * 0.84, smoothstep(0.25, 1.06, qr));
        baseSlate += vec3(paperTooth + subtleWash);

        // Crisp outer editorial hairline frame
        float outerBorder = 1.0 - smoothstep(0.0022, 0.0046 + px, abs(qr - 1.042));
        baseSlate = mix(baseSlate, tickInk, outerBorder * 0.55);

        // Razor-clean statistical coordinate ticks around outer chart collar (r = 0.995..1.032)
        float rotA = qa + turn;
        float minorPhase = fract(rotA * 60.0 / TAU + 0.5) - 0.5;
        float minorDist = abs(minorPhase) * (TAU / 60.0) * qr;
        float minorTick = (1.0 - smoothstep(0.0016, 0.0034 + px, minorDist))
            * smoothstep(1.002, 1.006, qr) * (1.0 - smoothstep(1.022, 1.026, qr));

        float majorPhase = fract(rotA * 12.0 / TAU + 0.5) - 0.5;
        float majorDist = abs(majorPhase) * (TAU / 12.0) * qr;
        float majorTick = (1.0 - smoothstep(0.0022, 0.0044 + px, majorDist))
            * smoothstep(0.992, 0.996, qr) * (1.0 - smoothstep(1.032, 1.036, qr));

        baseSlate = mix(baseSlate, tickInk, minorTick * 0.34 + majorTick * 0.62);

        // Delicate concentric radial statistical scale rings beneath wedges
        if (scale_rings) {
            float sr1 = 1.0 - smoothstep(0.0016, 0.0034 + px, abs(qr - 0.55));
            float sr2 = 1.0 - smoothstep(0.0016, 0.0034 + px, abs(qr - 0.70));
            float sr3 = 1.0 - smoothstep(0.0016, 0.0034 + px, abs(qr - 0.85));
            float sr4 = 1.0 - smoothstep(0.0016, 0.0034 + px, abs(qr - 0.985));
            float allRings = clamp(sr1 + sr2 + sr3 + sr4, 0.0, 1.0);
            baseSlate = mix(baseSlate, ringInk, allRings * 0.42);
        }

        // Subtle radial axis hairlines aligned symmetrically with slice dividers
        float divAng = abs(s.angle) - 0.5 * s.width;
        float divDist = abs(qr * sin(divAng));
        float axisLine = (1.0 - smoothstep(0.0016, 0.0032 + px, divDist))
            * smoothstep(0.42, 0.43, qr) * (1.0 - smoothstep(0.985, 0.992, qr));
        baseSlate = mix(baseSlate, ringInk, axisLine * 0.38);

        lay(o, clamp(baseSlate, 0.0, 1.0), discCov * appear);
    }

    // 3. Coxcomb Polar Data Wedges (exact analytic multi-wedge loop -> ZERO divider seam!)
    float gapAng = min(0.022, 0.055 * s.width);
    float wedgeHW = max(0.5 * s.width - gapAng, 0.03);
    float rInner = 0.432;
    vec2 rHat = q / max(qr, 0.0001);
    vec2 tHat = vec2(rHat.y, -rHat.x);

    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float fi = float(i);
        float hi = clamp(heat(fi), 0.0, 1.0);
        float angI = wheelAng - fi * s.width;
        float ca = cos(angI);
        float sa = sin(angI);
        vec2 lpI = vec2(qr * sa, qr * ca);

        // Skip distant slices cleanly (exact wrapped half-angle margin with full shadow headroom)
        float wrapA = abs(mod(angI + 3.14159265, TAU) - 3.14159265);
        if (wrapA > wedgeHW + 0.22) {
            continue;
        }

        // Authentic Coxcomb outer radius + live smooth radial rise when hovered
        float rBase = coxcombBaseRadius(fi, count);
        float rOut = rBase + hi * 0.135 * rise_scale;
        float dWedge = sdPolarWedge(lpI, rInner, rOut, wedgeHW, 0.012);

        // Crisp subtle unified-direction drop shadow cast by rising picked wedge onto slate chart
        if (hi > 0.001) {
            vec2 wedgeY = rHat * ca - tHat * sa;
            vec2 wedgeX = tHat * ca + rHat * sa;
            vec2 shLocal = vec2(dot(shWorld, wedgeX), dot(shWorld, wedgeY)) * 0.85;
            float dWsh = sdPolarWedge(lpI - shLocal, rInner, rOut, wedgeHW, 0.012);
            float wShCov = (1.0 - smoothstep(-0.004, 0.034, dWsh)) * hi * 0.32;
            lay(o, vec3(0.02, 0.03, 0.05), wShCov * fadeOut * appear);
        }

        float wCov = cover(dWedge);
        if (wCov > 0.001) {
            // Calm editorial unpicked wedge: deep slate-teal cadence (>10:1 contrast with white text!)
            float seriesTone = 0.5 + 0.5 * cos(fi * 1.9 + 0.4);
            vec3 unpickedCol = mix(slate_paper * 1.48, series_teal * 0.56, 0.32 + 0.24 * seriesTone);

            // Nightingale inner statistical stratum petal (r = 0.432..0.525, cleanly below label!)
            float innerStratum = 1.0 - smoothstep(0.515, 0.528, qr);
            vec3 stratumCol = mix(unpickedCol, series_teal * 0.85, 0.45);
            unpickedCol = mix(unpickedCol, stratumCol, innerStratum);

            // Subtle radial statistical gradient keeping label_radius serene and crisp
            float radGrad = smoothstep(rInner, rOut, qr);
            unpickedCol *= 0.94 + 0.12 * radGrad;

            // Picked Coxcomb wedge: warm editorial ochre-gold (>8.8:1 contrast with #10161f text_picked!)
            vec3 pickedCol = mix(accent * 0.94, accent * 1.06, radGrad);
            // Delicate inner stratum rule on picked wedge (below label bed)
            pickedCol = mix(pickedCol, mix(accent, vec3(1.0), 0.26), innerStratum * 0.35);

            vec3 wCol = mix(unpickedCol, pickedCol, hi);
            wCol += vec3(paperTooth * 0.7);

            // Crisp luminous outer-arc data cap hairline (signature rose-chart precision!)
            float arcCap = (1.0 - smoothstep(0.0020, 0.0048 + px, abs(qr - (rOut - 0.006))))
                * (1.0 - smoothstep(wedgeHW - 0.024, wedgeHW - 0.012, wrapA));
            vec3 capCol = mix(mix(series_teal, vec3(0.75, 0.88, 0.96), 0.55), vec3(1.0, 0.97, 0.90), hi);
            wCol = mix(wCol, capCol, arcCap * (0.68 + 0.30 * hi));

            // Razor-thin radial side edge hairline
            float edgeHair = 1.0 - smoothstep(0.0012, 0.0034 + px, abs(dWedge));
            wCol = mix(wCol, mix(tickInk, vec3(1.0, 0.96, 0.88), hi), edgeHair * 0.32);

            // Faint scale-ring overprint across wedges for true editorial data-viz polish
            if (scale_rings) {
                float overR1 = 1.0 - smoothstep(0.0014, 0.0030 + px, abs(qr - 0.70));
                float overR2 = 1.0 - smoothstep(0.0014, 0.0030 + px, abs(qr - 0.85));
                vec3 overCol = mix(tickInk, slate_paper, hi);
                wCol = mix(wCol, overCol, clamp(overR1 + overR2, 0.0, 1.0) * (0.14 + 0.08 * hi));
            }

            lay(o, clamp(wCol, 0.0, 1.0), wCov * appear);
        }

        // Subtle warm statistical beacon dot at the outer peak of the active rising wedge
        if (hi > 0.001) {
            float dotR = rOut + 0.024;
            float dBeacon = length(lpI - vec2(0.0, dotR));
            float beaconCov = (1.0 - smoothstep(0.007, 0.012 + px, dBeacon)) * hi;
            float pulse = 0.85 + 0.15 * sin(t * 2.4);
            lay(o, mix(accent, vec3(1.0), 0.35), beaconCov * appear);
            o.rgb += accent * exp(-sq(dBeacon / 0.032)) * 0.24 * hi * pulse * fadeOut * appear;
        }
    }

    // 4. Central Editorial Legend Hub (r = 0.0..0.414, >15.5:1 contrast for text_center)
    float dHub = qr - 0.414;
    float hubCov = cover(dHub);
    if (hubCov > 0.001) {
        vec3 hubCol = slate_paper * 0.84 + vec3(paperTooth * 0.5);
        hubCol += accent * anyHeat * 0.025;
        float rimOut = 1.0 - smoothstep(0.0018, 0.0040 + px, abs(qr - 0.410));
        float rimIn = 1.0 - smoothstep(0.0014, 0.0032 + px, abs(qr - 0.398));
        hubCol = mix(hubCol, tickInk, rimOut * 0.72 + rimIn * 0.24);
        lay(o, clamp(hubCol, 0.0, 1.0), hubCov * appear);
    }

    // 5. Integrated Statistical Progress Arc hugging the central legend collar
    float prog = progress_arc(p, 0.419 * openBloom, 0.014 * openBloom);
    if (prog > 0.001) {
        lay(o, mix(accent, vec3(1.0, 0.96, 0.88), 0.18), prog * appear);
    }

    return o;
}
