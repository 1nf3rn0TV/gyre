float sq(float x) {
    return x * x;
}

float safe_atan(vec2 v) {
    return atan(v.y, v.x + (v.x >= 0.0 ? 0.00001 : -0.00001));
}

// Smooth twilight sky field: deep ultramarine zenith warming gently toward peach-violet horizon
vec3 twilight_sky(vec2 p, float phase) {
    vec2 m_lean = mouse_on * clamp(mouse, vec2(-1.0), vec2(1.0)) * 0.16;
    vec2 sky_p = p - m_lean;
    float grad_y = clamp(0.54 - sky_p.y * 0.44 + 0.08 * sin(phase), 0.0, 1.0);
    float radial_lift = smoothstep(0.32, 0.96, length(sky_p));

    vec3 deep_z = sky_zenith * 0.86;
    vec3 mid_indigo = mix(sky_zenith, horizon_col, 0.30) * vec3(0.95, 0.96, 1.12);
    vec3 warm_violet = mix(mid_indigo, horizon_col, 0.56);
    vec3 rim_peach = mix(horizon_col, accent, 0.55) * 0.72;

    vec3 col = mix(deep_z, mid_indigo, smoothstep(0.0, 0.58, grad_y));
    col = mix(col, warm_violet, smoothstep(0.45, 0.96, grad_y) * 0.55);
    col = mix(col, rim_peach, radial_lift * (0.14 + 0.12 * grad_y));

    // Gentle Ganzfeld luminous veil without visual clutter
    float drift_shift = twilight_drift ? phase * 0.25 : 0.0;
    float veil = noise(sky_p * 1.9 + vec2(drift_shift, -drift_shift * 0.6));
    col += (veil - 0.5) * 0.025 * mix(vec3(0.5, 0.6, 1.0), accent, grad_y);
    return col;
}

vec3 ground(vec2 p) {
    float r = length(p);
    float phase = twilight_drift ? time * speed * 0.18 : 0.0;
    vec3 sky = twilight_sky(p * 0.55, phase) * 0.78;
    float vig = smoothstep(0.25, 1.65, r);
    vec3 chamber = mix(sky, vec3(0.055, 0.068, 0.125), vig * 0.78);
    float frame_line = (1.0 - smoothstep(0.0, 0.008, abs(r - 1.18))) * 0.08;
    return chamber + plaster_col * frame_line;
}

// Fine architectural lime-plaster micro-texture
float plaster_grain(vec2 p) {
    float fine = noise(p * 86.0);
    float trowel = noise(vec2(p.x * 14.0 + p.y * 4.5, p.y * 14.0 - p.x * 4.5));
    return (fine - 0.5) * 0.022 + (trowel - 0.5) * 0.018;
}

