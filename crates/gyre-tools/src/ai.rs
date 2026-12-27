//! An AI that runs on this PC: the module Gyre fetches, or Ollama, LM Studio and the like when they are there already.
//! They all speak the same way. Nothing is ever sent to a server on the internet.

use crate::helper::{self, Helper, Missing};
use crate::link::Tied;
use crate::{policy, prefs, win, Cx};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Where an AI listens.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    at: SocketAddr,
    host: String,
    key: String,
}

/// This PC, or one in the same house.
fn near(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(i) => i.is_loopback() || i.is_private() || i.is_link_local(),
        IpAddr::V6(i) => i.to_ipv4_mapped().map_or(i.is_loopback() || i.is_unique_local() || i.is_unicast_link_local(), |i| near(IpAddr::V4(i))),
    }
}

impl Place {
    /// `localhost:11434` or `http://192.168.1.20:1234/v1`.
    pub fn new(address: &str) -> Result<Place> {
        let a = address.trim();
        let a = a.strip_prefix("http://").unwrap_or(a);
        if a.contains("://") { bail!("Gyre only talks to an AI on this PC or in your own network, and its address starts with http://") }
        let host = a.split(['/', '?', '#']).next().unwrap_or_default();
        if host.is_empty() || host.contains('@') || host.contains(char::is_whitespace) { bail!("\"{address}\" is no address") }
        let full = if host.rsplit(':').next().is_some_and(|p| p.parse::<u16>().is_ok()) && !host.ends_with(']') { host.to_string() } else { format!("{host}:80") };
        let mut all: Vec<SocketAddr> = full.to_socket_addrs().map_err(|_| anyhow!("\"{address}\" was not found"))?.collect();
        // the address that is looked at here is the one that is used
        if all.is_empty() || !all.iter().all(|a| near(a.ip())) { bail!("\"{address}\" is on the internet. Gyre only talks to an AI on this PC or in your own network") }
        all.sort_by_key(|a| a.is_ipv6());
        Ok(Place { at: all[0], host: host.into(), key: String::new() })
    }
}

/// One question over HTTP. Every line of the answer goes to `line`, which says whether to go on.
fn talk(p: &Place, verb: &str, path: &str, body: &str, patience: Duration, cx: Cx, line: &mut dyn FnMut(&str) -> bool) -> Result<u16> {
    let mut c = TcpStream::connect_timeout(&p.at, Duration::from_millis(400)).map_err(|_| anyhow!("No AI answers at {}", p.host))?;
    c.set_read_timeout(Some(Duration::from_millis(150)))?;
    c.set_write_timeout(Some(Duration::from_secs(20)))?;
    let key = if p.key.is_empty() { String::new() } else { format!("Authorization: Bearer {}\r\n", p.key) };
    c.write_all(format!("{verb} {path} HTTP/1.1\r\nHost: {}\r\n{key}Connection: close\r\nAccept: */*\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", p.host, body.len()).as_bytes())?;
    let (mut raw, mut text, mut buf) = (Vec::new(), Vec::new(), vec![0u8; 16 << 10]);
    // status, whether it comes in chunks, how long it is
    let mut head: Option<(u16, bool, Option<usize>)> = None;
    let (mut last, mut over) = (Instant::now(), false);
    while !over {
        cx.go_on()?;
        match c.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {
                if last.elapsed() > patience { bail!("The AI at {} takes too long to answer", p.host) }
                continue;
            }
            // some close the door the moment they have said everything
            Err(_) if head.is_some() => break,
            Err(e) => return Err(e.into()),
        }
        last = Instant::now();
        if head.is_none() {
            let Some(end) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
                if raw.len() > 64 << 10 { bail!("{} is no AI", p.host) }
                continue;
            };
            let h = String::from_utf8_lossy(&raw[..end]).to_ascii_lowercase();
            let status = h.strip_prefix("http/1.").and_then(|h| h.get(2..5)).and_then(|s| s.parse().ok()).with_context(|| format!("{} is no AI", p.host))?;
            let field = |n: &str| h.lines().find_map(|l| l.strip_prefix(n)).map(|v| v.trim().to_string());
            head = Some((status, field("transfer-encoding:").is_some_and(|v| v.contains("chunked")), field("content-length:").and_then(|v| v.parse().ok())));
            raw.drain(..end + 4);
        }
        let (_, chunks, length) = head.context("no head")?;
        if chunks {
            while let Some(e) = raw.windows(2).position(|w| w == b"\r\n") {
                let n = usize::from_str_radix(String::from_utf8_lossy(&raw[..e]).split(';').next().unwrap_or_default().trim(), 16).map_err(|_| anyhow!("The answer of the AI is damaged"))?;
                if n > 16 << 20 { bail!("The answer of the AI is too long") }
                if n == 0 { over = true; break; }
                if raw.len() < e + 2 + n + 2 { break; }
                text.extend_from_slice(&raw[e + 2..e + 2 + n]);
                raw.drain(..e + 2 + n + 2);
            }
        } else {
            text.append(&mut raw);
            over = length.is_some_and(|l| text.len() >= l);
        }
        // a body with a length keeps its lines until all of it is there
        if chunks || length.is_none() {
            while let Some(i) = text.iter().position(|b| *b == b'\n') {
                let l: Vec<u8> = text.drain(..=i).collect();
                if !line(String::from_utf8_lossy(&l).trim_end()) { return Ok(head.map_or(0, |h| h.0)); }
            }
        }
        if text.len() + raw.len() > 24 << 20 { bail!("The answer of the AI is too long") }
    }
    let status = head.with_context(|| format!("{} hung up", p.host))?.0;
    if !text.is_empty() { line(&String::from_utf8_lossy(&text)); }
    Ok(status)
}

