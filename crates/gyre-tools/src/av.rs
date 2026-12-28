//! Video, moving pictures and sound, through FFmpeg.

use crate::helper::{self, Helper};
use crate::kind::{ext_of, usual, Kind};
use crate::paint::{self, Style};
use crate::recipe::{number, Step};
use crate::{pic, prefs, svg, win, Cx, Temp, To};
use anyhow::{anyhow, bail, Result};
use gyre_engines::tools::{self, Tool};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// What is inside a file.
#[derive(Debug, Clone, Default)]
pub struct Probe {
    pub seconds: f64,
    /// As it is shown, after the note about turning it.
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub picture: Option<String>,
    pub sound: Option<String>,
    pub rate: u32,
    pub channels: u32,
    pub subs: Vec<(String, String)>,
    pub cover: bool,
    pub hdr: bool,
    /// The file says itself how its colours are stored.
    pub matrix: bool,
    pub alpha: bool,
    pub tags: Vec<(String, String)>,
    pub bits: u64,
}

pub fn probe(src: &Path) -> Result<Probe> {
    helper::need(Helper::Ffmpeg)?;
    let exe = tools::find(Tool::Ffprobe).ok_or_else(|| anyhow!("no ffprobe"))?;
    let out = tools::hidden_command(exe).args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"]).arg(src).output()?;
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let num = |v: &Value| v.as_str().and_then(|s| s.parse::<f64>().ok()).or(v.as_f64()).unwrap_or(0.0);
    let rate = |v: &Value| v.as_str().and_then(|s| s.split_once('/')).and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?)).filter(|v| v.is_finite()).unwrap_or(0.0);
    let mut p = Probe { seconds: num(&v["format"]["duration"]), bits: num(&v["format"]["bit_rate"]) as u64, ..Default::default() };
    for s in v["streams"].as_array().into_iter().flatten() {
        match s["codec_type"].as_str() {
            Some("video") if s["disposition"]["attached_pic"] == 1 => p.cover = true,
            Some("video") if p.picture.is_none() => {
                p.picture = Some(text(&s["codec_name"]));
                p.width = num(&s["width"]) as u32;
                p.height = num(&s["height"]) as u32;
                p.fps = match (rate(&s["avg_frame_rate"]), rate(&s["r_frame_rate"])) { (a, _) if a > 0.5 && a < 1000.0 => a, (_, r) => r };
                p.hdr = matches!(s["color_transfer"].as_str(), Some("smpte2084" | "arib-std-b67"));
                p.matrix = s["color_space"].as_str().is_some_and(|c| c != "unknown");
                p.alpha = s["pix_fmt"].as_str().is_some_and(|f| f.contains("bgra") || f.contains("rgba") || f.contains("yuva") || f == "pal8" || f == "ya8") || s["tags"]["alpha_mode"] == "1";
                let turn = s["side_data_list"].as_array().into_iter().flatten().map(|d| num(&d["rotation"])).find(|r| *r != 0.0).unwrap_or(0.0);
                if (turn.abs() as i64 / 90) % 2 == 1 {
                    std::mem::swap(&mut p.width, &mut p.height);
                }
                if p.seconds == 0.0 {
                    p.seconds = num(&s["duration"]);
                }
            }
            Some("audio") if p.sound.is_none() => {
                p.sound = Some(text(&s["codec_name"]));
                p.rate = num(&s["sample_rate"]) as u32;
                p.channels = num(&s["channels"]) as u32;
            }
            Some("subtitle") => p.subs.push((text(&s["codec_name"]), text(&s["tags"]["language"]))),
            _ => {}
        }
    }
    for t in [&v["format"]["tags"], &v["streams"][0]["tags"]] {
        for (k, v) in t.as_object().into_iter().flatten() {
            if !p.tags.iter().any(|t| t.0.eq_ignore_ascii_case(k)) {
                p.tags.push((k.clone(), text(v)));
            }
        }
    }
    if p.picture.is_none() && p.sound.is_none() {
        bail!("There is no picture or sound in this file");
    }
    Ok(p)
}

fn s(v: impl ToString) -> String {
    v.to_string()
}
fn words(t: &str) -> Vec<String> {
    t.split_whitespace().map(String::from).collect()
}
fn path(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Run FFmpeg in a folder. `args` holds the inputs and options; the output comes last.
fn go(args: &[String], dst: &Path, seconds: f64, dir: Option<&Path>, cx: Cx) -> Result<()> {
    if prefs::on("video.read") {
        // NVDEC on NVIDIA, D3D11 on others. Every frame has to come back from the card, so this only helps a weak processor
        let mut fast = Vec::with_capacity(args.len() + 4);
        let mut any = false;
        for (i, a) in args.iter().enumerate() {
            if a == "-i" && args.get(i + 1).is_some_and(|f| matches!(ext_of(Path::new(f)).as_str(), "mp4" | "mkv" | "mov" | "m4v" | "webm" | "avi" | "ts" | "mts" | "m2ts")) {
                fast.extend([s("-hwaccel"), s(if win::nvidia() { "cuda" } else { "d3d11va" })]);
                any = true;
            }
            fast.push(a.clone());
        }
        // whatever it chokes on, the processor can read
        if any && (go_on(&fast, dst, seconds, dir, cx).is_ok() || cx.cancel.is_cancelled()) {
            return cx.go_on();
        }
    }
    go_on(args, dst, seconds, dir, cx)
}

fn go_on(args: &[String], dst: &Path, seconds: f64, dir: Option<&Path>, cx: Cx) -> Result<()> {
    helper::need(Helper::Ffmpeg)?;
    let exe = tools::find(Tool::Ffmpeg).ok_or_else(|| anyhow!("no ffmpeg"))?;
    let mut c = tools::hidden_command(exe);
    c.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-progress", "pipe:1", "-stats_period", "0.15", "-y"]).args(args);
    // a bare name belongs to the folder it runs in, everything else is meant from here
    let dst = &if dir.is_some() && dst.parent().is_some_and(|p| !p.as_os_str().is_empty()) { full(dst) } else { dst.to_path_buf() };
    c.arg(dst);
    if let Some(d) = dir {
        c.current_dir(d);
    }
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    // both pipes have to be emptied, or a chatty run would wait for ever
    let err = child.stderr.take().map(|mut e| std::thread::spawn(move || {
        let mut t = Vec::new();
        let _ = e.read_to_end(&mut t);
        String::from_utf8_lossy(&t).into_owned()
    }));
    let mut state = gyre_engines::ffmpeg::ProgressState::default();
    let mut stopped = false;
    for line in BufReader::new(child.stdout.take().ok_or_else(|| anyhow!("no output"))?).lines().map_while(Result::ok) {
        if cx.cancel.is_cancelled() {
            let _ = child.kill();
            stopped = true;
            break;
        }
        state.apply(&line);
        if let Some(f) = state.fraction((seconds > 0.0).then_some(seconds)) {
            (cx.say)(f);
        }
    }
    let ok = child.wait()?.success();
    let err = err.and_then(|e| e.join().ok()).unwrap_or_default();
    // a frame pattern such as %05d.png is no file of its own
    let made = path(dst).contains('%') || std::fs::metadata(dst).is_ok_and(|m| m.len() > 0);
    if stopped || !ok || !made {
        let _ = std::fs::remove_file(dst);
        if stopped {
            bail!("Cancelled");
        }
        let line = err.lines().rev().find(|l| !l.trim().is_empty() && !l.contains("Conversion failed")).unwrap_or("FFmpeg gave no result").trim();
        bail!("{}", line.rsplit("] ").next().unwrap_or(line));
    }
    Ok(())
}

pub(crate) const EVEN: &str = "crop=trunc(iw/2)*2:trunc(ih/2)*2";
pub(crate) const SDR: &str = "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p";
const PALETTE: &str = "split[pa][pb];[pa]palettegen=stats_mode=diff[pp];[pb][pp]paletteuse=dither=sierra2_4a:diff_mode=rectangle";

/// `bleep 3-4.5 10-11`: a tone in place of the sound between these times.
/// Several times, written as `3-4.5 8-9`.
fn spans(st: &Step) -> Vec<(f64, f64)> {
    st.args.iter().filter_map(|a| a.split_once('-')).filter_map(|(a, b)| Some((number(a)?, number(b)?))).filter(|(a, b)| b > a).collect()
}

/// What stays when these times are taken out, for FFmpeg, and how long that is.
fn without(st: &Step, len: f64) -> Result<(String, f64)> {
    let mut v = spans(st);
    if v.is_empty() {
        v.push(span(st, len)?);
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut left, mut at) = (len, 0.0f64);
    for (a, b) in &v {
        left -= (b.min(len) - a.max(at)).max(0.0);
        at = at.max(*b);
    }
    if len > 0.0 && left < 0.04 {
        bail!("Nothing would be left");
    }
    Ok((format!("not({})", v.iter().map(|(a, b)| format!("gte(t,{a:.3})*lt(t,{:.3})", b - 0.001)).collect::<Vec<_>>().join("+")), left))
}

fn bleep(st: &Step, rate: impl std::fmt::Display, len: f64) -> Result<String> {
    let spans = spans(st);
    if spans.is_empty() {
        bail!("Say when to bleep, such as 3-4.5");
    }
    let on = spans.iter().map(|(a, b)| format!("between(t,{a},{b})")).collect::<Vec<_>>().join("+");
    Ok(format!("[0:a:0]volume=0:enable='{on}'[v];sine=f=1000:r={rate}:d={len:.3},volume=0.35,volume=0:enable='not({on})'[b];[v][b]amix=inputs=2:duration=first:normalize=0[out]"))
}

/// One small picture of a film, quickly.
pub fn small_at(src: &Path, seconds: f64, high: u32) -> Result<image::DynamicImage> {
    let t = Temp::new()?;
    let out = t.0.join("a.png");
    let never = crate::CancelToken::new();
    let cx = Cx { say: &|_| {}, cancel: &never };
    go(&[s("-ss"), format!("{:.3}", seconds.max(0.0)), s("-i"), path(src), s("-frames:v"), s("1"), s("-update"), s("1"), s("-an"), s("-vf"), format!("scale=-2:{high}")], &out, 0.0, None, cx)?;
    Ok(image::open(out)?)
}

/// How loud a sound is over its time, in `n` steps from 0 to 1.
pub fn peaks(src: &Path, n: usize) -> Result<Vec<f32>> {
    let exe = tools::find(Tool::Ffmpeg).ok_or_else(|| anyhow!("no ffmpeg"))?;
    let out = tools::hidden_command(exe).args(["-v", "error", "-nostdin", "-i"]).arg(src).args(["-map", "0:a:0", "-ac", "1", "-ar", "4000", "-f", "s16le", "-"]).output()?;
    let v: Vec<f32> = out.stdout.chunks_exact(2).map(|b| (i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).abs()).collect();
    if v.is_empty() {
        bail!("There is no sound");
    }
    let n = n.min(v.len());
    Ok((0..n).map(|i| v[i * v.len() / n..((i + 1) * v.len() / n).max(i * v.len() / n + 1)].iter().copied().fold(0.0, f32::max)).collect())
}

/// A table of colours for FFmpeg.
fn cube(f: impl Fn([f32; 3]) -> [f32; 3]) -> String {
    const N: usize = 33;
    let mut o = format!("LUT_3D_SIZE {N}\n");
    for i in 0..N * N * N {
        let c = f([i % N, i / N % N, i / N / N].map(|v| v as f32 / (N - 1) as f32)).map(|v| v.clamp(0.0, 1.0));
        o += &format!("{:.6} {:.6} {:.6}\n", c[0], c[1], c[2]);
    }
    o
}

/// The container an edited video keeps.
fn keeps(ext: &str) -> &str {
    match ext {
        "mp4" | "m4v" | "mov" | "mkv" | "webm" | "gif" => ext,
        _ => "mp4",
    }
}

/// Encoder settings for a container. `crf` is for H.264; lower is better.
fn encode(ext: &str, crf: u32, draft: bool) -> Vec<String> {
    let crf = match prefs::get("video.quality").as_str() { _ if draft => 12, "small" => crf + 4, "best" => crf.saturating_sub(4), _ => crf };
    if ext != "gif" && ext != "webm" && !draft && prefs::get("video.encoder") == "gpu" {
        if let Some(card) = card() {
            return words(&format!("{card} -pix_fmt yuv420p -c:a aac -b:a 224k {}", if ext == "mkv" { "" } else { "-movflags +faststart" }).replace("CRF", &s(crf)));
        }
    }
    words(&match ext {
        "gif" => "-loop 0".into(),
        "webm" => format!("-c:v libvpx-vp9 -crf {} -b:v 0 -deadline good -cpu-used 4 -row-mt 1 -pix_fmt yuv420p -c:a libopus -b:a 160k", crf + 11),
        _ => format!("-c:v libx264 -preset {} -crf {crf} -pix_fmt yuv420p -c:a aac -b:a 224k {}", if draft { "ultrafast" } else { "fast" }, if ext == "mkv" { "" } else { "-movflags +faststart" }),
    })
}

/// How the graphics card of this PC encodes, if it can.
fn card() -> Option<&'static str> {
    static CARD: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();
    *CARD.get_or_init(|| {
        let exe = tools::find(Tool::Ffmpeg)?;
        ["-c:v h264_nvenc -preset p5 -rc vbr -cq CRF -b:v 0", "-c:v h264_amf -quality quality -rc cqp -qp_i CRF -qp_p CRF -qp_b CRF", "-c:v h264_qsv -preset medium -global_quality CRF"].into_iter().find(|c| {
            // a name in the list is no promise, so try it on a few empty pictures
            tools::hidden_command(&exe).args(["-v", "error", "-f", "lavfi", "-i", "color=s=640x360:d=0.2", "-pix_fmt", "yuv420p"]).args(words(&c.replace("CRF", "24"))).args(["-f", "null", "-"]).stdin(Stdio::null()).output().is_ok_and(|o| o.status.success())
        })
    })
}

