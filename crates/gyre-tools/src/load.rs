//! Saving films and sounds from links. yt-dlp knows the sites and FFmpeg joins the parts; this says what to fetch, turns
//! what they print into plain sentences, and puts the result in its place.

use crate::helper::{self, Helper};
use crate::link::{self, Tied};
use crate::{prefs, CancelToken};
use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum What {
    #[default]
    Film,
    Sound,
    /// The film without its sound.
    Mute,
    /// The picture of a page that has no film.
    Picture,
}

pub const FILMS: [(&str, &str); 3] = [("mp4", "MP4"), ("mkv", "MKV"), ("webm", "WebM")];
pub const SONGS: [(&str, &str); 6] = [("mp3", "MP3"), ("m4a", "M4A"), ("opus", "Opus"), ("flac", "FLAC"), ("wav", "WAV"), ("best", "As it is")];

/// What to fetch, and how.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Want {
    pub what: What,
    /// The short side of the picture in pixels. 0 is the best there is.
    pub most: u32,
    /// How tall that is on this page, when it is known. A wide film called 1080p is only 800 tall.
    pub side: u32,
    /// `mp4`, `mp3`…
    pub file: String,
    /// Only this part, such as `1:20` to `2:05`.
    pub from: String,
    pub to: String,
    /// Goes in front of the name, for the films of a playlist.
    pub before: String,
}

impl Want {
    /// What the person chose last time.
    pub fn usual() -> Want {
        let what = match prefs::get("load.kind").as_str() { "sound" => What::Sound, "mute" => What::Mute, _ => What::Film };
        Want { what, most: prefs::num("load.most") as u32, file: prefs::get(if what == What::Sound { "load.song" } else { "load.film" }), ..Default::default() }
    }
    /// From words of the wheel: `720 mp4`, `mp3`, `mute`.
    pub fn read(words: &[String]) -> Want {
        let mut w = Want::usual();
        for t in words.iter().map(|t| t.to_lowercase()) {
            if let Ok(n) = t.trim_end_matches('p').parse::<u32>() {
                (w.what, w.most) = (if w.what == What::Mute { What::Mute } else { What::Film }, n);
            } else if SONGS.iter().any(|s| s.0 == t) && t != "best" {
                (w.what, w.file) = (What::Sound, t);
            } else if FILMS.iter().any(|s| s.0 == t) {
                (w.what, w.file) = (if w.what == What::Mute { What::Mute } else { What::Film }, t);
            } else if t == "mute" {
                w.what = What::Mute;
            } else if t == "best" {
                (w.what, w.most) = (What::Film, 0);
            }
        }
        if w.what != What::Sound && !FILMS.iter().any(|f| f.0 == w.file) { w.file = prefs::get("load.film"); }
        w
    }
}

impl Want {
    /// `1080p MP4`, `MP3`…
    pub fn says(&self) -> String {
        let name = |l: &[(&str, &str)]| l.iter().find(|f| f.0 == self.file).map_or(self.file.to_uppercase(), |f| f.1.into());
        match self.what {
            What::Film if self.most == 0 => name(&FILMS),
            What::Film => format!("{} {}", sharp(self.most), name(&FILMS)),
            What::Mute => format!("{} without sound", name(&FILMS)),
            What::Sound if self.file == "best" => "Sound".into(),
            What::Sound => name(&SONGS),
            What::Picture => "Picture".into(),
        }
    }
}

/// The name of a sharpness.
pub fn sharp(h: u32) -> String {
    match h {
        0 => "Best".into(),
        4320 => "8K".into(),
        2160 => "4K".into(),
        h => format!("{h}p"),
    }
}

/// One sharpness that a page has.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Size {
    /// What people call it, such as 1080.
    pub name: u32,
    /// The short side.
    pub side: u32,
    pub bytes: u64,
}

/// What a film of this size is called. Black bars that were cut off do not make it less sharp.
fn called(w: u32, h: u32) -> u32 {
    let (long, short) = (w.max(h), w.min(h));
    if short == 0 { return long; }
    let n = short.max(long * 9 / 16);
    [144, 240, 360, 480, 720, 1080, 1440, 2160, 4320].into_iter().find(|s| n.abs_diff(*s) * 10 <= *s).unwrap_or(n)
}

/// Whether `Want::read` understands this word.
pub fn knows(t: &str) -> bool {
    let t = t.to_lowercase();
    t.trim_end_matches('p').parse::<u32>().is_ok() || matches!(t.as_str(), "mute" | "best") || FILMS.iter().chain(&SONGS).any(|f| f.0 == t)
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Entry {
    pub title: String,
    pub url: String,
    pub seconds: f64,
    pub thumb: String,
}

/// What a page has to give.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Look {
    pub title: String,
    pub by: String,
    pub site: String,
    pub seconds: f64,
    pub thumb: String,
    /// The short side of the picture and about how many bytes it takes with its sound, sharpest first.
    pub sizes: Vec<Size>,
    pub song: u64,
    pub live: bool,
    pub film: bool,
    /// A playlist or a channel.
    pub list: Vec<Entry>,
    /// Languages of the subtitles.
    pub subs: Vec<String>,
    /// The page has no film, but this picture.
    pub picture: String,
    /// The whole answer, so the page need not be read twice.
    pub json: String,
}

