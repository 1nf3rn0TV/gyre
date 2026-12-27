//! Try a step on a film or a sound: `cargo run -p gyre-tools --example step -- in.mp4 outdir "smooth 60"`.
use gyre_tools::{av, kind, recipe::Recipe, CancelToken, Cx, To};
use std::path::Path;
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (src, dir) = (Path::new(&a[0]), Path::new(&a[1]));
    let c = CancelToken::new();
    let k = kind::kind_of(src);
    for r in &a[2..] {
        let t = std::time::Instant::now();
        let st = &Recipe::parse(r)?.0[0];
        let to = To::new(dir, src, r.replace([':', '"', '/', '\\', '=', '*'], "-").trim());
        let cx = Cx { say: &|_| {}, cancel: &c };
        let v = if st.verb == "to" { av::to(src, k, st.arg(0), st, &to, cx).map(|p| Some(vec![p])) } else if k == kind::Kind::Audio { av::audio(src, st, &to, cx) } else { av::step(src, st, &to, cx) };
        match v {
            Ok(Some(v)) => for p in v {
                let i = av::probe(&p).map(|i| format!("{:.2}s {}x{} {:.2} fps {:?} {:?}", i.seconds, i.width, i.height, i.fps, i.picture.unwrap_or_default(), i.sound.unwrap_or_default())).unwrap_or_default();
                println!("ok   {r:32} {:6} ms {:9} {i} {}", t.elapsed().as_millis(), std::fs::metadata(&p).map_or(0, |m| m.len()), p.extension().unwrap_or_default().to_string_lossy());
            },
            Ok(None) => println!("NONE {r}"),
            Err(e) => println!("FAIL {r:32} {e:#}"),
        }
    }
    Ok(())
}
