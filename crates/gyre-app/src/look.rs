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

/// The names of the other wheels, in a row under the wheel. `at` is the middle of the row. Gives where each one is.
#[allow(clippy::too_many_arguments)]
pub fn names(p: &Pen, ui: &mut Ui, page: &gyre_skin::Page, names: &[String], on: usize, at: (f32, f32), solid: f32) -> Vec<Area> {
    let (ink, paper) = colours(page);
    let (h, size) = (34.0, 13.5);
    let wide: Vec<f32> = names.iter().map(|n| p.wide(n, size, 600.0) + 30.0).collect();
    let all: f32 = wide.iter().sum();
    let row = area(at.0 - all / 2.0 - 3.0, at.1 - h / 2.0, all + 6.0, h);
    p.fill(row, h, paper, 0.88 * solid);
    p.fill(row, h, ink, 0.05 * solid);
    p.rim(row, h, 1.0, ink, 0.26 * solid, 0.10 * solid);
    let left: f32 = wide[..on.min(wide.len())].iter().sum();
    let (mx, mw) = (ui.flow(1, left, 330.0, 30.0), ui.flow(2, wide.get(on).copied().unwrap_or(0.0), 330.0, 30.0));
    ui.marker(p, area(row.x + 3.0 + mx, row.y + 3.0, mw, h - 6.0), h, solid);
    let mut x = row.x + 3.0;
    names.iter().zip(&wide).map(|(n, w)| {
        p.mid(n, size, 600.0, x + w / 2.0, at.1, mix(ink, ui.tone.text, under(x - row.x - 3.0, *w, mx, mw)), solid * 0.96);
        x += w;
        area(x - w, row.y, *w, h)
    }).collect()
}

pub struct Look<'a> {
    pub dress: &'a Dressed,
    pub wheel: &'a Wheel,
    pub labels: &'a [String],
    /// The choices on the outer ring, when it is open.
    pub ring: &'a [String],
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
    // how wide a word can be in a slice: the slice's own width at the top, its depth at the side
    // (a curved slice leaves a straight word less of both)
    let bent = 1.0 / (1.0 + 0.16 * skin.shape.twist.abs());
    let room = |x: f32, y: f32, chord: f32, deep: f32| bent / ((y / chord).powi(2) + (x / deep).powi(2)).sqrt() * x.hypot(y).max(0.01);
    let mut frame = Frame::new(skin, w, k.at, c.size, r, k.time, k.behind);
    let mut lines = Vec::new();
    for (i, l) in k.labels.iter().take(w.count).enumerate() {
        let line = text.line(l, font, size * small(w.count), weight, r * 2.0, false)?;
        let (x, y, show, heat) = w.label(i, skin.shape.label_radius, skin.shape.open_turn);
        let chord = if n > 2.0 { 2.0 * (std::f32::consts::PI / n).sin() * skin.shape.label_radius } else { 0.8 };
        let fit = (room(x, y, chord * 0.84, 0.56).clamp(0.2, 0.8) * r / line.w).min(1.0);
        frame.slice[i][1] = line.w * fit * 0.5 / r;
        lines.push((line, x, y, show, heat, fit));
    }
    if w.fan.of.is_some() {
        // the ring is about twice as far out, so its slices have a little more room than their angle says
        let chord = 2.0 * (std::f32::consts::PI / w.fan.sides() as f32 / 2.0).sin() * 1.38;
        for (i, l) in k.ring.iter().take(w.fan.count).enumerate() {
            let line = text.line(l, font, size * small(w.fan.sides()), weight, r * 2.0, false)?;
            let (x, y, show, heat) = w.fan_label(i, skin.shape.label_radius, skin.shape.open_turn);
            let fit = (room(x, y, chord * 0.84, 0.43).clamp(0.2, 0.6) * r / line.w).min(1.0);
            frame.slice[i][3] = line.w * fit * 0.5 / r;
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
            line.middle(&gpu.d2d, k.at.0 + x * r, k.at.1 - y * r, fit * (1.0 + 0.08 * heat), mix, *show);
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
        let ink = skin.color("text_center");
        let show = ((w.open.x - 0.55) / 0.35).clamp(0.0, 1.0);
        let big = size.max(12.0 * grow) * 1.06;
        let (bold, plain) = k.centre;
        let long = plain.chars().count() > 22;
        let title = text.line(bold, font, big, weight.max(600.0), r * 0.62, false)?;
        let note = text.line(plain, font, if long { big * 0.76 } else { big * 0.88 }, (weight - 100.0).max(400.0), r * 0.62, long)?;
        let note = if long { note.centred() } else { note };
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