/// A page of an AI as JSON.
fn ask(p: &Place, path: &str, cx: Cx) -> Result<Value> {
    let mut all = String::new();
    let s = talk(p, "GET", path, "", Duration::from_secs(4), cx, &mut |l| { all += l; all += "\n"; true })?;
    if s != 200 { bail!("{} says {s}", p.host) }
    Ok(serde_json::from_str(&all)?)
}

/// The AI that does the work, and which of its models.
#[derive(Clone)]
pub struct Brain {
    place: Place,
    model: String,
    /// Kept so that the engine stays while someone uses it.
    own: Option<Arc<Host>>,
}

fn wrong(all: &str) -> String {
    let v: Value = serde_json::from_str(all.trim()).unwrap_or_default();
    let t = v["error"]["message"].as_str().or(v["error"].as_str()).or(v["message"].as_str()).unwrap_or(all.trim());
    t.chars().take(200).collect()
}

/// What a model that thinks aloud says in the end.
fn aloud(t: &str) -> &str {
    let t = t.trim_start();
    if !t.starts_with("<think>") { return t; }
    t.split_once("</think>").map_or("", |t| t.1.trim_start())
}

impl Brain {
    /// How many questions it answers at a time.
    pub fn hands(&self) -> usize {
        if self.own.is_some() { HANDS } else { 1 }
    }
    /// Ask one thing. True when the answer is whole, and not cut off after `most` letters.
    pub fn say(&self, question: &str, most: usize, cx: Cx, far: &mut dyn FnMut(&str)) -> Result<(String, bool)> {
        let mut body = json!({ "model": self.model, "messages": [{ "role": "user", "content": question }], "temperature": 0, "stream": true });
        // the ones that think first are asked not to, since the answer is no better for it here
        if self.own.is_none() { body["reasoning_effort"] = "none".into(); }
        loop {
            let (mut said, mut rest, mut whole, mut lines) = (String::new(), String::new(), false, 0);
            let status = talk(&self.place, "POST", "/v1/chat/completions", &body.to_string(), Duration::from_secs(300), cx, &mut |l| {
                let Some(d) = l.strip_prefix("data:").map(str::trim) else {
                    if rest.len() < 1 << 20 { rest += l; rest += "\n"; }
                    return true;
                };
                lines += 1;
                if d == "[DONE]" { return false; }
                let Ok(v) = serde_json::from_str::<Value>(d) else { return true };
                let c = &v["choices"][0];
                if let Some(t) = c["delta"]["content"].as_str() { said += t; far(aloud(&said)); }
                if let Some(e) = c["finish_reason"].as_str() { whole = e == "stop"; }
                aloud(&said).chars().count() <= most && said.len() < 400 << 10
            })?;
            if status == 400 && body.get("reasoning_effort").is_some() {
                body.as_object_mut().context("no body")?.remove("reasoning_effort");
                continue;
            }
            if status != 200 { bail!("The AI on this PC says: {}", wrong(&rest)) }
            // one that does not know about answers in pieces gives all of it at once
            if lines == 0 {
                let v: Value = serde_json::from_str(rest.trim()).map_err(|_| anyhow!("The AI on this PC gave no answer"))?;
                said = v["choices"][0]["message"]["content"].as_str().unwrap_or_default().into();
                whole = v["choices"][0]["finish_reason"].as_str() != Some("length");
            }
            return Ok((aloud(&said).trim().to_string(), whole));
        }
    }
}

