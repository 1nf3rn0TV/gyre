float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 0.0001) ? 1.0 : x);
}

// Signed distance to a downward-pointing equilateral alignment triangle
// centered near origin, tip at (0.0, -h * 0.65).
float sd_down_tri(vec2 p, float w, float h) {
    vec2 q = vec2(abs(p.x), p.y);
    vec2 a = vec2(w, h * 0.42);
    vec2 b = vec2(0.0, -h * 0.58);
    vec2 e = b - a;
    vec2 pa = q - a;
    float t = clamp(dot(pa, e) / max(dot(e, e), 0.0001), 0.0, 1.0);
    vec2 d1 = pa - e * t;
    vec2 d2 = vec2(max(q.x - w, 0.0), q.y - h * 0.42);
    float dEdge = min(length(d1), length(d2));
    float sTop = q.y - h * 0.42;
    float sSide = dot(q - a, normalize(vec2(h, -w)));
    float inside = max(sTop, sSide);
    return inside < 0.0 ? -dEdge : dEdge;
}

// Studio vault-door backdrop for preview page.
vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.066, 0.082, 0.106);
    float brush = sin(p.x * 160.0 + sin(p.y * 9.0) * 0.4) * 0.004;
    float key = exp(-sq(length(p - vec2(-0.45, 0.62))) * 1.15) * 0.055;
    float vig = smoothstep(0.35, 1.75, r) * 0.032;
    return clamp(base + vec3(key * 0.92, key * 0.97, key * 1.06) + brush - vig, 0.0, 1.0);
}

