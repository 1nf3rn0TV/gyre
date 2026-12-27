//! Films behind links: what a page plays, as addresses that Windows' own player understands. Nothing is saved.

use crate::helper::{self, Helper};
use anyhow::{bail, Context, Result};
use crate::CancelToken;
use serde_json::Value;
use std::io::Read;
use std::os::windows::io::AsRawHandle;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::*;

const MEDIA: &[&str] = &["mp4", "m4v", "mov", "webm", "mp3", "m4a", "aac", "wav", "flac", "m3u8"];
/// How sharp a film may be, best first.
pub const SHARP: [u32; 4] = [1080, 720, 480, 360];

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Found {
    pub title: String,
    /// Picture, or picture and sound.
    pub video: String,
    /// Sound that comes from an address of its own.
    pub sound: Option<String>,
    pub live: bool,
    pub height: u32,
    /// Language, address, kind.
    pub subs: Vec<(String, String, String)>,
}

/// One web address and nothing else.
pub fn is_link(t: &str) -> bool {
    let t = t.trim();
    let low = t.get(..8).unwrap_or(t).to_ascii_lowercase();
    (low.starts_with("https://") || low.starts_with("http://")) && t.len() > 10 && t.len() < 4000 && !t.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"')
}

/// The address is a film or a sound itself.
fn direct(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.rsplit('/').next().and_then(|n| n.rsplit_once('.')).is_some_and(|n| MEDIA.contains(&n.1.to_ascii_lowercase().as_str()))
}

/// The address inside an internet shortcut.
pub fn shortcut(text: &str) -> Option<String> {
    text.lines().find_map(|l| l.trim().strip_prefix("URL=")).map(|u| u.trim().to_string()).filter(|u| is_link(u))
}

/// Ask what a page plays, no sharper than `most`.
pub fn find(url: &str, most: u32, stop: &CancelToken) -> Result<Found> {
    let url = url.trim();
    if !is_link(url) { bail!("This is not a link"); }
    if direct(url) {
        let name = url.split(['?', '#']).next().and_then(|u| u.rsplit('/').next()).unwrap_or(url);
        return Ok(Found { title: name.into(), video: url.into(), ..Default::default() });
    }
    match ask(url, most, stop) {
        // sites change all the time: get the newest reader, then try again
        Err(e) if !stop.is_cancelled() && !e.is::<helper::Missing>() => if renew(stop) { ask(url, most, stop) } else { Err(e) },
        r => r,
    }
}

/// A program with everything it starts. All of it ends together, also when Gyre does.
pub struct Tied {
    pub child: std::process::Child,
    group: Arc<Group>,
}
struct Group(HANDLE);
unsafe impl Send for Group {}
unsafe impl Sync for Group {}
impl Drop for Group {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// Ends the program when the person says stop.
pub struct Watch(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);
impl Drop for Watch {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
        if let Some(t) = self.1.take() { let _ = t.join(); }
    }
}

impl Tied {
    pub fn start(c: &mut Command) -> Result<Tied> {
        let group = unsafe {
            let g = Group(CreateJobObjectW(None, None)?);
            let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(g.0, JobObjectExtendedLimitInformation, &i as *const _ as _, size_of_val(&i) as u32)?;
            g
        };
        let child = c.env("PYTHONIOENCODING", "utf-8").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        unsafe { AssignProcessToJobObject(group.0, HANDLE(child.as_raw_handle()))? };
        Ok(Tied { child, group: Arc::new(group) })
    }
    pub fn end(&self) {
        let _ = unsafe { TerminateJobObject(self.group.0, 1) };
    }
    pub fn watch(&self, stop: &CancelToken) -> Watch {
        let (over, group, stop) = (Arc::new(AtomicBool::new(false)), self.group.clone(), stop.clone());
        let mine = over.clone();
        Watch(over, Some(std::thread::spawn(move || {
            while !mine.load(Relaxed) {
                if stop.is_cancelled() { let _ = unsafe { TerminateJobObject(group.0, 1) }; return; }
                std::thread::sleep(Duration::from_millis(60));
            }
        })))
    }
}

