float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 0.0001) ? 1.0 : x);
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

// Watchmaker's deep anthracite presentation tray for preview page.
vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.071, 0.086, 0.118);
    float soft = exp(-sq(length(p - vec2(-0.50, 0.60))) * 1.15) * 0.048;
    float vig = smoothstep(0.38, 1.75, r) * 0.026;
    return clamp(base + vec3(soft * 0.90, soft * 0.95, soft * 1.06) - vig, 0.0, 1.0);
}

// Analytic anti-aliased Clous-de-Paris (miniature 4-sided hobnail pyramid) guilloche.
// Returns (signed studio lighting delta, groove valley occlusion 0..1).
vec2 clous_de_paris(vec2 p, float freq, vec2 lightDir, float px) {
    vec2 gp = p * freq;
    vec2 gv = fract(gp) - 0.5;

    // Pixel-aware filter width prevents aliasing shimmer at small wheel sizes
    float fw = clamp(freq * px * 1.55, 0.028, 0.24);
    float fade = 1.0 - smoothstep(0.16, 0.34, freq * px);

    // Smooth 4-facet pyramid normal across the X and Y diagonals
    float sX = smoothstep(-fw, fw, gv.x) * 2.0 - 1.0;
    float sY = smoothstep(-fw, fw, gv.y) * 2.0 - 1.0;
    float isXFacet = smoothstep(-fw, fw, abs(gv.x) - abs(gv.y));
    vec2 facetTilt = mix(vec2(0.0, sY), vec2(sX, 0.0), isXFacet);

    vec3 nrm = normalize(vec3(facetTilt * 0.62, 1.0));
    vec3 lgt = normalize(vec3(lightDir * 0.72, 0.85));
    float ndl = dot(nrm, lgt) - 0.78;

    // Crisp recessed groove valleys between hobnail pyramids
    float dGroove = 0.5 - max(abs(gv.x), abs(gv.y));
    float valley = (1.0 - smoothstep(0.0, max(0.09, fw), dGroove)) * fade;
    // Tiny specular pinpoint at pyramid apex
    float apex = exp(-sq(length(gv) / max(0.11, fw * 0.75))) * fade * 0.055;

    return vec2((ndl * 0.28 + apex) * fade, valley);
}

