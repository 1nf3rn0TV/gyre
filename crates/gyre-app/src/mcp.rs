//! AI agents use Gyre through here: `gyre mcp` speaks the Model Context Protocol over stdin and stdout. It speaks
//! the one of 2026, where every request stands alone, and the older ones that begin with a handshake.

use crate::jobs::{self, Finished, Job, Why};
use crate::{agents, cli, shell, store, watch};
use anyhow::{anyhow, bail, Context, Result};
use base64::Engine;
use gyre_tools::helper::{self, Helper};
use gyre_tools::kind::{ext_of, kind_of, Kind};
use gyre_tools::menu::{self, Page};
use gyre_tools::prefs::{self, How};
use gyre_tools::recipe::{quote, Recipe, Step};
use gyre_tools::{policy, run, CancelToken, Cx};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant};

/// Every request says which version it speaks.
const NOW: &str = "2026-07-28";
/// These begin with `initialize`. The newest comes first.
const BEFORE: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAN: &str = "io.modelcontextprotocol/clientCapabilities";
const CLIENT: &str = "io.modelcontextprotocol/clientInfo";
const SERVER: &str = "io.modelcontextprotocol/serverInfo";
/// Most programs give up on an answer after a minute, so long work answers before that and goes on.
const PATIENCE: u64 = 50;

const GUIDE: &str = r#"Gyre works on files on this Windows PC: it converts between hundreds of formats and edits, compresses, repairs, reads and arranges pictures, films, sound, PDFs, documents, tables, subtitles, fonts and archives. Everything happens on this PC.

How to work with it:
1. what_can_gyre_do says what fits a file, with the exact steps. An ending such as "mp4" is enough, no file needed. The numbers and words in the steps can be your own.
2. run_steps does them. Steps stand in a row with a bar between them: "resize 1920 max | strip | to webp 82". Write your answer in place of anything that begins with a question mark.
3. convert_files is the short way when only the format changes.

Paths have to be whole, such as C:\Users\Ada\Pictures\a.png. "*.png" works, and a folder stands for the files in it. Results are new files next to the original unless out_folder says otherwise, and the answer says where they are. Look at a result with view_file before you say that it is right.
Work that takes long answers with a job number: ask job again until it is done. When a module is missing, the answer says which one. The modules tool fetches it, which downloads from the internet, so say so first."#;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------- the talk ----------

pub struct Talk {
    out: Mutex<Box<dyn Write + Send>>,
    /// It began with the older handshake.
    old: AtomicBool,
    who: Mutex<String>,
    /// What is being answered, so it can be stopped.
    going: Mutex<HashMap<String, CancelToken>>,
}

struct Wrong(i32, String, Option<Value>);

impl Talk {
    pub fn new(out: Box<dyn Write + Send>) -> Arc<Talk> {
        Arc::new(Talk { out: Mutex::new(out), old: AtomicBool::new(false), who: Mutex::new(String::new()), going: Mutex::default() })
    }

    /// One message, one line. A closed pipe ends the talk by itself, so nothing is said about it here.
    fn say(&self, v: &Value) {
        let mut o = lock(&self.out);
        let _ = o.write_all(format!("{v}\n").as_bytes()).and_then(|_| o.flush());
    }
    fn wrong(&self, id: Value, w: Wrong) {
        let mut e = json!({"code": w.0, "message": w.1});
        if let Some(d) = w.2 { e["data"] = d; }
        self.say(&json!({"jsonrpc": "2.0", "id": id, "error": e}));
    }
    fn answer(&self, id: Value, mut r: Value) {
        if !self.old.load(Relaxed) {
            r["resultType"] = "complete".into();
            r["_meta"] = json!({SERVER: me()});
        }
        self.say(&json!({"jsonrpc": "2.0", "id": id, "result": r}));
    }

    pub fn hear(self: &Arc<Self>, line: &[u8]) {
        let line = line.strip_prefix(b"\xef\xbb\xbf").unwrap_or(line);
        if line.iter().all(u8::is_ascii_whitespace) { return; }
        let v: Value = match serde_json::from_slice(line) { Ok(v) => v, Err(e) => return self.wrong(Value::Null, Wrong(-32700, format!("This is not JSON: {e}"), None)) };
        let id = v.get("id").cloned().filter(|i| i.is_string() || i.is_number());
        let Some(method) = v.get("method").and_then(Value::as_str) else {
            // an answer to something Gyre never asks
            if v.get("result").is_none() && v.get("error").is_none() { self.wrong(id.unwrap_or(Value::Null), Wrong(-32600, "This is not a request".into(), None)); }
            return;
        };
        let none = json!({});
        let p = v.get("params").unwrap_or(&none);
        let Some(id) = id else {
            if method == "notifications/cancelled" {
                if let Some(c) = lock(&self.going).get(&p["requestId"].to_string()) { c.cancel(); }
            }
            return;
        };
        match self.reply(method, p, &id) {
            Ok(Some(r)) => self.answer(id, r),
            Ok(None) => {}
            Err(w) => self.wrong(id, w),
        }
    }

    /// `None` when the answer comes later, from a thread of its own.
    fn reply(self: &Arc<Self>, method: &str, p: &Value, id: &Value) -> Result<Option<Value>, Wrong> {
        if method == "initialize" {
            self.old.store(true, Relaxed);
            *lock(&self.who) = p["clientInfo"]["name"].as_str().unwrap_or_default().into();
            let want = p["protocolVersion"].as_str().unwrap_or_default();
            let v = BEFORE.into_iter().find(|v| *v == want).unwrap_or(BEFORE[0]);
            return Ok(Some(json!({"protocolVersion": v, "capabilities": {"tools": {}}, "serverInfo": me(), "instructions": GUIDE})));
        }
        if method == "ping" { return Ok(Some(json!({}))); }
        let meta = &p["_meta"];
        if !self.old.load(Relaxed) {
            let Some(v) = meta[VERSION].as_str() else { return Err(Wrong(-32602, format!("_meta needs {VERSION}. Older clients begin with initialize"), None)) };
            if v != NOW {
                let all: Vec<&str> = std::iter::once(NOW).chain(BEFORE).collect();
                return Err(Wrong(-32022, "Unsupported protocol version".into(), Some(json!({"supported": all, "requested": v}))));
            }
            if !meta[CAN].is_object() { return Err(Wrong(-32602, format!("_meta needs {CAN}"), None)); }
            if let Some(n) = meta[CLIENT]["name"].as_str() { *lock(&self.who) = n.into(); }
        }
        match method {
            "server/discover" => {
                let all: Vec<&str> = std::iter::once(NOW).chain(BEFORE).collect();
                Ok(Some(json!({"supportedVersions": all, "capabilities": {"tools": {}}, "instructions": GUIDE, "ttlMs": 3_600_000, "cacheScope": "public"})))
            }
            "tools/list" => Ok(Some(json!({"tools": tools(), "ttlMs": 3_600_000, "cacheScope": "public"}))),
            "tools/call" => {
                let name = p["name"].as_str().unwrap_or_default().to_string();
                if !tools().iter().any(|t| t["name"] == name.as_str()) { return Err(Wrong(-32602, format!("Gyre has no tool called {name}"), None)); }
                let args = match &p["arguments"] { Value::Null => Map::new(), Value::Object(o) => o.clone(), _ => return Err(Wrong(-32602, "arguments has to be an object".into(), None)) };
                let (me, id, token) = (self.clone(), id.clone(), Some(meta["progressToken"].clone()).filter(|t| t.is_string() || t.is_number()));
                let stop = CancelToken::new();
                lock(&self.going).insert(id.to_string(), stop.clone());
                std::thread::spawn(move || {
                    let _com = shell::Com::new();
                    let r = call(&me, &name, &Args(args), token, &stop);
                    lock(&me.going).remove(&id.to_string());
                    // nobody waits for the answer of what was stopped
                    if stop.is_cancelled() { return; }
                    me.answer(id, match r {
                        Ok(content) => json!({"content": content, "isError": false}),
                        Err(e) => json!({"content": [said(&jobs::plain(&e))], "isError": true}),
                    });
                });
                Ok(None)
            }
            o => Err(Wrong(-32601, format!("Gyre does not know {o}"), None)),
        }
    }
}

