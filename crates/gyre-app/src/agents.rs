//! The AI apps on this PC, and how each of them learns that Gyre is there. Nothing is written into their files
//! before somebody asks for it.

use crate::{shell, store};
use anyhow::{bail, Context, Result};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// `{"mcpServers": {"gyre": {…}}}`, with these fields too.
    Json(&'static [(&'static str, &'static str)]),
    /// `[mcp_servers.gyre]`
    Toml,
}

pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    kind: Kind,
    /// What shows that the app is there. Then the file, which may be somewhere else.
    places: &'static [(Base, &'static str, &'static str)],
    /// What a person does so the app sees it.
    pub then: &'static str,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Base { Home, Roaming, Local, Copilot }

const ANTIGRAVITY: &str = ".gemini/config/mcp_config.json";

/// Every place here stands in the documentation of the app.
pub static APPS: [App; 8] = [
    App { id: "claude-code", name: "Claude Code", kind: Kind::Json(&[("type", "stdio")]), places: &[(Base::Home, ".claude", ".claude.json")], then: "Start a new session" },
    App { id: "claude", name: "Claude", kind: Kind::Json(&[]), places: &[(Base::Roaming, "Claude", "Claude/claude_desktop_config.json"), (Base::Local, "Packages/Claude_pzs8sxrjxfjjc", "Packages/Claude_pzs8sxrjxfjjc/LocalCache/Roaming/Claude/claude_desktop_config.json")], then: "Quit Claude from its tray icon and open it again" },
    App { id: "codex", name: "Codex", kind: Kind::Toml, places: &[(Base::Home, ".codex", ".codex/config.toml")], then: "Start a new session" },
    App { id: "cursor", name: "Cursor", kind: Kind::Json(&[]), places: &[(Base::Home, ".cursor", ".cursor/mcp.json")], then: "Restart Cursor" },
    // the app, the editor and the command line have a folder each, and one list for all of them
    App { id: "antigravity", name: "Antigravity", kind: Kind::Json(&[]), places: &[(Base::Home, ".gemini/antigravity", ANTIGRAVITY), (Base::Home, ".gemini/antigravity-ide", ANTIGRAVITY), (Base::Home, ".gemini/antigravity-cli", ANTIGRAVITY)], then: "Restart Antigravity" },
    App { id: "copilot", name: "VS Code and Copilot", kind: Kind::Json(&[("type", "stdio"), ("tools", "*")]), places: &[(Base::Copilot, "", "mcp-config.json")], then: "Reload the window, or start a new session" },
    App { id: "gemini", name: "Gemini CLI", kind: Kind::Json(&[]), places: &[(Base::Home, ".gemini/settings.json", ".gemini/settings.json")], then: "Start it again" },
    App { id: "lmstudio", name: "LM Studio", kind: Kind::Json(&[]), places: &[(Base::Home, ".lmstudio", ".lmstudio/mcp.json")], then: "Turn Gyre on in the Program tab" },
];

/// Where the folders of this person are. Tests have their own.
#[derive(Clone)]
pub struct Roots { home: PathBuf, roaming: PathBuf, local: PathBuf, copilot: PathBuf }

impl Roots {
    pub fn real() -> Roots {
        // pictures and tests must not see, nor touch, what is on this PC
        if let Some(r) = std::env::var_os("GYRE_AGENTS").map(PathBuf::from) { return Roots::in_one(&r); }
        let at = |v: &str| std::env::var_os(v).map(PathBuf::from).unwrap_or_default();
        let home = at("USERPROFILE");
        Roots { copilot: Some(at("COPILOT_HOME")).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| home.join(".copilot")), home, roaming: at("APPDATA"), local: at("LOCALAPPDATA") }
    }
    fn in_one(r: &Path) -> Roots {
        Roots { home: r.join("home"), roaming: r.join("roaming"), local: r.join("local"), copilot: r.join("home/.copilot") }
    }
    fn of(&self, b: Base) -> &Path {
        match b { Base::Home => &self.home, Base::Roaming => &self.roaming, Base::Local => &self.local, Base::Copilot => &self.copilot }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// The app is not on this PC.
    Away,
    Without,
    Here,
    /// It knows a Gyre in another place.
    Other(String),
    /// Its file can not be read.
    Broken(String),
}

