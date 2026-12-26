//! Images to PDF, one page per image. A PDF can hold a JPEG as it is, so this needs no library.

use crate::{native, Converter, Outcome};
use anyhow::{anyhow, Result};
use gyre_formats::{CancelToken, Job, Progress};
use std::path::{Path, PathBuf};

pub fn can_handle(from: &str, to: &str) -> bool {
    to == "pdf" && ["png", "jpg", "webp", "gif", "bmp", "tiff", "ico", "qoi", "tga"].contains(&from)
}

pub struct ImagePdf;

impl Converter for ImagePdf {
    fn name(&self) -> &'static str {
        "PDF"
    }
    fn available(&self) -> bool {
        true
    }
    fn convert(&self, job: &Job, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<Outcome> {
        let started = std::time::Instant::now();
        write(std::slice::from_ref(&job.src), &job.dst, sink, cancel)?;
        Ok(Outcome { out: job.dst.clone(), bytes: std::fs::metadata(&job.dst)?.len(), elapsed: started.elapsed() })
    }
}

/// Put images in one PDF, in order. Pages are A4 wide and as tall as the image needs.
pub fn write(images: &[PathBuf], dst: &Path, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<()> {
    const WIDTH: f32 = 595.0;
    let mut pages = Vec::new();
    for (i, src) in images.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(anyhow!("cancelled"));
        }
        let img = native::flatten(native::open(src)?).to_rgb8();
        let mut jpg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 90).encode_image(&img)?;
        pages.push((img.width(), img.height(), jpg));
        sink(Progress::Running { fraction: (i + 1) as f32 / images.len() as f32 * 0.95, rate: None, eta: None });
    }
    if pages.is_empty() {
        return Err(anyhow!("no images"));
    }
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut at = Vec::new();
    let mut object = |out: &mut Vec<u8>, head: String, stream: Option<&[u8]>| {
        at.push(out.len());
        out.extend(format!("{} 0 obj\n{head}\n", at.len()).bytes());
        if let Some(s) = stream {
            out.extend(b"stream\n");
            out.extend(s);
            out.extend(b"\nendstream\n");
        }
        out.extend(b"endobj\n");
    };
    object(&mut out, "<< /Type /Catalog /Pages 2 0 R >>".into(), None);
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 3 + i * 3)).collect();
    object(&mut out, format!("<< /Type /Pages /Count {} /Kids [{}] >>", pages.len(), kids.join(" ")), None);
    for (i, (w, h, jpg)) in pages.iter().enumerate() {
        let tall = WIDTH * *h as f32 / *w as f32;
        let (page, draw) = (3 + i * 3, format!("q {WIDTH} 0 0 {tall:.2} 0 0 cm /I Do Q"));
        object(
            &mut out,
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {WIDTH} {tall:.2}] /Resources << /XObject << /I {} 0 R >> >> /Contents {} 0 R >>", page + 2, page + 1),
            None,
        );
        object(&mut out, format!("<< /Length {} >>", draw.len()), Some(draw.as_bytes()));
        object(
            &mut out,
            format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>", jpg.len()),
            Some(jpg),
        );
    }
    let start = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).bytes());
    for a in &at {
        out.extend(format!("{a:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", at.len() + 1).bytes());
    std::fs::write(dst, out)?;
    Ok(())
}
