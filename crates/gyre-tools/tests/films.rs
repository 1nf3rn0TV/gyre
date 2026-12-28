//! The brush on a real film. This needs FFmpeg, and says so where it is missing.

use gyre_tools::paint::{sweep, Stroke};
use gyre_tools::recipe::Recipe;
use image::GrayAlphaImage;
use std::path::Path;

#[test]
fn a_brush_hides_and_brings_back_on_a_film() {
    gyre_tools::helper::dir();
    let Some(exe) = gyre_engines::tools::find(gyre_engines::tools::Tool::Ffmpeg) else { return eprintln!("skipped: no FFmpeg here") };
    let d = std::env::temp_dir().join(format!("gyre-film-{}", std::process::id()));
    std::fs::create_dir_all(d.join("out")).unwrap();
    let ff = |args: &[&str]| assert!(std::process::Command::new(&exe).current_dir(&d).args(["-v", "error", "-y"]).args(args).status().unwrap().success(), "{args:?}");
    ff(&["-f", "lavfi", "-i", "color=0xd0a040:s=640x360:d=0.4:r=10", "-pix_fmt", "yuv420p", "a.mp4"]);
    let mut b = GrayAlphaImage::new(1280, 720);
    // a box is on the left half; its middle comes back, and a stroke on the right hides
    sweep(&mut b, &Stroke { path: vec![(0.25, 0.4), (0.25, 0.6)], size: 0.1, soft: 0.0, on: false });
    sweep(&mut b, &Stroke { path: vec![(0.75, 0.4), (0.75, 0.6)], size: 0.1, soft: 0.0, on: true });
    b.save(d.join("brush.png")).unwrap();
    for how in ["solid", "", "pixels"] {
        let r = Recipe::parse(&format!("hide 10,20,30,60 {how} brush=\"{}\"", d.join("brush.png").display())).unwrap();
        let never = gyre_tools::CancelToken::new();
        let made = gyre_tools::run::run(&[d.join("a.mp4")], &r, &d.join("out"), "", gyre_tools::Cx { say: &|_| {}, cancel: &never }).unwrap();
        let film: &Path = &made.files[0];
        ff(&["-i", &film.display().to_string(), "-frames:v", "1", "f.png"]);
        let f = image::open(d.join("f.png")).unwrap().to_rgb8();
        assert_eq!(f.dimensions(), (640, 360));
        let dark = |x: f32, y: f32| f.get_pixel((x * 640.0) as u32, (y * 360.0) as u32).0[0] < 60;
        let seen = [dark(0.13, 0.3), dark(0.25, 0.5), dark(0.75, 0.5), dark(0.55, 0.5)];
        // one colour stays that colour under a blur, so only black shows where it was hidden
        assert_eq!(seen, if how == "solid" { [true, false, true, false] } else { [false; 4] }, "{how}: box, brought back, painted, nothing");
    }
    std::fs::remove_dir_all(d).unwrap();
}