const PLACES: &str = "youtube:player_client=default,web_safari";

/// The options that every call has.
fn ground() -> Vec<String> {
    let dir = helper::folder(Helper::Links);
    let mut v: Vec<String> = ["--ignore-config", "--no-warnings", "--encoding", "utf-8", "--no-js-runtimes", "--js-runtimes"].map(String::from).into();
    v.push(format!("deno:{}", dir.join("deno.exe").display()));
    v.extend(["--cache-dir".into(), dir.join("cache").display().to_string(), "--extractor-args".into(), PLACES.into()]);
    match prefs::get("load.cookies").as_str() {
        "firefox" => v.extend(["--cookies-from-browser".into(), "firefox".into()]),
        "file" if !prefs::get("load.cookiefile").trim().is_empty() => v.extend(["--cookies".into(), prefs::get("load.cookiefile").trim().trim_matches('"').into()]),
        _ => {}
    }
    v
}

/// Ask a page what it has.
pub fn look(url: &str, stop: &CancelToken) -> Result<Look> {
    let url = url.trim();
    if !link::is_link(url) { bail!("This is not a link"); }
    helper::need(Helper::Links)?;
    let ask = || -> Result<Look> {
        let mut a = ground();
        a.extend(["-J", "--flat-playlist", "--no-playlist", "--", url].map(String::from));
        let (ok, out, err) = link::run(&a.iter().map(String::as_str).collect::<Vec<_>>(), 120, stop)?;
        if !ok { bail!("{}", said(&err)); }
        let v: Value = serde_json::from_str(&out).context("This page gave no answer")?;
        read(&v, out).context("There is nothing to download on this page")
    };
    match ask() {
        Ok(l) => Ok(l),
        Err(_) if stop.is_cancelled() => bail!("Cancelled"),
        Err(e) => {
            // a page without a film may still have a picture
            if let Some(l) = picture(url) { return Ok(l); }
            if e.to_string().contains("sign in") || !link::renew(stop) { return Err(e); }
            ask()
        }
    }
}

fn s(f: &Value, k: &str) -> String {
    f.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}
