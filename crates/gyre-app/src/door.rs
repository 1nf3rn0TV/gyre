//! A small page of this PC for a phone: it takes files from here, and sends files and words to here. Only the link
//! opens it, and only while its window is open.

use crate::jobs::{self, Finished};
use crate::words::tr;
use crate::{app, devices, pictures, shell};
use anyhow::{bail, Context, Result};
use gyre_tools::recipe::Recipe;
use gyre_tools::{run, Temp};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, UNIX_EPOCH};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

const PAGE: &str = include_str!("../pages/phone.html");
const ICON: &[u8] = include_bytes!("../pages/icon.png");
// the fonts of the website
const UNBOUNDED: &[u8] = include_bytes!("../../../site/fonts/unbounded.woff2");
const OUTFIT: &[u8] = include_bytes!("../../../site/fonts/outfit.woff2");
/// The most that comes in one go. The page sends files in pieces smaller than this.
const PIECE: u64 = 32 << 20;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn secret() -> Result<String> {
    let mut b = [0u8; 12];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok()? };
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Default)]
pub struct Door {
    /// Name on the page, and the file.
    files: Mutex<Vec<(String, PathBuf)>>,
    busy: AtomicUsize,
    /// Connections right now.
    talks: AtomicUsize,
    closed: AtomicBool,
    pub fetched: AtomicUsize,
    /// Files that came in.
    pub came: AtomicUsize,
    /// The phone may send files here too.
    pub takes: AtomicBool,
    /// There is a way in from the internet. It ends on this PC itself, so whoever knocks from here comes from there.
    pub far: AtomicBool,
    pub takes_far: AtomicBool,
    pub secret: String,
    to: PathBuf,
    loads: Mutex<HashMap<u64, Arc<Load>>>,
    zips: Mutex<Vec<Temp>>,
}

/// Files on their way from the phone.
struct Load {
    files: Vec<Mutex<Coming>>,
    have: AtomicU64,
    all: u64,
    /// Over the internet, so it is marked like a download.
    far: bool,
    over: AtomicBool,
    last: Mutex<Instant>,
}
struct Coming {
    name: PathBuf,
    size: u64,
    /// When it was changed last, in milliseconds.
    when: u64,
    at: u64,
    part: PathBuf,
    done: Option<PathBuf>,
}

