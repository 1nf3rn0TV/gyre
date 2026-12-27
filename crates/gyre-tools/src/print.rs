//! Making PDF files: through Edge, which every Windows has, and through Office or LibreOffice when they are there.

use crate::kind::ext_of;
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Edge, or another browser that prints the same way.
pub fn browser() -> Option<PathBuf> {
    static IT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    IT.get_or_init(|| {
        let roots = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"].map(|k| std::env::var_os(k).map(PathBuf::from));
        ["Microsoft/Edge/Application/msedge.exe", "Google/Chrome/Application/chrome.exe", "BraveSoftware/Brave-Browser/Application/brave.exe", "Chromium/Application/chrome.exe"]
            .iter().flat_map(|e| roots.iter().flatten().map(move |r| r.join(e))).find(|p| p.is_file())
    }).clone()
}

pub fn link(p: &Path) -> String {
    let t = p.to_string_lossy().replace('\\', "/");
    let mut o = String::from(if t.starts_with("//") { "file:" } else { "file:///" });
    for b in t.bytes() {
        if b.is_ascii_alphanumeric() || b"/:-_.~()".contains(&b) { o.push(b as char) } else { o += &format!("%{b:02X}") }
    }
    o
}

/// Print a page to PDF. `alone` keeps it from asking the internet for anything.
fn run(page: &Path, dst: &Path, alone: bool) -> Result<()> {
    let exe = browser().ok_or_else(|| anyhow!("Making a PDF from text needs Microsoft Edge, Chrome or Brave"))?;
    let t = crate::Temp::new()?;
    let out = t.0.join("a.pdf");
    let mut c = gyre_engines::tools::hidden_command(exe);
    c.args(["--headless=new", "--disable-gpu", "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync", "--disable-background-networking", "--disable-component-update", "--no-pdf-header-footer", "--generate-pdf-document-outline", "--virtual-time-budget=6000"]);
    if alone { c.arg("--host-resolver-rules=MAP * ~NOTFOUND"); }
    c.arg(format!("--user-data-dir={}", t.0.join("u").display())).arg(format!("--print-to-pdf={}", out.display())).arg(link(page));
    let mut child = c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn()?;
    let from = Instant::now();
    // the first process may leave while another one does the work
    let mut size = 0;
    let mut gone = None;
    loop {
        std::thread::sleep(Duration::from_millis(40));
        if gone.is_none() && child.try_wait()?.is_some() { gone = Some(Instant::now()); }
        let n = out.metadata().map_or(0, |m| m.len());
        if n > 0 && n == size && gone.is_some() { break; }
        size = n;
        if gone.is_some_and(|g| g.elapsed() > Duration::from_secs(8)) || from.elapsed() > Duration::from_secs(120) {
            let _ = child.kill();
            bail!("The browser could not print this page");
        }
    }
    std::fs::copy(&out, dst)?;
    Ok(())
}

/// A page Gyre wrote itself.
pub fn html(t: &str, dst: &Path) -> Result<()> {
    let w = crate::Temp::new()?;
    let p = w.0.join("a.html");
    std::fs::write(&p, t)?;
    run(&p, dst, true)
}

/// A page of the user, with the pictures and styles it links to.
pub fn page(src: &Path, dst: &Path) -> Result<()> {
    if ext_of(src) == "svg" {
        let s = String::from_utf8_lossy(&std::fs::read(src)?).into_owned();
        let x = crate::xml::xml(&s);
        let v = x.find("svg");
        let n = |k: &str| v.and_then(|v| v.attr(k)).and_then(|a| a.trim_end_matches(char::is_alphabetic).parse::<f32>().ok());
        let b: Vec<f32> = v.and_then(|v| v.attr("viewBox")).map(|b| b.split([' ', ',']).filter_map(|n| n.parse().ok()).collect()).unwrap_or_default();
        let (w, h) = (n("width").or(b.get(2).copied()).unwrap_or(800.0), n("height").or(b.get(3).copied()).unwrap_or(600.0));
        return html(&format!("<style>@page{{size:{w}px {h}px;margin:0}}body{{margin:0}}img{{display:block;width:{w}px;height:{h}px}}</style><img src=\"data:image/svg+xml;base64,{}\">", crate::doc::base64(s.as_bytes())), dst);
    }
    run(src, dst, false)
}

// ---------- Office ----------

#[derive(Clone, Copy, PartialEq, Debug)]
enum App { Word, Excel, Slides }

