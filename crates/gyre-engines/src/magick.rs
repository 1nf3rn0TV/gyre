//! The ImageMagick driver: the formats the in-process engine cannot reach.
//!
//! HEIC, JPEG XL, PSD, SVG, camera RAW, PDF and lossy WebP all land here.
//! Progress comes from `-monitor`, which writes `N of M` lines to stderr —
//! carriage-return separated, since it is designed to redraw a terminal line
//! in place rather than to be parsed.

use crate::tools::{self, Tool};
use crate::{Converter, Outcome};
use anyhow::{anyhow, Context, Result};
use gyre_formats::{CancelToken, Job, Progress, Resize};
use std::io::Read;
use std::process::Stdio;
use std::time::Instant;

/// Sources where page or frame zero is the sensible thing to convert.
///
/// Without an explicit `[0]`, ImageMagick expands a 40-page PDF into
/// `out-0.png`, `out-1.png` ... and Gyre would report success on a file that
/// does not exist.
const MULTI_FRAME: &[&str] = &["pdf", "gif", "psd", "tiff", "xcf", "eps"];

/// Rasterisation density for vector and page-based inputs. 150 DPI is a
/// readable screen-resolution default without producing enormous bitmaps.
const VECTOR_DENSITY: &str = "150";

fn is_vector(ext: &str) -> bool {
    matches!(ext, "svg" | "pdf" | "eps")
}

/// Build the ImageMagick command line.
///
/// ImageMagick is order-sensitive: settings that affect *reading* must precede
/// the input filename, and settings that affect *writing* must follow it.
pub fn build_args(job: &Job) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();

    // ---- pre-input: how to read the source ----
    if is_vector(job.source.ext) {
        a.extend(["-density".into(), VECTOR_DENSITY.into()]);
    }

    let mut input = job.src.to_string_lossy().into_owned();
    if MULTI_FRAME.contains(&job.source.ext) && !job.target.animated {
        input.push_str("[0]");
    }
    a.push(input);

    // Phones store photos sideways with a note saying which way to turn them. Many programs ignore that note
    // in WebP and AVIF, so turn the picture for real, before a size is measured on it.
    a.push("-auto-orient".into());

    // ---- post-input: how to write the target ----
    if is_vector(job.source.ext) {
        // Vector sources have no inherent background; without this, PNG
        // transparency becomes black in formats that lack alpha.
        a.extend(["-background".into(), "white".into(), "-flatten".into()]);
    }

    if let Some(resize) = job.options.resize {
        a.push("-resize".into());
        a.push(match resize {
            // The trailing '>' means "shrink only, never enlarge".
            Resize::Fit { w, h } => format!("{w}x{h}>"),
            Resize::Scale { percent } => format!("{percent}%"),
        });
    }

    a.extend(["-quality".into(), job.options.quality.clamp(1, 100).to_string()]);

    if !job.options.keep_metadata {
        a.push("-strip".into());
    }

    a.push(job.dst.to_string_lossy().into_owned());
    a
}

/// Pull a completion fraction out of one `-monitor` line.
///
/// Lines look like `Load/Image/photo.heic[0]: 512 of 1024, 50% complete`.
/// Returns `None` for anything that is not a progress line.
pub fn parse_monitor_line(line: &str) -> Option<f32> {
    let (lhs, rhs) = line.rsplit_once(" of ")?;
    let current: u64 = lhs.rsplit([':', ' ']).next()?.trim().parse().ok()?;
    let total: u64 = rhs
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .ok()?;
    if total == 0 {
        return None;
    }
    Some((current as f32 / total as f32).clamp(0.0, 1.0))
}

/// Split a byte stream on either CR or LF.
///
/// `BufRead::lines` is useless here: `-monitor` separates updates with bare
/// carriage returns, so the whole run arrives as one enormous "line".
fn for_each_record(mut reader: impl Read, mut f: impl FnMut(&str) -> bool) {
    let mut buf = [0u8; 4096];
    let mut pending = Vec::new();
    loop {
        match reader.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                for &byte in &buf[..n] {
                    if byte == b'\r' || byte == b'\n' {
                        if !pending.is_empty() {
                            let record = String::from_utf8_lossy(&pending).into_owned();
                            pending.clear();
                            if !f(&record) {
                                return;
                            }
                        }
                    } else {
                        pending.push(byte);
                    }
                }
            }
        }
    }
    if !pending.is_empty() {
        f(&String::from_utf8_lossy(&pending));
    }
}

