//! The job model: what to convert, how far along it is, and how to stop it.

use crate::format::{self, Format};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Process-unique job identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct JobId(pub u64);

impl JobId {
    pub fn next() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        JobId(COUNTER.fetch_add(1, Ordering::Relaxed))
    }
}

/// What to do when the output path is already taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Overwrite {
    /// Pick the next free `name (n).ext`. The safe default.
    #[default]
    Rename,
    Replace,
    Skip,
}

/// Optional output constraint. Aspect ratio is always preserved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resize {
    /// Fit inside a box, never enlarging.
    Fit { w: u32, h: u32 },
    /// Scale by a percentage of the original.
    Scale { percent: u32 },
}

/// Per-job tuning. Defaults are what most conversions should use.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Options {
    /// 1-100 for lossy encoders. Ignored by lossless targets.
    pub quality: u8,
    /// Carry EXIF/ICC across when both sides support it.
    pub keep_metadata: bool,
    pub resize: Option<Resize>,
    pub overwrite: Overwrite,
    /// Write next to the source when `None`.
    pub output_dir: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            quality: 88,
            keep_metadata: true,
            resize: None,
            overwrite: Overwrite::default(),
            output_dir: None,
        }
    }
}

/// A resolved unit of work, ready for an engine to execute.
#[derive(Debug, Clone)]
pub struct Job {
    pub id: JobId,
    pub src: PathBuf,
    pub dst: PathBuf,
    pub source: &'static Format,
    pub target: &'static Format,
    pub options: Options,
}

impl Job {
    /// Resolve a source path and target extension into a job, choosing a
    /// free output path according to `options.overwrite`.
    pub fn plan(src: impl Into<PathBuf>, target_ext: &str, options: Options) -> Result<Job, PlanError> {
        let src = src.into();
        let source = format::by_path(&src).ok_or_else(|| PlanError::UnknownSource {
            ext: src
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_string(),
        })?;
        if !source.can_read {
            return Err(PlanError::NotReadable { ext: source.ext });
        }

        let target = format::by_ext(target_ext).ok_or_else(|| PlanError::UnknownTarget {
            ext: target_ext.to_string(),
        })?;
        if !target.can_write {
            return Err(PlanError::NotWritable { ext: target.ext });
        }
        if !format::targets_for(source).iter().any(|t| t.ext == target.ext) {
            return Err(PlanError::NoRoute {
                from: source.ext,
                to: target.ext,
            });
        }

        let dir = options
            .output_dir
            .clone()
            .unwrap_or_else(|| src.parent().unwrap_or(Path::new(".")).to_path_buf());
        let dst = derive_output_path(&dir, &src, target.ext, options.overwrite);

        Ok(Job {
            id: JobId::next(),
            src,
            dst,
            source,
            target,
            options,
        })
    }
}

/// Why a conversion could not even be planned.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    #[error("Gyre does not recognise .{ext} files")]
    UnknownSource { ext: String },
    #[error("Gyre cannot read .{ext} files")]
    NotReadable { ext: &'static str },
    #[error("Gyre does not recognise .{ext} as a target")]
    UnknownTarget { ext: String },
    #[error("Gyre cannot write .{ext} files")]
    NotWritable { ext: &'static str },
    #[error("no conversion route from .{from} to .{to}")]
    NoRoute { from: &'static str, to: &'static str },
}

/// Pick the output path for `src` rendered as `ext` inside `dir`.
///
/// Under [`Overwrite::Rename`] this walks `name (1)`, `name (2)`, ... until it
/// finds a free slot. It also refuses to return the source path itself, which
/// would otherwise let a same-extension job truncate its own input.
pub fn derive_output_path(dir: &Path, src: &Path, ext: &str, mode: Overwrite) -> PathBuf {
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("converted");

    let candidate = dir.join(format!("{stem}.{ext}"));
    let clashes_with_source = same_file(&candidate, src);

    if mode != Overwrite::Rename && !clashes_with_source {
        return candidate;
    }
    if !clashes_with_source && !candidate.exists() {
        return candidate;
    }

    // 4096 is a sanity bound, not a real limit; nobody converts that many
    // same-named files into one directory.
    for n in 1..4096u32 {
        let next = dir.join(format!("{stem} ({n}).{ext}"));
        if !next.exists() && !same_file(&next, src) {
            return next;
        }
    }
    candidate
}

/// Compare two paths for identity without requiring either to exist.
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// A progress event for one job. Engines emit these; the UI consumes them.
#[derive(Debug, Clone, PartialEq)]
pub enum Progress {
    /// Accepted, waiting on a worker.
    Queued,
    /// Work began. `total` is the input size in bytes when known.
    Started { total: Option<u64> },
    /// Fractional completion in `0.0..=1.0`.
    Running {
        fraction: f32,
        /// Encoding progress relative to realtime, e.g. `2.5` for 2.5x.
        /// `None` for engines where the idea does not apply.
        rate: Option<f32>,
        eta: Option<Duration>,
    },
    Done {
        out: PathBuf,
        bytes: u64,
        elapsed: Duration,
    },
    Failed {
        error: String,
    },
    Cancelled,
}

impl Progress {
    /// True once no further events will arrive for this job.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Progress::Done { .. } | Progress::Failed { .. } | Progress::Cancelled
        )
    }
}

/// A progress event tagged with the job it belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub id: JobId,
    pub progress: Progress,
}

