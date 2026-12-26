//! Tools that need no questions: one click, one result, saved beside the original.

use crate::{ffmpeg, native, pdf, still, tools, Converter};
use anyhow::{anyhow, Context, Result};
use gyre_formats::{by_path, CancelToken, Category, Progress};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quick {
    Compress,
    /// Small enough for chat apps that stop at 10 MB.
    Under10,
    Half,
    Rotate,
    Flip,
    Square,
    StripInfo,
    OnePdf,
    Mute,
    Faster,
    Frame,
    EvenVolume,
    CutSilence,
    Mono,
}

use Quick::*;

const LIMIT: u64 = 10_000_000;

impl Quick {
    pub fn label(self) -> &'static str {
        match self {
            Compress => "Compress",
            Under10 => "Under 10 MB",
            Half => "Half size",
            Rotate => "Rotate",
            Flip => "Mirror",
            Square => "Square",
            StripInfo => "Strip info",
            OnePdf => "One PDF",
            Mute => "Mute",
            Faster => "2x faster",
            Frame => "Take frame",
            EvenVolume => "Even volume",
            CutSilence => "Cut silence",
            Mono => "Mono",
        }
    }

    /// What is added to the file name.
    fn word(self) -> &'static str {
        match self {
            Compress | Under10 => "small",
            Half => "half",
            Rotate => "rotated",
            Flip => "mirrored",
            Square => "square",
            StripInfo => "clean",
            OnePdf => "pages",
            Mute => "muted",
            Faster => "2x",
            Frame => "frame",
            EvenVolume => "even",
            CutSilence => "trimmed",
            Mono => "mono",
        }
    }
}

fn for_one(path: &Path) -> Vec<Quick> {
    let Some(f) = by_path(path) else { return vec![] };
    let av = ffmpeg::Ffmpeg.available();
    match (f.category, f.ext) {
        (Category::Image, "jpg" | "png") => vec![Compress, Half, Rotate, Flip, Square, StripInfo, OnePdf],
        (Category::Image, "bmp" | "tiff" | "tga" | "qoi") => vec![Half, Rotate, Flip, Square, OnePdf],
        (Category::Image, "webp") if av => vec![Compress, Half, Rotate, Flip, Square, OnePdf],
        (Category::Image, "gif") if av => vec![Half, Faster, Frame],
        (Category::Video, _) if av => vec![Compress, Under10, Half, Rotate, Mute, Faster, Frame, StripInfo],
        (Category::Audio, _) if av => vec![Compress, EvenVolume, CutSilence, Mono, Faster, StripInfo],
        _ => vec![],
    }
}

/// Tools that work on every one of these files.
pub fn offered(files: &[PathBuf]) -> Vec<Quick> {
    let mut all = files.first().map(|f| for_one(f)).unwrap_or_default();
    for f in files.iter().skip(1) {
        let theirs = for_one(f);
        all.retain(|q| theirs.contains(q));
    }
    all
}

