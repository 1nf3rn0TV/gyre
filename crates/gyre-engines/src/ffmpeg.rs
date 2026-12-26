//! The FFmpeg driver: everything video and audio.
//!
//! Gyre talks to `ffmpeg.exe` over a process boundary rather than linking
//! libav. That keeps the licensing story simple and, more practically, means a
//! codec that hard-crashes takes down a child process instead of the app.
//!
//! Progress comes from `-progress pipe:1`, which emits machine-readable
//! `key=value` lines. Turning that into a percentage needs the input duration,
//! so every job is preceded by an `ffprobe` call.

use crate::tools::{self, Tool};
use crate::{Converter, Outcome};
use anyhow::{anyhow, Context, Result};
use gyre_formats::{CancelToken, Category, Job, Progress, Resize};
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::Stdio;
use std::time::Instant;

/// How an encoder expects quality to be expressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RateMode {
    /// Modern encoders: `-crf`, lower is better.
    Crf,
    /// Legacy MPEG-family encoders: `-q:v`, 2..31, lower is better.
    Qscale,
}

#[derive(Debug, Clone, Copy)]
struct VideoTarget {
    vcodec: &'static str,
    acodec: &'static str,
    rate: RateMode,
    /// Encoder-specific speed controls. These are NOT interchangeable:
    /// `-preset` belongs to x264/x265, while libvpx-vp9 wants
    /// `-deadline`/`-cpu-used` and silently ignores `-preset`, leaving it on
    /// its slowest setting.
    speed: &'static [&'static str],
    extra: &'static [&'static str],
}

/// x264 speed setting. A converter is judged on how fast it returns, and
/// `veryfast` at the same CRF is several times quicker than `medium` for a
/// few percent more size.
const X264_SPEED: &[&str] = &["-preset", "veryfast"];

/// libvpx-vp9 speed setting. `cpu-used` runs 0 (slowest) to 5 (fastest);
/// 4 with row multithreading is the usual "good enough, actually finishes"
/// choice for desktop transcoding.
const VP9_SPEED: &[&str] = &["-deadline", "good", "-cpu-used", "4", "-row-mt", "1"];

/// Container to codec mapping. Choices favour "plays everywhere" over
/// "smallest file", because the person converting usually wants the former.
fn video_target(ext: &str) -> Option<VideoTarget> {
    let t = match ext {
        "mp4" => VideoTarget {
            vcodec: "libx264",
            acodec: "aac",
            rate: RateMode::Crf,
            speed: X264_SPEED,
            extra: &["-pix_fmt", "yuv420p", "-movflags", "+faststart"],
        },
        "m4v" | "mov" | "mkv" => VideoTarget {
            vcodec: "libx264",
            acodec: "aac",
            rate: RateMode::Crf,
            speed: X264_SPEED,
            extra: &["-pix_fmt", "yuv420p"],
        },
        "3gp" => VideoTarget {
            vcodec: "libx264",
            acodec: "aac",
            rate: RateMode::Crf,
            speed: X264_SPEED,
            extra: &["-pix_fmt", "yuv420p", "-profile:v", "baseline"],
        },
        "webm" => VideoTarget {
            vcodec: "libvpx-vp9",
            acodec: "libopus",
            rate: RateMode::Crf,
            speed: VP9_SPEED,
            // VP9 needs an explicit zero bitrate to honour CRF at all.
            extra: &["-b:v", "0"],
        },
        "avi" => VideoTarget {
            vcodec: "mpeg4",
            acodec: "libmp3lame",
            rate: RateMode::Qscale,
            speed: &[],
            extra: &["-vtag", "xvid"],
        },
        "wmv" => VideoTarget {
            vcodec: "wmv2",
            acodec: "wmav2",
            rate: RateMode::Qscale,
            speed: &[],
            extra: &[],
        },
        "flv" => VideoTarget {
            vcodec: "flv1",
            acodec: "libmp3lame",
            rate: RateMode::Qscale,
            speed: &[],
            extra: &["-ar", "44100"],
        },
        "ts" | "mpg" => VideoTarget {
            vcodec: "mpeg2video",
            acodec: "mp2",
            rate: RateMode::Qscale,
            speed: &[],
            extra: &[],
        },
        "ogv" => VideoTarget {
            vcodec: "libtheora",
            acodec: "libvorbis",
            rate: RateMode::Qscale,
            speed: &[],
            extra: &[],
        },
        _ => return None,
    };
    Some(t)
}