/// The program that an AI app starts.
pub fn exe() -> String {
    // the folder of a package changes with every version, its short name does not
    if crate::package::is() {
        let a = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Microsoft/WindowsApps/gyre.exe");
        return a.display().to_string().replace('/', "\\");
    }
    shell::exe()
}

fn same(a: &str, b: &str) -> bool {
    a.replace('/', "\\").eq_ignore_ascii_case(&b.replace('/', "\\"))
}

/// Text of a file that may not be there yet.
fn text(f: &Path) -> Result<String> {
    match std::fs::read(f) {
        Ok(b) => Ok(String::from_utf8(b).context("it is not plain text")?.trim_start_matches('\u{feff}').into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e.into()),
    }
}

fn map(t: &str) -> Result<Map<String, Value>> {
    if t.trim().is_empty() { return Ok(Map::new()); }
    match serde_json::from_str(t) { Ok(Value::Object(o)) => Ok(o), Ok(_) => bail!("it does not begin with {{"), Err(e) => bail!("{e}") }
}

/// The spaces that a line of this file begins with, so it goes on looking the way it did.
fn indent(t: &str) -> &str {
    t.lines().skip(1).find(|l| l.trim_start().len() < l.len() && !l.trim().is_empty()).map_or("  ", |l| &l[..l.len() - l.trim_start().len()])
}

fn json_text(o: &Map<String, Value>, was: &str) -> Result<String> {
    use serde::Serialize;
    let mut b = vec![];
    let f = serde_json::ser::PrettyFormatter::with_indent(indent(was).as_bytes());
    o.serialize(&mut serde_json::Serializer::with_formatter(&mut b, f))?;
    Ok(String::from_utf8(b)? + if was.is_empty() || was.ends_with('\n') { "\n" } else { "" })
}

/// Keep comments and unrelated tables, even if a multiline string looks like a table header.
fn codex_config(t: &str, exe: Option<&str>) -> Result<String> {
    use toml_edit::{DocumentMut, Item, Table, value};
    let mut doc = t.parse::<DocumentMut>().map_err(|e| anyhow::anyhow!("{}", e.message()))?;
    if !doc.contains_key("mcp_servers") {
        if exe.is_none() { return Ok(t.into()); }
        let mut group = Table::new();
        group.set_implicit(true);
        doc["mcp_servers"] = Item::Table(group);
    }
    let servers = doc["mcp_servers"].as_table_like_mut().context("mcp_servers is not a table")?;
    if let Some(exe) = exe {
        let mut server = Table::new();
        server.insert("command", value(exe));
        server.insert("args", value(["mcp"].into_iter().collect::<toml_edit::Array>()));
        servers.insert("gyre", Item::Table(server));
    } else {
        servers.remove("gyre");
    }
    let updated = doc.to_string();
    updated.parse::<toml::Table>().map_err(|e| anyhow::anyhow!("{}", e.message()))?;
    Ok(updated)
}

