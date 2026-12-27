//! Try steps on a picture: `cargo run -p gyre-tools --example look -- in.jpg out.png "frame soft"`.
use gyre_tools::{paint, pic, recipe::Recipe, CancelToken, Cx};
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let c = CancelToken::new();
    let mut img = pic::open(a[0].as_ref())?;
    for r in a[2..].iter() {
        let t = std::time::Instant::now();
        for s in Recipe::parse(r)?.0 {
            img = paint::step(&img, &s)?.unwrap_or(img);
        }
        eprintln!("{r}: {} ms, {}x{}", t.elapsed().as_millis(), img.width(), img.height());
    }
    pic::save(&img, a[1].as_ref(), &pic::Save::default(), None, Cx { say: &|_| {}, cancel: &c })
}
