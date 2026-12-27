//! Send files to a phone in the same network: a page that only this window's link opens, and only while it is open.

use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::pictures::Pictures;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::words::tr;
use crate::{app, jobs, shell};
use anyhow::{Context, Result};
use gyre_tools::recipe::Recipe;
use gyre_tools::{run, size, Temp};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Shop {
    /// Name on the page, and the file.
    files: Mutex<Vec<(String, PathBuf)>>,
    ready: AtomicBool,
    closed: AtomicBool,
    fetched: AtomicUsize,
    secret: String,
    _zips: Mutex<Option<Temp>>,
}

pub struct Phone {
    win: Win,
    shop: Arc<Shop>,
    link: String,
    title: String,
    pictures: Pictures,
    copied: f32,
}

/// The address of this PC in the network it is in. Nothing is sent to find out.
fn address() -> Result<String> {
    let s = UdpSocket::bind("0.0.0.0:0")?;
    s.connect("192.0.2.1:9").context("This PC is in no network")?;
    let ip = s.local_addr()?.ip();
    anyhow::ensure!(!ip.is_loopback() && !ip.is_unspecified(), "This PC is in no network");
    Ok(ip.to_string())
}

fn secret() -> Result<String> {
    let mut b = [0u8; 12];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok()? };
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}

impl Phone {
    pub fn new(gpu: &Gpu, files: Vec<PathBuf>) -> Result<Phone> {
        let ip = address()?;
        // tests and pictures of the window must not make Windows ask about the network
        let l = TcpListener::bind(if std::env::var_os("GYRE_HOME").is_some() { "127.0.0.1:0" } else { "0.0.0.0:0" }).context("The network did not let Gyre in")?;
        let link = format!("http://{ip}:{}/", l.local_addr()?.port());
        let shop = Arc::new(Shop { files: Mutex::new(vec![]), ready: AtomicBool::new(false), closed: AtomicBool::new(false), fetched: AtomicUsize::new(0), secret: secret()?, _zips: Mutex::new(None) });
        let title = jobs::title(&files);
        let link = format!("{link}{}", shop.secret);
        let s = shop.clone();
        std::thread::spawn(move || {
            let list = pack(files, &s);
            *s.files.lock().unwrap_or_else(|e| e.into_inner()) = list;
            s.ready.store(true, Relaxed);
            app::wake();
        });
        let s = shop.clone();
        std::thread::spawn(move || serve(l, s));
        let win = Win::new(gpu, "Send to phone", (440.0, 600.0), (0.0, 0.0), None, WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, WS_EX_TOPMOST)?;
        Ok(Phone { win, shop, link, title, pictures: Pictures::default(), copied: 9.0 })
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        self.shop.closed.store(true, Relaxed);
    }
}

/// Folders go as one zip each.
fn pack(files: Vec<PathBuf>, shop: &Shop) -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    let tmp = Temp::new().ok();
    for f in files {
        let file = if f.is_dir() {
            let never = gyre_tools::CancelToken::new();
            let made = tmp.as_ref().and_then(|t| run::run(std::slice::from_ref(&f), &Recipe::parse("zip").ok()?, &t.0, "", gyre_tools::Cx { say: &|_| {}, cancel: &never }).ok());
            made.and_then(|m| m.files.into_iter().next())
        } else {
            Some(f)
        };
        out.extend(file.map(|f| (f.file_name().unwrap_or_default().to_string_lossy().into_owned(), f)));
    }
    *shop._zips.lock().unwrap_or_else(|e| e.into_inner()) = tmp;
    out
}