/// One pass over a file with filters for picture and sound, keeping its kind.
struct Pass<'a> {
    src: &'a Path,
    p: &'a Probe,
    to: &'a To,
    before: Vec<String>,
    more: Vec<PathBuf>,
    /// The whole graph when it is more than a chain; it starts at `[0:v]` and ends without a label.
    vf: String,
    af: String,
    crf: u32,
    extra: Vec<String>,
    /// How long the result is, compared to the source.
    length: f64,
    dir: Option<&'a Path>,
    /// Some filters crash FFmpeg inside a larger graph.
    alone: bool,
}

impl<'a> Pass<'a> {
    fn new(src: &'a Path, p: &'a Probe, to: &'a To) -> Self {
        Pass { src, p, to, before: vec![], more: vec![], vf: String::new(), af: String::new(), crf: 19, extra: vec![], length: 1.0, dir: None, alone: false }
    }
    fn run(self, cx: Cx) -> Result<PathBuf> {
        let ext = ext_of(self.src);
        let ext = keeps(&ext).to_string();
        self.run_as(&ext, cx)
    }
    fn run_as(self, ext: &str, cx: Cx) -> Result<PathBuf> {
        let dst = self.to.file(ext);
        let mut a = self.before.clone();
        a.extend([s("-i"), path(self.src)]);
        for m in &self.more {
            a.extend([s("-i"), path(m)]);
        }
        let sound = self.p.sound.is_some() && ext != "gif" && !self.extra.iter().any(|e| e == "-an");
        if self.p.picture.is_some() {
            let mut vf = self.vf.clone();
            let mut add = |f: &str| vf += &if vf.is_empty() { f.to_string() } else { format!(",{f}") };
            if ext == "gif" {
                add(PALETTE);
            } else {
                add(EVEN);
            }
            let vf = if self.p.hdr && ext != "gif" { format!("{SDR},{vf}") } else { vf };
            let graph = if vf.starts_with('[') { vf } else { format!("[0:v:0]{vf}") };
            a.extend(if self.alone { vec![s("-vf"), graph.trim_start_matches("[0:v:0]").into(), s("-map"), s("0:v:0")] } else { vec![s("-filter_complex"), format!("{graph}[vout]"), s("-map"), s("[vout]")] });
            if sound {
                a.extend(words("-map 0:a:0"));
            }
        } else {
            a.extend(words("-map 0:a:0"));
        }
        if sound && !self.af.is_empty() {
            a.extend([s("-af"), self.af.clone()]);
        }
        a.extend(encode(ext, self.crf, self.to.draft));
        a.extend(self.extra.clone());
        go(&a, &dst, self.p.seconds * self.length, self.dir, cx)?;
        Ok(dst)
    }
}

pub(crate) fn tempo(k: f64) -> String {
    let (mut k, mut v) = (k, Vec::new());
    while k > 2.0 {
        v.push(s("atempo=2"));
        k /= 2.0;
    }
    while k < 0.5 {
        v.push(s("atempo=0.5"));
        k *= 2.0;
    }
    v.push(format!("atempo={k:.5}"));
    v.join(",")
}

