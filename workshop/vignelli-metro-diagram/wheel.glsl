float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, (abs(v.x) + abs(v.y) < 0.0001) ? 1.0 : v.x);
}

// Matte Swiss architectural poster stock backdrop matching [page]
vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = mix(map_paper * 0.98, map_paper * 0.90, smoothstep(0.25, 1.95, r));
    // Whisper-subtle cartographic coordinate grid
    vec2 g = abs(fract(p * 3.5 + 0.5) - 0.5);
    float gridLine = 1.0 - smoothstep(0.004, 0.012, min(g.x, g.y));
    base = mix(base, base * 0.955, gridLine * 0.45);
    // Fine matte offset-print cotton paper tooth
    float tooth = (noise(p * 42.0) - 0.5) * 0.014;
    return clamp(base + vec3(tooth), 0.0, 1.0);
}

// Exact Euclidean distance to a rounded annular sector centered on +y
float sdAnnularSector(vec2 lp, float r0, float r1, float hw, float roundR) {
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

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }

    float px = 1.0 / max(radius, 1.0);
    float appear = smoothstep(0.0, 0.14, open);
    float openBloom = mix(0.28, 1.0, clamp(open, 0.0, 1.14));
    float fadeOut = 1.0 - smoothstep(1.40, 1.65, r);
    float t = time * speed;

    // Exact match to [wheel]: open_turn = 0.3927, twist = 0.0
    float turn = (1.0 - open) * 0.3927;
    Slice s = slice_at(p, turn);

    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    // Smooth divider taper guarantees zero seams on hover bolding & highlights
    float edgeTaper = smoothstep(0.0, 0.16, 1.0 - u);
    float heatMix = clamp(s.heat, 0.0, 1.0);
    float activeMask = heatMix * edgeTaper;

    vec2 q = p / max(openBloom, 0.08);
    float qr = length(q);
    float qa = safe_atan(q);
    vec2 lp = vec2(qr * sin(s.angle), qr * cos(s.angle));

    // Symmetric divider coordinates (identical from both adjacent slices)
    float divAng = abs(s.angle) - halfW;
    vec2 dp = vec2(qr * sin(divAng), qr * cos(divAng));

    // Palette constants
    vec3 inkCol = vec3(0.085, 0.100, 0.130);
    vec3 hubInk = vec3(0.082, 0.098, 0.128);
    vec3 midRule = mix(map_paper, inkCol, 0.16);
    vec3 lightTint = mix(map_paper, vec3(1.0), 0.35);

    // Subtle paper grain (continuous Cartesian, zero s.id seam)
    float paperGrain = (fbm(q * 9.5) - 0.5) * 0.016 + (noise(q * 46.0) - 0.5) * 0.010;
    vec3 paperCol = clamp(map_paper + vec3(paperGrain), 0.0, 1.0);

    // Check max active heat across wheel for ambient terminal response
    float anyHeat = 0.0;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        anyHeat = max(anyHeat, clamp(heat(float(i)), 0.0, 1.0));
    }

    // Three concentric orbiting Vignelli trunk lines
    float wScale = line_bold;
    float rGreen = 0.858;
    float rBlue = 0.902;
    float rRed = 0.946;

    // Assign slice's primary spotlight trunk track cleanly (still bolds outer express accent!)
    float lineSlot = mod(floor(s.id + 0.5), 3.0);
    float isRedSlice = 1.0 - step(0.5, lineSlot);
    float isBlueSlice = step(0.5, lineSlot) * (1.0 - step(1.5, lineSlot));
    float isGreenSlice = step(1.5, lineSlot);

    // Outer disc silhouette: crisp architectural transit map sheet + proud station nodes at dividers
    float discR = 0.992;
    float dDisc = qr - discR;
    // Proud interchange station node housings centered cleanly at dividers on outer rim
    float dOuterNode = length(dp - vec2(0.0, 0.996)) - 0.056;
    float dSilhouette = min(dDisc, dOuterNode);

    vec4 o = vec4(0.0);

    // 1. Clean gallery studio drop shadow (visible on both light and dark desktops)
    vec2 shP = q - vec2(0.016, -0.028);
    float shR = length(shP);
    float shBase = exp(-sq(max(shR - 0.985, 0.0) / 0.075)) * (1.0 - smoothstep(0.96, 1.36, shR));
    lay(o, vec3(0.03, 0.04, 0.06), shBase * 0.24 * fadeOut * appear);

    // Subtle dark outer hairline halo so crisp off-white diagram reads cleanly over #ffffff desktops
    float outerRimShadow = cover(dSilhouette - 0.014) * (1.0 - cover(dSilhouette + 0.002));
    lay(o, inkCol, outerRimShadow * 0.34 * fadeOut * appear);

    // 2. Main matte off-white Vignelli transit diagram disc
    float bodyCov = cover(dSilhouette);
    if (bodyCov > 0.001) {
        // Subtle architectural studio directional illumination (capped mouse offset, NaN-proof)
        vec2 mCap = mouse / max(length(mouse), 1.0);
        vec2 rawLight = normalize(vec2(-0.55, 0.72)) + mCap * (0.32 * clamp(mouse_on, 0.0, 1.0));
        vec2 lightDir = rawLight / max(length(rawLight), 0.0001);
        float grad = dot(q, lightDir) * 0.018;
        vec3 baseStock = clamp(paperCol + vec3(grad), 0.0, 1.0);

        // Very subtle concentric transit fare-zone hairline rings (calm label bed!)
        float zone1 = 1.0 - smoothstep(0.0018, 0.0038 + px, abs(qr - 0.515));
        float zone2 = 1.0 - smoothstep(0.0018, 0.0038 + px, abs(qr - 0.778));
        baseStock = mix(baseStock, midRule, (zone1 + zone2) * 0.38);

        // Clean architectural hairline divider spokes between hub and trunk lines
        float spokeBand = smoothstep(0.425, 0.435, qr) * (1.0 - smoothstep(0.840, 0.850, qr));
        float spokeLine = (1.0 - smoothstep(0.0028, 0.0052 + px, abs(dp.x))) * spokeBand;
        baseStock = mix(baseStock, inkCol, spokeLine * 0.24);

        // Subtle crisp outer rim architectural border
        float rimHair = 1.0 - smoothstep(0.0035, 0.0065 + px, abs(qr - 0.985));
        baseStock = mix(baseStock, inkCol, rimHair * 0.55);

        lay(o, baseStock, bodyCov * appear);
    }

    // 3. Picked Slice: Crisp Vignelli Station Placard Bed (inset cleanly from dividers -> ZERO seam)
    if (heatMix > 0.001) {
        float padAng = min(0.055, halfW * 0.14);
        float dBadge = sdAnnularSector(lp, 0.468, 0.818, max(halfW - padAng, 0.04), 0.032);
        float badgeCov = cover(dBadge) * heatMix;
        if (badgeCov > 0.001) {
            // Deep rich Vignelli Vermilion-accent enamel sign bed (>6.5:1 contrast with white text_picked)
            vec3 placardCol = mix(accent * 0.88, inkCol, 0.14);
            // Crisp architectural top-edge hairline accent inside placard
            float topRule = (1.0 - smoothstep(0.003, 0.007 + px, abs(qr - 0.802))) * badgeCov;
            placardCol = mix(placardCol, lightTint, topRule * 0.32);
            // Micro matte-enamel sheen
            float sheen = smoothstep(0.45, 0.82, qr) * 0.045;
            lay(o, clamp(placardCol + vec3(sheen), 0.0, 1.0), badgeCov * appear);
        }
    }

    // 4. Three Orbiting Subway Trunk Lines (Green inner, Blue mid, Red express outer)
    // Active slice bolds & illuminates its trunk line cleanly, tapered smoothly into divider stations
    float baseHalfT = 0.0115 * wScale;
    float boostGreen = activeMask * (0.0095 * isGreenSlice + 0.0025);
    float boostBlue = activeMask * (0.0095 * isBlueSlice + 0.0025);
    float boostRed = activeMask * (0.0105 * isRedSlice + 0.0055);

    float dGreen = abs(qr - rGreen) - (baseHalfT + boostGreen);
    float dBlue = abs(qr - rBlue) - (baseHalfT + boostBlue);
    float dRed = abs(qr - rRed) - (baseHalfT + boostRed);

    // Subtle crisp white separation channels around bolded lines so tracks stay razor-clean
    float dGreenPad = dGreen - 0.0045;
    float dBluePad = dBlue - 0.0045;
    float dRedPad = dRed - 0.0045;

    // Draw in clean stacking order so active bolded line sits crisply forward
    vec3 colGreen = mix(line_green, mix(line_green, vec3(1.0), 0.24), activeMask * isGreenSlice);
    vec3 colBlue = mix(line_blue, mix(line_blue, vec3(1.0), 0.24), activeMask * isBlueSlice);
    vec3 colRed = mix(accent, mix(accent, vec3(1.0), 0.22), activeMask * (0.45 + 0.55 * isRedSlice));

    // Slight dimming of non-active lines when a slice is hovered for editorial focus
    float focusDim = 1.0 - 0.22 * activeMask;
    vec3 gDraw = mix(colGreen * focusDim + map_paper * (1.0 - focusDim) * 0.15, colGreen, isGreenSlice);
    vec3 bDraw = mix(colBlue * focusDim + map_paper * (1.0 - focusDim) * 0.15, colBlue, isBlueSlice);
    vec3 rDraw = mix(colRed * focusDim + map_paper * (1.0 - focusDim) * 0.15, colRed, max(isRedSlice, 0.5));

    // Green line
    lay(o, map_paper, cover(dGreenPad) * bodyCov * 0.65 * appear);
    lay(o, gDraw, cover(dGreen) * bodyCov * appear);
    // Blue line
    lay(o, map_paper, cover(dBluePad) * bodyCov * 0.65 * appear);
    lay(o, bDraw, cover(dBlue) * bodyCov * appear);
    // Red express line
    lay(o, map_paper, cover(dRedPad) * bodyCov * 0.65 * appear);
    lay(o, rDraw, cover(dRed) * bodyCov * appear);

    // Subtle luminous highlight core along the active bolded trunk line
    if (activeMask > 0.001) {
        float activeTrackR = rRed * isRedSlice + rBlue * isBlueSlice + rGreen * isGreenSlice;
        float coreLine = (1.0 - smoothstep(0.002, 0.0055 + px, abs(qr - activeTrackR))) * activeMask;
        lay(o, vec3(1.0, 0.99, 0.96), coreLine * 0.42 * appear);

        // Clean express-train indicator dot gliding smoothly across the picked slice's track
        if (train_pulse) {
            float trainPhase = fract(t * 0.45 + 0.25);
            float trainAng = mix(-halfW * 0.78, halfW * 0.78, trainPhase);
            vec2 trainPos = vec2(activeTrackR * sin(trainAng), activeTrackR * cos(trainAng));
            float dTrain = length(lp - trainPos);
            float trainFade = smoothstep(0.0, 0.14, trainPhase) * (1.0 - smoothstep(0.86, 1.0, trainPhase));
            float trainDot = (1.0 - smoothstep(0.008, 0.014 + px, dTrain)) * heatMix * trainFade * edgeTaper;
            float trainHalo = exp(-sq(dTrain / 0.032)) * heatMix * trainFade * edgeTaper;
            lay(o, vec3(1.0), trainDot * 0.96 * appear);
            o.rgb += mix(accent, vec3(1.0), 0.45) * trainHalo * 0.28 * fadeOut * appear;
        }
    }

    // 5. Neat White-Cored Station Interchange Circles at Dividers (100% symmetric, ZERO seam!)
    // Outer major interchange station pill linking all three trunk lines at each divider
    float dPillBody = length(vec2(dp.x, clamp(dp.y, rGreen, rRed) - dp.y)) - 0.025;
    float dPillHole = length(vec2(dp.x, clamp(dp.y, rGreen, rRed) - dp.y)) - 0.014;
    // Outer rim circular terminal cap right at the proud rim tab
    float dRimCapOut = length(dp - vec2(0.0, 0.996)) - 0.032;
    float dRimCapIn = length(dp - vec2(0.0, 0.996)) - 0.018;
    // Inner transfer station circle near central terminal collar
    float dInnerNodeOut = length(dp - vec2(0.0, 0.442)) - 0.020;
    float dInnerNodeIn = length(dp - vec2(0.0, 0.442)) - 0.010;

    // Clean black rings & pure crisp white cores (authentic Vignelli interchange symbol)
    lay(o, map_paper, cover(dPillBody - 0.007) * appear);
    lay(o, inkCol, cover(dPillBody) * appear);
    lay(o, vec3(0.99, 0.99, 0.98), cover(dPillHole) * appear);

    lay(o, inkCol, cover(dRimCapOut) * appear);
    lay(o, vec3(0.99, 0.99, 0.98), cover(dRimCapIn) * appear);

    lay(o, map_paper, cover(dInnerNodeOut - 0.005) * appear);
    lay(o, inkCol, cover(dInnerNodeOut) * appear);
    lay(o, vec3(0.99, 0.99, 0.98), cover(dInnerNodeIn) * appear);

    // 6. Central Vignelli Terminal Roundel (r = 0.0..0.41, high-contrast calm bed for text_center)
    float dHubOuter = qr - 0.424;
    float dHubRing = qr - 0.412;
    float dHubCore = qr - 0.402;

    lay(o, map_paper, cover(dHubOuter) * appear);
    lay(o, inkCol, cover(dHubRing) * appear);
    // Crisp white hairline ring between outer bezel and central matte obsidian core
    float hubHair = (1.0 - smoothstep(0.0018, 0.0042 + px, abs(qr - 0.404)));
    lay(o, map_paper, hubHair * 0.80 * appear);

    float hubCoreCov = cover(dHubCore);
    if (hubCoreCov > 0.001) {
        // Serene matte Vignelli enamel terminal sign (>16:1 contrast with text_center)
        float hubGrad = (1.0 - smoothstep(0.0, 0.40, qr)) * 0.028;
        vec3 coreCol = hubInk + vec3(hubGrad) + accent * anyHeat * 0.035;
        lay(o, coreCol, hubCoreCov * appear);
    }

    // 7. Integrated Express Progress Arc hugging the terminal hub collar
    float prog = progress_arc(p, 0.416 * openBloom, 0.015 * openBloom);
    if (prog > 0.001) {
        vec3 progCol = mix(accent, vec3(1.0, 0.88, 0.84), 0.14);
        lay(o, progCol, prog * appear);
    }

    // Subtle 12-o'clock north cardinal micro-chevron on outer rim (continuous qa, zero seam)
    float northAng = abs(mod(qa - 1.5707963 + 3.14159265, TAU) - 3.14159265);
    float northTick = (1.0 - smoothstep(0.003, 0.006 + px, northAng * qr))
        * smoothstep(0.996, 1.002, qr) * (1.0 - smoothstep(1.032, 1.040, qr));
    lay(o, inkCol, northTick * 0.55 * fadeOut * appear);

    return o;
}
