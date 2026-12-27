//! The words inside a file: a title, an artist, the day a photo was taken. Reading them for a form and writing them back,
//! without touching the picture, the sound or the text.

use crate::exif::{self, Exif};
use crate::kind::{ext_of, kind_of, Kind};
use crate::recipe::Step;
use crate::{av, pdf, pic, Cx, Temp, To};
use anyhow::{anyhow, bail, Result};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// One line of the form.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub key: &'static str,
    pub name: &'static str,
    pub value: String,
}

const SOUND: &[(&str, &str)] = &[("title", "Title"), ("artist", "Artist"), ("album", "Album"), ("album_artist", "Album artist"), ("date", "Year"), ("track", "Track"), ("genre", "Genre"), ("comment", "Comment")];
const FILM: &[(&str, &str)] = &[("title", "Title"), ("artist", "Author"), ("date", "Year"), ("comment", "Comment")];
const PHOTO: &[(&str, &str)] = &[("title", "Title"), ("author", "Author"), ("copyright", "Copyright"), ("taken", "Taken"), ("comment", "Comment")];
const PAPER: &[(&str, &str)] = &[("title", "Title"), ("author", "Author"), ("subject", "Subject"), ("keywords", "Keywords"), ("comment", "Comment")];
const BOOK: &[(&str, &str)] = &[("title", "Title"), ("author", "Author"), ("publisher", "Publisher"), ("date", "Date"), ("language", "Language"), ("comment", "Description")];

/// Where a photo keeps them: group, number, and the twin Windows looks at first.
fn place(key: &str) -> Option<(&'static str, u16, u16)> {
    Some(match key { "title" => ("main", 0x010e, 0x9c9b), "author" => ("main", 0x013b, 0x9c9d), "copyright" => ("main", 0x8298, 0), "taken" => ("exif", 0x9003, 0), "comment" => ("exif", 0x9286, 0x9c9c), _ => return None })
}

/// The part of a document that holds the words, and what each is called there.
fn inside(ext: &str) -> Option<(&'static [(&'static str, &'static str)], &'static [(&'static str, &'static str)])> {
    Some(match ext {
        "docx" | "docm" | "dotx" | "xlsx" | "xlsm" | "pptx" | "pptm" | "ppsx" | "potx" => (PAPER, &[("title", "dc:title"), ("author", "dc:creator"), ("subject", "dc:subject"), ("keywords", "cp:keywords"), ("comment", "dc:description")]),
        "odt" | "ott" | "ods" | "ots" | "odp" | "otp" => (PAPER, &[("title", "dc:title"), ("author", "meta:initial-creator"), ("subject", "dc:subject"), ("keywords", "meta:keyword"), ("comment", "dc:description")]),
        "epub" => (BOOK, &[("title", "dc:title"), ("author", "dc:creator"), ("publisher", "dc:publisher"), ("date", "dc:date"), ("language", "dc:language"), ("comment", "dc:description")]),
        _ => return None,
    })
}

/// Whether these words can be changed in such a file.
pub fn can(f: &Path) -> bool {
    let ext = ext_of(f);
    match kind_of(f) {
        Kind::Audio | Kind::Video | Kind::Pdf => true,
        Kind::Image => matches!(ext.as_str(), "jpg" | "jpeg" | "jpe" | "jfif" | "png" | "webp"),
        _ => inside(&ext).is_some(),
    }
}

/// Whether it can carry a cover picture.
pub fn covers(f: &Path) -> bool {
    matches!(ext_of(f).as_str(), "mp3" | "flac" | "m4a" | "m4b" | "mp4" | "m4v" | "mka" | "mkv")
}

/// The form for a file, with what stands in it now.
pub fn read(src: &Path, password: &str) -> Result<Vec<Line>> {
    let ext = ext_of(src);
    let form = |list: &[(&'static str, &'static str)], get: &dyn Fn(&str) -> String| list.iter().map(|(key, name)| Line { key, name, value: get(key) }).collect();
    Ok(match kind_of(src) {
        k @ (Kind::Audio | Kind::Video) => {
            let p = av::probe(src)?;
            form(if k == Kind::Audio { SOUND } else { FILM }, &|k| p.tags.iter().find(|t| t.0.eq_ignore_ascii_case(k) || (k == "date" && t.0.eq_ignore_ascii_case("year")) || (k == "comment" && t.0.eq_ignore_ascii_case("description"))).map_or(String::new(), |t| t.1.clone()))
        }
        Kind::Image => {
            let tags = Exif::find(&std::fs::read(src)?).map(|e| e.tags()).unwrap_or_default();
            form(PHOTO, &|k| place(k).and_then(|p| tags.iter().find(|t| t.group == p.0 && t.id == p.1)).map_or(String::new(), |t| t.text.clone()))
        }
        Kind::Pdf => { let i = pdf::info(src, password)?; form(PAPER, &|k| i.iter().find(|t| t.0.eq_ignore_ascii_case(if k == "comment" { "Producer" } else { k })).map_or(String::new(), |t| t.1.clone())).into_iter().filter(|l: &Line| l.key != "comment").collect() }
        _ => {
            let (list, names) = inside(&ext).ok_or_else(|| anyhow!("This kind of file has no such words"))?;
            let x = part(src, &ext)?.1;
            form(list, &|k| names.iter().find(|n| n.0 == k).map_or(String::new(), |n| word(&x, n.1)))
        }
    })
}