/// Do one step to a video or a GIF. `None` when the step is not one of these.
pub fn step(src: &Path, st: &Step, to: &To, cx: Cx) -> Result<Option<Vec<PathBuf>>> {
    let a0 = st.arg(0);
    let ext = ext_of(src);
    let gif = keeps(&ext) == "gif";
    const KNOWN: &str = " compress resize rotate mirror flip crop trim cut speed reverse boomerang loop smooth slow sound subs lut look frame meme caption overlay pictures clean denoise gray fade steady upscale adjust hide straighten bleep stamp split motion ";
    if !KNOWN.contains(&format!(" {} ", st.verb)) {
        return Ok(None);
    }
    let p = probe(src)?;
    let (w, h) = (p.width, p.height);
    let pass = Pass::new(src, &p, to);
    let one = |v: PathBuf| Ok(Some(vec![v]));
    let vf = |f: &str| Pass { vf: f.into(), ..Pass::new(src, &p, to) }.run(cx);
    match st.verb.as_str() {
        "rotate" | "mirror" | "flip" => {
            let how = if st.verb == "rotate" { a0 } else { st.verb.as_str() };
            one(vf(match how {
                "" | "right" | "90" => "transpose=1",
                "left" | "-90" | "270" => "transpose=2",
                "half" | "180" | "down" => "hflip,vflip",
                "mirror" => "hflip",
                "flip" => "vflip",
                _ => bail!("Gyre does not know the direction \"{how}\""),
            })?)
        }
        "resize" => {
            // `1080p` is the shorter side, as people say it
            let (nw, nh) = match a0.strip_suffix('p').and_then(number) {
                Some(n) => {
                    let k = n / w.min(h).max(1) as f64;
                    ((w as f64 * k).round() as u32, (h as f64 * k).round() as u32)
                }
                None => paint::size_for(w, h, a0, !paint::into(st).is_empty())?,
            };
            // nearly every film format wants even numbers
            let even = |n: u32| if gif { n.max(2) } else { (n / 2 * 2).max(2) };
            let (nw, nh) = (even(nw), even(nh));
            let (inside, over) = (format!("scale={nw}:{nh}:force_original_aspect_ratio=decrease:flags=lanczos"), format!("scale={nw}:{nh}:force_original_aspect_ratio=increase:flags=lanczos,crop={nw}:{nh}"));
            one(vf(&match (paint::into(st), paint::behind(st)) {
                ("fill", _) => over,
                ("pad", "blur") => format!("split[a][b];[a]{over},gblur=sigma={:.1},eq=brightness=-0.12[c];[b]{inside}[d];[c][d]overlay=(W-w)/2:(H-h)/2", nw.min(nh) as f32 / 26.0),
                ("pad", c) => format!("{inside},pad={nw}:{nh}:(ow-iw)/2:(oh-ih)/2:color={}", match c { "white" => "white".into(), c if c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit()) => format!("0x{}", &c[1..]), _ => "black".to_string() }),
                _ => format!("scale={nw}:{nh}:flags=lanczos"),
            })?)
        }
        "crop" => {
            let f = match a0 {
                "" | "square" => s("crop='min(iw,ih)':'min(iw,ih)'"),
                "circle" => s("crop='min(iw,ih)':'min(iw,ih)',format=rgba,geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='255*lte(hypot(X-W/2+.5,Y-H/2+.5),W/2)'"),
                "trim" => black_bars(src, &p, cx)?,
                t if t.contains(':') => {
                    let (x, y) = t.split_once(':').unwrap_or_default();
                    let k = number(x).unwrap_or(0.0) / number(y).unwrap_or(0.0);
                    if !k.is_finite() || k <= 0.0 {
                        bail!("\"{t}\" is not a shape");
                    }
                    if w as f64 / h as f64 > k { format!("crop=ih*{k:.6}:ih") } else { format!("crop=iw:iw/{k:.6}") }
                }
                t => {
                    let v: Vec<&str> = t.split(',').collect();
                    let [x, y, cw, ch] = v[..] else { bail!("\"{t}\" is not a way to crop") };
                    let get = |t: &str, all: u32| number(t).map(|n| if t.ends_with('%') { n / 100.0 * all as f64 } else { n }.round().max(0.0) as u32).ok_or_else(|| anyhow!("\"{t}\" is not a number"));
                    let (x, y) = (get(x, w)?.min(w - 2), get(y, h)?.min(h - 2));
                    format!("crop={}:{}:{x}:{y}", get(cw, w)?.clamp(2, w - x), get(ch, h)?.clamp(2, h - y))
                }
            };
            one(vf(&f)?)
        }
        "trim" => {
            let (from, upto) = span(st, p.seconds)?;
            one(Pass { before: vec![s("-ss"), format!("{from:.3}"), s("-to"), format!("{upto:.3}")], crf: 17, length: (upto - from) / p.seconds.max(0.01), ..pass }.run(cx)?)
        }
        "cut" => {
            let (sel, left) = without(st, p.seconds)?;
            one(Pass { length: left / p.seconds.max(0.01), vf: format!("select='{sel}',setpts=N/FRAME_RATE/TB"), af: format!("aselect='{sel}',asetpts=N/SR/TB"), crf: 17, ..pass }.run(cx)?)
        }
        "speed" => {
            let k = st.num(0).filter(|k| (0.05..=20.0).contains(k)).ok_or_else(|| anyhow!("Speeds go from 0.05 to 20"))?;
            let fps = if gif { format!(",fps={:.3}", (p.fps * k).clamp(5.0, 50.0)) } else if k > 1.0 { format!(",fps={:.3}", p.fps.clamp(5.0, 60.0)) } else { String::new() };
            one(Pass { vf: format!("setpts=PTS/{k}{fps}"), af: tempo(k), length: 1.0 / k, ..pass }.run(cx)?)
        }
        "reverse" => one(reverse(src, &p, to, cx)?),
        "boomerang" => {
            if p.seconds > 20.0 {
                bail!("A boomerang needs a video of 20 seconds or less");
            }
            one(Pass { vf: s("split[fa][fb];[fb]reverse[fr];[fa][fr]concat=n=2:v=1:a=0"), extra: if gif { vec![] } else { vec![s("-an")] }, length: 2.0, ..pass }.run(cx)?)
        }
        "loop" => {
            let n = st.num_or(0, 3.0).clamp(1.0, 100.0) as u32;
            let dst = to.file(keeps(&ext));
            if gif {
                // how often a GIF plays is a note inside it
                let plays = if a0 == "forever" || a0.is_empty() { 0 } else if a0 == "once" { -1 } else { n as i32 - 1 };
                go(&[words("-i"), vec![path(src)], words(&format!("-c copy -loop {plays}"))].concat(), &dst, p.seconds, None, cx)?;
            } else {
                let mut a = vec![s("-stream_loop"), s(n.saturating_sub(1)), s("-i"), path(src)];
                a.extend(if keeps(&ext) == ext { words("-c copy") } else { encode("mp4", 19, to.draft) });
                go(&a, &dst, p.seconds * n as f64, None, cx)?;
            }
            one(dst)
        }
        "smooth" => one(crate::frames::smooth(src, &p, a0, 1.0, to, cx)?),
        "slow" => one(crate::frames::smooth(src, &p, "", st.num_or(0, 2.0).clamp(1.0, 16.0), to, cx)?),
        "upscale" => one(crate::frames::upscale_film(src, &p, st, to, cx)?),
        "sound" => sound(src, &p, st, to, cx).map(|v| Some(vec![v])),
        "subs" => subs(src, &p, st, to, cx).map(|v| Some(vec![v])),
        "lut" => {
            let t = Temp::new()?;
            std::fs::copy(a0, t.0.join("l.cube")).map_err(|_| anyhow!("The look file is not there"))?;
            one(Pass { vf: s("lut3d=l.cube"), dir: Some(&t.0), src: &full(src), ..pass }.run(cx)?)
        }
        "look" | "gray" | "denoise" => match if st.verb == "look" { a0 } else { st.verb.as_str() } {
            "gray" | "bw" => one(vf("hue=s=0")?),
            "denoise" => one(vf("hqdn3d=4:3:7:5")?),
            "sharpen" => one(vf("unsharp=5:5:0.8:3:3:0.4")?),
            "slog3" => {
                let t = Temp::new()?;
                std::fs::write(t.0.join("l.cube"), slog3())?;
                one(Pass { vf: s("lut3d=l.cube"), dir: Some(&t.0), src: &full(src), ..pass }.run(cx)?)
            }
            "steady" => one(steady(src, &p, to, cx)?),
            _ => bail!("Gyre does not know the look \"{a0}\""),
        },
        "steady" => one(steady(src, &p, to, cx)?),
        // the sliders of the editor become a table of colours, so a film looks like the picture they were set on
        "adjust" => {
            let look = paint::Look::read(st);
            let t = Temp::new()?;
            std::fs::write(t.0.join("l.cube"), cube(|c| look.at(c)))?;
            let dark = if look.vignette > 0.0 { format!(",vignette=a={:.4}", look.vignette as f64 / 100.0 * 0.95) } else { String::new() };
            one(Pass { vf: format!("lut3d=l.cube{dark}"), dir: Some(&t.0), src: &full(src), ..pass }.run(cx)?)
        }
        "hide" => {
            let (spots, brush, how) = (paint::spots(st, w, h), paint::named(st, "brush"), paint::covering(st));
            if spots.is_empty() && brush.is_none() { bail!("Say where, such as 10,20,30,5") }
            let back = if how == paint::Cover::Pixels { "neighbor" } else { "bilinear" };
            let t = Temp::new()?;
            // white where the brush was, and the covered film shows only there; the same for what it brought back
            let b = brush.map(|f| paint::drawn(f, (w, h))).transpose()?;
            let mask = |name: &str, how: &dyn Fn(f32, f32) -> f32| -> Result<bool> {
                let Some(b) = &b else { return Ok(false) };
                let m = image::GrayImage::from_fn(w, h, |x, y| { let p = b.get_pixel(x, y).0; image::Luma([(how(p[0] as f32 / 255.0, p[1] as f32 / 255.0) * 255.0).min(255.0) as u8]) });
                m.save(t.0.join(name))?;
                Ok(m.iter().any(|v| *v > 0))
            };
            let (on, off) = (mask("on.png", &|g, a| g * a * 1.7)?, !spots.is_empty() && mask("off.png", &|g, a| (1.0 - g) * a)?);
            let (mut g, mut at) = if off { (s("[0:v:0]split[was][now];"), s("now")) } else { (String::new(), s("0:v:0")) };
            for (i, a) in spots.iter().enumerate() {
                let (x, y) = ((a.x.max(0.0) as u32).min(w - 2), (a.y.max(0.0) as u32).min(h - 2));
                let (aw, ah) = ((a.w.ceil() as u32).clamp(2, w - x), (a.h.ceil() as u32).clamp(2, h - y));
                if how == paint::Cover::Solid {
                    g += &format!("[{at}]drawbox={x}:{y}:{aw}:{ah}:color=0x0c0c0e:t=fill[h{i}];");
                } else {
                    let k = 6.0 / aw.max(ah) as f64;
                    let few = |v: u32| ((v as f64 * k).round() as u32).max(1);
                    g += &format!("[{at}]split[a{i}][b{i}];[b{i}]crop={aw}:{ah}:{x}:{y}:exact=1,scale={}:{}:flags=area,scale={aw}:{ah}:flags={back}[c{i}];[a{i}][c{i}]overlay={x}:{y}[h{i}];", few(aw), few(ah));
                }
                at = format!("h{i}");
            }
            if off {
                g += &format!("movie=off.png,format=gray[om];[was]format=yuva444p[oo];[oo][om]alphamerge[ob];[{at}][ob]overlay=0:0[kept];");
                at = s("kept");
            }
            if on {
                let (nx, ny) = paint::blocks(w, h, paint::coarse(st));
                let covered = if how == paint::Cover::Solid { s("drawbox=0:0:iw:ih:color=0x0c0c0e:t=fill") } else { format!("scale={nx}:{ny}:flags=area,scale={w}:{h}:flags={back}") };
                g += &format!("movie=on.png,format=gray[m];[{at}]split[u][v];[v]{covered},format=yuva444p[x];[x][m]alphamerge[y];[u][y]overlay=0:0[z];");
                at = s("z");
            }
            one(Pass { vf: format!("{g}[{at}]null"), dir: Some(&t.0), src: &full(src), ..pass }.run(cx)?)
        }
        "straighten" => {
            let (sn, cs) = st.num_or(0, 0.0).to_radians().sin_cos();
            let (wf, hf) = (w as f64, h as f64);
            // zoomed in until no empty corner shows
            let zoom = ((wf * cs.abs() + hf * sn.abs()) / wf).max((wf * sn.abs() + hf * cs.abs()) / hf);
            one(vf(&format!("scale=iw*{zoom:.5}:ih*{zoom:.5}:flags=lanczos,rotate={:.6}:ow={w}:oh={h}:bilinear=1", st.num_or(0, 0.0).to_radians()))?)
        }
        "bleep" => {
            if p.sound.is_none() { bail!("This video has no sound") }
            let dst = to.file(keeps(&ext));
            let a = [words("-i"), vec![path(src), s("-filter_complex"), bleep(st, p.rate, p.seconds)?], words("-map 0:v? -map [out] -c:v copy"), if keeps(&ext) == "webm" { words("-c:a libopus -b:a 160k") } else { words("-c:a aac -b:a 224k") }].concat();
            go(&a, &dst, p.seconds, None, cx)?;
            one(dst)
        }
        "fade" => {
            let n = st.num_or(0, 1.0).clamp(0.1, p.seconds / 2.0);
            let end = p.seconds - n;
            one(Pass { vf: format!("fade=t=in:d={n},fade=t=out:st={end:.3}:d={n}"), af: format!("afade=t=in:d={n},afade=t=out:st={end:.3}:d={n}"), ..pass }.run(cx)?)
        }
        "frame" | "meme" | "caption" | "overlay" | "stamp" => one(decorate(src, &p, st, to, cx)?),
        "split" => pieces(src, &p, st, to, cx).map(Some),
        "motion" => one(motion(src, &p, to, cx)?),
        "pictures" => pictures(src, &p, st, to, cx).map(Some),
        "clean" => {
            let ext = if gif { "gif" } else { &ext };
            let dst = to.file(ext);
            go(&[words("-i"), vec![path(src)], words("-map 0 -c copy -map_metadata -1 -map_metadata:s:v -1 -map_metadata:s:a -1 -map_chapters -1 -fflags +bitexact")].concat(), &dst, p.seconds, None, cx)
                .or_else(|_| go(&[words("-i"), vec![path(src)], words("-map 0:v? -map 0:a? -c copy -map_metadata -1 -map_chapters -1")].concat(), &dst, p.seconds, None, cx))?;
            one(dst)
        }
        "compress" => one(compress(src, &p, st, to, cx)?),
        _ => Ok(None),
    }
}

/// A path that still works when the program runs in another folder.
fn full(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.into())
}

/// `trim 3 12.5`, `trim start 3`, `trim end 5`, with times as 1:30 or seconds. `-5` counts from the end.
fn span(st: &Step, len: f64) -> Result<(f64, f64)> {
    let at = |t: &str| -> Result<f64> {
        let v = match t { "" | "end" => len, "start" => 0.0, t => number(t).ok_or_else(|| anyhow!("\"{t}\" is not a time"))? };
        Ok(if v < 0.0 { len + v } else { v })
    };
    let (a, b) = match st.arg(0) {
        // `trim last 10` keeps the last ten seconds, `trim first 10` the first ten
        "last" => (len - st.num_or(1, 10.0), len),
        "first" => (0.0, st.num_or(1, 10.0)),
        t => (at(if t.is_empty() { "start" } else { t })?, at(st.arg(1))?),
    };
    let (a, b) = (a.max(0.0), if len > 0.0 { b.min(len) } else { b });
    if b - a < 0.02 {
        bail!("There is nothing between these times");
    }
    Ok((a, b))
}

fn black_bars(src: &Path, p: &Probe, cx: Cx) -> Result<String> {
    cx.go_on()?;
    let exe = tools::find(Tool::Ffmpeg).ok_or_else(|| anyhow!("no ffmpeg"))?;
    let out = tools::hidden_command(exe).args(["-hide_banner", "-nostdin", "-ss", &s(p.seconds * 0.2), "-i"]).arg(src).args(["-t", "12", "-vf", "cropdetect=24:2:0", "-an", "-f", "null", "-"]).output()?;
    let t = String::from_utf8_lossy(&out.stderr);
    let f = t.lines().rev().find_map(|l| l.split("crop=").nth(1)).ok_or_else(|| anyhow!("No border was found"))?.trim().to_string();
    if f.starts_with(&format!("{}:{}:", p.width, p.height)) {
        bail!("There is no border to cut");
    }
    Ok(format!("crop={f}"))
}

fn reverse(src: &Path, p: &Probe, to: &To, cx: Cx) -> Result<PathBuf> {
    // turning a film around needs all of it in memory, so a long one goes piece by piece
    let room = 1.5e9 / (p.width.max(1) as f64 * p.height.max(1) as f64 * 1.5 * p.fps.max(1.0));
    let each = room.clamp(1.0, 12.0);
    if p.seconds <= each {
        return Pass { vf: s("reverse"), af: s("areverse"), ..Pass::new(src, p, to) }.run(cx);
    }
    let t = Temp::new()?;
    let n = (p.seconds / each).ceil() as usize;
    let mut list = String::new();
    for i in (0..n).rev() {
        let say = |f: f32| (cx.say)(((n - 1 - i) as f32 + f) / n as f32 * 0.95);
        let out = t.0.join(format!("{i}.mkv"));
        let mut a = vec![s("-ss"), format!("{:.4}", i as f64 * each), s("-t"), format!("{each:.4}"), s("-i"), path(src)];
        a.extend([s("-vf"), format!("{}reverse,{EVEN}", if p.hdr { format!("{SDR},") } else { String::new() }), s("-af"), s("areverse")]);
        a.extend(words("-map 0:v:0 -map 0:a:0? -c:v libx264 -preset fast -crf 18 -pix_fmt yuv420p -c:a pcm_s16le"));
        go(&a, &out, each, None, Cx { say: &say, cancel: cx.cancel })?;
        list += &format!("file '{i}.mkv'\n");
    }
    std::fs::write(t.0.join("list.txt"), list)?;
    let ext = ext_of(src);
    let dst = to.file(match keeps(&ext) { "webm" | "gif" => "mp4", e => e });
    go(&words("-f concat -safe 0 -i list.txt -c:v copy -c:a aac -b:a 224k -movflags +faststart"), &full(&dst), p.seconds, Some(&t.0), Cx { say: &|_| {}, cancel: cx.cancel })?;
    Ok(dst)
}

