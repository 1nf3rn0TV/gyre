//! Opening any picture and saving it in any format.

use crate::exif::{self, Exif};
use crate::kind::{ext_of, usual};
use crate::{win, Cx, Temp};
use anyhow::{anyhow, bail, Context, Result};
use gyre_engines::tools::{self, Tool};
use gyre_engines::{ffmpeg, native, still};
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};
use std::io::{Cursor, Read};
use std::path::Path;

/// Open a picture the right way up, whatever made it.
pub fn open(path: &Path) -> Result<DynamicImage> {
    let ext = ext_of(path);
    match ext.as_str() {
        "svg" | "svgz" => return Ok(DynamicImage::ImageRgba8(crate::svg::draw_file(path, None)?)),
        "psd" | "psb" => return psd(&std::fs::read(path)?).map(DynamicImage::ImageRgba8),
        "kra" | "ora" => return in_zip(path, &["mergedimage.png", "preview.png", "Thumbnails/thumbnail.png"]),
        "livp" => return in_zip(path, &[".heic", ".jpg", ".jpeg"]),
        "icns" => return icns(&std::fs::read(path)?),
        "jxl" => {
            let d = jxl_oxide::integration::JxlDecoder::new(std::io::BufReader::new(std::fs::File::open(path)?))?;
            return Ok(DynamicImage::from_decoder(d)?);
        }
        "clip" => return png_inside(&std::fs::read(path)?).context("There is no preview in this Clip Studio file"),
        "ai" => {
            if let Ok(p) = win::Pages::open(path) {
                return p.draw_at(0, 200.0);
            }
        }
        _ => {}
    }
    let raw = crate::kind::kind_of_ext(&ext) == crate::kind::Kind::Image && "cr2 cr3 crw nef nrw arw srf sr2 dng raf orf rw2 pef srw x3f erf kdc dcr mrw 3fr mef mos iiq rwl".split(' ').any(|e| e == ext);
    if raw {
        return win::open_picture(path).or_else(|_| jpeg_inside(&std::fs::read(path)?)).or_else(|_| by_ffmpeg(path));
    }
    if let Ok(img) = native::open(path) {
        // colours made for a wide screen look dull once the note about them is gone
        if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "tif" | "tiff") && wide(path) {
            if let Ok(img) = win::open_picture(path) {
                return Ok(img);
            }
        }
        return Ok(img);
    }
    win::open_picture(path)
        .or_else(|_| by_ffmpeg(path))
        .or_else(|_| by_magick(path))
        .map_err(|_| anyhow!("Gyre can not open this picture"))
}

/// Every page of a scan, or the one picture there is.
pub fn open_all(path: &Path) -> Result<Vec<DynamicImage>> {
    if matches!(ext_of(path).as_str(), "tif" | "tiff") {
        if let Ok(v) = win::open_frames(path) {
            if v.len() > 1 {
                return Ok(v);
            }
        }
    }
    Ok(vec![open(path)?])
}

pub fn save_tiff(pages: &[DynamicImage], dst: &Path) -> Result<()> {
    use tiff::encoder::{colortype::RGB8, compression::DeflateLevel, Compression, TiffEncoder};
    let mut e = TiffEncoder::new(std::io::BufWriter::new(std::fs::File::create(dst)?))?.with_compression(Compression::Deflate(DeflateLevel::Balanced));
    for p in pages {
        let p = p.to_rgb8();
        e.write_image::<RGB8>(p.width(), p.height(), &p)?;
    }
    Ok(())
}

pub fn decode_jp2(b: &[u8]) -> Result<DynamicImage> {
    let t = Temp::new()?;
    let p = t.0.join("a.jp2");
    std::fs::write(&p, b)?;
    open(&p)
}

/// The note that says colours are sRGB, as Windows ships it.
pub fn srgb_profile() -> Vec<u8> {
    let w = std::env::var_os("SystemRoot").unwrap_or("C:/Windows".into());
    std::fs::read(Path::new(&w).join("System32/spool/drivers/color/sRGB Color Space Profile.icm")).unwrap_or_default()
}

fn wide(path: &Path) -> bool {
    use image::ImageDecoder;
    let profile = || -> Option<Vec<u8>> { image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_decoder().ok()?.icc_profile().ok()? };
    profile().is_some_and(|p| !has(&p, b"sRGB") && !has(&p, b"s\0R\0G\0B"))
}

fn has(b: &[u8], what: &[u8]) -> bool {
    b.windows(what.len()).any(|w| w == what)
}

fn by_ffmpeg(path: &Path) -> Result<DynamicImage> {
    let exe = tools::find(Tool::Ffmpeg).ok_or_else(|| anyhow!("no FFmpeg"))?;
    let t = Temp::new()?;
    let out = t.0.join("a.png");
    let r = tools::hidden_command(exe).args(["-v", "error", "-nostdin", "-y", "-i"]).arg(path).args(["-frames:v", "1", "-update", "1"]).arg(&out).output()?;
    if !r.status.success() {
        bail!("FFmpeg can not read it");
    }
    Ok(image::open(&out)?)
}

