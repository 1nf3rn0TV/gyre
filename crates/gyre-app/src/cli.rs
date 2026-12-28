//! Gyre without a window: `gyre convert *.heic --to jpg`, for scripts and other programs.

use crate::jobs::{self, Finished, Job, Why};
use crate::{desk, rename, shell, store, watch};
use anyhow::{bail, Context, Result};
use gyre_tools::helper::{self, Helper};
use gyre_tools::kind::{ext_of, kind_of, native, show, usual};
use gyre_tools::menu::{self, Page};
use gyre_tools::recipe::{quote, Step};
use gyre_tools::{names, prefs, rare, run, safe};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Console::*;

const HELP: &str = r#"Gyre works on files from the command line too.

  gyre convert <files> --to jpg          change the format
  gyre do "<steps>" <files>              any steps of the wheel, one after the other
  gyre list <file>                       every slice for this file, with its steps
  gyre steps <file or ending>            steps with numbers of your own, such as crop and trim
  gyre formats <file or ending>          every format it can become
  gyre watch <folder> --do "<steps>"     work on every file that arrives there
  gyre modules                           what is on this PC
  gyre modules add <name>                fetch one, such as ffmpeg or upscale
  gyre modules save <folder> [names]     put modules in a folder for PCs without the internet
  gyre modules remove <name>
  gyre wheel <files>                     open the wheel for these files
  gyre download <link> [1080] [mp4]      save a film, or its sound with mp3
  gyre play <link or file>               a film in a window on top of everything
  gyre devices                           the devices linked with this PC
  gyre send <device> <files or words>    straight to that device
  gyre phone [files]                     a code for the camera of your phone
  gyre mcp add                           AI agents on this PC can use Gyre
  gyre --version

Files can be written as *.png, and a folder stands for the files in it.

  --out <folder>       where results go. Without it they land next to the file
  --replace            results take the place of the files, which go to the bin
  --name <pattern>     how results are called, such as "{name} web" or "photo {n}"
  --password <word>    for PDFs and archives that are locked
  --deep               folders with everything inside them
  --set <name>=<value> a setting for this time, such as jpg.quality=95
  --json               one line of JSON for every file
  --quiet              only say what went wrong

With watch you can also use

  --only <names>       just these files, such as "heic, scan_*"
  --move               each file goes to a folder named Originals when it is done

Examples

  gyre convert photos\*.heic --to jpg --out D:\Web
  gyre do "resize 1920 max | strip | to webp 82" holiday.jpg
  gyre do "compress 10mb" film.mp4
  gyre do "pdf a4" scans\*.jpg

How to write steps: https://gyre.rip/docs/recipes/
"#;

pub fn knows(word: &str) -> bool {
    matches!(word, "convert" | "do" | "list" | "steps" | "formats" | "watch" | "modules" | "wheel" | "play" | "download" | "devices" | "send" | "phone" | "mcp" | "help" | "--help" | "-h" | "/?" | "--version" | "version")
}

/// Gyre has no console of its own. Write into the one it was started from.
fn console() {
    unsafe {
        let has = |k| GetStdHandle(k).is_ok_and(|h| !h.is_invalid() && !h.0.is_null() && GetFileType(h) != FILE_TYPE_UNKNOWN);
        let (out, err) = (has(STD_OUTPUT_HANDLE), has(STD_ERROR_HANDLE));
        if out && err { return; }
        if AttachConsole(ATTACH_PARENT_PROCESS).is_err() { return; }
        for (k, there) in [(STD_OUTPUT_HANDLE, out), (STD_ERROR_HANDLE, err)] {
            // what was sent into a file or to another program stays there
            if there { continue; }
            if let Ok(h) = CreateFileW(w!("CONOUT$"), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None) { let _ = SetStdHandle(k, h); }
        }
    }
}