fn steady(src: &Path, p: &Probe, to: &To, cx: Cx) -> Result<PathBuf> {
    let t = Temp::new()?;
    let src = full(src);
    let half = |f: f32| (cx.say)(f * 0.4);
    let first = go(&[words("-i"), vec![path(&src)], words("-vf vidstabdetect=shakiness=6:result=t.trf -an -f null")].concat(), Path::new("-"), p.seconds, Some(&t.0), Cx { say: &half, cancel: cx.cancel });
    // there is no file to find after a dry run, so look at what it wrote instead
    cx.go_on()?;
    let f = if t.0.join("t.trf").exists() { "vidstabtransform=input=t.trf:smoothing=20:zoom=2:optzoom=1,unsharp=5:5:0.4:3:3:0.2" } else { drop(first); "deshake" };
    let rest = |f: f32| (cx.say)(0.4 + f * 0.6);
    Pass { vf: f.into(), dir: Some(&t.0), alone: true, ..Pass::new(&src, p, &To { dir: full(&to.dir), ..to.clone() }) }.run(Cx { say: &rest, cancel: cx.cancel })
}

// ---------- words, frames and drawings on moving pictures ----------

/// The picture at a moment, as FFmpeg shows it.
pub fn picture_at(src: &Path, seconds: f64, cx: Cx) -> Result<image::DynamicImage> {
    let t = Temp::new()?;
    let out = t.0.join("a.png");
    let p = probe(src)?;
    let mut a = vec![s("-ss"), format!("{:.3}", seconds.max(0.0)), s("-i"), path(src)];
    if p.hdr {
        a.extend([s("-vf"), s(SDR)]);
    }
    a.extend(words("-frames:v 1 -update 1 -an"));
    go(&a, &out, 0.0, None, cx).or_else(|_| go(&[words("-i"), vec![path(src)], words("-frames:v 1 -update 1 -an")].concat(), &out, 0.0, None, cx))?;
    Ok(image::open(out)?)
}

/// What happens to the picture on the front of a song.
pub enum Cover { Keep, Gone, New(PathBuf) }

/// New words for a file. Picture and sound are copied as they are.
pub fn tag(src: &Path, kind: Kind, meta: &[(String, String)], cover: &Cover, dst: &Path, cx: Cx) -> Result<()> {
    let p = probe(src)?;
    let ext = ext_of(src);
    let mut a = vec![s("-i"), path(src)];
    if let Cover::New(c) = cover { a.extend([s("-i"), path(c)]); }
    if kind == Kind::Audio {
        a.extend(words("-map 0:a"));
        match cover { Cover::Keep if p.cover => a.extend(words("-map 0:v")), Cover::New(_) => a.extend(words("-map 1:v")), _ => {} }
    } else {
        a.extend(words("-map 0"));
        match cover { Cover::Gone if p.cover => a.extend(words("-map -0:v:disp:attached_pic")), Cover::New(_) => { if p.cover { a.extend(words("-map -0:v:disp:attached_pic")); } a.extend(words("-map 1:v")); } _ => {} }
    }
    a.extend(words("-c copy -map_metadata 0"));
    if matches!(cover, Cover::New(_)) { a.extend(words(if kind == Kind::Audio { "-disposition:v:0 attached_pic -metadata:s:v:0 title=Cover -metadata:s:v:0 comment=Cover" } else { "-disposition:v:1 attached_pic" })); }
    else if kind == Kind::Audio && p.cover && matches!(cover, Cover::Keep) { a.extend(words("-disposition:v:0 attached_pic")); }
    for (k, v) in meta {
        a.extend([s("-metadata"), format!("{k}={v}")]);
        // these keep their words with the sound itself
        if matches!(ext.as_str(), "ogg" | "oga" | "opus" | "spx") { a.extend([s("-metadata:s:a:0"), format!("{k}={v}")]); }
    }
    if ext == "mp3" { a.extend(words("-id3v2_version 3 -write_id3v1 1")); }
    if matches!(ext.as_str(), "mp4" | "m4a" | "m4v" | "mov" | "m4b") { a.extend(words("-movflags +faststart+use_metadata_tags")); if meta.iter().all(|m| SOUND_MP4.contains(&m.0.as_str())) { let i = a.len() - 1; a[i] = s("+faststart"); } }
    go(&a, dst, p.seconds, None, cx)
}
/// The words every MP4 player knows.
const SOUND_MP4: &[&str] = &["title", "artist", "album", "album_artist", "date", "track", "genre", "comment"];

/// Several shorter films out of one: `split 30` for thirty seconds each, `split half`, `split 3 parts`, `split 25mb`.
fn pieces(src: &Path, p: &Probe, st: &Step, to: &To, cx: Cx) -> Result<Vec<PathBuf>> {
    if p.seconds < 0.2 { bail!("This is too short to split"); }
    let n = st.num(0);
    let long = match (st.arg(0), n) {
        ("half", _) => p.seconds / 2.0,
        (_, Some(n)) if st.arg(1).starts_with("part") => p.seconds / n.round().clamp(2.0, 500.0),
        // a little under it, as no two pieces weigh the same
        (t, Some(n)) if t.to_ascii_lowercase().ends_with('b') => p.seconds * (n * 0.9 / src.metadata()?.len().max(1) as f64),
        (_, Some(n)) if n >= 0.2 => n,
        _ => bail!("Say how long each part is, such as 30 or 1:30"),
    };
    if long >= p.seconds * 0.995 { bail!("It is shorter than one part already"); }
    let count = (p.seconds / long - 0.02).ceil().max(2.0);
    if count > 2000.0 { bail!("That would be more than 2000 parts"); }
    let ext = ext_of(src);
    let gif = keeps(&ext) == "gif";
    let sound = p.picture.is_none();
    let dir = to.folder("parts")?;
    let wide = count.to_string().len();
    for i in 0..count as usize {
        cx.go_on()?;
        let say = |f: f32| (cx.say)((i as f32 + f) / count as f32);
        let cx = Cx { say: &say, cancel: cx.cancel };
        let (from, len) = (i as f64 * long, long.min(p.seconds - i as f64 * long));
        let to = To { dir: dir.clone(), stem: format!("{} {:0wide$}", to.stem, i + 1), word: String::new(), draft: to.draft };
        if sound {
            // sound can be cut anywhere without making it anew
            let dst = to.file(&ext);
            go(&[vec![s("-ss"), format!("{from:.3}"), s("-t"), format!("{len:.3}"), s("-i"), path(src)], words("-map 0:a -c copy")].concat(), &dst, len, None, cx)?;
        } else {
            Pass { before: vec![s("-ss"), format!("{from:.3}"), s("-t"), format!("{len:.3}")], crf: 17, length: len / p.seconds, ..Pass::new(src, p, &to) }.run_as(if gif { "gif" } else { keeps(&ext) }, cx)?;
        }
    }
    Ok(vec![dir])
}

/// A photo that moves out of a film: its best picture with the film behind it.
fn motion(src: &Path, p: &Probe, to: &To, cx: Cx) -> Result<PathBuf> {
    let t = Temp::new()?;
    let few = To { dir: t.0.clone(), stem: s("a"), word: String::new(), draft: false };
    let still = pictures(src, p, &Step { verb: s("pictures"), args: vec![s("best")] }, &few, cx)?;
    let film = if ext_of(src) == "mp4" { src.to_path_buf() } else { crate::av::to(src, Kind::Video, "mp4", &Step { verb: s("to"), args: vec![s("mp4")] }, &few, cx)? };
    let jpg = pic::jpg(&image::open(&still[0])?, 93)?;
    let dst = to.file("jpg");
    std::fs::write(&dst, crate::motion::make(&jpg, &std::fs::read(film)?)?)?;
    Ok(dst)
}

fn decorate(src: &Path, p: &Probe, st: &Step, to: &To, cx: Cx) -> Result<PathBuf> {
    let t = Temp::new()?;
    let top = t.0.join("top.png");
    let (w, h) = (p.width, p.height);
    let vf = match st.verb.as_str() {
        "meme" => {
            svg::draw(&svg::meme(w, h, st.arg(0), st.arg(1), paint::named(st, "size").and_then(|n| n.parse().ok()).unwrap_or(1.0)), w, h)?.save(&top)?;
            s("[0:v:0][1:v]overlay=format=auto")
        }
        "caption" => {
            let blank = image::DynamicImage::new_rgba8(w, h);
            let band = paint::caption(&blank, st.arg(0))?;
            let (nh, up) = (band.height(), band.height() - h);
            band.save(&top)?;
            format!("[0:v:0]format=rgba,pad={w}:{nh}:0:{up}[u];[u][1:v]overlay=format=auto")
        }
        "frame" => {
            let mut look = Style::read(st);
            look.hole = true;
            let first = picture_at(src, 0.0, cx)?;
            let (fw, fh, x, y) = paint::frame_place(w, h, &look);
            paint::frame(&first, &look).save(&top)?;
            format!("[0:v:0]format=rgba,pad={fw}:{fh}:{x}:{y}:color=black@0[u];[u][1:v]overlay=format=auto")
        }
        "stamp" => {
            paint::stamp(&image::DynamicImage::new_rgba8(w, h), st)?.save(&top)?;
            s("[0:v:0][1:v]overlay=format=auto")
        }
        // a clear picture of the same size, drawn in the editor
        _ => {
            std::fs::copy(st.arg(0), &top).map_err(|_| anyhow!("The drawing is not there"))?;
            let (x, y, tw, th) = paint::over_place(image::image_dimensions(&top)?, w, h);
            format!("[1:v]scale={tw}:{th}[d];[0:v:0][d]overlay={x}:{y}:format=auto")
        }
    };
    Pass { vf, more: vec![top], ..Pass::new(src, p, to) }.run(cx)
}