fn serve(l: TcpListener, shop: Arc<Shop>) {
    let _ = l.set_nonblocking(true);
    while !shop.closed.load(Relaxed) {
        match l.accept() {
            Ok((c, _)) => {
                let s = shop.clone();
                std::thread::spawn(move || {
                    let _ = c.set_nonblocking(false);
                    let _ = c.set_read_timeout(Some(Duration::from_secs(20)));
                    let end = c.try_clone();
                    let _ = answer(c, &s);
                    // say goodbye and wait for the answer: a plain close can throw away what is still on its way
                    if let Ok(mut c) = end {
                        let _ = c.shutdown(std::net::Shutdown::Write);
                        let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
                        let _ = std::io::copy(&mut (&mut c).take(65_536), &mut std::io::sink());
                    }
                });
            }
            Err(_) => std::thread::sleep(Duration::from_millis(60)),
        }
    }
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

fn clean(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn percent(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn answer(c: TcpStream, shop: &Shop) -> Result<()> {
    let mut r = BufReader::new(c.try_clone()?.take(16_384));
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut range = None;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some(v) = h.to_ascii_lowercase().strip_prefix("range: bytes=") {
            let (a, b) = v.trim().split_once('-').unwrap_or((v.trim(), ""));
            range = Some((a.parse::<u64>().ok(), b.parse::<u64>().ok()));
        }
    }
    let mut c = c;
    let mut part = line.split(' ');
    let (verb, path) = (part.next().unwrap_or_default(), part.next().unwrap_or_default());
    let mut p = path.trim_start_matches('/').split('/');
    let known = p.next() == Some(shop.secret.as_str());
    if !known || !matches!(verb, "GET" | "HEAD") {
        c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
        return Ok(());
    }
    let files = shop.files.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let file = p.next().and_then(|i| i.parse::<usize>().ok()).and_then(|i| files.get(i));
    let Some((name, f)) = file else {
        let b = page(&files, &shop.secret, shop.ready.load(Relaxed));
        write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n", b.len())?;
        if verb == "GET" {
            c.write_all(b.as_bytes())?;
        }
        return Ok(());
    };
    send(&mut c, f, name, range, p.next() == Some("save"), verb == "HEAD", shop)
}

fn send(c: &mut TcpStream, f: &Path, name: &str, range: Option<(Option<u64>, Option<u64>)>, save: bool, head: bool, shop: &Shop) -> Result<()> {
    let mut file = std::fs::File::open(f)?;
    let len = file.metadata()?.len();
    // phones ask for films in pieces
    let (from, to) = match range {
        Some((Some(a), b)) => (a, b.map_or(len, |b| (b + 1).min(len))),
        Some((None, Some(last))) => (len.saturating_sub(last), len),
        _ => (0, len),
    };
    if from > to || (from >= len && len > 0) {
        write!(c, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{len}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
        return Ok(());
    }
    let status = if range.is_some() { "206 Partial Content" } else { "200 OK" };
    write!(c, "HTTP/1.1 {status}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n", mime(name), to - from)?;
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
    while left > 0 && !shop.closed.load(Relaxed) {
        let n = file.read(&mut b[..(1usize << 17).min(left as usize)])?;
        if n == 0 {
            break;
        }
        c.write_all(&b[..n])?;
        left -= n as u64;
    }
    if to == len && left == 0 {
        shop.fetched.fetch_add(1, Relaxed);
        app::wake();
    }
    Ok(())
}

fn page(files: &[(String, PathBuf)], secret: &str, ready: bool) -> String {
    let mut list = String::new();
    for (i, (name, f)) in files.iter().enumerate() {
        let m = mime(name);
        let src = format!("/{secret}/{i}");
        let show = if m.starts_with("image/") { format!("<img src=\"{src}\" alt=\"\" loading=\"lazy\">") } else if m.starts_with("video/") { format!("<video src=\"{src}\" controls playsinline preload=\"metadata\"></video>") } else if m.starts_with("audio/") { format!("<audio src=\"{src}\" controls></audio>") } else { String::new() };
        let bytes = f.metadata().map_or(0, |m| m.len());
        list += &format!("<li>{show}<p>{}<small>{}</small></p><a href=\"{src}/save\">{}</a></li>", clean(name), size(bytes), tr("Save"));
    }
    let wait = if ready { String::new() } else { format!("<meta http-equiv=\"refresh\" content=\"2\"><p>{}</p>", tr("Getting the files ready")) };
    format!("<!doctype html><html lang=\"{}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Gyre</title><style>\
        :root{{color-scheme:dark}}body{{margin:0;padding:28px 18px 60px;background:#0c0809;color:#f7eef0;font:17px/1.45 system-ui,sans-serif}}h1{{font-size:26px;margin:0 0 20px}}\
        ul{{list-style:none;margin:0;padding:0;display:grid;gap:22px}}li{{display:grid;gap:12px}}img,video{{width:100%;border-radius:16px;background:#1c1415}}audio{{width:100%}}\
        p{{margin:0;overflow-wrap:anywhere}}small{{display:block;color:#cdbec1;font-size:15px}}a{{display:block;text-align:center;padding:15px;border-radius:99px;background:#f7eef0;color:#0c0809;font-weight:650;text-decoration:none}}</style>\
        <h1>{}</h1>{wait}<ul>{list}</ul></html>", crate::words::now(), tr("From your PC"))
}

impl Panel for Phone {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, _) = self.win.begin(gpu, text, ink, paper)?;
        let ui = &mut self.win.ui;
        let esc = ui.key(VK_ESCAPE);
        let x = 32.0;
        let mut y = 20.0;
        y += p.say("Send to phone", &page.font, 26.0, 600.0, x, y, w - x * 2.0, false, ink, 1.0).1 + 1.0;
        y += p.say(&self.title, FALLBACK, 13.5, 400.0, x, y, w - x * 2.0, false, ink, 0.86).1 + 16.0;
        let side = w - x * 2.0 - 40.0;
        let a = area(x + 20.0, y, side, side);
        p.fill(a, 22.0, [1.0; 3], 1.0);
        let link = self.link.clone();
        if let Some((b, _)) = self.pictures.get(gpu, "code", move || Some(gyre_tools::svg::draw(&run::qr(&link).ok()?, 1024, 1024).ok()?)) {
            p.image(&b, a, 22.0, 1.0);
        }
        y += side + 18.0;
        let n = self.shop.fetched.load(Relaxed);
        let say = if n > 0 { format!("Sent {n} times") } else if self.shop.ready.load(Relaxed) { "Point the camera of your phone at the code".into() } else { "Getting the files ready".into() };
        y += p.say(&say, FALLBACK, 15.0, 600.0, x, y, w - x * 2.0, true, ink, 1.0).1 + 5.0;
        y += p.say("Phone and PC must be in the same Wi-Fi. The link works until you close this window. Windows may ask once if Gyre may use the network.", FALLBACK, 13.5, 400.0, x, y, w - x * 2.0, true, ink, 0.86).1 + 16.0;
        self.copied += ui.dt;
        let word = if self.copied < 1.6 { "Copied" } else { "Copy the link" };
        let click = ui.button(&p, 1, area(x, y, w - x * 2.0, 42.0), word, 0.0, ink, paper);
        y += 42.0 + 24.0;
        self.win.end(gpu)?;
        self.win.fit(w, y);
        if click {
            shell::copy_text(&self.link)?;
            self.copied = 0.0;
        }
        self.win.lively = self.pictures.busy() || self.copied < 1.8;
        if esc {
            app::send(app::Event::Closed(self.win.hwnd.0 as isize));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(port: u16, path: &str, more: &str) -> Vec<u8> {
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(c, "GET {path} HTTP/1.1\r\nHost: x\r\n{more}\r\n").unwrap();
        let mut b = vec![];
        c.read_to_end(&mut b).unwrap();
        b
    }

    #[test]
    fn only_the_link_opens_the_page_and_films_come_in_pieces() {
        let d = std::env::temp_dir().join(format!("gyre-phone-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a <b>.txt".replace(['<', '>'], "_"));
        std::fs::write(&f, "0123456789").unwrap();
        let shop = Arc::new(Shop { files: Mutex::new(vec![("a <b>.txt".into(), f)]), ready: AtomicBool::new(true), closed: AtomicBool::new(false), fetched: AtomicUsize::new(0), secret: secret().unwrap(), _zips: Mutex::new(None) });
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let s = shop.clone();
        let t = std::thread::spawn(move || serve(l, s));
        let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
        let k = &shop.secret;
        assert!(text(ask(port, "/", "")).starts_with("HTTP/1.1 404"));
        assert!(text(ask(port, "/wrong/0", "")).starts_with("HTTP/1.1 404"));
        let home = text(ask(port, &format!("/{k}"), ""));
        assert!(home.starts_with("HTTP/1.1 200") && home.contains("a &lt;b&gt;.txt"), "{home}");
        assert!(text(ask(port, &format!("/{k}/0"), "")).ends_with("0123456789"));
        let some = text(ask(port, &format!("/{k}/0"), "Range: bytes=2-4\r\n"));
        assert!(some.starts_with("HTTP/1.1 206") && some.contains("bytes 2-4/10") && some.ends_with("234"), "{some}");
        assert!(text(ask(port, &format!("/{k}/0"), "Range: bytes=-3\r\n")).ends_with("789"));
        assert!(text(ask(port, &format!("/{k}/0"), "Range: bytes=99-\r\n")).starts_with("HTTP/1.1 416"));
        assert_eq!(shop.fetched.load(Relaxed), 2);
        shop.closed.store(true, Relaxed);
        t.join().unwrap();
        std::fs::remove_dir_all(d).unwrap();
    }
}