fn me() -> Value {
    json!({"name": "gyre", "title": "Gyre", "version": crate::update::HERE, "websiteUrl": "https://gyre.rip"})
}

/// Until the other side closes the line.
pub fn serve() -> i32 {
    use std::os::windows::io::FromRawHandle;
    use windows::Win32::Foundation::{SetHandleInformation, HANDLE_FLAGS, HANDLE_FLAG_INHERIT};
    use windows::Win32::System::Console::*;
    let (Ok(i), Ok(o)) = (unsafe { GetStdHandle(STD_INPUT_HANDLE) }, unsafe { GetStdHandle(STD_OUTPUT_HANDLE) }) else { return 2 };
    if i.is_invalid() || o.is_invalid() { return 2; }
    let (input, output) = unsafe { (std::fs::File::from_raw_handle(i.0), std::fs::File::from_raw_handle(o.0)) };
    unsafe {
        // programs that Gyre starts must not hold the line open, nor write into it
        for h in [i, o] { let _ = SetHandleInformation(h, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0)); }
        if let Ok(e) = GetStdHandle(STD_ERROR_HANDLE) {
            let _ = SetHandleInformation(e, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0));
            let _ = SetStdHandle(STD_OUTPUT_HANDLE, e);
        }
        if let Ok(n) = std::fs::File::open("NUL") {
            use std::os::windows::io::IntoRawHandle;
            let _ = SetStdHandle(STD_INPUT_HANDLE, windows::Win32::Foundation::HANDLE(n.into_raw_handle()));
        }
    }
    ready();
    let talk = Talk::new(Box::new(output));
    let mut r = BufReader::new(input);
    let mut line = vec![];
    while r.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        talk.hear(&line);
        line.clear();
    }
    // whatever still runs is of no use to anybody now. A moment is enough to clear away what is half made
    for w in lock(&WORK).values() { w.stop.cancel(); }
    let until = Instant::now() + Duration::from_secs(3);
    while jobs::busy() && Instant::now() < until { std::thread::sleep(Duration::from_millis(20)); }
    0
}

/// Words stay with the work instead of going to the clipboard, and nothing asks, beeps or opens by itself.
fn ready() {
    jobs::PRINT.store(true, Relaxed);
    let _ = store::Settings::load();
    quiet();
}

fn quiet() {
    for (k, v) in [("app.sounds", "no"), ("save.copy", "no"), ("save.show", "no")] { prefs::set(k, v); }
    let at = prefs::get("save.where");
    if at == "ask" || at == "replace" && !free() { prefs::set("save.where", "beside"); }
}

/// May agents change what is already there?
fn free() -> bool {
    prefs::get("mcp.may") == "all"
}

const LOCKED: &str = "Agents may only make new files. The person can allow this in Gyre, under Settings, AI agents";

// ---------- what an agent sends ----------

struct Args(Map<String, Value>);

impl Args {
    fn text(&self, k: &str) -> String {
        match self.0.get(k) { Some(Value::String(s)) => s.trim().into(), Some(v @ (Value::Number(_) | Value::Bool(_))) => v.to_string(), _ => String::new() }
    }
    fn need(&self, k: &str) -> Result<String> {
        Some(self.text(k)).filter(|t| !t.is_empty()).with_context(|| format!("{k} is missing"))
    }
    fn on(&self, k: &str) -> bool {
        matches!(self.0.get(k), Some(Value::Bool(true))) || self.text(k) == "true"
    }
    fn num(&self, k: &str) -> Option<f64> {
        self.0.get(k).and_then(|v| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()))
    }
    /// A list, or the one thing it would hold.
    fn list(&self, k: &str) -> Vec<String> {
        match self.0.get(k) { Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str()).map(String::from).collect(), Some(Value::String(s)) if !s.trim().is_empty() => vec![s.clone()], _ => vec![] }
    }
    /// What was written as files. Some agents write file for one.
    fn named(&self) -> Result<Vec<String>> {
        let v = Some(self.list("files")).filter(|v| !v.is_empty()).unwrap_or_else(|| self.list("file"));
        if v.is_empty() { bail!("files is missing") }
        Ok(v)
    }
    /// Files that are there. This program has no folder of its own, so a short path would point anywhere.
    fn files(&self, folders: bool) -> Result<Vec<PathBuf>> {
        let v = self.named()?;
        if let Some(f) = v.iter().find(|f| !Path::new(f.trim()).is_absolute()) { bail!("Write the whole path of {f}, such as C:\\Users\\Ada\\{f}") }
        cli::files(&v.iter().map(|f| f.trim().to_string()).collect::<Vec<_>>(), self.on("deep"), folders)
    }
    fn folder(&self, k: &str) -> Result<Option<PathBuf>> {
        let t = self.text(k);
        if t.is_empty() { return Ok(None); }
        let p = PathBuf::from(&t);
        if !p.is_absolute() { bail!("{k} has to be a whole path") }
        Ok(Some(p))
    }
}

fn said(t: &str) -> Value {
    json!({"type": "text", "text": t})
}
fn told(v: Value) -> Vec<Value> {
    vec![said(&v.to_string())]
}
fn paths(v: &[PathBuf]) -> Vec<String> {
    v.iter().map(|f| f.display().to_string()).collect()
}

// ---------- the tools ----------

