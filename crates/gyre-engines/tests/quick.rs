//! Every tool is run for real on small files made on the spot.
use gyre_engines::quick::{self, Quick};
use gyre_engines::{engine_for, tools};
use gyre_formats::{CancelToken, Job, Options};
use std::path::{Path, PathBuf};

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("gyre-quick-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn ffmpeg(args: &str, out: &Path) {
    let exe = tools::find(tools::Tool::Ffmpeg).expect("these tests need FFmpeg");
    let r = tools::hidden_command(exe).args(["-nostdin", "-v", "error", "-y"]).args(args.split(' ')).arg(out).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
}

fn probe(p: &Path, what: &str) -> String {
    let exe = tools::find(tools::Tool::Ffprobe).unwrap();
    let r = tools::hidden_command(exe).args(["-v", "error", "-show_entries", what, "-of", "csv=p=0"]).arg(p).output().unwrap();
    String::from_utf8_lossy(&r.stdout).trim().replace("\r\n", "\n")
}

fn go(q: Quick, src: &Path) -> anyhow::Result<PathBuf> {
    let out = quick::run(q, src, src.parent().unwrap(), &mut |_| {}, &CancelToken::new())?;
    assert!(out.exists() && out != src && std::fs::metadata(&out)?.len() > 0, "{q:?}");
    Ok(out)
}

fn photo(p: &Path) {
    let img = image::RgbImage::from_fn(320, 200, |x, y| {
        let n = (x * 7919 + y * 104729) % 97;
        image::Rgb([(x * 255 / 320) as u8, (y + n / 4) as u8, (n * 2) as u8])
    });
    image::DynamicImage::from(img).save(p).unwrap();
}

#[test]
fn image_tools() {
    let d = Dir::new("img");
    for ext in ["jpg", "png", "webp"] {
        let src = d.0.join(format!("a.{ext}"));
        photo(&src);
        for q in quick::offered(std::slice::from_ref(&src)) {
            let out = match go(q, &src) {
                Ok(o) => o,
                Err(e) if q == Quick::Compress && e.to_string().contains("already") => continue,
                Err(e) => panic!("{q:?} on {ext}: {e:#}"),
            };
            if q == Quick::OnePdf {
                assert!(std::fs::read(&out).unwrap().starts_with(b"%PDF"));
                continue;
            }
            let want = match q {
                Quick::Half => (160, 100),
                Quick::Rotate => (200, 320),
                Quick::Square => (200, 200),
                _ => (320, 200),
            };
            assert_eq!(image::image_dimensions(&out).unwrap(), want, "{q:?} on {ext}");
        }
    }
}

#[test]
fn strip_info_keeps_every_pixel_and_removes_the_camera_note() {
    let d = Dir::new("strip");
    let src = d.0.join("a.jpg");
    photo(&src);
    // put an EXIF block with a fake place in, right after the start marker
    let b = std::fs::read(&src).unwrap();
    let mut exif = vec![0xFF, 0xE1, 0, 0];
    exif.extend(b"Exif\0\0MM\0\x2A\0\0\0\x08\0\0 SECRET PLACE");
    let n = (exif.len() - 2) as u16;
    exif[2..4].copy_from_slice(&n.to_be_bytes());
    std::fs::write(&src, [&b[..2], &exif[..], &b[2..]].concat()).unwrap();
    let out = std::fs::read(go(Quick::StripInfo, &src).unwrap()).unwrap();
    assert!(!out.windows(6).any(|w| w == b"SECRET"));
    let pixels = |b: &[u8]| image::load_from_memory(b).unwrap().to_rgb8().into_raw();
    assert_eq!(pixels(&out), pixels(&b), "the picture itself is untouched");
}