/// The name of the part with the words, and the part.
fn part(src: &Path, ext: &str) -> Result<(String, String)> {
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(src)?)).map_err(|_| anyhow!("This document is damaged"))?;
    let mut get = |n: &str| -> Option<String> { let mut t = String::new(); z.by_name(n).ok()?.read_to_string(&mut t).ok()?; Some(t) };
    let name = match ext {
        "epub" => { let c = get("META-INF/container.xml").unwrap_or_default(); c.split("full-path=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("content.opf").to_string() }
        e if e.starts_with('o') => "meta.xml".into(),
        _ => "docProps/core.xml".into(),
    };
    let text = get(&name).ok_or_else(|| anyhow!("This document has no place for such words"))?;
    Ok((name, text))
}

/// Where an element begins and ends, and where its words are.
fn find(x: &str, el: &str) -> Option<(usize, usize, usize, usize)> {
    let open = format!("<{el}");
    let from = x.match_indices(&open).map(|m| m.0).find(|i| x[i + open.len()..].starts_with([' ', '>', '/', '\n', '\r', '\t']))?;
    let head = from + x[from..].find('>')? + 1;
    if x[..head].ends_with("/>") { return Some((from, head, head, head)); }
    let close = format!("</{el}>");
    let end = head + x[head..].find(&close)?;
    Some((from, end + close.len(), head, end))
}

fn word(x: &str, el: &str) -> String {
    find(x, el).map_or(String::new(), |(_, _, a, b)| x[a..b].replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&").trim().to_string())
}

fn set_word(x: &str, el: &str, v: &str) -> String {
    let v = crate::svg::escape(v);
    match find(x, el) {
        Some((from, to, a, b)) if a < b || !x[..a].ends_with("/>") => { let _ = (from, to); format!("{}{v}{}", &x[..a], &x[b..]) }
        Some((from, to, ..)) => format!("{}{}>{v}</{el}>{}", &x[..from], x[from..to].trim_end_matches("/>").trim_end(), &x[to..]),
        None if v.is_empty() => x.into(),
        None => {
            let end = ["</cp:coreProperties>", "</office:meta>", "</metadata>", "</opf:metadata>"].iter().find_map(|e| x.find(e)).unwrap_or(x.len());
            format!("{}<{el}>{v}</{el}>{}", &x[..end], &x[end..])
        }
    }
}

/// `info title="…" artist="…" cover=picture.jpg`. An empty word takes it out, `cover=none` too.
pub fn write(src: &Path, st: &Step, to: &To, cx: Cx) -> Result<PathBuf> {
    let ext = ext_of(src);
    let list: Vec<(String, &str)> = st.args.iter().filter_map(|a| a.split_once('=')).map(|(k, v)| (k.to_lowercase(), v.trim())).collect();
    if list.is_empty() { bail!("Say what to change, such as title=Holiday") }
    // two names for the same line, whichever the file uses
    let key = |k: &str, sound: bool| match (k, sound) { ("author", true) => "artist".into(), ("artist", false) => "author".into(), ("year", _) => "date".into(), ("description", _) => "comment".into(), (k, _) => k.to_string() };
    let dst = to.file(&ext);
    match kind_of(src) {
        k @ (Kind::Audio | Kind::Video) => {
            let t = Temp::new()?;
            let mut meta = Vec::new();
            let mut cover = None;
            for (k2, v) in &list {
                let k2 = key(k2, true);
                if k2 == "cover" { cover = Some(*v); continue; }
                if !SOUND.iter().any(|s| s.0 == k2) { bail!("Gyre does not know the field \"{k2}\"") }
                meta.push((k2, v.to_string()));
            }
            let art = match cover { None => av::Cover::Keep, Some("" | "none") => av::Cover::Gone, Some(p) => {
                if !covers(src) { bail!("{} files can not hold a cover picture", ext.to_uppercase()) }
                let img = pic::open(Path::new(p)).map_err(|_| anyhow!("The cover picture is not there"))?;
                let img = if img.width().max(img.height()) > 1400 { img.resize(1400, 1400, image::imageops::FilterType::Lanczos3) } else { img };
                let c = t.0.join("cover.jpg");
                std::fs::write(&c, pic::jpg(&img, 90)?)?;
                av::Cover::New(c)
            } };
            av::tag(src, k, &meta, &art, &dst, cx)?;
        }
        Kind::Image => {
            let b = std::fs::read(src)?;
            let mut e = Exif::find(&b).unwrap_or_else(Exif::empty);
            for (k, v) in &list {
                let k = key(k, false);
                let (group, id, twin) = place(if k == "date" { "taken" } else { &k }).ok_or_else(|| anyhow!("Gyre does not know the field \"{k}\""))?;
                let v = if id == 0x9003 && !v.is_empty() { exif::day(v).ok_or_else(|| anyhow!("Write the date as 2026-12-27 18:30"))? } else { v.to_string() };
                e.set(group, id, &v)?;
                if twin != 0 { e.set("main", twin, "")?; }
                if id == 0x9003 { e.set("exif", 0x9004, &v)?; }
            }
            std::fs::write(&dst, exif::swap(&b, &e)?.ok_or_else(|| anyhow!("{} pictures have no place for such words. Turn it into JPG first", ext.to_uppercase()))?)?;
        }
        _ => {
            let (_, names) = inside(&ext).ok_or_else(|| anyhow!("This kind of file has no such words"))?;
            let (name, mut x) = part(src, &ext)?;
            for (k, v) in &list {
                let k = key(k, false);
                let el = names.iter().find(|n| n.0 == k).ok_or_else(|| anyhow!("Gyre does not know the field \"{k}\""))?.1;
                x = set_word(&x, el, v);
            }
            let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(src)?)).map_err(|_| anyhow!("This document is damaged"))?;
            let mut o = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&dst)?));
            for i in 0..z.len() {
                cx.go_on()?;
                let f = z.by_index_raw(i)?;
                if f.name()? == name.as_str() { o.start_file(name.as_str(), zip::write::SimpleFileOptions::default())?; o.write_all(x.as_bytes())?; } else { o.raw_copy_file(f)?; }
            }
            o.finish()?;
        }
    }
    Ok(dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_in_xml_are_set_taken_out_and_added() {
        let x = "<cp:coreProperties><dc:title>Old &amp; grey</dc:title><dc:creator/></cp:coreProperties>";
        assert_eq!(word(x, "dc:title"), "Old & grey");
        let x = set_word(&set_word(&set_word(x, "dc:title", "New <1>"), "dc:creator", "Yume"), "cp:keywords", "a, b");
        assert_eq!((word(&x, "dc:title").as_str(), word(&x, "dc:creator").as_str(), word(&x, "cp:keywords").as_str()), ("New <1>", "Yume", "a, b"));
        assert_eq!(word(&set_word(&x, "dc:title", ""), "dc:title"), "");
        assert!(x.ends_with("</cp:coreProperties>"));
    }

    #[test]
    fn a_photo_gets_a_title_and_keeps_its_picture() {
        let d = std::env::temp_dir().join(format!("gyre-tags-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(40, 30, |x, y| image::Rgb([x as u8 * 6, y as u8 * 8, 90])));
        for ext in ["jpg", "png", "webp"] {
            let f = d.join(format!("a.{ext}"));
            img.save(&f).unwrap();
            let never = crate::CancelToken::new();
            let cx = Cx { say: &|_| {}, cancel: &never };
            let go = |f: &Path, r: &str| write(f, &crate::recipe::Recipe::parse(r).unwrap().0[0], &To::new(&d, f, "info"), cx).unwrap();
            let one = go(&f, "info \"title=Été à Montpellier\" author=Yume \"taken=2026-12-27 18:30\"");
            let two = go(&one, "info title=Shorter copyright=me");
            let v = read(&two, "").unwrap();
            let get = |k: &str| v.iter().find(|l| l.key == k).unwrap().value.clone();
            assert_eq!((get("title").as_str(), get("author").as_str(), get("taken").as_str(), get("copyright").as_str()), ("Shorter", "Yume", "2026:12:27 18:30:00", "me"), "{ext}");
            assert_eq!(image::open(&two).unwrap().to_rgb8(), image::open(&f).unwrap().to_rgb8(), "{ext}");
            let gone = go(&two, "info title= author=");
            assert_eq!(read(&gone, "").unwrap().iter().filter(|l| !l.value.is_empty()).count(), 2, "{ext}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}
