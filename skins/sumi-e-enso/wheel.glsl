float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, v.x + (v.x >= 0.0 ? 1e-6 : -1e-6));
}

mat2 rot2(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, -s, s, c);
}

// Handmade Echizen washi rice paper texture with organic mulberry kozo fibers
vec3 washi_surface(vec2 p, float baseN) {
    vec2 p1 = rot2(0.45) * p;
    vec2 p2 = rot2(-0.82) * p;
    float kozo1 = smoothstep(0.72, 0.92, noise(vec2(p1.x * 6.0, p1.y * 54.0)));
    float kozo2 = smoothstep(0.74, 0.93, noise(vec2(p2.x * 48.0, p2.y * 7.5)));
    float tooth = (noise(p * 44.0) - 0.5) * 0.036;
    vec3 col = paper_col + vec3(tooth, tooth * 0.96, tooth * 0.88);
    // Subtle warm mulberry deckle fibers & faint tea-aged clouding
    col = mix(col, paper_col * vec3(1.03, 1.01, 0.97), (kozo1 + kozo2) * 0.28);
    col = mix(col, paper_col * vec3(0.94, 0.90, 0.83), clamp((baseN - 0.42) * 0.45, 0.0, 0.35));
    return clamp(col, 0.0, 1.0);
}

// Carved Japanese Vermilion Hanko (Rakkan) square chop seal stamp
float hanko_seal_mask(vec2 q, float halfSize) {
    vec2 a = abs(q);
    float dBox = max(a.x, a.y) - halfSize;
    float outer = cover(dBox);
    if (outer <= 0.001) {
        return 0.0;
    }
    // Slight organic hand-carved irregularity on the square seal frame
    vec2 u = q / max(halfSize, 0.0001); // -1..1 inside seal
    float border = smoothstep(0.76, 0.82, max(abs(u.x), abs(u.y)));

    // Stylized geometric tensho seal-script negative-space strokes carved inside the chop
    float vBar = 1.0 - smoothstep(0.09, 0.15, abs(u.x));
    float hTop = (1.0 - smoothstep(0.08, 0.14, abs(u.y - 0.42))) * (1.0 - smoothstep(0.55, 0.62, abs(u.x)));
    float hMid = (1.0 - smoothstep(0.08, 0.14, abs(u.y + 0.02))) * (1.0 - smoothstep(0.48, 0.56, abs(u.x)));
    float hBot = (1.0 - smoothstep(0.08, 0.14, abs(u.y + 0.44))) * (1.0 - smoothstep(0.58, 0.66, abs(u.x)));
    float sideL = (1.0 - smoothstep(0.08, 0.14, abs(u.x + 0.46))) * smoothstep(-0.46, -0.38, u.y) * (1.0 - smoothstep(0.02, 0.10, u.y));
    float sideR = (1.0 - smoothstep(0.08, 0.14, abs(u.x - 0.46))) * smoothstep(-0.04, 0.04, u.y) * (1.0 - smoothstep(0.40, 0.48, u.y));
    float glyph = clamp(max(max(vBar, max(hTop, hMid)), max(hBot, max(sideL, sideR))), 0.0, 1.0);

    // Classic red-ground Shu-bun seal with carved white strokes & porous cinnabar stamp grain
    float inkCarve = max(border, 1.0 - glyph * 0.86);
    float stampPores = smoothstep(0.18, 0.42, noise(u * 9.5 + vec2(4.2, 1.9)));
    return outer * inkCarve * (0.72 + 0.28 * stampPores);
}

vec3 ground(vec2 p) {
    float r = length(p);
    float paperFbm = fbm(p * 3.8);
    vec3 col = washi_surface(p, paperFbm);

    // Distant misty Sumi-e mountain ink-wash bands across the hanging scroll background
    float ridge1 = -0.35 + 0.18 * sin(p.x * 1.9 + 0.6) + 0.08 * sin(p.x * 4.2 - 0.4);
    float ridge2 = -0.58 + 0.14 * cos(p.x * 2.4 - 0.9) + 0.05 * sin(p.x * 5.6);
    float mtn1 = (1.0 - smoothstep(ridge1 - 0.04, ridge1 + 0.06, p.y)) * smoothstep(ridge1 - 0.55, ridge1 - 0.02, p.y);
    float mtn2 = (1.0 - smoothstep(ridge2 - 0.03, ridge2 + 0.05, p.y)) * smoothstep(ridge2 - 0.45, ridge2 - 0.02, p.y);

    vec3 inkMist = mix(sumi_col, vec3(0.24, 0.25, 0.27), 0.42);
    col = mix(col, inkMist, mtn1 * 0.14 + mtn2 * 0.22);

    // Soft aged scroll tea-wash edge vignette
    float vig = smoothstep(0.45, 1.52, r);
    col = mix(col, col * vec3(0.91, 0.87, 0.79), vig * 0.55);

    return clamp(col, 0.0, 1.0);
}