fn pictures(src: &Path, p: &Probe, st: &Step, to: &To, cx: Cx) -> Result<Vec<PathBuf>> {
    let still = |ss: f64| -> Result<Vec<PathBuf>> {
        let dst = to.file("png");
        picture_at(src, ss, cx)?.save(&dst)?;
        Ok(vec![dst])
    };
    let sdr = if p.hdr { format!("{SDR},") } else { String::new() };
    let many = |vf: String, name: &str| -> Result<Vec<PathBuf>> {
        let d = to.folder(name)?;
        go(&[words("-i"), vec![path(src), s("-vf"), format!("{sdr}{vf}")], words("-fps_mode vfr -an")].concat(), &d.join(format!("{} %04d.png", to.stem.replace('%', "%%"))), p.seconds, None, cx)?;
        Ok(vec![d])
    };
    match st.arg(0) {
        "first" => still(0.0),
        "middle" => still(p.seconds / 2.0),
        "last" => still((p.seconds - 1.5 / p.fps.max(1.0)).max(0.0)),
        "" | "best" => {
            let dst = to.file("png");
            go(&[words("-i"), vec![path(src), s("-vf"), format!("{sdr}thumbnail=60")], words("-frames:v 1 -update 1 -an")].concat(), &dst, 0.0, None, cx)?;
            Ok(vec![dst])
        }
        "every" => many(format!("fps=1/{}", st.num_or(1, 1.0).clamp(0.01, 3600.0)), "pictures"),
        "all" => many(s("null"), "frames"),
        "scenes" => many(s("select='eq(n,0)+gt(scene,0.3)'"), "scenes"),
        "sheet" => {
            let dst = to.file("jpg");
            let n = 16.0;
            go(&[words("-i"), vec![path(src), s("-vf"), format!("{sdr}fps={:.6}:round=up,scale=480:-2:flags=lanczos,tile=4x4:padding=8:margin=8:color=white", n / p.seconds.max(0.1))], words("-frames:v 1 -update 1 -q:v 3 -an")].concat(), &dst, 0.0, None, cx)?;
            Ok(vec![dst])
        }
        t => still(number(t).ok_or_else(|| anyhow!("Gyre does not know the moment \"{t}\""))?),
    }
}

// ---------- subtitles ----------

fn subs(src: &Path, p: &Probe, st: &Step, to: &To, cx: Cx) -> Result<PathBuf> {
    let t = Temp::new()?;
    let ext = ext_of(src);
    let text = |file: &str| -> Result<PathBuf> {
        let f = Path::new(file);
        let to = t.0.join(if ext_of(f) == "ass" { "s.ass" } else { "s.srt" });
        if matches!(ext_of(f).as_str(), "srt" | "ass") {
            std::fs::write(&to, crate::text::read(f)?)?;
        } else {
            std::fs::write(&to, crate::subs::convert(&crate::text::read(f)?, &ext_of(f), "srt")?)?;
        }
        Ok(to)
    };
    match st.arg(0) {
        "take" => {
            let i = st.num_or(1, 1.0).max(1.0) as usize - 1;
            let (codec, _) = p.subs.get(i).ok_or_else(|| anyhow!("There are no subtitles in this video"))?;
            if matches!(codec.as_str(), "hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle") {
                bail!("These subtitles are pictures, not text");
            }
            let dst = to.file(if codec == "ass" { "ass" } else { "srt" });
            go(&[words("-i"), vec![path(src)], words(&format!("-map 0:s:{i}"))].concat(), &dst, p.seconds, None, cx)?;
            Ok(dst)
        }
        "write" => {
            let words = whisper(src, p, st.arg(1), cx)?;
            let dst = to.file("srt");
            std::fs::write(&dst, words)?;
            Ok(dst)
        }
        "add" => {
            let f = if st.arg(1).is_empty() { t.0.join("s.srt") } else { text(st.arg(1))? };
            if st.arg(1).is_empty() {
                std::fs::write(&f, whisper(src, p, "", cx)?)?;
            }
            let ext = match ext.as_str() { "mkv" | "mp4" | "mov" | "m4v" => ext.as_str(), "webm" => "webm", _ => "mkv" };
            let dst = to.file(ext);
            let codec = match ext { "mkv" => "copy", "webm" => "webvtt", _ => "mov_text" };
            go(&[words("-i"), vec![path(src), s("-i"), path(&f)], words(&format!("-map 0:v -map 0:a? -map 1:0 -c copy -c:s {codec} -disposition:s:0 default"))].concat(), &dst, p.seconds, None, cx)?;
            Ok(dst)
        }
        _ => {
            // burn them in
            let f = if st.arg(1).is_empty() {
                let f = t.0.join("s.srt");
                let say = |v: f32| (cx.say)(v * 0.5);
                std::fs::write(&f, whisper(src, p, "", Cx { say: &say, cancel: cx.cancel })?)?;
                f
            } else {
                text(st.arg(1))?
            };
            let look = if ext_of(&f) == "ass" { s("subtitles=s.ass") } else { s("subtitles=s.srt:force_style='FontName=Segoe UI Semibold,FontSize=20,Outline=1.4,Shadow=0,MarginV=24'") };
            let src = full(src);
            Pass { vf: look, dir: Some(&t.0), ..Pass::new(&src, p, &To { dir: full(&to.dir), ..to.clone() }) }.run(cx)
        }
    }
}

/// What is said, as SRT. All of it happens on this PC.
pub fn whisper(src: &Path, p: &Probe, language: &str, cx: Cx) -> Result<String> {
    let exe = helper::need(Helper::Whisper)?;
    if p.sound.is_none() {
        bail!("There is no sound in this file");
    }
    let t = Temp::new()?;
    go(&[words("-i"), vec![path(src)], words("-vn -ac 1 -ar 16000 -c:a pcm_s16le")].concat(), &t.0.join("a.wav"), p.seconds, None, Cx { say: &|f| (cx.say)(f * 0.05), cancel: cx.cancel })?;
    let model = helper::model_file(Helper::Whisper)?;
    if prefs::get("speech.device") != "cpu" && win::nvidia() && helper::is_ready(Helper::CudaSpeech) {
        match hear(&helper::need(Helper::CudaSpeech)?, &model, &t.0, language, cx) {
            // an old driver or a full card: the processor can always do it
            Err(_) if !cx.cancel.is_cancelled() => {}
            r => return r,
        }
    }
    hear(&exe, &model, &t.0, language, cx)
}

/// Let whisper listen to `a.wav` in this folder.
fn hear(exe: &Path, model: &Path, dir: &Path, language: &str, cx: Cx) -> Result<String> {
    let cores = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(2, 12));
    let mut c = tools::hidden_command(exe);
    c.current_dir(dir).arg("-m").arg(model);
    let own = prefs::get("speech.language");
    c.args(["-f", "a.wav", "-l", if language.is_empty() { &own } else { language }, "-osrt", "-of", "out", "-pp", "-np", "-t", &s(cores), "-ml", &s(prefs::num("speech.line") as u32), "-sow"]);
    if prefs::on("speech.english") {
        c.arg("-tr");
    }
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?;
    for line in BufReader::new(child.stderr.take().ok_or_else(|| anyhow!("no output"))?).lines().map_while(Result::ok) {
        if cx.cancel.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Cancelled");
        }
        if let Some(v) = line.split("progress =").nth(1).and_then(|v| v.trim().trim_end_matches('%').parse::<f32>().ok()) {
            (cx.say)(0.05 + v / 100.0 * 0.95);
        }
    }
    let well = child.wait()?.success();
    let out = std::fs::read_to_string(dir.join("out.srt")).unwrap_or_default();
    if !well && out.trim().is_empty() {
        bail!("Whisper stopped");
    }
    if out.trim().is_empty() {
        bail!("No words were heard");
    }
    // a pause sometimes becomes a line with nothing but a full stop
    let mut cues = crate::subs::read(&out, "srt");
    let n = cues.len();
    cues.retain(|c| c.text.chars().any(|c| c.is_alphanumeric() || c == '♪'));
    if cues.is_empty() { bail!("No words were heard") }
    if cues.len() < n { crate::subs::write(&cues, "srt") } else { Ok(out) }
}

// ---------- sound of a video ----------

fn sound(src: &Path, p: &Probe, st: &Step, to: &To, cx: Cx) -> Result<PathBuf> {
    let ext = ext_of(src);
    let ext = if keeps(&ext) == ext { ext } else { s("mkv") };
    let with = |a: Vec<String>, len: f64| -> Result<PathBuf> {
        let dst = to.file(&ext);
        go(&a, &dst, len, None, cx)?;
        Ok(dst)
    };
    let codec = if ext == "webm" { "libopus" } else { "aac" };
    if !matches!(st.arg(0), "replace" | "mix" | "mute") && p.sound.is_none() {
        bail!("There is no sound in this video");
    }
    match st.arg(0) {
        "mute" => with([words("-i"), vec![path(src)], words("-map 0:v -map 0:s? -c copy -an")].concat(), p.seconds),
        "take" => {
            let f = if st.arg(1).is_empty() { "mp3" } else { st.arg(1) };
            audio_to(src, p, f, &Step::default(), to, cx)
        }
        "replace" => with([words("-i"), vec![path(src), s("-i"), st.arg(1).into()], words(&format!("-map 0:v:0 -map 1:a:0 -c:v copy -c:a {codec} -b:a 224k -shortest"))].concat(), p.seconds),
        "mix" if p.sound.is_none() => with([words("-i"), vec![path(src), s("-i"), st.arg(1).into()], words(&format!("-map 0:v:0 -map 1:a:0 -c:v copy -c:a {codec} -b:a 224k -shortest"))].concat(), p.seconds),
        "mix" => with([words("-i"), vec![path(src), s("-i"), st.arg(1).into(), s("-filter_complex"), s("[1:a]volume=0.5[m];[0:a][m]amix=inputs=2:duration=first:normalize=0,alimiter=limit=0.97[a]")], words(&format!("-map 0:v:0 -map [a] -c:v copy -c:a {codec} -b:a 224k"))].concat(), p.seconds),
        how => {
            let f = sound_filter(how, st.arg(1), p)?.ok_or_else(|| anyhow!("Gyre does not know the sound step \"{how}\""))?;
            with([words("-i"), vec![path(src), s("-af"), f], words(&format!("-map 0:v -map 0:a:0 -c:v copy -c:a {codec} -b:a 224k"))].concat(), p.seconds)
        }
    }
}

/// Filters that change sound but not its length.
fn sound_filter(how: &str, arg: &str, p: &Probe) -> Result<Option<String>> {
    let rate = p.rate.max(8000);
    let by = number(arg);
    Ok(Some(match how {
        "louder" => format!("volume={}dB,alimiter=limit=0.97:level=0", by.unwrap_or(6.0)),
        "quieter" => format!("volume=-{}dB", by.unwrap_or(6.0)),
        "volume" => format!("volume={}dB,alimiter=limit=0.97:level=0", by.unwrap_or(0.0)),
        "even" => format!("loudnorm=I=-16:TP=-1.5:LRA=11,aresample={rate}"),
        "clean" => s("highpass=f=75,afftdn=nr=18:nf=-32:tn=1"),
        "voice" => s("highpass=f=90,afftdn=nr=14:nf=-32:tn=1,equalizer=f=3000:t=q:w=1.2:g=3,acompressor=threshold=-20dB:ratio=3:attack=8:release=160,loudnorm=I=-16:TP=-1.5:LRA=9"),
        "bass" => format!("bass=g={}:f=95:w=0.6,alimiter=limit=0.97:level=0", by.unwrap_or(8.0)),
        "treble" => format!("treble=g={}:f=6500,alimiter=limit=0.97:level=0", by.unwrap_or(5.0)),
        "echo" => s("aecho=0.8:0.85:320|640:0.35|0.18"),
        "reverb" => s("aecho=0.85:0.8:43|71|109|163:0.34|0.27|0.2|0.13,alimiter=limit=0.97:level=0"),
        "phone" => s("highpass=f=350,lowpass=f=3200,volume=4dB,alimiter=limit=0.95:level=0"),
        "robot" => s("afftfilt=real='hypot(re,im)*sin(0)':imag='hypot(re,im)*cos(0)':win_size=512:overlap=0.75"),
        "8d" => s("apulsator=hz=0.12:amount=0.85"),
        "pitch" => {
            let k = 2f64.powf(by.unwrap_or(2.0).clamp(-24.0, 24.0) / 12.0);
            format!("asetrate={:.0},{},aresample={rate}", rate as f64 * k, tempo(1.0 / k))
        }
        "swap" => s("pan=stereo|c0=c1|c1=c0"),
        "bleep" => return Ok(None),
        _ => return Ok(None),
    }))
}

