float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 0.0001) ? 1.0 : x);
}

// Architectural matte-black kitchen countertop ground for preview page.
vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.039, 0.047, 0.059);
    float sweep = exp(-sq((p.x * 0.62 - p.y * 0.78 + 0.35) / 0.55)) * 0.026;
    float vig = smoothstep(0.40, 1.75, r) * 0.018;
    return clamp(base + vec3(sweep * 0.90, sweep * 0.96, sweep * 1.05) - vig, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    float appear = smoothstep(0.0, 0.14, open);
    if (r > 1.68 || appear <= 0.0001) {
        return vec4(0.0);
    }

    vec4 o = vec4(0.0);
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);

    vec2 keyDir = normalize(vec2(-0.55, 0.84));
    if (mouse_on > 0.001) {
        vec2 mDir = normalize(mouse + vec2(-0.001, 0.001));
        keyDir = normalize(mix(keyDir, mDir, 0.24 * clamp(mouse_on, 0.0, 1.0)));
    }

    float turn = (1.0 - open) * 0.2094;
    Slice s = slice_at(p, turn);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float edgeTaper = smoothstep(0.0, 0.16, 1.0 - u);
    float h = clamp(s.heat, 0.0, 1.0);
    float hClean = h * edgeTaper;

    float worldAng = safe_atan(p.x, p.y);
    float dialAng = worldAng - turn;
    vec2 radialDir = p / max(r, 0.0001);
    float rimLit = 0.5 + 0.5 * dot(radialDir, keyDir);

    float divDist = r * sin(max(halfW - abs(s.angle), 0.0));
    vec2 lp = vec2(r * sin(s.angle), r * cos(s.angle));

    // --- 1. Architectural Flush-Mount Shadow (grounds black glass on #ffffff desktops) ---
    float shR = length(p - vec2(0.014, -0.024));
    float softSh = (1.0 - smoothstep(0.97, 1.24, shR)) * 0.34;
    float tightSh = (1.0 - smoothstep(1.018, 1.066, r)) * 0.36;
    lay(o, vec3(0.01, 0.014, 0.02), max(softSh, tightSh) * fadeOut * appear);

    // --- 2. Precision Brushed-Steel Flush-Mount Bevel Frame (r = 1.008..1.032) ---
    // Guarantees razor-sharp outer silhouette contrast on #000000 desktops
    float outerMask = cover(r - 1.032);
    float steelSpec = pow(max(0.5 + 0.5 * cos(2.0 * (dialAng + 0.60)), 0.0), 3.0);
    vec3 trimCol = vec3(0.32, 0.35, 0.39) * (0.72 + 0.52 * rimLit) + vec3(0.24, 0.26, 0.29) * steelSpec;
    float outerHair = smoothstep(1.026, 1.032, r);
    trimCol = mix(trimCol, vec3(0.05, 0.06, 0.08), outerHair * 0.65);
    lay(o, clamp(trimCol, 0.0, 1.0), outerMask * appear);

    // --- 3. Jet-Black Schott Ceran Glass-Ceramic Surface (r = 0.0..1.010) ---
    float glassMask = cover(r - 1.010);
    // Ultra-clean jet-black glass-ceramic substrate
    vec3 hobCol = glass_col * (0.94 + 0.14 * (1.0 - smoothstep(0.0, 1.01, r)));

    // Subtle glass-edge chamfer catch-light right inside the steel frame (r = 0.992..1.010)
    float glassBevel = smoothstep(0.990, 1.008, r);
    hobCol += vec3(0.09, 0.105, 0.125) * glassBevel * (0.40 + 0.60 * rimLit);

    // Authentic subtle Ceran micro-substrate ceramic grain (whisper-quiet, 0.007 amplitude)
    float grain = (noise(p * 88.0) - 0.5) * 0.008;
    hobCol += vec3(grain);

    // --- 4. Controlled Crimson-Orange Induction Heat Halo (Strictly Inside Picked Zone) ---
    // Strictly masked to r = 0.436..0.928 and tapered cleanly to 0.0 before slice dividers
    float zoneRadMask = cover(max(0.436 - r, r - 0.928));
    float zoneMask = zoneRadMask * cover(0.008 - divDist);
    float heatAmt = clamp(heat_intensity, 0.0, 1.5);
    if (hClean > 0.002 && heatAmt > 0.001) {
        float pulse = coil_pulse ? (0.91 + 0.09 * sin(time * (1.9 + speed * 1.4))) : 1.0;
        float hPow = hClean * pulse * heatAmt;

        // Three concentric under-glass induction coil thermal bands inside the picked sector:
        // inner coil (0.485), mid coil (0.655, restrained under label), outer coil (0.835)
        float coilIn = exp(-sq((r - 0.488) / 0.052));
        float coilOut = exp(-sq((r - 0.836) / 0.064));
        float coilMid = exp(-sq((r - 0.655) / 0.072)) * 0.38;

        // Fine spiral-like concentric induction trace lines under tinted black glass
        float coilGrooves = 0.5 + 0.5 * cos((r - 0.44) * 175.0);
        float traceMod = 0.86 + 0.14 * coilGrooves;

        // Smooth ember envelope keeping the label bed (r = 0.59..0.72) deep dark garnet-crimson
        // so text_picked (#fff6ee) maintains >11.5:1 contrast without ever washing out!
        float emberField = clamp((coilIn * 0.72 + coilOut * 0.78 + coilMid) * traceMod, 0.0, 1.0);
        // Tight crimson perimeter glow hugging inner & outer silkscreen rings of the picked zone
        float innerRimHeat = exp(-sq((r - 0.448) / 0.016)) * 0.65;
        float outerRimHeat = exp(-sq((r - 0.916) / 0.018)) * 0.72;

        vec3 deepCrimson = mix(vec3(0.58, 0.045, 0.018), accent * 0.62, 0.38);
        vec3 hotOrange = mix(accent, vec3(1.0, 0.58, 0.20), 0.32);

        vec3 thermalCol = deepCrimson * emberField * 0.68
                        + hotOrange * (innerRimHeat + outerRimHeat) * 0.48
                        + accent * pow(max(emberField, 0.0), 2.2) * 0.24;

        // Strict zone containment (zero bleed outside r = 0.436..0.928 or across dividers)
        hobCol += thermalCol * hPow * zoneMask;
    }

    // --- 5. Razor-Crisp Minimal White Silkscreen Touch-Control Markings ---
    // Outer cooking-zone circle (r = 0.934) with crisp clean gap at slice dividers
    float outerRingGap = smoothstep(0.014, 0.022, divDist);
    float outerRing = cover(abs(r - 0.934) - 0.0036) * outerRingGap;
    // Whisper-fine secondary dual-pan alignment ring (r = 0.822, outside label bed)
    float panRingDash = smoothstep(0.28, 0.34, abs(fract(dialAng * 48.0 / TAU) - 0.5));
    float panRing = cover(abs(r - 0.822) - 0.0022) * panRingDash * smoothstep(0.022, 0.032, divDist);
    // Inner cooking-zone circle (r = 0.432) continuous and crisp
    float innerRing = cover(abs(r - 0.432) - 0.0036);
    // Clean minimal radial zone divider hairlines stopping gracefully short of both rings
    float radDiv = cover(divDist - 0.0028) * cover(max(0.468 - r, r - 0.896));
    // Tiny minimalist cross-tick anchor marks where dividers meet outer ring (r = 0.922..0.946)
    float crossTick = cover(divDist - 0.0028) * cover(max(0.922 - r, r - 0.946));

    float silkBase = max(max(outerRing, innerRing), max(max(radDiv * 0.58, crossTick * 0.72), panRing * 0.26));
    // Outer ring illuminates subtly in warm LED orange strictly on the picked zone
    vec3 silkCol = mix(marking_col * 0.84, mix(accent, vec3(1.0, 0.76, 0.52), 0.35), hClean * outerRing * 0.92);
    hobCol = mix(hobCol, silkCol, silkBase * 0.86);

    // Minimalist touch-control zone indicator cluster near outer rim of each slice (r = 0.878)
    // Adapts cleanly to every slice count 2..12 without crowding
    float maxSpan = min(0.878 * sin(halfW) * 0.42, 0.068);
    // Central touch LED pill
    float pillD = max(abs(lp.x) - min(maxSpan * 0.34, 0.018), abs(lp.y - 0.878) - 0.0048) - 0.0024;
    float pillMask = cover(pillD) * edgeTaper;
    // Flanking minimal minus / plus touch micro-bars at +-maxSpan * 0.82
    float sideOff = max(maxSpan * 0.82, 0.028);
    float barL = cover(max(abs(lp.x + sideOff) - 0.008, abs(lp.y - 0.878) - 0.0022)) * edgeTaper;
    float barR = cover(max(abs(lp.x - sideOff) - 0.008, abs(lp.y - 0.878) - 0.0022)) * edgeTaper;
    float barRVert = cover(max(abs(lp.x - sideOff) - 0.0022, abs(lp.y - 0.878) - 0.008)) * edgeTaper;
    float touchIcons = max(barL, max(barR, barRVert)) * step(0.036, maxSpan);

    vec3 ledIdle = marking_col * 0.72;
    vec3 ledActive = mix(accent, vec3(1.0, 0.78, 0.54), 0.38);
    hobCol = mix(hobCol, mix(ledIdle, ledActive, hClean), pillMask * 0.95);
    hobCol = mix(hobCol, mix(marking_col * 0.52, marking_col * 0.92, hClean), touchIcons * 0.82);

    // --- 6. Central Glass-Ceramic Touch Hub & LED Progress Arc (r = 0.0..0.430) ---
    // Faint dark silkscreen track at r = 0.406 carrying progress_arc
    float progTrack = cover(abs(r - 0.406) - 0.0065);
    hobCol = mix(hobCol, marking_col * 0.16, progTrack * 0.52);

    float pArc = progress_arc(p, 0.406, 0.011);
    vec3 progLed = mix(accent, vec3(1.0, 0.74, 0.46), 0.32);
    hobCol = mix(hobCol, progLed, pArc);

    // Minimalist 4 cardinal micro-ticks inside center hub ring (r = 0.372..0.384, clear of text_center)
    float cardDist = abs(fract(dialAng * 4.0 / TAU + 0.5) - 0.5) * (TAU / 4.0) * r;
    float cardTick = cover(cardDist - 0.0026) * cover(max(0.372 - r, r - 0.384));
    hobCol = mix(hobCol, marking_col * 0.45, cardTick * 0.65);

    // --- 7. Faint Studio Glass Sheen Gliding Across the Ceran Surface ---
    // Subtle architectural softbox reflection across upper-left glass; strictly low-amplitude
    // so jet-black contrast for text (#e8edf2) and text_center (#f4f7fa) remains >15:1 everywhere
    vec2 sheenAxis = normalize(vec2(-keyDir.y, keyDir.x));
    float bandPos = dot(p - keyDir * 0.34, keyDir);
    float bandCross = dot(p, sheenAxis);
    float glassSweep = exp(-sq(bandPos / 0.34)) * exp(-sq(bandCross / 0.85));
    float crispEdgeReflect = smoothstep(0.08, 0.56, dot(p, keyDir)) * 0.018;
    float sheenVal = (glassSweep * 0.044 + crispEdgeReflect) * clamp(glass_sheen, 0.0, 1.5);
    hobCol += vec3(0.86, 0.92, 1.0) * sheenVal;

    lay(o, clamp(hobCol, 0.0, 1.0), glassMask * appear);

    // --- 8. Restrained Additive LED Indicator & Progress Glow (Strictly Zone-Contained) ---
    vec3 addGlow = vec3(0.0);
    if (hClean > 0.002 && heatAmt > 0.001) {
        float ledHalo = exp(-sq(length(lp - vec2(0.0, 0.878)) / 0.038)) * hClean * zoneMask;
        addGlow += accent * ledHalo * 0.32 * min(heatAmt, 1.3);
    }
    if (pArc > 0.001) {
        addGlow += accent * pArc * 0.28;
    }
    o.rgb += addGlow * appear * fadeOut;

    return o;
}