/// Is there somebody at the other end of both?
fn piped() -> bool {
    unsafe { [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE].into_iter().all(|k| GetStdHandle(k).is_ok_and(|h| !h.is_invalid() && !h.0.is_null() && GetFileType(h) != FILE_TYPE_UNKNOWN)) }
}

/// A line for whoever reads it. A closed pipe is no reason to stop.
fn line(t: &str) {
    let _ = writeln!(std::io::stdout(), "{t}");
}

#[derive(Default, Debug, PartialEq)]
struct Wish {
    files: Vec<String>,
    to: Option<String>,
    steps: Option<String>,
    out: Option<PathBuf>,
    replace: bool,
    password: String,
    deep: bool,
    /// Originals go to a folder of their own.
    mv: bool,
    only: String,
    name: String,
    json: bool,
    quiet: bool,
    set: Vec<(String, String)>,
}

fn read(args: &[String]) -> Result<Wish> {
    let mut w = Wish::default();
    let mut it = args.iter();
    let mut plain = false;
    while let Some(a) = it.next() {
        if plain || !a.starts_with("--") || a.len() == 2 {
            if a == "--" && !plain { plain = true } else { w.files.push(a.clone()) }
            continue;
        }
        let (k, own) = a[2..].split_once('=').map_or((&a[2..], None), |(k, v)| (k, Some(v.to_string())));
        let mut value = || own.clone().or_else(|| it.next().cloned()).with_context(|| format!("--{k} needs something after it"));
        match k {
            "to" => w.to = Some(value()?.trim_start_matches('.').to_lowercase()),
            "do" => w.steps = Some(value()?),
            "out" => w.out = Some(PathBuf::from(value()?)),
            "password" => w.password = value()?,
            "set" => {
                let v = value()?;
                let (k, v) = v.split_once('=').context("--set is written as --set jpg.quality=95")?;
                prefs::opt(k).with_context(|| format!("There is no setting {k}"))?;
                w.set.push((k.into(), v.into()));
            }
            "replace" => w.replace = true,
            "move" => w.mv = true,
            "only" => w.only = value()?,
            "name" => w.name = value()?,
            "deep" => w.deep = true,
            "json" => w.json = true,
            "quiet" => w.quiet = true,
            o => bail!("Gyre does not know --{o}. Try: gyre help"),
        }
    }
    Ok(w)
}

/// `a*b?.png` against a name, letters large or small.
pub fn like(name: &str, pattern: &str) -> bool {
    let (n, p): (Vec<char>, Vec<char>) = (name.to_lowercase().chars().collect(), pattern.to_lowercase().chars().collect());
    let (mut i, mut j, mut star) = (0, 0, None);
    while i < n.len() {
        if j < p.len() && p[j] == '*' {
            star = Some((j, i));
            j += 1;
        } else if j < p.len() && (p[j] == '?' || p[j] == n[i]) {
            i += 1;
            j += 1;
        } else if let Some((sj, si)) = star {
            star = Some((sj, si + 1));
            (i, j) = (si + 1, sj + 1);
        } else {
            return false;
        }
    }
    p[j..].iter().all(|c| *c == '*')
}

fn inside(d: &Path, deep: bool, out: &mut Vec<PathBuf>) -> Result<()> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).with_context(|| format!("There is no folder {}", d.display()))?.flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        // a link could lead in a circle
        let link = p.symlink_metadata().is_ok_and(|m| m.is_symlink());
        if p.is_file() { out.push(p) } else if deep && !link { inside(&p, deep, out)? }
    }
    Ok(())
}

/// The files that were meant. Folders stay folders when `folders`.
pub fn files(names: &[String], deep: bool, folders: bool) -> Result<Vec<PathBuf>> {
    let mut out = vec![];
    for n in names {
        let p = std::path::absolute(n.trim_end_matches('"'))?;
        let last = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if last.contains(['*', '?']) {
            let before = out.len();
            let mut all = vec![];
            inside(p.parent().context("no folder")?, deep, &mut all)?;
            out.extend(all.into_iter().filter(|f| like(&f.file_name().unwrap_or_default().to_string_lossy(), &last)));
            if out.len() == before { bail!("No file is called {n}") }
        } else if p.is_dir() && !folders {
            inside(&p, deep, &mut out)?;
        } else if p.exists() {
            out.push(p);
        } else {
            bail!("There is no file {n}");
        }
    }
    if out.is_empty() { bail!("Say which files. Try: gyre help") }
    Ok(out)
}

