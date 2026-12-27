float safe_atan(float y, float x) {
    return atan(y, x + (abs(x) < 0.00001 ? 0.00001 : 0.0));
}

float sq(float x) {
    return x * x;
}

float smin(float a, float b, float k) {
    float h = clamp(0.5 + 0.5 * (b - a) / max(k, 0.0001), 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

float ferro_outer_r(vec2 radialDir, float ang, float u, float hPop, vec2 mouseDir, float mWeight) {
    float au = abs(u);
    // Organic rounded pillow lobe per slice with gentle surface-tension pinch at dividers
    float lobe = 0.935 + 0.072 * cos(au * 1.5707963);
    // Slow viscous ferrofluid breathing waves
    float nCnt = max(count, 2.0);
    float slosh = 0.022 * fluid_ripple * (
        0.58 * sin(ang * nCnt + time * 1.35) +
        0.42 * cos(ang * 3.0 - time * 1.75)
    );
    // Dynamic magnetic attraction bulge & Rosensweig spike teeth pulling toward mouse
    float mAlign = dot(radialDir, mouseDir);
    float mCone = pow(max(mAlign, 0.0), 5.5);
    float mAngleOff = acos(clamp(mAlign, -1.0, 1.0));
    float mPull = mCone * (0.125 + 0.052 * pow(max(0.5 + 0.5 * cos(mAngleOff * 24.0 - time * 3.2), 0.0), 2.2))
                * spike_height * mWeight;

    // Picked slice erupts into glossy Rosensweig ferrofluid crown spikes
    float spikeWave = pow(max(0.5 + 0.5 * cos(u * 12.56637 + sin(time * 2.0) * 0.32), 0.0), 2.4);
    float crownEnv = smoothstep(0.0, 0.28, 1.0 - au);
    float pickedPush = (0.068 + 0.118 * spike_height * spikeWave * crownEnv) * hPop * cos(au * 1.5707963);

    return min(lobe + slosh + mPull + pickedPush, 1.34);
}

// Smooth analytic 3D ferrofluid heightfield for liquid-chrome normal estimation
float ferro_height(vec2 q, float rq, float u, float outerR, float hPop, vec2 mouseQ, float mWeight) {
    float au = abs(u);
    // Sessile liquid-metal dome profile: broad glossy pillow curving steeply at rim
    float tEdge = clamp((rq - 0.39) / max(outerR - 0.39, 0.10), 0.0, 1.0);
    float dome = sqrt(max(1.0 - pow(tEdge, 2.5), 0.0001)) * 0.26;
    // Concave meniscus dip along inter-slice troughs
    float trough = -0.055 * pow(au, 3.2) * (1.0 - 0.35 * hPop);
    // Rosensweig conical magnetic ridges rising toward outer rim on picked lobe
    float spikeRidge = pow(max(0.5 + 0.5 * cos(u * 12.56637 + sin(time * 2.0) * 0.32), 0.0), 2.2);
    float radialRise = smoothstep(0.58, 0.96, tEdge) * (1.0 - smoothstep(0.95, 1.02, tEdge));
    float spikes = 0.075 * spike_height * hPop * spikeRidge * radialRise;
    // Capillary wave ripples radiating from mouse cursor across the liquid pool
    float mDist = length(q - mouseQ);
    float mRipple = 0.014 * fluid_ripple * mWeight * sin(mDist * 22.0 - time * 4.2) * exp(-mDist * 2.2);
    // Subtle organic liquid swell
    float swell = 0.009 * fluid_ripple * sin(q.x * 7.5 + time * 1.4) * cos(q.y * 7.5 - time * 1.1);
    return dome + trough + spikes + mRipple + swell;
}

vec3 studio_hdri(vec3 R, float pickedMix, float labelZone) {
    // Crisp high-contrast photographic studio chrome environment
    float strip1 = exp(-sq((R.y - 0.52) / 0.12)) * smoothstep(-0.2, 0.65, R.x);
    float strip2 = exp(-sq((R.y + 0.34) / 0.16)) * (0.45 + 0.55 * smoothstep(-0.6, 0.4, -R.x));
    float horizon = exp(-sq(R.y / 0.08));
    float zenith = smoothstep(0.15, 0.92, R.z);

    vec3 darkStudio = vec3(0.032, 0.042, 0.062) + vec3(0.055, 0.075, 0.105) * zenith;
    vec3 brightStudio = mix(vec3(0.54, 0.62, 0.72), chrome_tint, 0.45) + vec3(0.24, 0.28, 0.34) * zenith;
    vec3 baseEnv = mix(darkStudio, brightStudio, pickedMix);

    // Attenuate bright overhead softboxes over the unpicked label band so every slice stays high-contrast
    float sbAtten = mix(1.0 - 0.86 * labelZone, 1.0, pickedMix);
    vec3 softbox = vec3(0.92, 0.97, 1.0) * (strip1 * 0.92 + strip2 * 0.48) * sbAtten;
    vec3 rimBand = mix(chrome_tint, accent, 0.42) * horizon * (0.42 + 0.38 * pickedMix) * mix(1.0 - 0.65 * labelZone, 1.0, pickedMix);
    return baseEnv + softbox + rimBand;
}

vec3 ground(vec2 p) {
    float r = length(p);
    float ang = safe_atan(p.x, p.y);
    // Dark brushed-titanium magnetic laboratory plate
    float lathe = sin(r * 135.0) * 0.015 + fbm(p * 4.5 + vec2(0.8, -1.9)) * 0.16;
    float sheen = pow(max(0.5 + 0.5 * cos(ang * 2.0 - 0.9), 0.0), 3.0) * 0.075;
    vec3 plate = vec3(0.044, 0.054, 0.074) * (0.86 + lathe) + vec3(0.14, 0.19, 0.26) * sheen;
    // Faint magnetic induction aura beneath wheel
    float magHalo = exp(-sq((r - 0.72) / 0.38)) * 0.085;
    plate += accent * magHalo * (0.65 + 0.35 * sin(time * 1.1));
    plate *= 1.0 - 0.36 * smoothstep(0.60, 2.1, r);
    return plate;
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
    float turn = (1.0 - open) * 0.3491;

    Slice s = slice_at(p, turn);
    vec2 q = p / oscale;
    float rq = s.r / oscale;
    float halfW = max(s.width * 0.5, 0.05);
    float u = clamp(s.angle / halfW, -1.0, 1.0);
    float au = abs(u);
    float h = clamp(s.heat, 0.0, 1.0);
    float hPop = max(s.heat, 0.0);

    vec2 radialDir = p / max(rRaw, 0.0001);
    float ang = safe_atan(p.x, p.y);

    // Mouse magnetic pole direction & active strength
    float mLen = length(mouse);
    vec2 mouseDir = mLen > 0.001 ? mouse / mLen : vec2(0.0, 1.0);
    float mWeight = mouse_on * smoothstep(0.12, 0.72, mLen);
    vec2 mouseQ = mouse / oscale;

    // Outer morphing liquid-mercury boundary
    float outerR = ferro_outer_r(radialDir, ang, u, hPop, mouseDir, mWeight);
    float dBlob = (rq - outerR) * oscale;

    // Hovering pinched-off liquid mercury droplets with smooth metaball meniscus bridge
    float dFluid = dBlob;
    float dropMaskOnly = 0.0;
    if (droplets && rq > 0.85 && rRaw < 1.66) {
        float osc1 = sin(time * 2.1 + s.id * 1.87) * 0.024;
        float dropR1 = outerR + 0.088 + 0.022 * hPop + osc1;
        vec2 dp1 = vec2(s.angle * rq, rq - dropR1);
        float rad1 = 0.030 + 0.018 * hPop;
        float dDrop1 = (length(dp1) - rad1) * oscale;

        float sideS = u >= 0.0 ? 1.0 : -1.0;
        float osc2 = cos(time * 2.5 - s.id * 2.31) * 0.018;
        float dropR2 = outerR + 0.055 + 0.026 * hPop + osc2;
        vec2 dp2 = vec2((s.angle - sideS * halfW * 0.44) * rq, rq - dropR2);
        float rad2 = 0.016 + 0.011 * hPop;
        float dDrop2 = (length(dp2) - rad2) * oscale;

        float dDrops = min(dDrop1, dDrop2);
        // Smooth metaball pinch-bridge joins droplets organically to the mercury blob
        dFluid = smin(dBlob, dDrops, 0.036 * oscale);
        dropMaskOnly = cover(dDrops) * (1.0 - cover(dBlob));
    }

    float innerRimR = 0.402;
    float hubCoreR = 0.354;
    float dInnerRim = (rq - innerRimR) * oscale;
    float dHubCore = (rq - hubCoreR) * oscale;

    // 1. Soft dense studio contact shadow beneath the hovering liquid mercury blob
    vec2 shOff = vec2(0.014, -0.024) * oscale;
    Slice sSh = slice_at(p - shOff, turn);
    vec2 shDir = (p - shOff) / max(length(p - shOff), 0.0001);
    float uSh = clamp(sSh.angle / max(sSh.width * 0.5, 0.05), -1.0, 1.0);
    float outerSh = ferro_outer_r(shDir, safe_atan((p - shOff).x, (p - shOff).y), uSh, max(sSh.heat, 0.0), mouseDir, mWeight);
    float dSh = (sSh.r / oscale - outerSh) * oscale;
    float shAlpha = (1.0 - smoothstep(-0.02, 0.15, dSh)) * 0.56 * fadeOut * openVis;
    lay(o, vec3(0.015, 0.020, 0.032), shAlpha);

    // 2. Liquid mercury / ferrofluid chrome body (solid tips untouched; outer droplets fade cleanly)
    float outerFade = mix(1.0, fadeOut, smoothstep(1.38, 1.44, rRaw));
    float fluidMask = cover(dFluid) * (1.0 - cover(dInnerRim)) * outerFade;
    if (fluidMask > 0.001) {
        // Estimate crisp 3D surface normal via central heightfield gradient
        float eps = 0.012;
        float hC = ferro_height(q, rq, u, outerR, hPop, mouseQ, mWeight);

        vec2 qx = q + vec2(eps, 0.0);
        float rqx = length(qx);
        float ux = clamp(u + (eps / max(rq, 0.15)) * (radialDir.y / max(halfW, 0.05)), -1.0, 1.0);
        float hX = ferro_height(qx, rqx, ux, outerR, hPop, mouseQ, mWeight);

        vec2 qy = q + vec2(0.0, eps);
        float rqy = length(qy);
        float uy = clamp(u - (eps / max(rq, 0.15)) * (radialDir.x / max(halfW, 0.05)), -1.0, 1.0);
        float hY = ferro_height(qy, rqy, uy, outerR, hPop, mouseQ, mWeight);

        vec2 grad = vec2(hX - hC, hY - hC) / eps;
        // Steep glossy meniscus curvature right along the outer fluid edge & pinched droplets
        float rimSlope = 1.0 - smoothstep(0.0, 0.085, max(-dFluid / oscale, 0.0));
        vec2 nXY = -grad * 1.45 + radialDir * (rimSlope * 1.35 + dropMaskOnly * 0.65);
        vec3 nrm = normalize(vec3(nXY, 1.0));

        // Reflected ray for liquid-chrome environment & backdrop() reflection
        vec3 V = vec3(0.0, 0.0, 1.0);
        vec3 R = reflect(-V, nrm);
        float fresnel = pow(max(1.0 - max(nrm.z, 0.0), 0.0), 2.8);

        // Two backdrop() calls: crisp mirror chrome reflection + diffused studio bounce
        vec3 bgMirror = backdrop(p + R.xy * 0.30, 0.08);
        vec3 bgSoft = backdrop(p + R.xy * 0.14, 0.58);

        // Label-zone optical control: dark obsidian ferrofluid center pillow around label_radius
        // while outer rim, troughs, spikes, and mouse ripples gleam with blazing chrome!
        float labelZone = exp(-sq((rq - 0.72) / 0.16));

        // Studio HDRI reflection blended with real desktop backdrop reflection
        vec3 envUnpicked = studio_hdri(R, 0.0, labelZone);
        vec3 envPicked = studio_hdri(R, 1.0, labelZone);

        float bgStrength = (0.14 + 0.36 * fresnel) * (1.0 - 0.55 * labelZone);
        if (desktop) {
            bgStrength *= 0.72;
        }

        // Oil-slick thin-film magnetic carrier iridescence on grazing Fresnel angles
        float oilPhase = (nrm.x * 2.1 - nrm.y * 1.7 + fresnel * 3.4 + time * 0.35) * TAU;
        vec3 oilCol = 0.5 + 0.5 * cos(oilPhase + vec3(0.4, 2.1, 3.9));

        // Unpicked dark ferrofluid chrome
        vec3 ferroCol = mix(envUnpicked, bgMirror * chrome_tint, bgStrength);
        // Strongly anchor obsidian pillow value inside label_radius so bright silver text pops on EVERY slice
        vec3 darkPillow = vec3(0.052, 0.068, 0.098) + bgSoft * 0.055;
        ferroCol = mix(ferroCol, darkPillow, 0.78 * labelZone * (1.0 - fresnel));
        ferroCol += oilCol * fresnel * oil_sheen * 0.48 * (1.0 - 0.50 * labelZone);
        // Crisp liquid mercury meniscus gleam along outer silhouette
        ferroCol += mix(chrome_tint, vec3(1.0), 0.55) * rimSlope * 0.62;

        // Magnetic valley trough between lobes (adapts smoothly to any count 2..12)
        float dDivArc = (halfW - abs(s.angle)) * rq;
        float valleyShadow = 1.0 - smoothstep(0.008, 0.048, dDivArc);
        float valleyRim = exp(-sq((dDivArc - 0.036) / 0.016)) * (1.0 - 0.65 * labelZone);
        ferroCol = mix(ferroCol, vec3(0.018, 0.025, 0.042), valleyShadow * 0.72);
        ferroCol += chrome_tint * valleyRim * 0.34;

        // Picked lobe: magnetizes into blazing high-key liquid quicksilver platinum!
        vec3 silverBase = mix(envPicked, mix(vec3(0.84, 0.90, 0.96), bgMirror, 0.24), 0.35);
        silverBase += oilCol * fresnel * oil_sheen * 0.26;
        // Electric accent plasma highlights along picked Rosensweig spike tips
        float tipZone = smoothstep(0.76, 1.05, rq / max(outerR, 0.1));
        silverBase += accent * tipZone * (0.28 + 0.35 * fresnel);
        // Keep picked liquid chrome reliably bright over both #000000 and #ffffff for obsidian text_picked
        silverBase = clamp(silverBase, vec3(0.64, 0.74, 0.84), vec3(1.0, 1.0, 1.0));
        // Subtle dark metallic crease along picked lobe boundary for crisp separation
        silverBase = mix(silverBase, vec3(0.18, 0.26, 0.36), valleyShadow * 0.45);

        vec3 metalCol = mix(ferroCol, silverBase, h);

        // Mouse proximity plasma shimmer along the magnetically stretched meniscus
        float mNear = exp(-length(q - mouseQ) * 2.6) * mWeight;
        metalCol += accent * mNear * (0.18 + 0.42 * rimSlope);

        lay(o, metalCol, fluidMask);
    }

    // 3. Machined dark-gunmetal electromagnet solenoid hub (0.0..0.402) - solid high-contrast center
    float hubMask = cover(dInnerRim);
    if (hubMask > 0.001) {
        // Chamfered chrome induction collar (0.354..0.402)
        float colT = clamp((rq - hubCoreR) / max(innerRimR - hubCoreR, 0.001), 0.0, 1.0);
        float colCurve = sin(colT * 3.14159265);
        float collarSpec = pow(max(0.5 + 0.5 * cos(ang * 2.0 - 0.85), 0.0), 3.0);
        vec3 collarCol = mix(vec3(0.16, 0.21, 0.28), chrome_tint, 0.38 + 0.34 * colCurve);
        collarCol += vec3(0.88, 0.95, 1.0) * collarSpec * 0.28 * colCurve;

        // Brushed obsidian-titanium electromagnet center core (0.0..0.354)
        float coreMask = cover(dHubCore);
        float latheRing = sin(rq * 170.0) * 0.025;
        float brushedAniso = pow(max(0.5 + 0.5 * cos(ang * 2.0 + 0.55), 0.0), 4.0) * 0.055;
        vec3 coreCol = vec3(0.058, 0.072, 0.098) * (0.94 + latheRing) + vec3(0.18, 0.24, 0.32) * brushedAniso;
        // Subtle recessed inner ring marking coil chamber
        float coilGroove = 1.0 - smoothstep(max(0.004, px), max(0.011, px * 2.5), abs(rq - 0.305));
        coreCol = mix(coreCol, vec3(0.02, 0.03, 0.045), coilGroove * 0.65);

        vec3 hubCol = mix(collarCol, coreCol, coreMask);
        float rimLine = 1.0 - smoothstep(max(0.004, px), max(0.010, px * 2.2), abs(rq - hubCoreR));
        hubCol = mix(hubCol, chrome_tint * 0.9, rimLine * 0.75);

        lay(o, hubCol, hubMask);
    }

    // 4. Electromagnetic induction progress arc nested cleanly inside the chrome collar
    float progCov = progress_arc(p, 0.378 * oscale, 0.019 * oscale);
    if (progCov > 0.001) {
        vec3 progCol = mix(accent, vec3(0.92, 0.99, 1.0), 0.35);
        lay(o, progCol, progCov);
        o.rgb += accent * progCov * 0.34 * fadeOut * openVis;
    }

    // 5. Electric magnetic-field corona pulsing along picked Rosensweig spikes
    float spikeAura = (1.0 - smoothstep(0.0, 0.22, max(dFluid, 0.0))) * hPop * fadeOut * openVis;
    if (spikeAura > 0.001) {
        vec3 coronaCol = mix(accent, chrome_tint, 0.25);
        o.rgb += coronaCol * spikeAura * 0.42;
    }

    return o;
}
