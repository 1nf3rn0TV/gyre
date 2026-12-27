vec3 ground(vec2 p) {
    vec3 base = vec3(0.068, 0.078, 0.098);
    float rad = length(p);
    vec3 col = mix(base * 1.15, base * 0.72, smoothstep(0.15, 1.45, rad));
    float brush = (noise(vec2(p.x * 12.0, p.y * 140.0)) - 0.5) * 0.025;
    col += vec3(brush);
    vec2 g = abs(fract(p * 10.0 + 0.5) - 0.5);
    float fine = 1.0 - smoothstep(0.008, 0.024, min(g.x, g.y));
    col += vec3(0.018, 0.022, 0.030) * fine;
    return col;
}

float sdOctagon(vec2 p, float rad, float cr) {
    vec2 q = abs(p);
    float d1 = max(q.x, q.y) - (rad - cr);
    float d2 = (q.x + q.y) * 0.70710678 - (rad - cr);
    return max(d1, d2) - cr;
}

float sdHexagon(vec2 p, float rad) {
    vec2 q = abs(p);
    return max(q.x * 0.8660254 + q.y * 0.5, q.y) - rad;
}

float sdRoundBox(vec2 p, vec2 b, float cr) {
    vec2 q = abs(p) - b + vec2(cr);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - cr;
}

float sdPatchSeg(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float denom = max(dot(ba, ba), 0.0001);
    float t = clamp(dot(pa, ba) / denom, 0.0, 1.0);
    return length(pa - ba * t);
}

float sdRackPanel(vec2 p) {
    float oct = sdOctagon(p, 1.045, 0.035);
    vec2 q = abs(p) - vec2(0.81, 0.81);
    float lug = length(q) - 0.132;
    return min(oct, lug);
}

