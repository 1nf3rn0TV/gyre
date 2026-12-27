vec3 ground(vec2 p) {
    vec3 base = vec3(0.115, 0.140, 0.105);
    float rad = length(p);
    vec3 col = mix(base * 1.18, base * 0.76, smoothstep(0.1, 1.4, rad));
    vec2 g = abs(fract(p * 18.0 + 0.5) - 0.5);
    float grid = 1.0 - smoothstep(0.015, 0.045, min(g.x, g.y));
    col += vec3(0.025, 0.035, 0.020) * grid;
    return col;
}

float sdChamferBox(vec2 p, vec2 b, float r_std, float r_br) {
    float cr = (p.x > 0.0 && p.y < 0.0) ? r_br : r_std;
    vec2 q = abs(p) - b + vec2(cr);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - cr;
}

float sdSegment(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float denom = max(dot(ba, ba), 0.0001);
    float h = clamp(dot(pa, ba) / denom, 0.0, 1.0);
    return length(pa - ba * h);
}

vec2 shellGrad(vec2 p) {
    float e = 0.004;
    float gx = sdChamferBox(p + vec2(e, 0.0), vec2(1.13, 1.13), 0.15, 0.46)
             - sdChamferBox(p - vec2(e, 0.0), vec2(1.13, 1.13), 0.15, 0.46);
    float gy = sdChamferBox(p + vec2(0.0, e), vec2(1.13, 1.13), 0.15, 0.46)
             - sdChamferBox(p - vec2(0.0, e), vec2(1.13, 1.13), 0.15, 0.46);
    vec2 g = vec2(gx, gy);
    float len = length(g);
    return len > 0.00001 ? g / len : vec2(0.0, 1.0);
}

float bayer4(vec2 cell) {
    float x = mod(floor(cell.x), 4.0);
    float y = mod(floor(cell.y), 4.0);
    float x0 = mod(x, 2.0);
    float y0 = mod(y, 2.0);
    float x1 = floor(x * 0.5);
    float y1 = floor(y * 0.5);
    float m0 = mod(x0 + y0, 2.0) * 2.0 + y0;
    float m1 = mod(x1 + y1, 2.0) * 2.0 + y1;
    return (m0 * 4.0 + m1 + 0.5) / 16.0;
}