/// Follow this work until it ends, with its progress when somebody looks.
fn follow(job: &Arc<Job>, name: &str, quiet: bool) -> Result<Finished, Why> {
    let shows = !quiet && std::io::stderr().is_terminal();
    let (mut last, mut said) = (-1, String::new());
    loop {
        let (f, end, now) = job.look(|s| ((s.fraction * 100.0) as i32, s.end.clone(), s.now.clone()));
        if let Some(e) = end {
            if shows { eprint!("\r{:79}\r", ""); }
            return e;
        }
        let words = now.map_or(name.to_string(), |n| format!("{}: {}", n.1, n.0));
        if shows && (f != last || words != said) {
            let short: String = words.chars().take(72).collect();
            eprint!("\r{short:72} {f:3} %");
            (last, said) = (f, words);
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

/// The few steps of the app that need no window.
pub fn own(s: &Step, files: Vec<PathBuf>) -> Result<Arc<Job>> {
    let name = jobs::title(&files);
    let arg = s.arg(0).to_string();
    Ok(match s.verb.as_str() {
        "rename" => {
            let p = rename::read(s).context("Say how, such as rename \"{n:3} {name}\"")?;
            jobs::quick(&name, "", files, move |j| rename::go(&j.files, &names::plan(&j.files, &p)))
        }
        "copy-hash" => jobs::quick(&name, "", files, move |j| {
            let mut all = vec![];
            for f in &j.files { all.push(format!("{}  {}", safe::sum(f, &arg, j.cx(&|f| j.at(f)))?, f.display())); }
            j.change(|s| s.words = all.join("\r\n"));
            Ok(Finished::default())
        }),
        "unblock" => jobs::quick(&name, "", files, |j| safe::unblock(&j.files, j.cx(&|_| {})).map(|_| Finished::default())),
        "install" => jobs::quick(&name, "", files, |j| desk::install_fonts(&j.files).map(|_| Finished::default())),
        o => bail!("\"{o}\" needs the wheel. Try: gyre wheel <files>"),
    })
}

fn tell(w: &Wish, from: &str, end: &Result<Finished, Why>) -> bool {
    if w.json {
        let made: Vec<String> = end.as_ref().map(|d| d.files.iter().map(|f| f.display().to_string()).collect()).unwrap_or_default();
        line(&serde_json::json!({ "file": from, "made": made, "error": end.as_ref().err().map(Why::words) }).to_string());
        return end.is_ok();
    }
    match end {
        Ok(d) if !w.quiet => for f in &d.files { line(&format!("{}", f.display())); },
        Ok(_) => {}
        Err(Why::Missing(h)) => eprintln!("{from}: this needs a module. Fetch it with: gyre modules add {}", h.iter().map(|h| h.id()).collect::<Vec<_>>().join(" ")),
        Err(e) => eprintln!("{from}: {}", e.words()),
    }
    end.is_ok()
}

/// Work through the files. True when everything went well.
fn go(w: &Wish, steps: &str, all: Vec<PathBuf>) -> Result<bool> {
    let mut r = menu::check(steps)?;
    if !w.name.trim().is_empty() && !menu::is_app(steps.trim_start()) { r.0.push(Step { verb: "called".into(), args: vec![w.name.trim().into()] }); }
    if let Some(a) = r.asks().first() { bail!("Write the answer in place of {a}") }
    if w.out.is_some() && w.replace { bail!("--out and --replace do not go together") }
    if let Some(d) = &w.out { std::fs::create_dir_all(d).with_context(|| format!("Gyre cannot make {}", d.display()))?; }
    let out = w.out.as_ref().map(std::path::absolute).transpose()?;
    let together = r.0.iter().any(|s| run::is_group(&s.verb)) || r.0[0].verb == "rename";
    let parts: Vec<Vec<PathBuf>> = if together { vec![all] } else { all.into_iter().map(|f| vec![f]).collect() };
    let mut good = true;
    for f in parts {
        let from = if let [one] = &f[..] { one.display().to_string() } else { format!("{} files", f.len()) };
        let name = jobs::title(&f);
        let job = if menu::is_app(steps.trim_start()) {
            if r.0.len() > 1 { bail!("\"{}\" stands alone here", r.0[0].verb) }
            own(&r.0[0], f)?
        } else {
            if let Some(s) = r.0.iter().find(|s| menu::is_app(&s.verb)) { bail!("\"{}\" needs the wheel", s.verb) }
            jobs::start_as(r.clone(), f, &w.password, out.as_deref(), w.replace)
        };
        let end = follow(&job, &name, w.quiet || w.json);
        words(&job);
        good &= tell(w, &from, &end);
    }
    Ok(good)
}

/// What was read goes to whoever asked, instead of to the clipboard.
fn words(job: &Job) {
    let t = job.look(|s| s.words.clone());
    if !t.is_empty() { line(&t); }
}

/// The files, or a made-up one when there is only an ending: gyre list png
fn sample_or(w: &Wish) -> Result<Vec<PathBuf>> {
    files(&w.files, false, true).or_else(|e| match &w.files[..] { [one] if !one.contains(['\\', '/', '.', '*']) => Ok(vec![menu::sample(one)]), _ => Err(e) })
}

fn list(w: &Wish) -> Result<()> {
    let f = sample_or(w)?;
    for p in [Page::Convert, Page::Tools, Page::Actions, Page::Mine] {
        let v = menu::wheel(p, &f);
        if v.is_empty() { continue; }
        if !w.json { line(&format!("\n{}", match p { Page::Convert => "Convert", Page::Tools => "Tools", Page::Actions => "Actions", Page::Mine => "Your own" })); }
        for (deep, s) in v.iter().flat_map(|s| std::iter::once((false, s)).chain(s.subs.iter().map(|x| (true, x)))) {
            if w.json { line(&serde_json::json!({ "wheel": p.key(), "name": s.label, "steps": s.recipe }).to_string()); } else { line(&format!("  {:26}{}", format!("{}{}", if deep { "    " } else { "" }, s.label), s.recipe)); }
        }
    }
    Ok(())
}

fn formats(w: &Wish) -> Result<()> {
    let one = w.files.first().context("Say which file, or an ending such as heic")?;
    let ext = if one.contains('.') { ext_of(Path::new(one)) } else { one.to_lowercase() };
    let f = menu::sample(&ext);
    let v = menu::common(std::slice::from_ref(&f));
    if v.is_empty() { bail!("Gyre does not turn {} files into anything else", ext.to_uppercase()) }
    for t in v {
        let now = native(kind_of(&f), &ext, t) || rare::ready(&ext, t);
        if w.json { line(&serde_json::json!({ "format": t, "ready": now }).to_string()); } else { line(&format!("  {:8} {}{}", t, show(t), if now { "" } else { "  (with a free module)" })); }
    }
    Ok(())
}

fn modules(args: &[String]) -> Result<bool> {
    let which = |n: &String| Helper::by_id(n).with_context(|| format!("There is no module {n}. See them all with: gyre modules"));
    match args.first().map(String::as_str) {
        None | Some("list") => {
            for h in Helper::offered() {
                let i = h.info();
                line(&format!("  {:14}{:12}{}", h.id(), if helper::is_ready(h) { "ready".into() } else { format!("{} MB", h.left()) }, i.does));
            }
            Ok(true)
        }
        Some("add") => {
            let mut good = true;
            if args.len() < 2 { bail!("Say which one: gyre modules add ffmpeg") }
            for h in args[1..].iter().map(which).collect::<Result<Vec<_>>>()? {
                let end = follow(&jobs::fetch(h, None), h.id(), false);
                match end { Ok(_) => line(&format!("{} is ready", h.id())), Err(e) => { eprintln!("{}: {}", h.id(), e.words()); good = false; } }
            }
            Ok(good)
        }
        Some("save") => {
            let to = std::path::absolute(args.get(1).context("Say where: gyre modules save D:\\modules ffmpeg")?)?;
            // the ones that were named, or all that Gyre has fetched here
            let which = if args.len() > 2 { args[2..].iter().map(which).collect::<Result<Vec<_>>>()? } else { Helper::offered().into_iter().filter(|h| helper::is_ready(*h) && helper::fetched(*h)).collect() };
            if which.is_empty() { bail!("There is nothing to save yet. Say which ones: gyre modules save D:\\modules ffmpeg upscale") }
            let mut good = true;
            for h in which {
                if !helper::is_ready(h) { follow(&jobs::fetch(h, None), h.id(), false).map_err(|e| anyhow::anyhow!("{}: {}", h.id(), e.words()))?; }
                match helper::save(h, &to, gyre_tools::Cx { say: &|_| {}, cancel: &Default::default() }) { Ok(()) => line(&format!("{} is saved", h.id())), Err(e) => { eprintln!("{}: {}", h.id(), jobs::plain(&e)); good = false; } }
            }
            Ok(good)
        }
        Some("remove") => {
            for h in args[1..].iter().map(which).collect::<Result<Vec<_>>>()? {
                helper::remove(h)?;
                line(&format!("{} is gone", h.id()));
            }
            Ok(true)
        }
        Some(o) => bail!("Gyre does not know \"modules {o}\". Try: gyre modules add ffmpeg"),
    }
}

fn keep_watch(w: &Wish) -> Result<()> {
    let folder = std::path::absolute(w.files.first().context("Say which folder")?)?;
    if !folder.is_dir() { bail!("There is no folder {}", folder.display()) }
    if w.replace && (w.mv || w.out.is_some()) { bail!("--replace does not go together with --move or --out") }
    let recipe = match (&w.steps, &w.to) { (Some(s), _) => s.clone(), (_, Some(t)) => format!("to {}", quote(t)), _ => bail!("Say what to do: --do \"to jpg\"") };
    watch::steps(&recipe)?;
    let then = if w.replace { watch::Then::Replace } else if w.mv { watch::Then::Move } else { watch::Then::Keep };
    let out = w.out.as_ref().map(std::path::absolute).transpose()?.unwrap_or_default();
    watch::set(vec![watch::Rule { folder: folder.clone(), name: "watch".into(), recipe, on: true, then, deep: w.deep, only: w.only.clone(), out, called: w.name.clone(), ..Default::default() }]);
    if !w.quiet && !w.json { eprintln!("Watching {}. Stop with Ctrl + C.", folder.display()); }
    let (json, quiet) = (w.json, w.quiet);
    watch::keep(&w.password, move |job| {
        std::thread::spawn(move || {
            let end = follow(&job, &job.title, true);
            words(&job);
            let from = if let [one] = &job.files[..] { one.display().to_string() } else { job.title.clone() };
            tell(&Wish { json, quiet, ..Default::default() }, &from, &end);
            for (f, e) in job.look(|s| s.failed.clone()) { eprintln!("{}: {e}", f.display()); }
        });
    }, || true);
    Ok(())
}

/// Everything a person can type. Gives the number that says how it went.
pub fn main(args: &[String]) -> i32 {
    // the AI app that started this talks through the pipes
    if args == ["mcp"] && !std::io::stdin().is_terminal() && piped() { return crate::mcp::serve(); }
    console();
    let _com = shell::Com::new();
    store::Settings::load();
    jobs::PRINT.store(true, std::sync::atomic::Ordering::Relaxed);
    // a script wants no sounds, no questions and no windows
    for (k, v) in [("app.sounds", "no"), ("save.copy", "no"), ("save.show", "no")] { prefs::set(k, v); }
    if prefs::get("save.where") == "ask" { prefs::set("save.where", "beside"); }
    let r = (|| -> Result<bool> {
        let word = args.first().map(String::as_str).unwrap_or("help");
        gyre_tools::policy::allow(word)?;
        if word == "modules" { return modules(&args[1..]); }
        if word == "mcp" {
            let (t, good) = crate::agents::typed(&args[1..])?;
            line(t.trim_end());
            return Ok(good);
        }
        let mut w = read(&args[1..])?;
        for (k, v) in &w.set { prefs::set(k, v); }
        match word {
            "convert" => {
                let to = w.to.clone().context("Say the format: --to jpg")?;
                let all = files(&w.files, w.deep, false)?;
                // from a folder, take what can become it; a file that was named has to work
                let named = |f: &PathBuf| w.files.iter().any(|n| std::path::absolute(n).is_ok_and(|p| p == *f));
                let some: Vec<PathBuf> = all.into_iter().filter(|f| named(f) || (usual(&ext_of(f)) != usual(&to) && menu::common(std::slice::from_ref(f)).iter().any(|t| usual(t) == usual(&to)))).collect();
                if some.is_empty() { bail!("None of these files can become {}", to.to_uppercase()) }
                go(&w, &format!("to {}", quote(&to)), some)
            }
            "do" => {
                let steps = match w.steps.take() { Some(s) => s, None if w.files.is_empty() => bail!("Say what to do: gyre do \"resize 50%\" photo.jpg"), None => w.files.remove(0) };
                let r = menu::check(&steps)?;
                let all = files(&w.files, w.deep, matches!(r.first(), "zip" | "pack" | "tidy" | "rename" | "to"))?;
                go(&w, &steps, all)
            }
            "list" => list(&w).map(|_| true),
            "steps" => {
                for (s, says) in menu::steps(&sample_or(&w)?) { line(&if w.json { serde_json::json!({ "steps": s, "says": says }).to_string() } else { format!("\n  {s}\n      {says}") }); }
                Ok(true)
            }
            "formats" => formats(&w).map(|_| true),
            "watch" => keep_watch(&w).map(|_| true),
            "wheel" => {
                let f = files(&w.files, false, true)?;
                std::process::Command::new(std::env::current_exe()?).arg("--open").args(f).spawn()?;
                Ok(true)
            }
            "play" => {
                let what = w.files.first().context("Say what to play: gyre play https://…")?;
                let what = if gyre_tools::link::is_link(what) { what.clone() } else { std::path::absolute(what)?.display().to_string() };
                if !gyre_tools::link::is_link(&what) && !Path::new(&what).exists() { bail!("{what} is not there"); }
                std::process::Command::new(std::env::current_exe()?).arg("--go").arg(format!("play {what}")).spawn()?;
                Ok(true)
            }
            "download" => download(&w),
            "devices" => {
                let all = gyre_devices::linked(&store::home());
                for (c, mine) in &all { if w.json { line(&serde_json::json!({"name": c.name, "kind": c.kind, "mine": mine}).to_string()) } else { line(&format!("{:<30} {}", c.name, if *mine { "mine" } else { "a friend" })) } }
                if all.is_empty() { line("No device is linked yet. Open Gyre and go to Devices") }
                Ok(true)
            }
            "send" => {
                if w.files.len() < 2 { bail!("Say where to and what: gyre send Laptop film.mp4") }
                let name = w.files.remove(0);
                let id = crate::devices::find(&name).with_context(|| format!("No device is called {name}. See them with: gyre devices"))?;
                let exe = std::env::current_exe()?;
                // one thing that is no file is a message
                let words = w.files.len() == 1 && !Path::new(&w.files[0]).exists() && !w.files[0].contains(['*', '\\', '?']);
                if words {
                    std::process::Command::new(exe).arg("--go").arg(format!("tell {id}\n{}", w.files[0])).spawn()?;
                } else {
                    // a folder goes as it is
                    let f = files(&w.files, false, true)?;
                    std::process::Command::new(exe).arg("--do").arg(format!("send {id}")).args(f).spawn()?;
                }
                Ok(true)
            }
            "phone" => {
                let exe = std::env::current_exe()?;
                if w.files.is_empty() { std::process::Command::new(exe).arg("--go").arg("phone").spawn()?; } else { std::process::Command::new(exe).arg("--do").arg("phone").args(files(&w.files, false, true)?).spawn()?; }
                Ok(true)
            }
            "--version" | "version" => { line(&format!("Gyre {}", crate::update::HERE)); Ok(true) }
            _ => { line(HELP); Ok(true) }
        }
    })();
    match r {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(e) => { eprintln!("{}", jobs::plain(&e)); 2 }
    }
}

/// `gyre download https://… 720 mp4 --out D:\Films`
fn download(w: &Wish) -> Result<bool> {
    let (urls, words): (Vec<String>, Vec<String>) = w.files.iter().cloned().partition(|t| gyre_tools::link::is_link(t));
    if urls.is_empty() { bail!("Say which link: gyre download https://… 1080") }
    let want = gyre_tools::load::Want::read(&words);
    if let Some(o) = words.iter().find(|o| !gyre_tools::load::knows(o)) { bail!("Gyre does not know \"{o}\". Say a height such as 1080, or mp4, mkv, webm, mp3, m4a, opus, flac, wav, mute") }
    let to = std::path::absolute(w.out.clone().unwrap_or_else(|| PathBuf::from(".")))?;
    let mut good = true;
    for (i, url) in urls.iter().enumerate() {
        let (u, want, to) = (url.clone(), want.clone(), to.clone());
        let job = jobs::quick(url, "", vec![], move |j| {
            let at = to.join(format!(".gyre-{}-{i}", std::process::id()));
            let opts = gyre_tools::load::args(&want);
            let r = gyre_tools::load::save(&u, &want, &opts, &at, &to, &j.cancel, &mut |n| {
                if let Some(a) = n.at { j.at(a); }
                j.tell(if n.title.is_empty() { &u } else { &n.title }, &n.says);
            });
            if r.is_err() { let _ = std::fs::remove_dir_all(&at); }
            Ok(Finished { files: r?, ..Default::default() })
        });
        good &= tell(w, url, &follow(&job, url, w.quiet || w.json));
    }
    Ok(good)
}

// ---------- "gyre" in every console ----------

const PLACE: &str = "Environment";

fn dir() -> PathBuf {
    store::home().join("cli")
}

/// The list of folders with this one in it, or without it. Everything else stays as it was, letter by letter.
fn list_with(old: &str, dir: &str, on: bool) -> String {
    let same = |p: &str| p.trim().trim_end_matches('\\').eq_ignore_ascii_case(dir.trim_end_matches('\\'));
    let has = old.split(';').any(same);
    match (on, has) {
        (true, false) if old.is_empty() => dir.into(),
        (true, false) => format!("{}{}{dir}", old, if old.ends_with(';') { "" } else { ";" }),
        (false, true) => old.split(';').filter(|p| !same(p)).collect::<Vec<_>>().join(";"),
        _ => old.into(),
    }
}

pub fn everywhere() -> bool {
    let d = dir().display().to_string();
    dir().join("gyre.cmd").exists() && shell::reg_raw(PLACE, "Path").ok().flatten().is_some_and(|(v, _)| list_with(&v, &d, true) == v)
}

/// For the workshop: `gyre --slice slice.json` reads a slice somebody sent and answers with it, or with what is wrong.
pub fn slice(args: &[String]) -> Result<()> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(args.first().context("which slice?")?)?)?;
    let t = |k: &str| v[k].as_str().unwrap_or_default();
    let s = gyre_tools::menu::Shared::new(t("name"), t("says"), t("steps"), t("kinds"), "")?;
    if gyre_tools::menu::PRESETS.iter().any(|p| p.0.eq_ignore_ascii_case(&s.label)) { bail!("{} is the name of a slice that comes with Gyre", s.label) }
    println!("{}", serde_json::json!({"id": gyre_skin::slug(&s.label), "name": s.label, "says": s.says, "steps": s.recipe, "kinds": s.kinds}));
    Ok(())
}

pub fn set_everywhere(on: bool) -> Result<()> {
    set_everywhere_of(&std::env::current_exe()?.display().to_string(), on)
}

/// The exe the small file starts, when it is there.
pub fn everywhere_exe() -> Option<String> {
    Some(std::fs::read_to_string(dir().join("gyre.cmd")).ok()?.trim_start_matches('@').to_string())
}

/// The console waits for this small file; it would not wait for a program with windows.
pub fn set_everywhere_of(exe: &str, on: bool) -> Result<()> {
    let d = dir();
    if on {
        // a % in a folder name means something to the console
        store::write(&d.join("gyre.cmd"), &format!("@\"{}\" %*\r\n", exe.replace('%', "%%")))?;
    }
    let old = shell::reg_raw(PLACE, "Path")?;
    let (list, kind) = old.clone().unwrap_or((String::new(), true));
    let new = list_with(&list, &d.display().to_string(), on);
    if new != list { shell::reg_set_raw(PLACE, "Path", &new, kind)?; shell::environment_changed(); }
    if !on { let _ = std::fs::remove_dir_all(&d); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(t: &str) -> Vec<String> {
        t.split('|').map(String::from).collect()
    }

    #[test]
    fn wishes_are_read() {
        let w = read(&a("a.png|--to|.JPG|--out=C:\\x|b c.png|--json|--|--odd.png")).unwrap();
        assert_eq!((w.files, w.to.as_deref(), w.out, w.json), (a("a.png|b c.png|--odd.png"), Some("jpg"), Some("C:\\x".into()), true));
        for bad in ["--to", "--wrong", "--set|nothing=1", "--set|jpg.quality"] { assert!(read(&a(bad)).is_err(), "{bad}"); }
    }

    #[test]
    fn names_with_stars() {
        for (n, p, yes) in [("Photo 1.PNG", "*.png", true), ("a.jpeg", "a.jp?g", true), ("abcabd", "*abd", true), ("a.png", "*.jpg", false), ("a", "a*", true), ("", "*", true), ("ab", "a", false)] { assert_eq!(like(n, p), yes, "{n} {p}"); }
    }

    #[test]
    fn the_list_of_folders_keeps_everything_else() {
        let old = r"C:\A;%USERPROFILE%\bin; C:\Odd ;;D:\Z";
        let new = list_with(old, r"C:\Gyre\cli", true);
        assert_eq!(new, format!(r"{old};C:\Gyre\cli"));
        assert_eq!(list_with(&new, r"c:\gyre\CLI\", true), new);
        assert_eq!(list_with(&new, r"C:\Gyre\cli", false), old);
        assert_eq!(list_with(old, r"C:\Gyre\cli", false), old);
        assert_eq!(list_with("", "X", true), "X");
    }

    #[test]
    fn a_value_is_kept_with_its_kind() {
        let key = format!("Software\\Gyre test {}", std::process::id());
        assert_eq!(shell::reg_raw(&key, "Path").unwrap(), None);
        for (v, kind) in [(r"%USERPROFILE%\bin;".repeat(400), true), ("plain".to_string(), false)] {
            shell::reg_set_raw(&key, "Path", &v, kind).unwrap();
            assert_eq!(shell::reg_raw(&key, "Path").unwrap(), Some((v, kind)));
        }
        shell::reg_remove(&key).unwrap();
    }
}