fn tools() -> &'static [Value] {
    static ALL: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let t = |s: &str| json!({"type": "string", "description": s});
        let yes = |s: &str| json!({"type": "boolean", "description": s});
        let num = |s: &str| json!({"type": "number", "description": s});
        let many = |s: &str| json!({"type": "array", "items": {"type": "string"}, "minItems": 1, "description": s});
        let one = |of: &[&str], s: &str| json!({"type": "string", "enum": of, "description": s});
        let files = many("Whole paths. *.png works, and a folder stands for the files in it");
        let out = t("Whole path of a folder for the results. Made when it is not there. Without it they land next to the original");
        // read only, may destroy, same again changes nothing, reaches the internet or other devices
        let tool = |name: &str, title: &str, says: &str, need: &[&str], of: Value, (read, harm, same, open): (bool, bool, bool, bool)| {
            json!({"name": name, "title": title, "description": says,
                "inputSchema": {"type": "object", "properties": of, "required": need, "additionalProperties": false},
                "annotations": {"title": title, "readOnlyHint": read, "destructiveHint": harm, "idempotentHint": same, "openWorldHint": open}})
        };
        vec![
            tool("what_can_gyre_do", "What can Gyre do with this file", "Lists everything Gyre can do with these files: the name of each action and the steps for run_steps. Give real files, or only an ending such as \"mp4\". Use search to narrow the list down, such as \"compress\" or \"subtitles\".", &["files"],
                json!({"files": many("Whole paths, or endings such as png"), "search": t("Only actions with these words")}), (true, false, true, false)),
            tool("run_steps", "Work on files", "Does steps on files, one after the other, and says where the results are. Example: \"resize 1920 max | strip | to webp 82\", \"compress 10mb\", \"trim 0:05 0:20\", \"background remove\", \"pdf a4\". Steps come from what_can_gyre_do.", &["files", "steps"],
                json!({"files": files, "steps": t("One step, or several with | between them. Quotes around an answer with spaces"), "out_folder": out,
                    "name": t("How results are called, such as \"{name} web\" or \"photo {n}\""), "password": t("For a PDF or archive that is locked"),
                    "replace": yes("Results take the place of the files, which go to the bin. Only when the person asked for it"), "deep": yes("Folders with everything inside them"),
                    "settings": {"type": "object", "additionalProperties": {"type": "string"}, "description": "Settings for this time only, such as {\"jpg.quality\": \"95\"}. See the settings tool"}}), (false, true, false, false)),
            tool("convert_files", "Convert files", "Changes the format of files, such as heic to jpg, mov to mp4, docx to pdf, wav to mp3 or png to svg. Answers with the new files.", &["files", "to"],
                json!({"files": files, "to": t("The new ending, such as jpg"), "quality": t("Optional: 40 to 100 for pictures, kbit/s for sound"), "out_folder": out, "deep": yes("Folders with everything inside them")}), (false, false, false, false)),
            tool("file_info", "Facts about a file", "Size, dimensions, length, codecs, camera, pages, fonts and whatever else a file says about itself.", &["files"],
                json!({"files": files, "password": t("For a PDF that is locked")}), (true, false, true, false)),
            tool("read_text", "Read the text in a file", "The text in a picture or scan (OCR), a PDF, a document, a table, or what is said in a film or sound. Long texts come in parts.", &["files"],
                json!({"files": many("Whole path of one file"), "from": num("Where to go on, counted in letters. The answer before says it"), "password": t("For a PDF that is locked")}), (true, false, true, false)),
            tool("view_file", "Look at a file", "A picture of the file, so you can see it: a photo, a page of a PDF, or one moment of a film.", &["file"],
                json!({"file": t("Whole path"), "page": num("Page of a PDF, from 1"), "at": t("Moment of a film, such as 1:30"), "size": num("Longest side in pixels, 1024 without it"), "password": t("For a PDF that is locked")}), (true, false, true, false)),
            tool("download_media", "Save a film or sound from a link", "Saves a film, its sound, or a playlist from the link of a page. With look it only says what is there: title, length, sizes and subtitles.", &["link"],
                json!({"link": t("https://…"), "want": t("Words such as \"1080 mp4\", \"mp3\", \"flac\", \"mute\" or \"best\""), "out_folder": t("Whole path of a folder. Downloads without it"), "look": yes("Only say what is there")}), (false, false, false, true)),
            tool("job", "Follow long work", "How far a job is. Waits up to 50 seconds for its end, so ask again until it is done. With stop it is given up.", &["job"],
                json!({"job": num("The number that came with the work"), "stop": yes("Give it up")}), (false, false, true, false)),
            tool("open_in_gyre", "Open files in Gyre for the person", "Opens a window of Gyre on the screen of the person, who then goes on by hand. Use it when they want to do or decide something themselves.", &["files", "window"],
                json!({"files": files, "window": one(&WINDOWS.map(|w| w.0), &WINDOWS.map(|w| format!("{}: {}", w.0, w.2)).join(". "))}), (false, false, false, false)),
            tool("devices", "Devices linked with Gyre", "The names of the PCs that are linked with this one in Gyre, and whether they belong to the person or to a friend.", &[], json!({}), (true, false, true, false)),
            tool("send_to_device", "Send to a linked device", "Sends files, folders or text straight to a linked device. A friend has to say yes before it arrives.", &["device"],
                json!({"device": t("Its name, from devices"), "files": many("Whole paths of files and folders"), "text": t("Words, a link or code, sent letter by letter")}), (false, false, false, true)),
            tool("modules", "Modules of Gyre", "Free parts that Gyre fetches when they are wanted, such as ffmpeg for films, upscale, cutout for backgrounds, whisper for speech. Without an id it lists them with their size.", &[],
                json!({"get": t("Id of a module to download"), "remove": t("Id of a module to take away")}), (false, false, true, true)),
            tool("settings", "Settings of Gyre", "Without key it lists the settings with their values. With key and value it changes one, for every later use and for the person too, so only do that when they asked.", &[],
                json!({"search": t("Only settings with these words"), "key": t("Such as jpg.quality"), "value": t("The new value. usual puts it back")}), (false, false, true, false)),
            tool("skins", "Looks of the wheel", "Without anything it lists the skins. wear puts one on. guide says how a skin is written, and add checks and keeps one that you wrote.", &[],
                json!({"wear": t("Id of a skin"), "guide": yes("How to write a skin"), "add": t("The whole text of a new skin, written as the guide says")}), (false, false, false, false)),
            tool("own_actions", "The person's own actions", "Actions the person keeps on their wheel. Without anything it lists them. add keeps steps under a name so they can be used by hand later.", &[],
                json!({"add": t("A short name"), "steps": t("The steps, as for run_steps"), "kinds": t("Only for these files, such as \"image gif\". All that fit without it"), "remove": t("Name of one to take away")}), (false, false, true, false)),
            tool("watched_folders", "Folders that work by themselves", "Every file that arrives in a watched folder is worked on while Gyre runs. Without anything it lists them.", &[],
                json!({"add": t("Whole path of a folder"), "steps": t("The steps, as for run_steps"), "only": t("Only these files, such as \"heic, scan_*\""), "deep": yes("The folders inside it too"),
                    "then": one(&["keep", "move", "replace"], "What becomes of the originals. keep without it"), "out_folder": t("Where results go. A folder named Gyre inside it without this"), "remove": t("Whole path of a folder to stop watching. Its files stay")}), (false, false, true, false)),
        ]
    })
}

/// Name, steps, and what it is for.
const WINDOWS: [(&str, &str, &str); 14] = [
    ("wheel", "", "the wheel with everything Gyre can do"),
    ("editor", "edit", "crop, draw, text, blur, cut out, for pictures, films, sound and PDFs"),
    ("timeline", "edit cut", "cut films and join them"),
    ("pages", "edit pages", "turn, order and remove pages of a PDF"),
    ("collage", "edit collage", "several pictures in one"),
    ("float", "float", "keep it on top of everything"),
    ("facts", "facts", "everything about the file"),
    ("compare", "compare", "are these files the same"),
    ("rename", "rename", "rename many files with a preview"),
    ("share", "share", "the share window of Windows"),
    ("print", "paper", "print it"),
    ("phone", "phone", "a code to fetch it with a phone"),
    ("copy", "copy", "copy the files to the clipboard"),
    ("folder", "reveal", "show it in its folder"),
];

// ---------- work that may take long ----------

type End = std::result::Result<Value, String>;

struct Work {
    stop: CancelToken,
    now: Mutex<(f32, String)>,
    end: (Mutex<Option<End>>, Condvar),
}

static WORK: Mutex<BTreeMap<u32, Arc<Work>>> = Mutex::new(BTreeMap::new());
/// Settings for one time are everybody's while they last, so such work waits until it is alone.
static ALONE: RwLock<()> = RwLock::new(());