/// Do one step to a sound file.
pub fn audio(src: &Path, st: &Step, to: &To, cx: Cx) -> Result<Option<Vec<PathBuf>>> {
    const KNOWN: &str = " compress trim cut speed reverse loop sound fade silence channels slowed nightcore clean bleep pictures split ";
    if !KNOWN.contains(&format!(" {} ", st.verb)) {
        return Ok(None);
    }
    let p = probe(src)?;
    if p.sound.is_none() {
        bail!("There is no sound in this file");
    }
    let ext = ext_of(src);
    let ext = match ext.as_str() { "mp3" | "wav" | "flac" | "m4a" | "ogg" | "opus" | "aac" | "aiff" | "aif" | "wma" | "ac3" | "wv" => ext.as_str(), _ => "m4a" };
    let rate = p.rate.max(8000) as f64;
    let write = |before: &[String], af: &str, more: &str, len: f64| -> Result<PathBuf> {
        let dst = to.file(ext);
        let mut a = before.to_vec();
        a.extend([s("-i"), path(src)]);
        if !af.is_empty() {
            a.extend([s("-af"), af.into()]);
        }
        a.extend(sound_encode(ext, &p, "", to.draft));
        a.extend(words(more));
        go(&a, &dst, len, None, cx)?;
        Ok(dst)
    };
    let len = p.seconds;
    let one = |v: PathBuf| Ok(Some(vec![v]));
    match st.verb.as_str() {
        "split" => pieces(src, &p, st, to, cx).map(Some),
        "trim" => {
            let (a, b) = span(st, len)?;
            one(write(&[s("-ss"), format!("{a:.3}"), s("-to"), format!("{b:.3}")], "", "", b - a)?)
        }
        "cut" => {
            let (sel, left) = without(st, len)?;
            one(write(&[], &format!("aselect='{sel}',asetpts=N/SR/TB"), "", left)?)
        }
        "speed" => {
            let k = st.num(0).filter(|k| (0.05..=20.0).contains(k)).ok_or_else(|| anyhow!("Speeds go from 0.05 to 20"))?;
            one(write(&[], &tempo(k), "", len / k)?)
        }
        "reverse" => one(write(&[], "areverse", "", len)?),
        "loop" => {
            let n = st.num_or(0, 2.0).clamp(1.0, 100.0);
            one(write(&words(&format!("-stream_loop {}", n as u32 - 1)), "", "", len * n)?)
        }
        "fade" => {
            let n = st.num_or(1, st.num_or(0, 2.0)).clamp(0.05, len / 2.0);
            let (i, o) = (format!("afade=t=in:d={n}"), format!("afade=t=out:st={:.3}:d={n}", len - n));
            one(write(&[], &match st.arg(0) { "in" => i, "out" => o, _ => format!("{i},{o}") }, "", len)?)
        }
        "silence" => one(write(&[], "silenceremove=start_periods=1:start_threshold=-42dB:stop_periods=-1:stop_duration=0.6:stop_threshold=-42dB", "", len)?),
        "slowed" => {
            let k = st.num_or(0, 0.85).clamp(0.4, 1.0);
            one(write(&[], &format!("asetrate={:.0},aresample={rate},aecho=0.85:0.8:47|79|113|171:0.33|0.26|0.2|0.13,bass=g=3:f=90,alimiter=limit=0.97:level=0", rate * k), "", len / k)?)
        }
        "nightcore" => {
            let k = st.num_or(0, 1.25).clamp(1.0, 2.0);
            one(write(&[], &format!("asetrate={:.0},aresample={rate}", rate * k), "", len / k)?)
        }
        "sound" => match st.arg(0) {
            "mix" => bail!("Drop both sounds to mix them"),
            how => {
                let f = sound_filter(how, st.arg(1), &p)?.ok_or_else(|| anyhow!("Gyre does not know the sound step \"{how}\""))?;
                one(write(&[], &f, "", len)?)
            }
        },
        "clean" => {
            // out with the notes, not with the noise
            let dst = to.file(&ext_of(src));
            go(&[words("-i"), vec![path(src)], words("-map 0:a -c copy -map_metadata -1 -map_metadata:s:a -1 -map_chapters -1 -fflags +bitexact")].concat(), &dst, len, None, cx)?;
            one(dst)
        }
        "channels" => match st.arg(0) {
            "" | "mono" => one(write(&[], "", "-ac 1", len)?),
            "stereo" => one(write(&[], "", "-ac 2", len)?),
            "left" => one(write(&[], "pan=mono|c0=c0", "", len)?),
            "right" if p.channels > 1 => one(write(&[], "pan=mono|c0=c1", "", len)?),
            "swap" if p.channels > 1 => one(write(&[], "pan=stereo|c0=c1|c1=c0", "", len)?),
            "split" if p.channels > 1 => {
                let mut v = Vec::new();
                for (i, name) in ["left", "right"].iter().enumerate() {
                    let t = To { word: name.to_string(), ..to.clone() };
                    let dst = t.file(ext);
                    let mut a = vec![s("-i"), path(src), s("-af"), format!("pan=mono|c0=c{i}")];
                    a.extend(sound_encode(ext, &p, "", to.draft));
                    go(&a, &dst, len, None, cx)?;
                    v.push(dst);
                }
                Ok(Some(v))
            }
            "right" | "swap" | "split" => bail!("This sound has only one channel"),
            t => bail!("Gyre does not know the channel \"{t}\""),
        },
        "bleep" => {
            let dst = to.file(ext);
            let mut a = vec![s("-i"), path(src), s("-filter_complex"), bleep(st, rate, len)?, s("-map"), s("[out]")];
            a.extend(unmapped(sound_encode(ext, &p, "", to.draft)));
            go(&a, &dst, len, None, cx)?;
            one(dst)
        }
        "pictures" => {
            let dst = to.file("png");
            go(&[words("-i"), vec![path(src), s("-filter_complex"), s("showwavespic=s=1920x480:colors=#e8e8ee")], words("-frames:v 1 -update 1")].concat(), &dst, len, None, cx)?;
            one(dst)
        }
        "compress" => {
            let max = st.num(0).filter(|m| *m > 1000.0);
            let t = To { word: to.word.clone(), ..to.clone() };
            let speech = p.channels <= 1;
            let kbps = match (max, st.arg(0)) {
                (Some(m), _) => ((m * 8.0 * 0.965 / len.max(0.1) / 1000.0) as u32).clamp(8, 320),
                (_, "light") => 160,
                (_, "strong") => if speech { 32 } else { 64 },
                _ => if speech { 56 } else { 112 },
            };
            let ext = if ext == "opus" || ext == "ogg" { "opus" } else if ext == "m4a" || ext == "aac" { "m4a" } else if kbps < 32 { "opus" } else { "mp3" };
            let dst = t.file(ext);
            let how = match ext {
                "opus" => format!("-c:a libopus -b:a {kbps}k -vbr {}", if max.is_some() { "constrained" } else { "on" }),
                "m4a" => format!("-c:a aac -b:a {kbps}k -movflags +faststart"),
                _ => format!("-c:a libmp3lame -b:a {}k", [320, 256, 224, 192, 160, 128, 112, 96, 80, 64, 56, 48, 40, 32].into_iter().find(|b| *b <= kbps).unwrap_or(32)),
            };
            let low = if kbps < 48 && ext != "opus" { " -ac 1 -ar 24000" } else if kbps < 24 { " -ac 1" } else { "" };
            go(&[words("-i"), vec![path(src)], words(&format!("-vn {how}{low}"))].concat(), &dst, len, None, cx)?;
            if let Some(m) = max {
                if std::fs::metadata(&dst)?.len() as f64 > m {
                    let _ = std::fs::remove_file(&dst);
                    bail!("This sound is too long for that size");
                }
            }
            one(dst)
        }
        _ => Ok(None),
    }
}

/// Encoder settings for a sound format. `how` is a bitrate, `24`, `alac` and the like.
fn sound_encode(ext: &str, p: &Probe, how: &str, draft: bool) -> Vec<String> {
    let kb = number(how).filter(|v| (16.0..=512.0).contains(v)).map(|v| v as u32);
    let cover = if p.cover && matches!(ext, "mp3" | "flac" | "m4a") { "-map 0:a:0 -map 0:v:0 -c:v copy -disposition:v:0 attached_pic " } else { "-map 0:a:0? -vn " };
    let deep = how == "24" || matches!(p.sound.as_deref(), Some("pcm_s24le" | "pcm_s32le" | "pcm_f32le" | "pcm_s24be"));
    let how = match ext {
        "mp3" => match kb { Some(k) => format!("-c:a libmp3lame -b:a {k}k -id3v2_version 3"), None if draft => "-c:a libmp3lame -b:a 320k -id3v2_version 3".into(), None => "-c:a libmp3lame -q:a 1 -id3v2_version 3".into() },
        "wav" => if deep { "-c:a pcm_s24le".into() } else { "-c:a pcm_s16le".into() },
        "flac" => if how == "24" { "-c:a flac -sample_fmt s32 -bits_per_raw_sample 24".into() } else { s("-c:a flac") },
        "m4a" if how == "alac" => s("-c:a alac"),
        "m4a" | "m4r" | "m4b" | "mp4" => format!("-c:a aac -b:a {}k", kb.unwrap_or(256)),
        "aac" => format!("-c:a aac -b:a {}k -f adts", kb.unwrap_or(256)),
        "ogg" => format!("-c:a libvorbis {}", kb.map_or(s("-q:a 7"), |k| format!("-b:a {k}k"))),
        "opus" => format!("-c:a libopus -b:a {}k", kb.unwrap_or(160)),
        "aiff" | "aif" => if deep { "-c:a pcm_s24be".into() } else { "-c:a pcm_s16be".into() },
        "wma" => format!("-c:a wmav2 -b:a {}k", kb.unwrap_or(192)),
        "ac3" => format!("-c:a ac3 -b:a {}k", kb.unwrap_or(448)),
        "mp2" => format!("-c:a mp2 -b:a {}k", kb.unwrap_or(256)),
        "au" => s("-c:a pcm_s16be"),
        "caf" => s("-c:a pcm_s16le"),
        "wv" => s("-c:a wavpack"),
        "amr" => s("-c:a libopencore_amrnb -ar 8000 -ac 1 -b:a 12.2k"),
        _ => String::new(),
    };
    words(&format!("{cover}{how}"))
}

/// The same settings for a stream that is chosen elsewhere.
fn unmapped(v: Vec<String>) -> Vec<String> {
    let mut skip = false;
    v.into_iter().filter(|a| { let out = skip || a == "-map"; skip = a == "-map"; !out }).collect()
}

fn audio_to(src: &Path, p: &Probe, target: &str, st: &Step, to: &To, cx: Cx) -> Result<PathBuf> {
    if p.sound.is_none() {
        bail!("There is no sound in this file");
    }
    if matches!(target, "txt" | "srt" | "vtt") {
        let t = whisper(src, p, st.arg(1), cx)?;
        let dst = to.file(target);
        std::fs::write(&dst, if target == "txt" { crate::subs::prose(&crate::subs::read(&t, "srt")) } else { crate::subs::convert(&t, "srt", target)? })?;
        return Ok(dst);
    }
    let dst = to.file(target);
    let mut a = vec![s("-i"), path(src)];
    let mut len = p.seconds;
    if target == "mp4" {
        // a video needs something to look at: the cover, or the sound itself
        if p.cover {
            a.extend([s("-filter_complex"), s("[0:v:0]loop=-1:1,fps=5,scale=1080:1080:force_original_aspect_ratio=decrease,pad=1080:1080:-1:-1[v]")]);
        } else {
            a.extend([s("-filter_complex"), s("[0:a:0]showwaves=s=1280x720:mode=cline:rate=30:colors=#e9e9ef,format=yuv420p[v]")]);
        }
        a.extend(words("-map [v] -map 0:a:0 -c:v libx264 -preset veryfast -crf 20 -pix_fmt yuv420p -c:a aac -b:a 256k -shortest -movflags +faststart"));
    } else {
        // the same sound in another box needs no new encoding
        let same = match (p.sound.as_deref(), target) { (Some("aac"), "m4a" | "aac") | (Some("mp3"), "mp3") | (Some("opus"), "opus") | (Some("vorbis"), "ogg") | (Some("flac"), "flac") | (Some("ac3"), "ac3") => st.arg(1).is_empty(), _ => false };
        if target == "m4r" {
            len = len.min(st.num(1).unwrap_or(30.0));
            a.extend([s("-t"), s(len)]);
        }
        if same {
            a.extend(words("-map 0:a:0 -vn -c copy"));
        } else {
            a.extend(sound_encode(target, p, st.arg(1), to.draft));
        }
        if target == "m4r" {
            a.extend(words("-f ipod"));
        }
    }
    go(&a, &dst, len, None, cx)?;
    Ok(dst)
}