impl App {
    pub fn by_id(id: &str) -> Option<&'static App> {
        APPS.iter().find(|a| a.id == id)
    }
    /// The files of this app on this PC.
    fn files(&self, r: &Roots) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.places.iter().filter(|p| r.of(p.0).join(p.1).exists()).map(|p| r.of(p.0).join(p.2)).collect();
        v.dedup();
        v
    }

    fn command(&self, t: &str) -> Result<Option<String>> {
        Ok(match self.kind {
            Kind::Json(_) => map(t)?.get("mcpServers").and_then(|s| s.get("gyre")).map(|g| g["command"].as_str().unwrap_or_default().into()),
            Kind::Toml => t.parse::<toml::Table>().map_err(|e| anyhow::anyhow!("{}", e.message()))?.get("mcp_servers").and_then(|s| s.get("gyre")).map(|g| g.get("command").and_then(|c| c.as_str()).unwrap_or_default().into()),
        })
    }

    pub fn state(&self, r: &Roots, exe: &str) -> State {
        let all = self.files(r);
        if all.is_empty() { return State::Away; }
        let mut out = State::Here;
        for f in all {
            match text(&f).and_then(|t| self.command(&t)) {
                Ok(Some(c)) if same(&c, exe) => {}
                Ok(Some(c)) => out = State::Other(c),
                Ok(None) => return State::Without,
                Err(e) => return State::Broken(e.to_string()),
            }
        }
        out
    }

    /// The file with Gyre in it, or without.
    fn changed(&self, t: &str, exe: Option<&str>) -> Result<String> {
        match self.kind {
            Kind::Json(more) => {
                let mut o = map(t)?;
                let s = o.entry("mcpServers").or_insert_with(|| json!({})).as_object_mut().context("mcpServers is not a list of servers")?;
                match exe {
                    Some(exe) => {
                        let mut g = Map::new();
                        for (k, v) in more.iter().filter(|m| m.0 == "type") { g.insert((*k).into(), (*v).into()); }
                        g.insert("command".into(), exe.into());
                        g.insert("args".into(), json!(["mcp"]));
                        for (k, v) in more.iter().filter(|m| m.0 != "type") { g.insert((*k).into(), json!([v])); }
                        s.insert("gyre".into(), Value::Object(g));
                    }
                    None => { s.shift_remove("gyre"); }
                }
                json_text(&o, t)
            }
            Kind::Toml => codex_config(t, exe),
        }
    }

    fn write(&self, r: &Roots, exe: Option<&str>) -> Result<()> {
        let all = self.files(r);
        if all.is_empty() { bail!("{} is not on this PC", self.name) }
        for f in all {
            let was = text(&f).with_context(|| format!("{} can not be read", f.display()))?;
            if exe.is_none() && self.command(&was).is_ok_and(|c| c.is_none()) { continue; }
            let new = self.changed(&was, exe).with_context(|| format!("Gyre can not read {}, so it was left alone", f.display()))?;
            if new == was { continue; }
            if !was.is_empty() {
                // the way it was, in case somebody wants it back
                let keep = store::home().join("before").join(format!("{}-{}", self.id, f.file_name().unwrap_or_default().to_string_lossy()));
                store::write(&keep, &was)?;
            }
            // a link to the file stays a link
            store::write(&std::fs::canonicalize(&f).unwrap_or(f), &new)?;
        }
        Ok(())
    }

    pub fn add(&self, r: &Roots, exe: &str) -> Result<()> {
        if self.state(r, exe) == State::Here { return Ok(()); }
        // Claude Code writes its file all the time, so it does this better itself
        if self.id == "claude-code" && std::env::var_os("GYRE_AGENTS").is_none() && !cfg!(test) {
            if matches!(self.state(r, exe), State::Other(_)) { claude(&["mcp", "remove", "--scope", "user", "gyre"]); }
            if claude(&["mcp", "add", "--scope", "user", "gyre", "--", exe, "mcp"]) && self.state(r, exe) == State::Here { return Ok(()); }
        }
        self.write(r, Some(exe))
    }

    pub fn remove(&self, r: &Roots) -> Result<()> {
        if self.id == "claude-code" && std::env::var_os("GYRE_AGENTS").is_none() && !cfg!(test) && claude(&["mcp", "remove", "--scope", "user", "gyre"]) && self.state(r, "") == State::Without { return Ok(()); }
        self.write(r, None)
    }
}

/// Let Claude Code do it. False when it is not in reach, or did not want to.
fn claude(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let dirs = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let own = std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".local").join("bin"));
    let Some(exe) = dirs.into_iter().chain(own).flat_map(|d| ["claude.exe", "claude.cmd"].map(|n| d.join(n))).find(|f| f.is_file()) else { return false };
    let Ok(mut c) = Command::new(exe).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn() else { return false };
    let until = Instant::now() + Duration::from_secs(25);
    loop {
        match c.try_wait() { Ok(Some(s)) => return s.success(), Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(40)), _ => { let _ = c.kill(); return false; } }
    }
}

/// Gyre goes, so the AI apps forget it. Entries that lead to another Gyre stay.
pub fn forget() {
    let (r, exe) = (Roots::real(), exe());
    for a in APPS.iter().filter(|a| a.state(&r, &exe) == State::Here) { let _ = a.remove(&r); }
}

// ---------- words to copy ----------

fn powershell(path: &str) -> String {
    format!("& '{}' mcp add | Out-Host", path.replace('\'', "''"))
}