impl Work {
    /// Follow a job of Gyre to its end.
    fn drive(&self, job: &Arc<Job>) -> std::result::Result<Finished, Why> {
        loop {
            if self.stop.is_cancelled() { job.cancel.cancel(); }
            let (f, now, end) = job.look(|s| (s.fraction, s.now.as_ref().map(|n| n.1.clone()), s.end.clone()));
            *lock(&self.now) = (f, now.unwrap_or_else(|| job.title.clone()));
            if let Some(e) = end { return e; }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

fn begin(f: impl FnOnce(&Work) -> Result<Value> + Send + 'static) -> (u32, Arc<Work>) {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let w = Arc::new(Work { stop: CancelToken::new(), now: Mutex::new((0.0, String::new())), end: Default::default() });
    let n = NEXT.fetch_add(1, Relaxed);
    let mut all = lock(&WORK);
    // the last hundred answers can be asked for again
    while all.len() > 100 { let Some(old) = all.iter().find(|w| lock(&w.1.end.0).is_some()).map(|w| *w.0) else { break }; all.remove(&old); }
    all.insert(n, w.clone());
    drop(all);
    let mine = w.clone();
    std::thread::spawn(move || {
        let _com = shell::Com::new();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mine))).unwrap_or_else(|_| Err(anyhow!("Something went wrong inside Gyre")));
        *lock(&mine.end.0) = Some(r.map_err(|e| jobs::plain(&e)));
        mine.end.1.notify_all();
    });
    (n, w)
}

struct Asked<'a> {
    talk: &'a Talk,
    token: Option<Value>,
    stop: &'a CancelToken,
}

impl Asked<'_> {
    /// Wait for the end, telling how far it is. Work that takes longer goes on, and is asked for again.
    fn wait(&self, n: u32, w: &Work) -> Result<Vec<Value>> {
        let start = Instant::now();
        let (mut told_at, mut most) = (Instant::now(), 0.0);
        loop {
            {
                let g = lock(&w.end.0);
                let (g, _) = w.end.1.wait_timeout(g, Duration::from_millis(100)).unwrap_or_else(|e| e.into_inner());
                if let Some(e) = &*g { return e.clone().map(told).map_err(|e| anyhow!(e)); }
            }
            if self.stop.is_cancelled() { w.stop.cancel(); bail!("Cancelled"); }
            let (f, now) = lock(&w.now).clone();
            if let Some(t) = self.token.as_ref().filter(|_| f > most && told_at.elapsed() > Duration::from_millis(500)) {
                self.talk.say(&json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {"progressToken": t, "progress": f, "total": 1, "message": now}}));
                (told_at, most) = (Instant::now(), f);
            }
            if start.elapsed() > Duration::from_secs(PATIENCE) {
                return Ok(told(json!({"job": n, "done": false, "percent": (f * 100.0).round(), "now": now, "next": "Still working. Ask job with this number"})));
            }
        }
    }
}

fn why(e: &Why) -> anyhow::Error {
    match e {
        Why::Missing(h) => anyhow!("This needs {}. Fetch it first: {}", h.iter().map(|h| h.info().name).collect::<Vec<_>>().join(" and "), h.iter().map(|h| format!("modules {{\"get\": \"{}\"}}, {} MB", h.id(), h.left())).collect::<Vec<_>>().join("; ")),
        Why::Locked => anyhow!("This file is locked. Ask the person for its password, and send it as password"),
        e => anyhow!(e.words()),
    }
}

fn call(talk: &Talk, name: &str, a: &Args, token: Option<Value>, stop: &CancelToken) -> Result<Vec<Value>> {
    // the person may have changed something since. Not while something runs with settings of its own
    if let Ok(_g) = ALONE.try_write() { store::Settings::load(); quiet(); }
    if policy::off("agents") { bail!(policy::WORDS) }
    if !prefs::on("mcp.on") { bail!("The person has turned AI agents off in Gyre, under Settings, AI agents") }
    let asked = Asked { talk, token, stop };
    let r = match name {
        "what_can_gyre_do" => can(a),
        "run_steps" => work(&asked, a, &a.need("steps")?),
        "convert_files" => {
            let to = a.need("to")?.trim_start_matches('.').to_lowercase();
            let q = a.text("quality");
            work(&asked, a, &format!("to {}{}", quote(&to), if q.is_empty() { q } else { format!(" {}", quote(&q)) }))
        }
        "file_info" => info(a, stop),
        "read_text" => read(&asked, a),
        "view_file" => view(a),
        "download_media" => load(&asked, a),
        "job" => {
            let n = a.num("job").context("job is missing")? as u32;
            let w = lock(&WORK).get(&n).cloned().with_context(|| format!("There is no job {n}"))?;
            if a.on("stop") { w.stop.cancel(); }
            asked.wait(n, &w)
        }
        "open_in_gyre" => open(a),
        "devices" => Ok(told(json!({"devices": gyre_devices::linked(&store::home()).iter().map(|(c, mine)| json!({"name": c.name, "kind": c.kind, "belongs_to": if *mine { "the person" } else { "a friend" }})).collect::<Vec<_>>()}))),
        "send_to_device" => deliver(a),
        "modules" => modules(&asked, a),
        "settings" => settings(a),
        "skins" => skins(a),
        "own_actions" => own(a),
        "watched_folders" => watched(a),
        o => bail!("Gyre has no tool called {o}"),
    };
    agents::note(&lock(&talk.who), name, &if name == "convert_files" { format!("to {}", a.text("to")) } else { a.text("steps") }, &[a.list("files"), a.list("file"), a.list("link")].concat(), r.is_ok());
    r
}

fn can(a: &Args) -> Result<Vec<Value>> {
    let v = a.named()?;
    // an ending is enough
    let files: Vec<PathBuf> = if v.iter().all(|f| !f.contains(['\\', '/', '*'])) { v.iter().map(|f| menu::sample(&ext_or(f))).collect() } else { a.files(true)? };
    let words: Vec<String> = a.text("search").to_lowercase().split_whitespace().map(String::from).collect();
    // all of the words, or any of them when nothing has all
    let mut out = found(&files, &|hay| words.iter().all(|w| hay.contains(w)));
    if out.is_empty() && words.len() > 1 { out = found(&files, &|hay| words.iter().any(|w| w.len() > 2 && hay.contains(w))); }
    let formats = menu::common(&files);
    if !formats.is_empty() && words.is_empty() { out += &format!("\nEvery format it can become, with \"to\": {}\n", formats.join(" ")); }
    if out.is_empty() { bail!("{}", if words.is_empty() { "Gyre can do nothing with this kind of file".into() } else { format!("Nothing about \"{}\" for this kind of file. Try other words, or none", words.join(" ")) }) }
    Ok(vec![said(out.trim_end())])
}

fn found(files: &[PathBuf], is: &dyn Fn(&str) -> bool) -> String {
    let mut out = String::new();
    for p in Page::ALL {
        let mut head = false;
        for s in menu::wheel(p, files) {
            for (above, s) in std::iter::once((None, &s)).chain(s.subs.iter().map(|x| (Some(&s), x))) {
                if menu::is_app(&s.recipe) && !matches!(s.recipe.split(' ').next(), Some("rename" | "unblock" | "install" | "copy-hash")) { continue; }
                let label = above.map_or(s.label.clone(), |a| format!("{} > {}", a.label, s.label));
                let hay = format!("{label} {} {} {}", s.says, s.recipe, menu::also(&s.recipe).collect::<Vec<_>>().join(" ")).to_lowercase();
                if !is(&hay) { continue; }
                if !head { out += &format!("{}{}\n", if out.is_empty() { "" } else { "\n" }, p.name()); head = true; }
                let missing = Recipe::parse(&s.recipe).map(|r| run::missing(files, &r)).unwrap_or_default();
                out += &format!("{label}: {}{}\n", s.recipe, if missing.is_empty() { String::new() } else { format!("   (needs the module {})", missing.iter().map(|h| h.id()).collect::<Vec<_>>().join(" and ")) });
            }
        }
    }
    let own: Vec<_> = menu::steps(files).into_iter().filter(|(s, says)| is(&format!("{s} {says}").to_lowercase())).collect();
    if !own.is_empty() {
        out += &format!("{}With numbers and words of your own\n", if out.is_empty() { "" } else { "\n" });
        for (s, says) in own { out += &format!("{s}   ({says})\n"); }
    }
    out
}