vec4 wheel(vec2 p) {
    float r = length(p);
    if (r > 1.68) {
        return vec4(0.0);
    }

    float openC = clamp(open, 0.0, 1.0);
    float scaleOpen = max(open, 0.001);
    float fadeOut = 1.0 - smoothstep(1.42, 1.65, r);
    float turn = (1.0 - open) * 0.6283;
    float cnt = max(count, 2.0);
    float t = time * speed;

    vec4 o = vec4(0.0);

    vec2 ps = p / mix(0.32, 1.0, scaleOpen);
    float rs = length(ps);
    float theta = safe_atan(ps);
    vec2 angUV = vec2(cos(theta), sin(theta));
    float paperFbm = fbm(ps * 4.2);

    Slice s = slice_at(ps, turn);
    float halfW = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / halfW, 0.0, 1.0);
    float h = clamp(s.heat, 0.0, 1.0);
    float hSpring = max(s.heat, 0.0);
    // Seam-safe hover pop: strictly 0.0 at slice dividers
    float seamTaper = cos(u * 1.5707963);
    float hoverPop = hSpring * 0.055 * seamTaper;

    // 1. Soft deckle-edged handmade washi rice-paper shadow on the desktop
    float deckleUndul = 0.028 * sin(theta * 3.0 + 0.8) + 0.018 * cos(theta * 5.0 - 1.1)
                      + (noise(angUV * 12.0) - 0.5) * 0.032;
    float rDeckle = 1.075 + deckleUndul + hoverPop;
    float dShad = length(ps - vec2(0.022, -0.034)) - (rDeckle + 0.01);
    lay(o, vec3(0.08, 0.07, 0.06), (1.0 - smoothstep(-0.04, 0.14, dShad)) * 0.40 * openC * fadeOut);

    // 2. Deckle-Edged Washi Rice-Paper Medallion Base (solid warm backing for >14:1 contrast!)
    float dPaper = rs - rDeckle;
    // Micro torn-fiber feathering along the handmade paper edge
    float edgeFuzz = (noise(ps * 38.0) - 0.5) * 0.014;
    float paperMask = cover(dPaper + edgeFuzz) * openC;

    vec3 paperTone = washi_surface(ps, paperFbm);
    vec3 coolInk = mix(sumi_col, vec3(0.14, 0.16, 0.19), 0.25);

    if (paperMask > 0.001) {
        vec3 baseCol = paperTone;

        // Whisper-soft smoky sumi ink-wash watercolor bleed clouds on the outer margin
        float washCloud = smoothstep(0.76, 1.04, rs) * (0.45 + 0.55 * paperFbm);
        baseCol = mix(baseCol, mix(paperTone, coolInk, 0.16), washCloud * ink_bleed * 0.72);

        // Organic mouse-reactive wet sumi ink-wash bloom (nijimi capillary puddle)
        float mDist = length(ps - mouse);
        float mEdgeNoise = (noise(ps * 14.0 + vec2(t * 0.12, -t * 0.08)) - 0.5) * 0.08;
        float mPuddle = mouse_on * (1.0 - smoothstep(0.05, 0.34 + mEdgeNoise, mDist));
        float mTideline = mouse_on * exp(-sq((mDist - (0.26 + mEdgeNoise)) / 0.035));
        baseCol = mix(baseCol, mix(paperTone, coolInk, 0.14), (mPuddle * 0.55 + mTideline * 0.45) * ink_bleed);

        // Delicate hand-brushed calligraphic ink-tick dividers between slices (continuous in ps across seam)
        float distSeam = (halfW - abs(s.angle)) * rs;
        float seamWobble = (noise(ps * 16.0) - 0.5) * 0.0028;
        float tickMask = cover(distSeam - (0.0045 + seamWobble)) *
                         smoothstep(0.46, 0.52, rs) * (1.0 - smoothstep(0.82, 0.89, rs));
        float dryBreak = smoothstep(0.22, 0.68, noise(ps * 36.0));
        baseCol = mix(baseCol, coolInk, tickMask * (0.42 + 0.35 * dryBreak));

        // Picked slice: dramatic wet Sumi-e ink-wash brush sweep with ragged capillary bleed halo!
        if (h > 0.001) {
            float brushEdgeN = (noise(vec2(rs * 18.0, s.angle * 16.0)) - 0.5) * 0.045;
            float inSliceWash = (1.0 - smoothstep(0.86 + brushEdgeN, 0.985, u)) *
                                smoothstep(0.415, 0.46 + brushEdgeN, rs) *
                                (1.0 - smoothstep(0.95 + hoverPop + brushEdgeN, 1.03 + hoverPop, rs));
            // Wet capillary bleed halo slightly outside the dark ink sweep (strictly 0 at divider u=1)
            float washBleed = (1.0 - smoothstep(0.88, 0.995, u)) *
                              smoothstep(0.39, 0.48, rs) *
                              (1.0 - smoothstep(0.98 + hoverPop, 1.07 + hoverPop, rs));
            // Subtle darker watercolor tideline + translucent inner ink modulation
            float inkDensity = 0.86 + 0.14 * paperFbm;
            vec3 wetSumi = mix(coolInk * 1.18, sumi_col, inkDensity);
            // Subtle dry-brush paper teeth peeking only near the extreme outer sweep edge
            float outerDry = smoothstep(0.86, 0.99, rs) * smoothstep(0.52, 0.82, noise(vec2(rs * 42.0, s.angle * 9.0)));
            wetSumi = mix(wetSumi, paperTone, outerDry * 0.25 * dry_brush);

            baseCol = mix(baseCol, mix(paperTone, coolInk, 0.34), washBleed * h * ink_bleed * 0.85);
            baseCol = mix(baseCol, wetSumi, inSliceWash * h * 0.96);
        }

        // Subtle darkened deckle paper rim
        float rimAge = smoothstep(rDeckle - 0.045, rDeckle, rs);
        baseCol = mix(baseCol, paperTone * vec3(0.86, 0.81, 0.73), rimAge * 0.65);

        lay(o, clamp(baseCol, 0.0, 1.0), paperMask * 0.98);
    }

    // 3. Hand-Brushed Japanese Sumi-e Enso Calligraphy Ring (continuous in angle, ZERO s.id seam!)
    // Brush begins thick & wet near upper-left (gapAngle = 2.28), sweeps clockwise, tapers to dry-brush kasure!
    float gapAngle = 2.28 - 0.05 * sin(t * 0.4);
    float cwFromStart = fract((gapAngle - theta) / TAU); // 0.0 = start of brush, 1.0 = wispy tail before Zen gap
    // Leave authentic open Zen Enso gap between 0.92 and 1.00 (and soft wet entry 0.00..0.04)
    float strokeEnv = smoothstep(0.015, 0.065, cwFromStart) * (1.0 - smoothstep(0.84, 0.955, cwFromStart));

    if (strokeEnv > 0.001) {
        // Organic hand-drawn brush center path & natural wrist pressure thickness taper
        float pathWobble = 0.022 * sin(cwFromStart * TAU * 1.0 + 0.5)
                         + 0.014 * cos(cwFromStart * TAU * 2.0 - 0.9)
                         + 0.008 * sin(cwFromStart * TAU * 3.0 + 1.4);
        float rEnso = 0.925 + pathWobble + hoverPop * 0.75;

        // Thick wet brush load at start (0.115), gracefully thinning toward the tail (0.042)
        float brushHalfW = mix(0.112, 0.038, pow(max(cwFromStart, 0.0), 0.78))
                         * (0.90 + 0.14 * sin(cwFromStart * 14.0 + 0.4));
        float dr = rs - rEnso;
        float uBrush = dr / max(brushHalfW, 0.001); // -1..1 across brush width

        // Wet ink-wash bleed halo (nijimi) strongest on the saturated first half of the stroke
        float wetness = 1.0 - smoothstep(0.12, 0.72, cwFromStart);
        float bleedNoise = (noise(angUV * 16.0 + ps * 8.0) - 0.5) * 0.35;
        float nijimi = exp(-sq(max(abs(uBrush) - 0.78, 0.0) * 1.85)) * wetness * ink_bleed * strokeEnv;
        float nijimiEdge = smoothstep(0.25, 0.75, 0.5 + bleedNoise);
        lay(o, mix(coolInk, paperTone, 0.55), nijimi * (0.28 + 0.16 * nijimiEdge) * openC * fadeOut);

        // Organic tapering dry-brush bristle streaks (kasure / flying white)
        // Bristle hairs run tangentially along the sweep (high frequency in radial dr, smooth along sweep)
        float bristleCoord = dr * 115.0 + 4.5 * sin(cwFromStart * 19.0);
        float bristle1 = noise(vec2(bristleCoord, cwFromStart * 7.5));
        float bristle2 = noise(vec2(bristleCoord * 2.1 + 7.3, cwFromStart * 13.0));
        float bristles = bristle1 * 0.62 + bristle2 * 0.38;

        // Dryness ramps up along the tail AND along the outer feathered edges of the brush
        float edgeDry = sq(clamp(abs(uBrush), 0.0, 1.2));
        float tailDry = pow(max(cwFromStart, 0.0), 1.35) * 0.72 * dry_brush;
        float dryThresh = clamp(0.16 + tailDry + edgeDry * 0.52 * dry_brush, 0.0, 0.92);

        float strokeBody = 1.0 - smoothstep(0.76, 1.14, abs(uBrush) + (bristles - 0.5) * 0.36);
        float kasureMask = smoothstep(dryThresh - 0.14, dryThresh + 0.12, bristles);
        // Wet beginning stays solid carbon-black; tail breaks apart into crisp individual bristle streaks!
        float inkAlpha = strokeBody * mix(1.0, kasureMask, smoothstep(0.08, 0.58, cwFromStart) * 0.92 + edgeDry * 0.65);
        inkAlpha *= strokeEnv * openC * fadeOut;

        if (inkAlpha > 0.002) {
            // Deep carbon-sumi core with slight blue-black undertone where wet ink pools
            vec3 ensoCol = mix(coolInk, sumi_col, 0.55 + 0.45 * wetness);
            // Subtle glossy wet-ink sheen on the wet first half of the Enso
            float wetGloss = wetness * (1.0 - abs(uBrush)) * (0.5 + 0.5 * paperFbm);
            ensoCol += vec3(0.06, 0.065, 0.075) * wetGloss;
            // On picked slice, keep Enso subtly blended so the vermilion chop pops cleanly
            lay(o, clamp(ensoCol, 0.0, 1.0), clamp(inkAlpha * 0.94, 0.0, 0.96));
        }
    }

    // 4. Iconic Carved Vermilion Hanko Seal Stamp (Rakkan) on Picked Slice!
    if (seal_on && h > 0.02) {
        // Place the carved square seal stamp cleanly at the outer-right crest of the picked slice
        float sealAngle = min(halfW * 0.44, 0.24);
        vec2 sealCenter = vec2(0.915 + hSpring * 0.030, sealAngle * 0.915);
        vec2 sliceLocal = vec2(rs, s.angle * rs);
        // Slight authentic hand-stamped tilt
        vec2 qSeal = rot2(0.09) * (sliceLocal - sealCenter);
        float sealM = hanko_seal_mask(qSeal, 0.088) * h * openC * fadeOut;
        if (sealM > 0.001) {
            // Authentic slightly textured cinnabar-vermilion seal paste
            vec3 cinnabar = mix(accent, vec3(0.72, 0.11, 0.08), 0.22 * noise(qSeal * 48.0));
            // Subtle white halo outline so the seal reads sharply even over dark Enso brush ink!
            float sealBack = cover(max(abs(qSeal.x), abs(qSeal.y)) - 0.098) * h * openC * fadeOut;
            lay(o, paperTone, sealBack * 0.88);
            lay(o, cinnabar, sealM * 0.96);
        }
    }

    // 5. Progress Arc: flowing vermilion cinnabar lacquer brush stroke at r = 0.425
    float progHair = cover(abs(rs - 0.425) - 0.015) * openC;
    lay(o, coolInk, progHair * 0.18);
    float pArc = progress_arc(ps, 0.425, 0.013) * openC;
    if (pArc > 0.001) {
        float brushTex = 0.78 + 0.22 * noise(angUV * 12.0 + vec2(rs * 42.0, 1.7));
        vec3 lacqCol = mix(accent * 0.85, accent * 1.15, brushTex);
        lay(o, clamp(lacqCol, 0.0, 1.0), pArc * 0.95);
    }

    // 6. Center Serene Washi Meditation Medallion (r <= 0.40, strictly independent of s.id!)
    float dCenter = rs - 0.398;
    float centerMask = cover(dCenter) * openC;
    if (centerMask > 0.001) {
        vec3 cWashi = paperTone * vec3(1.01, 1.005, 0.99);
        // Delicate hand-brushed circular sumi hairline ring framing the center
        float ringWob = 0.006 * sin(theta * 3.0 - 0.6) + 0.003 * cos(theta * 7.0);
        float cRingD = abs(rs - (0.386 + ringWob)) - 0.0065;
        float cRingDry = 0.62 + 0.38 * noise(angUV * 10.0 + vec2(rs * 36.0, 3.3));
        float cRing = cover(cRingD) * cRingDry;
        // Whisper-soft inner ink-wash mist right inside the brushed rim
        float cMist = smoothstep(0.30, 0.388, rs) * (0.45 + 0.55 * paperFbm) * ink_bleed;
        cWashi = mix(cWashi, mix(paperTone, coolInk, 0.14), cMist * 0.65);
        cWashi = mix(cWashi, sumi_col, cRing * 0.86);
        lay(o, clamp(cWashi, 0.0, 1.0), centerMask);
    }

    // Gentle warm vermilion breath around the picked slice outer crest
    float pickMist = exp(-sq(rs - 0.94) * 90.0) * h * seamTaper * openC * fadeOut;
    o.rgb += accent * pickMist * 0.10;

    return o;
}