/// Audio encoder plus whether bitrate applies. Lossless targets ignore quality.
fn audio_target(ext: &str) -> Option<(&'static str, bool)> {
    let t = match ext {
        "mp3" => ("libmp3lame", true),
        "aac" | "m4a" => ("aac", true),
        "ogg" => ("libvorbis", true),
        "opus" => ("libopus", true),
        "wma" => ("wmav2", true),
        "ac3" => ("ac3", true),
        "wav" => ("pcm_s16le", false),
        "aiff" => ("pcm_s16be", false),
        "flac" => ("flac", false),
        _ => return None,
    };
    Some(t)
}

/// Map the 1-100 quality dial onto x264/VP9 CRF. Lower CRF is better quality,
/// so the mapping inverts. VP9 uses a wider scale than x264.
fn crf_for(quality: u8, vcodec: &str) -> u32 {
    let q = quality.clamp(1, 100) as f32;
    let crf = if vcodec.contains("vp9") {
        63.0 - q * 0.40
    } else {
        40.0 - q * 0.24
    };
    crf.round().clamp(0.0, 63.0) as u32
}

/// Map quality onto the legacy `-q:v` scale (2 best, 31 worst).
fn qscale_for(quality: u8) -> u32 {
    let q = quality.clamp(1, 100) as f32;
    (31.0 - q * 0.29).round().clamp(2.0, 31.0) as u32
}

/// Map quality onto an audio bitrate in kbps, in bands rather than a curve
/// so the numbers land on values codecs actually like.
fn audio_bitrate_kbps(quality: u8) -> u32 {
    match quality {
        90..=255 => 320,
        80..=89 => 256,
        65..=79 => 192,
        45..=64 => 128,
        25..=44 => 96,
        _ => 64,
    }
}

/// The `-vf` chain for a job, if any filtering is needed.
///
/// GIF gets the two-stage palette treatment; without it, FFmpeg quantises to a
/// fixed 216-colour palette and the output looks like 1998.
fn video_filters(job: &Job) -> Option<String> {
    let mut chain: Vec<String> = Vec::new();

    if job.target.ext == "gif" {
        chain.push("fps=15".to_string());
    }
    if let Some(resize) = job.options.resize {
        chain.push(scale_filter(resize));
    }
    if job.target.ext == "gif" {
        chain.push("split[s0][s1];[s0]palettegen=stats_mode=diff[p];[s1][p]paletteuse=dither=bayer".to_string());
    }

    (!chain.is_empty()).then(|| chain.join(","))
}

/// Build a scale filter that never produces odd dimensions, which several
/// encoders reject outright.
fn scale_filter(resize: Resize) -> String {
    match resize {
        Resize::Fit { w, h } => format!(
            "scale=w={w}:h={h}:force_original_aspect_ratio=decrease:force_divisible_by=2:flags=lanczos"
        ),
        Resize::Scale { percent } => {
            let p = percent.max(1);
            format!("scale=trunc(iw*{p}/200)*2:trunc(ih*{p}/200)*2:flags=lanczos")
        }
    }
}

