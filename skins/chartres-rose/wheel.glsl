float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) < 0.00001 ? 0.00001 : 0.0));
}

float sq(float x) {
    return x * x;
}

vec3 jewel_palette(float t) {
    // Medieval Chartres stained-glass pigments: cobalt, ruby, emerald, amethyst, sapphire
    vec3 a = vec3(0.14, 0.11, 0.19);
    vec3 b = vec3(0.15, 0.10, 0.17);
    vec3 c = vec3(1.0, 1.0, 1.0);
    vec3 d = vec3(0.56, 0.24, 0.06);
    vec3 col = a + b * cos(TAU * (c * t + d));
    col = max(col, vec3(0.025, 0.022, 0.045));
    // Boost chromatic richness while capping luminance for strong label contrast
    float lum = dot(col, vec3(0.2126, 0.7152, 0.0722));
    vec3 sat = mix(vec3(lum), col, 0.75 + 0.65 * glass_richness);
    sat = max(sat, vec3(0.018));
    float lum2 = max(dot(sat, vec3(0.2126, 0.7152, 0.0722)), 0.001);
    float cap = min(lum2, 0.145) / lum2;
    return sat * cap;
}

float lancet_outer_r(float au, float heatPop) {
    float ogive = 1.0 - pow(clamp(au, 0.0, 1.0), 1.38);
    float cusp = 0.026 * exp(-sq((au - 0.62) / 0.16));
    float finial = 0.024 * exp(-sq(au / 0.11));
    return 0.955 + 0.138 * ogive + cusp + finial + 0.044 * heatPop * (1.0 - au * au);
}