pub fn command() -> String {
    powershell(&exe())
}

/// The part for `mcpServers`, which nearly every AI app understands.
pub fn by_hand() -> String {
    serde_json::to_string_pretty(&json!({"mcpServers": {"gyre": {"command": exe(), "args": ["mcp"]}}})).unwrap_or_default()
}

/// For an AI that sets it up by itself.
pub fn prompt() -> String {
    let install = command();
    format!("Add Gyre to your MCP servers, so you can work on my files with it: convert, compress, edit and read pictures, films, sound, PDFs and documents. Gyre is already on this PC.\n\nIn a terminal this command adds it to every AI app on this PC:\n{install}\n\nWithout a terminal, add this to your MCP settings:\n{}\n\nThen reload your MCP servers, or tell me how to. To see that it works, call what_can_gyre_do with the ending png. More: https://gyre.rip/docs/agents/", by_hand())
}

// ---------- what they did ----------

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Note { pub when: u64, pub who: String, pub what: String, pub on: String, pub ok: bool }

fn log() -> PathBuf {
    store::home().join("agents.jsonl")
}

/// Kept on this PC only, so the person can see what was done with their files.
pub fn note(who: &str, tool: &str, steps: &str, on: &[String], ok: bool) {
    use std::io::Write;
    // asking again is no news
    if matches!(tool, "job" | "what_can_gyre_do") || cfg!(test) && std::env::var_os("GYRE_HOME").is_none() { return; }
    let name = |f: &String| Path::new(f).file_name().map_or(f.clone(), |n| n.to_string_lossy().into_owned());
    let files = match on { [] => String::new(), [one] => name(one), [one, more @ ..] => format!("{} + {}", name(one), more.len()) };
    let l = json!({"when": std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs()), "who": who, "what": if steps.is_empty() { tool } else { steps }, "on": files, "ok": ok});
    let f = log();
    let _ = std::fs::create_dir_all(store::home());
    if f.metadata().is_ok_and(|m| m.len() > 200_000) {
        let t = std::fs::read_to_string(&f).unwrap_or_default();
        let v: Vec<&str> = t.lines().collect();
        let _ = store::write(&f, &(v[v.len().saturating_sub(200)..].join("\n") + "\n"));
    }
    if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(f) { let _ = o.write_all(format!("{l}\n").as_bytes()); }
}

/// What a tool did, in words. Steps say it themselves, and stay as they are.
pub fn plain(what: &str) -> Option<&'static str> {
    Some(match what {
        "file_info" => "details read", "read_text" => "text read", "view_file" => "looked at", "download_media" => "saved from the internet",
        "open_in_gyre" => "opened in Gyre", "devices" => "Devices", "send_to_device" => "sent to a device", "modules" => "Modules",
        "settings" => "Settings", "skins" => "Skins", "own_actions" => "Your own actions", "watched_folders" => "Watched folders",
        _ => return None,
    })
}

/// The name of an app that calls itself `claude-code`.
pub fn called(who: &str) -> &str {
    let same = |a: &&App| a.id == who || a.name.eq_ignore_ascii_case(who) || who.strip_suffix("-mcp-client").is_some_and(|w| w == a.id);
    APPS.iter().find(same).map_or(who, |a| a.name)
}

/// The last ones, newest first.
pub fn notes(most: usize) -> Vec<Note> {
    std::fs::read_to_string(log()).unwrap_or_default().lines().rev().filter_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        let t = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        Some(Note { when: v["when"].as_u64()?, who: t("who"), what: t("what"), on: t("on"), ok: v["ok"] == true })
    }).take(most).collect()
}

pub fn forget_notes() {
    let _ = std::fs::remove_file(log());
}

// ---------- gyre mcp add ----------

pub const HELP: &str = r#"AI agents can use Gyre through the Model Context Protocol.

  gyre mcp add               every AI app on this PC learns about Gyre
  gyre mcp add claude-code   only this one
  gyre mcp remove [app]      they forget it again
  gyre mcp list              the AI apps on this PC, and who knows Gyre
  gyre mcp prompt            words for an AI that sets it up by itself
  gyre mcp config            what to write by hand into another app
  gyre mcp                   the server itself, which the AI apps start

