//! Draw the first pages of PDFs side by side, to look at them: `draw out.png a.pdf b.pdf …`.
use gyre_tools::{paint, pdf, Cx};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let c = gyre_tools::CancelToken::new();
    let (mut v, mut n) = (vec![], vec![]);
    for f in &a[1..] {
        let (f, pw) = f.split_once('#').unwrap_or((f, ""));
        let r = pdf::draw(f.as_ref(), pw, 60.0, Cx { say: &|_| {}, cancel: &c }, &mut |i, _, p| { if i < 3 { v.push(p); n.push(format!("{} {}", f.rsplit(['/', '\\']).nth(1).unwrap_or(""), i + 1)); } Ok(()) });
        if let Err(e) = r { println!("{f}: {e:#}"); }
    }
    paint::together(&v, &n, &paint::Board { how: "sheet".into(), ..Default::default() }).unwrap().thumbnail(2200, 2200).save(&a[0]).unwrap();
}