// Radial machined satin chrome shading with soft anisotropic sheen and fine lathe lines.
vec3 shade_chrome(vec2 p, float r, float ang, vec2 lightDir, vec3 tint, float sheenAmt) {
    float rSafe = max(r, 0.0001);
    vec2 dir = p / rSafe;
    float aniso = cos(2.0 * (ang - safe_atan(lightDir.x, lightDir.y)));
    float conical = 0.5 + 0.5 * aniso;
    float directional = dot(dir, lightDir);

    // Fine concentric precision lathe brushing (anti-aliased gently at radius)
    float px = 1.0 / max(radius, 1.0);
    float atten = 1.0 - smoothstep(0.003, 0.012, px);
    float latheA = sin(r * 340.0) * 0.5 + 0.5;
    float latheB = sin(r * 610.0 + 1.3) * 0.5 + 0.5;
    float grain = ((latheA * 0.65 + latheB * 0.35) - 0.5) * 0.036 * atten * sheenAmt;

    // Restrained chrome highlight keeping label bed calm and luminous
    float spec = (conical - 0.5) * 0.10 * sheenAmt + directional * 0.045 * sheenAmt;
    vec3 coolSpec = vec3(0.96, 0.98, 1.02);
    vec3 col = tint * (0.97 + spec + grain);
    col = mix(col, coolSpec, clamp(pow(max(conical, 0.0), 4.0) * 0.12 * sheenAmt, 0.0, 0.18));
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

    // Studio key light shifts subtly toward pointer for tactile metal reflection
    vec2 keyDir = normalize(vec2(-0.52, 0.85));
    if (mouse_on > 0.001) {
        vec2 mDir = normalize(mouse + vec2(-0.001, 0.001));
        keyDir = normalize(mix(keyDir, mDir, 0.22 * clamp(mouse_on, 0.0, 1.0)));
    }

    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(p, turn);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float edgeTaper = smoothstep(0.0, 0.14, 1.0 - u);
    float h = clamp(s.heat, 0.0, 1.0);
    float hClean = h * edgeTaper;

    // Clockwise angle from 12 o'clock (0 at top, +PI/2 at 3 o'clock)
    float worldAng = safe_atan(p.x, p.y);
    float dialAng = worldAng - turn;

    // Exact perpendicular distance to nearest slice radial divider
    float divDist = r * sin(max(halfW - abs(s.angle), 0.0));
    // Local Cartesian frame of current slice (+y outward along slice center)
    vec2 lp = vec2(r * sin(s.angle), r * cos(s.angle));

    // --- 1. Grounding Studio Drop Shadow & Contact Occlusion ---
    float shadowR = length(p - vec2(0.016, -0.028));
    float softShadow = (1.0 - smoothstep(0.98, 1.24, shadowR)) * 0.34;
    float contactShadow = (1.0 - smoothstep(1.035, 1.085, r)) * 0.36;
    float totalShadow = max(softShadow, contactShadow) * fadeOut;
    lay(o, vec3(0.02, 0.03, 0.045), totalShadow * appear);

    // --- 2. Chamfered Knurled Machined Steel Outer Grip (r = 0.958..1.052) ---
    // 72 precision perimeter flutes (harmonic with 2, 3, 4, 6, 8, 9, 12 slices)
    float knurlWave = 0.5 + 0.5 * cos(72.0 * dialAng);
    float knurlRidge = smoothstep(0.18, 0.82, knurlWave);
    float knurlSlope = -sin(72.0 * dialAng);
    float rOuter = 1.044 + 0.009 * knurlRidge * clamp(knurl_depth, 0.0, 1.5);
    float bodyMask = cover(r - rOuter);

    vec3 steelBase = mix(enamel_col * 1.45, chrome_col * 0.62, 0.55);
    vec2 radialDir = p / max(r, 0.0001);
    float bezelLit = 0.5 + 0.5 * dot(radialDir, keyDir);
    float fluteShade = (knurlRidge - 0.5) * 0.24 * knurl_depth + knurlSlope * 0.14 * knurl_depth;
    // Chamfer catch-light near outer shoulder r = 1.028..1.046
    float outerChamfer = smoothstep(1.015, 1.036, r) * (1.0 - smoothstep(1.040, 1.052, r));
    vec3 knurlCol = steelBase * (0.76 + 0.34 * bezelLit + fluteShade);
    knurlCol += chrome_col * outerChamfer * (0.28 + 0.22 * bezelLit);
    // Crisp dark machined outer rim stroke for legibility on white desktops
    float outerStroke = smoothstep(rOuter - 0.007, rOuter - 0.001, r);
    knurlCol = mix(knurlCol, vec3(0.08, 0.10, 0.13), outerStroke * 0.68);
    // Bright metallic top bevel glint for legibility on black desktops
    float topGlint = smoothstep(0.958, 0.968, r) * (1.0 - smoothstep(0.972, 0.985, r));
    knurlCol += vec3(0.22, 0.24, 0.27) * topGlint * (0.55 + 0.45 * bezelLit);
    lay(o, clamp(knurlCol, 0.0, 1.0), bodyMask * appear);

    // --- 3. Outer Brushed-Chrome Degree Ring with Black-Enamel Notches (r = 0.855..0.962) ---
    float degRingMask = cover(r - 0.962);
    vec3 degChrome = shade_chrome(p, r, dialAng, keyDir, chrome_col * 0.96, brush_sheen);
    // Inner and outer machined step bevels on the degree ring
    float degOuterLip = smoothstep(0.946, 0.960, r);
    float degInnerLip = 1.0 - smoothstep(0.856, 0.868, r);
    degChrome *= 1.0 - degOuterLip * (0.14 - 0.10 * bezelLit);
    degChrome += vec3(0.10, 0.11, 0.12) * degInnerLip * (0.4 + 0.6 * bezelLit);

    // Crisp engraved black-enamel degree notches: 60 minor, 12 medium, 4 cardinal
    float n60 = abs(fract(dialAng * 60.0 / TAU + 0.5) - 0.5) * (TAU / 60.0) * r;
    float n12 = abs(fract(dialAng * 12.0 / TAU + 0.5) - 0.5) * (TAU / 12.0) * r;
    float n04 = abs(fract(dialAng * 4.0 / TAU + 0.5) - 0.5) * (TAU / 4.0) * r;

    float tMinor = cover(n60 - 0.0042) * cover(max(0.896 - r, r - 0.946));
    float tMed = cover(n12 - 0.0068) * cover(max(0.874 - r, r - 0.948));
    float tCard = cover(n04 - 0.0092) * cover(max(0.866 - r, r - 0.950));
    float tickMask = max(tMinor, max(tMed, tCard));
    // Subtle recessed bevel glow along one edge of black-enamel ticks
    vec3 enamelInk = enamel_col * 0.68;
    degChrome = mix(degChrome, enamelInk, tickMask * 0.94);

    // Subtle slice-aligned outer detent notch marker inside the degree ring
    float sliceTick = cover(abs(lp.x) - 0.0065) * cover(max(0.858 - lp.y, lp.y - 0.884));
    vec3 sliceTickCol = mix(enamel_col * 0.78, accent * 1.15, hClean);
    degChrome = mix(degChrome, sliceTickCol, sliceTick * 0.90);

    lay(o, clamp(degChrome, 0.0, 1.0), degRingMask * appear);

    // Recessed dark step groove separating degree ring from tumbler face (r = 0.855)
    float stepGroove = cover(abs(r - 0.855) - 0.0045);
    lay(o, enamel_col * 0.55, stepGroove * 0.92 * appear);

    // --- 4. Brushed-Chrome Tumbler Face / Label Bed (r = 0.432..0.852) ---
    float faceMask = cover(r - 0.852);
    vec3 faceCol = shade_chrome(p, r, dialAng, keyDir, chrome_col, brush_sheen);

    // Subtle concentric machined step shadow near outer and inner bevel edges
    float outerAO = smoothstep(0.818, 0.852, r) * 0.09;
    float innerAO = (1.0 - smoothstep(0.432, 0.468, r)) * 0.10;
    faceCol *= (1.0 - outerAO - innerAO);

    // Picked slice: precision recessed obsidian-enamel tumbler detent bed
    // Masked cleanly inside slice divider hairlines so zero divider seam occurs
    float sectorChamber = cover(0.009 - divDist) * cover(max(0.438 - r, r - 0.846));
    float pickFill = smoothstep(0.04, 0.96, h) * sectorChamber;

    // Recessed enamel texture inside picked slice (calm dark slate for >15:1 text_picked contrast)
    float recessDepth = 1.0 - smoothstep(0.009, 0.045, divDist);
    float radDepth = (1.0 - smoothstep(0.438, 0.478, r)) + smoothstep(0.808, 0.846, r);
    vec3 pickedBed = enamel_col * (0.94 + 0.14 * bezelLit);
    pickedBed *= (1.0 - 0.22 * clamp(recessDepth + radDepth * 0.7, 0.0, 1.0));
    // Whisper-fine lathe line sheen inside the dark enamel bed
    pickedBed += vec3(0.015, 0.020, 0.028) * (0.5 + 0.5 * cos(2.0 * dialAng)) * brush_sheen;

    faceCol = mix(faceCol, pickedBed, pickFill);

    // Tactile detent glow rim & mechanical detent pill strictly inside the picked sector
    if (detent_glow && hClean > 0.002) {
        float pulse = 0.92 + 0.08 * sin(time * (1.8 + speed * 1.4));
        float outerGlowLine = exp(-sq((r - 0.836) / 0.014)) * hClean * pulse;
        float innerGlowLine = exp(-sq((r - 0.448) / 0.013)) * hClean * pulse;
        float sideGlow = exp(-sq((divDist - 0.011) / 0.012)) * smoothstep(0.008, 0.014, divDist) * h * pulse;
        // Keep central label bed (r = 0.54..0.78) completely calm so text_picked is crisp
        float bedGuard = 1.0 - smoothstep(0.47, 0.56, r) * (1.0 - smoothstep(0.76, 0.82, r));
        vec3 warmAccent = mix(accent, vec3(1.0, 0.72, 0.52), 0.28);
        faceCol += accent * (outerGlowLine * 0.58 + innerGlowLine * 0.48) * sectorChamber;
        faceCol += warmAccent * (outerGlowLine * 0.30 + sideGlow * 0.16 * bedGuard) * sectorChamber;
    }

    // Precision radial machined divider grooves (symmetric, slice-independent)
    float divGroove = cover(divDist - 0.0048) * cover(max(0.434 - r, r - 0.850));
    float divBevel = cover(abs(divDist - 0.0082) - 0.0024) * cover(max(0.442 - r, r - 0.844));
    faceCol = mix(faceCol, enamel_col * 0.72, divGroove * 0.90);
    faceCol += vec3(0.11, 0.12, 0.14) * divBevel;

    // Tactile machined detent jewel pip at outer edge of each slice (r = 0.828)
    float pipDist = length(lp - vec2(0.0, 0.826));
    float pipHole = cover(pipDist - 0.014);
    float pipCore = cover(pipDist - 0.0095);
    vec3 pipRestCol = mix(enamel_col * 0.9, chrome_col * 0.52, 0.45);
    vec3 pipLitCol = mix(accent, vec3(1.0, 0.84, 0.72), 0.35);
    faceCol = mix(faceCol, enamel_col * 0.5, pipHole * 0.88);
    faceCol = mix(faceCol, mix(pipRestCol, pipLitCol, hClean), pipCore);

    lay(o, clamp(faceCol, 0.0, 1.0), faceMask * appear);

    // --- 5. Stepped Chrome Hub Collar & Progress Arc (r = 0.402..0.436) ---
    float collarMask = cover(r - 0.436);
    vec3 collarCol = shade_chrome(p, r, dialAng, keyDir, chrome_col * 1.02, brush_sheen);
    float collarRimHi = smoothstep(0.422, 0.433, r) * (0.45 + 0.55 * bezelLit);
    float collarTrack = cover(abs(r - 0.418) - 0.0105);
    collarCol += vec3(0.16, 0.18, 0.20) * collarRimHi;
    collarCol = mix(collarCol, enamel_col * 0.72, collarTrack * 0.94);

    // Progress arc embedded in the machined hub collar track
    float pArc = progress_arc(p, 0.418, 0.012);
    vec3 progCol = mix(accent, vec3(1.0, 0.76, 0.58), 0.25);
    collarCol = mix(collarCol, progCol, pArc);
    lay(o, clamp(collarCol, 0.0, 1.0), collarMask * appear);

    // --- 6. Deep Enamel Center Spindle Hub (r = 0.0..0.402) ---
    // Serene dark gunmetal-enamel bed ensuring >15:1 contrast for text_center on any desktop
    float hubMask = cover(r - 0.402);
    float hubLathe = sin(r * 280.0) * 0.012 * smoothstep(0.24, 0.39, r);
    float hubDome = (1.0 - sq(clamp(r / 0.402, 0.0, 1.0))) * 0.032;
    float hubLight = dot(p, keyDir) * 0.045;
    vec3 hubCol = enamel_col * (0.86 + hubDome + hubLight) + vec3(hubLathe);
    // Subtle brushed inner bezel hairline at r = 0.386 (well clear of centre text)
    float hubRing = cover(abs(r - 0.386) - 0.0032);
    hubCol = mix(hubCol, chrome_col * 0.55, hubRing * 0.55);
    // Outer hub shadow lip
    float hubEdgeAO = smoothstep(0.386, 0.402, r) * 0.28;
    hubCol *= (1.0 - hubEdgeAO);
    lay(o, clamp(hubCol, 0.0, 1.0), hubMask * appear);

    // --- 7. Raised Red 12 O'Clock Alignment Triangle (World-Fixed Index) ---
    // Mounted on a crisp dark-steel index plaque right at top (0.0, 0.992)
    vec2 tp = p - vec2(0.0, 0.992);
    float plaqueD = max(abs(tp.x) - 0.056, abs(tp.y - 0.008) - 0.052) - 0.014;
    float plaqueShadow = (1.0 - smoothstep(-0.005, 0.026, plaqueD)) * 0.45 * fadeOut;
    lay(o, vec3(0.03, 0.04, 0.06), plaqueShadow * appear);

    float plaqueMask = cover(plaqueD);
    vec3 plaqueCol = mix(enamel_col * 0.82, chrome_col * 0.42, (1.0 - smoothstep(-0.02, 0.01, tp.y)) * 0.35);
    float plaqueRim = cover(abs(plaqueD + 0.004) - 0.0035);
    plaqueCol = mix(plaqueCol, chrome_col * 0.85, plaqueRim * 0.72);
    lay(o, clamp(plaqueCol, 0.0, 1.0), plaqueMask * appear);

    float triD = sd_down_tri(tp - vec2(0.0, 0.004), 0.044, 0.072);
    float triMask = cover(triD);
    float triBevel = smoothstep(-0.018, 0.0, triD);
    float triShade = 0.86 + 0.22 * clamp(-tp.x * 8.0 + tp.y * 6.0, -0.5, 0.6);
    vec3 triCol = accent * triShade;
    triCol = mix(triCol, mix(accent, vec3(1.0, 0.88, 0.82), 0.42), (1.0 - triBevel) * 0.24);
    triCol *= (1.0 - triBevel * 0.28);
    lay(o, clamp(triCol, 0.0, 1.0), triMask * appear);

    // Subtle additive tactile detent shimmer & progress gleam (strictly bounded)
    vec3 addGlow = vec3(0.0);
    if (detent_glow && hClean > 0.002) {
        float pipHalo = exp(-sq(pipDist / 0.026)) * hClean * 0.38;
        addGlow += accent * pipHalo;
    }
    if (pArc > 0.001) {
        addGlow += accent * pArc * 0.22;
    }
    o.rgb += addGlow * appear * fadeOut;

    return o;
}