// ---------- other formats ----------

/// `to mp4 h265 720p`, `to gif small`, `to mp3 320`.
pub fn to(src: &Path, kind: Kind, target: &str, st: &Step, to: &To, cx: Cx) -> Result<PathBuf> {
    let p = probe(src)?;
    let sound_only = matches!(target, "mp3" | "wav" | "flac" | "m4a" | "aac" | "ogg" | "opus" | "aiff" | "wma" | "ac3" | "m4r" | "mp2" | "au" | "caf" | "wv" | "amr" | "txt" | "srt" | "vtt");
    if kind == Kind::Audio || sound_only {
        return audio_to(src, &p, target, st, to, cx);
    }
    let dst = to.file(target);
    let side = st.args.iter().skip(1).find_map(|a| a.strip_suffix('p').and_then(number));
    let scale = side.filter(|n| *n < p.width.min(p.height) as f64).map(|n| {
        let k = n / p.width.min(p.height) as f64;
        format!("scale={}:{}:flags=lanczos,", (p.width as f64 * k / 2.0).round() as u32 * 2, (p.height as f64 * k / 2.0).round() as u32 * 2)
    }).unwrap_or_default();
    let sdr = if p.hdr && !st.has("hdr") { format!("{SDR},") } else { String::new() };
    let mut a = vec![s("-i"), path(src)];
    let (v, au) = (p.picture.as_deref().unwrap_or(""), p.sound.as_deref().unwrap_or("none"));
    let plain = scale.is_empty() && st.args.len() < 2;
    if kind != Kind::Gif && plain {
        // when only the box changes, the picture stays exactly as it was
        let fits = match target {
            "mkv" => true,
            "mp4" | "m4v" => matches!(v, "h264" | "hevc" | "av1") && matches!(au, "aac" | "mp3" | "ac3" | "none"),
            "mov" => matches!(v, "h264" | "hevc" | "prores") && matches!(au, "aac" | "pcm_s16le" | "none"),
            "webm" => matches!(v, "vp8" | "vp9" | "av1") && matches!(au, "opus" | "vorbis" | "none"),
            "ts" => matches!(v, "h264" | "hevc" | "mpeg2video") && matches!(au, "aac" | "ac3" | "mp2" | "mp3" | "none"),
            _ => false,
        };
        if fits {
            let mut b = a.clone();
            b.extend(words(if target == "mkv" { "-map 0:v? -map 0:a? -map 0:s? -c copy" } else { "-map 0:v:0 -map 0:a? -c copy" }));
            if matches!(target, "mp4" | "m4v" | "mov") {
                b.extend(words("-movflags +faststart"));
                if v == "hevc" {
                    b.extend(words("-tag:v hvc1"));
                }
            }
            if go(&b, &dst, p.seconds, None, cx).is_ok() {
                return Ok(dst);
            }
            cx.go_on()?;
        }
    }
    let base = format!("{sdr}{scale}");
    let mut vf = |f: &str| a.extend([s("-filter_complex"), format!("[0:v:0]{base}{f}[v]"), s("-map"), s("[v]"), s("-map"), s("0:a:0?")]);
    let more = match target {
        "gif" => {
            let own = (match prefs::num("gif.width") as u32 { 0 => 100_000, n => n }, prefs::num("gif.fps"), 256, "sierra2_4a");
            let (side, fps, colours, dither) = match st.arg(1) {
                "small" => (360, 12.0, 96, "bayer:bayer_scale=3"),
                "large" | "best" => (1000, 30.0, 256, "sierra2_4a"),
                "smooth" => (own.0, 50.0, 256, "sierra2_4a"),
                _ => own,
            };
            let long = p.width.max(p.height);
            let size = if long > side { if p.width >= p.height { format!("scale={side}:-1:flags=lanczos,") } else { format!("scale=-1:{side}:flags=lanczos,") } } else { String::new() };
            vf(&format!("fps={:.3},{size}split[x][y];[x]palettegen=max_colors={colours}:stats_mode=diff[p];[y][p]paletteuse=dither={dither}:diff_mode=rectangle", fps.min(p.fps.max(1.0))));
            s("-an -loop 0")
        }
        "webp" => {
            vf(&format!("fps={:.3}", p.fps.clamp(1.0, 30.0)));
            format!("-an -c:v libwebp_anim -quality {} -loop 0", if st.has("small") { 55 } else { 78 })
        }
        "apng" => {
            vf(&format!("fps={:.3}", p.fps.clamp(1.0, 30.0)));
            s("-an -c:v apng -plays 0 -f apng")
        }
        "avif" => {
            vf(&format!("fps={:.3},{EVEN}", p.fps.clamp(1.0, 30.0)));
            s("-an -c:v libaom-av1 -crf 32 -b:v 0 -cpu-used 7 -row-mt 1 -pix_fmt yuv420p")
        }
        "png" | "jpg" => {
            // one picture: the one that shows most
            vf(if kind == Kind::Gif { "null" } else { "thumbnail=60" });
            s("-an -frames:v 1 -update 1 -q:v 2")
        }
        "webm" if kind == Kind::Gif => {
            vf(EVEN);
            s("-c:v libvpx-vp9 -crf 30 -b:v 0 -deadline good -cpu-used 4 -row-mt 1 -pix_fmt yuva420p -auto-alt-ref 0")
        }
        "webm" => {
            vf(EVEN);
            if st.has("av1") { s("-c:v libaom-av1 -crf 32 -b:v 0 -cpu-used 7 -row-mt 1 -tiles 2x2 -pix_fmt yuv420p -c:a libopus -b:a 160k") } else { encode("webm", 19, to.draft).join(" ") }
        }
        "avi" => {
            vf(EVEN);
            s("-c:v mpeg4 -vtag xvid -q:v 3 -pix_fmt yuv420p -c:a libmp3lame -b:a 224k")
        }
        "wmv" => {
            vf(EVEN);
            s("-c:v wmv2 -q:v 3 -pix_fmt yuv420p -c:a wmav2 -b:a 192k")
        }
        "mpg" => {
            // MPEG knows only a few frame rates
            let fps = [23.976, 24.0, 25.0, 29.97, 30.0, 50.0, 59.94, 60.0].into_iter().min_by(|a: &f64, b: &f64| (a - p.fps).abs().total_cmp(&(b - p.fps).abs())).unwrap_or(25.0);
            vf(&format!("fps={},{EVEN}", match fps { f if f == 23.976 => s("24000/1001"), f if f == 29.97 => s("30000/1001"), f if f == 59.94 => s("60000/1001"), f => s(f) }));
            s("-c:v mpeg2video -q:v 3 -pix_fmt yuv420p -c:a mp2 -b:a 256k")
        }
        "ogv" => {
            vf(EVEN);
            s("-c:v libtheora -q:v 8 -pix_fmt yuv420p -c:a libvorbis -q:a 6")
        }
        "3gp" => {
            vf(&format!("scale='min(iw,1280)':-2,{EVEN}"));
            s("-c:v libx264 -profile:v baseline -preset fast -crf 23 -pix_fmt yuv420p -c:a aac -b:a 128k -ar 44100 -f 3gp")
        }
        "mov" if st.has("prores") => {
            vf(EVEN);
            s("-c:v prores_ks -profile:v 3 -vendor apl0 -pix_fmt yuv422p10le -c:a pcm_s16le")
        }
        "flv" => {
            vf(EVEN);
            s("-c:v libx264 -preset fast -crf 20 -pix_fmt yuv420p -c:a aac -ar 44100 -b:a 192k")
        }
        "mp4" | "m4v" | "mov" | "mkv" | "ts" => {
            vf(EVEN);
            let end = if matches!(target, "mkv" | "ts") { "" } else { " -movflags +faststart" };
            if st.has("h265") {
                format!("-c:v libx265 -preset fast -crf 24 -tag:v hvc1 -pix_fmt yuv420p -x265-params log-level=error -c:a aac -b:a 192k{end}")
            } else if st.has("av1") {
                format!("{} -pix_fmt yuv420p -c:a aac -b:a 192k{end}", if has_encoder("libsvtav1") { "-c:v libsvtav1 -preset 8 -crf 32" } else { "-c:v libaom-av1 -crf 30 -b:v 0 -cpu-used 7 -row-mt 1 -tiles 2x2" })
            } else {
                encode(target, 19, to.draft).join(" ")
            }
        }
        _ => bail!("Gyre can not turn this into {target}"),
    };
    a.extend(words(&more));
    go(&a, &dst, p.seconds, None, cx)?;
    Ok(dst)
}

