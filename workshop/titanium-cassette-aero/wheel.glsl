float sq(float x) {
    return x * x;
}

float safe_atan(float y, float x) {
    return atan(y, (abs(x) + abs(y) < 0.0001) ? 1.0 : x);
}

// Matte studio bike-workshop slate background for preview page.
vec3 ground(vec2 p) {
    float r = length(p);
    vec3 base = vec3(0.058, 0.070, 0.090);
    float diag = sin((p.x * 0.72 + p.y * 0.69) * 110.0) * 0.003;
    float rimLight = exp(-sq(length(p - vec2(-0.55, 0.58))) * 1.1) * 0.048;
    float vig = smoothstep(0.40, 1.75, r) * 0.028;
    return clamp(base + vec3(rimLight * 0.94, rimLight * 0.97, rimLight * 1.05) + diag - vig, 0.0, 1.0);
}

// Sculpted asymmetric bicycle cassette sprocket tooth profile (period 1.0).
// Returns (height 0..1, slope for CNC flank shading).
vec2 cassette_tooth(float phase) {
    // Steep drive face (0.08..0.24), flat CNC crest (0.24..0.46),
    // sculpted shift-gate ramp (0.46..0.68), semicircular chain valley (0.68..1.08)
    float rise = smoothstep(0.08, 0.24, phase);
    float fall = 1.0 - smoothstep(0.45, 0.67, phase);
    float h = rise * fall;
    // Slight chain-valley scoop at the root for realistic cog silhouette
    float valley = 1.0 - smoothstep(0.70, 0.88, phase) * (1.0 - smoothstep(0.88, 1.0, phase)) * 0.16;
    float slope = (smoothstep(0.06, 0.16, phase) * (1.0 - smoothstep(0.16, 0.26, phase)))
                - (smoothstep(0.44, 0.56, phase) * (1.0 - smoothstep(0.56, 0.69, phase)));
    return vec2(h * valley, slope);
}