fn by_magick(path: &Path) -> Result<DynamicImage> {
    let exe = tools::find(Tool::Magick).ok_or_else(|| anyhow!("no ImageMagick"))?;
    let t = Temp::new()?;
    let out = t.0.join("a.png");
    let mut first = path.as_os_str().to_owned();
    first.push("[0]");
    let r = tools::hidden_command(exe).args(["-density", "200"]).arg(first).args(["-auto-orient"]).arg(&out).output()?;
    if !r.status.success() {
        bail!("ImageMagick can not read it");
    }
    Ok(image::open(&out)?)
}

fn in_zip(path: &Path, names: &[&str]) -> Result<DynamicImage> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(path)?)?;
    let all: Vec<String> = z.file_names().flatten().map(|n| n.into_owned()).collect();
    let name = names.iter().find_map(|n| all.iter().find(|a| a.to_lowercase().ends_with(&n.to_lowercase()))).ok_or_else(|| anyhow!("There is no picture in this file"))?;
    let mut data = Vec::new();
    z.by_name(name)?.take(300 << 20).read_to_end(&mut data)?;
    match image::load_from_memory(&data) {
        Ok(i) => Ok(i),
        Err(_) => {
            let t = Temp::new()?;
            let p = t.0.join(format!("a.{}", ext_of(Path::new(name))));
            std::fs::write(&p, data)?;
            open(&p)
        }
    }
}

fn png_inside(b: &[u8]) -> Result<DynamicImage> {
    let at = b.windows(8).position(|w| w == b"\x89PNG\r\n\x1a\n").ok_or_else(|| anyhow!("nothing"))?;
    Ok(image::load_from_memory_with_format(&b[at..], image::ImageFormat::Png)?)
}

/// Camera files carry a finished JPEG. The largest one is as good as the photo.
fn jpeg_inside(b: &[u8]) -> Result<DynamicImage> {
    let starts: Vec<usize> = b.windows(3).enumerate().filter(|(_, w)| w == &[0xff, 0xd8, 0xff]).map(|(i, _)| i).collect();
    let mut best: Option<(u64, usize)> = None;
    for s in starts.into_iter().take(40) {
        if let Ok((w, h)) = image::ImageReader::with_format(Cursor::new(&b[s..]), image::ImageFormat::Jpeg).into_dimensions() {
            let n = w as u64 * h as u64;
            if best.is_none_or(|x| n > x.0) {
                best = Some((n, s));
            }
        }
    }
    let (_, s) = best.ok_or_else(|| anyhow!("Gyre can not open this camera file"))?;
    let mut img = image::load_from_memory_with_format(&b[s..], image::ImageFormat::Jpeg)?;
    if let Some(turn) = Exif::find(b).and_then(|e| e.tags().into_iter().find(|t| t.id == 0x0112)?.text.parse().ok()) {
        if let Some(o) = image::metadata::Orientation::from_exif(turn) {
            img.apply_orientation(o);
        }
    }
    Ok(img)
}

/// The finished picture every Photoshop file ends with.
fn psd(b: &[u8]) -> Result<RgbaImage> {
    let bad = || anyhow!("This Photoshop file can not be read");
    let at16 = |i: usize| b.get(i..i + 2).map(|v| u16::from_be_bytes([v[0], v[1]]) as usize).ok_or_else(bad);
    let at32 = |i: usize| b.get(i..i + 4).map(|v| u32::from_be_bytes([v[0], v[1], v[2], v[3]]) as usize).ok_or_else(bad);
    if !b.starts_with(b"8BPS") {
        return Err(bad());
    }
    let big = at16(4)? == 2;
    let (channels, h, w, depth, mode) = (at16(12)?, at32(14)?, at32(18)?, at16(22)?, at16(24)?);
    if w == 0 || h == 0 || w * h > 400_000_000 || !matches!(depth, 8 | 16) || channels > 56 {
        return Err(bad());
    }
    let mut i = 26;
    let colours = b.get(i + 4..i + 4 + at32(i)?).ok_or_else(bad)?;
    i += 4 + at32(i)?;
    i += 4 + at32(i)?;
    i += if big { 8 + ((at32(i)? << 32) | at32(i + 4)?) } else { 4 + at32(i)? };
    let packed = at16(i)?;
    i += 2;
    let row = w * depth / 8;
    let used = channels.min(if mode == 4 { 5 } else { 4 });
    let mut planes = vec![vec![0u8; row * h]; used];
    match packed {
        0 => {
            for (c, p) in planes.iter_mut().enumerate() {
                p.copy_from_slice(b.get(i + c * row * h..i + (c + 1) * row * h).ok_or_else(bad)?);
            }
        }
        1 => {
            let each = if big { 4 } else { 2 };
            let mut at = i + channels * h * each;
            for c in 0..channels {
                for y in 0..h {
                    let e = i + (c * h + y) * each;
                    let n = if big { at32(e)? } else { at16(e)? };
                    if let Some(p) = planes.get_mut(c) {
                        unpack(b.get(at..at + n).ok_or_else(bad)?, &mut p[y * row..(y + 1) * row]);
                    }
                    at += n;
                }
            }
        }
        _ => return Err(bad()),
    }
    let step = depth / 8;
    let get = |c: usize, n: usize| planes.get(c).map_or(255, |p| p[n * step]);
    let mul = |a: u8, k: u8| (a as u32 * k as u32 / 255) as u8;
    Ok(RgbaImage::from_fn(w as u32, h as u32, |x, y| {
        let n = y as usize * w + x as usize;
        Rgba(match mode {
            0 | 1 | 8 => [get(0, n), get(0, n), get(0, n), get(1, n)],
            2 => {
                let k = get(0, n) as usize;
                [0, 256, 512].map(|o| colours.get(k + o).copied().unwrap_or(0)).into_iter().chain([255]).collect::<Vec<_>>().try_into().unwrap_or([0; 4])
            }
            // saved inverted, so multiplying gives a fair picture
            4 => [mul(get(0, n), get(3, n)), mul(get(1, n), get(3, n)), mul(get(2, n), get(3, n)), get(4, n)],
            9 => {
                let [r, g, bl] = lab(get(0, n) as f32 / 2.55, get(1, n) as f32 - 128.0, get(2, n) as f32 - 128.0);
                [r, g, bl, get(3, n)]
            }
            _ => [get(0, n), get(1, n), get(2, n), get(3, n)],
        })
    }))
}