fn n(f: &Value, k: &str) -> f64 {
    f.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

/// The largest small picture of a page that is still a normal picture file.
fn thumb(v: &Value) -> String {
    let all = v.get("thumbnails").and_then(Value::as_array);
    let fits = all.into_iter().flatten().filter(|t| link::is_link(&s(t, "url")) && (300.0..1300.0).contains(&n(t, "width"))).max_by_key(|t| (!s(t, "url").contains(".webp"), n(t, "width") as i64));
    fits.map(|t| s(t, "url")).or(Some(s(v, "thumbnail")).filter(|t| link::is_link(t))).or_else(|| all.and_then(|a| a.last()).map(|t| s(t, "url"))).unwrap_or_default()
}

fn read(v: &Value, json: String) -> Option<Look> {
    let by = ["uploader", "channel", "artist", "creator"].iter().map(|k| s(v, k)).find(|t| !t.is_empty()).unwrap_or_default();
    let site = match s(v, "extractor_key").trim_end_matches("Tab").trim_end_matches("Playlist") {
        "Youtube" => "YouTube",
        "Soundcloud" | "SoundcloudSet" | "SoundcloudUser" => "SoundCloud",
        "ArchiveOrg" => "Internet Archive",
        "Wikimedia" => "Wikimedia Commons",
        "TwitchVod" | "TwitchClips" | "TwitchStream" => "Twitch",
        "Twitter" => "X",
        o => o,
    }.to_string();
    let mut l = Look { title: s(v, "title"), by, site: if site == "Generic" { s(v, "webpage_url_domain") } else { site }, seconds: n(v, "duration"), thumb: thumb(v), live: v.get("is_live").and_then(Value::as_bool).unwrap_or(false), ..Default::default() };
    if let Some(e) = v.get("entries").and_then(Value::as_array) {
        l.list = e.iter().filter_map(|e| {
            let url = [s(e, "webpage_url"), s(e, "url")].into_iter().find(|u| link::is_link(u))?;
            let t = s(e, "title");
            Some(Entry { title: if t.is_empty() { url.clone() } else { t }, url, seconds: n(e, "duration"), thumb: thumb(e) })
        }).collect();
        if l.thumb.is_empty() { l.thumb = l.list.first().map(|e| e.thumb.clone()).unwrap_or_default(); }
        return (!l.list.is_empty()).then_some(l);
    }
    let none = vec![];
    let all: Vec<&Value> = v.get("formats").and_then(Value::as_array).unwrap_or(&none).iter().filter(|f| s(f, "ext") != "mhtml").collect();
    if all.is_empty() && s(v, "url").is_empty() { return None; }
    // some pages hold a picture, which yt-dlp gives like a film
    let still = |f: &Value| ["jpg", "jpeg", "png", "webp", "gif", "avif", "svg", "tif", "tiff", "bmp"].contains(&s(f, "ext").as_str());
    if !all.is_empty() && all.iter().all(|f| still(f)) || all.is_empty() && still(v) {
        l.picture = all.last().map_or_else(|| s(v, "url"), |f| s(f, "url"));
        if l.thumb.is_empty() { l.thumb = l.picture.clone(); }
        return link::is_link(&l.picture).then_some(l);
    }
    let bytes = |f: &Value| { let b = n(f, "filesize").max(n(f, "filesize_approx")); if b > 0.0 { b } else { n(f, "tbr") * 125.0 * l.seconds } } as u64;
    let blind = |f: &Value| s(f, "vcodec") == "none";
    l.song = all.iter().filter(|f| blind(f)).map(|f| bytes(f)).max().unwrap_or(0);
    // of the same sharpness, the kind that will be taken says how large it gets
    let kind = prefs::get("load.codec");
    let worth = |f: &Value, b: u64| match kind.as_str() {
        "small" => (0, false, false, u64::MAX - b),
        "best" => (n(f, "fps") as u64, false, false, b),
        // a size that is only guessed counts less
        _ => (n(f, "fps") as u64, s(f, "vcodec").starts_with("avc") || s(f, "vcodec").starts_with("h264"), n(f, "filesize") > 0.0, b),
    };
    let mut best: Vec<(u64, bool, bool, u64)> = vec![];
    for f in all.iter().filter(|f| !blind(f)) {
        let (w, h) = (n(f, "width"), n(f, "height"));
        let tall = if w > 0.0 { w.min(h) } else { h } as u32;
        let b = bytes(f) + if s(f, "acodec") == "none" { l.song } else { 0 };
        l.film = true;
        if tall == 0 { continue; }
        let it = Size { name: called(w as u32, h as u32), side: tall, bytes: b };
        let good = if b > 0 { worth(f, b) } else { (0, false, false, 0) };
        match l.sizes.iter().position(|x| x.name == it.name) {
            // yt-dlp takes the tallest that is allowed
            Some(i) if tall > l.sizes[i].side || tall == l.sizes[i].side && good > best[i] => (l.sizes[i], best[i]) = (it, good),
            Some(_) => {}
            None => { l.sizes.push(it); best.push(good); }
        }
    }
    if all.is_empty() { l.film = true; }
    l.sizes.sort_by(|a, b| b.name.cmp(&a.name));
    l.subs = v.get("subtitles").and_then(Value::as_object).into_iter().flatten().map(|x| x.0.clone()).filter(|k| k != "live_chat").collect();
    l.json = json;
    Some(l)
}

/// The picture that a page shows of itself.
fn picture(url: &str) -> Option<Look> {
    let b = crate::net::get(url, "Accept: text/html,image/*\r\n", 40_000_000).ok()?;
    let name = url.split(['?', '#']).next()?.trim_end_matches('/').rsplit('/').next()?.to_string();
    let host = url.split("://").nth(1)?.split('/').next()?.trim_start_matches("www.").to_string();
    if image::guess_format(&b).is_ok() {
        return Some(Look { title: name.rsplit_once('.').map_or(name.clone(), |n| n.0.into()), site: host, thumb: url.into(), picture: url.into(), ..Default::default() });
    }
    let t = String::from_utf8_lossy(&b[..b.len().min(3_000_000)]).into_owned();
    let meta = |want: &str| t.split("<meta").skip(1).find_map(|m| {
        let m = m.split('>').next()?;
        let of = |k: &str| { let i = m.find(&format!("{k}="))? + k.len() + 1; let q = m[i..].chars().next()?; m[i + 1..].split(q).next().map(|v| v.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'")) };
        (of("property").or_else(|| of("name"))? == want).then(|| of("content"))?
    });
    let p = meta("og:image").or_else(|| meta("twitter:image")).map(|p| if let Some(r) = p.strip_prefix("//") { format!("https://{r}") } else if p.starts_with('/') { format!("https://{host}{p}") } else { p }).filter(|p| link::is_link(p))?;
    Some(Look { title: meta("og:title").filter(|t| !t.trim().is_empty()).unwrap_or(host.clone()), by: meta("og:site_name").unwrap_or_default(), site: host, thumb: p.clone(), picture: p, ..Default::default() })
}

/// A complaint in plain words, with a way out where there is one.
pub fn said(err: &str) -> String {
    let low = err.to_lowercase();
    if low.contains("cookies-from-browser") || low.contains("sign in to confirm") || low.contains("login required") || low.contains("log in") || low.contains("only available for registered") {
        return "This page wants you to sign in. Choose where you are signed in under More".into();
    }
    if low.contains("could not find firefox") || low.contains("could not copy") && low.contains("cookie") { return "Firefox is not signed in on this PC".into(); }
    if low.contains("drm") { return "This film is locked by its owner and can not be saved".into(); }
    if low.contains("unsupported url") || low.contains("no video could be found") || low.contains("no media found") { return "There is nothing to download on this page".into(); }
    if low.contains("getaddrinfo") || low.contains("timed out") || low.contains("connection aborted") || low.contains("network is unreachable") { return "The internet does not answer. Try again in a moment".into(); }
    if low.contains("not available in your country") || low.contains("geo restrict") || low.contains("geo-restrict") { return "This film is not shown in your country".into(); }
    if low.contains("no space left") { return "The disk is full".into(); }
    link::said(err)
}

/// `"a b" c` as a, b and c would be typed in a console.
pub fn split(t: &str) -> Vec<String> {
    let (mut out, mut now, mut quoted, mut any) = (vec![], String::new(), false, false);
    for c in t.chars() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            c if c.is_whitespace() && !quoted => { if any || !now.is_empty() { out.push(std::mem::take(&mut now)); } any = false; }
            c => now.push(c),
        }
    }
    if any || !now.is_empty() { out.push(now); }
    out
}

/// Seconds from `1:20`, `80` or `0:01:20.5`.
pub fn seconds(t: &str) -> Option<f64> {
    let t = t.trim();
    if t.is_empty() { return None; }
    t.split(':').try_fold(0.0, |v, p| p.trim().replace(',', ".").parse::<f64>().ok().filter(|p| *p >= 0.0).map(|p| v * 60.0 + p))
}

/// The options for yt-dlp, without the address and the folders.
pub fn args(w: &Want) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    let mut add = |a: &[&str]| v.extend(a.iter().map(|a| a.to_string()));
    let res = if w.side > 0 { format!("res:{}", w.side) } else if w.most > 0 { format!("res:{}", w.most) } else { "res".into() };
    let sound = w.what == What::Sound;
    if sound {
        add(&["-f", "ba/b", "-x"]);
        match w.file.as_str() {
            // a page without a sound of its own gives a film, and a small one will do
            "m4a" => add(&["-S", "lang,quality,res:480,acodec:m4a"]),
            "opus" => add(&["-S", "lang,quality,res:480,acodec:opus"]),
            _ => add(&["-S", "lang,quality,res:480"]),
        }
        if w.file != "best" {
            add(&["--audio-format", &w.file]);
            let q = prefs::get("load.bits");
            if q != "best" && !matches!(w.file.as_str(), "wav" | "flac") { add(&["--audio-quality", &format!("{q}K")]); } else { add(&["--audio-quality", "0"]); }
        }
    } else {
        add(&["-f", if w.what == What::Mute { "bv/bv*/b" } else { "bv*+ba/b" }, "-S"]);
        add(&[&match (w.file.as_str(), prefs::get("load.codec").as_str()) {
            ("webm", _) => format!("{res},fps,vcodec:vp9,acodec:opus"),
            (_, "best") => format!("{res},fps"),
            (_, "small") => format!("{res},+size,+br"),
            _ => format!("{res},fps,vcodec:h264,acodec:m4a"),
        }]);
        add(&["--merge-output-format", &w.file, if w.file == "webm" { "--recode-video" } else { "--remux-video" }, &w.file]);
    }
    if prefs::on("load.cover") && !matches!(w.file.as_str(), "wav" | "webm") { add(&["--embed-thumbnail", "--convert-thumbnails", "jpg"]); }
    if prefs::on("load.details") { add(&["--embed-metadata", "--embed-chapters"]); }
    match prefs::get("load.ads").as_str() {
        "cut" => add(&["--sponsorblock-remove", "sponsor,selfpromo,interaction"]),
        "mark" => add(&["--sponsorblock-mark", "sponsor,selfpromo,interaction,intro,outro"]),
        _ => {}
    }
    let subs = prefs::get("load.subs");
    if !sound && subs != "no" {
        let lang = prefs::get("load.lang");
        let lang: Vec<String> = lang.split([',', ' ']).map(str::trim).filter(|l| !l.is_empty()).map(|l| if l == "all" { l.into() } else { format!("{l}.*,{l}") }).collect();
        add(&["--write-subs", "--sub-langs", &format!("{},-live_chat", if lang.is_empty() { "en.*,en".into() } else { lang.join(",") })]);
        if prefs::on("load.auto") { add(&["--write-auto-subs"]); }
        // inside means inside, not beside as well
        if subs == "in" { add(&["--embed-subs", "--compat-options", "no-keep-subs"]); } else { add(&["--convert-subs", "srt"]); }
    }
    if prefs::on("load.split") { add(&["--split-chapters", "-o", "chapter:%(title).120B - %(section_number)02d %(section_title).80B.%(ext)s"]); }
    if let (a, Some(b)) = (seconds(&w.from).unwrap_or(0.0), seconds(&w.to).or(seconds(&w.from).map(|_| f64::INFINITY))) {
        add(&["--download-sections", &if b.is_finite() { format!("*{a}-{b}") } else { format!("*{a}-inf") }, "--force-keyframes-at-cuts"]);
    }
    let limit = prefs::num("load.limit");
    if limit > 0.0 { add(&["-r", &format!("{limit}M")]); }
    add(&["-N", &format!("{}", prefs::num("load.pieces").max(1.0))]);
    let name = match prefs::get("load.name").as_str() {
        "by" => "%(uploader,channel|Unknown)s - %(title).160B".to_string(),
        "date" => "%(upload_date>%Y-%m-%d,release_date>%Y-%m-%d,epoch>%Y-%m-%d)s %(title).160B".into(),
        "id" => "%(title).160B [%(id)s]".into(),
        "own" => Some(prefs::get("load.pattern")).filter(|p| !p.trim().is_empty()).map_or("%(title).180B".into(), |p| p.trim().trim_end_matches(".%(ext)s").replace(['/', '\\'], "-")),
        _ => "%(title).180B".into(),
    };
    add(&["--windows-filenames", "-o", &format!("{}{name}.%(ext)s", w.before.replace('%', "%%"))]);
    v.extend(split(&prefs::get("load.extra")));
    v
}

