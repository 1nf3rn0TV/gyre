//! The website shows the wheels of the app: a live one on its first page, and a page of the docs with all of them.
//! They are written here. After a change to `menu/menu.txt` or `menu/steps.txt`, this writes them again:
//!
//!     GYRE_WRITE=1 cargo test -p gyre-tools --test website

use gyre_tools::kind::show;
use gyre_tools::menu::{catalogue as wheel, Page, Slice};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn same(file: &str, now: &str) {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    if std::env::var_os("GYRE_WRITE").is_some() {
        std::fs::write(&p, now).unwrap();
    }
    let was = std::fs::read_to_string(&p).unwrap_or_default().replace("\r\n", "\n");
    assert!(was == now, "{file} is older than the menu. Run: GYRE_WRITE=1 cargo test -p gyre-tools --test website");
}

#[test]
fn the_first_page_has_the_real_wheels() {
    let one = |s: &Slice| -> Value { json!([s.label, s.says, s.recipe]) };
    let all = |page, file: &str| -> Value {
        let list = wheel(page, &[PathBuf::from(file)]);
        list.iter().map(|s| { let mut v = one(s); v.as_array_mut().unwrap().push(s.subs.iter().map(one).collect()); v }).collect()
    };
    let mut out = serde_json::Map::new();
    for f in ["Sunset.jpg", "Surfing.mov", "Demo take.wav"] {
        out.insert(f.into(), json!([all(Page::Convert, f), all(Page::Tools, f), all(Page::Actions, f)]));
    }
    same("site/src/wheels.json", &format!("{}\n", serde_json::to_string(&out).unwrap()));
}

#[test]
fn the_docs_list_every_slice() {
    let kinds: &[(&str, &str, &[&str])] = &[
        ("Pictures", "JPG, PNG, WebP, AVIF, HEIC, SVG, PSD, camera RAW and more", &["jpg", "png"]),
        ("GIFs", "", &["gif"]),
        ("Video", "MP4, MOV, MKV, WebM, AVI and more", &["mp4", "mov"]),
        ("Sound", "MP3, WAV, FLAC, M4A, OGG and more", &["mp3", "wav"]),
        ("MIDI", "", &["mid"]),
        ("PDF", "", &["pdf"]),
        ("Documents", "Word, OpenDocument, RTF, Markdown, HTML, text, e-books, comics and mail", &["docx", "epub", "md", "html", "txt", "odt", "eml"]),
        ("Slides", "PowerPoint and OpenDocument", &["pptx", "ppt", "odp"]),
        ("Spreadsheets", "Excel, OpenDocument, CSV and TSV", &["xlsx", "csv", "ods"]),
        ("Data", "JSON, YAML, TOML, XML and more", &["json", "yaml", "xml"]),
        ("Code", "Source files of most languages", &["js", "py"]),
        ("Subtitles", "SRT, VTT, ASS, LRC and more", &["srt", "vtt"]),
        ("Archives", "ZIP, 7Z, RAR, TAR, ISO, CAB and more", &["zip", "7z"]),
        ("Fonts", "TTF, OTF, WOFF, WOFF2, EOT and collections", &["ttf", "otf", "ttc"]),
        ("Maps", "GeoJSON, KML, GPX and SHP", &["geojson", "gpx"]),
    ];
    let mut t = String::from(
        "# Every slice\n\nEverything the wheels offer, for each kind of file. The words after a slice are on its outer ring. Slices that need several files, or only fit some of them, say so.\n",
    );
    for (name, about, exts) in kinds {
        t.push_str(&format!("\n## {name}\n"));
        if !about.is_empty() {
            t.push_str(&format!("\n{about}.\n"));
        }
        for page in [Page::Convert, Page::Tools] {
            // slices of one format, of two files at once, and of the other formats of this kind
            let mut rows: Vec<(Slice, Vec<&str>, bool)> = vec![];
            for n in [1, 2] {
                for e in *exts {
                    for s in wheel(page, &vec![PathBuf::from(format!("a.{e}")); n]) {
                        // what is behind More depends on the file, and it has a page of its own
                        if s.label == "More" {
                            continue;
                        }
                        match rows.iter_mut().find(|r| r.0.label == s.label) {
                            Some(r) => {
                                if !r.1.contains(e) { r.1.push(e); }
                                for x in s.subs { if !r.0.subs.iter().any(|y| y.label == x.label) { r.0.subs.push(x); } }
                            }
                            None => rows.push((s, vec![e], n == 2)),
                        }
                    }
                }
            }
            if rows.is_empty() {
                continue;
            }
            t.push_str(&format!("\n| {} | On the outer ring |\n|---|---|\n", page.name()));
            for (s, on, many) in rows {
                let mut note = String::new();
                if many { note.push_str(" (several files)"); }
                // a format never offers itself, so in Convert only a slice for one format is worth a word
                if page == Page::Tools && on.len() < exts.len() { note.push_str(&format!(" ({})", on.iter().map(|e| show(e)).collect::<Vec<_>>().join(", "))); }
                t.push_str(&format!("| {}{note} | {} |\n", s.label, s.subs.iter().map(|x| x.label.replace('|', "\\|")).collect::<Vec<_>>().join(", ")));
            }
        }
    }
    t.push_str("\n## Any file or folder\n\n| Actions | On the outer ring |\n|---|---|\n");
    for s in wheel(Page::Actions, &[PathBuf::from("a.jpg")]) {
        t.push_str(&format!("| {} | {} |\n", s.label, s.subs.iter().map(|x| x.label.clone()).collect::<Vec<_>>().join(", ")));
    }
    t.push_str("\nFolders have their own wheels as well: every archive format in Convert, and One PDF, Contact sheet, Collage and Slideshow in Tools.\n");
    same("docs/slices.md", &t);
}

#[test]
fn the_docs_list_every_step() {
    let mut t = String::from("# Every step\n\nThe wheel offers ready-made choices. A step can take your own numbers and words too, on a slice you [make yourself](recipes.md), on the command line and for [AI agents](agents.md).\n\nWrite them in a row with a bar between them: `resize 1920 max | strip | to webp 82`. `gyre list photo.jpg` shows the steps behind the slices, and `gyre steps photo.jpg` the ones on this page.\n");
    for l in include_str!("../menu/steps.txt").lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some(h) = l.strip_prefix('[') {
            let names: Vec<&str> = h.trim_end_matches(']').split(' ').map(|k| match k {
                "image" => "Pictures", "gif" => "GIFs", "video" => "Films", "audio" => "Sound", "pdf" => "PDFs", "sheet" => "Tables", "subs" => "Subtitles",
                "doc" => "Documents", "slides" => "Slides", "code" => "Code", "any" => "Any file", k => panic!("{k} has no name yet"),
            }).collect();
            let (last, first) = names.split_last().unwrap();
            t.push_str(&format!("\n## {}\n\n| Step | What it does |\n|---|---|\n", if first.is_empty() { last.to_string() } else { format!("{} and {}", first.join(", "), last.to_lowercase().replace("gifs", "GIFs").replace("pdfs", "PDFs")) }));
        } else {
            let (s, says) = l.split_once(" ; ").unwrap();
            let mut c = says.chars();
            t.push_str(&format!("| `{}` | {}{} |\n", s.replace('|', "\\|"), c.next().unwrap().to_uppercase(), c.as_str().replace('|', "\\|")));
        }
    }
    same("docs/steps.md", &t);
}