fn has_encoder(name: &str) -> bool {
    static LIST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    LIST.get_or_init(|| tools::find(Tool::Ffmpeg).and_then(|e| tools::hidden_command(e).args(["-hide_banner", "-encoders"]).output().ok()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()).contains(name)
}

// ---------- smaller ----------

fn compress(src: &Path, p: &Probe, st: &Step, to: &To, cx: Cx) -> Result<PathBuf> {
    let max = st.num(0).filter(|m| *m > 1000.0);
    let ext = ext_of(src);
    let (w, h) = (p.width as f64, p.height as f64);
    if keeps(&ext) == "gif" {
        let dst = to.file("gif");
        let make = |k: f64, colours: u32, fps: f64, how: &str| -> Result<u64> {
            let vf = format!("fps={fps:.3},scale={:.0}:-1:flags=lanczos,split[x][y];[x]palettegen=max_colors={colours}:stats_mode=diff[p];[y][p]paletteuse=dither={how}:diff_mode=rectangle", (w * k).max(2.0));
            go(&[words("-i"), vec![path(src), s("-filter_complex"), vf], words("-loop 0")].concat(), &dst, p.seconds, None, cx)?;
            Ok(std::fs::metadata(&dst)?.len())
        };
        let fps = p.fps.clamp(1.0, 50.0);
        let Some(max) = max else {
            match st.arg(0) {
                "light" => make(1.0, 192, fps, "bayer:bayer_scale=3")?,
                "strong" => make(0.5, 64, fps.min(12.0), "bayer:bayer_scale=2")?,
                _ => make(0.75, 128, fps.min(20.0), "bayer:bayer_scale=3")?,
            };
            return Ok(dst);
        };
        let (mut k, mut c, mut f) = (1.0, 256, fps);
        for _ in 0..9 {
            let n = make(k, c, f, "bayer:bayer_scale=3")? as f64;
            if n <= max {
                return Ok(dst);
            }
            f = f.min(20.0).max(10.0);
            c = (c / 2).max(64);
            k *= (max / n).sqrt().clamp(0.35, 0.92);
        }
        let _ = std::fs::remove_file(&dst);
        bail!("This GIF can not be made that small");
    }
    let Some(max) = max else {
        let (side, crf) = match st.arg(0) { "light" => (2160.0, 23), "strong" => (720.0, 31), _ => (1080.0, 27) };
        let k = (side / w.min(h)).min(1.0);
        let vf = if k < 1.0 { format!("scale={:.0}:{:.0}:flags=lanczos", w * k, h * k) } else { String::new() };
        return Pass { vf, crf, extra: words(if ext == "webm" { "-b:a 96k" } else { "-b:a 128k" }), ..Pass::new(src, p, to) }.run(cx);
    };
    // two passes at the rate that fits; then look, because encoders only aim for it
    let t = Temp::new()?;
    let src = full(src);
    let to = To { dir: full(&to.dir), ..to.clone() };
    let len = p.seconds.max(0.1);
    let mut all = max * 8.0 * 0.95 / len;
    for round in 0..4 {
        let sound = if p.sound.is_some() { (all * 0.14).clamp(24_000.0, 128_000.0) } else { 0.0 };
        let video = all - sound;
        if video < 24_000.0 {
            bail!("This video is too long for that size");
        }
        // fewer pixels when there are too few bits for them
        let fps = p.fps.clamp(1.0, 60.0).min(if video < 900_000.0 { 30.0 } else { 60.0 });
        let k = (video / (0.055 * w * h * fps)).sqrt().min(1.0);
        let k = (k * w.min(h)).max(144.0) / w.min(h);
        let vf = format!("{}fps={fps:.3},scale={:.0}:{:.0}:flags=lanczos,{EVEN}", if p.hdr { format!("{SDR},") } else { String::new() }, w * k.min(1.0), h * k.min(1.0));
        let dst = to.file("mp4");
        let common = [vec![s("-i"), path(&src), s("-vf"), vf], words(&format!("-map 0:v:0 -c:v libx264 -preset fast -b:v {video:.0} -pix_fmt yuv420p -passlogfile x"))].concat();
        let one = |f: f32| (cx.say)((round as f32 + f * 0.4).min(0.98) / if round == 0 { 1.0 } else { round as f32 + 1.0 });
        let two = |f: f32| (cx.say)((round as f32 + 0.4 + f * 0.6).min(0.98 * (round as f32 + 1.0)) / (round as f32 + 1.0));
        let null = t.0.join("null.mp4");
        go(&[common.clone(), words("-pass 1 -an")].concat(), &null, len, Some(&t.0), Cx { say: &one, cancel: cx.cancel })?;
        go(&[common, words(&format!("-map 0:a:0? -pass 2 -c:a aac -b:a {sound:.0} {} -movflags +faststart", if sound > 0.0 && sound < 48_000.0 { "-ac 1" } else { "" }))].concat(), &dst, len, Some(&t.0), Cx { say: &two, cancel: cx.cancel })?;
        let n = std::fs::metadata(&dst)?.len() as f64;
        if n <= max {
            return Ok(dst);
        }
        let _ = std::fs::remove_file(&dst);
        all *= (max / n) * 0.95;
    }
    bail!("This video can not be made that small")
}

// ---------- several files ----------

/// Put videos one after the other, at the size of the first.
pub fn join(files: &[PathBuf], to: &To, how: &str, cx: Cx) -> Result<PathBuf> {
    let ps = files.iter().map(|f| probe(f)).collect::<Result<Vec<_>>>()?;
    let total: f64 = ps.iter().map(|p| p.seconds).sum();
    let n = files.len();
    let mut a = Vec::new();
    for f in files {
        a.extend([s("-i"), path(f)]);
    }
    if ps.iter().all(|p| p.picture.is_none()) {
        let ext = ext_of(&files[0]);
        let ext = if matches!(ext.as_str(), "mp3" | "wav" | "flac" | "m4a" | "ogg" | "opus") { ext.as_str() } else { "mp3" };
        let g = match how {
            "mix" => format!("{}amix=inputs={n}:duration=longest:normalize=0,alimiter=limit=0.97:level=0", (0..n).map(|i| format!("[{i}:a:0]")).collect::<String>()),
            "blend" => {
                let mut g = String::new();
                let mut last = s("[0:a:0]");
                for i in 1..n {
                    let d = 4f64.min(ps[i - 1].seconds / 3.0).min(ps[i].seconds / 3.0).max(0.1);
                    let out = if i + 1 == n { String::new() } else { format!("[x{i}]") };
                    g += &format!("{last}[{i}:a:0]acrossfade=d={d:.2}{out}{}", if i + 1 == n { "" } else { ";" });
                    last = format!("[x{i}]");
                }
                g
            }
            _ => {
                let rate = ps.iter().map(|p| p.rate).max().unwrap_or(48_000);
                format!("{}{}concat=n={n}:v=0:a=1", (0..n).map(|i| format!("[{i}:a:0]aresample={rate},aformat=channel_layouts=stereo[s{i}];")).collect::<String>(), (0..n).map(|i| format!("[s{i}]")).collect::<String>())
            }
        };
        a.extend([s("-filter_complex"), format!("{g}[out]"), s("-map"), s("[out]")]);
        a.extend(unmapped(sound_encode(ext, &Probe::default(), "", to.draft)));
        let dst = to.file(ext);
        go(&a, &dst, total, None, cx)?;
        return Ok(dst);
    }
    let gif = files.iter().all(|f| ext_of(f) == "gif");
    let (w, h) = (ps[0].width / 2 * 2, ps[0].height / 2 * 2);
    let fps = ps.iter().map(|p| p.fps).fold(1.0, f64::max).min(60.0);
    let sound = !gif && ps.iter().any(|p| p.sound.is_some());
    let mut g = String::new();
    for (i, p) in ps.iter().enumerate() {
        if p.picture.is_none() {
            bail!("Videos and sounds can not be joined end to end");
        }
        g += &format!("[{i}:v:0]{}fps={fps:.3},scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:-1:-1,setsar=1,format={}[v{i}];", if p.hdr { format!("{SDR},") } else { String::new() }, if gif { "rgba" } else { "yuv420p" });
        if sound {
            g += &match p.sound {
                Some(_) => format!("[{i}:a:0]aresample=48000,aformat=channel_layouts=stereo,apad,atrim=0:{:.3}[a{i}];", p.seconds),
                None => format!("anullsrc=r=48000:cl=stereo,atrim=0:{:.3}[a{i}];", p.seconds),
            };
        }
    }
    g += &(0..n).map(|i| if sound { format!("[v{i}][a{i}]") } else { format!("[v{i}]") }).collect::<String>();
    g += &format!("concat=n={n}:v=1:a={}", u8::from(sound));
    let ext = if gif { "gif" } else { "mp4" };
    if gif {
        g += &format!("[j];[j]{PALETTE}[v]");
    } else {
        g += if sound { "[v][a]" } else { "[v]" };
    }
    a.extend([s("-filter_complex"), g, s("-map"), s("[v]")]);
    if sound {
        a.extend(words("-map [a]"));
    }
    a.extend(encode(ext, 19, to.draft));
    let dst = to.file(ext);
    go(&a, &dst, total, None, cx)?;
    Ok(dst)
}

/// A moving picture, or a slide show with sound, out of still pictures.
pub fn from_pictures(files: &[PathBuf], to: &To, target: &str, each: f64, cx: Cx) -> Result<PathBuf> {
    let t = Temp::new()?;
    let mut size = (0, 0);
    let mut list = String::from("ffconcat version 1.0\n");
    for (i, f) in files.iter().enumerate() {
        cx.go_on()?;
        (cx.say)(i as f32 / files.len() as f32 * 0.5);
        let img = pic::open(f)?;
        if i == 0 {
            let k = (if target == "gif" { 900.0 } else { 1920.0 } / img.width().max(img.height()) as f64).min(1.0);
            size = ((img.width() as f64 * k / 2.0).round() as u32 * 2, (img.height() as f64 * k / 2.0).round() as u32 * 2);
        }
        let small = img.resize(size.0.max(2), size.1.max(2), image::imageops::FilterType::Lanczos3).to_rgba8();
        let mut page = image::RgbaImage::from_pixel(size.0.max(2), size.1.max(2), image::Rgba([0, 0, 0, if target == "gif" { 0 } else { 255 }]));
        let (x, y) = ((page.width() - small.width()) / 2, (page.height() - small.height()) / 2);
        image::imageops::overlay(&mut page, &small, x as i64, y as i64);
        page.save(t.0.join(format!("{i}.png")))?;
        list += &format!("file '{i}.png'\noption framerate 100\nduration {each}\n");
    }
    // the last one needs naming twice, or it only shows for an instant
    list += &format!("file '{}.png'\noption framerate 100\n", files.len() - 1);
    std::fs::write(t.0.join("l.txt"), list)?;
    let dst = full(&to.file(target));
    let half = |f: f32| (cx.say)(0.5 + f * 0.5);
    let total = each * files.len() as f64;
    let mut a = words("-f concat -safe 0 -i l.txt -filter_complex");
    if target == "gif" {
        a.push(PALETTE.into());
    } else {
        a.push(s("fps=30,format=yuv420p"));
    }
    a.extend([s("-t"), s(total)]);
    a.extend(encode(target, 18, to.draft));
    go(&a, &dst, total, Some(&t.0), Cx { say: &half, cancel: cx.cancel })?;
    Ok(dst)
}

/// A table that brings flat S-Log3 footage to normal colours.
pub fn slog3() -> String {
    const N: usize = 33;
    let line = |x: f64| if x >= 171.210_294_692_9 / 1023.0 { 10f64.powf((x * 1023.0 - 420.0) / 261.5) * 0.19 - 0.01 } else { (x * 1023.0 - 95.0) * 0.011_25 / (171.210_294_692_9 - 95.0) };
    // S-Gamut3.Cine to XYZ to Rec.709
    let a = [[0.599_083_920_8, 0.248_925_516_1, 0.102_446_490_2], [0.215_075_820_1, 0.885_068_501_7, -0.100_144_321_9], [-0.032_065_849_5, -0.027_658_390_7, 1.148_781_991]];
    let b = [[3.240_454_2, -1.537_138_5, -0.498_531_4], [-0.969_266, 1.876_010_8, 0.041_556], [0.055_643_4, -0.204_025_9, 1.057_225_2]];
    let mul = |m: [[f64; 3]; 3], v: [f64; 3]| [0, 1, 2].map(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2]);
    let tone = |v: f64| {
        let v = (v.max(0.0) * 1.15).min(60.0);
        // highlights roll off instead of clipping
        let v = if v > 0.55 { 0.55 + 0.45 * (1.0 - (-(v - 0.55) / 0.9).exp()) } else { v };
        if v < 0.018 { v * 4.5 } else { 1.099 * v.powf(0.45) - 0.099 }
    };
    let mut o = format!("LUT_3D_SIZE {N}\n");
    for bl in 0..N {
        for g in 0..N {
            for r in 0..N {
                let c = mul(b, mul(a, [r, g, bl].map(|v| line(v as f64 / (N - 1) as f64)))).map(|v| tone(v).clamp(0.0, 1.0));
                o += &format!("{:.6} {:.6} {:.6}\n", c[0], c[1], c[2]);
            }
        }
    }
    o
}

pub(crate) fn ffmpeg(args: &[String], dst: &Path, seconds: f64, dir: Option<&Path>, cx: Cx) -> Result<()> {
    go(args, dst, seconds, dir, cx)
}
pub(crate) fn split(t: &str) -> Vec<String> {
    words(t)
}
pub(crate) const GIF: &str = PALETTE;

/// The usual spelling of a sound or video extension that Gyre can write.
pub fn target(ext: &str) -> &str {
    usual(ext)
}