/// How it goes, in words and numbers.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Now {
    pub says: String,
    /// What the page would not give.
    pub without: &'static str,
    /// The whole way. None while FFmpeg works, which does not say how far it is.
    pub at: Option<f32>,
    pub have: u64,
    pub of: u64,
    /// Bytes a second.
    pub speed: f64,
    /// Seconds.
    pub left: f64,
    pub title: String,
    pub thumb: String,
}

/// Adds up what yt-dlp prints.
#[derive(Default)]
struct Ear {
    now: Now,
    /// Bytes of each part, as far as they are known before.
    parts: Vec<f64>,
    part: usize,
    done: f64,
    last: String,
    file: String,
    files: Vec<PathBuf>,
    cut: bool,
}

impl Ear {
    /// True when there is something new to show.
    fn hear(&mut self, line: &str) -> bool {
        let mut p = line.trim_end().split('|');
        let kind = p.next().unwrap_or_default();
        let p: Vec<&str> = p.collect();
        let num = |i: usize| p.get(i).and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0);
        match kind {
            "~b" => {
                let sizes = |i: usize| -> Vec<f64> { p.get(i).and_then(|t| serde_json::from_str::<Vec<Option<f64>>>(t).ok()).unwrap_or_default().into_iter().map(|v| v.unwrap_or(0.0)).collect() };
                (self.part, self.done, self.now.have, self.now.of, self.now.at) = (0, 0.0, 0, 0, None);
                self.last.clear();
                let (a, b) = (sizes(0), sizes(1));
                self.parts = (0..a.len().max(b.len())).map(|i| a.get(i).copied().unwrap_or(0.0).max(b.get(i).copied().unwrap_or(0.0))).collect();
                let text = |i: usize| p.get(i).and_then(|t| serde_json::from_str::<String>(t).ok()).unwrap_or_default();
                // the title may hold the sign between the parts, so it comes last
                (self.now.thumb, self.now.title) = (text(2), serde_json::from_str(&p.get(3..).unwrap_or_default().join("|")).unwrap_or_default());
                self.now.says = if self.cut { "Fetching this part with FFmpeg" } else { "Downloading" }.into();
            }
            "~p" => {
                let id = p.get(9).copied().unwrap_or_default();
                if id != self.last {
                    if !self.last.is_empty() { self.done += self.now.have as f64 - self.done.min(self.now.have as f64); self.part += 1; }
                    self.last = id.into();
                }
                let (have, total) = (num(1), if num(2) > 0.0 { num(2) } else { num(3) });
                let (v, a) = (p.get(7).copied().unwrap_or("NA"), p.get(8).copied().unwrap_or("NA"));
                self.now.says = match (v, a) {
                    ("NA", "NA") if self.parts.len() < 2 => "Downloading",
                    ("none", _) => "Downloading the sound",
                    (_, "none") => "Downloading the video",
                    _ => "Downloading",
                }.into();
                // the size said before is a guess; what the transfer says is better
                if total > 0.0 { if let Some(x) = self.parts.get_mut(self.part) { *x = total; } }
                let all: f64 = if self.parts.len() > 1 && self.parts.iter().all(|x| *x > 0.0) { self.parts.iter().sum() } else { 0.0 };
                let mine = if total > 0.0 { have / total } else if num(7 - 1) > 0.0 { num(5) / num(6) } else { 0.0 };
                self.now.at = Some(if all > 0.0 { (self.done + have) / all } else if self.parts.len() > 1 { if self.part == 0 { mine * 0.9 } else { 0.9 + mine * 0.1 } } else { mine }.clamp(0.0, 1.0) as f32).filter(|v| *v > 0.0 || total > 0.0);
                (self.now.have, self.now.of) = ((self.done + have) as u64, if all > 0.0 { all } else { self.done + total } as u64);
                self.now.speed = num(4);
                self.now.left = if self.now.speed > 0.0 && self.now.of > self.now.have { (self.now.of - self.now.have) as f64 / self.now.speed } else { 0.0 };
            }
            "~w" => {
                if p.get(1).is_some_and(|s| *s == "finished") { return false; }
                let Some(t) = work(p.first().copied().unwrap_or_default(), &self.file) else { return false };
                (self.now.says, self.now.at, self.now.speed, self.now.left) = (t, None, 0.0, 0.0);
            }
            "~f" => {
                self.files.push(PathBuf::from(p.join("|")));
                return false;
            }
            _ => return false,
        }
        true
    }
}

