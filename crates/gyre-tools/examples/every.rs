//! Try every slice of every wheel on a file: `every <out folder> <file…> [--only word] [--skip word]`.
//! Prints one line for each, so nothing on a wheel is there without having worked once.
use gyre_tools::{menu, recipe::Recipe, run, Cx};
use std::path::PathBuf;

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let mut take = |k: &str| -> Vec<String> { let mut v = vec![]; while let Some(i) = a.iter().position(|x| x == k) { a.remove(i); v.push(a.remove(i)); } v };
    let (only, skip) = (take("--only"), take("--skip"));
    let out = PathBuf::from(&a[0]);
    let files: Vec<PathBuf> = a[1..].iter().map(PathBuf::from).collect();
    if let Ok(d) = std::env::var("GYRE_HELPERS") { gyre_tools::helper::set_dir(d.into()); }
    let mut list: Vec<(String, String)> = Vec::new();
    for p in [menu::Page::Convert, menu::Page::Tools] {
        for s in menu::wheel(p, &files) {
            for s in std::iter::once(&s).chain(&s.subs) { if !menu::is_app(&s.recipe) && !list.iter().any(|l| l.1 == s.recipe) { list.push((format!("{}/{}", p.name(), s.label), s.recipe.clone())); } }
        }
    }
    let cancel = gyre_tools::CancelToken::new();
    for (i, (label, r)) in list.iter().enumerate() {
        if (!only.is_empty() && !only.iter().any(|o| r.contains(o.as_str()))) || skip.iter().any(|o| r.contains(o.as_str())) { continue; }
        let mut rec = Recipe::parse(r).unwrap();
        for q in rec.asks() {
            let w = match () {
                _ if q.starts_with("?password") => "secret".to_string(),
                _ if q.starts_with("?size") => "300 KB".into(),
                _ if q.starts_with("?number") => "3".into(),
                _ if q.starts_with("?colour") => "#3060c0".into(),
                _ if q.contains("size") => "40%".into(),
                _ => match q.strip_prefix("?file:") { Some(f) => std::env::var(format!("TRY_{}", f.split([' ', ':']).next().unwrap_or_default().to_uppercase())).unwrap_or_default(), None => "Some words".into() },
            };
            rec.answer(&q, &w);
        }
        let dir = out.join(format!("{i:02}"));
        std::fs::create_dir_all(&dir).unwrap();
        let t = std::time::Instant::now();
        let done = run::run(&files, &rec, &dir, "", Cx { say: &|_| {}, cancel: &cancel });
        let s = t.elapsed().as_secs_f32();
        match done {
            Ok(d) if d.failed.is_empty() => {
                let f: Vec<String> = d.files.iter().map(|f| format!("{} {}", f.strip_prefix(&dir).unwrap_or(f).display(), if f.is_dir() { format!("({} files)", std::fs::read_dir(f).unwrap().count()) } else { gyre_tools::size(f.metadata().unwrap().len()) })).collect();
                println!("ok   {s:6.1}s {i:02} {label} [{r}] {} {}", f.join(", "), d.text.chars().take(90).collect::<String>().replace(['\r', '\n'], " / "));
            }
            Ok(d) => println!("PART {s:6.1}s {i:02} {label} [{r}] {:#}", d.failed[0].1),
            Err(e) => println!("FAIL {s:6.1}s {i:02} {label} [{r}] {e:#}"),
        }
    }
}
