//! The conversion engines and the rule that picks between them.

pub mod ffmpeg;
pub mod magick;
pub mod native;
pub mod pdf;
pub mod quick;
pub mod still;
pub mod tools;

use anyhow::Result;
use gyre_formats::{CancelToken, Category, Job, Progress};
use std::path::PathBuf;
use std::time::Duration;

/// What a completed conversion produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub out: PathBuf,
    pub bytes: u64,
    pub elapsed: Duration,
}

/// A backend that can turn one file into another.
///
/// `sink` is called with progress as work proceeds; implementations must emit
/// at least one [`Progress::Started`] and leave the terminal event to the
/// caller, which knows whether the overall job succeeded.
pub trait Converter: Send + Sync {
    fn name(&self) -> &'static str;

    /// False when the backing executable is missing.
    fn available(&self) -> bool;

    fn convert(
        &self,
        job: &Job,
        sink: &mut dyn FnMut(Progress),
        cancel: &CancelToken,
    ) -> Result<Outcome>;
}

/// Choose the engine for a job.
///
/// The rule, in order: anything touching video or audio is FFmpeg's; an
/// image pair the `image` crate fully supports stays in-process, because that
/// is dramatically faster than spawning a process; everything else falls to
/// ImageMagick, which is the widest-coverage backend.
pub fn engine_for(job: &Job) -> &'static dyn Converter {
    engine_for_pair(job.source, job.target)
}

/// The engine that would run a conversion between two formats.
///
/// Split from [`engine_for`] so the UI can ask about a pair it has not built a
/// job for yet, which is what lets the format picker know a target is
/// unavailable *before* offering it.
pub fn engine_for_pair(
    from: &'static gyre_formats::Format,
    to: &'static gyre_formats::Format,
) -> &'static dyn Converter {
    let touches_av = |c: Category| matches!(c, Category::Video | Category::Audio);

    if touches_av(from.category) || touches_av(to.category) {
        return &ffmpeg::Ffmpeg;
    }
    if native::can_handle(from.ext, to.ext) {
        return &native::NativeImage;
    }
    if pdf::can_handle(from.ext, to.ext) {
        return &pdf::ImagePdf;
    }
    // ImageMagick is the best at these, but few people have it. FFmpeg can do the common ones.
    if !magick::Magick.available() && still::can_handle(from.ext, to.ext) {
        return &still::StillImage;
    }
    &magick::Magick
}

/// Whether a conversion could actually run right now.
///
/// False when the engine it needs is not installed. Offering a target that
/// fails the moment it is picked is worse than not offering it: the failure
/// arrives after the choice, when it is too late to pick something else.
pub fn is_runnable(from: &'static gyre_formats::Format, to: &'static gyre_formats::Format) -> bool {
    engine_for_pair(from, to).available()
}

/// The engine a pair needs, named for a message like "needs ImageMagick".
pub fn engine_name_for(
    from: &'static gyre_formats::Format,
    to: &'static gyre_formats::Format,
) -> &'static str {
    engine_for_pair(from, to).name()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gyre_formats::{Job, Options};

    fn engine_name(src: &str, target: &str) -> &'static str {
        let job = Job::plan(src, target, Options::default()).unwrap();
        engine_for(&job).name()
    }

    #[test]
    fn common_image_pairs_stay_in_process() {
        assert_eq!(engine_name(r"C:\a\p.png", "jpg"), "Native");
        assert_eq!(engine_name(r"C:\a\p.bmp", "png"), "Native");
        assert_eq!(engine_name(r"C:\a\p.tiff", "png"), "Native");
    }

    #[test]
    fn exotic_image_formats_route_to_imagemagick() {
        // HEIC has no in-process decoder, and lossy WebP no in-process encoder.
        let expected = if magick::Magick.available() { "ImageMagick" } else { "FFmpeg" };
        assert_eq!(engine_name(r"C:\a\p.heic", "png"), expected);
        assert_eq!(engine_name(r"C:\a\p.png", "webp"), expected);
        assert_eq!(engine_name(r"C:\a\p.png", "pdf"), "PDF");
        assert_eq!(engine_name(r"C:\a\p.psd", "png"), "ImageMagick");
    }

    #[test]
    fn anything_touching_video_or_audio_is_ffmpegs() {
        assert_eq!(engine_name(r"C:\a\c.mp4", "mkv"), "FFmpeg");
        assert_eq!(engine_name(r"C:\a\c.mp4", "mp3"), "FFmpeg");
        assert_eq!(engine_name(r"C:\a\s.flac", "mp3"), "FFmpeg");
        // Still image out of a video is still a demux job.
        assert_eq!(engine_name(r"C:\a\c.mp4", "png"), "FFmpeg");
        assert_eq!(engine_name(r"C:\a\c.mp4", "gif"), "FFmpeg");
    }

    #[test]
    fn gif_from_images_does_not_go_to_ffmpeg() {
        assert_eq!(engine_name(r"C:\a\p.png", "gif"), "Native");
    }

    #[test]
    fn a_pair_dispatches_the_same_way_a_job_does() {
        let job = Job::plan(r"C:\a\p.heic", "png", Options::default()).unwrap();
        assert_eq!(
            engine_for_pair(job.source, job.target).name(),
            engine_for(&job).name()
        );
    }

    #[test]
    fn the_in_process_engine_is_always_runnable() {
        let png = gyre_formats::by_ext("png").unwrap();
        let jpg = gyre_formats::by_ext("jpg").unwrap();
        assert!(is_runnable(png, jpg), "the native engine is compiled in");
    }

    #[test]
    fn runnability_follows_whether_the_engine_is_installed() {
        let png = gyre_formats::by_ext("png").unwrap();
        let webp = gyre_formats::by_ext("webp").unwrap();
        assert_eq!(is_runnable(png, webp), magick::Magick.available() || ffmpeg::Ffmpeg.available());
        let psd = gyre_formats::by_ext("psd").unwrap();
        assert_eq!(is_runnable(psd, png), magick::Magick.available());
    }
}