fn app_of(ext: &str) -> Option<App> {
    Some(match ext {
        "doc" | "docx" | "docm" | "dot" | "dotx" | "odt" | "rtf" | "wps" => App::Word,
        "xls" | "xlsx" | "xlsm" | "xlsb" | "ods" | "xlt" | "xltx" => App::Excel,
        "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "odp" => App::Slides,
        _ => return None,
    })
}

fn code(app: App, target: &str) -> Option<i32> {
    Some(match (app, target) {
        (App::Word, "pdf") => 17, (App::Word, "docx") => 16, (App::Word, "doc") => 0, (App::Word, "rtf") => 6, (App::Word, "odt") => 23,
        (App::Excel, "pdf") => -1, (App::Excel, "xlsx") => 51, (App::Excel, "xls") => 56, (App::Excel, "ods") => 60, (App::Excel, "xlsb") => 50,
        (App::Slides, "pdf") => 32, (App::Slides, "pptx") => 24, (App::Slides, "ppt") => 1, (App::Slides, "odp") => 35,
        _ => return None,
    })
}

fn has(app: App) -> bool {
    use windows::core::HSTRING;
    let id = match app { App::Word => "Word.Application", App::Excel => "Excel.Application", App::Slides => "PowerPoint.Application" };
    unsafe { windows::Win32::System::Com::CLSIDFromProgID(&HSTRING::from(id)).is_ok() }
}

pub fn libre() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(|k| std::env::var_os(k)).map(|r| PathBuf::from(r).join("LibreOffice/program/soffice.exe")).find(|p| p.is_file())
}

/// Whether Office or LibreOffice should make this one: their own files to PDF, and the old formats, which only they know well.
pub fn office_can(ext: &str, target: &str) -> bool {
    let Some(a) = app_of(ext) else { return false };
    let old = matches!(ext, "doc" | "dot" | "wps" | "xls" | "ppt" | "pps") || matches!(target, "doc" | "xls" | "ppt" | "odp" | "xlsb");
    (target == "pdf" || old) && code(a, target).is_some() && (has(a) || libre().is_some())
}

pub fn office(src: &Path, dst: &Path, target: &str) -> Result<()> {
    let a = app_of(&ext_of(src)).ok_or_else(|| anyhow!("not an Office file"))?;
    let n = code(a, target).ok_or_else(|| anyhow!("not an Office file"))?;
    // work on a copy, so a file that is open or read only does not matter
    let t = crate::Temp::new()?;
    let own = t.0.join(format!("a.{}", ext_of(src)));
    std::fs::copy(src, &own)?;
    let out = t.0.join(format!("b.{target}"));
    if has(a) {
        let (s, o) = (own.clone(), out.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(automate(a, n, &s, &o).map_err(|e| e.to_string())));
        if let Ok(Ok(())) = rx.recv_timeout(Duration::from_secs(150)) {
            std::fs::copy(&out, dst)?;
            return Ok(());
        }
    }
    let exe = libre().ok_or_else(|| anyhow!("Office could not do this"))?;
    let r = gyre_engines::tools::hidden_command(exe).arg(format!("-env:UserInstallation={}", link(&t.0.join("u")))).args(["--headless", "--norestore", "--convert-to", target, "--outdir"]).arg(&t.0).arg(&own).output()?;
    let made = t.0.join(format!("a.{target}"));
    if !r.status.success() || !made.is_file() {
        bail!("LibreOffice could not do this");
    }
    std::fs::copy(&made, dst)?;
    Ok(())
}

mod com {
    use windows::core::{Interface, GUID, HSTRING, PCWSTR, Result, BSTR};
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Variant::VARIANT;

    pub struct Thing(IDispatch);

