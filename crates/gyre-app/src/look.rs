//! Drawing a wheel with its text. The same code draws it on the desktop, in the studio and in test pictures.

use crate::gpu::{Behind, Canvas, Frame, Gpu};
use crate::text::Text;
use anyhow::Result;
use gyre_skin::Skin;
use gyre_wheel::Wheel;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::{ID3D11PixelShader, ID3D11ShaderResourceView};

/// A skin that is ready to draw.
#[derive(Clone)]
pub struct Dressed {
    pub skin: Skin,
    pub ps: ID3D11PixelShader,
}

pub struct Look<'a> {
    pub dress: &'a Dressed,
    pub wheel: &'a Wheel,
    pub labels: &'a [String],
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
    let mut frame = Frame::new(skin, w, k.at, c.size, r, k.time, k.behind);
    let mut lines = Vec::new();
    for (i, l) in k.labels.iter().take(w.count).enumerate() {
        let line = text.line(l, font, size, weight, r * 2.0, false)?;
        let (x, y, show, heat) = w.label(i, skin.shape.label_radius, skin.shape.open_turn);
        let side = (x / x.hypot(y).max(0.01)).abs();
        let chord = if n > 2.0 { 2.0 * (std::f32::consts::PI / n).sin() * skin.shape.label_radius } else { 0.8 };
        let room = (chord * (1.0 - side) + 0.60 * side).clamp(0.2, 0.8) * r * 0.94;
        let fit = (room / line.w).min(1.0);
        frame.slice[i][1] = line.w * fit * 0.5 / r;
        lines.push((line, x, y, show, heat, fit));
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
        let done = gpu.d2d.EndDraw(None, None);
        gpu.d2d.SetTarget(None);
        done?;
    }
    Ok(())
}