// ---------- the one Gyre fetches ----------

const HANDS: usize = 2;

pub struct Host {
    run: Mutex<Tied>,
    place: Place,
}

struct Kept {
    host: Arc<Host>,
    /// Which model on what, so that a change in the settings starts it anew.
    what: String,
    last: Instant,
}
static HOST: Mutex<Option<Kept>> = Mutex::new(None);

/// Start the engine with a model and wait until it can answer.
fn start(exe: &Path, model: &Path, card: bool, cx: Cx) -> Result<Host> {
    // a door only this PC can reach, with a key that no web page in a browser knows
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let place = Place { at: SocketAddr::from(([127, 0, 0, 1], port)), host: format!("127.0.0.1:{port}"), key: win::random_word(32)? };
    let mut c = gyre_engines::tools::hidden_command(exe);
    c.current_dir(exe.parent().context("no folder")?).arg("-m").arg(model).env("LLAMA_API_KEY", &place.key);
    c.args(["--host", "127.0.0.1", "--port", &port.to_string(), "-c", &(HANDS * 4096).to_string(), "-np", &HANDS.to_string(), "--offline", "--no-ui"]);
    if !card { c.args(["-dev", "none"]); }
    let mut t = Tied::start(&mut c)?;
    // what it says has to be read, or it stops when the pipe is full
    let notes = Arc::new(Mutex::new(Vec::<String>::new()));
    let pipes: [Option<Box<dyn Read + Send>>; 2] = [t.child.stdout.take().map(|p| Box::new(p) as _), t.child.stderr.take().map(|p| Box::new(p) as _)];
    for p in pipes.into_iter().flatten() {
        let notes = notes.clone();
        std::thread::spawn(move || for l in BufReader::new(p).split(b'\n').map_while(Result::ok) {
            let mut n = notes.lock().unwrap_or_else(|e| e.into_inner());
            let l = String::from_utf8_lossy(&l).trim().to_string();
            if l.to_ascii_lowercase().contains("error") || l.to_ascii_lowercase().contains("failed") { n.push(l.chars().take(200).collect()); }
            let many = n.len().saturating_sub(4);
            n.drain(..many);
        });
    }
    let begun = Instant::now();
    loop {
        cx.go_on()?;
        if let Some(s) = t.child.try_wait()? {
            std::thread::sleep(Duration::from_millis(50));
            let n = notes.lock().unwrap_or_else(|e| e.into_inner());
            bail!("The translator did not start. {}", n.first().cloned().unwrap_or_else(|| format!("It ended with {s}")));
        }
        if ask(&place, "/health", cx).is_ok() { return Ok(Host { run: Mutex::new(t), place }); }
        if begun.elapsed() > Duration::from_secs(240) { bail!("The translator takes too long to start") }
        std::thread::sleep(Duration::from_millis(80));
    }
}

/// The module, started when it is not running yet. It stays for a while, since the next file often comes soon.
fn own(cx: Cx) -> Result<Brain> {
    let exe = helper::need(Helper::Translate)?;
    let model = helper::model_file(Helper::Translate)?;
    let card = prefs::get("ai.device") != "cpu";
    let what = format!("{}|{card}", model.display());
    let mut kept = HOST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = kept.as_mut().filter(|k| k.what == what) {
        if matches!(k.host.run.lock().unwrap_or_else(|e| e.into_inner()).child.try_wait(), Ok(None)) {
            k.last = Instant::now();
            return Ok(Brain { place: k.host.place.clone(), model: "gyre".into(), own: Some(k.host.clone()) });
        }
    }
    *kept = None;
    let mut ways = Vec::new();
    if card && win::nvidia() && helper::is_ready(Helper::CudaTranslate) { ways.push((helper::need(Helper::CudaTranslate)?, true)); }
    if card { ways.push((exe.clone(), true)); }
    // an old driver or a full card: the processor can always do it
    ways.push((exe, false));
    let mut bad = None;
    for (exe, card) in ways {
        match start(&exe, &model, card, cx) {
            Ok(h) => {
                let host = Arc::new(h);
                *kept = Some(Kept { host: host.clone(), what, last: Instant::now() });
                drop(kept);
                watch();
                return Ok(Brain { place: host.place.clone(), model: "gyre".into(), own: Some(host) });
            }
            Err(e) => { cx.go_on()?; bad = Some(e); }
        }
    }
    Err(bad.context("nothing was tried")?)
}

