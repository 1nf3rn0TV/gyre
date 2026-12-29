float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, (abs(v.x) + abs(v.y) < 0.0001) ? 1.0 : v.x);
}

// Neutral photography studio cyclorama matching [page]
vec3 ground(vec2 p) {
    float r = length(p);
    vec2 softbox = normalize(vec2(-0.55, 0.78));
    float keyLight = dot(p, softbox) * 0.045;
    vec3 col = mix(vec3(0.925, 0.914, 0.892), vec3(0.845, 0.831, 0.805), smoothstep(0.15, 1.85, r));
    col += vec3(keyLight);
    float tooth = (noise(p * 38.0) - 0.5) * 0.012;
    return clamp(col + vec3(tooth), 0.0, 1.0);
}

float sdRoundBox(vec2 p, vec2 b, float r) {
    vec2 d = abs(p) - b + vec2(r);
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

// Curated editorial Pantone studio chip pigment per card index
vec3 pantoneChip(float idx, float total) {
    float ph = idx / max(total, 1.0);
    // Harmonized museum-grade editorial swatch gamut blending accent & warm_swatch
    vec3 c0 = accent;
    vec3 c1 = mix(accent, vec3(0.14, 0.48, 0.46), 0.78);
    vec3 c2 = vec3(0.24, 0.46, 0.34);
    vec3 c3 = vec3(0.76, 0.58, 0.20);
    vec3 c4 = warm_swatch;
    vec3 c5 = vec3(0.46, 0.24, 0.44);
    float s = ph * 6.0;
    vec3 col = c0;
    if (s < 1.0) {
        col = mix(c0, c1, s);
    } else if (s < 2.0) {
        col = mix(c1, c2, s - 1.0);
    } else if (s < 3.0) {
        col = mix(c2, c3, s - 2.0);
    } else if (s < 4.0) {
        col = mix(c3, c4, s - 3.0);
    } else if (s < 5.0) {
        col = mix(c4, c5, s - 4.0);
    } else {
        col = mix(c5, c0, s - 5.0);
    }
    return clamp(col, 0.0, 1.0);
}

// Physical Pantone swatch card SDF with crisp stepped outer index tab silhouette
float sdSwatchCard(vec2 lp, float halfW, float yBot, float yTop) {
    float mainH = 0.5 * (yTop - yBot);
    float mainCy = 0.5 * (yTop + yBot);
    // Main coated card body
    float dMain = sdRoundBox(lp - vec2(0.0, mainCy), vec2(halfW, mainH), 0.018);
    // Stepped outer index tab protruding cleanly on clockwise half of card tip
    float tabW = halfW * 0.48;
    float tabCx = halfW - tabW;
    float tabTop = yTop + 0.052;
    float tabBot = yTop - 0.040;
    float dTab = sdRoundBox(lp - vec2(tabCx, 0.5 * (tabTop + tabBot)), vec2(tabW, 0.5 * (tabTop - tabBot)), 0.014);
    return min(dMain, dTab);
}

// Shade a single physical Pantone swatch card cleanly in its local frame
void drawSwatchCard(
    inout vec4 o,
    vec2 lp,
    float cardIdx,
    float hi,
    float halfW,
    float slideAmt,
    float alphaMul,
    float px,
    float paperNoise,
    vec2 lightLocal
) {
    float yBot = 0.17;
    float yTop = 0.965 + slideAmt;

    // 1. Crisp unified-direction studio drop shadow cast onto underlying cards/desktop
    vec2 shOff = -lightLocal * (0.024 * (1.0 + 0.85 * hi));
    float dSh = sdSwatchCard(lp - shOff, halfW, yBot, yTop);
    float shBlur = mix(0.022, 0.042, hi);
    float shCov = (1.0 - smoothstep(-0.004, shBlur, dSh)) * (0.24 + 0.14 * hi);
    lay(o, vec3(0.06, 0.07, 0.09), shCov * alphaMul);

    // 2. Physical card silhouette
    float dCard = sdSwatchCard(lp, halfW, yBot, yTop);
    float cardCov = cover(dCard);
    if (cardCov <= 0.001) {
        return;
    }

    vec3 inkCol = vec3(0.10, 0.12, 0.15);
    vec3 chipCol = pantoneChip(cardIdx, count);
    // Hero picked flood color: rich deep Pantone accent (>8:1 contrast with white text_picked)
    vec3 heroFill = mix(accent, chipCol * 0.72, 0.18);
    // Keep hero fill comfortably deep for effortless white text legibility
    float heroLum = dot(heroFill, vec3(0.2126, 0.7152, 0.0722));
    heroFill *= clamp(0.14 / max(heroLum, 0.14), 0.52, 1.0);

    // Clean studio coated-paper base
    float sheen = dot(lp - vec2(0.0, 0.60), lightLocal) * 0.028;
    vec3 col = clamp(card_paper + vec3(paperNoise + sheen), 0.0, 1.0);

    // Outer Pantone color chip band (y = 0.805 + slideAmt .. top of stepped tab)
    float chipBorder = 0.020;
    float chipBot = 0.805 + slideAmt;
    float dChipBox = sdRoundBox(
        lp - vec2(0.0, 0.5 * (yTop + 0.055 + chipBot)),
        vec2(max(halfW - chipBorder, 0.04), 0.5 * (yTop + 0.055 - chipBot)),
        0.008
    );
    float chipMask = cover(max(dChipBox, dCard + chipBorder * 0.85));
    col = mix(col, chipCol, chipMask);

    // Picked swatch card: crisp full-height Pantone hero color flood framed by clean white studio border
    if (hi > 0.001) {
        float heroBot = 0.445 + slideAmt * 0.55;
        float dHero = sdRoundBox(
            lp - vec2(0.0, 0.5 * (yTop + 0.048 + heroBot)),
            vec2(max(halfW - chipBorder, 0.04), 0.5 * (yTop + 0.048 - heroBot)),
            0.010
        );
        float heroMask = cover(max(dHero, dCard + chipBorder * 0.85)) * hi;
        // Subtle matte ink texture inside picked Pantone chip
        vec3 heroShaded = heroFill + vec3(paperNoise * 0.65 + sheen * 0.45);
        col = mix(col, clamp(heroShaded, 0.0, 1.0), heroMask);
    }

    // Minimal Pantone registration hairlines (cleanly outside the label bed!)
    if (reg_marks) {
        float ruleY = 0.786 + slideAmt;
        float ruleX = step(abs(lp.x), halfW - chipBorder * 1.15);
        float ruleLine = (1.0 - smoothstep(0.0018, 0.0038 + px, abs(lp.y - ruleY))) * ruleX;
        vec3 ruleCol = mix(inkCol, vec3(0.95, 0.96, 0.98), hi);
        col = mix(col, ruleCol, ruleLine * (0.28 + 0.24 * hi));

        // Tiny Pantone formula-code hairline micro-bar near bottom of card face (clear of label)
        float codeY = 0.472 + slideAmt * 0.4;
        float codeBar = (1.0 - smoothstep(0.0016, 0.0034 + px, abs(lp.y - codeY)))
            * smoothstep(-halfW + 0.032, -halfW + 0.038, lp.x)
            * (1.0 - smoothstep(-halfW + 0.095, -halfW + 0.102, lp.x));
        col = mix(col, ruleCol, codeBar * (0.34 + 0.26 * hi));

        // Crisp registration corner tick on stepped tab
        float tabTick = (1.0 - smoothstep(0.0018, 0.0038 + px, abs(lp.y - (yTop + 0.012))))
            * smoothstep(halfW * 0.18, halfW * 0.22, lp.x)
            * (1.0 - smoothstep(halfW * 0.65, halfW * 0.70, lp.x));
        col = mix(col, vec3(1.0), tabTick * 0.45);
    }

    // Crisp physical paper edge bevel (bright top-left catchlight, cool studio border outline)
    float edgeBand = 1.0 - smoothstep(0.001, 0.008 + px, abs(dCard));
    float borderDark = 1.0 - smoothstep(0.0, 0.0045 + px, abs(dCard));
    col = mix(col, vec3(1.0), edgeBand * 0.24);
    col = mix(col, inkCol, borderDark * 0.32);

    lay(o, col, cardCov * alphaMul);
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

    // Exact match to [wheel]: open_turn = 0.4712, twist = 0.0
    float turn = (1.0 - open) * 0.4712;
    Slice s = slice_at(p, turn);

    vec2 q = p / max(openBloom, 0.08);
    float qr = length(q);
    float qa = safe_atan(q);

    // Continuous wheel angle shared by all cards -> 100% seam-free across every divider!
    float wheelAng = s.angle + s.id * s.width;

    // Adaptive Pantone card half-width cleanly tailored for count 2..12
    float adjChord = 2.0 * 0.66 * sin(min(0.5 * s.width, 1.55));
    float halfW = clamp(0.55 * adjChord, 0.145, 0.260);
    float paperNoise = (noise(q * 48.0) - 0.5) * 0.011;

    vec2 mCap = mouse / max(length(mouse), 1.0);
    vec2 rawLamp = normalize(vec2(-0.55, 0.75)) + mCap * (0.34 * clamp(mouse_on, 0.0, 1.0));
    vec2 studioLamp = rawLamp / max(length(rawLamp), 0.0001);
    vec2 rHat = q / max(qr, 0.0001);
    vec2 tHat = vec2(rHat.y, -rHat.x);

    vec4 o = vec4(0.0);

    // Ambient studio floor shadow beneath the whole fan deck
    float deckSh = exp(-sq(max(length(q + studioLamp * 0.036) - 0.96, 0.0) / 0.12)) * (1.0 - smoothstep(0.92, 1.48, qr));
    lay(o, vec3(0.05, 0.06, 0.08), deckSh * 0.22 * fadeOut * appear);

    // Pass 1: Physical shingled Pantone fan deck in true layered card order
    float maxHeat = 0.0;
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float fi = float(i);
        float hi = clamp(heat(fi), 0.0, 1.0);
        maxHeat = max(maxHeat, hi);
        float angI = wheelAng - fi * s.width;
        float ca = cos(angI);
        float sa = sin(angI);
        vec2 lpI = vec2(qr * sa, qr * ca);
        // Quick radial/hemisphere reject for cards on the opposite side
        if (lpI.y < -0.10 || abs(lpI.x) > halfW + 0.14) {
            continue;
        }
        // Exact fixed world basis (cardX, cardY) of card i for unified studio lighting & shadows
        vec2 cardY = rHat * ca - tHat * sa;
        vec2 cardX = tHat * ca + rHat * sa;
        vec2 lightLocal = vec2(dot(studioLamp, cardX), dot(studioLamp, cardY));
        float slideAmt = hi * 0.095 * card_lift;
        drawSwatchCard(o, lpI, fi, hi, halfW, slideAmt, appear, px, paperNoise, lightLocal);
    }

    // Pass 2: Picked card(s) smoothly lift above overlapping neighbors with crisp outward slide
    if (maxHeat > 0.001) {
        for (int i = 0; i < 12; i++) {
            if (float(i) >= count) {
                break;
            }
            float fi = float(i);
            float hi = clamp(heat(fi), 0.0, 1.0);
            if (hi <= 0.001) {
                continue;
            }
            float angI = wheelAng - fi * s.width;
            float ca = cos(angI);
            float sa = sin(angI);
            vec2 lpI = vec2(qr * sa, qr * ca);
            if (lpI.y < -0.10 || abs(lpI.x) > halfW + 0.14) {
                continue;
            }
            vec2 cardY = rHat * ca - tHat * sa;
            vec2 cardX = tHat * ca + rHat * sa;
            vec2 lightLocal = vec2(dot(studioLamp, cardX), dot(studioLamp, cardY));
            float slideAmt = hi * 0.095 * card_lift;
            float liftAlpha = smoothstep(0.0, 0.18, hi) * appear;
            drawSwatchCard(o, lpI, fi, hi, halfW, slideAmt, liftAlpha, px, paperNoise, lightLocal);
        }
    }

    // 3. Machined Chicago-Screw Hub Collar & Matte Pantone Cover Medallion (r = 0.0..0.432)
    // Soft hub drop shadow onto fanned cards
    float hubSh = exp(-sq(max(length(q + studioLamp * 0.022) - 0.422, 0.0) / 0.032)) * (1.0 - smoothstep(0.40, 0.58, qr));
    lay(o, vec3(0.04, 0.05, 0.07), hubSh * 0.34 * appear);

    // Satin brushed-aluminum washer ring (r = 0.402..0.432, completely outside 0.0..0.40 center text bed)
    float dWasher = qr - 0.432;
    float washerCov = cover(dWasher);
    if (washerCov > 0.001) {
        float brush = 0.5 + 0.5 * cos(qa * 2.0 - 1.15);
        float fineRing = sin(qr * 340.0) * 0.015;
        vec3 metal = mix(vec3(0.70, 0.72, 0.75), vec3(0.92, 0.93, 0.95), brush) + vec3(fineRing);
        float rimBevel = 1.0 - smoothstep(0.002, 0.007 + px, abs(qr - 0.428));
        metal = mix(metal, vec3(0.28, 0.31, 0.36), rimBevel * 0.55);
        lay(o, clamp(metal, 0.0, 1.0), washerCov * appear);
    }

    // Calm matte charcoal-black Pantone cover medallion (r = 0.0..0.402, >16:1 contrast for text_center)
    float dHub = qr - 0.402;
    float hubCov = cover(dHub);
    if (hubCov > 0.001) {
        float centerSheen = dot(q, studioLamp) * 0.025;
        vec3 coverCol = vec3(0.095, 0.106, 0.128) + vec3(centerSheen + paperNoise * 0.4);
        // Subtle Pantone cover inner hairline rule at perimeter
        float innerRule = 1.0 - smoothstep(0.0016, 0.0038 + px, abs(qr - 0.388));
        coverCol = mix(coverCol, vec3(0.36, 0.40, 0.46), innerRule * 0.36);
        lay(o, clamp(coverCol, 0.0, 1.0), hubCov * appear);
    }

    // 4. Integrated Progress Arc seated cleanly inside the brushed binding collar
    float prog = progress_arc(p, 0.417 * openBloom, 0.016 * openBloom);
    if (prog > 0.001) {
        vec3 progCol = mix(accent, vec3(0.95, 0.97, 1.0), 0.25);
        lay(o, progCol, prog * appear);
    }

    return o;
}