impl Door {
    pub fn open(l: TcpListener, files: Vec<PathBuf>, to: PathBuf) -> Result<Arc<Door>> {
        let d = Arc::new(Door { secret: secret()?, takes: AtomicBool::new(true), to, ..Door::default() });
        d.add(files);
        let s = d.clone();
        // halves that a Gyre left behind when it was ended in the middle
        for f in std::fs::read_dir(&d.to).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            let old = || f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(86_400)));
            if n.starts_with(".gyre-") && n.ends_with(".part") && old() { let _ = std::fs::remove_file(f.path()); }
        }
        std::thread::spawn(move || s.serve(l));
        Ok(d)
    }
    /// More files for the phone. Folders go as one zip each.
    pub fn add(self: &Arc<Self>, files: Vec<PathBuf>) {
        if files.is_empty() { return; }
        self.busy.fetch_add(1, Relaxed);
        let me = self.clone();
        std::thread::spawn(move || {
            let tmp = Temp::new().ok();
            for f in files {
                let file = if f.is_dir() {
                    let never = gyre_tools::CancelToken::new();
                    let made = tmp.as_ref().and_then(|t| run::run(std::slice::from_ref(&f), &Recipe::parse("zip").ok()?, &t.0, "", gyre_tools::Cx { say: &|_| {}, cancel: &never }).ok());
                    made.and_then(|m| m.files.into_iter().next())
                } else {
                    Some(f)
                };
                lock(&me.files).extend(file.map(|f| (f.file_name().unwrap_or_default().to_string_lossy().into_owned(), f)));
            }
            lock(&me.zips).extend(tmp);
            me.busy.fetch_sub(1, Relaxed);
            app::wake();
        });
    }
    pub fn ready(&self) -> bool {
        self.busy.load(Relaxed) == 0
    }
    pub fn close(&self) {
        self.closed.store(true, Relaxed);
    }

    fn serve(self: &Arc<Self>, l: TcpListener) {
        let _ = l.set_nonblocking(true);
        while !self.closed.load(Relaxed) {
            match l.accept() {
                Ok((c, from)) => {
                    // nobody with good reasons needs more at once
                    if self.talks.load(Relaxed) > 64 { continue; }
                    self.talks.fetch_add(1, Relaxed);
                    let s = self.clone();
                    let far = from.ip().is_loopback() && self.far.load(Relaxed);
                    std::thread::spawn(move || {
                        let _com = shell::Com::new();
                        let _ = c.set_nonblocking(false);
                        let _ = c.set_read_timeout(Some(Duration::from_secs(20)));
                        let end = c.try_clone();
                        let _ = s.answer(c, far);
                        // say goodbye and wait for the answer: a plain close can throw away what is still on its way
                        if let Ok(mut c) = end {
                            let _ = c.shutdown(std::net::Shutdown::Write);
                            let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
                            let _ = std::io::copy(&mut (&mut c).take(65_536), &mut std::io::sink());
                        }
                        s.talks.fetch_sub(1, Relaxed);
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    fn answer(self: &Arc<Self>, c: TcpStream, far: bool) -> Result<()> {
        let takes = if far { &self.takes_far } else { &self.takes }.load(Relaxed);
        let mut r = BufReader::with_capacity(1 << 17, c.try_clone()?);
        let mut c = c;
        let (mut line, mut room) = (String::new(), 16_384u64);
        let mut read = |t: &mut String| -> Result<usize> {
            let n = (&mut r).take(room).read_line(t)?;
            room -= n as u64;
            Ok(n)
        };
        read(&mut line)?;
        let (mut range, mut length) = (None, None);
        loop {
            let mut h = String::new();
            if read(&mut h)? == 0 || h.trim().is_empty() {
                break;
            }
            let h = h.to_ascii_lowercase();
            if let Some(v) = h.strip_prefix("range: bytes=") {
                let (a, b) = v.trim().split_once('-').unwrap_or((v.trim(), ""));
                range = Some((a.parse::<u64>().ok(), b.parse::<u64>().ok()));
            } else if let Some(v) = h.strip_prefix("content-length:") {
                length = v.trim().parse::<u64>().ok();
            }
        }
        let mut part = line.split(' ');
        let (verb, path) = (part.next().unwrap_or_default(), part.next().unwrap_or_default());
        let p: Vec<&str> = path.trim_start_matches('/').trim_end_matches('/').split('/').collect();
        if p[0] != self.secret {
            return say(&mut c, "404 Not Found", "text/plain", "");
        }
        match (verb, &p[1..]) {
            ("GET" | "HEAD", []) => {
                let nonce = secret()?;
                let b = page(&nonce).replace("{home}", &format!("/{}", self.secret));
                write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nX-Robots-Tag: noindex\r\n\
                    Content-Security-Policy: default-src 'none'; img-src 'self'; media-src 'self'; connect-src 'self'; font-src 'self'; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n", b.len())?;
                if verb == "GET" { c.write_all(b.as_bytes())?; }
                Ok(())
            }
            ("GET", ["list"]) => {
                let files: Vec<Value> = lock(&self.files).iter().map(|(n, f)| json!({"name": n, "size": f.metadata().map_or(0, |m| m.len()), "kind": mime(n).split('/').next()})).collect();
                say(&mut c, "200 OK", "application/json", &json!({"ready": self.ready(), "takes": takes, "files": files}).to_string())
            }
            ("GET", ["all"]) => self.all(&mut c),
            ("GET", [own @ ("icon" | "unbounded" | "outfit")]) => {
                let (kind, b) = match *own { "icon" => ("image/png", ICON), "unbounded" => ("font/woff2", UNBOUNDED), _ => ("font/woff2", OUTFIT) };
                write!(c, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: max-age=86400\r\nConnection: close\r\n\r\n", b.len())?;
                Ok(c.write_all(b)?)
            }
            ("GET", [i, "small"]) => {
                let f = i.parse().ok().and_then(|i: usize| lock(&self.files).get(i).cloned());
                let Some(f) = f else { return say(&mut c, "404 Not Found", "text/plain", "") };
                // Explorer can return a file icon or a flattened bitmap when thumbnails are disabled.
                let png = || {
                    if gyre_tools::kind::ext_of(&f.1) != "png" { return None; }
                    let mut reader = image::ImageReader::open(&f.1).ok()?;
                    reader.set_format(image::ImageFormat::Png);
                    let mut limits = image::Limits::default();
                    limits.max_alloc = Some(64 * 1024 * 1024);
                    reader.limits(limits);
                    let mut image = reader.decode().ok()?;
                    if image.width().max(image.height()) > 960 { image = image.thumbnail(960, 960); }
                    Some(image.into_rgba8())
                };
                let Some(px) = png().or_else(|| pictures::thumb(&f.1, 960)) else { return say(&mut c, "404 Not Found", "text/plain", "") };
                let mut b = vec![];
                // a JPG has no clear places, so they take the colour of the card
                let mut flat = image::RgbaImage::from_pixel(px.width(), px.height(), image::Rgba([10, 7, 9, 255]));
                image::imageops::overlay(&mut flat, &px, 0, 0);
                image::DynamicImage::ImageRgba8(flat).to_rgb8().write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Jpeg)?;
                write!(c, "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", b.len())?;
                Ok(c.write_all(&b)?)
            }
            ("GET" | "HEAD", [i, rest @ ..]) => {
                let f = i.parse().ok().and_then(|i: usize| lock(&self.files).get(i).cloned());
                let Some((name, f)) = f else { return say(&mut c, "404 Not Found", "text/plain", "") };
                self.send(&mut c, &f, &name, range, rest == ["save"], verb == "HEAD")
            }
            ("POST", _) if !takes => say(&mut c, "403 Forbidden", "application/json", &json!({"why": tr("This PC takes no files")}).to_string()),
            ("POST", ["plan"]) => {
                let b = body(&mut r, length, 2 << 20)?;
                let (code, a) = match self.plan(&serde_json::from_slice(&b)?, far) { Ok(id) => ("200 OK", json!({"id": id})), Err(e) => ("507 Insufficient Storage", json!({"why": tr(&format!("{e}"))})) };
                say(&mut c, code, "application/json", &a.to_string())
            }
            ("POST", ["in", id, i, at]) => {
                let load = lock(&self.loads).get(&id.parse()?).cloned();
                let i: usize = i.parse()?;
                // the last answer may get lost on its way, so a file that is here stays "done" when it is asked for again
                let (code, a) = match load.filter(|l| !l.over.load(Relaxed) || l.files.get(i).is_some_and(|f| lock(f).done.is_some())) {
                    Some(l) => self.piece(&l, i, at.parse()?, &mut r, length.context("no length")?)?,
                    None => ("410 Gone", json!({"why": tr("Your PC stopped it")})),
                };
                say(&mut c, code, "application/json", &a.to_string())
            }
            ("POST", ["text"]) => {
                let b = body(&mut r, length, 1 << 20)?;
                let t = String::from_utf8_lossy(&b).trim().to_string();
                if !t.is_empty() { app::hand(app::Event::Words(t)); }
                say(&mut c, "200 OK", "application/json", "{}")
            }
            _ => say(&mut c, "404 Not Found", "text/plain", ""),
        }
    }

    /// What the phone wants to send. A card shows how it goes.
    fn plan(self: &Arc<Self>, v: &Value, far: bool) -> Result<u64> {
        let v = v.as_array().context("no list")?;
        if v.is_empty() || v.len() > 5000 { bail!("That is too much at once") }
        let id = u64::from_str_radix(&secret()?[..13], 16)?;
        let mut files = vec![];
        for (i, f) in v.iter().enumerate() {
            let name = devices::harmless(f[0].as_str().unwrap_or_default().rsplit(['/', '\\']).next().unwrap_or_default()).and_then(|n| n.file_name().map(PathBuf::from)).unwrap_or_else(|| "file".into());
            files.push(Mutex::new(Coming { name, size: f[1].as_u64().context("no size")?, when: f[2].as_u64().unwrap_or(0), at: 0, part: self.to.join(format!(".gyre-{id:x}-{i}.part")), done: None }));
        }
        let all: u64 = files.iter().map(|f| lock(f).size).fold(0, u64::saturating_add);
        std::fs::create_dir_all(&self.to)?;
        if gyre_tools::win::free_space(&self.to).is_some_and(|free| all > free) { bail!("Your PC has no room for it") }
        let load = Arc::new(Load { files, have: AtomicU64::new(0), all, far, over: AtomicBool::new(false), last: Mutex::new(Instant::now()) });
        {
            let mut l = lock(&self.loads);
            l.retain(|_, l| !l.over.load(Relaxed));
            if l.len() > 20 { bail!("That is too much at once") }
            l.insert(id, load.clone());
        }
        let me = self.clone();
        let names: Vec<PathBuf> = load.files.iter().map(|f| lock(f).name.clone()).collect();
        let title = jobs::title(&names);
        app::hand(app::Event::Watch(jobs::quick(&title.clone(), "", vec![], move |j| me.follow(&load, &title, j))));
        Ok(id)
    }

    fn follow(&self, l: &Load, title: &str, j: &jobs::Job) -> Result<Finished> {
        let n = l.files.len();
        let gone = loop {
            let done = l.files.iter().filter(|f| lock(f).done.is_some()).count();
            if done == n { break None; }
            j.at(l.have.load(Relaxed) as f32 / l.all.max(1) as f32);
            j.tell(title, &if n > 1 { format!("{} {} / {n}", tr("From your phone,"), done + 1) } else { tr("From your phone").into_owned() });
            if j.cancel.is_cancelled() || self.closed.load(Relaxed) { break Some("Cancelled"); }
            if lock(&l.last).elapsed() > Duration::from_secs(180) { break Some("The phone went away"); }
            devices::stay_awake();
            std::thread::sleep(Duration::from_millis(60));
        };
        l.over.store(true, Relaxed);
        let mut files = vec![];
        for f in &l.files {
            let f = lock(f);
            match &f.done { Some(d) => files.push(d.clone()), None => { let _ = std::fs::remove_file(&f.part); } }
        }
        app::wake();
        match gone {
            Some(why) if files.is_empty() => bail!("{why}"),
            Some(_) => Ok(Finished { title: "Not all of it came".into(), note: format!("{} of {n}", files.len()), files }),
            None => Ok(Finished { title: "Received".into(), note: "from your phone".into(), files }),
        }
    }

    /// The next piece of a file. The answer says how much of it is here, so the phone goes on from there.
    fn piece(&self, l: &Load, i: usize, at: u64, r: &mut impl Read, len: u64) -> Result<(&'static str, Value)> {
        let mut f = lock(l.files.get(i).context("no such file")?);
        if len > PIECE { return Ok(("413 Content Too Large", json!({}))); }
        if at != f.at || f.done.is_some() || at + len > f.size {
            std::io::copy(&mut r.take(len), &mut std::io::sink())?;
            return Ok((if f.done.is_some() { "200 OK" } else { "409 Conflict" }, json!({"at": f.at, "done": f.done.is_some()})));
        }
        let mut out = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&f.part)?;
        out.seek(SeekFrom::Start(at))?;
        let (mut left, mut b) = (len, vec![0u8; 1 << 17]);
        while left > 0 && !l.over.load(Relaxed) {
            let n = r.read(&mut b[..(1usize << 17).min(left as usize)])?;
            if n == 0 { bail!("the connection ended") }
            out.write_all(&b[..n])?;
            // what is written counts, also when the rest never comes
            f.at += n as u64;
            left -= n as u64;
            l.have.fetch_add(n as u64, Relaxed);
            *lock(&l.last) = Instant::now();
        }
        if l.over.load(Relaxed) { return Ok(("410 Gone", json!({"why": tr("Your PC stopped it")}))); }
        if f.at == f.size {
            if f.when > 0 { let _ = out.set_modified(UNIX_EPOCH + Duration::from_millis(f.when)); }
            drop(out);
            let name = f.name.to_string_lossy().into_owned();
            // two files that are done in the same moment must not take the same name
            static NAMES: Mutex<()> = Mutex::new(());
            let _one = lock(&NAMES);
            let to = devices::free(&self.to, &name);
            std::fs::rename(&f.part, &to)?;
            if l.far { let mut z = to.clone().into_os_string(); z.push(":Zone.Identifier"); let _ = std::fs::write(z, "[ZoneTransfer]\r\nZoneId=3\r\n"); }
            f.done = Some(to);
            self.came.fetch_add(1, Relaxed);
            app::wake();
        }
        Ok(("200 OK", json!({"at": f.at, "done": f.done.is_some()})))
    }

    /// Everything as one zip, made while it is on its way.
    fn all(&self, c: &mut TcpStream) -> Result<()> {
        let files = lock(&self.files).clone();
        write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Disposition: attachment; filename=\"Gyre.zip\"\r\nConnection: close\r\n\r\n")?;
        let mut z = zip::ZipWriter::new_stream(std::io::BufWriter::with_capacity(1 << 17, c));
        let mut used: Vec<String> = vec![];
        for (name, f) in &files {
            let (a, b) = name.rsplit_once('.').filter(|p| !p.0.is_empty()).map_or((name.clone(), String::new()), |(a, b)| (a.into(), format!(".{b}")));
            let name = std::iter::once(name.clone()).chain((2..).map(|n| format!("{a} ({n}){b}"))).find(|n| !used.contains(&n.to_lowercase())).unwrap_or_default();
            used.push(name.to_lowercase());
            let mut r = std::fs::File::open(f)?;
            let how = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(r.metadata()?.len() > 4_000_000_000);
            z.start_file(name, how)?;
            let mut b = vec![0u8; 1 << 17];
            loop {
                if self.closed.load(Relaxed) { bail!("closed") }
                let n = r.read(&mut b)?;
                if n == 0 { break; }
                z.write_all(&b[..n])?;
            }
        }
        z.finish()?.into_inner().flush()?;
        self.fetched.fetch_add(files.len(), Relaxed);
        app::wake();
        Ok(())
    }

    fn send(&self, c: &mut TcpStream, f: &Path, name: &str, range: Option<(Option<u64>, Option<u64>)>, save: bool, head: bool) -> Result<()> {
        let mut file = std::fs::File::open(f)?;
        let len = file.metadata()?.len();
        // phones ask for films in pieces
        let (from, to) = match range {
            Some((Some(a), b)) => (a, b.map_or(len, |b| b.saturating_add(1).min(len))),
            Some((None, Some(last))) => (len.saturating_sub(last), len),
            _ => (0, len),
        };
        if from > to || (from >= len && len > 0) {
            write!(c, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{len}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
            return Ok(());
        }
        let status = if range.is_some() { "206 Partial Content" } else { "200 OK" };
        write!(c, "HTTP/1.1 {status}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: sandbox; default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'\r\nConnection: close\r\n", mime(name), to - from)?;
        if range.is_some() {
            write!(c, "Content-Range: bytes {from}-{}/{len}\r\n", to.saturating_sub(1))?;
        }
        write!(c, "Content-Disposition: {}; filename*=UTF-8''{}\r\n\r\n", if save { "attachment" } else { "inline" }, percent(name))?;
        if head {
            return Ok(());
        }
        file.seek(SeekFrom::Start(from))?;
        let mut left = to - from;
        let mut b = vec![0u8; 1 << 17];
        while left > 0 && !self.closed.load(Relaxed) {
            let n = file.read(&mut b[..(1usize << 17).min(left as usize)])?;
            if n == 0 {
                break;
            }
            c.write_all(&b[..n])?;
            left -= n as u64;
        }
        if to == len && left == 0 {
            self.fetched.fetch_add(1, Relaxed);
            app::wake();
        }
        Ok(())
    }
}

fn say(c: &mut TcpStream, status: &str, kind: &str, b: &str) -> Result<()> {
    Ok(write!(c, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{b}", b.len())?)
}

fn body(r: &mut impl Read, len: Option<u64>, most: u64) -> Result<Vec<u8>> {
    let len = len.filter(|l| *l <= most).context("too long")?;
    let mut b = vec![];
    r.take(len).read_to_end(&mut b)?;
    if b.len() as u64 != len { bail!("the connection ended") }
    Ok(b)
}

fn mime(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "heic" => "image/heic",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn percent(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn page(nonce: &str) -> String {
    let w = json!({
        "head": tr("Send to your PC"), "hint": tr("Keep this page open until everything is there."), "choose": tr("Choose photos, films or files"),
        "words": tr("Words or a link for your PC"), "say": tr("Send the words"), "said": tr("Sent. Ready to paste on your PC"), "from": tr("From your PC"),
        "wait": tr("Getting the files ready"), "all": tr("Save all as one zip"), "gone": tr("Your PC does not answer. The link works while the window on your PC is open."),
        "save": tr("Save"), "sent": tr("Sent"), "lost": tr("Waiting for the network"), "no": tr("It did not work"),
    });
    // nothing in a script may close it
    PAGE.replace("{words}", &w.to_string().replace('<', "\\u003c")).replace("{lang}", crate::words::now()).replace("{nonce}", nonce)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn talk(port: u16, verb: &str, path: &str, more: &str, body: &[u8]) -> (u32, String, Vec<u8>) {
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(c, "{verb} {path} HTTP/1.1\r\nHost: x\r\n{more}").unwrap();
        if verb == "POST" { write!(c, "Content-Length: {}\r\n", body.len()).unwrap(); }
        c.write_all(b"\r\n").unwrap();
        c.write_all(body).unwrap();
        let mut b = vec![];
        c.read_to_end(&mut b).unwrap();
        let cut = b.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        let head = String::from_utf8_lossy(&b[..cut]).into_owned();
        (head[9..12].parse().unwrap(), head, b[cut..].to_vec())
    }
    fn there(word: &str, files: &[(&str, &[u8])]) -> (PathBuf, Arc<Door>, u16) {
        let d = std::env::temp_dir().join(format!("gyre-door-{word}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let files = files.iter().map(|(n, b)| { std::fs::write(d.join(n), b).unwrap(); d.join(n) }).collect();
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let door = Door::open(l, files, d.join("in")).unwrap();
        while !door.ready() { std::thread::sleep(Duration::from_millis(5)); }
        (d, door, port)
    }

    #[test]
    fn only_the_link_opens_the_page_and_films_come_in_pieces() {
        let (d, door, port) = there("out", &[("a & b.txt", b"0123456789"), ("c.png", b"no picture")]);
        let k = format!("/{}", door.secret);
        let get = |p: &str, more: &str| talk(port, "GET", p, more, b"");
        for p in ["/", "/wrong/0", "/wrong/list"] { assert_eq!(get(p, "").0, 404); }
        let home = get(&k, "");
        assert!(home.0 == 200 && home.1.contains("nonce-") && String::from_utf8_lossy(&home.2).contains("Send to your PC"));
        let list: Value = serde_json::from_slice(&get(&format!("{k}/list"), "").2).unwrap();
        assert_eq!(list["files"][0], json!({"name": "a & b.txt", "size": 10, "kind": "text"}));
        assert_eq!(get(&format!("{k}/0"), "").2, b"0123456789");
        let some = get(&format!("{k}/0"), "Range: bytes=2-4\r\n");
        assert!(some.0 == 206 && some.1.contains("bytes 2-4/10") && some.2 == b"234", "{}", some.1);
        assert_eq!(get(&format!("{k}/0"), "Range: bytes=-3\r\n").2, b"789");
        assert_eq!(get(&format!("{k}/0"), "Range: bytes=99-\r\n").0, 416);
        assert!(get(&format!("{k}/0/save"), "").1.contains("attachment; filename*=UTF-8''a%20%26%20b.txt"));
        assert_eq!(get(&format!("{k}/7"), "").0, 404);
        // all in one go
        let z = get(&format!("{k}/all"), "").2;
        let f = d.join("all.zip");
        std::fs::write(&f, &z).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&f).unwrap()).unwrap();
        let mut t = String::new();
        z.by_name("a & b.txt").unwrap().read_to_string(&mut t).unwrap();
        assert_eq!((t.as_str(), z.len()), ("0123456789", 2));
        door.close();
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_preview_keeps_the_whole_picture() {
        let d = std::env::temp_dir().join(format!("gyre-door-look-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("half.png");
        image::RgbaImage::from_fn(400, 200, |x, _| if x < 200 { image::Rgba([240, 200, 40, 255]) } else { image::Rgba([0, 0, 0, 0]) }).save(&p).unwrap();
        let (l, port) = { let l = TcpListener::bind("127.0.0.1:0").unwrap(); let p = l.local_addr().unwrap().port(); (l, p) };
        let door = Door::open(l, vec![p], d.join("in")).unwrap();
        while !door.ready() { std::thread::sleep(Duration::from_millis(5)); }
        let get = |p: &str| talk(port, "GET", &format!("/{}/{p}", door.secret), "", b"");
        assert_eq!(get("7/small").0, 404);
        let small = get("0/small");
        assert_eq!(small.0, 200);
        let px = image::load_from_memory(&small.2).unwrap().to_rgb8();
        let near = |x: u32, to: [u8; 3]| px.get_pixel(x, px.height() / 2).0.iter().zip(to).all(|(a, b)| a.abs_diff(b) < 14);
        assert!(near(px.width() / 4, [240, 200, 40]) && near(px.width() * 3 / 4, [10, 7, 9]));
        for own in ["unbounded", "outfit"] { let f = get(own); assert!(f.0 == 200 && f.2.starts_with(b"wOF2")); }
        assert!(String::from_utf8_lossy(&get("").2).contains("/outfit)"));
        door.close();
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_phone_sends_files_and_goes_on_after_a_lost_connection() {
        let (d, door, port) = there("in", &[]);
        let k = format!("/{}", door.secret);
        let post = |p: String, b: &[u8]| { let a = talk(port, "POST", &p, "", b); (a.0, serde_json::from_slice::<Value>(&a.2).unwrap_or_default()) };
        let big: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let plan = json!([["..\\..\\IMG 1.jpg", big.len(), 1_700_000_000_000u64], ["empty.txt", 0, 0], ["IMG 1.jpg", 3, 0]]).to_string();
        let (s, a) = post(format!("{k}/plan"), plan.as_bytes());
        assert_eq!(s, 200, "{a}");
        let id = a["id"].as_u64().unwrap();
        let at = |i: usize, at: usize| format!("{k}/in/{id}/{i}/{at}");
        assert_eq!(post(at(0, 0), &big[..100_000]), (200, json!({"at": 100_000, "done": false})));
        // half of a piece, then the network is gone
        {
            let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(c, "POST {} HTTP/1.1\r\nContent-Length: 200000\r\n\r\n", at(0, 100_000)).unwrap();
            c.write_all(&big[100_000..150_000]).unwrap();
        }
        std::thread::sleep(Duration::from_millis(300));
        let (s, a) = post(at(0, 100_000), &big[100_000..100_010]);
        assert_eq!((s, &a), (409, &json!({"at": 150_000, "done": false})), "it says where to go on");
        assert_eq!(post(at(0, 150_000), &big[150_000..]).1["done"], true);
        assert_eq!(post(at(1, 0), b"").1["done"], true);
        assert_eq!(post(at(2, 0), b"abc").1["done"], true);
        assert_eq!(post(at(2, 0), b"abcd").1["done"], true, "asked twice is no harm");
        assert!(std::fs::read(d.join("in/IMG 1.jpg")).unwrap() == big);
        assert_eq!(std::fs::read(d.join("in/IMG 1 (2).jpg")).unwrap(), b"abc");
        assert_eq!(std::fs::read(d.join("in/empty.txt")).unwrap(), b"");
        let when = d.join("in/IMG 1.jpg").metadata().unwrap().modified().unwrap();
        assert_eq!(when.duration_since(UNIX_EPOCH).unwrap().as_secs(), 1_700_000_000);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(post(at(2, 0), b"abc"), (200, json!({"at": 3, "done": true})), "also when it is over");
        assert_eq!(post(format!("{k}/plan"), json!([["a", u64::MAX / 2, 0]]).to_string().as_bytes()).0, 507);
        door.takes.store(false, Relaxed);
        assert_eq!(post(format!("{k}/plan"), plan.as_bytes()).0, 403);
        assert_eq!(std::fs::read_dir(d.join("in")).unwrap().count(), 3, "nothing half is left");
        door.close();
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Keeps the page open to look at it in a browser. `GYRE_LOOK=<file with the files, one a line>`
    #[test]
    #[ignore]
    fn look_at_it() {
        let list = std::env::var("GYRE_LOOK").unwrap_or_default();
        let files = std::fs::read_to_string(&list).unwrap_or_default().lines().map(PathBuf::from).collect();
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let door = Door::open(l, files, std::env::temp_dir().join("gyre-look")).unwrap();
        println!("http://127.0.0.1:{port}/{}", door.secret);
        std::thread::sleep(Duration::from_secs(std::env::var("GYRE_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(60)));
    }
}
