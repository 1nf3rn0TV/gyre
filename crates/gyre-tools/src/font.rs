//! Fonts: for the desktop, for the web, and as a picture of their letters.

use crate::kind::ext_of;
use crate::To;
use anyhow::{anyhow, bail, Result};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

fn be32(b: &[u8], i: usize) -> Result<u32> {
    Ok(u32::from_be_bytes(b.get(i..i + 4).ok_or_else(|| anyhow!("This font is damaged"))?.try_into()?))
}
fn be16(b: &[u8], i: usize) -> Result<u16> {
    Ok(u16::from_be_bytes(b.get(i..i + 2).ok_or_else(|| anyhow!("This font is damaged"))?.try_into()?))
}

/// The plain font inside any wrapper.
pub fn plain(p: &Path) -> Result<Vec<u8>> {
    let b = std::fs::read(p)?;
    match b.get(..4) {
        Some(b"wOFF") => wuff::decompress_woff1(&b).map_err(|_| anyhow!("This font is damaged")),
        Some(b"wOF2") => wuff::decompress_woff2(&b).map_err(|_| anyhow!("This font is damaged")),
        Some(b"ttcf") => face(&b, 0),
        Some([0, 1, 0, 0] | b"OTTO" | b"true") => Ok(b),
        _ if ext_of(p) == "eot" => uneot(&b),
        _ => bail!("This is not a font Gyre knows"),
    }
}

/// One font out of a collection.
fn face(b: &[u8], i: usize) -> Result<Vec<u8>> {
    let at = be32(b, 12 + i * 4)? as usize;
    let n = be16(b, at + 4)? as usize;
    let mut t = Vec::new();
    for k in 0..n {
        let r = at + 12 + k * 16;
        let (from, len) = (be32(b, r + 8)? as usize, be32(b, r + 12)? as usize);
        t.push((b.get(r..r + 4).unwrap_or_default().to_vec(), b.get(from..from + len).ok_or_else(|| anyhow!("This font is damaged"))?.to_vec()));
    }
    Ok(build(&b[at..at + 4], &t))
}

fn sum(b: &[u8]) -> u32 {
    b.chunks(4).fold(0u32, |s, c| { let mut w = [0; 4]; w[..c.len()].copy_from_slice(c); s.wrapping_add(u32::from_be_bytes(w)) })
}

fn build(kind: &[u8], tables: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let n = tables.len() as u16;
    let top = 1u16 << n.max(1).ilog2();
    let mut o = kind.to_vec();
    for v in [n, top * 16, top.ilog2() as u16, n * 16 - top * 16] { o.extend(v.to_be_bytes()); }
    let mut at = 12 + 16 * n as usize;
    for (tag, d) in tables { o.extend(tag); o.extend(sum(d).to_be_bytes()); o.extend((at as u32).to_be_bytes()); o.extend((d.len() as u32).to_be_bytes()); at += d.len().next_multiple_of(4); }
    for (_, d) in tables { o.extend(d); o.resize(o.len().next_multiple_of(4), 0); }
    o
}

fn uneot(b: &[u8]) -> Result<Vec<u8>> {
    let le = |i: usize| b.get(i..i + 4).map(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]])).ok_or_else(|| anyhow!("This font is damaged"));
    let (size, flags) = (le(4)? as usize, le(12)?);
    if flags & 4 != 0 { bail!("This old web font is packed in a way only Internet Explorer could read"); }
    let mut f = b.get(b.len().checked_sub(size).ok_or_else(|| anyhow!("This font is damaged"))?..).unwrap_or_default().to_vec();
    if flags & 0x1000_0000 != 0 { f.iter_mut().for_each(|v| *v ^= 0x50); }
    Ok(f)
}