// Matte bead-blasted CNC titanium finish with ultra-fine circular lathe toolpaths.
vec3 shade_titanium(vec2 p, float r, float ang, vec2 keyDir, vec3 baseTi, float grainAmt) {
    float rSafe = max(r, 0.0001);
    vec2 dir = p / rSafe;
    float aniso = cos(2.0 * (ang - safe_atan(keyDir.x, keyDir.y)));
    float dirLit = dot(dir, keyDir);

    float px = 1.0 / max(radius, 1.0);
    float atten = 1.0 - smoothstep(0.003, 0.012, px);
    float toolA = sin(r * 290.0) * 0.5 + 0.5;
    float toolB = sin(r * 520.0 + 0.7) * 0.5 + 0.5;
    float cnc = ((toolA * 0.6 + toolB * 0.4) - 0.5) * 0.032 * atten * grainAmt;

    // Warm satin titanium sheen (restrained so dark text stays >10:1 legible)
    float sheen = aniso * 0.042 * grainAmt + dirLit * 0.036;
    vec3 warmTint = vec3(1.01, 1.00, 0.985);
    vec3 col = baseTi * warmTint * (0.98 + sheen + cnc);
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

    float turn = (1.0 - open) * 0.4189;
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

    // --- 1. Crisp Studio Drop Shadow ---
    float shR = length(p - vec2(0.015, -0.026));
    float softSh = (1.0 - smoothstep(0.96, 1.24, shR)) * 0.34;
    float tightSh = (1.0 - smoothstep(1.018, 1.068, r)) * 0.34;
    lay(o, vec3(0.015, 0.02, 0.03), max(softSh, tightSh) * fadeOut * appear);

    // --- 2. Clean Matte-Black Aero Rim Band (r = 0.840..1.032) ---
    float aeroMask = cover(r - 1.032);
    // Unidirectional satin aero-carbon contour
    float aeroProfile = sin(clamp((r - 0.855) / 0.165, 0.0, 1.0) * 3.14159);
    float udSheen = cos(2.0 * (dialAng - 0.65)) * 0.018 * aeroProfile;
    vec3 aeroCol = rim_col * (0.90 + 0.34 * rimLit * aeroProfile) + vec3(udSheen);

    // Razor-crisp machined titanium-alloy brake-track lip at outer edge (pops on #000000 desktops)
    float brakeTrack = cover(abs(r - 1.022) - 0.0075);
    vec3 brakeCol = ti_col * (0.62 + 0.38 * rimLit);
    aeroCol = mix(aeroCol, brakeCol, brakeTrack * 0.90);
    // Outer precision dark bevel edge (pops on #ffffff desktops)
    float aeroEdge = smoothstep(1.026, 1.032, r);
    aeroCol = mix(aeroCol, vec3(0.05, 0.06, 0.08), aeroEdge * 0.72);

    // Subtle aerodynamic micro-spoke index recesses (24 continuous perimeter marks)
    float spokeDist = abs(fract(dialAng * 24.0 / TAU + 0.5) - 0.5) * (TAU / 24.0) * r;
    float spokeMark = cover(spokeDist - 0.0038) * cover(max(0.968 - r, r - 0.996));
    aeroCol = mix(aeroCol, ti_col * 0.42, spokeMark * 0.58);

    // Anodized electric-crimson laser alignment arc on the aero rim for picked slice
    float aeroArcBand = cover(abs(r - 0.952) - 0.0085);
    float aeroPickArc = aeroArcBand * hClean * smoothstep(0.08, 0.32, 1.0 - u);
    vec3 crimsonHi = mix(accent, vec3(1.0, 0.58, 0.66), 0.25);
    aeroCol = mix(aeroCol, crimsonHi, aeroPickArc * 0.94);

    // Contact shadow cast by the cassette sprocket teeth onto the aero rim band
    float toothPhase = fract(dialAng * 36.0 / TAU);
    vec2 tooth = cassette_tooth(toothPhase);
    float rTooth = 0.838 + 0.056 * tooth.x;
    float toothShadow = (1.0 - smoothstep(0.0, 0.026, r - rTooth)) * step(0.0, r - rTooth);
    aeroCol *= (1.0 - toothShadow * 0.52);

    lay(o, clamp(aeroCol, 0.0, 1.0), aeroMask * appear);

    // --- 3. CNC-Machined Matte-Titanium Freehub Sprocket Ring & Teeth (r = 0.432..rTooth) ---
    float sprocketMask = cover(r - rTooth);
    vec3 tiFace = shade_titanium(p, r, dialAng, keyDir, ti_col, cnc_grain);

    // Sculpted 3D CNC tooth bevel shading along tooth crests and drive flanks (r = 0.818..rTooth)
    float toothZone = smoothstep(0.812, 0.842, r);
    float flankLight = tooth.y * 0.20 * tooth_relief;
    float tipChamfer = smoothstep(rTooth - 0.014, rTooth - 0.002, r);
    float rootGroove = cover(abs(r - 0.822) - 0.0045);
    tiFace += vec3(flankLight * 0.95, flankLight * 0.97, flankLight * 1.02) * toothZone;
    tiFace += ti_col * tipChamfer * (0.12 + 0.14 * rimLit) * tooth_relief;
    tiFace = mix(tiFace, rim_col * 1.15, rootGroove * 0.55);

    // Subtle CNC machined step bevel near the inner spider ring (r = 0.44..0.485)
    float innerStep = cover(abs(r - 0.486) - 0.0038);
    tiFace = mix(tiFace, rim_col * 1.2, innerStep * 0.48);

    // Subtle radial lightening pocket detail near inner collar (r = 0.445..0.478, clear of labels)
    float pocketX = abs(lp.x) - min(0.28 * halfW * 0.46, 0.075);
    float pocketY = abs(lp.y - 0.462) - 0.011;
    float pocketD = max(pocketX, pocketY) - 0.005;
    float pocketMask = cover(pocketD) * edgeTaper;
    tiFace = mix(tiFace, rim_col * 1.08, pocketMask * 0.82);

    // Picked slice: dark CNC-recessed carbon-titanium bay framed by anodized crimson accents
    // Keeps text_picked (#fff4f6) at >15:1 contrast while feeling ultra-crisp and mechanical
    float sectorBay = cover(0.010 - divDist) * cover(max(0.438 - r, r - 0.816));
    float pickBlend = smoothstep(0.04, 0.96, h) * sectorBay;

    float bayBevel = (1.0 - smoothstep(0.010, 0.036, divDist)) * 0.20
                   + (1.0 - smoothstep(0.438, 0.472, r)) * 0.18
                   + smoothstep(0.786, 0.816, r) * 0.18;
    vec3 bayCol = mix(rim_col * 1.05, vec3(0.11, 0.075, 0.092), 0.35);
    bayCol *= (0.94 + 0.16 * rimLit - bayBevel * 0.55);
    // Whisper-fine CNC toolpaths visible inside the darkened bay
    bayCol += vec3(0.012, 0.010, 0.014) * sin(r * 290.0) * cnc_grain * 0.4;

    tiFace = mix(tiFace, bayCol, pickBlend);

    // Crisp anodized electric-crimson edge piping & pawl engagement energy strictly inside sector
    if (pawl_glow && hClean > 0.002) {
        float pulse = 0.93 + 0.07 * sin(time * (2.2 + speed * 1.6));
        float innerPawlLine = exp(-sq((r - 0.448) / 0.013)) * hClean * pulse;
        float outerToothLine = exp(-sq((r - 0.808) / 0.013)) * hClean * pulse;
        float sideEdge = exp(-sq((divDist - 0.012) / 0.010)) * smoothstep(0.009, 0.015, divDist) * h * pulse;
        float labelQuiet = 1.0 - smoothstep(0.49, 0.56, r) * (1.0 - smoothstep(0.74, 0.80, r));
        tiFace += accent * (innerPawlLine * 0.72 + outerToothLine * 0.48) * sectorBay;
        tiFace += crimsonHi * (innerPawlLine * 0.28 + sideEdge * 0.18 * labelQuiet) * sectorBay;
    }

    // Crisp CNC machined slice divider channels (symmetric, continuous across slices)
    float divSlot = cover(divDist - 0.0046) * cover(max(0.436 - r, r - 0.820));
    float divChamfer = cover(abs(divDist - 0.0080) - 0.0022) * cover(max(0.442 - r, r - 0.816));
    tiFace = mix(tiFace, rim_col * 0.82, divSlot * 0.92);
    tiFace += vec3(0.11, 0.12, 0.14) * divChamfer;

    // Precision pawl lug indicator at inner sprocket collar (r = 0.448)
    float pawlLugD = max(abs(lp.x) - 0.022, abs(lp.y - 0.448) - 0.009) - 0.003;
    float pawlLugMask = cover(pawlLugD) * edgeTaper;
    vec3 pawlLugCol = mix(ti_col * 0.68, mix(accent, vec3(1.0, 0.72, 0.78), 0.30), hClean);
    tiFace = mix(tiFace, pawlLugCol, pawlLugMask);

    lay(o, clamp(tiFace, 0.0, 1.0), sprocketMask * appear);

    // --- 4. Freehub Ratchet Collar & Progress Arc (r = 0.400..0.436) ---
    float hubRingMask = cover(r - 0.436);
    // Subtle 36-tooth freehub ratchet ring micro-texture
    float ratchetTooth = 0.5 + 0.5 * cos(36.0 * dialAng);
    vec3 ratchetCol = mix(rim_col * 0.85, ti_col * 0.48, ratchetTooth * 0.42);
    // Anodized electric-crimson freehub seal lip at r = 0.403
    float sealRing = cover(abs(r - 0.404) - 0.0045);
    ratchetCol = mix(ratchetCol, accent * 0.85, sealRing * 0.88);
    // Progress arc embedded cleanly in the freehub ratchet groove
    float pArc = progress_arc(p, 0.420, 0.012);
    ratchetCol = mix(ratchetCol, crimsonHi, pArc);
    lay(o, clamp(ratchetCol, 0.0, 1.0), hubRingMask * appear);

    // --- 5. Matte-Black CNC Lockring Center Hub (r = 0.0..0.400) ---
    // Serene jet-slate bed giving >16:1 contrast for text_center on both #000 and #fff desktops
    float lockMask = cover(r - 0.400);
    float lockConic = (0.5 + 0.5 * cos(2.0 * dialAng)) * 0.022;
    vec3 lockCol = rim_col * (0.86 + 0.18 * rimLit) + vec3(lockConic);

    // Authentic 12-spline cassette lockring tool notches tucked strictly at r = 0.358..0.388
    float splineWave = smoothstep(0.15, 0.85, 0.5 + 0.5 * cos(12.0 * dialAng));
    float splineBand = cover(max(0.360 - r, r - 0.386));
    lockCol = mix(lockCol, rim_col * 0.58 + ti_col * 0.14 * splineWave, splineBand * 0.72);
    // Crisp hairline inner lockring flange bevel at r = 0.354 (well clear of centre text)
    float innerBevel = cover(abs(r - 0.354) - 0.0028);
    lockCol = mix(lockCol, ti_col * 0.45, innerBevel * 0.48);
    lay(o, clamp(lockCol, 0.0, 1.0), lockMask * appear);

    // --- 6. Bounded Electric-Crimson Pawl Engagement Halo ---
    vec3 addGlow = vec3(0.0);
    if (pawl_glow && hClean > 0.002) {
        float pawlSpot = exp(-sq(length(lp - vec2(0.0, 0.448)) / 0.036)) * hClean;
        float rimGlow = exp(-sq((r - 0.952) / 0.024)) * hClean * smoothstep(0.06, 0.28, 1.0 - u);
        addGlow += accent * (pawlSpot * 0.52 + rimGlow * 0.28);
    }
    if (pArc > 0.001) {
        addGlow += accent * pArc * 0.26;
    }
    o.rgb += addGlow * appear * fadeOut;

    return o;
}