float lcdInk(vec2 u, float turn, float sc, float open_clamped) {
    if (abs(u.x) > 0.875 || abs(u.y) > 0.875) {
        return 0.0;
    }

    float n_pix = 56.0;
    vec2 cell = floor(u * n_pix);
    vec2 uc = (cell + 0.5) / n_pix;
    float ru = length(uc);
    float dither = bayer4(cell);

    // Retro LCD boot wipe from top down as open goes 0 -> 1
    float wipe = 0.90 - open_clamped * 1.85;
    if (uc.y < wipe) {
        return 0.0;
    }

    Slice sl = slice_at(uc * sc, turn);
    float hl = clamp(sl.heat, 0.0, 1.0);
    float d_div = sin(max(sl.width * 0.5 - abs(sl.angle), 0.0)) * ru;
    float ink = 0.0;

    // Outer wheel ring and inner hub ring in crisp dark LCD ink
    if (abs(ru - 0.835) < 0.016) {
        ink = 1.0;
    }
    if (abs(ru - 0.395) < 0.015) {
        ink = 1.0;
    }

    // Slice body zone (adapts seamlessly to any count 2..12)
    if (ru > 0.395 && ru < 0.835) {
        if (d_div < 0.015) {
            ink = 1.0;
        }

        // Subtle outer dithered rim shading inside unpicked slices
        if (ru > 0.775 && dither < 0.32) {
            ink = max(ink, 0.68);
        }

        // Fine radial degree pips along outer wheel perimeter
        float tick_a = abs(mod(sl.angle + sl.width * 0.5, max(sl.width * 0.25, 0.05)) - sl.width * 0.125);
        if (ru > 0.785 && ru < 0.825 && tick_a * ru < 0.010) {
            ink = 1.0;
        }

        // Classic inverted LCD highlight when a slice is picked
        if (hl > 0.02) {
            float fill_thresh = hl * 1.06;
            float inside_frame = step(0.030, d_div) * step(0.415, ru) * step(ru, 0.810);
            float border_gap = step(0.016, d_div) * (1.0 - step(0.032, d_div));
            float picked_fill = step(dither * 0.82, fill_thresh) * inside_frame;
            if (picked_fill > 0.5) {
                ink = 1.0;
            }
            if (border_gap > 0.5 && hl > 0.5) {
                ink = 0.0;
            }
            // Animated corner pixel cursor chevrons on picked slice
            float pulse = step(0.0, sin(time * speed * 7.0));
            if (abs(sl.angle) < 0.045 && abs(ru - 0.445) < 0.018 && pulse > 0.5) {
                ink = 0.0;
            }
        }
    }

    // Center hub subtle dotted LCD reticle keeping 0..0.34 bright and crisp for text_center
    if (ru < 0.395) {
        float ang_u = atan(uc.x, uc.y + 0.00001);
        float dash_c = step(0.0, sin(ang_u * 16.0 + time * speed * 0.8));
        if (abs(ru - 0.315) < 0.010 && dash_c > 0.5) {
            ink = max(ink, 0.45);
        }
    }

    // Quantized dot-matrix progress arc integrated into the LCD layer
    float prog = progress_arc(uc * sc, 0.355 * sc, 0.020 * sc);
    if (prog > 0.35) {
        ink = 1.0;
    }

    // Decorative corner brackets in the square LCD margins outside the circular wheel
    if (ru > 0.865) {
        vec2 ac = abs(uc);
        float c_bar = step(0.75, max(ac.x, ac.y)) * step(0.68, min(ac.x, ac.y));
        float c_out = step(0.81, max(ac.x, ac.y)) * (1.0 - step(0.845, max(ac.x, ac.y)));
        if (c_bar * c_out > 0.5) {
            ink = max(ink, 0.78);
        }
        if (ac.x > 0.72 && ac.y > 0.72 && dither < 0.25 && ru > 0.92) {
            ink = max(ink, 0.42);
        }
    }

    return ink;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float open_clamped = clamp(open, 0.0, 1.0);
    float spring = max(open - 1.0, 0.0);
    float sc = max(0.001, mix(0.28, 1.0, smoothstep(0.0, 1.0, open_clamped)) + spring * 0.14);
    float fade_open = smoothstep(0.0, 0.20, open);
    float edge_fade = 1.0 - smoothstep(1.36, 1.64, r);

    vec2 q = p / sc;
    float turn = (1.0 - open) * 0.2618;
    Slice sw = slice_at(p, turn);
    float sw_heat = clamp(sw.heat, 0.0, 1.0);

    float d_shell = sdChamferBox(q, vec2(1.13, 1.13), 0.15, 0.46);
    float d_bezel = sdChamferBox(q, vec2(1.02, 1.02), 0.095, 0.33);
    float d_lcd = sdChamferBox(q, vec2(0.87, 0.87), 0.032, 0.032);

    // Soft cast desk shadow underneath chunky handheld shell
    float d_shad = sdChamferBox(q - vec2(0.025, -0.032), vec2(1.13, 1.13), 0.15, 0.46);
    float shad_a = (1.0 - smoothstep(-0.02, 0.20, d_shad)) * 0.46 * fade_open * edge_fade;
    lay(o, vec3(0.04, 0.05, 0.04), shad_a);

    // Chunky molded putty-grey ABS plastic handheld shell
    float shell_cov = cover(d_shell * sc) * fade_open;
    if (shell_cov > 0.001) {
        vec2 n = shellGrad(q);
        vec2 light_dir = normalize(vec2(-0.62, 0.78) + mouse * mouse_on * 0.18);
        float edge_bevel = smoothstep(-0.085, 0.0, d_shell);
        float bevel_lit = dot(n, light_dir) * edge_bevel;

        float grain = (noise(q * 65.0) - 0.5) * 0.035;
        vec3 plastic = shell_col + vec3(grain);
        plastic += vec3(0.16, 0.16, 0.14) * max(bevel_lit, 0.0);
        plastic -= vec3(0.24, 0.24, 0.22) * max(-bevel_lit, 0.0);

        // Subtle molded top groove bands
        float top_groove = smoothstep(0.006, 0.018, abs(q.y - 1.075));
        if (q.y > 1.05 && abs(q.x) < 0.86) {
            plastic *= mix(0.84, 1.0, top_groove);
        }

        // Signature diagonal recessed speaker grille slots on the bottom-right chamfer
        float slot_min = 1.0;
        for (int i = 0; i < 4; i++) {
            float fi = float(i);
            vec2 a = vec2(0.825 + fi * 0.052, -1.055 + fi * 0.052);
            vec2 b = vec2(0.890 + fi * 0.052, -0.990 + fi * 0.052);
            float ds = sdSegment(q, a, b) - 0.011;
            slot_min = min(slot_min, ds);
        }
        float slot_cov = cover(slot_min * sc);
        float slot_lip = cover((slot_min - 0.006) * sc) * (1.0 - slot_cov);
        plastic = mix(plastic, plastic * 0.36, slot_cov);
        plastic += vec3(0.10, 0.10, 0.09) * slot_lip * step(0.0, q.x - q.y - 1.72);

        // Subtle recessed seam around dark lens bezel
        float bezel_seam = 1.0 - smoothstep(0.0, 0.025, abs(d_bezel));
        plastic *= mix(1.0, 0.72, bezel_seam);

        lay(o, clamp(plastic, 0.0, 1.0), shell_cov);
    }

    // Dark charcoal recessed screen bezel
    float bezel_cov = cover(d_bezel * sc) * fade_open;
    if (bezel_cov > 0.001) {
        vec3 bcol = vec3(0.325, 0.335, 0.355);
        bcol += vec3(0.035) * (q.y * 0.5 - q.x * 0.35);
        float inner_step = 1.0 - smoothstep(0.0, 0.045, d_lcd);
        bcol *= mix(1.0, 0.72, inner_step);

        // Iconic twin retro magenta & navy bezel pin-stripes along top rim
        if (abs(q.x) < 0.86) {
            float strip1 = cover((abs(q.y - 0.962) - 0.009) * sc);
            float strip2 = cover((abs(q.y - 0.932) - 0.009) * sc);
            bcol = mix(bcol, vec3(0.52, 0.16, 0.36), strip1);
            bcol = mix(bcol, vec3(0.18, 0.22, 0.46), strip2);
        }

        // Tiny molded battery indicator recess and red LED on left bezel
        vec2 led_pos = vec2(-0.945, 0.18);
        float d_led = length(q - led_pos);
        float led_socket = cover((d_led - 0.034) * sc);
        bcol = mix(bcol, vec3(0.14, 0.14, 0.15), led_socket);
        float led_core = cover((d_led - 0.024) * sc);
        float led_pulse = 0.86 + 0.14 * sin(time * speed * 3.2) + 0.10 * sw_heat;
        vec3 led_rgb = mix(accent, vec3(1.0, 0.82, 0.78), 0.32 * (1.0 - smoothstep(0.0, 0.022, d_led)));
        bcol = mix(bcol, clamp(led_rgb * led_pulse, 0.0, 1.0), led_core);

        lay(o, clamp(bcol, 0.0, 1.0), bezel_cov);
        o.rgb += accent * exp(-d_led * 24.0) * 0.34 * led_pulse * bezel_cov * edge_fade;
    }

    // Olive-green reflective STN dot-matrix LCD panel
    float lcd_cov = cover(d_lcd * sc) * fade_open;
    if (lcd_cov > 0.001) {
        vec3 bg_tone = backlight ? mix(vec3(0.32, 0.90, 0.72), lcd_bg, 0.20) : lcd_bg;
        vec3 ink_tone = backlight ? vec3(0.025, 0.14, 0.12) : vec3(0.062, 0.205, 0.062);

        // Subtle reflective foil lighting + bezel cast shadow along top and left edges
        vec3 scr = bg_tone * (0.96 + 0.06 * (q.y - q.x));
        float top_shad = 1.0 - smoothstep(0.0, 0.085, 0.87 - q.y);
        float left_shad = 1.0 - smoothstep(0.0, 0.085, q.x + 0.87);
        float inset_ao = max(top_shad, left_shad);
        scr *= 1.0 - inset_ao * (backlight ? 0.14 : 0.24);

        // Evaluate crisp quantized LCD ink and parallax drop-shadow on reflector foil
        float ink_val = lcdInk(q, turn, sc, open_clamped);
        float shad_val = lcdInk(q + vec2(-0.013, 0.015), turn, sc, open_clamped);

        // Physical pixel-grid cell micro-gaps
        float n_pix = 56.0;
        vec2 pf = abs(fract(q * n_pix) - 0.5);
        float cell_box = 1.0 - smoothstep(0.41, 0.48, max(pf.x, pf.y));
        float cell_mod = mix(1.0, mix(0.28, 1.0, cell_box), pixel_grid);

        // Faint inactive pixel matrix mesh visible on the reflective olive substrate
        scr *= mix(1.0, 0.945, (1.0 - cell_box) * pixel_grid * 0.65);

        // Apply LCD cast shadow onto reflective olive foil
        float shad_strength = shad_val * lcd_shadow * (backlight ? 0.14 : 0.28);
        scr = mix(scr, ink_tone, clamp(shad_strength, 0.0, 0.35));

        // Apply active foreground LCD dot-matrix pixels
        float active_ink = clamp(ink_val * cell_mod, 0.0, 1.0);
        scr = mix(scr, ink_tone, active_ink);

        // Soft mouse-reactive acrylic glass glare ribbon across LCD surface
        vec2 glare_p = q - mouse * mouse_on * 0.22;
        float glare_band = 1.0 - smoothstep(0.04, 0.22, abs(glare_p.x * 0.62 - glare_p.y * 0.78 - 0.18));
        scr += vec3(0.95, 1.0, 0.90) * glare_band * 0.065;

        lay(o, clamp(scr, 0.0, 1.0), lcd_cov);

        float prog_hi = progress_arc(p, 0.355 * sc, 0.020 * sc);
        if (backlight) {
            o.rgb += vec3(0.10, 0.32, 0.26) * (1.0 - active_ink + prog_hi * 0.35) * 0.22 * lcd_cov * edge_fade;
        } else {
            o.rgb += vec3(0.02, 0.04, 0.01) * prog_hi * 0.15 * lcd_cov * edge_fade;
        }
    }

    return o;
}