fn tables(f: &[u8]) -> Result<Vec<([u8; 4], u32, &[u8])>> {
    (0..be16(f, 4)? as usize).map(|k| {
        let r = 12 + k * 16;
        let (at, len) = (be32(f, r + 8)? as usize, be32(f, r + 12)? as usize);
        Ok((f[r..r + 4].try_into()?, be32(f, r + 4)?, f.get(at..at + len).ok_or_else(|| anyhow!("This font is damaged"))?))
    }).collect()
}

fn woff(f: &[u8]) -> Result<Vec<u8>> {
    let t = tables(f)?;
    let mut dir = Vec::new();
    let mut body: Vec<u8> = Vec::new();
    let start = 44 + 20 * t.len();
    for (tag, check, d) in &t {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        z.write_all(d)?;
        let z = z.finish()?;
        let use_z = z.len() < d.len();
        let out: &[u8] = if use_z { &z } else { d };
        dir.extend(tag);
        for v in [(start + body.len()) as u32, out.len() as u32, d.len() as u32, *check] { dir.extend(v.to_be_bytes()); }
        body.extend(out);
        body.resize(body.len().next_multiple_of(4), 0);
    }
    let whole = 12 + 16 * t.len() + t.iter().map(|t| t.2.len().next_multiple_of(4)).sum::<usize>();
    let mut o = b"wOFF".to_vec();
    o.extend(&f[..4]);
    o.extend(((start + body.len()) as u32).to_be_bytes());
    o.extend((t.len() as u16).to_be_bytes());
    o.extend([0, 0]);
    o.extend((whole as u32).to_be_bytes());
    o.extend([0, 1, 0, 0]);
    o.extend([0; 20]);
    o.extend(dir);
    o.extend(body);
    Ok(o)
}

fn eot(f: &[u8]) -> Result<Vec<u8>> {
    let face = ttf_parser::Face::parse(f, 0).map_err(|_| anyhow!("This font is damaged"))?;
    let os2 = tables(f)?.into_iter().find(|t| &t.0 == b"OS/2").map(|t| t.2).ok_or_else(|| anyhow!("This font has no facts for Windows"))?;
    let check = tables(f)?.into_iter().find(|t| &t.0 == b"head").and_then(|t| be32(t.2, 8).ok()).unwrap_or(0);
    let name = |id: u16| -> Vec<u8> { face.names().into_iter().find(|n| n.name_id == id && n.is_unicode()).and_then(|n| n.to_string()).unwrap_or_default().encode_utf16().flat_map(u16::to_le_bytes).collect() };
    let mut o = vec![0u8; 8];
    o.extend(0x0002_0001u32.to_le_bytes());
    o.extend(0u32.to_le_bytes());
    o.extend(os2.get(32..42).unwrap_or(&[0; 10]));
    o.extend([1, face.is_italic() as u8]);
    o.extend((face.weight().to_number() as u32).to_le_bytes());
    o.extend([0, 0]);
    o.extend(0x504cu16.to_le_bytes());
    for i in 0..4 { o.extend(be32(os2, 42 + i * 4)?.to_le_bytes()); }
    for i in 0..2 { o.extend(be32(os2, 78 + i * 4).unwrap_or(0).to_le_bytes()); }
    o.extend(check.to_le_bytes());
    o.extend([0; 16]);
    o.extend([0, 0]);
    for id in [1, 2, 5, 4] { let n = name(id); o.extend((n.len() as u16).to_le_bytes()); o.extend(n); o.extend([0, 0]); }
    o.extend([0, 0]);
    o.extend(f);
    let size = o.len() as u32;
    o[..4].copy_from_slice(&size.to_le_bytes());
    o[4..8].copy_from_slice(&(f.len() as u32).to_le_bytes());
    Ok(o)
}

fn is_otf(f: &[u8]) -> bool {
    f.starts_with(b"OTTO")
}

pub fn name(f: &[u8]) -> String {
    ttf_parser::Face::parse(f, 0).ok().and_then(|f| f.names().into_iter().find(|n| n.name_id == 4 && n.is_unicode()).and_then(|n| n.to_string())).unwrap_or_default()
}

