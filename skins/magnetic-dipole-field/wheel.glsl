float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, v.x + (v.x >= 0.0 ? 0.00001 : -0.00001));
}

// Compute live dipole orientation vector bending smoothly toward cursor (anti-parallel safe)
vec2 dipole_axis() {
    float rest_a = 0.42 + 0.14 * sin(time * speed * 0.45);
    vec2 d_rest = vec2(sin(rest_a), cos(rest_a));
    float m_len = length(mouse);
    vec2 m_dir = mouse / max(m_len, 0.0001);
    float m_w = mouse_on * smoothstep(0.04, 0.32, m_len) * clamp(flux_strength, 0.0, 1.0);
    vec2 blended = mix(d_rest, m_dir, m_w * 0.85);
    float b_len = length(blended);
    if (b_len < 0.02) {
        blended += vec2(-d_rest.y, d_rest.x) * 0.05;
        b_len = length(blended);
    }
    return blended / max(b_len, 0.0001);
}

// Branch-cut-free magnetic dipole stream function psi(p)
// Level sets psi = const yield exact classical figure-8 dipole flux curves
// perturbed in real time by a smooth cursor magnetic probe
float dipole_psi(vec2 p, vec2 d) {
    vec2 d_perp = vec2(-d.y, d.x);
    float r2 = dot(p, p);
    float r_soft = sqrt(r2 + 0.045);
    float v_perp = dot(p, d_perp);
    float psi_main = (v_perp * v_perp) / max(r_soft * r_soft * r_soft, 0.03);

    // Smooth real-time magnetic probe perturbation near cursor (zero branch cut!)
    float m_len = length(mouse);
    vec2 m_pos = mouse * min(1.0, 0.96 / max(m_len, 0.0001));
    vec2 pm = p - m_pos;
    float rm2 = dot(pm, pm) + 0.13;
    float m_perp = dot(pm, d_perp);
    float probe_w = mouse_on * smoothstep(0.05, 0.28, m_len) * 0.16 * flux_strength;
    float psi_probe = probe_w * (m_perp / rm2);

    return psi_main + psi_probe;
}

// Evaluate distance to nearest dipole field curve with uniform screen-space thickness
// Returns vec2(line_coverage, filings_modulation)
vec2 dipole_field_sample(vec2 p, vec2 d, float px) {
    float freq = 3.2 * field_density;
    float eps = 0.0045;
    float psi = dipole_psi(p, d);
    float gx = (dipole_psi(p + vec2(eps, 0.0), d) - dipole_psi(p - vec2(eps, 0.0), d)) / (2.0 * eps);
    float gy = (dipole_psi(p + vec2(0.0, eps), d) - dipole_psi(p - vec2(0.0, eps), d)) / (2.0 * eps);
    float grad_mag = length(vec2(gx, gy));

    // Smooth signed-root compression across psi = 0 so cursor magnetic probe bends lines with C1 smoothness
    float abs_psi = abs(psi);
    float s_root = sqrt(abs_psi + 0.025);
    float scaled = sign(psi) * (s_root - 0.158114) * freq;
    float d_scaled_dpsi = 0.5 * freq / s_root;
    float g_eff = max(grad_mag * d_scaled_dpsi, 0.35);

    float phase = fract(scaled + 0.5) - 0.5;
    float dist_line = abs(phase) / g_eff;
    float line_w = 0.0024 + px * 0.45;
    float line_cov = cover(dist_line - line_w);

    // Optional ultra-fine iron-filing micro-dash modulation along field tangent
    float filing = 1.0;
    if (filings_fx) {
        vec2 tang = vec2(-gy, gx) / max(grad_mag, 0.0001);
        float along = dot(p, tang) * 34.0 + floor(scaled + 0.5) * 3.7;
        float grain_dash = 0.58 + 0.42 * smoothstep(-0.35, 0.45, sin(along));
        filing = grain_dash;
    }
    return vec2(line_cov, filing);
}

vec3 ground(vec2 p) {
    float r = length(p);
    vec3 bg = mix(plate_col * 0.86, plate_col * 0.56, smoothstep(0.20, 1.60, r));
    vec2 d = dipole_axis();
    float psi = dipole_psi(p * 0.72, d);
    float scaled_bg = sign(psi) * (sqrt(abs(psi) + 0.025) - 0.158114) * 2.2;
    float contour = 1.0 - smoothstep(0.0, 0.06, abs(fract(scaled_bg + 0.5) - 0.5));
    bg += silver_line * (contour * 0.045 * (1.0 - smoothstep(0.95, 1.60, r)));
    return bg;
}

