//! A link for other people. Either to this PC, through a tunnel of Cloudflare that is there as long as Gyre keeps it
//! open, or to a copy that a free file host keeps for a while.

use crate::helper::{self, Helper};
use crate::link::Tied;
use crate::{net, size, Cx};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

// ---------- from this PC ----------

/// The way in from the internet. It closes when this is dropped.
pub struct Tunnel {
    pub url: String,
    tied: Tied,
}
impl Drop for Tunnel {
    fn drop(&mut self) {
        self.tied.end();
    }
}

impl Tunnel {
    /// Lead a new address to this port of this PC. Takes a few seconds.
    pub fn open(port: u16, cx: Cx) -> Result<Tunnel> {
        let exe = helper::need(Helper::Tunnel)?;
        // a file with settings that somebody has for tunnels of their own would get in the way
        let none = helper::folder(Helper::Tunnel).join("none.yml");
        std::fs::write(&none, "")?;
        let mut c = gyre_engines::tools::hidden_command(&exe);
        c.args(["tunnel", "--config"]).arg(&none).args(["--no-autoupdate", "--metrics", "127.0.0.1:0", "--url", &format!("http://127.0.0.1:{port}")]).current_dir(std::env::temp_dir());
        let mut tied = Tied::start(&mut c)?;
        let lines = {
            let (s, r) = channel();
            let from = tied.child.stderr.take().context("no output")?;
            std::thread::spawn(move || BufReader::new(from).lines().map_while(std::result::Result::ok).for_each(|l| { let _ = s.send(l); }));
            r
        };
        // reading on keeps the program from waiting for somebody to read
        if let Some(o) = tied.child.stdout.take() { std::thread::spawn(move || { let _ = std::io::copy(&mut BufReader::new(o), &mut std::io::sink()); }); }
        let mut t = Tunnel { url: String::new(), tied };
        t.url = t.wait(&lines, cx)?;
        Ok(t)
    }

    fn wait(&mut self, lines: &Receiver<String>, cx: Cx) -> Result<String> {
        let (start, mut url, mut open, mut why) = (Instant::now(), None, false, String::new());
        loop {
            cx.go_on()?;
            if start.elapsed() > Duration::from_secs(60) { bail!("The link did not open. A firewall may keep cloudflared from the internet"); }
            match lines.recv_timeout(Duration::from_millis(100)) {
                Ok(l) => {
                    if url.is_none() { url = address(&l); }
                    open |= l.contains("Registered tunnel connection");
                    if l.contains(" ERR ") { why = l; }
                }
                Err(_) => if self.tied.child.try_wait()?.is_some() { bail!("{}", if why.contains("429") || why.contains("Too Many") { "Cloudflare gives no more links for now. Try again in a few minutes" } else { "The link did not open. Is this PC online?" }) },
            }
            if let (Some(u), true) = (&url, open) { return Ok(u.clone()); }
        }
    }

    /// Whether the link still leads here.
    pub fn alive(&mut self) -> bool {
        matches!(self.tied.child.try_wait(), Ok(None))
    }
}

fn address(line: &str) -> Option<String> {
    let at = line.find("https://")?;
    let u: String = line[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || "-.:/".contains(*c)).collect();
    // the program also names its own pages
    (u.ends_with(".trycloudflare.com") && !u.contains("//api.")).then_some(u)
}

// ---------- a copy somewhere else ----------

pub struct Host {
    pub id: &'static str,
    pub name: &'static str,
    /// In megabytes.
    pub most: u64,
    /// How many minutes it keeps a file.
    pub keeps: &'static [u32],
    /// Endings it does not take.
    not: &'static [&'static str],
}
/// Tried in this order when nobody picks one. The last one shows advertising on its page, so only a person picks it.
pub static HOSTS: [Host; 4] = [
    Host { id: "litterbox", name: "Litterbox", most: 1000, keeps: &[60, 720, 1440, 4320], not: &["exe", "scr", "cpl", "doc", "docx", "docm", "dot", "dotx", "jar"] },
    Host { id: "0x0", name: "0x0.st", most: 512, keeps: &[60, 720, 1440, 4320], not: &["exe", "dll", "apk", "jar", "msi"] },
    Host { id: "uguu", name: "Uguu", most: 128, keeps: &[180], not: &["exe", "scr", "msi", "jar", "vbs", "bat", "cmd", "html", "htm"] },
    Host { id: "tmpfiles", name: "tmpfiles.org", most: 100, keeps: &[5, 15, 30, 60, 720, 1440, 2880], not: &[] },
];
pub fn host(id: &str) -> Option<&'static Host> {
    HOSTS.iter().find(|h| h.id == id)
}