/// The letters of a font on one page.
/// The name Windows lists a font under.
pub fn full_name(p: &Path) -> Result<String> {
    Ok(name(&plain(p)?))
}

pub fn sheet(f: &[u8]) -> Result<String> {
    let face = ttf_parser::Face::parse(f, 0).map_err(|_| anyhow!("This font is damaged"))?;
    struct Pen(String, f32, f32, f32);
    impl ttf_parser::OutlineBuilder for Pen {
        fn move_to(&mut self, x: f32, y: f32) { self.0 += &format!("M{:.1} {:.1}", self.1 + x * self.3, self.2 - y * self.3); }
        fn line_to(&mut self, x: f32, y: f32) { self.0 += &format!("L{:.1} {:.1}", self.1 + x * self.3, self.2 - y * self.3); }
        fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { self.0 += &format!("Q{:.1} {:.1} {:.1} {:.1}", self.1 + a * self.3, self.2 - b * self.3, self.1 + x * self.3, self.2 - y * self.3); }
        fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { self.0 += &format!("C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}", self.1 + a * self.3, self.2 - b * self.3, self.1 + c * self.3, self.2 - d * self.3, self.1 + x * self.3, self.2 - y * self.3); }
        fn close(&mut self) { self.0.push('Z'); }
    }
    let em = face.units_per_em() as f32;
    let mut pen = Pen(String::new(), 0.0, 0.0, 0.0);
    // letters it has not are left out; a font of signs shows its first ones
    let line = |pen: &mut Pen, t: &str, y: f32, size: f32| {
        let k = size / em;
        let wide: f32 = t.chars().filter_map(|c| face.glyph_index(c)).map(|g| face.glyph_hor_advance(g).unwrap_or(0) as f32 * k).sum();
        let k = if wide > 1040.0 { k * 1040.0 / wide } else { k };
        (pen.1, pen.2, pen.3) = (80.0, y, k);
        for g in t.chars().filter_map(|c| face.glyph_index(c)) { face.outline_glyph(g, pen); pen.1 += face.glyph_hor_advance(g).unwrap_or(0) as f32 * k; }
    };
    let title = name(f);
    if face.glyph_index('a').is_some() || face.glyph_index('A').is_some() {
        line(&mut pen, if title.is_empty() { "Font" } else { &title }, 170.0, 92.0);
        for (i, t) in ["ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxyz", "0123456789 .,:;!?&@#%()[]{}/*+-=", "ÀÂÄÇÉÈÊËÎÏÑÔÖÙÛÜŒ àâäçéèêëîïñôöùûüœ € £ $"].iter().enumerate() { line(&mut pen, t, 300.0 + i as f32 * 86.0, 56.0); }
        line(&mut pen, "The quick brown fox jumps over the lazy dog.", 690.0, 40.0);
        line(&mut pen, "Portez ce vieux whisky au juge blond qui fume.", 752.0, 40.0);
    } else {
        let mut n = 0;
        for g in 1..face.number_of_glyphs() {
            let g = ttf_parser::GlyphId(g);
            let k = 64.0 / em;
            (pen.1, pen.2, pen.3) = (90.0 + (n % 12) as f32 * 86.0, 130.0 + (n / 12) as f32 * 92.0, k);
            if face.outline_glyph(g, &mut pen).is_some() { n += 1; }
            if n == 84 { break; }
        }
    }
    Ok(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1200 820\" width=\"1200\" height=\"820\"><rect width=\"1200\" height=\"820\" fill=\"#fff\"/><path d=\"{}\" fill=\"#1c1b22\"/></svg>", pen.0))
}

