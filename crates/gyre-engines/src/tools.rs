//! Finding the bundled converter executables.
//!
//! Shipping builds carry `ffmpeg.exe`, `ffprobe.exe` and `magick.exe` in a
//! `vendor/` folder beside the binary. Development machines usually have them
//! on PATH instead, so both are accepted — bundled copies win, so a released
//! Gyre never silently picks up whatever build happens to be installed.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// An external executable Gyre drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Ffmpeg,
    Ffprobe,
    Magick,
    /// Ships nightly and breaks when stale, so it updates on its own channel
    /// rather than with a Gyre release.
    YtDlp,
}

impl Tool {
    pub const ALL: [Tool; 4] = [Tool::Ffmpeg, Tool::Ffprobe, Tool::Magick, Tool::YtDlp];

    /// Base filename without extension.
    pub fn stem(self) -> &'static str {
        match self {
            Tool::Ffmpeg => "ffmpeg",
            Tool::Ffprobe => "ffprobe",
            Tool::Magick => "magick",
            Tool::YtDlp => "yt-dlp",
        }
    }

    /// Human name for the "engine missing" UI.
    pub fn display(self) -> &'static str {
        match self {
            Tool::Ffmpeg => "FFmpeg",
            Tool::Ffprobe => "FFprobe",
            Tool::Magick => "ImageMagick",
            Tool::YtDlp => "yt-dlp",
        }
    }

    fn file_name(self) -> String {
        if cfg!(windows) {
            format!("{}.exe", self.stem())
        } else {
            self.stem().to_string()
        }
    }
}

/// Directories searched for bundled tools, most specific first.
fn bundled_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.join("vendor"));
            dirs.push(dir.to_path_buf());
            // `cargo run` puts the binary in target/debug, with vendor/ at the
            // repo root three levels up.
            if let Some(root) = dir.parent().and_then(Path::parent) {
                dirs.push(root.join("vendor"));
            }
        }
    }
    dirs
}

type Found = parking_lot::Mutex<std::collections::HashMap<Tool, Option<PathBuf>>>;

fn cache() -> &'static Found {
    static CACHE: OnceLock<Found> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

static MORE: parking_lot::Mutex<Vec<PathBuf>> = parking_lot::Mutex::new(Vec::new());

/// Look for tools in this folder too.
pub fn also_look_in(dir: PathBuf) {
    MORE.lock().push(dir);
    look_again();
}

/// Forget what was found, after a tool was added or removed.
pub fn look_again() {
    cache().lock().clear();
}

/// Locate `tool`, preferring a bundled copy over PATH. Result is cached.
pub fn find(tool: Tool) -> Option<PathBuf> {
    if let Some(hit) = cache().lock().get(&tool) {
        return hit.clone();
    }
    let found = locate_uncached(tool);
    cache().lock().insert(tool, found.clone());
    found
}

fn locate_uncached(tool: Tool) -> Option<PathBuf> {
    let name = tool.file_name();
    for dir in bundled_dirs().into_iter().chain(MORE.lock().iter().cloned()) {
        let candidate = dir.join(&name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    which_on_path(&name)
}

/// Minimal PATH search; avoids pulling in a crate for twelve lines.
fn which_on_path(file_name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(file_name))
        .find(|c| c.is_file())
}

/// Whether a tool is available, and which build it is. Drives the settings
/// pane and the "this conversion needs X" prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolStatus {
    pub tool: Tool,
    pub path: Option<PathBuf>,
    /// First line of the version banner, when the tool could be run.
    pub version: Option<String>,
    /// True when found under `vendor/` rather than on PATH.
    pub bundled: bool,
}

impl ToolStatus {
    pub fn available(&self) -> bool {
        self.path.is_some()
    }
}

/// Probe one tool: locate it, then ask it for its version.
pub fn status(tool: Tool) -> ToolStatus {
    let path = find(tool);
    let bundled = path
        .as_ref()
        .and_then(|p| p.parent())
        .is_some_and(|d| d.ends_with("vendor"));
    let version = path.as_ref().and_then(|p| probe_version(p, tool));
    ToolStatus {
        tool,
        path,
        version,
        bundled,
    }
}

/// Probe every tool. Used on startup and by the settings pane.
pub fn status_all() -> Vec<ToolStatus> {
    Tool::ALL.iter().map(|&t| status(t)).collect()
}

fn probe_version(path: &Path, tool: Tool) -> Option<String> {
    let arg = match tool {
        Tool::Magick | Tool::YtDlp => "--version",
        _ => "-version",
    };
    let out = hidden_command(path).arg(arg).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines().next().map(|l| l.trim().to_string())
}

/// Build a `Command` that never flashes a console window.
///
/// Gyre runs as a windowed process, so a bare `Command::new` would pop a
/// console for every subprocess conversion.
pub fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_file_names_carry_the_platform_extension() {
        let n = Tool::Ffmpeg.file_name();
        if cfg!(windows) {
            assert_eq!(n, "ffmpeg.exe");
        } else {
            assert_eq!(n, "ffmpeg");
        }
    }

    #[test]
    fn missing_executables_resolve_to_none_rather_than_panicking() {
        assert!(which_on_path("flux-definitely-not-a-real-binary.exe").is_none());
    }

    #[test]
    fn probing_every_tool_reports_a_status_for_each() {
        let all = status_all();
        assert_eq!(all.len(), Tool::ALL.len());
        for s in &all {
            // A located tool must have produced a version banner.
            if s.path.is_some() {
                assert!(
                    s.version.is_some(),
                    "{} was found at {:?} but would not report a version",
                    s.tool.display(),
                    s.path
                );
            }
        }
    }
}
