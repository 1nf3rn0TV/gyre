//! In-process image conversion via the `image` crate.
//!
//! This is the fast path and it handles the overwhelming majority of real
//! conversions — PNG, JPEG, BMP, TIFF and friends — with no subprocess, no
//! temp file and no console flash. Anything it cannot do falls to ImageMagick.

use crate::{Converter, Outcome};
use anyhow::{anyhow, Context, Result};
use gyre_formats::{CancelToken, Job, Progress, Resize};
use image::{DynamicImage, ImageFormat};
use std::io::BufWriter;
use std::time::Instant;

/// Formats the `image` crate can decode with default features.
const DECODE: &[&str] = &[
    "png", "jpg", "gif", "bmp", "tiff", "ico", "qoi", "tga", "exr", "hdr", "pnm", "webp", "dds",
];

/// Formats it can *encode*. Deliberately shorter than [`DECODE`]: WebP and DDS
/// decode fine but have no encoder in the default feature set, so asking for
/// them here would silently produce garbage.
const ENCODE: &[&str] = &[
    "png", "jpg", "gif", "bmp", "tiff", "ico", "qoi", "tga", "exr", "hdr", "pnm",
];

/// Targets that cannot store an alpha channel. Converting into one of these
/// requires flattening first, or the transparent regions come out black.
const NO_ALPHA: &[&str] = &["jpg", "pnm", "hdr"];

/// ICO cannot hold an image larger than 256x256 in a single entry.
const ICO_MAX: u32 = 256;

/// Whether the in-process engine can do this pair end to end.
pub fn can_handle(from: &str, to: &str) -> bool {
    DECODE.contains(&from) && ENCODE.contains(&to)
}

fn image_format(ext: &str) -> Option<ImageFormat> {
    Some(match ext {
        "png" => ImageFormat::Png,
        "jpg" => ImageFormat::Jpeg,
        "gif" => ImageFormat::Gif,
        "bmp" => ImageFormat::Bmp,
        "tiff" => ImageFormat::Tiff,
        "ico" => ImageFormat::Ico,
        "qoi" => ImageFormat::Qoi,
        "tga" => ImageFormat::Tga,
        "exr" => ImageFormat::OpenExr,
        "hdr" => ImageFormat::Hdr,
        "pnm" => ImageFormat::Pnm,
        "webp" => ImageFormat::WebP,
        "dds" => ImageFormat::Dds,
        _ => return None,
    })
}

/// Decode an image the right way up. Phones store photos sideways with a note saying which way to turn them;
/// formats like PNG lose that note, so the turn has to be done for real.
pub fn open(path: &std::path::Path) -> Result<DynamicImage> {
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::open(path)
        .with_context(|| format!("could not open {}", path.display()))?
        .with_guessed_format()
        .context("could not identify the image format")?
        .into_decoder()
        .with_context(|| format!("could not decode {}", path.display()))?;
    let turn = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).with_context(|| format!("could not decode {}", path.display()))?;
    img.apply_orientation(turn);
    Ok(img)
}

/// Target dimensions for a resize request, preserving aspect ratio and never
/// enlarging. Returns `None` when the image should be left alone.
pub fn resize_dims(current: (u32, u32), resize: Resize) -> Option<(u32, u32)> {
    let (w, h) = current;
    if w == 0 || h == 0 {
        return None;
    }
    match resize {
        Resize::Fit { w: bw, h: bh } => {
            if bw == 0 || bh == 0 || (w <= bw && h <= bh) {
                return None;
            }
            let scale = (bw as f64 / w as f64).min(bh as f64 / h as f64);
            Some((
                ((w as f64 * scale).round() as u32).max(1),
                ((h as f64 * scale).round() as u32).max(1),
            ))
        }
        Resize::Scale { percent } => {
            if percent == 0 || percent == 100 {
                return None;
            }
            let s = percent as f64 / 100.0;
            Some((
                ((w as f64 * s).round() as u32).max(1),
                ((h as f64 * s).round() as u32).max(1),
            ))
        }
    }
}

/// Composite over an opaque white background.
///
/// Used when the target format has no alpha channel; without this, PNG
/// transparency lands as black in the JPEG.
pub(crate) fn flatten(img: DynamicImage) -> DynamicImage {
    let rgba = img.to_rgba8();
    let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
    for (x, y, px) in rgba.enumerate_pixels() {
        let a = px.0[3] as u32;
        let blend = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
        rgb.put_pixel(
            x,
            y,
            image::Rgb([blend(px.0[0]), blend(px.0[1]), blend(px.0[2])]),
        );
    }
    DynamicImage::ImageRgb8(rgb)
}

/// The in-process image engine.
pub struct NativeImage;