vec2 panelGrad(vec2 p) {
    float e = 0.004;
    float gx = sdRackPanel(p + vec2(e, 0.0)) - sdRackPanel(p - vec2(e, 0.0));
    float gy = sdRackPanel(p + vec2(0.0, e)) - sdRackPanel(p - vec2(0.0, e));
    vec2 g = vec2(gx, gy);
    float len = length(g);
    return len > 0.00001 ? g / len : vec2(0.0, 1.0);
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float open_clamped = clamp(open, 0.0, 1.0);
    float spring = max(open - 1.0, 0.0);
    float sc = max(0.001, mix(0.25, 1.0, smoothstep(0.0, 1.0, open_clamped)) + spring * 0.15);
    float fade_open = smoothstep(0.0, 0.22, open);
    float edge_fade = 1.0 - smoothstep(1.34, 1.64, r);

    vec2 q = p / sc;
    float rq = length(q);
    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(p, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float h_pop = max(s.heat, 0.0);

    // Slice-local Euclidean coords: +Y along slice centerline, +X tangential clockwise
    vec2 sp = vec2(sin(s.angle), cos(s.angle)) * rq;
    float d_div = sin(max(s.width * 0.5 - abs(s.angle), 0.0)) * rq;

    float d_panel = sdRackPanel(q);
    float d_hub = rq - 0.402;

    // Grounded rack cast shadow
    float d_shad = sdRackPanel(q - vec2(0.022, -0.028));
    float shad_a = (1.0 - smoothstep(-0.02, 0.20, d_shad)) * 0.52 * fade_open * edge_fade;
    lay(o, vec3(0.02, 0.025, 0.035), shad_a);

    // Matte anodized aluminum CNC faceplate
    float panel_cov = cover(d_panel * sc) * fade_open;
    if (panel_cov > 0.001) {
        vec2 n = panelGrad(q);
        vec2 light_dir = normalize(vec2(-0.55, 0.83) + mouse * mouse_on * 0.28);

        // Horizontal brushed aluminum grain + fine bead-blasted anodizing sparkle
        float grain_h = (noise(vec2(q.x * 16.0, q.y * 175.0)) - 0.5) * 0.075 * brushed;
        float grain_m = (noise(q * 88.0) - 0.5) * 0.032 * brushed;
        float ay = (q.y - mouse.y * mouse_on * 0.25) * 2.2;
        float aniso = exp(-ay * ay) * 0.08;

        vec3 metal = panel_col + vec3(grain_h + grain_m + aniso);

        // Bright CNC milled silver bevel around the outer octagon and mounting lugs
        float bevel_band = smoothstep(-0.038, 0.0, d_panel);
        float bevel_lit = dot(n, light_dir);
        vec3 cnc_silver = mix(vec3(0.45, 0.48, 0.54), vec3(0.86, 0.90, 0.95), clamp(bevel_lit * 0.5 + 0.5, 0.0, 1.0));
        metal = mix(metal, cnc_silver, bevel_band * 0.78);

        // Inner panel groove line
        float groove = cover((abs(d_panel + 0.048) - 0.004) * sc);
        metal = mix(metal, panel_col * 0.45, groove * 0.75);

        // Picked channel warm amber backlit silkscreen strip (high contrast for dark text_picked)
        float in_slice_zone = smoothstep(0.415, 0.435, rq) * (1.0 - smoothstep(0.845, 0.865, rq));
        float in_channel = smoothstep(0.012, 0.024, d_div) * in_slice_zone;
        if (h > 0.001) {
            vec3 lit_amber = mix(accent, vec3(1.0, 0.86, 0.56), 0.48);
            float rad_sh = 1.0 - smoothstep(0.0, 0.22, abs(rq - 0.68));
            lit_amber *= mix(0.86, 1.04, rad_sh);
            lit_amber += vec3(grain_h * 0.35);
            metal = mix(metal, lit_amber, in_channel * h);

            // Crisp glowing amber border around the picked channel
            float ch_edge = min(d_div - 0.014, min(rq - 0.425, 0.855 - rq));
            float ch_rim = cover((abs(ch_edge) - 0.0055) * sc) * step(0.415, rq) * step(rq, 0.865);
            metal = mix(metal, vec3(1.0, 0.92, 0.72), ch_rim * h);
        }

        // Crisp silkscreen radial channel dividers & technical ticks (count 2..12 safe)
        if (rq > 0.41 && rq < 1.00) {
            float silk_div = cover((d_div - 0.004) * sc);
            vec3 silk_col = vec3(0.76, 0.80, 0.86);
            metal = mix(metal, silk_col, silk_div * 0.65);

            // Calibrated degree ticks on outer rim
            float sub_a = abs(mod(s.angle + s.width * 0.5, max(s.width * 0.25, 0.05)) - s.width * 0.125);
            float tick = cover((sub_a * rq - 0.003) * sc) * step(0.975, rq) * (1.0 - step(1.005, rq));
            metal = mix(metal, silk_col, tick * 0.55);
        }

        // Miniature 3.5mm Eurorack mono patch jack at the base of each slice (sp = (0, 0.48))
        vec2 jp = sp - vec2(0.0, 0.475);
        float d_nut = sdHexagon(jp, 0.044);
        float d_bore = length(jp) - 0.020;
        float d_ring = abs(length(jp) - 0.028) - 0.006;

        float nut_cov = cover(d_nut * sc);
        if (nut_cov > 0.001) {
            float nut_ang = atan(jp.y, jp.x + 0.00001);
            float nut_sh = 0.62 + 0.38 * cos(nut_ang - 2.1);
            vec3 nut_col = mix(vec3(0.32, 0.35, 0.40), vec3(0.84, 0.88, 0.94), nut_sh);
            metal = mix(metal, nut_col, nut_cov);
            float ring_cov = cover(d_ring * sc);
            metal = mix(metal, vec3(0.18, 0.20, 0.24), ring_cov);
            float bore_cov = cover(d_bore * sc);
            vec3 bore_col = mix(vec3(0.03, 0.035, 0.045), accent * 1.15, h * 0.72);
            metal = mix(metal, bore_col, bore_cov);
        }

        // Per-slice 5-segment LED VU level meter bar along outer rim (sp.y = 0.915)
        float seg_phase = time * speed * (2.6 + hash(vec2(s.id, 3.1)) * 2.2) + s.id * 1.73;
        float vu_env = 0.32 + 0.34 * sin(seg_phase) + 0.22 * sin(seg_phase * 2.37 + 1.1);
        float vu_level = clamp(vu_env * vu_drive + h * 0.85, 0.0, 1.0);
        vec3 vu_emit = vec3(0.0);

        for (int i = 0; i < 5; i++) {
            float fi = float(i);
            float x_off = (fi - 2.0) * 0.042;
            vec2 lp = sp - vec2(x_off, 0.915);
            float d_led = sdRoundBox(lp, vec2(0.014, 0.032), 0.004);
            float led_cov = cover(d_led * sc);
            float thresh = (fi + 0.35) / 5.0;
            float lit = smoothstep(thresh - 0.14, thresh + 0.04, vu_level);

            vec3 seg_on = led_col;
            if (i == 3) {
                seg_on = accent;
            }
            if (i == 4) {
                seg_on = vec3(1.0, 0.24, 0.18);
            }
            vec3 seg_off = seg_on * 0.14 + vec3(0.04, 0.045, 0.055);
            vec3 seg_col = mix(seg_off, mix(seg_on, vec3(1.0, 0.98, 0.92), 0.32), lit);

            // Recessed bezel pocket around each LED
            float pocket = cover((d_led - 0.005) * sc) * (1.0 - led_cov);
            metal = mix(metal, vec3(0.09, 0.10, 0.12), pocket * 0.85);
            metal = mix(metal, seg_col, led_cov);
            vu_emit += seg_on * lit * exp(-max(d_led, 0.0) * 34.0) * 0.28;
        }

        // Four diagonal CNC hex-socket rack mounting bolts at (+-0.81, +-0.81)
        vec2 bp = abs(q) - vec2(0.81, 0.81);
        float d_washer = length(bp) - 0.096;
        float d_bolt = length(bp) - 0.068;
        float d_allen = sdHexagon(bp, 0.032);
        float wash_cov = cover(d_washer * sc);
        if (wash_cov > 0.001) {
            metal = mix(metal, vec3(0.11, 0.12, 0.14), wash_cov);
            float bolt_cov = cover(d_bolt * sc);
            float b_lit = clamp(dot(normalize(bp + vec2(0.0001, 0.0001)), vec2(-0.6, 0.8)) * 0.45 + 0.55, 0.0, 1.0);
            vec3 steel = mix(vec3(0.36, 0.39, 0.44), vec3(0.86, 0.90, 0.95), b_lit);
            metal = mix(metal, steel, bolt_cov);
            float allen_cov = cover(d_allen * sc);
            metal = mix(metal, vec3(0.06, 0.07, 0.09), allen_cov);
        }

        lay(o, clamp(metal, 0.0, 1.0), panel_cov);
        o.rgb += vu_emit * panel_cov * edge_fade;

        // Glowing amber CV patch cord arcing from central bus into picked slice's 3.5mm jack
        if (patch_glow && h > 0.01) {
            vec2 p0 = vec2(0.0, 0.388);
            vec2 p1 = vec2(0.042 * sin(time * speed * 1.8 + s.id), 0.432);
            vec2 p2 = vec2(0.0, 0.475);
            float d_cord = min(sdPatchSeg(sp, p0, p1), sdPatchSeg(sp, p1, p2));
            float cord_body = cover((d_cord - 0.012) * sc) * panel_cov;
            float cord_core = cover((d_cord - 0.005) * sc) * panel_cov;
            lay(o, mix(accent, vec3(1.0, 0.84, 0.45), 0.35), cord_body * h);
            lay(o, vec3(1.0, 0.96, 0.82), cord_core * h);
            o.rgb += accent * exp(-d_cord * 24.0) * h_pop * 0.55 * panel_cov * edge_fade;
        }
    }

    // Solid matte-black anodized rotary encoder dial in center (opaque high-contrast backing for text_center)
    float hub_cov = cover(d_hub * sc) * fade_open;
    if (hub_cov > 0.001) {
        float ang = atan(q.y, q.x + 0.00001);
        float knurl = 0.5 + 0.5 * sin(ang * 36.0);
        float outer_knurl = smoothstep(0.345, 0.375, rq);
        vec3 knob = mix(vec3(0.082, 0.092, 0.112), vec3(0.145, 0.160, 0.190), knurl * outer_knurl);

        // Lathe-turned concentric metallic micro-rings on the matte cap
        float lathe = 0.5 + 0.5 * sin(rq * 220.0);
        knob += vec3(0.016) * lathe * (1.0 - outer_knurl);
        float cap_rim = cover((abs(rq - 0.348) - 0.005) * sc);
        knob = mix(knob, vec3(0.58, 0.62, 0.68), cap_rim * 0.72);

        // Subtle dark drop shadow beneath knob edge
        float knob_rim = cover((abs(d_hub) - 0.006) * sc);
        knob = mix(knob, vec3(0.02, 0.025, 0.03), knob_rim * 0.6);

        lay(o, clamp(knob, 0.0, 1.0), hub_cov);
    }

    // Segmented 24-LED rotary progress collar around the central encoder
    float ang_p = atan(q.y, q.x + 0.00001);
    float led_seg = smoothstep(-0.15, 0.20, sin(ang_p * 24.0));
    float prog_ring = progress_arc(p, 0.372 * sc, 0.014 * sc) * fade_open;
    float prog_lit = prog_ring * mix(0.45, 1.0, led_seg);
    lay(o, mix(accent, vec3(1.0, 0.94, 0.78), 0.38), prog_lit);
    o.rgb += accent * prog_lit * 0.55 * edge_fade;

    return o;
}
