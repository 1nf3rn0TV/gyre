//! Tabler's icons, drawn from their SVG files in the colour and size that is needed.

use crate::ui::{self, Area, Pen, Rgb};
use std::collections::HashMap;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

macro_rules! icons { ($($n:literal)*) => { const ALL: &[(&str, &str)] = &[$(($n, include_str!(concat!("../icons/", $n, ".svg")))),*]; } }
icons!("eraser" "crop" "resize" "blur" "mood-smile" "brush" "polaroid" "adjustments" "scissors" "cut" "volume-3" "tag" "files" "signature" "eye-off" "typography" "transform" "forms" "info-circle" "layout-collage" "message-2" "copy" "check");

/// The icons a window has drawn so far.
#[derive(Default)]
pub struct Icons(HashMap<(&'static str, [u8; 3], u32), ID2D1Bitmap1>);

impl Icons {
    /// In the middle of this area, as large as it.
    pub fn draw(&mut self, p: &Pen, name: &'static str, a: Area, c: Rgb, o: f32) {
        let side = (a.h * p.s).round().max(1.0) as u32;
        // colours glide, and nobody sees a step of 1 in 32
        let c = c.map(|v| ((v.clamp(0.0, 1.0) * 31.0).round() * 255.0 / 31.0) as u8);
        let key = (name, c, side);
        if !self.0.contains_key(&key) {
            // another skin or another screen: start anew before the old ones pile up
            if self.0.len() > 400 { self.0.clear(); }
            let Some(svg) = ALL.iter().find(|i| i.0 == name).map(|i| i.1.replace("currentColor", &format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])).replace("stroke-width=\"2\"", "stroke-width=\"1.75\"")) else { return };
            let Ok(b) = gyre_tools::svg::draw(&svg, side, side).and_then(|i| ui::bitmap(p.d, &i)) else { return };
            self.0.insert(key, b);
        }
        // on whole pixels, or thin lines get soft
        let whole = |v: f32| (v * p.s).round() / p.s;
        if let Some(b) = self.0.get(&key) { p.image(b, ui::area(whole(a.x), whole(a.y), side as f32 / p.s, side as f32 / p.s), 0.0, o); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_draws() {
        for (n, svg) in ALL {
            let i = gyre_tools::svg::draw(&svg.replace("currentColor", "#ff0000"), 40, 40).unwrap();
            assert!(i.pixels().filter(|p| p[3] > 200 && p[0] > 200).count() > 40, "{n}");
        }
    }
}
