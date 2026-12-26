//! Format knowledge and the job model, from the owner's app Flux (`flux-core`). No windows, no subprocesses.

pub mod format;
pub mod job;

pub use format::{by_ext, by_path, common_targets, targets_for, Category, Engine, Format, FORMATS};
pub use job::{derive_output_path, CancelToken, Job, JobId, Options, Overwrite, PlanError, Progress, Resize};