/// Assemble the full FFmpeg command line for a job.
///
/// Kept pure and separate from execution so the codec matrix can be tested
/// without spawning anything.
pub fn build_args(job: &Job) -> Result<Vec<String>> {
    let mut a: Vec<String> = vec![
        "-hide_banner".into(),
        "-nostdin".into(),
        "-loglevel".into(),
        "error".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-stats_period".into(),
        "0.15".into(),
        // The output path is already collision-resolved, so overwriting is
        // always correct here.
        "-y".into(),
        "-i".into(),
        job.src.to_string_lossy().into_owned(),
    ];

    let target = job.target;
    match target.category {
        Category::Audio => {
            let (codec, lossy) = audio_target(target.ext)
                .ok_or_else(|| anyhow!("no audio encoder for .{}", target.ext))?;
            a.push("-vn".into());
            a.extend(["-c:a".into(), codec.into()]);
            if lossy {
                a.extend([
                    "-b:a".into(),
                    format!("{}k", audio_bitrate_kbps(job.options.quality)),
                ]);
            }
        }
        Category::Video => {
            let t = video_target(target.ext)
                .ok_or_else(|| anyhow!("no video encoder for .{}", target.ext))?;
            if let Some(vf) = video_filters(job) {
                a.extend(["-vf".into(), vf]);
            }
            a.extend(["-c:v".into(), t.vcodec.into()]);
            match t.rate {
                RateMode::Crf => a.extend([
                    "-crf".into(),
                    crf_for(job.options.quality, t.vcodec).to_string(),
                ]),
                RateMode::Qscale => {
                    a.extend(["-q:v".into(), qscale_for(job.options.quality).to_string()])
                }
            }
            a.extend(t.speed.iter().map(|s| s.to_string()));
            a.extend(["-c:a".into(), t.acodec.into()]);
            a.extend([
                "-b:a".into(),
                format!("{}k", audio_bitrate_kbps(job.options.quality)),
            ]);
            a.extend(t.extra.iter().map(|s| s.to_string()));
        }
        Category::Image => {
            // Video to image: a single representative frame, or an animated GIF.
            if let Some(vf) = video_filters(job) {
                a.extend(["-vf".into(), vf]);
            }
            if target.ext == "gif" {
                a.extend(["-loop".into(), "0".into()]);
            } else {
                a.extend(["-frames:v".into(), "1".into()]);
                a.extend(["-update".into(), "1".into()]);
            }
            a.push("-an".into());
        }
        Category::Document => {
            return Err(anyhow!("FFmpeg does not produce documents"));
        }
    }

    a.extend([
        "-map_metadata".into(),
        if job.options.keep_metadata { "0" } else { "-1" }.into(),
    ]);
    a.push(job.dst.to_string_lossy().into_owned());
    Ok(a)
}

/// Ask ffprobe how long the input runs, in seconds.
///
/// Returns `None` for inputs with no meaningful duration (a single image, a
/// malformed file); callers fall back to indeterminate progress.
pub fn probe_duration(src: &Path) -> Option<f64> {
    let ffprobe = tools::find(Tool::Ffprobe)?;
    let out = tools::hidden_command(ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(src)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim().parse::<f64>().ok().filter(|d| *d > 0.0)
}

/// One `key=value` line from `-progress pipe:1`.
///
/// Split out from the read loop so the parsing rules are testable without a
/// live FFmpeg process.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ProgressState {
    /// Position in the output stream, in microseconds.
    pub out_time_us: Option<u64>,
    /// Encoding rate relative to realtime, e.g. `2.5` for "2.5x".
    pub speed: Option<f32>,
    pub total_size: Option<u64>,
    pub finished: bool,
}

impl ProgressState {
    /// Apply one line. Unknown keys are ignored.
    pub fn apply(&mut self, line: &str) {
        let Some((key, value)) = line.split_once('=') else {
            return;
        };
        let value = value.trim();
        match key.trim() {
            // FFmpeg emits "N/A" until the first frame lands.
            "out_time_us" | "out_time_ms" => {
                if let Ok(v) = value.parse::<u64>() {
                    // out_time_ms is misnamed upstream: it is also microseconds.
                    self.out_time_us = Some(v);
                }
            }
            "total_size" => self.total_size = value.parse().ok(),
            "speed" => {
                self.speed = value.trim_end_matches('x').trim().parse().ok();
            }
            "progress" => self.finished = value == "end",
            _ => {}
        }
    }

    /// Completion in `0.0..=1.0`, given the input duration in seconds.
    pub fn fraction(&self, duration_secs: Option<f64>) -> Option<f32> {
        let (us, dur) = (self.out_time_us?, duration_secs?);
        if dur <= 0.0 {
            return None;
        }
        let f = (us as f64 / 1_000_000.0) / dur;
        Some(f.clamp(0.0, 1.0) as f32)
    }
}

/// The video/audio engine.
pub struct Ffmpeg;