fn lab(l: f32, a: f32, b: f32) -> [u8; 3] {
    let y = (l + 16.0) / 116.0;
    let f = |t: f32| if t > 0.2069 { t * t * t } else { (t - 16.0 / 116.0) / 7.787 };
    let (x, y, z) = (0.9642 * f(a / 500.0 + y), f(y), 0.8249 * f(y - b / 200.0));
    let g = |v: f32| ((if v > 0.0031308 { 1.055 * v.powf(1.0 / 2.4) - 0.055 } else { 12.92 * v }).clamp(0.0, 1.0) * 255.0).round() as u8;
    [g(3.1339 * x - 1.6169 * y - 0.4906 * z), g(-0.9788 * x + 1.9161 * y + 0.0335 * z), g(0.0719 * x - 0.2290 * y + 1.4052 * z)]
}

/// PackBits, the small packing Photoshop, icons and TIFF share.
fn unpack(src: &[u8], dst: &mut [u8]) {
    let (mut i, mut o) = (0, 0);
    while i < src.len() && o < dst.len() {
        let n = src[i] as i8;
        i += 1;
        if n >= 0 {
            let k = (n as usize + 1).min(src.len() - i).min(dst.len() - o);
            dst[o..o + k].copy_from_slice(&src[i..i + k]);
            i += n as usize + 1;
            o += k;
        } else if n != -128 && i < src.len() {
            let k = (1 - n as isize) as usize;
            let k = k.min(dst.len() - o);
            dst[o..o + k].fill(src[i]);
            i += 1;
            o += k;
        }
    }
}

fn icns(b: &[u8]) -> Result<DynamicImage> {
    let mut best: Option<DynamicImage> = None;
    let mut i = 8;
    while let Some(head) = b.get(i..i + 8) {
        let n = u32::from_be_bytes([head[4], head[5], head[6], head[7]]) as usize;
        let Some(body) = b.get(i + 8..i + n.max(8)) else { break };
        let img = if body.starts_with(b"\x89PNG") { image::load_from_memory(body).ok() } else { None };
        if let Some(img) = img {
            if best.as_ref().is_none_or(|x| img.width() > x.width()) {
                best = Some(img);
            }
        }
        i += n.max(8);
    }
    best.ok_or_else(|| anyhow!("Gyre can not open this icon"))
}

// ---------- saving ----------

/// How to save a picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Save {
    /// 1 to 100.
    pub quality: u8,
    /// Keep every pixel as it is, where the format can.
    pub lossless: bool,
    /// At most this many colours, for PNG and GIF.
    pub colours: Option<usize>,
    /// Icon sizes.
    pub sizes: Vec<u32>,
}

impl Default for Save {
    fn default() -> Self {
        Save { quality: 88, lossless: false, colours: None, sizes: Vec::new() }
    }
}

/// Formats that keep see-through parts.
pub fn keeps_alpha(ext: &str) -> bool {
    matches!(ext, "png" | "webp" | "avif" | "gif" | "ico" | "icns" | "tiff" | "tga" | "qoi" | "exr" | "heic" | "jxl" | "svg" | "cur")
}

