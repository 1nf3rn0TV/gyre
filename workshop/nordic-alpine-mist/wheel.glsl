float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, v.x + (v.x >= 0.0 ? 0.00001 : -0.00001));
}

// Clean Nordic printmaking mountain-ridge profiles along the lower arc
float ridge_far(float x) {
    float a = 0.14 * abs(sin(x * 2.15 + 0.35));
    float b = 0.08 * cos(x * 4.4 - 0.75);
    float c = 0.035 * sin(x * 8.2 + 1.1);
    return -0.22 + a + b + c;
}

float ridge_mid(float x) {
    float peak1 = 0.24 * exp(-sq((x + 0.34) * 2.5));
    float peak2 = 0.28 * exp(-sq((x - 0.28) * 2.2));
    float peak3 = 0.14 * exp(-sq((x - 0.76) * 3.1));
    float saddle = 0.04 * abs(sin(x * 5.2 - 0.4));
    return -0.50 + peak1 + peak2 + peak3 + saddle;
}

float ridge_near(float x) {
    float peak1 = 0.22 * exp(-sq((x + 0.58) * 2.6));
    float peak2 = 0.19 * exp(-sq((x - 0.04) * 2.9));
    float peak3 = 0.25 * exp(-sq((x - 0.62) * 2.4));
    float crag = 0.025 * sin(x * 11.0 + 0.6);
    return -0.74 + peak1 + peak2 + peak3 + crag;
}

vec3 ground(vec2 p) {
    float grad = clamp(0.52 + p.y * 0.35, 0.0, 1.0);
    vec3 sky = mix(slate_sky * 0.66, ridge_col * 0.72, grad);
    float drift = mist_drift ? time * speed * 0.06 : 0.0;
    float band = exp(-sq((p.y + 0.18) * 2.8)) * (0.5 + 0.5 * sin(p.x * 2.4 + drift * 4.0));
    sky = mix(sky, mist_col * 0.45, band * 0.16 * mist_density);
    return sky;
}

// Smooth sunrise bounce light along the inner core bezel from hovered slices
vec3 core_sunrise_bounce(vec2 p, float turn) {
    float r = length(p);
    vec2 dir = p / max(r, 0.0001);
    float w_step = TAU / max(count, 1.0);
    vec3 acc = vec3(0.0);
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float h = clamp(heat(float(i)), 0.0, 1.0);
        if (h > 0.001) {
            float a = float(i) * w_step + turn;
            vec2 sdir = vec2(sin(a), cos(a));
            float align = 0.5 + 0.5 * dot(dir, sdir);
            acc += accent * (h * sq(sq(align)) * 0.45);
        }
    }
    return acc;
}