    impl Thing {
        pub fn new(name: &str) -> Result<Thing> {
            unsafe {
                let id = CLSIDFromProgID(&HSTRING::from(name))?;
                Ok(Thing(CoCreateInstance::<_, IDispatch>(&id, None, CLSCTX_LOCAL_SERVER)?))
            }
        }
        fn go(&self, name: &str, kind: DISPATCH_FLAGS, args: &[VARIANT]) -> Result<VARIANT> {
            unsafe {
                let w = HSTRING::from(name);
                let mut id = 0;
                self.0.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(w.as_ptr()), 1, 1033, &mut id)?;
                let mut back: Vec<VARIANT> = args.iter().rev().cloned().collect();
                let mut put = -3;
                let mut p = DISPPARAMS { rgvarg: back.as_mut_ptr(), cArgs: back.len() as u32, ..Default::default() };
                if kind == DISPATCH_PROPERTYPUT {
                    p.rgdispidNamedArgs = &mut put;
                    p.cNamedArgs = 1;
                }
                let mut out = VARIANT::default();
                self.0.Invoke(id, &GUID::zeroed(), 1033, kind, &p, Some(&mut out), None, None)?;
                Ok(out)
            }
        }
        pub fn set(&self, name: &str, v: impl Into<VARIANT>) -> Result<()> {
            self.go(name, DISPATCH_PROPERTYPUT, &[v.into()]).map(|_| ())
        }
        pub fn call(&self, name: &str, args: &[VARIANT]) -> Result<VARIANT> {
            self.go(name, DISPATCH_FLAGS(DISPATCH_METHOD.0 | DISPATCH_PROPERTYGET.0), args)
        }
        pub fn thing(&self, name: &str, args: &[VARIANT]) -> Result<Thing> {
            Ok(Thing(IDispatch::try_from(&self.call(name, args)?)?))
        }
    }
    pub fn text(p: &std::path::Path) -> VARIANT {
        VARIANT::from(BSTR::from(&*p.to_string_lossy()))
    }
    #[allow(unused)]
    fn _is(_: &impl Interface) {}
}

/// The settings for tables on paper, for every sheet of a workbook. What the workbook says itself counts for "By their width".
fn paper(book: &com::Thing) {
    use windows::Win32::System::Variant::VARIANT;
    let (way, fit) = (crate::prefs::get("table.page"), crate::prefs::on("table.fit"));
    let Ok(sheets) = book.thing("Worksheets", &[]) else { return };
    let many = sheets.call("Count", &[]).ok().and_then(|c| i32::try_from(&c).ok()).unwrap_or(0);
    for i in 1..=many.min(200) {
        let Ok(p) = sheets.thing("Item", &[VARIANT::from(i)]).and_then(|s| s.thing("PageSetup", &[])) else { continue };
        if way != "auto" { let _ = p.set("Orientation", if way == "side" { 2 } else { 1 }); }
        if fit {
            // as many pages down as it takes, and one across
            let _ = p.set("Zoom", false);
            let _ = p.set("FitToPagesWide", 1);
            let _ = p.set("FitToPagesTall", false);
        }
    }
}

fn automate(a: App, n: i32, src: &Path, dst: &Path) -> Result<()> {
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Variant::VARIANT;
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    let v = |n: i32| VARIANT::from(n);
    let app = com::Thing::new(match a { App::Word => "Word.Application", App::Excel => "Excel.Application", App::Slides => "PowerPoint.Application" })?;
    // no macros, and no windows that wait for an answer
    let _ = app.set("AutomationSecurity", 3);
    let r = (|| -> Result<()> {
        match a {
            App::Word => {
                app.set("DisplayAlerts", 0)?;
                let d = app.thing("Documents", &[])?.thing("Open", &[com::text(src), false.into(), true.into(), false.into(), "?".into()])?;
                let r = if n == 17 { d.call("ExportAsFixedFormat", &[com::text(dst), v(17)]) } else { d.call("SaveAs2", &[com::text(dst), v(n)]) };
                let _ = d.call("Close", &[v(0)]);
                r?;
            }
            App::Excel => {
                app.set("DisplayAlerts", false)?;
                let d = app.thing("Workbooks", &[])?.thing("Open", &[com::text(src), v(0), true.into(), v(5), "?".into()])?;
                if n == -1 { paper(&d); }
                let r = if n == -1 { d.call("ExportAsFixedFormat", &[v(0), com::text(dst)]) } else { d.call("SaveAs", &[com::text(dst), v(n)]) };
                let _ = d.call("Close", &[false.into()]);
                r?;
            }
            App::Slides => {
                app.set("DisplayAlerts", 1)?;
                let d = app.thing("Presentations", &[])?.thing("Open", &[com::text(src), v(-1), v(0), v(0)])?;
                let r = d.call("SaveAs", &[com::text(dst), v(n)]);
                let _ = d.call("Close", &[]);
                r?;
            }
        }
        Ok(())
    })();
    // PowerPoint is one program for everybody, so leave it alone when somebody else works in it
    let busy = a == App::Slides && app.thing("Presentations", &[]).and_then(|p| p.call("Count", &[])).ok().and_then(|c| i32::try_from(&c).ok()).unwrap_or(0) > 0;
    if !busy {
        let _ = app.call("Quit", &[]);
    }
    r
}