fn ext_or(f: &str) -> String {
    let e = ext_of(Path::new(f));
    if e.is_empty() { f.trim().trim_start_matches('.').to_lowercase() } else { e }
}

/// Is an agent allowed to do these steps?
fn allowed(r: &Recipe, replace: bool) -> Result<()> {
    if free() { return Ok(()); }
    if replace || r.0.iter().any(|s| matches!(s.verb.as_str(), "run" | "rename" | "unblock" | "install" | "shred" | "move-to")) { bail!(LOCKED) }
    Ok(())
}

fn work(asked: &Asked, a: &Args, steps: &str) -> Result<Vec<Value>> {
    let mut r = menu::check(steps)?;
    if let Some(q) = r.asks().first() { bail!("Write your answer in place of {q}") }
    let app = menu::is_app(&r.0[0].verb);
    if app && r.0.len() > 1 { bail!("\"{}\" stands alone", r.0[0].verb) }
    if app && !matches!(r.0[0].verb.as_str(), "rename" | "unblock" | "install" | "copy-hash") { bail!("\"{}\" needs the person. Use open_in_gyre", r.0[0].verb) }
    if let Some(s) = r.0.iter().skip(1).find(|s| menu::is_app(&s.verb)) { bail!("\"{}\" needs the person. Use open_in_gyre", s.verb) }
    let replace = a.on("replace");
    allowed(&r, replace)?;
    let name = a.text("name");
    if !name.is_empty() && !app { r.0.retain(|s| s.verb != "called"); r.0.push(Step { verb: "called".into(), args: vec![name] }); }
    let out = a.folder("out_folder")?;
    if replace && out.is_some() { bail!("replace and out_folder do not go together") }
    let files = a.files(matches!(r.first(), "zip" | "pack" | "tidy" | "rename" | "to"))?;
    let missing = run::missing(&files, &r);
    if !missing.is_empty() { return Err(why(&Why::Missing(missing))); }
    let mut set = vec![];
    if let Some(Value::Object(o)) = a.0.get("settings") {
        for (k, v) in o { let v = v.as_str().map_or_else(|| v.to_string(), String::from); fits(k, &v)?; set.push((k.clone(), v)); }
    }
    if let Some(d) = &out { std::fs::create_dir_all(d).with_context(|| format!("Gyre cannot make {}", d.display()))?; }
    let password = a.text("password");
    let (n, w) = begin(move |w| {
        // settings for one time only, and nobody else meets them
        let (_many, _one);
        if set.is_empty() { _many = ALONE.read(); } else { _one = ALONE.write(); }
        let had = prefs::saved();
        struct Back(Option<BTreeMap<String, String>>);
        impl Drop for Back { fn drop(&mut self) { if let Some(h) = self.0.take() { prefs::load(h); } } }
        let _back = Back((!set.is_empty()).then_some(had));
        for (k, v) in &set { prefs::set(k, v); }
        let start = Instant::now();
        let job = if app { cli::own(&r.0[0], files)? } else { jobs::start_as(r, files, &password, out.as_deref(), replace) };
        let end = w.drive(&job).map_err(|e| why(&e))?;
        let (text, failed) = job.look(|s| (s.words.clone(), s.failed.clone()));
        let mut v = json!({"done": true, "made": paths(&end.files), "seconds": (start.elapsed().as_secs_f64() * 10.0).round() / 10.0});
        if !text.is_empty() { v["text"] = text.into(); }
        if !failed.is_empty() { v["did_not_work"] = failed.iter().map(|(f, e)| json!({"file": f.display().to_string(), "why": e})).collect(); }
        Ok(v)
    });
    asked.wait(n, &w)
}

fn info(a: &Args, stop: &CancelToken) -> Result<Vec<Value>> {
    let files = a.files(true)?;
    let all = files.len();
    let v: Vec<Value> = files.iter().take(50).map(|f| match run::facts(f, &a.text("password"), Cx { say: &|_| {}, cancel: stop }) {
        Ok(facts) => Value::Object(std::iter::once(("File".to_string(), json!(f.display().to_string()))).chain(facts.into_iter().map(|(k, v)| (k, json!(v)))).collect()),
        Err(e) => json!({"File": f.display().to_string(), "error": jobs::plain(&e)}),
    }).collect();
    Ok(told(if all > v.len() { json!({"files": v, "more": all - v.len()}) } else { json!({"files": v}) }))
}

/// So many letters at once. More would fill the head of an agent.
const PART: usize = 40_000;

fn read(asked: &Asked, a: &Args) -> Result<Vec<Value>> {
    let f = a.files(false)?;
    let [f] = &f[..] else { bail!("One file at a time") };
    let from = a.num("from").unwrap_or(0.0).max(0.0) as usize;
    // what was read stays, so the next part comes at once
    static LAST: Mutex<Option<(PathBuf, std::time::SystemTime, String)>> = Mutex::new(None);
    let when = f.metadata()?.modified()?;
    let kept = lock(&LAST).as_ref().filter(|l| l.0 == *f && l.1 == when).map(|l| l.2.clone());
    let part = move |t: &str| {
        let all = t.chars().count();
        let some: String = t.chars().skip(from).take(PART).collect();
        let mut v = json!({"text": some});
        if from + PART < all { v["more"] = json!(format!("{all} letters in all. Go on with from {}", from + PART)); }
        v
    };
    if let Some(t) = kept { return Ok(told(part(&t))); }
    let r = Recipe::parse("read")?;
    let missing = run::missing(std::slice::from_ref(f), &r);
    if !missing.is_empty() { return Err(why(&Why::Missing(missing))); }
    // plain text needs no reading at all
    if kind_of(f) == Kind::Code || matches!(ext_of(f).as_str(), "txt" | "md" | "csv" | "json" | "srt" | "vtt" | "xml") {
        let t = String::from_utf8_lossy(&std::fs::read(f)?).into_owned();
        return Ok(told(part(&t)));
    }
    let (f, password) = (f.clone(), a.text("password"));
    let (n, w) = begin(move |w| {
        let _many = ALONE.read();
        let job = jobs::start_as(r, vec![f.clone()], &password, None, false);
        w.drive(&job).map_err(|e| why(&e))?;
        let t = job.look(|s| s.words.clone());
        let v = part(&t);
        *lock(&LAST) = Some((f, when, t));
        Ok(v)
    });
    asked.wait(n, &w)
}

