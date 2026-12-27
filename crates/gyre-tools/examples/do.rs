//! Run one recipe: `do "resize 50% | to webp" <out folder> <file…>`. `SET="video.encoder=gpu"` changes settings first.
use gyre_tools::{prefs, recipe::Recipe, run, Cx};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|a| a == "--net") { return gyre_tools::neural::main(&a[1..]).unwrap(); }
    if let Ok(d) = std::env::var("GYRE_HELPERS") { gyre_tools::helper::set_dir(d.into()); }
    for s in std::env::var("SET").unwrap_or_default().split(' ').filter_map(|s| s.split_once('=')) { prefs::set(s.0, s.1); }
    std::fs::create_dir_all(&a[1]).unwrap();
    let c = gyre_tools::CancelToken::new();
    let t = std::time::Instant::now();
    let files: Vec<_> = a[2..].iter().map(Into::into).collect();
    match Recipe::parse(&a[0]).and_then(|r| run::run(&files, &r, a[1].as_ref(), "", Cx { say: &|_| {}, cancel: &c })) {
        Ok(d) => { for f in &d.files { println!("{:.1}s [{}] {}", t.elapsed().as_secs_f32(), a[0], f.display()); } if !d.text.is_empty() { println!("{}", d.text); } for f in d.failed { println!("not {}: {:#}", f.0.display(), f.1); } }
        Err(e) => println!("FAIL [{}] {e:#}", a[0]),
    }
}