// Smooth directional indirect cove light reflected onto the matte plaster surfaces
vec3 bounce_cove_light(vec2 p, float turn, float dist_scale) {
    float r = length(p);
    vec2 dir = p / max(r, 0.0001);
    float w_step = TAU / max(count, 1.0);
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 12; i++) {
        if (float(i) >= count) {
            break;
        }
        float h = clamp(heat(float(i)), 0.0, 1.0);
        if (h > 0.001) {
            float a = float(i) * w_step + turn;
            vec2 sdir = vec2(sin(a), cos(a));
            float align = 0.5 + 0.5 * dot(dir, sdir);
            float lobe = sq(sq(align));
            sum += accent * (h * lobe * dist_scale);
        }
    }
    return sum;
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
    float scale_in = mix(0.84, 1.0, ease) + (open - ease) * 0.35;
    vec2 q = p / max(scale_in, 0.001);
    float rq = length(q);

    float turn = (1.0 - open) * 0.4363;
    Slice s = slice_at(q, turn);
    float h = clamp(s.heat, 0.0, 1.0);
    float half_w = max(0.5 * s.width, 0.0001);
    float u = clamp(abs(s.angle) / half_w, 0.0, 1.0);
    float edge_taper = smoothstep(0.0, 0.14, 1.0 - u);

    float phase = twilight_drift ? time * speed * 0.22 : 0.0;
    float grain = plaster_grain(q);

    // Architectural radii
    float r_outer = 1.03;
    float r_cove_out = 0.905;
    float r_sky_out = 0.878;
    float r_sky_in = 0.405;
    float r_core = 0.382;

    // 1. Soft architectural ceiling shadow outside the plaster frame (grounds wheel on white & black desktops)
    float shadow_d = max(rq - r_outer, 0.0);
    float drop_shadow = exp(-shadow_d * 10.5) * 0.40 * fade_out * appear;
    lay(o, vec3(0.04, 0.05, 0.09), drop_shadow * smoothstep(r_outer - 0.02, r_outer + 0.01, rq));

    // 2. Twilight Sky Aperture (laid cleanly beneath the plaster frame for razor knife-edge aperture)
    float sky_mask = cover(rq - (r_sky_out + 0.004)) * cover((r_sky_in - 0.004) - rq) * appear;
    vec3 sky_col = twilight_sky(q, phase);

    // Soft architectural skylight wall shadow at outer and inner plaster edges
    float wall_ao_out = 1.0 - smoothstep(r_sky_out - 0.065, r_sky_out, rq);
    float wall_ao_in = smoothstep(r_sky_in, r_sky_in + 0.055, rq);
    float wall_ao = 0.84 + 0.16 * wall_ao_out * wall_ao_in;
    sky_col *= wall_ao;

    // Gentle unpicked cove ambient whisper along the outer aperture edge
    float amb_cove = exp(-max(r_sky_out - rq, 0.0) * 18.0) * 0.18 * cove_glow;
    sky_col += mix(horizon_col, accent, 0.45) * amb_cove;

    // Picked sector: opens into an illuminated Turrell Ganzfeld light-well!
    // Bounded strictly inside the architectural sector baffles
    float radial_well = smoothstep(r_sky_in, r_sky_out, rq);
    vec3 well_inner = mix(accent, vec3(0.99, 0.91, 0.82), 0.48);
    vec3 well_outer = mix(accent, mix(horizon_col, vec3(0.98, 0.78, 0.72), 0.55), 0.35);
    vec3 well_col = mix(well_inner, well_outer, radial_well);

    // Subtle coffered wall depth inside the illuminated light-well (brightest in middle, soft cove falloff at edges)
    float coffer_depth = 0.88 + 0.12 * smoothstep(0.0, 0.24, 1.0 - u);
    float cove_wash = exp(-max(r_sky_out - rq, 0.0) * 12.0) * 0.16 * cove_glow;
    well_col = well_col * coffer_depth + vec3(1.0, 0.94, 0.86) * cove_wash;

    // Keep luminance serene and high enough for >8:1 contrast against deep ultramarine text_picked
    vec3 sector_col = mix(sky_col, well_col, h);
    lay(o, sector_col, sky_mask);

    // 3. Razor-clean symmetric plaster architectural divider baffles (slice-independent)
    float dist_to_div = (half_w - abs(s.angle)) * rq;
    float baffle_half_w = 0.0042 + px * 0.45;
    float baffle_core = cover(dist_to_div - baffle_half_w);
    float baffle_soft_ao = (1.0 - smoothstep(baffle_half_w, baffle_half_w * 4.0, dist_to_div)) * 0.22;

    // Soft shadow cast by divider baffles onto the sky opening
    lay(o, vec3(0.04, 0.06, 0.14), baffle_soft_ao * sky_mask * (1.0 - 0.55 * h));
    // Crisp hairline plaster baffle rib
    vec3 baffle_col = mix(plaster_col * 0.82, plaster_col * 0.98, smoothstep(r_sky_in, r_sky_out, rq));
    baffle_col += bounce_cove_light(q, turn, 0.24 * cove_glow);
    lay(o, baffle_col, baffle_core * sky_mask);

    // 4. Outer matte Venetian architectural plaster surround framing the sky opening
    float outer_ring = cover(rq - r_outer) * cover(r_sky_out - rq) * appear;
    vec2 light_dir = normalize(vec2(-0.52, 0.85));
    float plaster_lit = dot(q / max(rq, 0.0001), light_dir);
    vec3 plaster_base = plaster_col * (0.94 + 0.06 * plaster_lit) + vec3(grain);

    // Subtle recessed chamfer bevel descending into the sky aperture (r = 0.878 .. 0.916)
    float bevel_t = smoothstep(r_sky_out, r_cove_out + 0.012, rq);
    float inner_cove_zone = 1.0 - bevel_t;
    vec3 cove_shadow = mix(plaster_col * 0.76, mix(plaster_col, horizon_col, 0.22), 0.45);
    vec3 outer_col = mix(cove_shadow, plaster_base, smoothstep(0.0, 0.85, bevel_t));

    // Indirect warm cove spill along the inner plaster reveal toward hovered light-wells
    vec3 cove_bounce = bounce_cove_light(q, turn, 0.42 * cove_glow);
    outer_col += cove_bounce * (0.28 + 0.72 * inner_cove_zone);
    // Tapered direct cove glow on the chamfer of the picked sector
    float picked_bevel_glow = h * edge_taper * inner_cove_zone * cove_glow;
    outer_col = mix(outer_col, mix(accent, vec3(1.0, 0.93, 0.86), 0.45), clamp(picked_bevel_glow * 0.75, 0.0, 0.85));

    // Knife-edge gallery reveal line at r_cove_out
    float reveal_line = cover(abs(rq - r_cove_out) - (0.003 + px * 0.4));
    outer_col = mix(outer_col, plaster_col * 0.62, reveal_line * 0.42);
    lay(o, outer_col, outer_ring);

    // Crisp slate-plaster architectural outer edge lip so white desktops see a razor-clean silhouette
    float outer_rim_mask = cover(abs(rq - r_outer) - (0.0046 + px * 0.45)) * appear;
    lay(o, vec3(0.24, 0.27, 0.34), outer_rim_mask * 0.78);

    // Crisp inner aperture chamfer ring between sky opening and central plaster oculus
    float inner_lip_mask = cover(rq - r_sky_in) * cover(r_core - rq) * appear;
    float inner_lip_t = smoothstep(r_core, r_sky_in, rq);
    vec3 inner_lip_col = mix(plaster_col * 0.86, plaster_col * 0.64, inner_lip_t) + vec3(grain * 0.5);
    inner_lip_col += bounce_cove_light(q, turn, 0.38 * cove_glow) * (0.4 + 0.6 * inner_lip_t);
    lay(o, inner_lip_col, inner_lip_mask);

    // 5. Central Matte Plaster Oculus Medallion (r = 0 .. 0.382, calm bed for text_center)
    float core_mask = cover(rq - (r_core + px * 0.5)) * appear;
    vec3 core_col = plaster_col * (0.96 + 0.04 * plaster_lit) + vec3(grain);
    // Gentle curved gallery ceiling vignette toward center edge
    float core_edge = smoothstep(0.24, r_core, rq);
    core_col = mix(core_col, core_col * 0.92, core_edge * 0.55);
    // Smooth architectural light bounce from hovered light-wells (zero s.id seam)
    core_col += bounce_cove_light(q, turn, 0.24 * cove_glow) * (0.18 + 0.82 * core_edge);
    lay(o, core_col, core_mask);

    // Hairline recessed shadow groove framing the central medallion
    float core_groove = cover(abs(rq - r_core) - (0.0026 + px * 0.4)) * appear;
    lay(o, vec3(0.16, 0.19, 0.30), core_groove * 0.36);

    // 6. Progress Arc: luminous architectural cove filament hugging the inner sky reveal
    float prog_track = cover(abs(rq - 0.417) - 0.004) * appear;
    lay(o, mix(sky_zenith, plaster_col, 0.25), prog_track * 0.35);
    float prog_lit = progress_arc(q, 0.417, 0.011) * appear;
    vec3 prog_col = mix(accent, vec3(1.0, 0.96, 0.90), 0.52);
    lay(o, prog_col, prog_lit * 0.96);
    o.rgb += prog_col * (prog_lit * 0.28 * cove_glow * appear);

    // 7. Restrained exterior architectural cove aura (tapered at dividers, fades cleanly before 1.65)
    float outer_aura = exp(-max(rq - r_outer, 0.0) * 14.0) * smoothstep(r_outer - 0.01, r_outer + 0.02, rq);
    float aura_pick = h * edge_taper * cove_glow * 0.24;
    o.rgb += mix(horizon_col, accent, 0.65) * (outer_aura * aura_pick * fade_out * appear);

    return o;
}