/// Cooperative cancellation. Engines poll this between chunks, and the
/// subprocess drivers additionally kill the child when it trips.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Serialisable job request. This is what the shell verb hands to the running
/// tray process over the named pipe; `&'static Format` cannot cross a wire, so
/// the spec carries plain extensions and is resolved on the far side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobSpec {
    pub sources: Vec<PathBuf>,
    pub target_ext: String,
    #[serde(default)]
    pub options: Options,
}

impl JobSpec {
    /// Resolve into concrete jobs, reporting per-source failures rather than
    /// abandoning the whole batch.
    pub fn plan_all(&self) -> Vec<Result<Job, PlanError>> {
        self.sources
            .iter()
            .map(|s| Job::plan(s.clone(), &self.target_ext, self.options.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("flux-test-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn ids_are_unique_and_increasing() {
        let a = JobId::next();
        let b = JobId::next();
        assert!(b > a);
    }

    #[test]
    fn planning_picks_the_sibling_path_with_the_new_extension() {
        let job = Job::plan(r"C:\pics\holiday.heic", "png", Options::default()).unwrap();
        assert_eq!(job.source.ext, "heic");
        assert_eq!(job.target.ext, "png");
        assert_eq!(job.dst.file_name().unwrap(), "holiday.png");
        assert_eq!(job.dst.parent(), job.src.parent());
    }

    #[test]
    fn planning_honours_an_explicit_output_dir() {
        let opts = Options {
            output_dir: Some(PathBuf::from(r"D:\out")),
            ..Options::default()
        };
        let job = Job::plan(r"C:\pics\holiday.heic", "png", opts).unwrap();
        assert_eq!(job.dst, PathBuf::from(r"D:\out\holiday.png"));
    }

    #[test]
    fn planning_rejects_routes_that_do_not_exist() {
        // Audio cannot become video.
        let err = Job::plan(r"C:\a\song.mp3", "mp4", Options::default()).unwrap_err();
        assert!(matches!(err, PlanError::NoRoute { from: "mp3", to: "mp4" }));
    }

    #[test]
    fn planning_rejects_read_only_targets() {
        let err = Job::plan(r"C:\a\photo.png", "psd", Options::default()).unwrap_err();
        assert!(matches!(err, PlanError::NotWritable { ext: "psd" }));
    }

    #[test]
    fn planning_rejects_unknown_extensions() {
        assert!(matches!(
            Job::plan(r"C:\a\thing.zzz", "png", Options::default()),
            Err(PlanError::UnknownSource { .. })
        ));
        assert!(matches!(
            Job::plan(r"C:\a\photo.png", "zzz", Options::default()),
            Err(PlanError::UnknownTarget { .. })
        ));
    }

    #[test]
    fn rename_mode_walks_past_existing_files() {
        let dir = tmpdir("rename");
        let src = dir.join("shot.jpg");
        std::fs::write(&src, b"x").unwrap();
        std::fs::write(dir.join("shot.png"), b"x").unwrap();
        std::fs::write(dir.join("shot (1).png"), b"x").unwrap();

        let out = derive_output_path(&dir, &src, "png", Overwrite::Rename);
        assert_eq!(out.file_name().unwrap(), "shot (2).png");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replace_mode_returns_the_occupied_path_as_is() {
        let dir = tmpdir("replace");
        let src = dir.join("shot.jpg");
        std::fs::write(&src, b"x").unwrap();
        std::fs::write(dir.join("shot.png"), b"x").unwrap();

        let out = derive_output_path(&dir, &src, "png", Overwrite::Replace);
        assert_eq!(out.file_name().unwrap(), "shot.png");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn output_never_aliases_the_source_even_when_replacing() {
        let dir = tmpdir("selfclash");
        let src = dir.join("shot.png");
        std::fs::write(&src, b"x").unwrap();

        // Replace mode would happily hand back shot.png and truncate the input.
        let out = derive_output_path(&dir, &src, "png", Overwrite::Replace);
        assert_ne!(out, src, "output must never be the source file");
        assert_eq!(out.file_name().unwrap(), "shot (1).png");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_token_is_shared_across_clones() {
        let a = CancelToken::new();
        let b = a.clone();
        assert!(!b.is_cancelled());
        a.cancel();
        assert!(b.is_cancelled());
    }

    #[test]
    fn terminal_states_are_classified() {
        assert!(!Progress::Queued.is_terminal());
        assert!(!Progress::Started { total: None }.is_terminal());
        assert!(Progress::Cancelled.is_terminal());
        assert!(Progress::Failed { error: "x".into() }.is_terminal());
    }

    #[test]
    fn a_spec_reports_per_source_failures_without_dropping_the_batch() {
        let spec = JobSpec {
            sources: vec![
                PathBuf::from(r"C:\a\one.png"),
                PathBuf::from(r"C:\a\two.zzz"),
                PathBuf::from(r"C:\a\three.bmp"),
            ],
            target_ext: "jpg".into(),
            options: Options::default(),
        };
        let planned = spec.plan_all();
        assert_eq!(planned.len(), 3);
        assert!(planned[0].is_ok());
        assert!(planned[1].is_err());
        assert!(planned[2].is_ok());
    }

    #[test]
    fn spec_round_trips_through_json() {
        let spec = JobSpec {
            sources: vec![PathBuf::from(r"C:\a\one.png")],
            target_ext: "webp".into(),
            options: Options::default(),
        };
        let wire = serde_json::to_string(&spec).unwrap();
        let back: JobSpec = serde_json::from_str(&wire).unwrap();
        assert_eq!(spec, back);
    }
}