impl Converter for NativeImage {
    fn name(&self) -> &'static str {
        "Native"
    }

    /// Compiled in; always present.
    fn available(&self) -> bool {
        true
    }

    fn convert(
        &self,
        job: &Job,
        sink: &mut dyn FnMut(Progress),
        cancel: &CancelToken,
    ) -> Result<Outcome> {
        let started = Instant::now();
        let total = std::fs::metadata(&job.src).ok().map(|m| m.len());
        sink(Progress::Started { total });

        let format = image_format(job.target.ext)
            .ok_or_else(|| anyhow!("no in-process encoder for .{}", job.target.ext))?;

        // Decoding dominates the wall clock, so the reported milestones are
        // coarse. The UI interpolates between them, which reads as smooth.
        sink(Progress::Running {
            fraction: 0.05,
            rate: None,
            eta: None,
        });

        let mut img = open(&job.src)?;

        if cancel.is_cancelled() {
            sink(Progress::Cancelled);
            return Err(anyhow!("cancelled"));
        }
        sink(Progress::Running {
            fraction: 0.55,
            rate: None,
            eta: None,
        });

        if let Some(resize) = job.options.resize {
            if let Some((w, h)) = resize_dims((img.width(), img.height()), resize) {
                img = img.resize(w, h, image::imageops::FilterType::Lanczos3);
            }
        }

        // ICO entries are capped; shrink rather than failing the job.
        if job.target.ext == "ico" && (img.width() > ICO_MAX || img.height() > ICO_MAX) {
            img = img.resize(ICO_MAX, ICO_MAX, image::imageops::FilterType::Lanczos3);
        }

        if NO_ALPHA.contains(&job.target.ext) && img.color().has_alpha() {
            img = flatten(img);
        }

        if cancel.is_cancelled() {
            sink(Progress::Cancelled);
            return Err(anyhow!("cancelled"));
        }
        sink(Progress::Running {
            fraction: 0.8,
            rate: None,
            eta: None,
        });

        if let Some(parent) = job.dst.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let file = std::fs::File::create(&job.dst)
            .with_context(|| format!("could not create {}", job.dst.display()))?;
        let mut out = BufWriter::new(file);

        let write_result = if format == ImageFormat::Jpeg {
            // The generic path hardcodes quality 75; JPEG is the one format
            // where the dial is worth honouring.
            let quality = job.options.quality.clamp(1, 100);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
                .encode_image(&img)
        } else {
            img.write_to(&mut out, format)
        };

        // Never leave a half-written file behind for the shell to index.
        if let Err(e) = write_result {
            drop(out);
            let _ = std::fs::remove_file(&job.dst);
            return Err(anyhow::Error::from(e)
                .context(format!("could not encode {}", job.dst.display())));
        }

        use std::io::Write;
        out.flush().context("could not flush the output file")?;
        drop(out);

        let bytes = std::fs::metadata(&job.dst)?.len();
        Ok(Outcome {
            out: job.dst.clone(),
            bytes,
            elapsed: started.elapsed(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gyre_formats::{Job, Options};
    use std::path::PathBuf;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("flux-native-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A 64x64 image with a fully transparent left half.
    fn half_transparent(path: &std::path::Path) {
        let mut img = image::RgbaImage::new(64, 64);
        for (x, _y, px) in img.enumerate_pixels_mut() {
            *px = if x < 32 {
                image::Rgba([255, 0, 0, 0])
            } else {
                image::Rgba([0, 0, 255, 255])
            };
        }
        img.save(path).unwrap();
    }

    fn run(job: &Job) -> Result<Outcome> {
        NativeImage.convert(job, &mut |_| {}, &CancelToken::new())
    }

    #[test]
    fn capability_check_separates_decode_from_encode() {
        assert!(can_handle("png", "jpg"));
        // WebP decodes but has no encoder in the default feature set.
        assert!(can_handle("webp", "png"));
        assert!(!can_handle("png", "webp"));
        assert!(!can_handle("heic", "png"));
    }

    #[test]
    fn fit_shrinks_but_never_enlarges() {
        assert_eq!(
            resize_dims((1000, 500), Resize::Fit { w: 100, h: 100 }),
            Some((100, 50))
        );
        assert_eq!(
            resize_dims((50, 50), Resize::Fit { w: 100, h: 100 }),
            None,
            "already inside the box"
        );
    }

    #[test]
    fn percentage_scaling_is_proportional() {
        assert_eq!(
            resize_dims((200, 100), Resize::Scale { percent: 50 }),
            Some((100, 50))
        );
        assert_eq!(resize_dims((200, 100), Resize::Scale { percent: 100 }), None);
    }

    #[test]
    fn degenerate_resize_requests_are_ignored_not_panicked_on() {
        assert_eq!(resize_dims((0, 0), Resize::Scale { percent: 50 }), None);
        assert_eq!(resize_dims((10, 10), Resize::Fit { w: 0, h: 0 }), None);
        assert_eq!(resize_dims((10, 10), Resize::Scale { percent: 0 }), None);
        // A tiny percentage must still leave at least one pixel.
        let (w, h) = resize_dims((10, 10), Resize::Scale { percent: 1 }).unwrap();
        assert!(w >= 1 && h >= 1);
    }

    #[test]
    fn png_to_jpeg_round_trips_through_a_real_file() {
        let dir = tmpdir("png2jpg");
        let src = dir.join("shot.png");
        half_transparent(&src);

        let job = Job::plan(&src, "jpg", Options::default()).unwrap();
        let out = run(&job).unwrap();

        assert!(out.out.exists());
        assert!(out.bytes > 0);
        let back = image::open(&out.out).unwrap();
        assert_eq!((back.width(), back.height()), (64, 64));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn transparency_is_flattened_to_white_rather_than_black() {
        let dir = tmpdir("alpha");
        let src = dir.join("alpha.png");
        half_transparent(&src);

        let job = Job::plan(&src, "jpg", Options::default()).unwrap();
        let out = run(&job).unwrap();

        let px = image::open(&out.out).unwrap().to_rgb8();
        let left = px.get_pixel(5, 32).0;
        // Transparent red over white must read as near-white, not near-black.
        assert!(
            left.iter().all(|&c| c > 200),
            "transparent area became {left:?}; expected near-white"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn oversized_icons_are_shrunk_to_fit_the_format() {
        let dir = tmpdir("ico");
        let src = dir.join("big.png");
        image::RgbaImage::new(1024, 1024).save(&src).unwrap();

        let job = Job::plan(&src, "ico", Options::default()).unwrap();
        let out = run(&job).unwrap();

        let back = image::open(&out.out).unwrap();
        assert!(
            back.width() <= ICO_MAX && back.height() <= ICO_MAX,
            "ICO came out {}x{}",
            back.width(),
            back.height()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quality_actually_changes_the_jpeg_size() {
        let dir = tmpdir("quality");
        let src = dir.join("noise.png");
        let mut img = image::RgbImage::new(200, 200);
        // Deterministic noise; a flat image compresses identically at any quality.
        for (x, y, px) in img.enumerate_pixels_mut() {
            let v = ((x * 7 + y * 13) % 256) as u8;
            *px = image::Rgb([v, v.wrapping_mul(3), v.wrapping_add(90)]);
        }
        img.save(&src).unwrap();

        let low = run(&Job::plan(
            &src,
            "jpg",
            Options { quality: 10, ..Options::default() },
        )
        .unwrap())
        .unwrap();
        let high = run(&Job::plan(
            &src,
            "jpg",
            Options { quality: 98, ..Options::default() },
        )
        .unwrap())
        .unwrap();

        assert!(
            high.bytes > low.bytes,
            "quality 98 ({} bytes) should exceed quality 10 ({} bytes)",
            high.bytes,
            low.bytes
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_decode_leaves_no_output_file_behind() {
        let dir = tmpdir("garbage");
        let src = dir.join("not-really.png");
        std::fs::write(&src, b"this is not a PNG").unwrap();

        let job = Job::plan(&src, "jpg", Options::default()).unwrap();
        assert!(run(&job).is_err());
        assert!(
            !job.dst.exists(),
            "a failed conversion must not leave {} behind",
            job.dst.display()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelling_before_encode_produces_no_output() {
        let dir = tmpdir("cancel");
        let src = dir.join("shot.png");
        half_transparent(&src);

        let job = Job::plan(&src, "jpg", Options::default()).unwrap();
        let cancel = CancelToken::new();
        cancel.cancel();

        assert!(NativeImage.convert(&job, &mut |_| {}, &cancel).is_err());
        assert!(!job.dst.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn progress_reaches_the_sink_in_increasing_order() {
        let dir = tmpdir("progress");
        let src = dir.join("shot.png");
        half_transparent(&src);

        let job = Job::plan(&src, "jpg", Options::default()).unwrap();
        let mut seen: Vec<f32> = Vec::new();
        let mut started = false;
        NativeImage
            .convert(
                &job,
                &mut |p| match p {
                    Progress::Started { .. } => started = true,
                    Progress::Running { fraction, .. } => seen.push(fraction),
                    _ => {}
                },
                &CancelToken::new(),
            )
            .unwrap();

        assert!(started, "engines must announce Started");
        assert!(!seen.is_empty(), "expected progress updates");
        assert!(
            seen.windows(2).all(|w| w[1] >= w[0]),
            "progress went backwards: {seen:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