vec3 ground(vec2 p) {
    float r = length(p);
    float ang = safe_atan(p.x, p.y);
    // Dressed dark cathedral slate masonry floor
    vec2 tile = p * 5.2;
    vec2 fTile = fract(tile);
    float mortar = smoothstep(0.02, 0.055, fTile.x) * smoothstep(0.02, 0.055, fTile.y);
    float stoneGrain = fbm(p * 3.8 + vec2(1.7, -2.3));
    vec3 nave = vec3(0.062, 0.050, 0.086) * (0.86 + 0.28 * stoneGrain);
    nave *= (0.82 + 0.18 * mortar);
    // Soft rose-window caustic light projected onto the cathedral floor
    float drift = time * 0.12;
    float petals = 0.5 + 0.5 * cos(ang * max(count, 2.0) + drift);
    float causticRing = exp(-sq((r - 0.78) / 0.42)) * (0.35 + 0.65 * petals);
    vec3 stainProj = jewel_palette(ang / TAU + 0.15) * 1.45;
    vec3 warmCandle = accent * 0.18 * exp(-r * r * 1.15);
    vec3 col = nave + stainProj * causticRing * 0.34 + warmCandle;
    // Gentle architectural vignette
    col *= 1.0 - 0.32 * smoothstep(0.65, 2.1, r);
    return col;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float rRaw = length(p);
    if (rRaw > 1.68) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float oscale = max(open, 0.001);
    float openVis = clamp(open, 0.0, 1.0);
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, rRaw);
    float turn = (1.0 - open) * 0.2618;

    Slice s = slice_at(p, turn);
    float rq = s.r / oscale;
    float halfW = max(s.width * 0.5, 0.05);
    float u = clamp(s.angle / halfW, -1.0, 1.0);
    float au = abs(u);
    float h = clamp(s.heat, 0.0, 1.0);
    float hPop = max(s.heat, 0.0);

    // Outer Gothic pointed lancet silhouette & stone molding
    float archOuter = lancet_outer_r(au, hPop);
    float stoneRimW = 0.056;
    float glassOuter = archOuter - stoneRimW;
    float innerBossR = 0.415;
    float oculusCoreR = 0.362;

    float dOuter = (rq - archOuter) * oscale;
    float dGlassOuter = (rq - glassOuter) * oscale;
    float dInnerBoss = (rq - innerBossR) * oscale;
    float dOculusCore = (rq - oculusCoreR) * oscale;

    // 1. Deep architectural drop shadow beneath the carved stone rosette
    vec2 shadowOff = vec2(0.018, -0.026) * oscale;
    Slice sShad = slice_at(p - shadowOff, turn);
    float rqShad = sShad.r / oscale;
    float auShad = clamp(abs(sShad.angle) / max(sShad.width * 0.5, 0.05), 0.0, 1.0);
    float archShad = lancet_outer_r(auShad, max(sShad.heat, 0.0));
    float shadowD = (rqShad - archShad) * oscale;
    float shadowAlpha = (1.0 - smoothstep(-0.02, 0.16, shadowD)) * 0.56 * fadeOut * openVis;
    lay(o, vec3(0.025, 0.018, 0.038), shadowAlpha);

    vec2 radialDir = p / max(rRaw, 0.0001);

    // 2. Volumetric cathedral sunbeams fanning out from picked lancets (pre-glass glow)
    float beamField = 0.0;
    float dustSparkle = 0.0;
    if (sunbeam > 0.01) {
        float rayShafts = 0.62 + 0.38 * sin(s.angle * 22.0 + time * 0.7) * cos(s.angle * 11.0 - time * 0.4);
        float radialBeam = smoothstep(0.32, 0.85, rq) * (1.0 - smoothstep(1.02, 1.62, rRaw));
        float angularBeam = exp(-sq(au / 0.88));
        beamField = hPop * sunbeam * radialBeam * angularBeam * rayShafts * fadeOut * openVis;
        float moteSeed = noise(radialDir * 6.5 + vec2(rq * 6.0 - time * 0.45, time * 0.25));
        dustSparkle = smoothstep(0.76, 0.94, moteSeed) * beamField;
    }

    // 3. Carved Gothic limestone outer frame & buttress molding
    float outerMask = cover(dOuter);
    float lightAng = mouse_on > 0.5 ? safe_atan(mouse.x, mouse.y) : 0.65;
    vec2 lightDir = normalize(vec2(sin(lightAng), cos(lightAng)) + vec2(0.0001, 0.0));

    float stoneTex = fbm(p * 11.5 / oscale + vec2(3.1, -1.4));
    float stoneFine = noise(p * 34.0 / oscale);
    // Sculpted chamfer profile across the stone frame band
    float rimT = clamp((rq - glassOuter) / max(stoneRimW, 0.001), 0.0, 1.0);
    float chamfer = sin(rimT * 3.14159265);
    float beadGroove = exp(-sq((rimT - 0.52) / 0.12));
    float stoneLit = 0.54 + 0.34 * dot(radialDir, lightDir) + 0.24 * chamfer - 0.18 * beadGroove;
    vec3 stoneCol = stone * (0.62 + 0.42 * stoneTex + 0.12 * stoneFine) * stoneLit;
    // Warm golden bounce onto limestone around picked lancet
    stoneCol += accent * (0.28 * h * chamfer * sunbeam);
    // Subtle dark crevice shadow right along the outer bevel
    stoneCol *= 0.72 + 0.28 * smoothstep(0.0, 0.18, 1.0 - rimT);
    lay(o, stoneCol, outerMask);

    // 4. Stained-glass lancet body (refracting backdrop() through hand-blown jewel glass)
    float glassBand = cover(dGlassOuter) * (1.0 - cover(dInnerBoss));
    if (glassBand > 0.001) {
        // Conformal polar coordinates for diamond quarry glass panes
        float logR = log(max(rq, 0.12));
        float qScale = 9.5;
        vec2 qCoord = vec2(s.angle * qScale, logR * qScale * 1.18);
        vec2 qRot = vec2(qCoord.x + qCoord.y, qCoord.x - qCoord.y);
        vec2 qCell = fract(qRot) - 0.5;
        vec2 qId = floor(qRot);
        float qEdge = 0.5 - max(abs(qCell.x), abs(qCell.y));

        // Hand-blown crown glass waviness & per-quarry pillow curvature
        float glassWave = fbm(p * 6.5 / oscale + vec2(s.id * 1.37, -s.id * 0.91));
        float kilnSeed = noise(p * 26.0 / oscale + qId * 0.73);
        vec2 pillowN = quarry_mesh ? qCell * 0.45 : vec2(0.0);
        vec2 mousePull = mouse_on * clamp(mouse - p, vec2(-0.5), vec2(0.5)) * 0.04;
        vec2 refrOffset = (radialDir * (0.032 + 0.028 * (glassWave - 0.5)) + pillowN * 0.035 + mousePull);

        // Two backdrop() calls: sharp refracted glass + diffused cathedral bloom
        vec3 bgRefr = backdrop(p + refrOffset, 0.16);
        vec3 bgSoft = backdrop(p + refrOffset * 0.45, 0.68);

        // Jewel pigment per lancet (adapts smoothly to any count 2..12)
        float sliceFrac = (s.id + 0.5) / max(count, 2.0);
        float cellTintVar = (hash(qId + vec2(s.id, 3.7)) - 0.5) * 0.055;
        vec3 jewel = jewel_palette(sliceFrac + cellTintVar);

        // Beer-Lambert optical thickness: richer dark borders, luminous glass heart
        float borderDepth = smoothstep(0.0, 0.35, 1.0 - au) * smoothstep(0.0, 0.20, (glassOuter - rq) / 0.35);
        float opticalBody = 0.30 + 0.44 * clamp(bgRefr.r * 0.299 + bgRefr.g * 0.587 + bgRefr.b * 0.114, 0.0, 1.0);
        vec3 transmitted = jewel * (0.34 + 0.44 * bgRefr + 0.10 * bgSoft) * (0.86 + 0.26 * borderDepth);
        // Subtle cathedral candle specular glint across domed glass panes
        float spec = pow(max(dot(normalize(radialDir + pillowN * 0.9), lightDir), 0.0), 14.0);
        float bubbles = smoothstep(0.84, 0.96, kilnSeed) * 0.14;
        vec3 unpickedGlass = transmitted + jewel * (0.38 * opticalBody + bubbles) + vec3(0.85, 0.88, 1.0) * spec * 0.16;

        // Slight dark optical veil near label_radius on desktop so ivory text pops cleanly over white desktops
        float labelZone = exp(-sq((rq - 0.72) / 0.16));
        if (desktop) {
            unpickedGlass = mix(unpickedGlass, unpickedGlass * 0.78 + jewel * 0.14, 0.55 * labelZone);
        }

        // Picked lancet: blinding sunlit golden stained glass with warm amber refraction!
        vec3 sunCore = mix(accent, vec3(1.0, 0.94, 0.72), 0.52 + 0.20 * borderDepth);
        vec3 sunRefr = sunCore * (0.82 + 0.22 * bgSoft + 0.14 * glassWave);
        sunRefr += vec3(1.0, 0.97, 0.85) * (0.18 * spec + 0.12 * smoothstep(0.45, 0.95, 1.0 - au));
        // Keep picked glass warm and luminous over both black and white desktops for dark text_picked
        sunRefr = clamp(sunRefr, vec3(0.58, 0.42, 0.16), vec3(1.0, 0.96, 0.80));

        vec3 glassCol = mix(unpickedGlass, sunRefr, h);

        // Gothic inner tracery & dark forged lead cames (physical Euclidean thickness for any count 2..12)
        float cameScale = lead_width * (0.9 + 0.1 * (1.0 - h));
        float dDivArc = (halfW - abs(s.angle)) * rq;
        float mainCame = 1.0 - smoothstep(0.012 * cameScale, 0.020 * cameScale, dDivArc);

        // Pointed Gothic inner trefoil-arch rib near the lancet crown
        float crownSpan = min(s.width * 0.36, 0.16);
        float crownR = glassOuter - 0.095;
        vec2 crownP = vec2(s.angle * rq, rq - crownR);
        float oculusRingD = abs(length(crownP) - crownSpan * 0.42);
        float crownRib = 1.0 - smoothstep(0.007 * cameScale, 0.013 * cameScale, oculusRingD);
        // Only draw crown tracery inside upper lancet apex so it stays clear of label_radius
        crownRib *= smoothstep(0.79, 0.85, rq);

        // Concentric wrought-iron saddle bars framing the label zone cleanly
        float barInner = 1.0 - smoothstep(0.006 * cameScale, 0.012 * cameScale, abs(rq - 0.545));
        float barOuter = 1.0 - smoothstep(0.006 * cameScale, 0.012 * cameScale, abs(rq - 0.885));

        // Optional diamond quarry lead lattice (gently thinned across label_radius for legibility)
        float quarryLead = 0.0;
        if (quarry_mesh) {
            float qThick = (0.042 - 0.022 * labelZone) * cameScale;
            quarryLead = (1.0 - smoothstep(qThick, qThick + 0.032, qEdge)) * (0.78 - 0.38 * labelZone);
        }

        // Outer glass edge lead rebate
        float rimLead = 1.0 - smoothstep(0.008 * cameScale, 0.018 * cameScale, glassOuter - rq);
        float innerLead = 1.0 - smoothstep(0.008 * cameScale, 0.018 * cameScale, rq - innerBossR);

        float leadMask = clamp(max(max(mainCame, crownRib), max(max(barInner, barOuter), max(rimLead, innerLead))), 0.0, 1.0);
        leadMask = clamp(max(leadMask, quarryLead * 0.85), 0.0, 1.0);

        // Forged dark lead & gilded bronze specular highlight along came ridge
        float leadHighlight = pow(max(dot(radialDir, lightDir), 0.0), 4.0);
        vec3 leadBase = mix(vec3(0.055, 0.050, 0.068), vec3(0.16, 0.14, 0.18), 0.35 * leadHighlight);
        // Silhouetted warm bronze came edges on the sunlit picked lancet
        vec3 leadPicked = mix(vec3(0.14, 0.09, 0.04), accent * 0.55, 0.25 * leadHighlight);
        vec3 leadCol = mix(leadBase, leadPicked, h);

        vec3 panelCol = mix(glassCol, leadCol, leadMask);
        // Delicate gilt fillet catching sunbeam light along picked lancet stone arch
        float giltEdge = (1.0 - smoothstep(0.0, 0.026, abs(rq - glassOuter + 0.010))) * h;
        panelCol += accent * giltEdge * 0.45;

        lay(o, panelCol, glassBand);
    }

    // 5. Carved medieval limestone & bronze oculus boss (0.0..0.415) - solid high-contrast center
    float bossMask = cover(dInnerBoss);
    if (bossMask > 0.001) {
        float ang = safe_atan(p.x, p.y);
        // Carved rosette flutes along the outer oculus collar (0.362..0.415)
        float collarT = clamp((rq - oculusCoreR) / max(innerBossR - oculusCoreR, 0.001), 0.0, 1.0);
        float collarArch = sin(collarT * 3.14159265);
        float flutes = 0.5 + 0.5 * cos((ang - turn) * max(count, 2.0) * 2.0);
        vec3 bronzeCol = mix(stone * 0.65, vec3(0.56, 0.44, 0.24), 0.58) * (0.68 + 0.36 * collarArch + 0.16 * flutes);
        bronzeCol += accent * 0.22 * pow(max(dot(radialDir, lightDir), 0.0), 3.0);

        // Deep charcoal-slate cathedral stone core (0.0..0.362) with carved recessed quatrefoil
        float coreMask = cover(dOculusCore);
        float qPetal = 0.24 + 0.055 * cos(ang * 4.0 + 0.7854);
        float qCarve = (1.0 - smoothstep(0.0, max(0.012, px * 2.5), abs(rq - qPetal))) * 0.14;
        float coreGrain = noise(p * 28.0 / oscale);
        vec3 coreCol = vec3(0.075, 0.064, 0.098) * (0.88 + 0.24 * coreGrain) + stone * qCarve;
        // Subtle candlelit sheen near center edge, keeping center dark for bright text_center
        coreCol += accent * 0.04 * smoothstep(0.22, 0.36, rq);

        vec3 bossCol = mix(bronzeCol, coreCol, coreMask);
        // Fine gilded inner ring separating core and bronze collar
        float innerGilt = 1.0 - smoothstep(max(0.004, px), max(0.011, px * 2.5), abs(rq - oculusCoreR));
        bossCol = mix(bossCol, mix(accent, vec3(0.95, 0.84, 0.54), 0.45), innerGilt * 0.82);

        lay(o, bossCol, bossMask);
    }

    // 6. Integrated gilded progress arc nested inside the carved bronze oculus collar
    float progCov = progress_arc(p, 0.388 * oscale, 0.018 * oscale);
    if (progCov > 0.001) {
        vec3 progCol = mix(accent, vec3(1.0, 0.95, 0.76), 0.42);
        lay(o, progCol, progCov);
        o.rgb += accent * progCov * 0.26 * fadeOut * openVis;
    }

    // 7. Additive cathedral sunbeam bloom & floating sunlit dust motes on picked lancet
    if (beamField > 0.001) {
        vec3 beamCol = mix(accent, vec3(1.0, 0.93, 0.72), 0.38);
        o.rgb += beamCol * beamField * (0.28 + 0.22 * (1.0 - cover(dOuter)));
        o.rgb += vec3(1.0, 0.97, 0.85) * dustSparkle * 0.65;
    }

    return o;
}