pub(crate) fn run(args: &[&str], seconds: u64, stop: &CancelToken) -> Result<(bool, String, String)> {
    let exe = helper::need(Helper::Links)?;
    let mut c = Tied::start(gyre_engines::tools::hidden_command(&exe).args(args).current_dir(std::env::temp_dir()))?;
    let read = |mut r: Box<dyn Read + Send>| std::thread::spawn(move || { let mut b = vec![]; let _ = r.read_to_end(&mut b); String::from_utf8_lossy(&b).into_owned() });
    let (out, err) = (read(Box::new(c.child.stdout.take().context("no output")?)), read(Box::new(c.child.stderr.take().context("no output")?)));
    let start = Instant::now();
    let done = loop {
        if let Some(s) = c.child.try_wait()? { break s.success(); }
        if stop.is_cancelled() || start.elapsed() > Duration::from_secs(seconds) {
            c.end();
            let _ = c.child.wait();
            bail!("{}", if stop.is_cancelled() { "Cancelled" } else { "This page takes too long to answer" });
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    Ok((done, out.join().unwrap_or_default(), err.join().unwrap_or_default()))
}

/// Get the newest yt-dlp when the last look was a while ago. True when it changed.
pub fn renew(stop: &CancelToken) -> bool {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let seen = helper::folder(Helper::Links).join("looked.txt");
    if seen.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() < 6 * 3600) { return false; }
    let before = version();
    let _ = run(&["--ignore-config", "-U"], 180, stop);
    let _ = std::fs::write(&seen, "");
    version() != before
}
/// Look right now, whenever the last time was.
pub fn renew_now(stop: &CancelToken) -> Result<(bool, String)> {
    helper::need(Helper::Links)?;
    let _ = std::fs::remove_file(helper::folder(Helper::Links).join("looked.txt"));
    let new = renew(stop);
    Ok((new, version()))
}
/// The version of yt-dlp that is here.
pub fn version() -> String {
    run(&["--version"], 20, &CancelToken::new()).map(|r| r.1.trim().to_string()).unwrap_or_default()
}

fn ask(url: &str, most: u32, stop: &CancelToken) -> Result<Found> {
    let dir = helper::folder(Helper::Links);
    let js = format!("deno:{}", dir.join("deno.exe").display());
    let cache = dir.join("cache").display().to_string();
    let args = ["--ignore-config", "-J", "--no-playlist", "--no-warnings", "--cache-dir", &cache, "--no-js-runtimes", "--js-runtimes", &js, "--extractor-args", "youtube:player_client=default,web_safari", "--", url];
    let (ok, out, err) = run(&args, 90, stop)?;
    if !ok {
        bail!("{}", said(&err));
    }
    let v: Value = serde_json::from_str(&out).context("This page gave no answer")?;
    pick(&v, most).context("Windows can not play what is on this page")
}

/// The last complaint, without the parts that only a programmer needs.
pub(crate) fn said(err: &str) -> String {
    let e = err.lines().rev().find_map(|l| l.strip_prefix("ERROR: ")).unwrap_or("This page plays nothing that can float");
    let e = e.strip_prefix('[').and_then(|e| e.split_once("] ")).map_or(e, |e| e.1);
    let e = e.split_once(": ").filter(|p| !p.0.contains(' ')).map_or(e, |p| p.1);
    e.split(". ").next().unwrap_or(e).split("; please report").next().unwrap_or(e).chars().take(160).collect()
}

/// Choose the sharpest film that Windows can decode by itself.
fn pick(v: &Value, most: u32) -> Option<Found> {
    let s = |f: &Value, k: &str| f.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let n = |f: &Value, k: &str| f.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let none = vec![];
    let all: Vec<&Value> = v.get("formats").and_then(Value::as_array).unwrap_or(&none).iter().filter(|f| is_link(&s(f, "url"))).collect();
    let hls = |f: &Value| s(f, "protocol").starts_with("m3u8");
    let plain = |f: &Value| matches!(s(f, "protocol").as_str(), "https" | "http");
    // a codec that is not named is most often H.264 with AAC
    let sees = |f: &Value| { let c = s(f, "vcodec"); (c.starts_with("avc") || c.starts_with("h264") || c.is_empty() && s(f, "ext") != "webm") && n(f, "height").max(n(f, "width")) >= 0.0 };
    let hears = |f: &Value| { let c = s(f, "acodec"); c.starts_with("mp4a") || c.starts_with("aac") || c.starts_with("mp3") || c.is_empty() };
    let silent = |f: &Value| s(f, "acodec") == "none";
    let blind = |f: &Value| s(f, "vcodec") == "none";
    // the short side counts, so films from phones are not mistaken for sharp ones
    let tall = |f: &Value| { let (w, h) = (n(f, "width"), n(f, "height")); if w > 0.0 { w.min(h) } else { h } };
    let best = |v: Vec<&Value>| -> Option<Value> {
        let fits = |f: &&&Value| tall(f) <= most as f64 + 16.0;
        let key = |f: &Value| (tall(f) * 1e6 + n(f, "tbr").min(9e5)) as i64;
        v.iter().filter(fits).max_by_key(|f| key(f)).or(v.iter().min_by_key(|f| key(f))).map(|f| (**f).clone())
    };
    let live = v.get("is_live").and_then(Value::as_bool).unwrap_or(false) || s(v, "live_status") == "is_live";
    let both = best(all.iter().copied().filter(|f| sees(f) && hears(f) && !silent(f) && !blind(f) && (hls(f) || plain(f) && !live)).collect());
    // the player only takes silent films in pieces, and sound both ways
    let split = best(all.iter().copied().filter(|f| sees(f) && silent(f) && hls(f)).collect());
    let sound = all.iter().copied().filter(|f| blind(f) && (plain(f) && hears(f) || hls(f) && (hears(f) || s(f, "acodec") == "none"))).max_by_key(|f| (plain(f), !s(f, "format_id").contains("drc"), (n(f, "abr").max(n(f, "tbr")).min(200.0) * 10.0) as i64));
    let mut out = Found { title: s(v, "title"), live, ..Default::default() };
    match (both, split, sound) {
        (b, Some(p), Some(a)) if !live && b.as_ref().is_none_or(|b| tall(&p) > tall(b) && tall(&p) <= most as f64 + 16.0) => (out.video, out.sound, out.height) = (s(&p, "url"), Some(s(a, "url")), tall(&p) as u32),
        (Some(b), ..) => (out.video, out.height) = (s(&b, "url"), tall(&b) as u32),
        (None, None, Some(a)) => out.video = s(a, "url"),
        _ => out.video = Some(s(v, "url")).filter(|u| is_link(u))?,
    }
    let subs = v.get("subtitles").and_then(Value::as_object);
    for (lang, list) in subs.into_iter().flatten() {
        let Some(f) = list.as_array().and_then(|l| l.iter().find(|f| s(f, "ext") == "vtt").or(l.iter().find(|f| s(f, "ext") == "srt"))) else { continue };
        if is_link(&s(f, "url")) && lang != "live_chat" { out.subs.push((Some(s(f, "name")).filter(|n| !n.is_empty()).unwrap_or(lang.clone()), s(f, "url"), s(f, "ext"))); }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn links_are_told_from_words() {
        assert!(is_link("https://example.org/watch?v=1") && is_link(" HTTP://example.org/a.mp4\n"));
        for t in ["", "example.org", "file:///c:/x.mp4", "https://a b", "https://x\ny", "javascript:alert(1)", "https://"] { assert!(!is_link(t), "{t}"); }
        assert!(direct("https://a.org/x/Film.MP4?key=1") && !direct("https://a.org/mp4/page"));
        assert_eq!(shortcut("[InternetShortcut]\r\nURL=https://a.org/1\r\n").as_deref(), Some("https://a.org/1"));
    }

    #[test]
    fn the_sharpest_film_windows_can_play_is_taken() {
        let f = |id: &str, p: &str, h: u32, v: &str, a: &str| json!({"format_id": id, "protocol": p, "height": h, "width": h * 16 / 9, "vcodec": v, "acodec": a, "url": format!("https://a.org/{id}"), "tbr": h, "ext": if v == "none" { "m4a" } else { "mp4" }});
        let page = json!({"title": "A film", "formats": [f("18", "https", 360, "avc1.42", "mp4a.40.2"), f("140", "https", 0, "none", "mp4a.40.2"), f("251", "https", 0, "none", "opus"), f("299", "https", 1080, "avc1.64", "none"), f("311", "m3u8_native", 720, "avc1.4D", "none"), f("312", "m3u8_native", 1080, "avc1.64", "none"), f("617", "m3u8_native", 1080, "vp09", "none")],
            "subtitles": {"en": [{"ext": "json3", "url": "https://a.org/j"}, {"ext": "vtt", "url": "https://a.org/v", "name": "English"}]}});
        let got = pick(&page, 1080).unwrap();
        assert_eq!((got.video.as_str(), got.sound.as_deref(), got.height), ("https://a.org/312", Some("https://a.org/140"), 1080));
        assert_eq!(got.subs, [("English".to_string(), "https://a.org/v".to_string(), "vtt".to_string())]);
        assert_eq!(pick(&page, 720).unwrap().video, "https://a.org/311");
        let small = pick(&page, 360).unwrap();
        assert!(small.sound.is_none() && small.video.ends_with("/18"), "one address is simpler than two: {small:?}");
        let live = json!({"title": "Live", "is_live": true, "formats": [f("96", "m3u8_native", 1080, "avc1.64", "mp4a.40.2"), f("1", "https", 1080, "avc1.64", "mp4a.40.2")]});
        assert!(pick(&live, 1080).is_some_and(|l| l.live && l.video.ends_with("/96")));
        let song = json!({"title": "Song", "formats": [f("0", "http", 0, "none", "mp3")]});
        assert!(pick(&song, 1080).unwrap().video.ends_with("/0"));
        assert!(pick(&json!({"formats": [f("9", "https", 720, "vp9", "opus")]}), 1080).is_none());
    }

    #[test]
    fn complaints_are_short() {
        assert_eq!(said("WARNING: x\nERROR: [youtube] abc123: Video unavailable. This video is private"), "Video unavailable");
        assert_eq!(said("ERROR: Unsupported URL: https://a.org"), "Unsupported URL: https://a.org");
    }

    /// `GYRE_LINK=https://… cargo test -p gyre-tools a_real_page -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn a_real_page() {
        let t = Instant::now();
        let f = find(&std::env::var("GYRE_LINK").unwrap(), 1080, &CancelToken::new()).unwrap();
        println!("{:?} {}p live {} subs {} sound apart {} in {:.1?}", f.title, f.height, f.live, f.subs.len(), f.sound.is_some(), t.elapsed());
    }
}