pub fn convert(src: &Path, target: &str, to: &To, cx: crate::Cx) -> Result<PathBuf> {
    let f = plain(src)?;
    let p = to.file(target);
    let out = match target {
        "woff" => woff(&f)?,
        "woff2" => ttf2woff2::encode(&f, ttf2woff2::BrotliQuality::default()).map_err(|e| anyhow!("{e}"))?,
        "eot" => eot(&f)?,
        "svg" => sheet(&f)?.into_bytes(),
        "png" => { crate::svg::draw(&sheet(&f)?, 2400, 1640)?.save(&p)?; return Ok(p) }
        "ttf" | "otf" if is_otf(&f) == (target == "otf") => f,
        // the two keep their curves in different ways
        "ttf" | "otf" => {
            let t = crate::Temp::new()?;
            let bare = t.0.join(format!("{}.{}", to.stem, if is_otf(&f) { "otf" } else { "ttf" }));
            std::fs::write(&bare, f)?;
            return crate::rare::convert(&bare, target, to, "", cx)?.into_iter().next().ok_or_else(|| anyhow!("Nothing came out of this font"));
        }
        t => bail!("A font can not become {t}"),
    };
    std::fs::write(&p, out)?;
    Ok(p)
}

/// What a font really is, whatever wrapper it comes in: `ttf` or `otf`.
pub fn inside(p: &Path) -> &'static str {
    let mut b = [0u8; 64];
    let _ = std::fs::File::open(p).and_then(|mut f| f.read(&mut b));
    if b.starts_with(b"OTTO") || matches!(&b[..4], b"wOFF" | b"wOF2") && &b[4..8] == b"OTTO" { "otf" } else { "ttf" }
}

/// Every font of a collection in a file of its own.
pub fn split(src: &Path, to: &To) -> Result<PathBuf> {
    let b = std::fs::read(src)?;
    if !b.starts_with(b"ttcf") { bail!("There is only one font in this file"); }
    let dir = to.folder("fonts")?;
    for i in 0..be32(&b, 8)? as usize {
        let f = face(&b, i)?;
        let n = crate::mail::clean(&name(&f));
        std::fs::write(crate::free_name(&dir, if n.is_empty() { "font" } else { &n }, if is_otf(&f) { "otf" } else { "ttf" }), f)?;
    }
    Ok(dir)
}

pub fn facts(src: &Path) -> Result<Vec<(String, String)>> {
    let f = plain(src)?;
    let face = ttf_parser::Face::parse(&f, 0).map_err(|_| anyhow!("This font is damaged"))?;
    let n = |id: u16| face.names().into_iter().find(|n| n.name_id == id && n.is_unicode()).and_then(|n| n.to_string()).unwrap_or_default();
    Ok([("Name", n(4)), ("Family", n(1)), ("Style", n(2)), ("Version", n(5)), ("Made by", n(9)), ("Licence", n(13)), ("Letters", face.number_of_glyphs().to_string()), ("Weight", face.weight().to_number().to_string()), ("Changes with sliders", face.variation_axes().into_iter().map(|a| a.tag.to_string()).collect::<Vec<_>>().join(", "))].into_iter().filter(|f| !f.1.is_empty()).map(|(k, v)| (k.to_string(), v)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_go_round() {
        let src = Path::new("C:/Windows/Fonts/arial.ttf");
        if !src.is_file() { return; }
        let t = crate::Temp::new().unwrap();
        let want = plain(src).unwrap();
        let glyphs = |f: &[u8]| { let f = ttf_parser::Face::parse(f, 0).unwrap(); (f.number_of_glyphs(), f.glyph_index('é'), f.glyph_hor_advance(f.glyph_index('W').unwrap())) };
        for k in ["woff", "woff2", "eot"] {
            let p = convert(src, k, &To::new(&t.0, src, ""), crate::tests::cx()).unwrap_or_else(|e| panic!("{k}: {e:#}"));
            assert_eq!(glyphs(&plain(&p).unwrap()), glyphs(&want), "{k}");
            assert_eq!(inside(&p), "ttf");
        }
        assert!(convert(src, "png", &To::new(&t.0, src, ""), crate::tests::cx()).unwrap().metadata().unwrap().len() > 20_000);
        assert!(facts(src).unwrap().iter().any(|f| f.1 == "Arial"));
    }
}