fn view(a: &Args) -> Result<Vec<Value>> {
    let f = PathBuf::from(a.need("file")?);
    if !f.is_absolute() { bail!("Write the whole path of the file") }
    if !f.is_file() { bail!("There is no file {}", f.display()) }
    let side = a.num("size").unwrap_or(1024.0).clamp(64.0, 2048.0) as u32;
    let (img, note) = match kind_of(&f) {
        Kind::Pdf => {
            let page = a.num("page").unwrap_or(1.0).max(1.0) as usize;
            let (i, n) = gyre_tools::pdf::one(&f, &a.text("password"), page - 1, side)?;
            (i, format!("Page {} of {n}", page.min(n)))
        }
        Kind::Video => {
            if !helper::is_ready(Helper::Ffmpeg) { return Err(why(&Why::Missing(vec![Helper::Ffmpeg]))); }
            let at = a.text("at");
            let s = if at.is_empty() { 0.0 } else { gyre_tools::load::seconds(&at).with_context(|| format!("\"{at}\" is no time. Write 1:30 or 90"))? };
            (gyre_tools::av::small_at(&f, s, side.min(1080)).with_context(|| format!("There is no picture at {s} seconds"))?, format!("At {s} seconds"))
        }
        Kind::Image | Kind::Gif => { let i = gyre_tools::pic::open(&f)?; let n = format!("{} × {} pixels", i.width(), i.height()); (i, n) }
        _ => bail!("Gyre can show pictures, PDFs and films here. Use read_text or file_info for this one"),
    };
    let img = if img.width().max(img.height()) > side { img.thumbnail(side, side) } else { img };
    // see-through parts have to stay see-through
    let (bytes, mime) = if img.color().has_alpha() {
        let mut b = std::io::Cursor::new(vec![]);
        img.write_to(&mut b, image::ImageFormat::Png)?;
        (b.into_inner(), "image/png")
    } else { (gyre_tools::pic::jpg(&img, 86)?, "image/jpeg") };
    Ok(vec![json!({"type": "image", "data": base64::engine::general_purpose::STANDARD.encode(bytes), "mimeType": mime}), said(&note)])
}

fn load(asked: &Asked, a: &Args) -> Result<Vec<Value>> {
    use gyre_tools::load as l;
    policy::allow("download")?;
    let url = a.need("link")?;
    if !gyre_tools::link::is_link(&url) { bail!("{url} is not a link") }
    if !helper::is_ready(Helper::Links) { return Err(why(&Why::Missing(vec![Helper::Links]))); }
    let words: Vec<String> = a.text("want").split_whitespace().map(String::from).collect();
    if let Some(o) = words.iter().find(|o| !l::knows(o)) { bail!("Gyre does not know \"{o}\". Say a height such as 1080, or mp4, mkv, webm, mp3, m4a, opus, flac, wav, mute, best") }
    let look = a.on("look");
    let to = match a.folder("out_folder")? { Some(d) => d, None => crate::loads::folder() };
    let (n, w) = begin(move |w| {
        let _many = ALONE.read();
        if look {
            let v = l::look(&url, &w.stop)?;
            return Ok(json!({"title": v.title, "by": v.by, "site": v.site, "seconds": v.seconds, "live": v.live, "heights": v.sizes.iter().map(|s| s.name).collect::<Vec<_>>(), "subtitles": v.subs,
                "list": v.list.iter().take(200).map(|e| json!({"title": e.title, "link": e.url, "seconds": e.seconds})).collect::<Vec<_>>()}));
        }
        std::fs::create_dir_all(&to)?;
        let want = l::Want::read(&words);
        let u = url.clone();
        let job = jobs::quick(&url, "", vec![], move |j| {
            let at = to.join(format!(".gyre-{}-{:x}", std::process::id(), std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos())));
            let r = l::save(&u, &want, &l::args(&want), &at, &to, &j.cancel, &mut |n| {
                if let Some(a) = n.at { j.at(a); }
                j.tell(if n.title.is_empty() { &u } else { &n.title }, &n.says);
            });
            if r.is_err() { let _ = std::fs::remove_dir_all(&at); }
            Ok(Finished { files: r?, ..Default::default() })
        });
        let end = w.drive(&job).map_err(|e| why(&e))?;
        Ok(json!({"done": true, "made": paths(&end.files)}))
    });
    asked.wait(n, &w)
}

/// Hand something to the Gyre on the screen. It starts when it does not run yet.
fn hand(args: &[String]) -> Result<()> {
    use std::process::Stdio;
    std::process::Command::new(shell::exe()).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    Ok(())
}

fn open(a: &Args) -> Result<Vec<Value>> {
    let what = a.need("window")?;
    let w = WINDOWS.iter().find(|w| w.0 == what).with_context(|| format!("There is no window {what}"))?;
    let files = a.files(true)?;
    if let Some(v) = w.1.split(' ').next().filter(|v| policy::stops(v)) { bail!("{}: {v}", policy::WORDS) }
    let args = if w.1.is_empty() { vec!["--open".to_string()] } else { vec!["--do".into(), w.1.into()] };
    hand(&args.into_iter().chain(paths(&files)).collect::<Vec<_>>())?;
    Ok(vec![said("It is on the screen now. The person goes on from there")])
}

fn deliver(a: &Args) -> Result<Vec<Value>> {
    policy::allow("send")?;
    let name = a.need("device")?;
    let id = crate::devices::find(&name).with_context(|| format!("No device is called {name}. The devices tool lists them"))?;
    // letter by letter: spaces at the ends are part of code
    let text = a.0.get("text").and_then(Value::as_str).filter(|t| !t.trim().is_empty());
    match (text, a.list("files").is_empty()) {
        (Some(_), false) => bail!("Either files or text"),
        (Some(t), _) => {
            // a command line holds only so much, and a file holds everything
            if t.len() > 8_000 {
                let d = store::home().join("sent").join(format!("{:x}", std::time::UNIX_EPOCH.elapsed()?.as_millis()));
                std::fs::create_dir_all(&d)?;
                std::fs::write(d.join("Text.txt"), t)?;
                hand(&["--do".into(), format!("send {id}"), d.join("Text.txt").display().to_string()])?;
            } else { hand(&["--go".into(), format!("tell {id}\n{t}")])?; }
        }
        (None, false) => { let f = a.files(true)?; hand(&["--do".to_string(), format!("send {id}")].into_iter().chain(paths(&f)).collect::<Vec<_>>())?; }
        _ => bail!("Say what to send: files or text"),
    }
    Ok(vec![said(&format!("On its way to {name}. Gyre shows a card when it has arrived"))])
}

fn modules(asked: &Asked, a: &Args) -> Result<Vec<Value>> {
    policy::allow("modules")?;
    let which = |id: &str| Helper::by_id(id).filter(|h| Helper::offered().contains(h)).with_context(|| format!("There is no module {id}"));
    let (get, away) = (a.text("get"), a.text("remove"));
    if !get.is_empty() {
        let h = which(&get)?;
        if helper::is_ready(h) { return Ok(vec![said(&format!("{} is here already", h.info().name))]); }
        let (n, w) = begin(move |w| {
            w.drive(&jobs::fetch(h, None)).map_err(|e| why(&e))?;
            Ok(json!({"done": true, "ready": h.id()}))
        });
        return asked.wait(n, &w);
    }
    if !away.is_empty() {
        let h = which(&away)?;
        if !free() { bail!(LOCKED) }
        helper::remove(h)?;
        return Ok(vec![said(&format!("{} is gone", h.info().name))]);
    }
    Ok(told(json!({"modules": Helper::offered().into_iter().map(|h| { let i = h.info(); let ready = helper::is_ready(h); let mut v = json!({"id": h.id(), "name": i.name, "does": i.does, "ready": ready}); if !ready { v["megabytes"] = h.left().into(); } v }).collect::<Vec<_>>()})))
}