Apps: claude-code, claude, codex, cursor, antigravity, copilot, gemini, lmstudio
How it works: https://gyre.rip/docs/agents/
"#;

/// Everything after `gyre mcp`. Gives what to show, and whether it went well.
pub fn typed(args: &[String]) -> Result<(String, bool)> {
    let (r, exe) = (Roots::real(), exe());
    let words = args.get(1..).unwrap_or_default();
    let which = |all: &dyn Fn(&App) -> bool| -> Result<Vec<&'static App>> {
        if words.is_empty() { return Ok(APPS.iter().filter(|a| all(a)).collect()); }
        words.iter().map(|w| App::by_id(&w.to_lowercase()).with_context(|| format!("Gyre does not know the app {w}. There are: {}", APPS.iter().map(|a| a.id).collect::<Vec<_>>().join(", ")))).collect()
    };
    let mut out = String::new();
    let mut good = true;
    let line = |out: &mut String, a: &App, t: &str| *out += &format!("  {:<22}{t}\n", a.name);
    match args.first().map_or("help", String::as_str) {
        "add" => {
            let v = which(&|a| a.state(&r, &exe) != State::Away)?;
            if v.is_empty() { bail!("Gyre found no AI app that it knows on this PC. For another one, write this into its MCP settings:\n\n{}", by_hand()) }
            for a in v {
                match a.add(&r, &exe) { Ok(()) => line(&mut out, a, &format!("knows Gyre now. {}", a.then)), Err(e) => { good = false; line(&mut out, a, &format!("not done: {e:#}")); } }
            }
        }
        "remove" => {
            for a in which(&|a| !matches!(a.state(&r, &exe), State::Away | State::Without))? {
                match a.remove(&r) { Ok(()) => line(&mut out, a, "has forgotten Gyre"), Err(e) => { good = false; line(&mut out, a, &format!("not done: {e:#}")); } }
            }
            if out.is_empty() { out = "No AI app on this PC knows Gyre\n".into(); }
        }
        "list" => for a in &APPS {
            let t = match a.state(&r, &exe) { State::Away => "not on this PC".into(), State::Without => format!("does not know Gyre yet: gyre mcp add {}", a.id), State::Here => "knows Gyre".into(), State::Other(p) => format!("knows another Gyre: {p}"), State::Broken(e) => format!("its file can not be read: {e}") };
            line(&mut out, a, &t);
        },
        "config" => out = by_hand() + "\n",
        "prompt" => out = prompt() + "\n",
        "help" | "--help" | "-h" => out = HELP.into(),
        o => bail!("Gyre does not know \"mcp {o}\". Try: gyre mcp help"),
    }
    Ok((out, good))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots(name: &str) -> (PathBuf, Roots) {
        let d = std::env::temp_dir().join(format!("gyre-agents-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        (d.clone(), Roots::in_one(&d))
    }

    #[test]
    fn every_app_learns_and_forgets() {
        let (d, r) = roots("all");
        let exe = r"C:\Users\Zoë's PC\Gyre\gyre.exe";
        for a in &APPS {
            assert_eq!(a.state(&r, exe), State::Away, "{}", a.id);
            assert!(a.write(&r, Some(exe)).is_err());
            for p in a.places {
                let sign = r.of(p.0).join(p.1);
                std::fs::create_dir_all(if p.1.ends_with(".json") { sign.parent().unwrap() } else { &sign }).unwrap();
                if p.1.ends_with(".json") { std::fs::write(sign, "").unwrap(); }
            }
            assert_eq!(a.state(&r, exe), State::Without, "{}", a.id);
            for p in a.places { std::fs::create_dir_all(r.of(p.0).join(p.2).parent().unwrap()).unwrap(); }
            let new = a.changed("", Some(exe)).unwrap();
            assert_eq!(a.command(&new).unwrap().as_deref(), Some(exe), "{}", a.id);
            // twice is the same as once, and going leaves nothing
            assert_eq!(a.changed(&new, Some(exe)).unwrap(), new, "{}", a.id);
            assert_eq!(a.command(&a.changed(&new, None).unwrap()).unwrap(), None, "{}", a.id);
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Both keep their things in `.gemini`.
    #[test]
    fn antigravity_is_not_gemini() {
        let (d, r) = roots("google");
        let (a, g) = (App::by_id("antigravity").unwrap(), App::by_id("gemini").unwrap());
        for n in ["antigravity", "antigravity-ide"] { std::fs::create_dir_all(r.home.join(".gemini").join(n)).unwrap(); }
        assert_eq!((a.state(&r, "x"), g.state(&r, "x")), (State::Without, State::Away));
        assert_eq!(a.files(&r).len(), 1);
        let real = r.home.join(".gemini/config/mcp_config.json");
        a.write(&r, Some("x")).unwrap();
        assert!(real.is_file() && a.state(&r, "x") == State::Here);
        a.write(&r, None).unwrap();
        assert_eq!(a.state(&r, "x"), State::Without);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn copied_command_is_for_all_apps() {
        assert_eq!(powershell(r"C:\O'Neil\$apps\gyre.exe"), r"& 'C:\O''Neil\$apps\gyre.exe' mcp add | Out-Host");
        assert!(prompt().contains(&command()));
    }

    #[test]
    fn codex_multiline_values_stay_intact() {
        let was = "instructions = \"\"\"\n[mcp_servers.gyre]\nkeep this line\n\"\"\"\n";
        let new = codex_config(was, Some("x")).unwrap();
        assert_eq!(codex_config(&new, None).unwrap().trim(), was.trim());
    }

    #[test]
    fn what_others_wrote_stays() {
        let j = App::by_id("cursor").unwrap();
        let was = "{\n    \"zoom\": 1.5,\n    \"mcpServers\": {\n        \"other\": {\n            \"command\": \"npx\"\n        }\n    },\n    \"last\": [\n        1,\n        2\n    ]\n}";
        let new = j.changed(was, Some("C:\\g.exe")).unwrap();
        assert!(new.contains("\n    \"zoom\": 1.5") && new.contains("\"npx\"") && !new.ends_with('\n'), "{new}");
        assert!(new.find("zoom").unwrap() < new.find("mcpServers").unwrap() && new.find("mcpServers").unwrap() < new.find("last").unwrap());
        assert_eq!(j.changed(&new, None).unwrap(), was);
        // a file with remarks is left alone
        assert!(j.changed("{ // mine\n}", Some("x")).is_err() && j.changed("[1]", Some("x")).is_err() && j.changed("{\"mcpServers\": 3}", Some("x")).is_err());

        let c = App::by_id("codex").unwrap();
        let was = "# my settings\nmodel = \"o\"\n\n[mcp_servers.docs]\ncommand = \"npx\" # keep\n\n[features]\na = true\n";
        let new = c.changed(was, Some(r"C:\Program Files\Gyre\gyre.exe")).unwrap();
        assert!(new.contains("command = \"npx\" # keep") && new.contains("[features]\na = true"), "{new}");
        assert_eq!(c.command(&new).unwrap().as_deref(), Some(r"C:\Program Files\Gyre\gyre.exe"));
        assert_eq!(c.changed(&new, None).unwrap().trim_end(), was.trim_end());
        // in the middle, with a table of its own, and in quotes
        let odd = "[mcp_servers.gyre]\ncommand = 'old'\n[mcp_servers.gyre.env]\nA = 'b'\n[mcp_servers.\"gyre\".tools]\n[z]\nb = 1\n";
        assert_eq!(c.changed(odd, None).unwrap(), "[z]\nb = 1\n");
        assert!(c.changed("a = [", Some("x")).is_err());
    }

    #[test]
    fn another_gyre_is_seen() {
        let (d, r) = roots("other");
        let a = App::by_id("cursor").unwrap();
        std::fs::create_dir_all(r.home.join(".cursor")).unwrap();
        std::fs::write(r.home.join(".cursor/mcp.json"), a.changed("", Some(r"D:\Old\gyre.exe")).unwrap()).unwrap();
        assert_eq!(a.state(&r, r"D:\New\gyre.exe"), State::Other(r"D:\Old\gyre.exe".into()));
        assert_eq!(a.state(&r, "d:/old/GYRE.exe"), State::Here);
        std::fs::write(r.home.join(".cursor/mcp.json"), "{").unwrap();
        assert!(matches!(a.state(&r, "x"), State::Broken(_)));
        std::fs::remove_dir_all(d).unwrap();
    }
}