/// The ImageMagick engine.
pub struct Magick;

impl Converter for Magick {
    fn name(&self) -> &'static str {
        "ImageMagick"
    }

    fn available(&self) -> bool {
        tools::find(Tool::Magick).is_some()
    }

    fn convert(
        &self,
        job: &Job,
        sink: &mut dyn FnMut(Progress),
        cancel: &CancelToken,
    ) -> Result<Outcome> {
        let exe = tools::find(Tool::Magick).ok_or_else(|| {
            anyhow!(
                "converting .{} needs ImageMagick, which is not installed alongside Gyre",
                job.source.ext
            )
        })?;

        let started = Instant::now();
        let total = std::fs::metadata(&job.src).ok().map(|m| m.len());
        sink(Progress::Started { total });

        if let Some(parent) = job.dst.parent() {
            std::fs::create_dir_all(parent).ok();
        }

        let mut args = vec!["-monitor".to_string()];
        args.extend(build_args(job));

        let mut child = tools::hidden_command(&exe)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("could not start {}", exe.display()))?;

        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| anyhow!("ImageMagick produced no progress stream"))?;

        // Non-progress stderr lines are the error message when it fails.
        let mut diagnostics: Vec<String> = Vec::new();
        let mut cancelled = false;

        for_each_record(stderr, |record| {
            if cancel.is_cancelled() {
                cancelled = true;
                return false;
            }
            match parse_monitor_line(record) {
                Some(fraction) => sink(Progress::Running {
                    fraction,
                    rate: None,
                    eta: None,
                }),
                None => {
                    let t = record.trim();
                    if !t.is_empty() && diagnostics.len() < 16 {
                        diagnostics.push(t.to_string());
                    }
                }
            }
            true
        });

        if cancelled || cancel.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&job.dst);
            sink(Progress::Cancelled);
            return Err(anyhow!("cancelled"));
        }

        let status = child.wait().context("ImageMagick did not exit cleanly")?;
        if !status.success() {
            let _ = std::fs::remove_file(&job.dst);
            let detail = diagnostics
                .last()
                .cloned()
                .unwrap_or_else(|| "unknown ImageMagick error".to_string());
            return Err(anyhow!("{detail}"));
        }

        let bytes = std::fs::metadata(&job.dst)
            .with_context(|| {
                format!(
                    "ImageMagick reported success but wrote no file to {}",
                    job.dst.display()
                )
            })?
            .len();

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

    fn job(src: &str, target: &str) -> Job {
        Job::plan(src, target, Options::default()).unwrap()
    }

    fn value_of<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
        let i = args.iter().position(|a| a == flag)?;
        args.get(i + 1).map(|s| s.as_str())
    }

    #[test]
    fn input_comes_before_output() {
        let j = job(r"C:\a\photo.heic", "png");
        let args = build_args(&j);
        assert_eq!(args.first().unwrap(), &j.src.to_string_lossy().to_string());
        assert_eq!(args.last().unwrap(), &j.dst.to_string_lossy().to_string());
    }

    #[test]
    fn multi_page_sources_are_pinned_to_the_first_frame() {
        let args = build_args(&job(r"C:\a\doc.pdf", "png"));
        assert!(
            args[args.len() - 1] != args[0] && args.iter().any(|a| a.ends_with("doc.pdf[0]")),
            "PDF input should be pinned to page 0, got {args:?}"
        );
    }

    #[test]
    fn animated_targets_keep_every_frame() {
        // GIF out of a multi-frame TIFF should NOT be pinned to frame zero.
        let args = build_args(&job(r"C:\a\stack.tiff", "gif"));
        assert!(
            !args.iter().any(|a| a.ends_with("[0]")),
            "an animated target must keep all frames, got {args:?}"
        );
    }

    #[test]
    fn vector_sources_get_a_density_and_a_flatten() {
        let args = build_args(&job(r"C:\a\logo.svg", "png"));
        assert_eq!(value_of(&args, "-density"), Some(VECTOR_DENSITY));
        assert!(args.contains(&"-flatten".to_string()));
        // Density must precede the input to affect rasterisation at all.
        let d = args.iter().position(|a| a == "-density").unwrap();
        let input = args.iter().position(|a| a.contains("logo.svg")).unwrap();
        assert!(d < input, "-density after the input has no effect");
    }

    #[test]
    fn raster_sources_are_not_given_a_density() {
        let args = build_args(&job(r"C:\a\photo.heic", "png"));
        assert!(!args.iter().any(|a| a == "-density"));
    }

    #[test]
    fn fit_resize_uses_the_shrink_only_marker() {
        let j = Job::plan(
            r"C:\a\photo.heic",
            "png",
            Options {
                resize: Some(Resize::Fit { w: 800, h: 600 }),
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(value_of(&build_args(&j), "-resize"), Some("800x600>"));
    }

    #[test]
    fn percent_resize_passes_a_percentage() {
        let j = Job::plan(
            r"C:\a\photo.heic",
            "png",
            Options {
                resize: Some(Resize::Scale { percent: 40 }),
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(value_of(&build_args(&j), "-resize"), Some("40%"));
    }

    #[test]
    fn a_sideways_photo_is_turned_before_it_is_resized() {
        let options = Options { resize: Some(Resize::Fit { w: 800, h: 600 }), ..Options::default() };
        let args = build_args(&Job::plan(r"C:\a\photo.heic", "webp", options).unwrap());
        let at = |what: &str| args.iter().position(|a| a.contains(what)).unwrap_or_else(|| panic!("no {what} in {args:?}"));
        assert!(at("photo.heic") < at("-auto-orient") && at("-auto-orient") < at("-resize"), "{args:?}");
    }

    #[test]
    fn strip_is_only_added_when_metadata_is_unwanted() {
        assert!(!build_args(&job(r"C:\a\p.heic", "png")).contains(&"-strip".to_string()));

        let j = Job::plan(
            r"C:\a\p.heic",
            "png",
            Options {
                keep_metadata: false,
                ..Options::default()
            },
        )
        .unwrap();
        assert!(build_args(&j).contains(&"-strip".to_string()));
    }

    #[test]
    fn monitor_lines_yield_a_fraction() {
        assert_eq!(
            parse_monitor_line("Load/Image/photo.heic[0]: 512 of 1024, 50% complete"),
            Some(0.5)
        );
        assert_eq!(
            parse_monitor_line("Resize/Image/x.png: 100 of 100, 100% complete"),
            Some(1.0)
        );
    }

    #[test]
    fn non_progress_stderr_is_not_mistaken_for_progress() {
        assert_eq!(parse_monitor_line("magick: no decode delegate for this image format"), None);
        assert_eq!(parse_monitor_line(""), None);
        assert_eq!(parse_monitor_line("of of of"), None);
        assert_eq!(
            parse_monitor_line("Load: 5 of 0, 0% complete"),
            None,
            "a zero total must not divide"
        );
    }

    #[test]
    fn records_split_on_carriage_returns_not_just_newlines() {
        let stream = "A: 1 of 4\rA: 2 of 4\rA: 4 of 4\ndone\n";
        let mut seen = Vec::new();
        for_each_record(stream.as_bytes(), |r| {
            seen.push(r.to_string());
            true
        });
        assert_eq!(seen, vec!["A: 1 of 4", "A: 2 of 4", "A: 4 of 4", "done"]);
    }

    #[test]
    fn record_reader_stops_when_the_callback_asks_it_to() {
        let stream = "one\rtwo\rthree\r";
        let mut seen = 0;
        for_each_record(stream.as_bytes(), |_| {
            seen += 1;
            seen < 2
        });
        assert_eq!(seen, 2, "reader should stop on the first false");
    }

    #[test]
    fn a_missing_magick_fails_with_an_actionable_message() {
        if Magick.available() {
            return; // Installed here; nothing to assert.
        }
        let j = job(r"C:\a\photo.heic", "png");
        let err = Magick
            .convert(&j, &mut |_| {}, &CancelToken::new())
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("ImageMagick"),
            "the message should name the missing tool, got: {err}"
        );
    }
}