/// A free name next to the others: `photo half.jpg`, then `photo half (1).jpg`.
pub fn free_name(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    std::iter::once(first.clone())
        .chain((1..4096).map(|n| dir.join(format!("{stem} ({n}).{ext}"))))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// Run a tool on one file and return what it made.
pub fn run(q: Quick, src: &Path, dir: &Path, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<PathBuf> {
    let f = by_path(src).ok_or_else(|| anyhow!("Gyre does not know this kind of file"))?;
    let stem = format!("{} {}", src.file_stem().and_then(|s| s.to_str()).unwrap_or("file"), q.word());
    let to = |ext: &str| free_name(dir, &stem, ext);
    let made = match (f.category, f.ext, q) {
        (_, _, OnePdf) => {
            let dst = to("pdf");
            pdf::write(&[src.to_path_buf()], &dst, sink, cancel).map(|_| dst)
        }
        (Category::Image, "gif", _) => gif(q, src, to(if q == Frame { "png" } else { "gif" }), sink, cancel),
        (Category::Image, ext, StripInfo) => {
            let dst = to(ext);
            strip(src, &dst, ext, sink, cancel).map(|_| dst)
        }
        (Category::Image, ext, _) => image_tool(q, src, to(ext), sink, cancel),
        (Category::Video, ext, _) => {
            let ext = match (q, ext) {
                (Frame, _) => "png",
                (Compress | Under10, _) => "mp4",
                (Mute | StripInfo, e) => e,
                (_, "mkv" | "mov" | "m4v") => ext,
                _ => "mp4",
            };
            video(q, src, to(ext), sink, cancel)
        }
        (Category::Audio, ext, _) => {
            let ext = match (q, ext) {
                (Compress, _) => "mp3",
                (StripInfo, e) => e,
                (_, "wav" | "flac" | "m4a" | "mp3") => ext,
                _ => "mp3",
            };
            audio(q, src, to(ext), sink, cancel)
        }
        _ => Err(anyhow!("{} does not work on this file", q.label())),
    }?;
    if q == Compress {
        let (before, after) = (std::fs::metadata(src)?.len(), std::fs::metadata(&made)?.len());
        if after >= before {
            let _ = std::fs::remove_file(&made);
            return Err(anyhow!("It is already as small as Gyre can make it"));
        }
    }
    Ok(made)
}

fn image_tool(q: Quick, src: &Path, dst: PathBuf, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<PathBuf> {
    let img = native::open(src)?;
    sink(Progress::Running { fraction: 0.4, rate: None, eta: None });
    let (w, h) = (img.width(), img.height());
    let png = dst.extension().is_some_and(|e| e == "png");
    if q == Compress && png {
        // 256 well chosen colours, the way pngquant does it
        let vf = "split[a][b];[a]palettegen=reserve_transparent=1[p];[b][p]paletteuse=dither=sierra2_4a";
        return filter(src, dst, vf, &["-frames:v", "1", "-update", "1"], sink, cancel);
    }
    let out = match q {
        Compress => img,
        Half => img.resize_exact((w / 2).max(1), (h / 2).max(1), image::imageops::FilterType::Lanczos3),
        Rotate => img.rotate90(),
        Flip => img.fliph(),
        Square => {
            let s = w.min(h);
            img.crop_imm((w - s) / 2, (h - s) / 2, s, s)
        }
        _ => return Err(anyhow!("{} does not work on images", q.label())),
    };
    still::save(&out, &dst, if q == Compress { 72 } else { 93 }, sink, cancel)?;
    Ok(dst)
}

/// Remove what cameras and phones write into a photo: place, device, time. Pixels stay exactly the same when possible.
fn strip(src: &Path, dst: &Path, ext: &str, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<()> {
    use image::ImageDecoder;
    let bytes = std::fs::read(src)?;
    let turned = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()?
        .into_decoder()
        .and_then(|mut d| d.orientation())
        .is_ok_and(|o| o != image::metadata::Orientation::NoTransforms);
    let clean = match ext {
        "jpg" if !turned => strip_jpeg(&bytes),
        "png" if !turned => strip_png(&bytes),
        _ => None,
    };
    match clean {
        Some(b) => Ok(std::fs::write(dst, b)?),
        None => still::save(&native::open(src)?, dst, 95, sink, cancel),
    }
}

fn strip_jpeg(b: &[u8]) -> Option<Vec<u8>> {
    if !b.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let (mut out, mut i) = (b[..2].to_vec(), 2);
    loop {
        if *b.get(i)? != 0xFF {
            return None;
        }
        let kind = *b.get(i + 1)?;
        if kind == 0xFF {
            i += 1;
            continue;
        }
        if kind == 0xDA {
            // picture data. Drop anything glued on after the end, such as a motion photo's video.
            let rest = &b[i..];
            let end = rest.windows(2).position(|w| w == [0xFF, 0xD9]).map_or(rest.len(), |e| e + 2);
            out.extend(&rest[..end]);
            return Some(out);
        }
        let len = u16::from_be_bytes([*b.get(i + 2)?, *b.get(i + 3)?]) as usize + 2;
        let part = b.get(i..i + len)?;
        // keep colour profiles (APP2 ICC) and Adobe's colour note (APP14): the picture looks wrong without them
        let info = matches!(kind, 0xE1..=0xEF | 0xFE) && !part[4..].starts_with(b"ICC_PROFILE") && kind != 0xEE;
        if !info {
            out.extend(part);
        }
        i += len;
    }
}

fn strip_png(b: &[u8]) -> Option<Vec<u8>> {
    let (mut out, mut i) = (b.get(..8)?.to_vec(), 8);
    while i < b.len() {
        let len = u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize;
        let part = b.get(i..i.checked_add(len)?.checked_add(12)?)?;
        if !matches!(&part[4..8], b"eXIf" | b"tEXt" | b"iTXt" | b"zTXt" | b"tIME") {
            out.extend(part);
        }
        if &part[4..8] == b"IEND" {
            return Some(out);
        }
        i += len + 12;
    }
    None
}

fn filter(src: &Path, dst: PathBuf, vf: &str, more: &[&str], sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<PathBuf> {
    let mut a = ffmpeg::common_args(src);
    if !vf.is_empty() {
        a.extend(["-vf".into(), vf.into()]);
    }
    a.extend(more.iter().map(|s| s.to_string()));
    a.push(dst.to_string_lossy().into_owned());
    ffmpeg::run(a, src, &dst, sink, cancel).map(|o| o.out)
}

fn gif(q: Quick, src: &Path, dst: PathBuf, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<PathBuf> {
    const COLOURS: &str = "split[a][b];[a]palettegen[p];[b][p]paletteuse=dither=bayer";
    match q {
        Half => filter(src, dst, &format!("scale=iw/2:-1:flags=lanczos,{COLOURS}"), &["-loop", "0"], sink, cancel),
        Faster => filter(src, dst, &format!("setpts=PTS/2,{COLOURS}"), &["-loop", "0"], sink, cancel),
        _ => filter(src, dst, "", &["-frames:v", "1", "-update", "1"], sink, cancel),
    }
}

const X264: [&str; 10] = ["-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-movflags", "+faststart", "-c:a", "aac"];
const EVEN: &str = "pad=ceil(iw/2)*2:ceil(ih/2)*2";

fn has_sound(src: &Path) -> bool {
    let Some(p) = tools::find(tools::Tool::Ffprobe) else { return true };
    tools::hidden_command(p)
        .args(["-v", "error", "-select_streams", "a", "-show_entries", "stream=index", "-of", "csv=p=0"])
        .arg(src)
        .output()
        .map(|o| !o.stdout.trim_ascii().is_empty())
        .unwrap_or(true)
}

fn video(q: Quick, src: &Path, dst: PathBuf, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<PathBuf> {
    let with = |more: &[&'static str]| -> Vec<&'static str> { X264.iter().copied().chain(more.iter().copied()).collect() };
    match q {
        Compress => {
            let vf = format!("scale='min(1920,iw)':-2:flags=lanczos,{EVEN}");
            filter(src, dst, &vf, &with(&["-crf", "28", "-b:a", "128k"]), sink, cancel)
        }
        Under10 => under_10(src, dst, sink, cancel),
        Half => filter(src, dst, &format!("scale=iw/2:ih/2:flags=lanczos,{EVEN}"), &with(&["-crf", "21", "-b:a", "192k"]), sink, cancel),
        Rotate => filter(src, dst, &format!("transpose=1,{EVEN}"), &with(&["-crf", "20", "-b:a", "192k"]), sink, cancel),
        Mute => filter(src, dst, "", &["-map", "0:v", "-c", "copy", "-an"], sink, cancel),
        Faster => {
            let mut more = with(&["-crf", "21"]);
            if has_sound(src) {
                more.extend(["-af", "atempo=2"]);
            }
            filter(src, dst, &format!("setpts=PTS/2,{EVEN}"), &more, sink, cancel)
        }
        Frame => filter(src, dst, "thumbnail=60", &["-frames:v", "1", "-update", "1", "-an"], sink, cancel),
        StripInfo => filter(src, dst, "", &["-map", "0", "-c", "copy", "-map_metadata", "-1", "-map_chapters", "-1"], sink, cancel),
        _ => Err(anyhow!("{} does not work on video", q.label())),
    }
}

/// Pick a bitrate that fits, then check the result, because encoders only aim for it.
fn under_10(src: &Path, dst: PathBuf, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<PathBuf> {
    let secs = ffmpeg::probe_duration(src).context("could not read how long the video is")?;
    let mut aim = LIMIT as f64 * 0.94;
    for _ in 0..3 {
        let total = aim * 8.0 / 1000.0 / secs;
        let sound = if total > 500.0 { 128.0 } else { 64.0 };
        let picture = total - sound;
        if picture < 40.0 {
            return Err(anyhow!("This video is too long to fit in 10 MB"));
        }
        let tall = match picture as u32 { 0..=250 => 360, 251..=700 => 480, 701..=2200 => 720, _ => 1080 };
        let vf = format!("scale=-2:'min({tall},ih)':flags=lanczos,{EVEN}");
        let (rate, peak, buffer, audio) = (format!("{picture:.0}k"), format!("{:.0}k", picture * 1.2), format!("{:.0}k", picture * 2.0), format!("{sound:.0}k"));
        let mut more = X264.to_vec();
        more.extend(["-b:v", &rate, "-maxrate", &peak, "-bufsize", &buffer, "-b:a", &audio]);
        filter(src, dst.clone(), &vf, &more, sink, cancel)?;
        let size = std::fs::metadata(&dst)?.len();
        if size <= LIMIT {
            return Ok(dst);
        }
        aim *= LIMIT as f64 / size as f64 * 0.95;
    }
    let _ = std::fs::remove_file(&dst);
    Err(anyhow!("Could not fit this video in 10 MB"))
}

fn audio(q: Quick, src: &Path, dst: PathBuf, sink: &mut dyn FnMut(Progress), cancel: &CancelToken) -> Result<PathBuf> {
    let af = match q {
        Compress => return filter(src, dst, "", &["-vn", "-c:a", "libmp3lame", "-b:a", "96k"], sink, cancel),
        StripInfo => return filter(src, dst, "", &["-map", "0:a", "-c", "copy", "-map_metadata", "-1"], sink, cancel),
        EvenVolume => "loudnorm=I=-16:TP=-1.5:LRA=11",
        CutSilence => "silenceremove=start_periods=1:start_threshold=-50dB,areverse,silenceremove=start_periods=1:start_threshold=-50dB,areverse",
        Mono => "aformat=channel_layouts=mono",
        Faster => "atempo=2",
        _ => return Err(anyhow!("{} does not work on sound", q.label())),
    };
    let rate: &[&str] = if dst.extension().is_some_and(|e| e == "wav" || e == "flac") { &[] } else { &["-b:a", "192k"] };
    let more: Vec<&str> = ["-vn", "-ar", "48000", "-af", af].into_iter().chain(rate.iter().copied()).collect();
    filter(src, dst, "", &more, sink, cancel)
}