/// Can this setting have this value, and may an agent give it?
fn fits(key: &str, value: &str) -> Result<()> {
    let o = prefs::opt(key).with_context(|| format!("There is no setting {key}"))?;
    if key.starts_with("mcp.") { bail!("Only the person can change what agents may do") }
    if policy::fixed(key, value).is_some_and(|v| v != value) { bail!(policy::WORDS) }
    // these open the PC to others, use what the person is signed in to, or touch their files later
    if !free() && (key.starts_with("dev.") || key.starts_with("mod.") || key.starts_with("load.cookie") || key == "app.updates" || key == "save.where" && value == "replace") { bail!(LOCKED) }
    match &o.how {
        How::Pick(of) => if !of.is_empty() && !of.iter().any(|v| v.0 == value) { bail!("{key} can be {}", of.iter().map(|v| v.0).collect::<Vec<_>>().join(", ")) },
        How::Slide { min, max, unit, .. } => if !value.parse::<f32>().is_ok_and(|v| v >= *min && v <= *max) { bail!("{key} goes from {min} to {max}{}", if unit.is_empty() { String::new() } else { format!(" ({unit})") }) },
        How::Switch => if !matches!(value, "yes" | "no") { bail!("{key} can be yes or no") },
        How::Folder => if !value.is_empty() && !Path::new(value).is_dir() { bail!("There is no folder {value}") },
        How::Key(_) => if value != "none" && crate::keys::read(value).vk == 0 { bail!("{value} is no key. Write it as ctrl+alt+space") },
        How::Text(_) => {}
    }
    Ok(())
}

/// Change what Gyre keeps, and let the one on the screen know.
fn keep(f: impl FnOnce(&mut store::Settings) -> Result<()>) -> Result<()> {
    let _g = ALONE.write();
    let mut s = store::Settings::load();
    let r = f(&mut s).and_then(|_| s.save());
    quiet();
    r?;
    crate::app::tell_running("reread");
    Ok(())
}

fn settings(a: &Args) -> Result<Vec<Value>> {
    let key = a.text("key");
    if !key.is_empty() && a.0.contains_key("value") {
        let o = prefs::opt(&key).with_context(|| format!("There is no setting {key}"))?;
        let v = Some(a.text("value")).filter(|v| v != "usual").unwrap_or_else(|| o.usual.into());
        fits(&key, &v)?;
        keep(|_| { prefs::set(&key, &v); crate::options::one_each(&key, &v); Ok(()) })?;
        return Ok(vec![said(&format!("{} is now {v}", if o.name.is_empty() { o.key } else { o.name }))]);
    }
    // as the person has them, without what this program does for itself
    let had = { let _g = ALONE.write(); store::Settings::load(); let v = prefs::saved(); quiet(); v };
    let words: Vec<String> = format!("{} {key}", a.text("search")).to_lowercase().split_whitespace().map(String::from).collect();
    let mut out = String::new();
    for (group, of) in prefs::groups() {
        let mut head = false;
        for o in of.iter().filter(|o| !o.name.is_empty()) {
            let can = match &o.how {
                How::Pick(of) => of.iter().map(|v| v.0).collect::<Vec<_>>().join(", "),
                How::Slide { min, max, unit, .. } => format!("{min} to {max}{unit}"),
                How::Switch => "yes, no".into(),
                How::Folder => "a folder".into(),
                How::Text(_) => "text".into(),
                How::Key(_) => "a key".into(),
            };
            let line = format!("{} = {}   {}{} ({can})", o.key, had.get(o.key).map_or(o.usual, String::as_str), o.name, if o.says.is_empty() { String::new() } else { format!(". {}", o.says) });
            if !words.iter().all(|w| format!("{group} {line}").to_lowercase().contains(w)) { continue; }
            if !head { out += &format!("{}{group}\n", if out.is_empty() { "" } else { "\n" }); head = true; }
            out += &line;
            out.push('\n');
        }
    }
    if out.is_empty() { bail!("No setting has these words") }
    Ok(vec![said(out.trim_end())])
}

fn skins(a: &Args) -> Result<Vec<Value>> {
    if a.on("guide") { return Ok(vec![said(&gyre_skin::skin_prompt(None))]); }
    let new = a.text("add");
    if !new.is_empty() {
        let mut s = gyre_skin::Skin::from_text(&new).map_err(|e| anyhow!("{e}"))?;
        crate::compile::code(&s).map_err(|e| anyhow!("The skin does not work yet: {e}"))?;
        store::add_skin(&mut s)?;
        crate::app::tell_running("reread");
        return Ok(told(json!({"added": s.id, "name": s.name, "next": "wear puts it on"})));
    }
    let id = a.text("wear");
    let all = store::all_skins();
    if !id.is_empty() {
        let s = all.iter().find(|s| s.skin.id == id || s.skin.name.eq_ignore_ascii_case(&id)).with_context(|| format!("There is no skin {id}"))?;
        keep(|k| { k.skin = s.skin.id.clone(); Ok(()) })?;
        return Ok(vec![said(&format!("The wheel wears {}", s.skin.name))]);
    }
    let on = { let _g = ALONE.write(); let s = store::Settings::load().skin; quiet(); s };
    Ok(told(json!({"wearing": on, "skins": all.iter().map(|s| json!({"id": s.skin.id, "name": s.skin.name, "made_by_the_person": !s.built_in})).collect::<Vec<_>>()})))
}

fn own(a: &Args) -> Result<Vec<Value>> {
    let (add, away) = (a.text("add"), a.text("remove"));
    if !add.is_empty() {
        let steps = a.need("steps")?;
        allowed(&menu::check(&steps)?, false)?;
        if add.chars().count() > 24 { bail!("The name is longer than 24 letters") }
        let kinds = a.text("kinds").split_whitespace().collect::<Vec<_>>().join(" ");
        let known = menu::kinds();
        if let Some(k) = kinds.split(' ').find(|k| !k.is_empty() && !known.contains(k)) { bail!("There is no kind of file called {k}. There are: {}", known.join(", ")) }
        keep(|_| {
            let mut c = menu::changes();
            c.own.retain(|o| o.label != add);
            c.own.push(menu::Own { label: add.clone(), recipe: steps.clone(), kinds });
            menu::change(c);
            Ok(())
        })?;
        return Ok(vec![said(&format!("{add} is on the wheel, under Your own"))]);
    }
    if !away.is_empty() {
        keep(|_| {
            let mut c = menu::changes();
            let n = c.own.len();
            c.own.retain(|o| !o.label.eq_ignore_ascii_case(&away));
            if c.own.len() == n { bail!("There is no action called {away}") }
            menu::change(c);
            Ok(())
        })?;
        return Ok(vec![said(&format!("{away} is gone"))]);
    }
    Ok(told(json!({"own_actions": menu::changes().own.iter().map(|o| json!({"name": o.label, "steps": o.recipe, "kinds": o.kinds})).collect::<Vec<_>>()})))
}