// Smooth electric-mint flux rim reflection on the central magnetometer core (zero s.id seam)
vec3 core_flux_bounce(vec2 p, float turn) {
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
            acc += accent * (h * sq(sq(align)) * 0.46);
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
    float scale_in = mix(0.84, 1.0, ease) + (open - ease) * 0.34;
    vec2 q = p / max(scale_in, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * 0.5236;
    Slice s = slice_at(q, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);

    vec2 d_axis = dipole_axis();

    float r_outer = 1.02;
    float r_bezel_in = 0.935;
    float r_core = 0.402;

    // 1. Clean laboratory instrument shadow (separation on both white and black desktops)
    float sh_d = max(rq - r_outer, 0.0);
    float drop = exp(-sh_d * 11.0) * 0.44 * fade_out * appear;
    lay(o, vec3(0.02, 0.03, 0.04), drop * smoothstep(r_outer - 0.02, r_outer + 0.01, rq));

    // 2. Matte-Charcoal Scientific Flux Plate (r = 0.402 .. 0.935)
    float ring_mask = cover(rq - (r_bezel_in + px * 0.5)) * cover(r_core - (rq + px * 0.5)) * appear;
    float matte_grain = (noise(q * 115.0) - 0.5) * 0.014;
    float rad_t = smoothstep(r_core, r_bezel_in, rq);
    vec3 plate_base = mix(plate_col * 1.10, plate_col * 0.88, rad_t) + vec3(matte_grain);

    // Whisper-fine silver dipole magnetic field lines bending toward mouse
    vec2 fl = dipole_field_sample(q, d_axis, px);
    float field_cov = fl.x * fl.y;
    // Soft radial poise fade at inner/outer bevels so curves tuck cleanly under glass
    float field_edge = smoothstep(r_core, r_core + 0.035, rq) * (1.0 - smoothstep(r_bezel_in - 0.035, r_bezel_in, rq));

    // Unpicked plate: crisp whisper-fine silver dipole curves (quiet enough for >12:1 white label legibility)
    vec3 unpicked_col = mix(plate_base, silver_line, field_cov * field_edge * 0.34);

    // Picked sector: crisp electric-mint flux lock!
    // Luminous mint instrument illumination giving >11:1 contrast for deep obsidian text_picked
    vec3 mint_inner = mix(accent, vec3(0.76, 0.99, 0.90), 0.34);
    vec3 mint_outer = mix(accent, vec3(0.18, 0.78, 0.60), 0.24);
    vec3 mint_bed = mix(mint_inner, mint_outer, rad_t);
    // Etch the live dipole field curves in crisp deep lab-emerald inside the locked mint sector
    vec3 flux_etched = mix(mint_bed, vec3(0.05, 0.22, 0.18), field_cov * field_edge * 0.36);

    vec3 sector_col = mix(unpicked_col, flux_etched, h);

    // Whisper-subtle anti-reflective instrument glass sheen from upper-left
    float glass_band = exp(-sq((q.x * 0.65 - q.y * 0.76 + 0.34) * 3.8)) * 0.035;
    sector_col += vec3(0.90, 0.96, 1.0) * glass_band * (1.0 - 0.5 * h);

    lay(o, sector_col, ring_mask);

    // 3. Precision Instrument Radial Hairlines along Sector Dividers (strictly slice-independent)
    float dist_div = (half_w - abs(s.angle)) * rq;
    float div_line = cover(dist_div - (0.0026 + px * 0.35)) * ring_mask;
    lay(o, silver_line * 0.45, div_line * 0.68);

    // Delicate inner scientific reticle reference circle at r = 0.875 (tapered tint at dividers)
    float reticle = cover(abs(rq - 0.875) - (0.0018 + px * 0.30)) * ring_mask;
    lay(o, mix(silver_line, vec3(0.06, 0.22, 0.18), h * edge_taper), reticle * 0.24);

    // 4. Outer Graduated Magnetometer Scale Bezel (r = 0.935 .. 1.02)
    float bezel_mask = cover(rq - r_outer) * cover(r_bezel_in - rq) * appear;
    vec3 bezel_col = mix(plate_col * 0.82, plate_col * 1.18, smoothstep(r_bezel_in, r_outer, rq)) + vec3(matte_grain * 0.6);

    // Precision 60-division magnetometer scale graduations (periodic, branch-cut free)
    float theta = safe_atan(vec2(q.y, q.x));
    float grad_u = abs(fract(theta * (60.0 / TAU) + 0.5) - 0.5) * (TAU / 60.0) * rq;
    float grad_tick = cover(grad_u - (0.0022 + px * 0.35));
    float grad_span = smoothstep(r_bezel_in + 0.014, r_bezel_in + 0.022, rq)
                    * (1.0 - smoothstep(r_outer - 0.028, r_outer - 0.018, rq));
    bezel_col = mix(bezel_col, silver_line, grad_tick * grad_span * 0.42);

    // Tapered electric-mint flux-lock bracket arc on the outer bezel of the picked slice
    float lock_arc = h * edge_taper * (1.0 - smoothstep(r_bezel_in + 0.004, r_bezel_in + 0.036, rq));
    bezel_col = mix(bezel_col, mix(accent, vec3(0.84, 1.0, 0.94), 0.30), lock_arc * 0.92);

    // Clean slice-center telemetry pip on outer bezel
    float pip_d = length(vec2(s.angle * rq, rq - 0.985));
    float pip_m = cover(pip_d - 0.0085);
    bezel_col = mix(bezel_col, mix(silver_line * 0.85, accent, h * edge_taper), pip_m * (0.58 + 0.42 * h * edge_taper));

    lay(o, bezel_col, bezel_mask);

    // Crisp hairline brushed-silver outer edge so the charcoal plate pops cleanly on black desktops
    float outer_rim = cover(abs(rq - r_outer) - (0.0038 + px * 0.45)) * appear;
    lay(o, silver_line * 0.78, outer_rim * 0.82);
    float inner_bezel_line = cover(abs(rq - r_bezel_in) - (0.0024 + px * 0.35)) * appear;
    lay(o, silver_line * 0.65, inner_bezel_line * 0.58);

    // 5. Central Magnetometer Dipole Core (r = 0 .. 0.402, calm charcoal bed for text_center)
    float core_mask = cover(rq - (r_core + px * 0.5)) * appear;
    vec3 core_col = mix(plate_col * 0.82, plate_col * 1.02, smoothstep(0.0, r_core, rq)) + vec3(matte_grain);

    // Subtle concentric instrument hairline at r = 0.362
    float core_ret = cover(abs(rq - 0.362) - (0.0018 + px * 0.30));
    core_col = mix(core_col, silver_line, core_ret * 0.22);

    // Live dipole N/S pole indicator pips on the core perimeter (r = 0.376, clear of center text)
    float n_pip = cover(length(q - d_axis * 0.376) - 0.014);
    float s_pip = cover(length(q + d_axis * 0.376) - 0.011);
    core_col = mix(core_col, accent, n_pip * 0.92);
    core_col = mix(core_col, silver_line * 0.85, s_pip * 0.72);

    // Smooth electric-mint flux rim bounce toward hovered sector (zero s.id seam)
    float core_rim_zone = smoothstep(0.24, r_core, rq);
    core_col += core_flux_bounce(q, turn) * core_rim_zone * 0.52;
    lay(o, core_col, core_mask);

    // Crisp silver hairline framing the central magnetometer core
    float core_border = cover(abs(rq - r_core) - (0.0028 + px * 0.35)) * appear;
    lay(o, silver_line * 0.82, core_border * 0.68);

    // 6. Progress Arc: crisp electric-mint scientific telemetry filament at r = 0.416
    float prog_track = cover(abs(rq - 0.416) - 0.0028) * appear;
    lay(o, silver_line, prog_track * 0.20);
    float prog_lit = progress_arc(q, 0.416, 0.011) * appear;
    vec3 prog_col = mix(accent, vec3(0.84, 1.0, 0.94), 0.35);
    lay(o, prog_col, prog_lit * 0.98);
    o.rgb += accent * (prog_lit * 0.30 * appear);

    // 7. Restrained electric-mint flux glow outside the hovered sector bezel
    float outer_aura = exp(-max(rq - r_outer, 0.0) * 14.0) * smoothstep(r_outer - 0.01, r_outer + 0.02, rq);
    o.rgb += accent * (outer_aura * h * edge_taper * 0.24 * fade_out * appear);

    return o;
}