/// What a step after the transfer does, as a sentence.
fn work(name: &str, file: &str) -> Option<String> {
    let kind = file.to_uppercase();
    Some(match name.trim_start_matches("FFmpeg") {
        "Merger" => "Joining picture and sound with FFmpeg".into(),
        "ExtractAudio" => if file == "best" { "Taking out the sound with FFmpeg".into() } else { format!("Making the {kind} with FFmpeg") },
        "VideoRemuxer" => format!("Putting it into an {kind} with FFmpeg"),
        "VideoConvertor" => format!("Making the {kind} with FFmpeg"),
        "Metadata" => "Writing title and chapters into it".into(),
        "ThumbnailsConvertor" => "Getting the cover".into(),
        "EmbedThumbnail" => "Adding the cover".into(),
        "EmbedSubtitle" | "SubtitlesConvertor" => "Adding the subtitles".into(),
        "SponsorBlock" => "Asking SponsorBlock where the ads are".into(),
        "ModifyChapters" => "Cutting out the ads with FFmpeg".into(),
        "SplitChapters" => "Cutting it into its chapters with FFmpeg".into(),
        n if n.starts_with("Fixup") => "Tidying up with FFmpeg".into(),
        _ => return None,
    })
}

/// Fetch it. `work` is a folder of its own, where a transfer that was stopped goes on later. The files end up in `to`.
pub fn save(url: &str, w: &Want, opts: &[String], work: &Path, to: &Path, stop: &CancelToken, say: &mut dyn FnMut(&Now)) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(work)?;
    let out = work.join("done");
    let cut = seconds(&w.from).or(seconds(&w.to)).is_some();
    let mut ear = Ear { file: w.file.clone(), cut, ..Default::default() };
    ear.now.says = "Starting".into();
    say(&ear.now);
    if w.what == What::Picture {
        let b = crate::net::get(url, "", 200_000_000)?;
        let ext = image::guess_format(&b).ok().and_then(|f| f.extensions_str().first().copied()).context("This is not a picture")?;
        std::fs::create_dir_all(&out)?;
        let name = Some(crate::mail::clean(&w.before)).filter(|n| !n.is_empty()).unwrap_or("Picture".into());
        std::fs::write(out.join(format!("{name}.{}", if ext == "jpeg" { "jpg" } else { ext })), &b)?;
        return bring(&out, to, work);
    }
    let exe = helper::need(Helper::Links)?;
    let ff = helper::need(Helper::Ffmpeg)?;
    let mut a = ground();
    a.extend(["--ffmpeg-location".into(), ff.parent().unwrap_or(Path::new(".")).display().to_string()]);
    a.extend(["-P".into(), format!("home:{}", out.display()), "-P".into(), format!("temp:{}", work.join("parts").display())]);
    a.extend(["--no-playlist", "--newline", "--progress", "--progress-delta", "0.15", "--no-simulate", "--progress-template", "download:~p|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.fragment_index)s|%(progress.fragment_count)s|%(info.vcodec)s|%(info.acodec)s|%(info.format_id)s", "--progress-template", "postprocess:~w|%(progress.postprocessor)s|%(progress.status)s", "--print", "before_dl:~b|%(requested_formats.:.filesize)j|%(requested_formats.:.filesize_approx)j|%(thumbnail)j|%(title)j", "--print", "after_move:~f|%(filepath)s"].map(String::from));
    a.extend(opts.iter().cloned());
    let json = work.join("page.json");
    // the page was read a moment ago: no need to ask again
    let fresh = json.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() < 3 * 3600);
    let run = |known: bool, bare: bool, ear: &mut Ear, say: &mut dyn FnMut(&Now)| -> Result<(bool, String)> {
        let mut c = gyre_engines::tools::hidden_command(&exe);
        c.args(&a);
        if bare { c.args(["--no-write-subs", "--no-write-auto-subs", "--no-embed-subs"]); }
        if known { c.arg("--load-info-json").arg(&json); } else { c.arg("--").arg(url); }
        let mut c = Tied::start(c.current_dir(work))?;
        // the way of the transfer is told on one channel, the steps after it on the other, between the complaints
        let (send, lines) = std::sync::mpsc::channel::<(bool, String)>();
        let read = |r: Box<dyn Read + Send>, bad: bool, send: std::sync::mpsc::Sender<(bool, String)>| std::thread::spawn(move || {
            let (mut r, mut b) = (BufReader::new(r), vec![]);
            while r.read_until(b'\n', &mut b).is_ok_and(|n| n > 0) {
                for l in String::from_utf8_lossy(&b).split(['\r', '\n']).filter(|l| !l.is_empty()) { let _ = send.send((bad, l.into())); }
                b.clear();
            }
        });
        read(Box::new(c.child.stdout.take().context("no output")?), false, send.clone());
        read(Box::new(c.child.stderr.take().context("no output")?), true, send);
        let watch = c.watch(stop);
        let mut err = String::new();
        for (bad, l) in lines {
            if ear.hear(&l) { say(&ear.now); } else if bad && !l.starts_with('~') { err += &l; err.push('\n'); }
        }
        let ok = c.child.wait()?.success();
        drop(watch);
        #[cfg(test)]
        if !ok { println!("{err}"); }
        Ok((ok, err))
    };
    if !fresh { ear.now.says = "Reading the page".into(); say(&ear.now); }
    let (mut ok, mut err) = run(fresh, false, &mut ear, say)?;
    // a film is worth more than its subtitles, and YouTube is quick to refuse those
    let bare = !ok && !stop.is_cancelled() && err.contains("video subtitles");
    if bare {
        ear.now.without = "subtitles";
        (ok, err) = run(fresh, true, &mut ear, say)?;
    }
    if !ok && !stop.is_cancelled() {
        // addresses run out, and sites change: read the page again, with the newest yt-dlp when that does not help
        for renew in [false, true] {
            if renew && !link::renew(stop) || !renew && !fresh { continue; }
            ear = Ear { file: w.file.clone(), cut, now: Now { says: "Reading the page again".into(), title: ear.now.title.clone(), thumb: ear.now.thumb.clone(), without: ear.now.without, ..Default::default() }, ..Default::default() };
            say(&ear.now);
            (ok, err) = run(false, bare, &mut ear, say)?;
            if ok || stop.is_cancelled() { break; }
        }
    }
    if stop.is_cancelled() { bail!("Cancelled"); }
    if !ok { bail!("{}", said(&err)); }
    if w.what == What::Mute {
        for f in &ear.files {
            if silent(&ff, f)? { continue; }
            ear.now.says = "Taking out the sound with FFmpeg".into();
            say(&ear.now);
            let new = f.with_file_name(format!("~{}", f.file_name().unwrap_or_default().to_string_lossy()));
            let r = gyre_engines::tools::hidden_command(&ff).args(["-y", "-v", "error", "-i"]).arg(f).args(["-map", "0", "-map", "-0:a", "-c", "copy"]).arg(&new).status()?;
            if r.success() { std::fs::rename(&new, f)?; }
        }
    }
    bring(&out, to, work)
}