fn watched(a: &Args) -> Result<Vec<Value>> {
    if let Some(folder) = a.folder("add")? {
        if !folder.is_dir() { bail!("There is no folder {}", folder.display()) }
        let recipe = a.need("steps")?;
        let r = watch::steps(&recipe)?;
        let then = watch::Then::read(&a.text("then"));
        allowed(&r, then != watch::Then::Keep)?;
        let rule = watch::Rule { folder: folder.clone(), name: folder.file_name().unwrap_or_default().to_string_lossy().into_owned(), recipe, on: true, then, deep: a.on("deep"), only: a.text("only"), out: a.folder("out_folder")?.unwrap_or_default(), ..Default::default() };
        let out = rule.out();
        keep(|_| { let mut v = watch::rules(); v.push(rule); watch::set(v); Ok(()) })?;
        return Ok(vec![said(&format!("New files in {} are worked on while Gyre runs. Results go to {}", folder.display(), out.display()))]);
    }
    if let Some(folder) = a.folder("remove")? {
        keep(|_| {
            let mut v = watch::rules();
            let n = v.len();
            v.retain(|r| r.folder != folder);
            if v.len() == n { bail!("{} is not watched", folder.display()) }
            watch::set(v);
            Ok(())
        })?;
        return Ok(vec![said(&format!("{} is not watched any more", folder.display()))]);
    }
    Ok(told(json!({"watched_folders": watch::rules().iter().map(|r| json!({"folder": r.folder.display().to_string(), "steps": r.recipe, "only": r.only, "on": r.on, "then": r.then.id(), "results": r.out().display().to_string()})).collect::<Vec<_>>()})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Heard(Arc<Mutex<Vec<u8>>>);
    impl Write for Heard {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { lock(&self.0).extend_from_slice(b); Ok(b.len()) }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
    struct Line(Arc<Talk>, Heard);
    impl Line {
        fn new() -> Line { let h = Heard::default(); Line(Talk::new(Box::new(h.clone())), h) }
        /// What comes back for this. Nothing after two seconds is nothing at all.
        fn ask(&self, v: Value) -> Option<Value> { self.raw(v.to_string().as_bytes()) }
        fn raw(&self, b: &[u8]) -> Option<Value> {
            lock(&self.1.0).clear();
            self.0.hear(b);
            let until = Instant::now() + Duration::from_secs(2);
            loop {
                let t = lock(&self.1.0).clone();
                if t.ends_with(b"\n") { assert_eq!(t.iter().filter(|c| **c == b'\n').count(), 1, "one line for one message"); return Some(serde_json::from_slice(&t).unwrap()); }
                if Instant::now() > until { return None; }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        fn now(&self, id: i32, method: &str, mut p: Value) -> Value {
            p["_meta"] = json!({VERSION: NOW, CAN: {}, CLIENT: {"name": "a test", "version": "1"}});
            self.ask(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": p})).unwrap()
        }
    }

    #[test]
    fn the_new_way_stands_alone() {
        let l = Line::new();
        let d = l.now(1, "server/discover", json!({}));
        assert!(d["result"]["supportedVersions"].as_array().unwrap().contains(&json!(NOW)) && d["result"]["resultType"] == "complete" && d["result"]["_meta"][SERVER]["name"] == "gyre", "{d}");
        let t = l.now(2, "tools/list", json!({}));
        assert!(t["result"]["ttlMs"].is_number() && t["result"]["cacheScope"] == "public" && t["id"] == 2);
        // who does not say its version, or an unknown one, hears why
        let no = l.ask(json!({"jsonrpc": "2.0", "id": "a", "method": "tools/list"})).unwrap();
        assert!(no["error"]["code"] == -32602 && no["id"] == "a", "{no}");
        let no = l.ask(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list", "params": {"_meta": {VERSION: "2020-01-01", CAN: {}}}})).unwrap();
        assert!(no["error"]["code"] == -32022 && no["error"]["data"]["requested"] == "2020-01-01", "{no}");
        let no = l.ask(json!({"jsonrpc": "2.0", "id": 4, "method": "tools/list", "params": {"_meta": {VERSION: NOW}}})).unwrap();
        assert_eq!(no["error"]["code"], -32602);
        assert_eq!(l.now(5, "prompts/list", json!({}))["error"]["code"], -32601);
        assert_eq!(l.now(6, "tools/call", json!({"name": "fly"}))["error"]["code"], -32602);
        assert_eq!(l.now(7, "tools/call", json!({"name": "job", "arguments": [1]}))["error"]["code"], -32602);
    }

    #[test]
    fn the_older_way_shakes_hands() {
        let l = Line::new();
        for (want, got) in [("2025-06-18", "2025-06-18"), ("2024-11-05", "2024-11-05"), ("1.0", BEFORE[0])] {
            let r = l.ask(json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": want, "capabilities": {}, "clientInfo": {"name": "old", "version": "1"}}})).unwrap();
            assert!(r["result"]["protocolVersion"] == got && r["result"]["serverInfo"]["name"] == "gyre" && r["result"].get("resultType").is_none(), "{r}");
        }
        assert_eq!(*lock(&l.0.who), "old");
        let r = l.ask(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})).unwrap();
        assert!(r["result"]["tools"].as_array().is_some_and(|t| t.len() == 16));
        assert_eq!(l.ask(json!({"jsonrpc": "2.0", "id": 2, "method": "ping"})).unwrap()["result"], json!({}));
    }

    #[test]
    fn noise_gets_a_plain_answer() {
        let l = Line::new();
        assert_eq!(l.raw(b"{oops").unwrap()["error"]["code"], -32700);
        assert_eq!(l.raw(b"[]").unwrap()["error"]["code"], -32600);
        assert_eq!(l.raw(b"\xff\xfe").unwrap()["error"]["code"], -32700);
        // words that ask for nothing stay without an answer
        for b in [&b"  \r\n"[..], br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, br#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":9}}"#, br#"{"jsonrpc":"2.0","id":4,"result":{}}"#] {
            lock(&l.1.0).clear();
            l.0.hear(b);
            assert!(lock(&l.1.0).is_empty(), "{}", String::from_utf8_lossy(b));
        }
    }

    #[test]
    fn every_tool_says_what_it_takes() {
        let all = tools();
        let mut names = vec![];
        for t in all {
            let n = t["name"].as_str().unwrap();
            assert!(n.len() <= 64 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "{n}");
            assert!(!names.contains(&n), "{n} is there twice");
            names.push(n);
            let s = &t["inputSchema"];
            assert!(s["type"] == "object" && t["description"].as_str().is_some_and(|d| d.len() > 20), "{n}");
            for r in s["required"].as_array().into_iter().flatten() { assert!(s["properties"].get(r.as_str().unwrap()).is_some(), "{n}: {r}"); }
            for (k, p) in s["properties"].as_object().unwrap() { assert!(p["type"].is_string(), "{n}: {k}"); }
            assert!(!t.to_string().contains('\u{2014}'), "{n}");
        }
        // every window it can open is a real one
        for w in WINDOWS.iter().filter(|w| !w.1.is_empty()) { menu::check(w.1).unwrap_or_else(|e| panic!("{}: {e}", w.0)); }
    }

    #[test]
    fn the_careful_way_only_makes_new_files() {
        for bad in ["run \"cmd {in} {out}\"", "rename \"{n}\"", "unblock", "install", "shred"] { assert!(allowed(&menu::check(bad).unwrap(), false).is_err(), "{bad}"); }
        for good in ["resize 400 max | gray | to png", "compress 8mb", "to mp3", "zip"] { allowed(&menu::check(good).unwrap(), false).unwrap(); }
        assert!(allowed(&menu::check("gray").unwrap(), true).is_err());
        assert!(fits("jpg.quality", "70").is_ok());
        for (k, v) in [("jpg.quality", "101"), ("jpg.quality", "good"), ("mcp.may", "all"), ("mcp.on", "no"), ("save.where", "replace"), ("nothing.here", "1")] { assert!(fits(k, v).is_err(), "{k} = {v}"); }
    }
}