/// Send the engine home when nobody has needed it for a while. It holds more than a gigabyte.
fn watch() {
    static ONE: std::sync::Once = std::sync::Once::new();
    ONE.call_once(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_secs(5));
            let mut k = HOST.lock().unwrap_or_else(|e| e.into_inner());
            let over = k.as_mut().is_some_and(|k| {
                if Arc::strong_count(&k.host) > 1 { k.last = Instant::now(); }
                k.last.elapsed() > Duration::from_secs(90)
            });
            if over { *k = None; }
        });
    });
}

// ---------- one that is there already ----------

/// Those that send what they are given to a server of their maker, under a local name.
fn away(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    m.ends_with("cloud") || m.contains(":cloud") || m.contains("-cloud")
}

/// The model to use of all that are there.
fn choose(list: &[String], wish: &str) -> Option<String> {
    let wish = wish.trim();
    if !wish.is_empty() {
        return list.iter().find(|m| m.eq_ignore_ascii_case(wish)).or_else(|| list.iter().find(|m| m.to_ascii_lowercase().starts_with(&wish.to_ascii_lowercase()))).filter(|m| !away(m)).cloned();
    }
    // some only turn words into numbers, or pictures into words
    let odd = ["embed", "rerank", "whisper", "bge-", "minilm", "ocr", "guard", "tts", "clip"];
    let fit = || list.iter().filter(|m| !away(m) && !odd.iter().any(|o| m.to_ascii_lowercase().contains(o)));
    // one made for translating is better at it than a larger one that is not
    fit().find(|m| ["hy-mt", "translate", "tower", "madlad", "aya"].iter().any(|o| m.to_ascii_lowercase().contains(o))).or_else(|| fit().next()).cloned()
}

fn look(address: &str, wish: &str, cx: Cx) -> Result<(Place, String)> {
    let mut p = Place::new(address)?;
    p.key = std::env::var("GYRE_AI_KEY").unwrap_or_default().trim().to_string();
    let v = ask(&p, "/v1/models", cx)?;
    let list: Vec<String> = v["data"].as_array().or(v["models"].as_array()).context("It has no models")?.iter().filter_map(|m| m["id"].as_str().or(m["name"].as_str())).map(str::to_string).collect();
    let m = choose(&list, wish).ok_or_else(|| if away(wish.trim()) { anyhow!("{} runs on a server of its maker. Gyre only uses models that run on this PC", wish.trim()) } else if wish.trim().is_empty() { anyhow!("The AI at {} has no model for this yet", p.host) } else { anyhow!("The AI at {} has no model named {}", p.host, wish.trim()) })?;
    Ok((p, m))
}

/// What was found, for which settings, and when.
type Seen = (Instant, String, Option<(Place, String)>);
static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

/// Ollama, LM Studio, llama.cpp or Jan, when one of them runs. The answer is kept for a moment, since menus ask often.
fn other(cx: Cx) -> Option<(Place, String)> {
    let (own, wish) = (prefs::get("ai.server"), prefs::get("ai.model"));
    let what = format!("{own}|{wish}");
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, w, found)) = &*seen {
        if *w == what && at.elapsed() < Duration::from_secs(20) { return found.clone(); }
    }
    let usual = ["127.0.0.1:11434", "127.0.0.1:1234", "127.0.0.1:8080", "127.0.0.1:1337"];
    let found = if own.trim().is_empty() {
        // all at once, for a door that is shut takes a moment to say so
        std::thread::scope(|s| usual.map(|a| s.spawn(move || look(a, &prefs::get("ai.model"), Cx { say: &|_| {}, cancel: cx.cancel }).ok())).into_iter().find_map(|t| t.join().ok().flatten()))
    } else {
        look(&own, &wish, cx).ok()
    };
    *seen = Some((Instant::now(), what, found.clone()));
    found
}

/// Whether something here can translate without fetching anything.
pub fn ready() -> bool {
    let none = crate::CancelToken::new();
    let by = prefs::get("ai.by");
    by != "other" && helper::is_ready(Helper::Translate) || by != "module" && other(Cx { say: &|_| {}, cancel: &none }).is_some()
}