#[test]
fn a_sideways_phone_photo_comes_out_upright() {
    let d = Dir::new("turn");
    let src = d.0.join("a.jpg");
    photo(&src);
    let b = std::fs::read(&src).unwrap();
    let exif: &[u8] = b"\xFF\xE1\x00\x22Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    std::fs::write(&src, [&b[..2], exif, &b[2..]].concat()).unwrap();
    for ext in ["png", "webp", "avif"] {
        let job = Job::plan(&src, ext, Options::default()).unwrap();
        engine_for(&job).convert(&job, &mut |_| {}, &CancelToken::new()).unwrap();
        // a file that kept its camera details has one more, empty field here
        assert_eq!(probe(&job.dst, "stream=width,height").lines().next().unwrap().trim_end_matches(','), "200,320", "{ext} as stored");
        // FFmpeg follows a turning note like a viewer does, so a note left behind would turn it twice.
        // Red grows from left to right in the file, so from top to bottom once it is turned the right way
        let back = d.0.join(format!("{ext}-back.png"));
        ffmpeg(&format!("-i {} -frames:v 1", job.dst.display()), &back);
        let img = image::open(&back).unwrap().to_rgb8();
        assert_eq!(img.dimensions(), (200, 320), "{ext} as shown");
        assert!(img.get_pixel(100, 20)[0] < 60 && img.get_pixel(100, 300)[0] > 190, "{ext} is upside down");
    }
}

#[test]
fn see_through_parts_survive_webp_and_avif() {
    let d = Dir::new("alpha");
    let src = d.0.join("a.png");
    image::RgbaImage::from_fn(64, 64, |x, _| image::Rgba([200, 40, 40, if x < 32 { 0 } else { 255 }])).save(&src).unwrap();
    for ext in ["webp", "avif"] {
        let job = Job::plan(&src, ext, Options::default()).unwrap();
        engine_for(&job).convert(&job, &mut |_| {}, &CancelToken::new()).unwrap();
        let streams = probe(&job.dst, "stream=pix_fmt");
        assert!(streams.contains("yuva") || streams.contains("gray"), "{ext}: {streams}");
    }
}

#[test]
fn video_tools() {
    let d = Dir::new("vid");
    let src = d.0.join("clip.mp4");
    ffmpeg("-f lavfi -i testsrc2=s=320x180:r=24:d=2 -f lavfi -i sine=440:d=2 -c:v libx264 -preset ultrafast -crf 12 -pix_fmt yuv420p -c:a aac -shortest", &src);
    for q in quick::offered(std::slice::from_ref(&src)) {
        let out = go(q, &src).unwrap_or_else(|e| panic!("{q:?}: {e:#}"));
        let size = probe(&out, "stream=width,height");
        match q {
            Quick::Half => assert!(size.contains("160,90"), "{size}"),
            Quick::Rotate => assert!(size.contains("180,320"), "{size}"),
            Quick::Mute => assert_eq!(probe(&out, "stream=codec_type"), "video"),
            Quick::Faster => assert!((probe(&out, "format=duration").parse::<f32>().unwrap() - 1.0).abs() < 0.25),
            Quick::Frame => assert_eq!(image::image_dimensions(&out).unwrap(), (320, 180)),
            Quick::Under10 => assert!(std::fs::metadata(&out).unwrap().len() <= 10_000_000),
            _ => {}
        }
    }
}

#[test]
fn sound_tools() {
    let d = Dir::new("snd");
    let src = d.0.join("a.wav");
    ffmpeg("-f lavfi -i sine=440:d=1 -af adelay=1000:all=1,apad=pad_dur=1", &src);
    for q in quick::offered(std::slice::from_ref(&src)) {
        let out = go(q, &src).unwrap_or_else(|e| panic!("{q:?}: {e:#}"));
        if q == Quick::CutSilence {
            let secs: f32 = probe(&out, "format=duration").parse().unwrap();
            assert!((secs - 1.0).abs() < 0.2, "{secs}");
        }
    }
}

#[test]
fn a_mixed_group_only_gets_what_fits_all() {
    let of = |v: &[&str]| quick::offered(&v.iter().map(PathBuf::from).collect::<Vec<_>>());
    assert!(of(&["a.jpg", "b.mp4"]).contains(&Quick::Half));
    assert!(!of(&["a.jpg", "b.mp4"]).contains(&Quick::Mute));
    assert!(of(&["a.jpg", "b.xyz"]).is_empty());
    assert!(of(&[]).is_empty());
}