impl Converter for Ffmpeg {
    fn name(&self) -> &'static str {
        "FFmpeg"
    }

    fn available(&self) -> bool {
        tools::find(Tool::Ffmpeg).is_some()
    }

    fn convert(
        &self,
        job: &Job,
        sink: &mut dyn FnMut(Progress),
        cancel: &CancelToken,
    ) -> Result<Outcome> {
        run(build_args(job)?, &job.src, &job.dst, sink, cancel)
    }
}

/// Arguments every run starts with: quiet, no questions, progress as `key=value` lines.
pub(crate) fn common_args(src: &Path) -> Vec<String> {
    let mut a: Vec<String> = ["-hide_banner", "-nostdin", "-loglevel", "error", "-progress", "pipe:1", "-stats_period", "0.15", "-y", "-i"]
        .map(String::from)
        .into();
    a.push(src.to_string_lossy().into_owned());
    a
}

/// Run FFmpeg with these arguments, which must end in `dst`, and report progress against the length of `src`.
pub(crate) fn run(
    args: Vec<String>,
    src: &Path,
    dst: &Path,
    sink: &mut dyn FnMut(Progress),
    cancel: &CancelToken,
) -> Result<Outcome> {
    let exe = tools::find(Tool::Ffmpeg)
        .ok_or_else(|| anyhow!("FFmpeg is not installed alongside Gyre"))?;
    let started = Instant::now();

    let total = std::fs::metadata(src).ok().map(|m| m.len());
    sink(Progress::Started { total });

    // Duration is needed for a percentage; a missing one degrades to
    // indeterminate rather than failing the job.
    let duration = probe_duration(src);

    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).ok();
    }

    let mut child = tools::hidden_command(&exe)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("could not start {}", exe.display()))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("FFmpeg produced no progress stream"))?;

    // stderr must be drained concurrently. We block reading stdout for the
    // whole encode, so anything FFmpeg writes to stderr would otherwise
    // fill the pipe buffer and wedge the child mid-conversion.
    let stderr_buf = std::sync::Arc::new(parking_lot::Mutex::new(String::new()));
    let stderr_pump = child.stderr.take().map(|mut pipe| {
        let sink = stderr_buf.clone();
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = pipe.read_to_string(&mut text);
            *sink.lock() = text;
        })
    });

    let mut state = ProgressState::default();
    let mut cancelled = false;

    for line in BufReader::new(stdout).lines() {
        if cancel.is_cancelled() {
            let _ = child.kill();
            cancelled = true;
            break;
        }
        let Ok(line) = line else { break };
        state.apply(&line);

        if let Some(fraction) = state.fraction(duration) {
            let eta = state.speed.filter(|s| *s > 0.01).and_then(|speed| {
                let d = duration?;
                let remaining = d * (1.0 - fraction as f64);
                Some(std::time::Duration::from_secs_f64(remaining / speed as f64))
            });
            sink(Progress::Running {
                fraction,
                rate: state.speed,
                eta,
            });
        }
    }

    let status = child.wait().context("FFmpeg did not exit cleanly")?;

    if cancelled || cancel.is_cancelled() {
        // A killed encoder leaves a truncated file behind.
        let _ = std::fs::remove_file(dst);
        sink(Progress::Cancelled);
        return Err(anyhow!("cancelled"));
    }

    if let Some(pump) = stderr_pump {
        let _ = pump.join();
    }

    if !status.success() {
        let _ = std::fs::remove_file(dst);
        let stderr = stderr_buf.lock().clone();
        let detail = stderr
            .lines().rfind(|l| !l.trim().is_empty())
            .unwrap_or("unknown encoder error");
        return Err(anyhow!("{detail}"));
    }

    let bytes = std::fs::metadata(dst)
        .with_context(|| format!("FFmpeg reported success but wrote no file to {}", dst.display()))?
        .len();

    Ok(Outcome {
        out: dst.to_path_buf(),
        bytes,
        elapsed: started.elapsed(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gyre_formats::{Job, Options};

    fn job(src: &str, target: &str) -> Job {
        Job::plan(src, target, Options::default()).unwrap()
    }

    fn job_q(src: &str, target: &str, quality: u8) -> Job {
        Job::plan(
            src,
            target,
            Options {
                quality,
                ..Options::default()
            },
        )
        .unwrap()
    }

    /// Find the value following `flag` in an argument list.
    fn value_of<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
        let i = args.iter().position(|a| a == flag)?;
        args.get(i + 1).map(|s| s.as_str())
    }

    #[test]
    fn video_to_video_picks_x264_and_a_crf() {
        let args = build_args(&job(r"C:\v\clip.mkv", "mp4")).unwrap();
        assert_eq!(value_of(&args, "-c:v"), Some("libx264"));
        assert_eq!(value_of(&args, "-crf"), Some("19"));
        assert!(args.contains(&"+faststart".to_string()), "mp4 should be streamable");
    }

    #[test]
    fn webm_uses_vp9_with_the_zero_bitrate_crf_requires() {
        let args = build_args(&job(r"C:\v\clip.mp4", "webm")).unwrap();
        assert_eq!(value_of(&args, "-c:v"), Some("libvpx-vp9"));
        assert_eq!(value_of(&args, "-b:v"), Some("0"));
    }

    #[test]
    fn vp9_gets_its_own_speed_knobs_and_never_preset() {
        let args = build_args(&job(r"C:\v\clip.mp4", "webm")).unwrap();
        // libvpx ignores -preset entirely and would sit on its slowest
        // default, which made a 60s clip take minutes.
        assert!(
            !args.iter().any(|a| a == "-preset"),
            "-preset is meaningless to libvpx-vp9: {args:?}"
        );
        assert_eq!(value_of(&args, "-cpu-used"), Some("4"));
        assert_eq!(value_of(&args, "-deadline"), Some("good"));
        assert_eq!(value_of(&args, "-row-mt"), Some("1"));
    }

    #[test]
    fn x264_gets_a_preset_and_never_vp9_knobs() {
        let args = build_args(&job(r"C:\v\clip.mkv", "mp4")).unwrap();
        assert_eq!(value_of(&args, "-preset"), Some("veryfast"));
        assert!(!args.iter().any(|a| a == "-cpu-used"));
        assert!(!args.iter().any(|a| a == "-deadline"));
    }

    #[test]
    fn legacy_encoders_get_no_speed_flags_at_all() {
        for target in ["avi", "wmv", "flv", "ogv"] {
            let args = build_args(&job(r"C:\v\clip.mp4", target)).unwrap();
            assert!(
                !args.iter().any(|a| a == "-preset" || a == "-cpu-used"),
                "{target} should carry no speed flags: {args:?}"
            );
        }
    }

    #[test]
    fn legacy_containers_use_qscale_not_crf() {
        let args = build_args(&job(r"C:\v\clip.mp4", "avi")).unwrap();
        assert_eq!(value_of(&args, "-c:v"), Some("mpeg4"));
        assert!(value_of(&args, "-q:v").is_some());
        assert!(!args.iter().any(|a| a == "-crf"), "mpeg4 does not take -crf");
    }

    #[test]
    fn video_to_audio_drops_the_video_stream() {
        let args = build_args(&job(r"C:\v\clip.mp4", "mp3")).unwrap();
        assert!(args.contains(&"-vn".to_string()), "must disable video");
        assert_eq!(value_of(&args, "-c:a"), Some("libmp3lame"));
        assert_eq!(value_of(&args, "-b:a"), Some("256k"));
    }

    #[test]
    fn lossless_audio_targets_carry_no_bitrate() {
        let args = build_args(&job(r"C:\v\song.mp3", "flac")).unwrap();
        assert_eq!(value_of(&args, "-c:a"), Some("flac"));
        assert!(
            !args.iter().any(|a| a == "-b:a"),
            "a bitrate on FLAC is meaningless"
        );
    }

    #[test]
    fn gif_output_gets_the_palette_filter() {
        let args = build_args(&job(r"C:\v\clip.mp4", "gif")).unwrap();
        let vf = value_of(&args, "-vf").expect("gif needs a filter chain");
        assert!(vf.contains("palettegen"), "gif without a palette looks terrible");
        assert!(vf.contains("paletteuse"));
        assert!(vf.starts_with("fps="), "framerate must be capped first");
        assert_eq!(value_of(&args, "-loop"), Some("0"));
    }

    #[test]
    fn still_image_output_grabs_exactly_one_frame() {
        let args = build_args(&job(r"C:\v\clip.mp4", "png")).unwrap();
        assert_eq!(value_of(&args, "-frames:v"), Some("1"));
        assert!(args.contains(&"-an".to_string()));
    }

    #[test]
    fn quality_moves_crf_in_the_right_direction() {
        let low = build_args(&job_q(r"C:\v\c.mkv", "mp4", 20)).unwrap();
        let high = build_args(&job_q(r"C:\v\c.mkv", "mp4", 100)).unwrap();
        let low: u32 = value_of(&low, "-crf").unwrap().parse().unwrap();
        let high: u32 = value_of(&high, "-crf").unwrap().parse().unwrap();
        assert!(high < low, "higher quality must mean lower CRF ({high} vs {low})");
    }

    #[test]
    fn metadata_flag_follows_the_option() {
        let keep = build_args(&job(r"C:\v\c.mkv", "mp4")).unwrap();
        assert_eq!(value_of(&keep, "-map_metadata"), Some("0"));

        let strip_job = Job::plan(
            r"C:\v\c.mkv",
            "mp4",
            Options {
                keep_metadata: false,
                ..Options::default()
            },
        )
        .unwrap();
        let stripped = build_args(&strip_job).unwrap();
        assert_eq!(value_of(&stripped, "-map_metadata"), Some("-1"));
    }

    #[test]
    fn the_output_path_is_always_the_final_argument() {
        let j = job(r"C:\v\clip.mkv", "mp4");
        let args = build_args(&j).unwrap();
        assert_eq!(args.last().unwrap(), &j.dst.to_string_lossy().to_string());
    }

    #[test]
    fn resize_produces_an_even_dimensioned_scale_filter() {
        let j = Job::plan(
            r"C:\v\clip.mkv",
            "mp4",
            Options {
                resize: Some(Resize::Fit { w: 1280, h: 720 }),
                ..Options::default()
            },
        )
        .unwrap();
        let args = build_args(&j).unwrap();
        let vf = value_of(&args, "-vf").unwrap();
        assert!(vf.contains("force_divisible_by=2"), "odd sizes break h264");
        assert!(vf.contains("force_original_aspect_ratio=decrease"));
    }

    #[test]
    fn progress_lines_accumulate_into_a_fraction() {
        let mut s = ProgressState::default();
        for line in [
            "frame=120",
            "out_time_us=5000000",
            "total_size=1048576",
            "speed=2.5x",
            "progress=continue",
        ] {
            s.apply(line);
        }
        assert_eq!(s.out_time_us, Some(5_000_000));
        assert_eq!(s.speed, Some(2.5));
        assert_eq!(s.total_size, Some(1_048_576));
        assert!(!s.finished);

        // 5s of a 10s input is half done.
        let f = s.fraction(Some(10.0)).unwrap();
        assert!((f - 0.5).abs() < 1e-6, "expected 0.5, got {f}");
    }

    #[test]
    fn progress_ignores_junk_and_clamps_overshoot() {
        let mut s = ProgressState::default();
        s.apply("out_time_us=N/A");
        assert_eq!(s.out_time_us, None, "N/A must not parse");
        s.apply("this line has no equals sign");
        s.apply("speed=N/A");
        assert_eq!(s.speed, None);

        // FFmpeg can report slightly past the probed duration.
        s.apply("out_time_us=11000000");
        assert_eq!(s.fraction(Some(10.0)), Some(1.0));
    }

    #[test]
    fn progress_end_marker_is_recognised() {
        let mut s = ProgressState::default();
        s.apply("progress=end");
        assert!(s.finished);
    }

    #[test]
    fn fraction_needs_both_a_position_and_a_duration() {
        let mut s = ProgressState::default();
        assert_eq!(s.fraction(Some(10.0)), None, "no position yet");
        s.apply("out_time_us=1000000");
        assert_eq!(s.fraction(None), None, "unknown duration");
        assert_eq!(s.fraction(Some(0.0)), None, "zero duration must not divide");
    }

    #[test]
    fn documents_are_rejected_rather_than_mis_encoded() {
        // Reach past Job::plan, which would refuse this route first.
        let mut j = job(r"C:\v\clip.mp4", "mp3");
        j.target = gyre_formats::by_ext("pdf").unwrap();
        assert!(build_args(&j).is_err());
    }
}