/// The AI to use, as the settings say.
pub fn brain(cx: Cx) -> Result<Brain> {
    #[cfg(test)]
    if let Some(b) = tests::MINE.with(|m| m.borrow().clone()) { return Ok(b); }
    if policy::off("ai") { bail!(policy::WORDS) }
    let by = prefs::get("ai.by");
    if by != "other" && helper::is_ready(Helper::Translate) { return own(cx); }
    if by != "module" {
        if let Some((place, model)) = other(cx) { return Ok(Brain { place, model, own: None }); }
        // someone who wrote down an address wants to know what is wrong with it
        let at = prefs::get("ai.server");
        if !at.trim().is_empty() { look(&at, &prefs::get("ai.model"), cx)?; }
        if by == "other" { bail!("No AI runs on this PC right now. Start Ollama or LM Studio, or choose Gyre's own module in Modules") }
    }
    Err(anyhow!(Missing(Helper::Translate)))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::tests::cx;

    thread_local! {
        /// The AI this test asks.
        pub static MINE: std::cell::RefCell<Option<Brain>> = const { std::cell::RefCell::new(None) };
    }

    /// An AI for tests, which answers a question the way `f` does.
    pub fn pretend(pieces: bool, f: impl Fn(&str) -> String + Send + 'static) -> Brain {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        std::thread::spawn(move || for c in l.incoming().map_while(Result::ok) {
            let mut r = BufReader::new(c);
            let (mut line, mut long) = (String::new(), 0);
            while r.read_line(&mut line).is_ok_and(|n| n > 2) {
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") { long = n.trim().parse().unwrap(); }
                line.clear();
            }
            let mut b = vec![0; long];
            r.read_exact(&mut b).unwrap();
            let mut c = r.into_inner();
            let v: Value = serde_json::from_slice(&b).unwrap_or_default();
            let said = f(v["messages"][0]["content"].as_str().unwrap_or_default());
            if !pieces {
                let b = json!({ "choices": [{ "message": { "content": said }, "finish_reason": "stop" }] }).to_string();
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{b}", b.len());
                continue;
            }
            let _ = write!(c, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
            let mut send = |t: String| { let _ = write!(c, "{:x}\r\n{t}\r\n", t.len()); };
            let letters: Vec<char> = said.chars().collect();
            for p in letters.chunks(7) { send(format!("data: {}\n\n", json!({ "choices": [{ "delta": { "content": p.iter().collect::<String>() } }] }))); }
            send(format!("data: {}\n\ndata: [DONE]\n\n", json!({ "choices": [{ "delta": {}, "finish_reason": "stop" }] })));
            let _ = write!(c, "0\r\n\r\n");
        });
        Brain { place: Place { at, host: at.to_string(), key: String::new() }, model: "pretend".into(), own: None }
    }

    #[test]
    fn hears_answers_whole_and_in_pieces() {
        for pieces in [true, false] {
            let b = pretend(pieces, |q| format!("<think>\nhm\n</think>\n\nÉcoute: {q}"));
            assert_eq!(b.say("ça va ?", 1000, cx(), &mut |_| {}).unwrap(), ("Écoute: ça va ?".into(), true));
        }
        // one that never stops is stopped
        let b = pretend(true, |_| "la ".repeat(5000));
        let (t, whole) = b.say("sing", 300, cx(), &mut |_| {}).unwrap();
        assert!(!whole && t.len() < 400, "{}", t.len());
    }

    #[test]
    fn stays_in_the_house() {
        for a in ["localhost:11434", "http://127.0.0.1:1234/v1", "192.168.1.20:8080", "[::1]:11434", "http://10.0.0.4"] { assert!(Place::new(a).is_ok(), "{a}"); }
        for a in ["https://api.openai.com/v1", "8.8.8.8:80", "http://1.1.1.1", "", "a b", "me@127.0.0.1"] { assert!(Place::new(a).is_err(), "{a}"); }
    }

    #[test]
    fn takes_a_model_that_fits() {
        let l: Vec<String> = ["nomic-embed-text:latest", "gpt-oss:120b-cloud", "qwen3:4b", "hy-mt3:1.8b"].map(String::from).into();
        assert_eq!(choose(&l, "").as_deref(), Some("hy-mt3:1.8b"));
        assert_eq!(choose(&l[..3], "").as_deref(), Some("qwen3:4b"));
        assert_eq!(choose(&l, "QWEN3").as_deref(), Some("qwen3:4b"));
        assert_eq!(choose(&l, "gpt-oss"), None);
        assert_eq!(choose(&l[..2], ""), None);
    }
}