// Mirror white-gold / platinum dress watch case bezel shading.
vec3 shade_case_metal(float ang, float lit, vec3 baseSilver) {
    float s1 = pow(max(0.5 + 0.5 * cos(2.0 * (ang + 0.65)), 0.0), 3.0);
    float s2 = pow(max(0.5 + 0.5 * cos(2.0 * (ang - 0.85)), 0.0), 6.0);
    vec3 col = baseSilver * (0.72 + 0.28 * lit);
    col = mix(col, vec3(0.98, 0.99, 1.0), clamp(s1 * 0.36 + s2 * 0.22, 0.0, 0.60));
    return clamp(col, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    float appear = smoothstep(0.0, 0.14, open);
    if (r > 1.68 || appear <= 0.0001) {
        return vec4(0.0);
    }

    vec4 o = vec4(0.0);
    float px = 1.0 / max(radius, 1.0);
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);

    vec2 keyDir = normalize(vec2(-0.56, 0.83));
    if (mouse_on > 0.001) {
        vec2 mDir = normalize(mouse + vec2(-0.001, 0.001));
        keyDir = normalize(mix(keyDir, mDir, 0.20 * clamp(mouse_on, 0.0, 1.0)));
    }

    float turn = (1.0 - open) * 0.2618;
    Slice s = slice_at(p, turn);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float edgeTaper = smoothstep(0.0, 0.14, 1.0 - u);
    float h = clamp(s.heat, 0.0, 1.0);
    float hClean = h * edgeTaper;

    float worldAng = safe_atan(p.x, p.y);
    float dialAng = worldAng - turn;
    vec2 radialDir = p / max(r, 0.0001);
    float rimLit = 0.5 + 0.5 * dot(radialDir, keyDir);

    float divDist = r * sin(max(halfW - abs(s.angle), 0.0));
    vec2 lp = vec2(r * sin(s.angle), r * cos(s.angle));

    // --- 1. Refined Dress-Watch Studio Shadow ---
    float shR = length(p - vec2(0.015, -0.025));
    float softSh = (1.0 - smoothstep(0.97, 1.24, shR)) * 0.34;
    float tightSh = (1.0 - smoothstep(1.018, 1.066, r)) * 0.34;
    lay(o, vec3(0.02, 0.025, 0.038), max(softSh, tightSh) * fadeOut * appear);

    // --- 2. Polished Stepped Dress-Watch Case Bezel (r = 0.946..1.032) ---
    float caseMask = cover(r - 1.032);
    vec3 caseCol = shade_case_metal(dialAng, rimLit, dial_col);
    // Two-tier Calatrava stepped bezel crease at r = 0.986
    float bezelStep = cover(abs(r - 0.986) - 0.0032);
    caseCol = mix(caseCol, anthracite_col * 0.85, bezelStep * 0.58);
    // Crisp dark outer edge stroke for #ffffff desktops
    float outerEdge = smoothstep(1.026, 1.032, r);
    caseCol = mix(caseCol, anthracite_col * 0.45, outerEdge * 0.72);
    // Progress arc inlaid in the crystal flange ring (r = 0.949)
    float flangeSlot = cover(abs(r - 0.950) - 0.0055);
    caseCol = mix(caseCol, anthracite_col * 0.62, flangeSlot * 0.85);
    float pArc = progress_arc(p, 0.950, 0.010);
    vec3 progBlue = mix(accent, vec3(0.68, 0.86, 1.0), 0.32);
    caseCol = mix(caseCol, progBlue, pArc);
    lay(o, clamp(caseCol, 0.0, 1.0), caseMask * appear);

    // --- 3. Satin Circular-Brushed Anthracite Chapter Ring & Baton Markers (r = 0.822..0.944) ---
    float chapMask = cover(r - 0.944);
    float chapAniso = cos(2.0 * (dialAng - safe_atan(keyDir.x, keyDir.y))) * 0.032;
    float chapGrain = sin(r * 420.0) * 0.008 * (1.0 - smoothstep(0.003, 0.011, px));
    vec3 chapCol = anthracite_col * (0.94 + 0.16 * rimLit) + vec3(chapAniso + chapGrain);

    // Subtle blued-steel highlight wash on the chapter ring behind the picked baton
    chapCol = mix(chapCol, mix(anthracite_col, accent * 0.85, 0.52), hClean * 0.48);

    // 60 ultra-fine silver minute railway ticks around outer chapter edge (r = 0.916..0.938)
    float minDist = abs(fract(dialAng * 60.0 / TAU + 0.5) - 0.5) * (TAU / 60.0) * r;
    float minTick = cover(minDist - 0.0028) * cover(max(0.916 - r, r - 0.936));
    chapCol = mix(chapCol, dial_col * 0.72, minTick * 0.65);

    // Ultra-thin faceted applied dress-watch baton markers at every slice center
    // Tapered inner needle tip at y = 0.834, flat outer cap at y = 0.922
    float batonLen = 0.088;
    float batonY = lp.y - 0.878;
    float batonHalfW = mix(0.0055, 0.0095, smoothstep(-0.044, -0.022, batonY));
    float batonD = max(abs(lp.x) - batonHalfW, abs(batonY) - batonLen * 0.5);
    float batonMask = cover(batonD) * edgeTaper;
    // Left-right facet bevel lighting on the applied baton
    float batonFacet = smoothstep(-0.002, 0.002, lp.x);
    vec3 batonSilver = mix(vec3(0.97, 0.985, 1.0), dial_col * 0.66, batonFacet);
    vec3 batonSapphire = mix(vec3(0.84, 0.93, 1.0), mix(accent, vec3(0.55, 0.80, 1.0), 0.35), batonFacet);
    vec3 batonCol = mix(batonSilver, batonSapphire, hClean * 0.88);
    // Tiny baton drop shadow onto the anthracite chapter ring
    float batonSh = cover(max(abs(lp.x - 0.003) - batonHalfW - 0.002, abs(batonY + 0.003) - batonLen * 0.5)) * edgeTaper;
    chapCol = mix(chapCol, anthracite_col * 0.45, batonSh * 0.55);
    chapCol = mix(chapCol, batonCol, batonMask);

    // Crisp silver inner step bezel separating chapter ring from guilloche dial (r = 0.822)
    float chapInnerRim = cover(abs(r - 0.824) - 0.0042);
    chapCol = mix(chapCol, dial_col * (0.84 + 0.16 * rimLit), chapInnerRim * 0.92);
    lay(o, clamp(chapCol, 0.0, 1.0), chapMask * appear);

    // --- 4. Silvered Clous-de-Paris Hobnail Guilloche Dial Face (r = 0.426..0.822) ---
    float dialMask = cover(r - 0.822);
    // Rotate guilloche pattern with dial turn so hobnails move authentically with the watch dial
    vec2 dialP = rot2(-turn) * p;
    float gFreq = 32.0 * clamp(hobnail_scale, 0.6, 1.6);
    vec2 hob = clous_de_paris(dialP, gFreq, keyDir, px);

    // Calm Breguet-style opaline attenuation right across label_radius = 0.635 for effortless legibility
    float cartoucheQuiet = 1.0 - 0.46 * exp(-sq((r - 0.635) / 0.095));
    float relief = clamp(hobnail_depth, 0.0, 1.5) * cartoucheQuiet;

    // Luminous silvered opaline base keeping dark text (#121720) at >11.5:1 contrast everywhere
    vec3 silverDial = dial_col * (0.985 + 0.045 * (rimLit - 0.5));
    silverDial += vec3(0.95, 0.97, 1.0) * (hob.x * 0.42 * relief);
    silverDial *= (1.0 - hob.y * 0.105 * relief);
    // Gentle inner & outer step shadow inside the dial well
    silverDial *= (1.0 - smoothstep(0.796, 0.822, r) * 0.085 - (1.0 - smoothstep(0.426, 0.454, r)) * 0.085);

    // --- 5. Translucent Flinque Sapphire-Blue Enamel Picked Sector ---
    // Reveals the Clous-de-Paris hobnail pyramids shimmering beneath deep sapphire enamel,
    // keeping glacier-white text_picked (#f7faff) at >10.5:1 contrast.
    float sectorZone = cover(0.008 - divDist) * cover(max(0.430 - r, r - 0.818));
    float pickFill = smoothstep(0.04, 0.96, h) * sectorZone;

    vec3 sapphireDeep = mix(accent * 0.46, vec3(0.055, 0.155, 0.365), 0.42);
    vec3 sapphireMid = mix(accent * 0.72, vec3(0.095, 0.255, 0.545), 0.35);
    vec3 sapphireCol = mix(sapphireDeep, sapphireMid, 0.35 + 0.45 * rimLit);
    // Translucent enamel catching light off the underlying hobnail facets
    float flinqueBoost = flinque_sheen ? 1.0 : 0.45;
    sapphireCol += vec3(0.32, 0.58, 0.96) * max(hob.x, -0.06) * 0.65 * relief * flinqueBoost;
    sapphireCol *= (1.0 - hob.y * 0.18 * relief);
    // Subtle dark sapphire recess bevel along sector edges
    float secRimAO = (1.0 - smoothstep(0.008, 0.032, divDist)) * 0.22
                   + (1.0 - smoothstep(0.430, 0.460, r)) * 0.16
                   + smoothstep(0.788, 0.818, r) * 0.16;
    sapphireCol *= (1.0 - secRimAO * 0.65);

    // Crisp luminous blued-steel inner and outer sapphire border hairlines
    if (flinque_sheen && hClean > 0.002) {
        float pulse = 0.94 + 0.06 * sin(time * (1.4 + speed * 1.1));
        float outLine = exp(-sq((r - 0.812) / 0.011)) * hClean * pulse;
        float inLine = exp(-sq((r - 0.438) / 0.011)) * hClean * pulse;
        sapphireCol += vec3(0.45, 0.72, 1.0) * (outLine * 0.42 + inLine * 0.36);
    }

    vec3 faceCol = mix(silverDial, sapphireCol, pickFill);

    // Ultra-fine engraved silver-anthracite radial divider hairlines (symmetric, zero seams)
    float divHair = cover(divDist - 0.0032) * cover(max(0.428 - r, r - 0.820));
    vec3 divInk = mix(anthracite_col * 0.92, dial_col * 0.62, 0.35);
    faceCol = mix(faceCol, divInk, divHair * 0.72);

    lay(o, clamp(faceCol, 0.0, 1.0), dialMask * appear);

    // --- 6. Stepped Silver Small-Seconds Subdial Bezel & Anthracite Center (r = 0.0..0.426) ---
    float subBezelMask = cover(r - 0.426);
    vec3 subRimCol = shade_case_metal(dialAng, rimLit, dial_col);
    float subCrease = cover(abs(r - 0.412) - 0.0032);
    subRimCol = mix(subRimCol, anthracite_col * 0.65, subCrease * 0.65);
    lay(o, clamp(subRimCol, 0.0, 1.0), subBezelMask * appear);

    // Deep circular-snailed anthracite small-seconds subdial (r = 0.0..0.402)
    // Provides serene >15.5:1 contrast bed for text_center on both #000 and #fff desktops
    float subMask = cover(r - 0.402);
    float azurage = sin(r * 340.0) * 0.010 * smoothstep(0.25, 0.39, r) * (1.0 - smoothstep(0.003, 0.011, px));
    float subDome = (1.0 - sq(clamp(r / 0.402, 0.0, 1.0))) * 0.028;
    vec3 subCol = anthracite_col * (0.86 + subDome + 0.08 * (rimLit - 0.5)) + vec3(azurage);

    // Subtle 12 tiny seconds ticks tucked cleanly along r = 0.372..0.388 (well clear of centre text)
    float subTickDist = abs(fract(dialAng * 12.0 / TAU + 0.5) - 0.5) * (TAU / 12.0) * r;
    float subTick = cover(subTickDist - 0.0026) * cover(max(0.372 - r, r - 0.388));
    subCol = mix(subCol, dial_col * 0.62, subTick * 0.55);
    subCol *= (1.0 - smoothstep(0.386, 0.402, r) * 0.28);
    lay(o, clamp(subCol, 0.0, 1.0), subMask * appear);

    // --- 7. Restrained Sapphire Crystal & Progress Highlight ---
    vec3 addGlow = vec3(0.0);
    if (flinque_sheen && hClean > 0.002) {
        float batonGleam = exp(-sq(length(lp - vec2(0.0, 0.878)) / 0.048)) * hClean * 0.24;
        addGlow += vec3(0.35, 0.66, 1.0) * batonGleam;
    }
    if (pArc > 0.001) {
        addGlow += accent * pArc * 0.28;
    }
    o.rgb += addGlow * appear * fadeOut;

    return o;
}
