//! Single images through FFmpeg, for the formats the `image` crate cannot write (or read) and ImageMagick
//! is not there to do.

use crate::ffmpeg::{self, Ffmpeg};
use crate::{native, Converter, Outcome};
use anyhow::{anyhow, Result};
use gyre_formats::{CancelToken, Job, Progress, Resize};
use std::path::Path;

const READS: &[&str] = &["png", "jpg", "webp", "bmp", "tiff", "avif", "heic", "jxl", "tga", "qoi", "exr", "pnm", "gif"];
const WRITES: &[&str] = &["png", "jpg", "webp", "avif", "bmp", "tiff", "tga", "qoi"];

pub fn can_handle(from: &str, to: &str) -> bool {
    READS.contains(&from) && WRITES.contains(&to)
}

pub struct StillImage;

impl Converter for StillImage {
    fn name(&self) -> &'static str {
        "FFmpeg"
    }
    fn available(&self) -> bool {
        Ffmpeg.available()
    }
    fn convert(&self, job: &Job, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<Outcome> {
        // The image crate turns phone photos the right way up. If it can read the file, let it.
        if let Ok(img) = native::open(&job.src) {
            let img = match job.options.resize.and_then(|r: Resize| native::resize_dims((img.width(), img.height()), r)) {
                Some((w, h)) => img.resize(w, h, image::imageops::FilterType::Lanczos3),
                None => img,
            };
            let started = std::time::Instant::now();
            save(&img, &job.dst, job.options.quality, sink, cancel)?;
            return Ok(Outcome { out: job.dst.clone(), bytes: std::fs::metadata(&job.dst)?.len(), elapsed: started.elapsed() });
        }
        let args = args(&job.src, &job.dst, job.target.ext, job.options.quality, false)?;
        ffmpeg::run(args, &job.src, &job.dst, sink, cancel)
    }
}

/// Write an image in the format its name asks for, natively where that is possible.
pub(crate) fn save(img: &image::DynamicImage, dst: &Path, quality: u8, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<()> {
    let ext = dst.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => {
            let mut out = std::io::BufWriter::new(std::fs::File::create(dst)?);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100)).encode_image(&native::flatten(img.clone()))?;
            std::io::Write::flush(&mut out)?;
        }
        "webp" | "avif" => {
            let tmp = std::env::temp_dir().join(format!("gyre-{}-{:x}.png", std::process::id(), std::time::UNIX_EPOCH.elapsed()?.as_nanos()));
            let alpha = img.color().has_alpha();
            let made = img
                .save(&tmp)
                .map_err(anyhow::Error::from)
                .and_then(|_| args(&tmp, dst, &ext, quality, alpha))
                .and_then(|a| ffmpeg::run(a, &tmp, dst, sink, cancel));
            let _ = std::fs::remove_file(&tmp);
            made?;
        }
        _ => img.save(dst)?,
    }
    Ok(())
}

fn args(src: &Path, dst: &Path, ext: &str, quality: u8, alpha: bool) -> Result<Vec<String>> {
    let mut a = ffmpeg::common_args(src);
    let q = quality.clamp(1, 100) as u32;
    let mut put = |s: &str| a.extend(s.split(' ').map(String::from));
    match ext {
        "webp" => put(&format!("-frames:v 1 -c:v libwebp -quality {q} -compression_level 5")),
        "avif" => {
            if alpha {
                // AVIF keeps see-through parts as a second picture
                put("-filter_complex [0:v]format=rgba,split[a][b];[b]alphaextract,format=gray,setparams=colorspace=smpte170m[c];[a]format=yuv444p[d] -map [d] -map [c]");
            } else {
                put("-pix_fmt yuv420p");
            }
            put(&format!("-frames:v 1 -still-picture 1 -c:v libaom-av1 -cpu-used 6 -row-mt 1 -crf {}", (63 - q * 45 / 100).clamp(10, 60)));
        }
        "jpg" => put(&format!("-frames:v 1 -update 1 -q:v {}", (31 - q * 29 / 100).max(2))),
        "png" | "bmp" | "tiff" | "tga" | "qoi" => put("-frames:v 1 -update 1"),
        _ => return Err(anyhow!("no still image encoder for .{ext}")),
    }
    a.push(dst.to_string_lossy().into_owned());
    Ok(a)
}