/// Save a picture in the format its name asks for, with the camera's notes if there are any.
pub fn save(img: &DynamicImage, dst: &Path, s: &Save, notes: Option<&Exif>, cx: Cx) -> Result<()> {
    let ext = ext_of(dst);
    let ext = usual(&ext);
    let img = &fit_depth(img, ext);
    match ext {
        "jpg" => std::fs::write(dst, jpg(img, s.quality)?)?,
        "png" => std::fs::write(dst, png(img, s)?)?,
        "gif" => {
            let mut out = std::io::BufWriter::new(std::fs::File::create(dst)?);
            image::codecs::gif::GifEncoder::new_with_speed(&mut out, 5).encode_frame(image::Frame::new(img.to_rgba8()))?;
        }
        "webp" if s.lossless || tools::find(Tool::Ffmpeg).is_none() => {
            let px = img.to_rgba8();
            let mut out = std::io::BufWriter::new(std::fs::File::create(dst)?);
            image::codecs::webp::WebPEncoder::new_lossless(&mut out).encode(&px, px.width(), px.height(), image::ExtendedColorType::Rgba8)?;
        }
        "webp" | "avif" => {
            crate::helper::need(crate::helper::Helper::Ffmpeg)?;
            still::save(img, dst, if s.lossless { 100 } else { s.quality }, &mut |_| {}, cx.cancel)?;
        }
        "ico" | "cur" => std::fs::write(dst, ico(img, &s.sizes, ext == "cur")?)?,
        "icns" => std::fs::write(dst, write_icns(img)?)?,
        "heic" => win::save_picture(img, dst, "heic", s.quality as f32 / 100.0)?,
        "jp2" | "jxl" => {
            crate::helper::need(crate::helper::Helper::Ffmpeg)?;
            let t = Temp::new()?;
            let p = t.0.join("a.png");
            img.save(&p)?;
            let mut a = ffmpeg::common_args(&p);
            let q = s.quality as f32;
            let how = match ext {
                "jp2" => format!("-frames:v 1 -update 1 -c:v jpeg2000 -format jp2 -q:v {:.0}", ((100.0 - q) / 4.0).max(1.0)),
                _ if s.lossless => "-frames:v 1 -update 1 -c:v libjxl -distance 0".into(),
                _ => format!("-frames:v 1 -update 1 -c:v libjxl -distance {:.2}", ((100.0 - q) / 10.0).max(0.1)),
            };
            a.extend(how.split(' ').map(String::from));
            a.push(dst.to_string_lossy().into_owned());
            if ffmpeg::run(a, &p, dst, &mut |_| {}, cx.cancel).is_err() {
                if ext != "jxl" {
                    bail!("This FFmpeg can not write {ext}");
                }
                // a plainer writer that is always there; it keeps every pixel
                let px = img.to_rgba8();
                let o = zune_core::options::EncoderOptions::new(px.width() as usize, px.height() as usize, zune_core::colorspace::ColorSpace::RGBA, zune_core::bit_depth::BitDepth::Eight);
                let mut out = Vec::new();
                zune_jpegxl::JxlSimpleEncoder::new(&px, o).encode(&mut out).map_err(|e| anyhow!("{e:?}"))?;
                std::fs::write(dst, out)?;
            }
        }
        "svg" => std::fs::write(dst, trace(img, "poster")?)?,
        "pnm" => img.to_rgb8().save_with_format(dst, image::ImageFormat::Pnm)?,
        "exr" => DynamicImage::ImageRgba32F(linear(img)).save(dst)?,
        "hdr" => {
            let px = DynamicImage::ImageRgba32F(linear(img)).to_rgb32f();
            let px: Vec<image::Rgb<f32>> = px.pixels().copied().collect();
            image::codecs::hdr::HdrEncoder::new(std::fs::File::create(dst)?).encode(&px, img.width() as usize, img.height() as usize)?;
        }
        _ => img.save(dst).with_context(|| format!("Gyre can not write {ext}"))?,
    }
    if let (Some(n), "jpg" | "png") = (notes, ext) {
        if let Some(with) = exif::put(&std::fs::read(dst)?, &n.clone().upright()) {
            std::fs::write(dst, with)?;
        }
    }
    Ok(())
}

/// Light as it adds up, which the formats for effects work expect.
fn linear(img: &DynamicImage) -> image::Rgba32FImage {
    let mut f = img.to_rgba32f();
    if !matches!(img, DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_)) {
        for p in f.pixels_mut() {
            for c in &mut p.0[..3] {
                *c = if *c <= 0.04045 { *c / 12.92 } else { ((*c + 0.055) / 1.055).powf(2.4) };
            }
        }
    }
    f
}

/// Bring a picture to something the format can hold.
fn fit_depth(img: &DynamicImage, ext: &str) -> DynamicImage {
    let float = matches!(img, DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_));
    if float && !matches!(ext, "exr" | "hdr") {
        let mut f = img.to_rgba32f();
        for p in f.pixels_mut() {
            for c in &mut p.0[..3] {
                let v = c.max(0.0);
                // a gentle shoulder, so bright skies keep some shape
                let v = if v > 0.8 { 0.8 + 0.2 * (1.0 - (-(v - 0.8) / 0.2).exp()) } else { v };
                *c = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
            }
        }
        return DynamicImage::ImageRgba8(DynamicImage::ImageRgba32F(f).to_rgba8());
    }
    let deep = matches!(img, DynamicImage::ImageRgb16(_) | DynamicImage::ImageRgba16(_) | DynamicImage::ImageLuma16(_) | DynamicImage::ImageLumaA16(_));
    if deep && !matches!(ext, "png" | "tiff" | "exr" | "hdr" | "avif" | "jxl") {
        return if img.color().has_alpha() { DynamicImage::ImageRgba8(img.to_rgba8()) } else { DynamicImage::ImageRgb8(img.to_rgb8()) };
    }
    if matches!(ext, "bmp" | "qoi" | "tga") {
        return if img.color().has_alpha() { DynamicImage::ImageRgba8(img.to_rgba8()) } else { DynamicImage::ImageRgb8(img.to_rgb8()) };
    }
    img.clone()
}