impl Host {
    /// Why this host does not take this file.
    pub fn no(&self, f: &Path) -> Option<String> {
        let ext = crate::kind::ext_of(f);
        if self.not.contains(&ext.as_str()) { return Some(format!("{} takes no {} files", self.name, ext.to_uppercase())); }
        let len = f.metadata().map_or(0, |m| m.len());
        if len == 0 { return Some("This file is empty".into()); }
        (len > self.most * 1_000_000).then(|| format!("{} takes files up to {}", self.name, size(self.most * 1_000_000)))
    }
    fn put(&self, f: &Path, minutes: u32, base: Option<&str>, cx: Cx) -> Result<String> {
        let own = |u: &str| match base { Some(b) => b.to_string(), None => u.to_string() };
        let (url, field, more) = match self.id {
            "litterbox" => ("https://litterbox.catbox.moe/resources/internals/api.php", "fileToUpload", vec![("reqtype", "fileupload".to_string()), ("time", format!("{}h", minutes.div_ceil(60)))]),
            "0x0" => ("https://0x0.st/", "file", vec![("expires", minutes.div_ceil(60).to_string())]),
            "uguu" => ("https://uguu.se/upload", "files[]", vec![]),
            _ => ("https://tmpfiles.org/api/v1/upload", "file", vec![("expire", (minutes * 60).to_string())]),
        };
        let (status, text) = net::upload(&own(url), field, f, &more, cx)?;
        let t = text.trim();
        if status != 200 {
            bail!("{}", match status { 403 => format!("{} does not take files from your network", self.name), 413 => format!("This file is too large for {}", self.name), 415 => format!("{} does not take this kind of file", self.name), 429 => format!("{} wants you to wait a little", self.name), s => format!("{} answered {s}", self.name) });
        }
        let json = || serde_json::from_str::<Value>(t).ok();
        let link = match self.id {
            "uguu" => json().and_then(|j| Some(j["files"][0]["url"].as_str()?.to_string())),
            // the file itself, not the page with advertising around it
            "tmpfiles" => json().and_then(|j| Some(j["data"]["url"].as_str()?.replacen("http://", "https://", 1).replacen("tmpfiles.org/", "tmpfiles.org/dl/", 1))),
            _ => Some(t.to_string()),
        };
        link.filter(|l| l.starts_with("https://") && l.len() < 400 && !l.contains(char::is_whitespace)).ok_or_else(|| anyhow!("{} gave no link", self.name))
    }
}

