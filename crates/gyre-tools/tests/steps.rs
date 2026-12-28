//! Every step that menu/steps.txt shows, on a real file. AI agents copy these, so all of them have to work.

use gyre_tools::{menu, recipe::Recipe, CancelToken, Cx};
use std::path::{Path, PathBuf};

#[test]
fn every_step_in_the_list_works() {
    gyre_tools::helper::dir();
    let Some(ff) = gyre_engines::tools::find(gyre_engines::tools::Tool::Ffmpeg) else { return eprintln!("skipped: no FFmpeg here") };
    let d = std::env::temp_dir().join(format!("gyre-steps-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let make = |args: &[&str]| assert!(std::process::Command::new(&ff).current_dir(&d).args(["-v", "error", "-y"]).args(args).status().unwrap().success(), "{args:?}");
    make(&["-f", "lavfi", "-i", "testsrc=s=640x360:d=14:r=10", "-f", "lavfi", "-i", "sine=440:d=14", "-pix_fmt", "yuv420p", "-crf", "4", "-c:a", "aac", "a.mp4"]);
    make(&["-i", "a.mp4", "-t", "12", "-vf", "scale=160:-2,fps=5", "a.gif"]);
    make(&["-i", "a.mp4", "-vn", "a.mp3"]);
    make(&["-i", "a.mp4", "-frames:v", "1", "a.jpg"]);
    make(&["-i", "a.mp4", "-ss", "3", "-frames:v", "1", "b.jpg"]);
    // what the examples point at
    make(&["-f", "lavfi", "-i", "color=red:s=120x60,format=rgba", "-frames:v", "1", "logo.png"]);
    for n in ["signature.png", "drawing.png"] { std::fs::copy(d.join("logo.png"), d.join(n)).unwrap(); }
    std::fs::copy(d.join("b.jpg"), d.join("cover.jpg")).unwrap();
    std::fs::copy(d.join("a.mp3"), d.join("song.mp3")).unwrap();
    std::fs::write(d.join("words.srt"), "1\n00:00:01,000 --> 00:00:03,000\nHello\n\n2\n00:00:04,000 --> 00:00:05,000\nThere\n").unwrap();
    std::fs::write(d.join("look.cube"), "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n").unwrap();
    std::fs::write(d.join("a.csv"), "name,n\nb,2\na,10\nc,7\n").unwrap();
    std::fs::copy(d.join("words.srt"), d.join("a.srt")).unwrap();
    let never = CancelToken::new();
    let run = |files: &[PathBuf], steps: &str, out: &Path| { std::fs::create_dir_all(out)?; Recipe::parse(steps).and_then(|r| gyre_tools::run::run(files, &r, out, "", Cx { say: &|_| {}, cancel: &never })) };
    // nine pages, so that every page number in the list is there
    let pages: Vec<PathBuf> = (0..9).map(|i| { let p = d.join(format!("p{i}.jpg")); std::fs::copy(d.join("a.jpg"), &p).unwrap(); p }).collect();
    let made = run(&pages, "pdf a4", &d.join("pdf")).unwrap();
    std::fs::rename(&made.files[0], d.join("a.pdf")).unwrap();

    // one kind beside the other, as films take their time
    let all: Vec<(usize, Vec<String>)> = std::thread::scope(|s| {
        let v: Vec<_> = ["a.jpg", "a.gif", "a.mp4", "a.mp3", "a.pdf", "a.csv", "a.srt"].iter().enumerate().map(|(k, name)| {
            let (d, run) = (&d, &run);
            s.spawn(move || {
                let (mut wrong, mut n) = (Vec::new(), 0);
                for (i, (steps, _)) in menu::steps(&[d.join(name)]).into_iter().enumerate() {
                    // these fetch a model first
                    if ["translate", "subs write", "background", "slow 3", "smooth"].iter().any(|w| steps.starts_with(w)) { continue; }
                    // the samples are short and small
                    let steps = match steps { "trim 1:02 1:30" => "trim 0:02 0:05", "split 45" => "split 5", "compress 9.5mb" if *name == "a.mp3" => "compress 60kb", "compress 9.5mb" => "compress 300kb", "parts 25mb" => "parts 1kb", s => s };
                    if steps == "parts 1kb" && std::fs::metadata(d.join(name)).unwrap().len() < 2048 { continue; }
                    let steps = steps.replace("C:\\", &format!("{}\\", d.display()));
                    let files = if steps.starts_with("together") || steps.starts_with("film") { vec![d.join("a.jpg"), d.join("b.jpg")] } else { vec![d.join(name)] };
                    n += 1;
                    match run(&files, &steps, &d.join(format!("out{k}-{i}"))) {
                        Err(e) => wrong.push(format!("{name}: {steps}: {e:#}")),
                        Ok(r) if !r.failed.is_empty() => wrong.push(format!("{name}: {steps}: {:#}", r.failed[0].1)),
                        Ok(r) if r.files.is_empty() || !r.files.iter().all(|f| f.exists()) => wrong.push(format!("{name}: {steps}: nothing came out")),
                        Ok(_) => {}
                    }
                }
                (n, wrong)
            })
        }).collect();
        v.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let n: usize = all.iter().map(|a| a.0).sum();
    let wrong: Vec<String> = all.into_iter().flat_map(|a| a.1).collect();
    assert!(wrong.is_empty(), "{} of {n}:\n{}", wrong.len(), wrong.join("\n"));
    assert!(n > 70, "{n}");
    std::fs::remove_dir_all(d).unwrap();
}