pub fn jpg(img: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    // a gray picture stays one number for each pixel, which a gray page in a PDF counts on
    let flat = if let DynamicImage::ImageLuma8(_) = img { img.clone() } else if img.color().has_alpha() { native::flatten(img.clone()) } else { DynamicImage::ImageRgb8(img.to_rgb8()) };
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100)).encode_image(&flat)?;
    Ok(out)
}

pub fn png(img: &DynamicImage, s: &Save) -> Result<Vec<u8>> {
    if let Some(n) = s.colours {
        return few_colours(&img.to_rgba8(), n.clamp(2, 256));
    }
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)?;
    let out = out.into_inner();
    if s.lossless { tidy_png(&out) } else { Ok(out) }
}

/// Make a PNG smaller without changing a pixel.
pub fn tidy_png(file: &[u8]) -> Result<Vec<u8>> {
    let mut o = oxipng::Options::from_preset(2);
    o.strip = oxipng::StripChunks::Safe;
    o.timeout = Some(std::time::Duration::from_secs(20));
    oxipng::optimize_from_memory(file, &o).map_err(|e| anyhow!("This PNG can not be made smaller: {e}"))
}

/// A PNG with a palette, dithered so soft colours stay soft. This is what makes PNG files much smaller.
fn few_colours(img: &RgbaImage, n: usize) -> Result<Vec<u8>> {
    use rayon::prelude::*;
    let mut seen = std::collections::HashSet::new();
    let exact = img.pixels().all(|p| {
        seen.insert(if p[3] == 0 { [0; 4] } else { p.0 });
        seen.len() <= n
    });
    let palette: Vec<[u8; 4]> = if exact {
        seen.into_iter().collect()
    } else {
        let px = img.width() as u64 * img.height() as u64;
        let nq = color_quant::NeuQuant::new(if px > 2_000_000 { 10 } else { 4 }, n, img.as_raw());
        nq.color_map_rgba().chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect()
    };
    let near = |c: [i32; 4]| -> usize {
        (0..palette.len()).min_by_key(|&i| (0..4).map(|k| { let d = c[k] - palette[i][k] as i32; d * d * if k == 3 { 2 } else { 1 } }).sum::<i32>()).unwrap_or(0)
    };
    // a table for the nearest colour, or this would take a minute
    let table: Vec<u8> = (0..1usize << 18).into_par_iter().map(|i| near([(i >> 12 & 63) as i32 * 255 / 63, (i >> 6 & 63) as i32 * 255 / 63, (i & 63) as i32 * 255 / 63, 255]) as u8).collect();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut out = vec![0u8; w * h];
    let (mut now, mut next) = (vec![[0f32; 3]; w + 2], vec![[0f32; 3]; w + 2]);
    let mut others = std::collections::HashMap::new();
    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel(x as u32, y as u32).0;
            let e = now[x + 1];
            let solid = p[3] == 255;
            let want = if exact || !solid { [p[0] as f32, p[1] as f32, p[2] as f32] } else { [0, 1, 2].map(|k| (p[k] as f32 + e[k] * 0.85).clamp(0.0, 255.0)) };
            let i = if exact || !solid {
                let key = if p[3] == 0 { [0; 4] } else { p };
                *others.entry(key).or_insert_with(|| near(key.map(|v| v as i32)) as u8)
            } else {
                table[((want[0] / 4.0) as usize) << 12 | ((want[1] / 4.0) as usize) << 6 | (want[2] / 4.0) as usize]
            };
            out[y * w + x] = i;
            if !exact && solid {
                let got = palette[i as usize];
                for k in 0..3 {
                    let d = want[k] - got[k] as f32;
                    now[x + 2][k] += d * 7.0 / 16.0;
                    next[x][k] += d * 3.0 / 16.0;
                    next[x + 1][k] += d * 5.0 / 16.0;
                    next[x + 2][k] += d / 16.0;
                }
            }
        }
        std::mem::swap(&mut now, &mut next);
        next.fill([0.0; 3]);
    }
    let raw = oxipng::RawImage::new(
        w as u32,
        h as u32,
        oxipng::ColorType::Indexed { palette: palette.iter().map(|c| rgb::RGBA8::new(c[0], c[1], c[2], c[3])).collect() },
        oxipng::BitDepth::Eight,
        out,
    )?;
    let mut o = oxipng::Options::from_preset(2);
    o.timeout = Some(std::time::Duration::from_secs(20));
    Ok(raw.create_optimized_png(&o)?)
}