/// Put a copy on a file host. Gives the link, the name of the host and for how many minutes it is there.
pub fn upload(f: &Path, wish: &str, minutes: u32, cx: Cx) -> Result<(String, &'static str, u32)> {
    let one = host(wish);
    let mut why = vec![];
    for h in HOSTS.iter().filter(|h| one.map_or(h.id != "tmpfiles", |o| o.id == h.id)) {
        if let Some(n) = h.no(f) { why.push(n); continue; }
        let keeps = *h.keeps.iter().find(|k| **k >= minutes).or(h.keeps.last()).unwrap_or(&60);
        match h.put(f, keeps, None, cx) {
            Ok(l) => return Ok((l, h.name, keeps)),
            Err(e) if cx.cancel.is_cancelled() => return Err(e),
            Err(e) => why.push(e.to_string()),
        }
    }
    bail!("{}", why.join(". "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CancelToken;
    use std::io::{Read, Write};

    #[test]
    fn the_address_is_found_in_the_log() {
        assert_eq!(address("2026-12-27T10:00:00Z INF |  https://some-odd-words-here.trycloudflare.com   |").as_deref(), Some("https://some-odd-words-here.trycloudflare.com"));
        assert_eq!(address("INF Requesting new quick Tunnel on trycloudflare.com..."), None);
        assert_eq!(address("see https://developers.cloudflare.com/x"), None);
        assert_eq!(address("ERR https://api.trycloudflare.com"), None);
    }

    /// A stand-in for a host reads what is sent and answers like the real one.
    #[test]
    fn a_file_goes_up_whole_and_the_link_comes_back() {
        let t = crate::Temp::new().unwrap();
        let f = t.0.join("Été \"1\".bin".replace('"', "'"));
        let data: Vec<u8> = (0..700_000u32).map(|i| (i % 253) as u8).collect();
        std::fs::write(&f, &data).unwrap();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}/up", l.local_addr().unwrap().port());
        let there = std::thread::spawn(move || {
            [("200 OK", "https://example.org/a.bin\n"), ("200 OK", r#"{"data":{"url":"http://tmpfiles.org/12/a.bin"}}"#), ("200 OK", r#"{"files":[{"url":"https://a.uguu.se/x.bin"}]}"#), ("413 Too Large", "no")].map(|(s, b)| {
                let (mut c, _) = l.accept().unwrap();
                let mut r = BufReader::new(c.try_clone().unwrap());
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") { r.read_line(&mut head).unwrap(); }
                let len: usize = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap().parse().unwrap();
                let mut body = vec![0; len];
                r.read_exact(&mut body).unwrap();
                write!(c, "HTTP/1.1 {s}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len()).unwrap();
                body
            })
        });
        let never = CancelToken::new();
        let far = std::sync::Mutex::new(vec![]);
        let cx = Cx { say: &|v| far.lock().unwrap().push(v), cancel: &never };
        let put = |id: &str| host(id).unwrap().put(&f, 60, Some(&base), cx);
        assert_eq!(put("litterbox").unwrap(), "https://example.org/a.bin");
        assert_eq!(put("tmpfiles").unwrap(), "https://tmpfiles.org/dl/12/a.bin");
        assert_eq!(put("uguu").unwrap(), "https://a.uguu.se/x.bin");
        assert_eq!(put("0x0").unwrap_err().to_string(), "This file is too large for 0x0.st");
        let bodies = there.join().unwrap();
        let find = |b: &[u8], n: &[u8]| b.windows(n.len()).position(|w| w == n);
        assert!(find(&bodies[0], b"name=\"time\"\r\n\r\n1h\r\n").is_some());
        assert!(find(&bodies[0], "name=\"fileToUpload\"; filename=\"Été '1'.bin\"".as_bytes()).is_some());
        assert!(find(&bodies[0], &data).is_some());
        assert!(find(&bodies[1], b"name=\"expire\"\r\n\r\n3600\r\n").is_some());
        assert!(far.lock().unwrap().iter().any(|v| *v > 0.1 && *v < 1.0));
    }

    #[test]
    fn a_host_says_what_it_does_not_take() {
        let t = crate::Temp::new().unwrap();
        let f = t.0.join("a.exe");
        std::fs::write(&f, "x").unwrap();
        assert_eq!(host("litterbox").unwrap().no(&f).as_deref(), Some("Litterbox takes no EXE files"));
        assert_eq!(host("tmpfiles").unwrap().no(&f), None);
        let never = CancelToken::new();
        assert!(upload(&f, "", 60, Cx { say: &|_| {}, cancel: &never }).unwrap_err().to_string().contains("takes no EXE files"));
    }

    /// For real, with the module. `cargo test lend -- --ignored`
    #[test]
    #[ignore]
    fn a_tunnel_leads_here() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || for c in l.incoming() {
            let mut c = c.unwrap();
            let mut r = BufReader::new(c.try_clone().unwrap());
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") { if r.read_line(&mut head).unwrap() == 0 { break; } }
            let len: usize = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").map(|v| v.parse().unwrap())).unwrap_or(0);
            let mut b = vec![0; len];
            r.read_exact(&mut b).unwrap();
            write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", len.to_string().len(), len).unwrap();
        });
        let never = CancelToken::new();
        let start = Instant::now();
        let mut t = Tunnel::open(port, Cx { say: &|_| {}, cancel: &never }).unwrap();
        println!("{} after {:?}", t.url, start.elapsed());
        assert!(t.alive());
        let big = "x".repeat(8 << 20);
        let a = (0..20).find_map(|_| { std::thread::sleep(Duration::from_millis(1500)); net::post(&format!("{}/a", t.url), &[], &big).ok().filter(|a| a.0 == 200) });
        println!("{a:?} after {:?}", start.elapsed());
        assert_eq!(a.unwrap().1, (8 << 20).to_string());
    }
}
