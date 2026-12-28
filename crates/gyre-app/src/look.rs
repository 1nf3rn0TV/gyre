//! Drawing a wheel with its text. The same code draws it on the desktop, in the studio and in test pictures.

use crate::gpu::{Behind, Canvas, Frame, Gpu};
use crate::text::{rgba, Text};
use crate::ui::{area, colours, mix, under, Area, Pen, Ui};
use anyhow::Result;
use gyre_skin::Skin;
use gyre_wheel::Wheel;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;
use windows::Win32::Graphics::Direct3D11::{ID3D11PixelShader, ID3D11ShaderResourceView};
use windows_numerics::Vector2;

/// A skin that is ready to draw.
#[derive(Clone)]
pub struct Dressed {
    pub skin: Skin,
    pub ps: ID3D11PixelShader,
}

/// The names of the other wheels, in a row under the wheel, and the button of the search next to them. `at` is the middle
/// of it all. Gives where each one is.
#[allow(clippy::too_many_arguments)]
pub fn names(p: &Pen, ui: &mut Ui, page: &gyre_skin::Page, names: &[String], on: usize, at: (f32, f32), solid: f32) -> (Vec<Area>, Area) {
    let (ink, paper) = colours(page);
    let (h, size) = (34.0, 13.5);
    let wide: Vec<f32> = names.iter().map(|n| p.wide(n, size, 600.0) + 30.0).collect();
    let all: f32 = wide.iter().sum();
    let only = names.len() < 2;
    // with one wheel there is nothing to choose, only the search
    let row = if only { area(at.0, at.1 - h / 2.0, 0.0, h) } else { area(at.0 - (all + 6.0 + 8.0 + h) / 2.0, at.1 - h / 2.0, all + 6.0, h) };
    let glass = if only { area(at.0 - h / 2.0, row.y, h, h) } else { area(row.x + row.w + 8.0, row.y, h, h) };
    p.fill(glass, h, paper, 0.88 * solid);
    p.fill(glass, h, ink, 0.05 * solid);
    p.rim(glass, h, 1.0, ink, 0.26 * solid, 0.10 * solid);
    let (gx, gy) = glass.mid();
    p.ring(area(gx - 7.0, gy - 7.0, 11.5, 11.5), 5.75, 1.7, ink, 0.96 * solid);
    p.line((gx + 2.9, gy + 2.9), (gx + 6.8, gy + 6.8), 1.7, ink, 0.96 * solid);
    if only { return (vec![], glass); }
    p.fill(row, h, paper, 0.88 * solid);
    p.fill(row, h, ink, 0.05 * solid);
    p.rim(row, h, 1.0, ink, 0.26 * solid, 0.10 * solid);
    let left: f32 = wide[..on.min(wide.len())].iter().sum();
    let (mx, mw) = (ui.flow(1, left, 330.0, 30.0), ui.flow(2, wide.get(on).copied().unwrap_or(0.0), 330.0, 30.0));
    ui.marker(p, area(row.x + 3.0 + mx, row.y + 3.0, mw, h - 6.0), h, solid);
    let mut x = row.x + 3.0;
    (names.iter().zip(&wide).map(|(n, w)| {
        p.mid(n, size, 600.0, x + w / 2.0, at.1, mix(ink, ui.tone.text, under(x - row.x - 3.0, *w, mx, mw)), solid * 0.96);
        x += w;
        area(x - w, row.y, *w, h)
    }).collect(), glass)
}

/// How much larger the name of a picked slice is.
const GROWS: f32 = 1.06;
/// The least room between a name and the edge of its slice, in wheel units.
const EDGE: f32 = 0.03;

pub struct Look<'a> {
    pub dress: &'a Dressed,
    pub wheel: &'a Wheel,
    pub labels: &'a [String],
    /// The choices on the outer ring, when it is open.
    pub ring: &'a [String],
    /// Which of the two open a window with choices.
    pub opens: (&'a [bool], &'a [bool]),
    /// Which of how many wheels this is, shown as dots.
    pub page: Option<(usize, usize)>,
    /// Bold line and plain line in the middle.
    pub centre: (&'a str, &'a str),
    pub at: (f32, f32),
    pub radius: f32,
    pub time: f32,
    pub behind: Behind,
    pub picture: Option<&'a ID3D11ShaderResourceView>,
    pub only: Option<RECT>,
}