fn ico(img: &DynamicImage, sizes: &[u32], cursor: bool) -> Result<Vec<u8>> {
    let all = [256, 128, 64, 48, 32, 16];
    let sizes = if sizes.is_empty() { if cursor { &[32][..] } else { &all[..] } } else { sizes };
    let sq = square(img);
    let mut head = vec![0, 0, if cursor { 2 } else { 1 }, 0, sizes.len() as u8, 0];
    let mut body = Vec::new();
    for &s in sizes {
        let s = s.clamp(1, 256);
        let small = sq.resize_exact(s, s, image::imageops::FilterType::Lanczos3);
        let data = png(&DynamicImage::ImageRgba8(small.to_rgba8()), &Save::default())?;
        head.extend([s as u8, s as u8, 0, 0, if cursor { 0 } else { 1 }, 0, if cursor { 0 } else { 32 }, 0]);
        head.extend((data.len() as u32).to_le_bytes());
        head.extend((6 + 16 * sizes.len() as u32 + body.len() as u32).to_le_bytes());
        body.extend(data);
    }
    head.extend(body);
    Ok(head)
}

fn write_icns(img: &DynamicImage) -> Result<Vec<u8>> {
    let sq = square(img);
    let mut body = Vec::new();
    for (name, s) in [(b"icp4", 16), (b"icp5", 32), (b"ic11", 32), (b"icp6", 64), (b"ic12", 64), (b"ic07", 128), (b"ic08", 256), (b"ic13", 256), (b"ic09", 512), (b"ic14", 512), (b"ic10", 1024)] {
        let data = png(&DynamicImage::ImageRgba8(sq.resize_exact(s, s, image::imageops::FilterType::Lanczos3).to_rgba8()), &Save::default())?;
        body.extend(name);
        body.extend((data.len() as u32 + 8).to_be_bytes());
        body.extend(data);
    }
    let mut out = b"icns".to_vec();
    out.extend((body.len() as u32 + 8).to_be_bytes());
    out.extend(body);
    Ok(out)
}

/// The whole picture on a clear square.
pub fn over_white(img: &DynamicImage) -> image::RgbImage {
    if !img.color().has_alpha() { return img.to_rgb8(); }
    let p = img.to_rgba8();
    image::RgbImage::from_fn(p.width(), p.height(), |x, y| { let c = p.get_pixel(x, y).0; let a = c[3] as u32; image::Rgb([0, 1, 2].map(|i| ((c[i] as u32 * a + 255 * (255 - a)) / 255) as u8)) })
}

pub fn square(img: &DynamicImage) -> DynamicImage {
    let (w, h) = img.dimensions();
    if w == h {
        return img.clone();
    }
    let s = w.max(h);
    let mut out = RgbaImage::new(s, s);
    image::imageops::replace(&mut out, &img.to_rgba8(), ((s - w) / 2) as i64, ((s - h) / 2) as i64);
    DynamicImage::ImageRgba8(out)
}

/// Trace using the selected style, its default palette and medium detail.
pub fn trace(img: &DynamicImage, how: &str) -> Result<String> {
    trace_with(img, how, 0, 50)
}

/// Count the dominant colour bins, leaving out rare antialiasing shades.
fn palette_size(px: &image::RgbaImage, illustration: bool) -> usize {
    let mut bins = [0u32; 4096];
    let mut total = 0;
    for p in px.pixels().step_by((px.len() / 262144).max(1)) {
        if p[3] < 128 { continue; }
        let [r, g, b, _] = p.0.map(|v| usize::from(v >> 4));
        bins[(r << 8) | (g << 4) | b] += 1;
        total += 1;
    }
    bins.sort_unstable_by(|a, b| b.cmp(a));
    let target = total * if illustration { 99 } else { 96 };
    let mut sum = 0;
    let count = bins.iter().position(|n| { sum += n; sum * 100 >= target }).unwrap_or(31) + 1;
    count.clamp(2, if illustration { 32 } else { 12 })
}

pub fn trace_step(img: &DynamicImage, st: &crate::recipe::Step) -> Result<String> {
    let (mut how, mut colors, mut detail) = ("poster", 0u8, 50u8);
    for arg in st.args.iter().skip(1) {
        match arg.split_once('=') {
            Some(("colors" | "colours", "auto")) => colors = 0,
            Some(("colors" | "colours", n)) => colors = n.parse().ok().filter(|n| (2..=32).contains(n)).context("Choose 2 to 32 colors or auto")?,
            Some(("detail", n)) => detail = n.parse().ok().filter(|n| *n <= 100).context("Choose detail from 0 to 100")?,
            None if matches!(arg.as_str(), "logo" | "illustration" | "lineart" | "poster" | "photo" | "bw") => how = arg,
            None if arg.ends_with("px") || arg.parse::<u8>().is_ok() => continue,
            _ => bail!("Unknown SVG option {arg}"),
        }
    }
    trace_with(img, how, colors, detail)
}