/// Whether a film has no sound.
fn silent(ff: &Path, f: &Path) -> Result<bool> {
    let o = gyre_engines::tools::hidden_command(ff.with_file_name("ffprobe.exe")).args(["-v", "error", "-select_streams", "a", "-show_entries", "stream=index", "-of", "csv=p=0"]).arg(f).output()?;
    Ok(o.stdout.iter().all(u8::is_ascii_whitespace))
}

/// Move what is finished to where the person wants it. Nothing there is ever replaced.
fn bring(out: &Path, to: &Path, work: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(to)?;
    let mut all: Vec<PathBuf> = std::fs::read_dir(out).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    // the film first, then what goes with it
    all.sort_by_key(|p| std::cmp::Reverse(p.metadata().map_or(0, |m| m.len())));
    if all.is_empty() { bail!("Nothing arrived"); }
    let mut done = vec![];
    for f in all {
        let (stem, ext) = (f.file_stem().unwrap_or_default().to_string_lossy().into_owned(), f.extension().unwrap_or_default().to_string_lossy().into_owned());
        let dst = crate::free_name(to, &stem, &ext);
        if std::fs::rename(&f, &dst).is_err() {
            std::fs::copy(&f, &dst)?;
            let _ = std::fs::remove_file(&f);
        }
        done.push(dst);
    }
    let _ = std::fs::remove_dir_all(work);
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_page_is_read() {
        let v = json!({"title": "A film", "uploader": "Somebody", "extractor_key": "Youtube", "duration": 100, "thumbnails": [{"url": "https://i.org/s.jpg", "width": 120}, {"url": "https://i.org/m.jpg", "width": 640}, {"url": "https://i.org/l.webp", "width": 1280}],
            "subtitles": {"en": [], "live_chat": []},
            "formats": [{"ext": "mhtml", "vcodec": "none"}, {"vcodec": "none", "acodec": "opus", "filesize": 1000}, {"vcodec": "avc1", "acodec": "none", "width": 1920, "height": 1080, "filesize": 9000}, {"vcodec": "vp9", "acodec": "none", "width": 1080, "height": 1920, "tbr": 1.0}, {"vcodec": "avc1", "acodec": "mp4a", "width": 640, "height": 360, "filesize_approx": 500}]});
        let l = read(&v, "x".into()).unwrap();
        assert_eq!((l.title.as_str(), l.by.as_str(), l.site.as_str(), l.song), ("A film", "Somebody", "YouTube", 1000));
        assert_eq!(l.sizes, [Size { name: 1080, side: 1080, bytes: 10000 }, Size { name: 360, side: 360, bytes: 500 }], "the short side counts, and the sound with it");
        assert_eq!([(1920, 818), (2048, 872), (640, 272), (1440, 1080), (608, 1080), (2560, 1080), (0, 500)].map(|s| called(s.0, s.1)), [1080, 1080, 360, 1080, 608, 1440, 500]);
        assert_eq!((l.thumb.as_str(), l.subs.clone(), l.film), ("https://i.org/m.jpg", vec!["en".to_string()], true));
        let v = json!({"title": "Many", "extractor_key": "YoutubeTab", "entries": [{"title": "One", "url": "https://a.org/1", "duration": 5}, {"title": "gone", "url": "x"}, {"url": "https://a.org/2"}]});
        let l = read(&v, String::new()).unwrap();
        assert_eq!((l.list.len(), l.list[1].title.as_str(), l.site.as_str()), (2, "https://a.org/2", "YouTube"));
        assert!(read(&json!({"title": "Nothing"}), String::new()).is_none());
    }

    #[test]
    fn the_way_only_goes_forward() {
        let mut e = Ear { file: "mp4".into(), ..Default::default() };
        assert!(e.hear(r#"~b|[900, null]|[null, 100]|"https://i.org/t.jpg"|"A | B""#));
        assert_eq!((e.now.title.as_str(), e.now.thumb.as_str(), e.parts.clone()), ("A | B", "https://i.org/t.jpg", vec![900.0, 100.0]));
        let mut last = 0.0;
        for (l, says) in [("~p|downloading|450|900|NA|50|NA|NA|avc1|none|137", "Downloading the video"), ("~p|finished|900|900|NA|50|NA|NA|avc1|none|137", "Downloading the video"), ("~p|downloading|20|100|NA|10|NA|NA|none|mp4a|140", "Downloading the sound"), ("~p|finished|100|100|NA|10|NA|NA|none|mp4a|140", "Downloading the sound")] {
            assert!(e.hear(l));
            let at = e.now.at.unwrap();
            assert!(at >= last && e.now.says == says, "{l}: {at} {}", e.now.says);
            last = at;
        }
        assert_eq!((last, e.now.have, e.now.of), (1.0, 1000, 1000));
        assert!(e.hear("~w|Merger|started") && e.now.says.contains("Joining") && e.now.at.is_none());
        assert!(!e.hear("~w|Merger|finished") && !e.hear("~w|MoveFiles|started") && !e.hear("[youtube] something"));
        e.hear("~f|C:\\a|b.mp4");
        assert_eq!(e.files, [PathBuf::from("C:\\a|b.mp4")]);
    }

    #[test]
    fn options_say_what_was_chosen() {
        let has = |a: &[String], t: &str| a.join(" ").contains(t);
        let a = args(&Want { most: 720, file: "mp4".into(), ..Default::default() });
        assert!(has(&a, "res:720,fps,vcodec:h264") && has(&a, "--remux-video mp4") && !has(&a, "-x"), "{a:?}");
        let a = args(&Want { what: What::Sound, file: "mp3".into(), ..Default::default() });
        assert!(has(&a, "-f ba/b -x") && has(&a, "--audio-format mp3") && !has(&a, "--remux-video"), "{a:?}");
        let a = args(&Want { file: "mp4".into(), from: "1:20".into(), to: "2:05.5".into(), before: "50% ".into(), ..Default::default() });
        assert!(has(&a, "--download-sections *80-125.5") && has(&a, "-o 50%% %(title)"), "{a:?}");
        let w = |t: &str| Want::read(&t.split(' ').map(String::from).collect::<Vec<_>>());
        assert_eq!((w("720").most, w("720").file.as_str(), w("mp3").what, w("mute 480p").what, w("best mkv").file.as_str()), (720, "mp4", What::Sound, What::Mute, "mkv"));
        assert_eq!(split(r#"--a "b c"  -d """#), ["--a", "b c", "-d", ""]);
        assert_eq!((seconds("1:20"), seconds("0:01:20,5"), seconds("x"), seconds("")), (Some(80.0), Some(80.5), None, None));
    }

    /// `GYRE_LINK=https://… GYRE_WANT="720 mp4" cargo test -p gyre-tools saves_a_real_page -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn saves_a_real_page() {
        let (url, stop) = (std::env::var("GYRE_LINK").unwrap(), CancelToken::new());
        for (k, v) in std::env::var("SET").unwrap_or_default().split_whitespace().filter_map(|p| p.split_once('=')) { prefs::set(k, v); }
        let t = std::time::Instant::now();
        let l = look(&url, &stop).unwrap();
        println!("{:.1?} {:?} by {:?} on {:?}, {} s, {:?}, song {}, {} in the list, subs {:?}, thumb {}", t.elapsed(), l.title, l.by, l.site, l.seconds, l.sizes, l.song, l.list.len(), l.subs, l.thumb);
        println!("picture {}", l.picture);
        let Ok(want) = std::env::var("GYRE_WANT") else { return };
        let work = std::env::temp_dir().join(format!("gyre-load-{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("page.json"), &l.json).unwrap();
        let mut w = Want::read(&want.split(' ').map(String::from).collect::<Vec<_>>());
        (w.from, w.to) = (std::env::var("GYRE_FROM").unwrap_or_default(), std::env::var("GYRE_TO").unwrap_or_default());
        let url = if l.picture.is_empty() { url } else { (w.what, w.before) = (What::Picture, l.title.clone()); l.picture.clone() };
        let (t, mut last) = (std::time::Instant::now(), String::new());
        // `GYRE_STOP=0.4` stops it there once, and goes on after that
        if let Some(at) = std::env::var("GYRE_STOP").ok().and_then(|v| v.parse::<f32>().ok()) {
            let once = CancelToken::new();
            let e = save(&url, &w, &args(&w), &work, Path::new("."), &once, &mut |n| if n.at.is_some_and(|a| a > at) { once.cancel(); });
            println!("{:5.1} s  stopped: {:?}, kept {:?}", t.elapsed().as_secs_f32(), e.err().map(|e| e.to_string()), std::fs::read_dir(work.join("parts")).map(|d| d.flatten().map(|e| (e.file_name(), e.metadata().map(|m| m.len()).unwrap_or(0))).collect::<Vec<_>>()));
        }
        let f = save(&url, &w, &args(&w), &work, Path::new(&std::env::var("GYRE_OUT").unwrap()), &stop, &mut |n| {
            if n.says != last || last.is_empty() { println!("{:5.1} s  {} {:?} {} of {}, {:.1} MB/s", t.elapsed().as_secs_f32(), n.says, n.at, n.have, n.of, n.speed / 1e6); last = n.says.clone(); }
            if !n.without.is_empty() { last = format!("{} (without {})", n.says, n.without); }
        }).unwrap();
        println!("{:.1?} without {last:?} {f:?} {:?}", t.elapsed(), f[0].metadata().unwrap().len());
        assert!(!work.exists());
    }
}