pub fn draw(gpu: &Gpu, text: &Text, c: &Canvas, k: &Look) -> Result<()> {
    let (skin, w, r) = (&k.dress.skin, k.wheel, k.radius);
    // text grows with the wheel, so a skin looks the same at any size
    let grow = r / skin.number("size").max(1.0);
    let (font, weight, size) = (skin.font(), skin.number("font_weight"), skin.number("font_size") * grow);
    let n = w.count.max(1) as f32;
    // full wheels have narrow slices, so all of their labels are a little smaller
    let small = |n: usize| (9.0 / n as f32).sqrt().min(1.0);
    let mut frame = Frame::new(skin, w, k.at, c.size, r, k.time, k.behind);
    let (mut lines, mut signs) = (Vec::new(), Vec::new());
    // half of the small window on a slice that opens one
    let sign = ((0.031 * r).max(4.5), (0.025 * r).max(3.6));
    let still = w.settled();
    // on a plate a picked name moves out with it. Anywhere else it stays, because it stands in the middle already
    let plated = skin.plated();
    let (mut calm, mut lit) = (w.clone(), still.clone());
    if !plated { (calm.heat, calm.fan.heat) = (still.heat, still.fan.heat); }
    lit.heat.iter_mut().chain(&mut lit.fan.heat).for_each(|h| h.snap(plated as u8 as f32));
    let rings = [(false, k.labels, w.count), (true, k.ring, if w.fan.of.is_some() { w.fan.count } else { 0 })];
    for (ring, labels, count) in rings {
        let size = size * small(if ring { w.fan.sides() } else { w.count });
        let place = |w: &Wheel, i: usize| if ring { w.fan_label(i, skin.shape.label_radius, skin.shape.open_turn) } else { w.label(i, skin.shape.label_radius, skin.shape.open_turn) };
        let mut fits = Vec::new();
        for (i, l) in labels.iter().take(count).enumerate() {
            let (x, y, ..) = place(&still, i);
            // some skins draw a plate for the name, and there it stays on it
            let out = place(&lit, i);
            let aside = if plated { 0.0 } else { still.seat(ring, i, (x, y), size / r, EDGE) };
            let x = x + aside;
            // a picked name is a little larger, and it stays inside as well
            let room = |t: &crate::text::Line, tall: f32| {
                let at = |p| still.room(ring, i, p, (t.w * GROWS / r, size * tall * GROWS / r), EDGE);
                if !plated { return at((x, y)); }
                let part = if ring { std::f32::consts::PI / w.fan.sides() as f32 / 2.0 } else { std::f32::consts::PI / w.count.max(3) as f32 };
                let plate = if skin.shape.plate > 0.0 { skin.shape.plate * 2.0 * part.sin() * x.hypot(y) * r / (t.w * GROWS) } else { 1.0 };
                at((x, y)).min(at((out.0, out.1))).min(plate)
            };
            let one = text.line(l, font, size, weight, r * 4.0, false)?;
            let fit = room(&one, 0.95);
            // two rows only when they make the letters clearly larger
            let two = if fit < 0.92 { text.two_rows(l, font, size, weight)?.map(|t| (room(&t, 1.95), t)).filter(|t| t.0 > fit * 1.12) } else { None };
            fits.push((two.unwrap_or((fit, one)), aside));
        }
        // letters of one size look calm, so everybody follows the tightest slice, down to a point
        let common = fits.iter().map(|f| f.0.0).fold(1.0, f32::min).max(0.78);
        let open = if ring { w.fan.open.x } else { w.open.x };
        for (i, ((fit, line), aside)) in fits.into_iter().enumerate() {
            let (x, y, show, _) = place(&calm, i);
            let heat = if ring { w.fan.heat[i].x } else { w.heat[i].x }.clamp(0.0, 1.0);
            let x = x + aside * open;
            let fit = fit.min(common).max(0.45);
            frame.slice[i][if ring { 3 } else { 1 }] = line.w * fit * 0.5 / r;
            // under the name, or above or beside it where the slice has more room
            if if ring { k.opens.1 } else { k.opens.0 }.get(i) == Some(&true) && (ring || w.subs[i] == 0) {
                let (up, out) = ((line.h * fit * 0.5 + sign.1 + 0.014 * r) / r, (line.w * fit * 0.5 + sign.0 + 0.03 * r) / r);
                let (a, b) = (sign.0 / r, sign.1 / r);
                let there = |p: &(f32, f32)| [(-a, -b), (a, -b), (-a, b), (a, b)].iter().all(|c| still.holds(ring, i, x + p.0 + c.0, y + p.1 + c.1, EDGE * 0.6));
                if let Some(p) = [(0.0, -up), (0.0, up), (-out, 0.0), (out, 0.0)].into_iter().find(there) { signs.push((x + p.0, y + p.1, show, heat)); }
            }
            lines.push((line, x, y, show, heat, fit));
        }
    }
    gpu.draw(c, &k.dress.ps, &frame, k.picture, k.only);

    let small = matches!(k.behind, Behind::Thumb { .. });
    if small {
        return Ok(());
    }
    unsafe {
        gpu.d2d.SetTarget(&c.bitmap);
        gpu.d2d.BeginDraw();
        let (cool, hot) = (skin.color("text"), skin.color("text_picked"));
        for (line, x, y, show, heat, fit) in &lines {
            let mix = std::array::from_fn(|i| cool[i] + (hot[i] - cool[i]) * heat);
            line.middle(&gpu.d2d, k.at.0 + x * r, k.at.1 - y * r, fit * (1.0 + (GROWS - 1.0) * heat), mix, *show);
        }
        // a small arrow on every slice that has more to offer
        for i in (0..w.count).filter(|i| w.subs[*i] > 0) {
            let (_, _, show, heat) = w.label(i, 0.7, 0.0);
            let mine = if w.fan.of == Some(i) { w.fan.open.x.clamp(0.0, 1.0) } else { 0.0 };
            let at = 0.925 + 0.05 * heat + 0.03 * mine;
            let a = i as f32 / n * std::f32::consts::TAU - w.twist * (at - 0.7) - (1.0 - w.open.x) * skin.shape.open_turn;
            let (dx, dy) = (a.sin(), -a.cos());
            let (px, py) = (k.at.0 + dx * at * r, k.at.1 + dy * at * r);
            let s = (0.024 * r).max(2.8);
            let mix = std::array::from_fn(|i| cool[i] + (hot[i] - cool[i]) * heat);
            if let Ok(b) = gpu.d2d.CreateSolidColorBrush(&rgba(mix, show * (0.62 + 0.38 * heat) * (1.0 - 0.6 * mine)), None) {
                let tip = Vector2 { X: px + dx * s * 0.6, Y: py + dy * s * 0.6 };
                for side in [-1.0, 1.0] {
                    let from = Vector2 { X: px - dx * s * 0.5 - dy * s * side, Y: py - dy * s * 0.5 + dx * s * side };
                    gpu.d2d.DrawLine(from, tip, &b, (0.0105 * r).max(1.6), &gpu.round);
                }
            }
        }
        // a small window where one opens, so it is clear that nothing happens yet
        for (x, y, show, heat) in signs {
            let (px, py) = (k.at.0 + x * r, k.at.1 - y * r);
            let mix = std::array::from_fn(|i| cool[i] + (hot[i] - cool[i]) * heat);
            if let Ok(b) = gpu.d2d.CreateSolidColorBrush(&rgba(mix, show * (0.66 + 0.34 * heat)), None) {
                let (a, h, t) = (sign.0, sign.1, (0.009 * r).max(1.3));
                let line = |x: f32, y: f32, u: f32, v: f32| gpu.d2d.DrawLine(Vector2 { X: px + x, Y: py + y }, Vector2 { X: px + u, Y: py + v }, &b, t, &gpu.round);
                line(-a, -h, a, -h); line(a, -h, a, h); line(a, h, -a, h); line(-a, h, -a, -h);
                line(-a, -h * 0.28, a, -h * 0.28);
            }
        }
        let ink = skin.color("text_center");
        let show = ((w.open.x - 0.55) / 0.35).clamp(0.0, 1.0);
        let big = size.max(12.0 * grow) * 1.06;
        let (bold, plain) = k.centre;
        let long = plain.chars().count() > 22 || plain.contains('\n');
        let title = text.line(bold, font, big, weight.max(600.0), r * 0.62, false)?;
        let (small, light, across) = (if long { big * 0.76 } else { big * 0.88 }, (weight - 100.0).max(400.0), r * 0.62);
        let note = if long { text.centred(plain, font, small, light, across)? } else { text.line(plain, font, small, light, across, false)? };
        let tall = title.h + if plain.is_empty() { 0.0 } else { note.h };
        title.middle(&gpu.d2d, k.at.0, k.at.1 - tall / 2.0 + title.h / 2.0, 1.0, ink, show);
        if !plain.is_empty() {
            note.middle(&gpu.d2d, k.at.0, k.at.1 + tall / 2.0 - note.h / 2.0, 1.0, ink, show * 0.92);
        }
        if let Some((on, all)) = k.page.filter(|p| p.1 > 1) {
            let (gap, dot) = (0.052 * r, (0.0125 * r).max(1.6));
            for i in 0..all {
                let x = k.at.0 + (i as f32 - (all as f32 - 1.0) / 2.0) * gap;
                if let Ok(b) = gpu.d2d.CreateSolidColorBrush(&rgba(ink, show * if i == on { 0.95 } else { 0.32 }), None) {
                    let wide = if i == on { dot * 1.25 } else { dot };
                    gpu.d2d.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: k.at.1 + 0.265 * r }, radiusX: wide, radiusY: wide }, &b);
                }
            }
        }
        let done = gpu.d2d.EndDraw(None, None);
        gpu.d2d.SetTarget(None);
        done?;
    }
    Ok(())
}
