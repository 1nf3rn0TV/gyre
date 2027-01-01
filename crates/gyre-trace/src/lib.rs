//! RGBA tracing for the Windows editor, recipes and command line.
use vtracer::{Clustering, ColorImage, Config, FitMode, Preset};

/// Count the dominant colour bins, leaving out rare antialiasing shades.
pub fn palette_size(px: &[u8], illustration: bool) -> usize {
    let mut bins = [0u32; 4096];
    let mut total = 0;
    for p in px.chunks_exact(4).step_by((px.len() / 262144).max(1)) {
        if p[3] < 128 { continue; }
        let [r, g, b, _] = [p[0],p[1],p[2],p[3]].map(|v| usize::from(v >> 4));
        bins[(r << 8) | (g << 4) | b] += 1;
        total += 1;
    }
    bins.sort_unstable_by(|a, b| b.cmp(a));
    let target = total * if illustration { 99 } else { 96 };
    let mut sum = 0;
    let count = bins.iter().position(|n| { sum += n; sum * 100 >= target }).unwrap_or(31) + 1;
    count.clamp(2, if illustration { 32 } else { 12 })
}


/// Sample visible colours and the proportion of dark strokes on paper.
pub fn detect(px: &[u8]) -> &'static str {
    let mut bins = [false; 4096];
    let (mut count, mut ink, mut paper, mut visible) = (0,0,0,0);
    for p in px.chunks_exact(4).step_by((px.len()/65536).max(1)) {
        if p[3] < 128 { continue; }
        visible += 1;
        if p[..3].iter().all(|&v| v < 72) { ink += 1; }
        if p[..3].iter().all(|&v| v > 235) { paper += 1; }
        let k = ((p[0] as usize >> 4) << 8) | ((p[1] as usize >> 4) << 4) | (p[2] as usize >> 4);
        if !bins[k] { count += 1; bins[k] = true; }
    }
    if ink > 0 && paper * 5 > visible * 4 && (paper+ink)*10 >= visible*9 { "lineart" }
    else if count <= 40 { "logo" } else if count <= 340 { "illustration" } else { "photo" }
}

pub fn trace(mut px: Vec<u8>, w: u32, h: u32, how: &str, colors: u8, detail: u8) -> Result<String, String> {
    if w == 0 || h == 0 || w as u64 * h as u64 > 16_777_216 || px.len() != w as usize * h as usize * 4 {
        return Err("Unsupported image size".into());
    }
    let how = if how == "auto" { detect(&px) } else { how };
    let binary = matches!(how, "bw" | "lineart");
    if binary {
        for p in px.chunks_exact_mut(4) {
            let a = p[3] as u32;
            for c in &mut p[..3] { *c = ((*c as u32 * a + 255 * (255-a)) / 255) as u8; }
            p[3] = 255;
        }
    }
    // The colour tracer keys only completely transparent pixels. A soft
    // shadow would otherwise become an opaque rectangle. Preserve faint
    // artwork on clear paper by measuring coverage relative to its peak.
    if !binary {
        let peak = px.chunks_exact(4).map(|p| p[3]).max().unwrap_or(0);
        let cutoff = peak.div_ceil(2).max(1);
        for p in px.chunks_exact_mut(4) { p[3] = if p[3] < cutoff { 0 } else { 255 }; }
    }
    let mut c = Config::from_preset(match how { "bw" | "lineart" => Preset::Bw, "photo" => Preset::Photo, _ => Preset::Poster });
    if binary {
        c.clustering = Clustering::Binary;
        if how == "lineart" { c.mode = FitMode::LineArt; c.filter_speckle = 0; }
    } else if colors > 0 {
        c.max_colors = Some(colors.into());
    } else if matches!(how, "logo" | "illustration") {
        c.max_colors = Some(palette_size(&px, how == "illustration"));
    }
    let delta = i32::from(detail) - 50;
    c.corner_threshold = (c.corner_threshold - delta / 2 - if how == "logo" { 15 } else { 0 }).clamp(10, 180);
    if detail > 75 { c.filter_speckle = c.filter_speckle.min(1); }
    c.simplify = Some(0.6 * 2f64.powf(-f64::from(delta) / 25.0));
    c.optimize = 2;
    let img = ColorImage { pixels: px, width: w as usize, height: h as usize };
    c.build().map_err(|e| e.to_string())?.to_svg(&img).map_err(|e| e.to_string())
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auto_distinguishes_ink_and_logos() {
        let mut px = vec![255; 400];
        px[..3].fill(0);
        assert_eq!(detect(&px), "lineart");
        px[0] = 245;
        assert_eq!(detect(&px), "logo");
        assert!(trace(px, 20, 20, "auto", 0, 50).is_err());
    }
}