vec4 wheel(vec2 p) {
    vec4 o = vec4(0.0);
    float r = length(p);
    if (r > 1.68 || open <= 0.001) {
        return o;
    }

    float px = 1.0 / max(radius, 1.0);
    float appear = smoothstep(0.0, 0.14, open);
    float ease = clamp(open, 0.0, 1.0);
    float fade_out = 1.0 - smoothstep(1.42, 1.65, r);
    float scale_in = mix(0.85, 1.0, ease) + (open - ease) * 0.32;
    vec2 q = p / max(scale_in, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * 0.3927;
    Slice s = slice_at(q, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);

    float drift_t = mist_drift ? time * speed * 0.12 : 0.0;

    float r_outer = 1.015;
    float r_bezel_in = 0.925;
    float r_core = 0.402;

    // 1. Calm atmospheric drop shadow for separation on both white and black desktops
    float sh_d = max(rq - r_outer, 0.0);
    float drop = exp(-sh_d * 11.0) * 0.42 * fade_out * appear;
    lay(o, vec3(0.03, 0.06, 0.09), drop * smoothstep(r_outer - 0.02, r_outer + 0.01, rq));

    // 2. Main Nordic Alpine Morning Field (r = 0.402 .. 0.925)
    float ring_mask = cover(rq - (r_bezel_in + px * 0.5)) * cover(r_core - (rq + px * 0.5)) * appear;

    // Calm slate-blue morning sky gradient (kept calm and deep enough for crisp white labels everywhere)
    float sky_h = clamp(0.50 + q.y * 0.52, 0.0, 1.0);
    vec3 sky_top = slate_sky * 0.84;
    vec3 sky_horizon = mix(slate_sky, mist_col, 0.20) * 0.92;
    vec3 scene = mix(sky_horizon, sky_top, smoothstep(0.08, 0.95, sky_h));

    // Subtle horizontal cirrus mist shimmer in upper air (single fbm call)
    float mist_tex1 = fbm(vec2(q.x * 2.1 - drift_t * 0.75, q.y * 4.8 + 0.4));
    float mist_tex2 = fbm(vec2(q.x * 3.4 + drift_t * 0.52, q.y * 6.2 - 1.3));

    float upper_haze = smoothstep(0.10, 0.78, q.y) * (1.0 - smoothstep(0.25, 0.95, q.y));
    scene = mix(scene, mix(slate_sky, mist_col, 0.36), upper_haze * mist_tex1 * 0.16 * mist_density);

    // Three layered Nordic alpine ridge silhouettes along the lower arc (slope-normalized for uniform AA!)
    float slope_far = (ridge_far(q.x + 0.01) - ridge_far(q.x - 0.01)) * 50.0;
    float slope_mid = (ridge_mid(q.x + 0.01) - ridge_mid(q.x - 0.01)) * 50.0;
    float slope_near = (ridge_near(q.x + 0.01) - ridge_near(q.x - 0.01)) * 50.0;

    float d_far = (q.y - ridge_far(q.x)) / sqrt(1.0 + slope_far * slope_far);
    float d_mid = (q.y - ridge_mid(q.x)) / sqrt(1.0 + slope_mid * slope_mid);
    float d_near = (q.y - ridge_near(q.x)) / sqrt(1.0 + slope_near * slope_near);

    float m_far = cover(d_far);
    float m_mid = cover(d_mid);
    float m_near = cover(d_near);

    // Distant ridge with soft valley mist rising from its base
    vec3 col_far = mix(slate_sky * 0.82, mist_col * 0.56, smoothstep(-0.48, -0.04, q.y) * 0.38);
    scene = mix(scene, col_far, m_far);

    // Valley mist layer 1 between far and mid ridges
    float valley_band1 = exp(-sq((q.y - (ridge_mid(q.x) + 0.06)) * 6.8));
    float mist1 = valley_band1 * (0.45 + 0.55 * mist_tex1) * 0.30 * mist_density;
    scene = mix(scene, mix(slate_sky, mist_col, 0.52) * 0.88, clamp(mist1, 0.0, 0.34));

    // Midground alpine peaks
    vec3 col_mid = mix(ridge_col * 1.18, slate_sky * 0.76, smoothstep(-0.62, -0.18, q.y) * 0.45);
    scene = mix(scene, col_mid, m_mid);

    // Crisp hairline alpine snow-crest highlight along mid ridge
    float crest_mid = cover(abs(d_mid) - (0.0038 + px * 0.4)) * step(q.y, -0.08);
    scene = mix(scene, mist_col * 0.78, crest_mid * 0.28);

    // Valley mist layer 2 drifting over foreground fjord base
    float valley_band2 = exp(-sq((q.y - (ridge_near(q.x) + 0.05)) * 7.5));
    float mist2 = valley_band2 * (0.42 + 0.58 * mist_tex2) * 0.28 * mist_density;
    scene = mix(scene, mix(slate_sky, mist_col, 0.48) * 0.82, clamp(mist2, 0.0, 0.30));

    // Foreground deep fjord-slate silhouette
    vec3 col_near = mix(ridge_col * 0.88, ridge_col * 1.05, smoothstep(-0.92, -0.45, q.y));
    scene = mix(scene, col_near, m_near);

    // Subtle crisp crest line on foreground ridge
    float crest_near = cover(abs(d_near) - (0.0034 + px * 0.4)) * step(q.y, -0.30);
    scene = mix(scene, mist_col * 0.72, crest_near * 0.24);

    // Picked Slice: crisp Nordic sunrise-gold alpine glow!
    // Luminous warm gold bed guaranteeing >9:1 contrast for deep fjord text_picked
    float rad_t = smoothstep(r_core, r_bezel_in, rq);
    vec3 gold_inner = mix(accent, vec3(0.99, 0.91, 0.72), 0.42);
    vec3 gold_outer = mix(accent, vec3(0.94, 0.70, 0.38), 0.26);
    vec3 gold_bed = mix(gold_inner, gold_outer, rad_t);

    // Keep clean subtle mountain silhouettes etched in warm alpine amber inside the lit slice
    float ridge_etch = m_far * 0.08 + m_mid * 0.12 + m_near * 0.14;
    gold_bed = mix(gold_bed, mix(accent, ridge_col, 0.36), ridge_etch);
    // Crisp golden sunlight alpenglow along mountain ridge crests inside the hovered slice
    float alpenglow_crest = max(crest_mid, crest_near);
    gold_bed = mix(gold_bed, vec3(1.0, 0.96, 0.85), alpenglow_crest * 0.65);

    vec3 final_ring = mix(scene, gold_bed, h);
    lay(o, final_ring, ring_mask);

    // 3. Minimal White Compass Hairlines (crisp, airy, completely slice-independent)
    float dist_div = (half_w - abs(s.angle)) * rq;
    float div_line = cover(dist_div - (0.0028 + px * 0.35)) * ring_mask;
    vec3 div_hair_col = vec3(0.91, 0.95, 0.98);
    lay(o, div_hair_col, div_line * 0.48);

    // Delicate inner compass reference ring at r = 0.862 (tapered tint so dividers stay seamless)
    float ref_ring = cover(abs(rq - 0.862) - (0.0022 + px * 0.35)) * ring_mask;
    vec3 ref_col = mix(div_hair_col, ridge_col * 0.85, h * edge_taper * 0.65);
    lay(o, ref_col, ref_ring * 0.26);

    // 4. Outer Frosted Slate Compass Bezel (r = 0.925 .. 1.015)
    float bezel_mask = cover(rq - r_outer) * cover(r_bezel_in - rq) * appear;
    vec3 bezel_base = mix(ridge_col * 1.15, slate_sky * 0.95, smoothstep(r_bezel_in, r_outer, rq));

    // Fine 72-division architectural compass ticks around the bezel (periodic, branch-cut free)
    float theta = safe_atan(vec2(q.y, q.x));
    float tick_u = abs(fract(theta * (72.0 / TAU) + 0.5) - 0.5) * (TAU / 72.0) * rq;
    float tick_line = cover(tick_u - (0.0022 + px * 0.35));
    float tick_span = smoothstep(r_bezel_in + 0.015, r_bezel_in + 0.022, rq)
                    * (1.0 - smoothstep(r_outer - 0.030, r_outer - 0.022, rq));
    bezel_base = mix(bezel_base, vec3(0.84, 0.90, 0.96), tick_line * tick_span * 0.34);

    // Minimal slice-center compass needle pip on bezel (clean, adapts to any count 2..12)
    float pip_d = length(vec2(s.angle * rq, rq - 0.968));
    float pip_mask = cover(pip_d - 0.010);
    vec3 pip_col = mix(vec3(0.88, 0.93, 0.98), mix(accent, vec3(1.0, 0.95, 0.84), 0.5), h * edge_taper);
    bezel_base = mix(bezel_base, pip_col, pip_mask * (0.65 + 0.35 * h * edge_taper));

    // Tapered sunrise-gold bezel highlight arc on the picked slice
    float bezel_pick_arc = h * edge_taper * (1.0 - smoothstep(r_bezel_in + 0.002, r_bezel_in + 0.032, rq));
    bezel_base = mix(bezel_base, mix(accent, vec3(1.0, 0.93, 0.78), 0.35), bezel_pick_arc * 0.82);

    lay(o, bezel_base, bezel_mask);

    // Crisp white inner bezel hairline & crisp outer silver-slate rim edge
    float inner_hair = cover(abs(rq - r_bezel_in) - (0.0026 + px * 0.35)) * appear;
    lay(o, vec3(0.92, 0.96, 0.99), inner_hair * 0.62);
    float outer_hair = cover(abs(rq - r_outer) - (0.0042 + px * 0.45)) * appear;
    lay(o, mix(ridge_col * 0.65, vec3(0.76, 0.84, 0.92), 0.35), outer_hair * 0.88);

    // 5. Central Deep Nordic Slate Compass Core (r = 0 .. 0.402, calm bed for text_center)
    float core_mask = cover(rq - (r_core + px * 0.5)) * appear;
    float core_grad = smoothstep(0.0, r_core, rq);
    vec3 core_col = mix(ridge_col * 0.92, mix(ridge_col, slate_sky, 0.35), core_grad);

    // Subtle concentric compass ring near core perimeter (leaves center typography completely clear)
    float core_ring = cover(abs(rq - 0.355) - (0.0020 + px * 0.35));
    core_col = mix(core_col, vec3(0.86, 0.92, 0.97), core_ring * 0.22);

    // Subtle four cardinal compass hair-ticks at r = 0.362 .. 0.392
    float card_x = cover(abs(q.x) - (0.0024 + px * 0.35)) * step(0.360, abs(q.y));
    float card_y = cover(abs(q.y) - (0.0024 + px * 0.35)) * step(0.360, abs(q.x));
    core_col = mix(core_col, vec3(0.92, 0.96, 1.0), max(card_x, card_y) * 0.50);

    // Smooth sunrise-gold rim reflection toward hovered slice (zero s.id seam)
    float core_rim_zone = smoothstep(0.24, r_core, rq);
    core_col += core_sunrise_bounce(q, turn) * core_rim_zone * 0.55;
    lay(o, core_col, core_mask);

    // Crisp hairline border around center core
    float core_border = cover(abs(rq - r_core) - (0.0028 + px * 0.35)) * appear;
    lay(o, vec3(0.88, 0.94, 0.98), core_border * 0.55);

    // 6. Progress Arc: crisp sunrise-gold alpine telemetry arc at r = 0.415
    float prog_base = cover(abs(rq - 0.416) - 0.0032) * appear;
    lay(o, vec3(0.86, 0.92, 0.98), prog_base * 0.20);
    float prog_lit = progress_arc(q, 0.416, 0.011) * appear;
    vec3 prog_col = mix(accent, vec3(1.0, 0.95, 0.82), 0.42);
    lay(o, prog_col, prog_lit * 0.96);
    o.rgb += prog_col * (prog_lit * 0.26 * appear);

    // 7. Restrained sunrise-gold atmospheric halo outside hovered compass arc
    float outer_glow = exp(-max(rq - r_outer, 0.0) * 14.0) * smoothstep(r_outer - 0.01, r_outer + 0.02, rq);
    o.rgb += accent * (outer_glow * h * edge_taper * 0.22 * fade_out * appear);

    return o;
}