fn trace_with(img: &DynamicImage, how: &str, colors: u8, detail: u8) -> Result<String> {
    use vtracer::{Clustering, ColorImage, Config, FitMode, Preset};
    let small;
    let img = if img.width().max(img.height()) > 2000 {
        small = img.resize(2000, 2000, image::imageops::FilterType::Lanczos3);
        &small
    } else { img };
    let binary = matches!(how, "bw" | "lineart");
    let mut px = if binary && img.color().has_alpha() { native::flatten(img.clone()).into_rgba8() } else { img.to_rgba8() };
    // The colour tracer keys only completely transparent pixels. A soft
    // shadow would otherwise become an opaque rectangle. Preserve faint
    // artwork on clear paper by measuring coverage relative to its peak.
    if !binary && img.color().has_alpha() {
        let peak = px.pixels().map(|p| p[3]).max().unwrap_or(0);
        let cutoff = peak.div_ceil(2).max(1);
        for p in px.pixels_mut() { p[3] = if p[3] < cutoff { 0 } else { 255 }; }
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
    let (w, h) = px.dimensions();
    let img = ColorImage { pixels: px.into_raw(), width: w as usize, height: h as usize };
    c.build().map_err(|e| anyhow!("{e}"))?.to_svg(&img).map_err(|e| anyhow!("{e}"))
}

#[test]
fn vector_modes() {
    let line = DynamicImage::ImageRgba8(image::RgbaImage::from_fn(96, 48, |x, y|
        image::Rgba([0, 0, 0, if (8..88).contains(&x) && y == 23 { 255 } else { 0 }])));
    let svg = trace(&line, "lineart").unwrap();
    assert!(svg.contains("stroke-width"), "{svg}");
    let out = crate::svg::draw(&svg, 96, 48).unwrap();
    assert!(out.get_pixel(45, 23)[3] > 0 && out.get_pixel(45, 5)[3] == 0);
    let logo = image::RgbaImage::from_fn(96, 48, |x, _| image::Rgba([if x < 48 { 240 } else { 0 }, 70, 90, 255]));
    assert_eq!(palette_size(&logo, false), 2);
    let logo = DynamicImage::ImageRgba8(logo);
    for mode in ["logo", "illustration", "photo"] {
        let out = crate::svg::draw(&trace(&logo, mode).unwrap(), 96, 48).unwrap();
        assert!(out.get_pixel(12, 12)[0] > 200 && out.get_pixel(72, 12)[0] < 40);
    }
    let shadow = DynamicImage::ImageRgba8(image::RgbaImage::from_fn(96, 48, |x, y|
        if (12..84).contains(&x) && (8..40).contains(&y) { image::Rgba([210, 0, 0, 255]) }
        else { image::Rgba([0, 0, 0, 20]) }));
    let out = crate::svg::draw(&trace(&shadow, "logo").unwrap(), 96, 48).unwrap();
    assert_eq!(out.get_pixel(4, 4)[3], 0);
    assert_eq!(out.get_pixel(45, 24)[3], 255);
    for option in ["detail=101", "colors=1", "colors=33"] {
        let step = crate::recipe::Step { verb: "to".into(), args: vec!["svg".into(), option.into()] };
        assert!(trace_step(&logo, &step).is_err());
    }
}

// ---------- smaller files ----------

/// Save so the file is at most this many bytes: less quality first, then fewer pixels.
pub fn save_under(img: &DynamicImage, dst: &Path, max: u64, cx: Cx) -> Result<()> {
    let ext = ext_of(dst);
    let ext = usual(&ext).to_string();
    let mut img = img.clone();
    let try_at = |img: &DynamicImage, q: u8| -> Result<u64> {
        let s = Save { quality: q, colours: (ext == "png").then_some(((q as usize) * 256 / 90).clamp(8, 256)), ..Default::default() };
        save(img, dst, &s, None, cx)?;
        Ok(std::fs::metadata(dst)?.len())
    };
    for round in 0..14 {
        cx.go_on()?;
        (cx.say)(round as f32 / 14.0);
        if try_at(&img, 90)? <= max {
            return Ok(());
        }
        let (mut lo, mut hi) = (38, 90);
        let mut smallest = try_at(&img, lo)?;
        if smallest <= max {
            while hi - lo > 3 {
                let mid = (lo + hi) / 2;
                smallest = try_at(&img, mid)?;
                if smallest <= max { lo = mid } else { hi = mid }
            }
            try_at(&img, lo)?;
            return Ok(());
        }
        let k = ((max as f64 / smallest as f64).sqrt() * 0.96).clamp(0.3, 0.9);
        let (w, h) = img.dimensions();
        if w.max(h) < 24 {
            break;
        }
        img = img.resize_exact(((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1), image::imageops::FilterType::Lanczos3);
    }
    let _ = std::fs::remove_file(dst);
    bail!("This picture can not be made that small")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::cx;

    fn photo(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| {
            let n = ((x * 7919 + y * 104_729) % 37) as f32;
            let f = |k: f32| ((x as f32 / k).sin() * 60.0 + (y as f32 / (k * 0.7)).cos() * 60.0 + 128.0 + n - 18.0).clamp(0.0, 255.0) as u8;
            image::Rgb([f(31.0), f(47.0), f(83.0)])
        }))
    }

    fn difference(a: &DynamicImage, b: &DynamicImage) -> f64 {
        let (a, b) = (a.to_rgb8(), b.to_rgb8());
        assert_eq!(a.dimensions(), b.dimensions());
        a.as_raw().iter().zip(b.as_raw()).map(|(x, y)| (*x as f64 - *y as f64).abs()).sum::<f64>() / a.as_raw().len() as f64
    }

    #[test]
    fn every_format_is_written_and_read_back() {
        let t = Temp::new().unwrap();
        let img = photo(300, 200);
        let mut list = vec!["jpg", "png", "gif", "bmp", "tiff", "tga", "qoi", "pnm", "exr", "hdr", "webp", "jxr"];
        if tools::find(Tool::Ffmpeg).is_some() {
            list.extend(["avif", "jp2", "jxl"]);
        }
        if win::writes_heic() {
            list.push("heic");
        }
        for ext in list {
            let p = t.0.join(format!("a.{ext}"));
            if ext == "jxr" {
                win::save_picture(&img, &p, ext, 0.9).unwrap();
            } else {
                save(&img, &p, &Save::default(), None, cx()).unwrap_or_else(|e| panic!("{ext}: {e:#}"));
            }
            let back = match ext { "exr" | "hdr" => fit_depth(&open(&p).unwrap(), "png"), _ => open(&p).unwrap_or_else(|e| panic!("{ext}: {e:#}")) };
            let d = difference(&img, &back);
            assert!(d < if ext == "gif" { 14.0 } else { 7.0 }, "{ext} differs by {d}");
        }
    }

    #[test]
    fn icons_hold_every_size() {
        let t = Temp::new().unwrap();
        let img = photo(300, 200);
        let p = t.0.join("a.ico");
        save(&img, &p, &Save::default(), None, cx()).unwrap();
        assert_eq!(std::fs::read(&p).unwrap()[4], 6);
        assert_eq!(open(&p).unwrap().dimensions(), (256, 256));
        let p = t.0.join("a.icns");
        save(&img, &p, &Save::default(), None, cx()).unwrap();
        assert_eq!(open(&p).unwrap().dimensions(), (1024, 1024));
    }

    #[test]
    fn a_palette_makes_png_smaller_and_keeps_clear_parts() {
        let mut img = photo(400, 300).to_rgba8();
        for (x, _, p) in img.enumerate_pixels_mut() {
            if x < 100 { p[3] = 0; } else if x < 120 { p[3] = 128; }
        }
        let img = DynamicImage::ImageRgba8(img);
        let full = png(&img, &Save::default()).unwrap();
        let few = png(&img, &Save { colours: Some(256), ..Default::default() }).unwrap();
        assert!(few.len() * 2 < full.len(), "{} {}", few.len(), full.len());
        let back = image::load_from_memory(&few).unwrap().to_rgba8();
        assert_eq!(back.get_pixel(5, 5)[3], 0);
        assert!((back.get_pixel(110, 9)[3] as i32 - 128).abs() < 30);
        assert_eq!(back.get_pixel(300, 9)[3], 255);
        let tidy = tidy_png(&full).unwrap();
        assert!(tidy.len() <= full.len());
        assert_eq!(image::load_from_memory(&tidy).unwrap().get_pixel(200, 50), img.get_pixel(200, 50));
    }

    #[test]
    fn a_size_limit_is_kept() {
        let t = Temp::new().unwrap();
        let img = photo(1200, 900);
        for (ext, max) in [("jpg", 60_000), ("jpg", 4_000), ("png", 90_000)] {
            let p = t.0.join(format!("b.{ext}"));
            save_under(&img, &p, max, cx()).unwrap();
            let n = std::fs::metadata(&p).unwrap().len();
            assert!(n <= max && n > max / 3, "{ext}: {n} of {max}");
        }
    }

    #[test]
    fn photoshop_files_open() {
        // 4 x 2, RGB, rows packed
        let mut b = b"8BPS\0\x01\0\0\0\0\0\0\0\x03\0\0\0\x02\0\0\0\x04\0\x08\0\x03".to_vec();
        b.extend([0u8; 12]);
        b.extend([0, 1]);
        b.extend([0u8, 2, 0, 2, 0, 5, 0, 5, 0, 2, 0, 2]);
        b.extend([253, 200, 253, 100]);
        b.extend([3, 1, 2, 3, 4, 3, 5, 6, 7, 8]);
        b.extend([253, 9, 253, 8]);
        let img = psd(&b).unwrap();
        assert_eq!((img.dimensions(), img.get_pixel(1, 0).0, img.get_pixel(3, 1).0), ((4, 2), [200, 2, 9, 255], [100, 8, 8, 255]));
        for n in 0..b.len() {
            let _ = psd(&b[..n]);
        }
    }

    #[test]
    fn tracing_gives_shapes() {
        let mut img = RgbaImage::from_pixel(80, 80, Rgba([255, 255, 255, 255]));
        for (x, y, p) in img.enumerate_pixels_mut() {
            if (x as i32 - 40).pow(2) + (y as i32 - 40).pow(2) < 600 { *p = Rgba([200, 30, 40, 255]); }
        }
        for how in ["poster", "photo", "bw"] {
            let s = trace(&DynamicImage::ImageRgba8(img.clone()), how).unwrap();
            assert!(s.contains("<path") && s.len() < 5000, "{how}: {}", s.len());
        }
    }
}
