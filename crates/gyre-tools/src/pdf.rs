//! PDF files: pages, size, passwords, stamps, colours and pictures.

use crate::recipe::{number, Step};
use crate::win::{self, Area, Pages};
use crate::{exif, layout, paint, pic, prefs, Cx, To};
use anyhow::{anyhow, bail, Context, Result};
use image::{DynamicImage, GrayImage, RgbImage, RgbaImage};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Dictionary, Document, LoadOptions, Object, ObjectId, SaveOptions, Stream};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The file asks for a password. The app turns this into a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Locked;
impl std::fmt::Display for Locked {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("This PDF needs a password")
    }
}
impl std::error::Error for Locked {}

pub fn open(p: &Path, password: &str) -> Result<Document> {
    let load = |pw: &str| Document::load_with_options(p, LoadOptions { password: Some(pw.into()), ..Default::default() });
    let mut d = match load(password) {
        Ok(d) => d,
        Err(e) if e.to_string().to_lowercase().contains("password") || matches!(e, lopdf::Error::Decryption(_)) => return Err(anyhow!(Locked)),
        Err(e) => bail!("This PDF can not be read: {e}"),
    };
    if d.is_encrypted() && d.decrypt(password).is_err() {
        return Err(anyhow!(Locked));
    }
    let _ = d.trailer.remove(b"Encrypt");
    d.encryption_state = None;
    d.adjust_zero_pages();
    level(&mut d)?;
    Ok(d)
}

pub fn save(d: &mut Document, to: &Path) -> Result<()> {
    d.prune_objects();
    d.compress();
    let mut f = std::io::BufWriter::new(std::fs::File::create(to)?);
    d.save_with_options(&mut f, SaveOptions::builder().use_object_streams(true).use_xref_streams(true).compression_level(9).build())?;
    std::io::Write::flush(&mut f)?;
    Ok(())
}

fn inherited(d: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut at = d.get_dictionary(page).ok()?;
    for _ in 0..64 {
        if let Ok(v) = at.get(key) {
            return Some(v.clone());
        }
        at = d.get_dictionary(at.get(b"Parent").ok()?.as_reference().ok()?).ok()?;
    }
    None
}

/// Give every page its own copy of what it inherits, and put all of them in one list.
fn level(d: &mut Document) -> Result<()> {
    let pages: Vec<ObjectId> = d.page_iter().collect();
    if pages.is_empty() {
        bail!("There are no pages in this PDF");
    }
    for p in &pages {
        for k in [&b"Resources"[..], b"MediaBox", b"CropBox", b"Rotate"] {
            if let Some(v) = inherited(d, *p, k) {
                d.get_dictionary_mut(*p)?.set(k, v);
            }
        }
    }
    set_pages(d, &pages)
}

/// Make these the pages, in this order. A page may come up more than once.
fn set_pages(d: &mut Document, pages: &[ObjectId]) -> Result<()> {
    let root = d.new_object_id();
    let mut seen = HashSet::new();
    let mut kids = Vec::new();
    for p in pages {
        let id = if seen.insert(*p) { *p } else { let copy = d.get_object(*p)?.clone(); d.add_object(copy) };
        d.get_dictionary_mut(id)?.set("Parent", root);
        kids.push(Object::Reference(id));
    }
    let n = kids.len() as i64;
    d.objects.insert(root, dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => n }.into());
    d.catalog_mut()?.set("Pages", root);
    Ok(())
}

fn four(d: &Document, o: &Object) -> Option<[f32; 4]> {
    let (_, o) = d.dereference(o).ok()?;
    let v: Vec<f32> = o.as_array().ok()?.iter().filter_map(|v| d.dereference(v).ok()?.1.as_float().ok()).collect();
    let [a, b, c, e] = v[..] else { return None };
    Some([a.min(c), b.min(e), a.max(c), b.max(e)])
}

/// What is shown of a page, in points, and how it is turned.
fn page_box(d: &Document, page: ObjectId) -> ([f32; 4], i64) {
    let get = |k: &[u8]| d.get_dictionary(page).ok()?.get(k).ok().and_then(|o| four(d, o));
    let b = get(b"CropBox").or_else(|| get(b"MediaBox")).filter(|b| b[2] - b[0] > 1.0 && b[3] - b[1] > 1.0).unwrap_or([0.0, 0.0, 595.0, 842.0]);
    let r = d.get_dictionary(page).ok().and_then(|p| d.dereference(p.get(b"Rotate").ok()?).ok()?.1.as_i64().ok()).unwrap_or(0).rem_euclid(360);
    (b, r)
}

/// Size as it is seen.
fn seen(d: &Document, page: ObjectId) -> (f32, f32) {
    let (b, r) = page_box(d, page);
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    if r % 180 == 90 { (h, w) } else { (w, h) }
}

/// The matrix that brings a picture of the page as it is seen (0 to 1, from the top left) into its own space.
fn into_page(b: [f32; 4], r: i64, a: Area01) -> [f32; 6] {
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    let at = |x: f32, y: f32| match r {
        90 => (b[0] + y * w, b[1] + x * h),
        180 => (b[2] - x * w, b[1] + y * h),
        270 => (b[2] - y * w, b[3] - x * h),
        _ => (b[0] + x * w, b[3] - y * h),
    };
    let (o, x, y) = (at(a.0, a.1 + a.3), at(a.0 + a.2, a.1 + a.3), at(a.0, a.1));
    [x.0 - o.0, x.1 - o.1, y.0 - o.0, y.1 - o.1, o.0, o.1]
}
/// Left, top, width and height as shares of the page.
type Area01 = (f32, f32, f32, f32);

/// `1-3,5,last`, `odd`, `even`, `first`, `last`, `all`: page numbers from 0.
pub fn choose(t: &str, n: usize) -> Result<Vec<usize>> {
    let one = |t: &str| -> Result<usize> {
        let v = match t.trim() { "last" | "end" => n as i64, "first" => 1, t => t.parse::<i64>().map_err(|_| anyhow!("\"{t}\" is not a page"))? };
        let v = if v < 0 { n as i64 + 1 + v } else { v };
        if v < 1 || v > n as i64 { bail!("There is no page {t}, only {n}") } else { Ok(v as usize - 1) }
    };
    let mut out = Vec::new();
    for p in t.split([',', ';', ' ']).filter(|p| !p.is_empty()) {
        match p {
            "all" => out.extend(0..n),
            "odd" => out.extend((0..n).step_by(2)),
            "even" => out.extend((1..n).step_by(2)),
            p => match p.char_indices().skip(1).find(|c| c.1 == '-') {
                Some((i, _)) => {
                    let (a, b) = (one(&p[..i])?, if p[i + 1..].is_empty() { n - 1 } else { one(&p[i + 1..])? });
                    if a <= b { out.extend(a..=b) } else { out.extend((b..=a).rev()) }
                }
                None => out.push(one(p)?),
            },
        }
    }
    if out.is_empty() {
        bail!("Say which pages, such as 1-3,5");
    }
    Ok(out)
}

/// Do one step to a PDF. `None` when it is not one of these.
pub fn step(src: &Path, st: &Step, to: &To, password: &str, cx: Cx) -> Result<Option<Vec<PathBuf>>> {
    let a0 = st.arg(0);
    let dst = || to.file("pdf");
    let done = |mut d: Document| -> Result<Option<Vec<PathBuf>>> {
        let p = dst();
        save(&mut d, &p)?;
        Ok(Some(vec![p]))
    };
    Ok(match st.verb.as_str() {
        "compress" => Some(vec![compress(src, st, to, password, cx)?]),
        "pages" => return pages(src, st, to, password, cx).map(Some),
        "rotate" => {
            let mut d = open(src, password)?;
            let by = match a0 { "" | "right" => 90, "left" => 270, "half" => 180, t => bail!("Gyre does not know the direction \"{t}\"") };
            let all: Vec<ObjectId> = d.page_iter().collect();
            for i in choose(if st.arg(1).is_empty() { "all" } else { st.arg(1) }, all.len())? {
                let r = page_box(&d, all[i]).1;
                d.get_dictionary_mut(all[i])?.set("Rotate", (r + by) % 360);
            }
            return done(d);
        }
        "password" => {
            let mut d = open(src, password)?;
            match a0 {
                "remove" | "" => return done(d),
                _ => {
                    let pw = if a0 == "set" { st.arg(1) } else { a0 };
                    if pw.is_empty() {
                        bail!("Say which password to use");
                    }
                    let p = dst();
                    lock(&mut d, pw, &p)?;
                    Some(vec![p])
                }
            }
        }
        "stamp" => {
            let mut d = open(src, password)?;
            stamp(&mut d, st)?;
            return done(d);
        }
        "sign" | "overlay" => {
            let mut d = open(src, password)?;
            let img = pic::open(Path::new(a0)).map_err(|_| anyhow!("The picture for the page is not there"))?;
            let all: Vec<ObjectId> = d.page_iter().collect();
            let which = choose(if st.arg(1).is_empty() { "last" } else { st.arg(1) }, all.len())?;
            let id = picture(&mut d, &img)?;
            for i in which {
                let (w, h) = seen(&d, all[i]);
                let place = match parse_area(st.arg(2)) {
                    Some(a) => a,
                    None if st.verb == "overlay" => (0.0, 0.0, 1.0, 1.0),
                    // where one signs: low on the right
                    None => { let k = 0.28; let tall = k * w * img.height() as f32 / img.width() as f32 / h; (0.64, 0.93 - tall, k, tall) }
                };
                put(&mut d, all[i], id, place, None)?;
            }
            return done(d);
        }
        "gray" => Some(vec![gray(src, to, password, cx)?]),
        "flatten" if matches!(a0, "pictures" | "scan") => {
            // every page becomes one picture of itself
            let t = crate::Temp::new()?;
            let dpi = st.num_or(1, prefs::num("pdf.dpi").max(150.0)).clamp(50.0, 600.0) as f32;
            let mut all = Vec::new();
            let half = |f: f32| (cx.say)(f * 0.8);
            draw(src, password, dpi, Cx { say: &half, cancel: cx.cancel }, &mut |i, _, img| {
                let img = if a0 == "scan" { paint::scan(&img) } else { img };
                let p = t.0.join(format!("{i:05}.jpg"));
                std::fs::write(&p, exif::dots(&pic::jpg(&img, 88)?, dpi as u16))?;
                all.push(p);
                Ok(())
            })?;
            let sizes: Vec<(f32, f32)> = { let d = open(src, password)?; d.page_iter().map(|p| seen(&d, p)).collect() };
            let p = dst();
            picture_pages(&all, &sizes, &p)?;
            Some(vec![p])
        }
        "flatten" => {
            let mut d = open(src, password)?;
            flatten(&mut d)?;
            return done(d);
        }
        "clean" => {
            let mut d = open(src, password)?;
            clean(&mut d);
            return done(d);
        }
        "crop" => {
            let mut d = open(src, password)?;
            crop(&mut d, src, password, a0, cx)?;
            return done(d);
        }
        "pictures" => return pictures(src, st, to, password, cx).map(Some),
        "searchable" => Some(vec![searchable(src, to, password, cx)?]),
        "redact" => Some(vec![redact(src, st, to, password, cx)?]),
        "archive" => Some(vec![archive(src, to, password, cx)?]),
        "info" => {
            let mut d = open(src, password)?;
            // what is not named stays as it is
            let mut i = d.trailer.get(b"Info").ok().and_then(|i| d.dereference(i).ok()).and_then(|i| i.1.as_dict().ok()).cloned().unwrap_or_default();
            for a in &st.args {
                if let Some((k, v)) = a.split_once('=') {
                    let k = match k.to_lowercase().as_str() { "title" => "Title", "author" => "Author", "subject" => "Subject", "keywords" => "Keywords", _ => bail!("Gyre does not know the field \"{k}\"") };
                    if v.trim().is_empty() { i.remove(k.as_bytes()); } else { i.set(k, lopdf::text_string(v)); }
                }
            }
            let _ = d.catalog_mut()?.remove(b"Metadata");
            let id = d.add_object(i);
            d.trailer.set("Info", id);
            return done(d);
        }
        _ => None,
    })
}

/// `10,20,30,5` in percent of the page.
fn parse_area(t: &str) -> Option<Area01> {
    let v: Vec<f32> = t.split(',').filter_map(|v| number(v).map(|v| v as f32 / 100.0)).collect();
    let [x, y, w, h] = v[..] else { return None };
    (w > 0.0 && h > 0.0).then_some((x, y, w, h))
}

// ---------- pages ----------

fn pages(src: &Path, st: &Step, to: &To, password: &str, cx: Cx) -> Result<Vec<PathBuf>> {
    let mut d = open(src, password)?;
    let all: Vec<ObjectId> = d.page_iter().collect();
    let n = all.len();
    let rest = st.args.get(1..).unwrap_or_default().join(",");
    let one = |d: &mut Document, list: Vec<usize>| -> Result<Vec<PathBuf>> {
        if list.is_empty() {
            bail!("No page would be left");
        }
        set_pages(d, &list.iter().map(|i| all[*i]).collect::<Vec<_>>())?;
        let p = to.file("pdf");
        save(d, &p)?;
        Ok(vec![p])
    };
    match st.arg(0) {
        "keep" | "order" => one(&mut d, choose(&rest, n)?),
        "remove" => { let out: HashSet<usize> = choose(&rest, n)?.into_iter().collect(); one(&mut d, (0..n).filter(|i| !out.contains(i)).collect()) }
        "reverse" => one(&mut d, (0..n).rev().collect()),
        "odd" | "even" | "first" | "last" => one(&mut d, choose(st.arg(0), n)?),
        "double" => one(&mut d, (0..n).flat_map(|i| [i, i]).collect()),
        "empty" => {
            // drop pages that show nothing
            let p = Pages::from_bytes(&std::fs::read(src)?, password)?;
            let mut keep = Vec::new();
            for i in 0..n {
                cx.go_on()?;
                (cx.say)(i as f32 / n as f32);
                if ink(&p.draw(i as u32, 200)?).is_some() {
                    keep.push(i);
                }
            }
            if keep.len() == n {
                bail!("No page is empty");
            }
            one(&mut d, keep)
        }
        "split" | "" => {
            if n < 2 {
                bail!("This PDF has only one page");
            }
            let groups: Vec<Vec<usize>> = match (st.arg(1), number(st.arg(1))) {
                ("", _) => (0..n).map(|i| vec![i]).collect(),
                ("half", _) => vec![(0..n.div_ceil(2)).collect(), (n.div_ceil(2)..n).collect()],
                // `split 3 parts` makes that many files of about the same length
                (_, Some(k)) if st.arg(2).starts_with("part") => { let k = (k as usize).clamp(2, n); (0..k).map(|i| (i * n / k..(i + 1) * n / k).collect()).collect() }
                (_, Some(k)) if st.args.len() == 2 => (0..n).collect::<Vec<_>>().chunks(k.max(1.0) as usize).map(<[_]>::to_vec).collect(),
                // `split 1-3 4-9` makes one file for each part
                _ => st.args[1..].iter().map(|a| choose(a, n)).collect::<Result<_>>()?,
            };
            let dir = to.folder("pages")?;
            let wide = n.to_string().len();
            let total = groups.len();
            for (k, g) in groups.iter().enumerate() {
                cx.go_on()?;
                (cx.say)(k as f32 / total as f32);
                let mut part = d.clone();
                set_pages(&mut part, &g.iter().map(|i| all[*i]).collect::<Vec<_>>())?;
                let _ = part.catalog_mut()?.remove(b"Outlines");
                let name = if g.len() == 1 { format!("{} {:0wide$}", to.stem, g[0] + 1) } else { format!("{} {:0wide$}-{:0wide$}", to.stem, g[0] + 1, g[g.len() - 1] + 1) };
                save(&mut part, &crate::free_name(&dir, &name, "pdf"))?;
            }
            Ok(vec![dir])
        }
        "booklet" => {
            // folded in the middle, the pages come in the right order
            let empty = { let b = page_box(&d, all[0]).0; d.add_object(dictionary! { "Type" => "Page", "MediaBox" => b.iter().map(|v| real(*v)).collect::<Vec<_>>(), "Resources" => dictionary! {}, "Contents" => Object::Array(vec![]) }) };
            let m = n.div_ceil(4) * 4;
            let get = |i: usize| all.get(i).copied().unwrap_or(empty);
            let order: Vec<ObjectId> = (0..m / 4).flat_map(|k| { let (a, b) = (k * 2, m - 1 - k * 2); [get(b), get(a), get(a + 1), get(b - 1)] }).collect();
            sheets(&mut d, &order, 2)?;
            let p = to.file("pdf");
            save(&mut d, &p)?;
            Ok(vec![p])
        }
        "two" | "four" | "sheet" => {
            let per = match st.arg(0) { "two" => 2, "four" => 4, _ => st.num_or(1, 6.0) as usize };
            if !matches!(per, 2 | 4 | 6 | 8 | 9 | 16) { bail!("A sheet holds 2, 4, 6, 8, 9 or 16 pages") }
            sheets(&mut d, &all, per)?;
            let p = to.file("pdf");
            save(&mut d, &p)?;
            Ok(vec![p])
        }
        "a4" | "letter" => {
            sheets_of(&mut d, &all, 1, if st.arg(0) == "a4" { (595.28, 841.89) } else { (612.0, 792.0) }, 0.0)?;
            let p = to.file("pdf");
            save(&mut d, &p)?;
            Ok(vec![p])
        }
        t => bail!("Gyre does not know the page step \"{t}\""),
    }
}

/// A page as something that can be drawn on another page.
fn as_form(d: &mut Document, page: ObjectId) -> Result<ObjectId> {
    let (b, _) = page_box(d, page);
    let data = d.get_page_content(page);
    let res = d.get_dictionary(page)?.get(b"Resources").cloned().unwrap_or_else(|_| Object::Dictionary(Dictionary::new()));
    Ok(d.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => b.iter().map(|v| real(*v)).collect::<Vec<_>>(), "Resources" => res }, data)))
}

fn sheets(d: &mut Document, all: &[ObjectId], per: usize) -> Result<()> {
    let (w, h) = seen(d, all[0]);
    // two upright pages side by side make a sheet that lies down
    let size = if matches!(per, 2 | 6 | 8) { (h, w) } else { (w, h) };
    sheets_of(d, all, per, size, 0.02)
}

fn sheets_of(d: &mut Document, all: &[ObjectId], per: usize, size: (f32, f32), gap: f32) -> Result<()> {
    let mut out = Vec::new();
    for group in all.chunks(per) {
        let (mut sw, mut sh) = size;
        if per == 1 {
            let (w, h) = seen(d, group[0]);
            if (w > h) != (sw > sh) {
                std::mem::swap(&mut sw, &mut sh);
            }
        }
        let (cols, rows) = match per { 1 => (1.0, 1.0), 2 if sw > sh => (2.0, 1.0), 2 => (1.0, 2.0), 4 => (2.0, 2.0), 6 if sw > sh => (3.0, 2.0), 6 => (2.0, 3.0), 8 if sw > sh => (4.0, 2.0), 8 => (2.0, 4.0), 9 => (3.0, 3.0), _ => (4.0, 4.0) };
        let g = sw.min(sh) * gap;
        let (cw, ch) = ((sw - g * (cols + 1.0)) / cols, (sh - g * (rows + 1.0)) / rows);
        let (mut c, mut names) = (String::new(), Dictionary::new());
        for (k, p) in group.iter().enumerate() {
            let (b, r) = page_box(d, *p);
            let (w, h) = seen(d, *p);
            let s = (cw / w).min(ch / h);
            let (col, row) = ((k as f32) % cols, (k as f32 / cols).floor());
            let (x, y) = (g + col * (cw + g) + (cw - w * s) / 2.0, sh - g - row * (ch + g) - ch + (ch - h * s) / 2.0);
            // turn the page upright, then move and scale it
            let m = match r {
                90 => [0.0, -s, s, 0.0, x - b[1] * s, y + b[2] * s],
                180 => [-s, 0.0, 0.0, -s, x + b[2] * s, y + b[3] * s],
                270 => [0.0, s, -s, 0.0, x + b[3] * s, y - b[0] * s],
                _ => [s, 0.0, 0.0, s, x - b[0] * s, y - b[1] * s],
            };
            let f = as_form(d, *p)?;
            names.set(format!("P{k}"), f);
            c += &format!("q {} cm /P{k} Do Q\n", m.map(|v| format!("{v:.5}")).join(" "));
        }
        let c = d.add_object(Stream::new(dictionary! {}, c.into_bytes()));
        out.push(d.add_object(dictionary! { "Type" => "Page", "MediaBox" => vec![0.into(), 0.into(), real(sw), real(sh)], "Resources" => dictionary! { "XObject" => names }, "Contents" => c }));
    }
    set_pages(d, &out)
}

/// One PDF out of several, with a bookmark for each.
pub fn join(files: &[PathBuf], dst: &Path, cx: Cx) -> Result<()> {
    let mut all = Document::with_version("1.7");
    let mut kids = Vec::new();
    let mut marks = Vec::new();
    let mut fields = Vec::new();
    let mut form: Option<Dictionary> = None;
    for (i, f) in files.iter().enumerate() {
        cx.go_on()?;
        (cx.say)(i as f32 / files.len() as f32);
        let mut d = open(f, "").with_context(|| format!("{} did not work", f.file_name().unwrap_or_default().to_string_lossy()))?;
        d.renumber_objects_with(all.max_id + 1);
        all.max_id = d.max_id;
        let own: Vec<ObjectId> = d.page_iter().collect();
        marks.push((crate::stem(f), own[0]));
        kids.extend(own);
        let form_of = d.catalog().ok().and_then(|c| c.get(b"AcroForm").ok()).and_then(|a| d.dereference(a).ok()).and_then(|a| a.1.as_dict().ok()).cloned();
        if let Some(a) = form_of {
            if let Some(v) = a.get(b"Fields").ok().and_then(|v| d.dereference(v).ok()).and_then(|v| v.1.as_array().ok()) {
                fields.extend(v.clone());
            }
            form.get_or_insert(a);
        }
        all.objects.extend(d.objects);
    }
    let pages = all.new_object_id();
    let mut root = dictionary! { "Type" => "Catalog", "Pages" => pages };
    if let Some(mut f) = form {
        f.set("Fields", fields);
        root.set("AcroForm", all.add_object(f));
    }
    if marks.len() > 1 {
        let top = all.new_object_id();
        let ids: Vec<ObjectId> = marks.iter().map(|_| all.new_object_id()).collect();
        for (i, (name, page)) in marks.iter().enumerate() {
            let mut m = dictionary! { "Title" => lopdf::text_string(name), "Parent" => top, "Dest" => vec![Object::Reference(*page), "Fit".into()] };
            if i > 0 { m.set("Prev", ids[i - 1]); }
            if i + 1 < ids.len() { m.set("Next", ids[i + 1]); }
            all.objects.insert(ids[i], m.into());
        }
        all.objects.insert(top, dictionary! { "Type" => "Outlines", "First" => ids[0], "Last" => ids[ids.len() - 1], "Count" => ids.len() as i64 }.into());
        root.set("Outlines", top);
    }
    let root = all.add_object(root);
    all.trailer.set("Root", root);
    set_pages(&mut all, &kids)?;
    same_once(&mut all);
    save(&mut all, dst)
}

// ---------- pictures in and out ----------

/// Add a picture to the file, with its see-through parts.
fn picture(d: &mut Document, img: &DynamicImage) -> Result<ObjectId> {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let px = img.to_rgba8();
    let soft = px.pixels().any(|p| p[3] < 255);
    let rgb: Vec<u8> = px.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut dict = dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w, "Height" => h, "BitsPerComponent" => 8, "ColorSpace" => "DeviceRGB" };
    if soft {
        let a: Vec<u8> = px.pixels().map(|p| p[3]).collect();
        let mut m = Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w, "Height" => h, "BitsPerComponent" => 8, "ColorSpace" => "DeviceGray" }, a);
        m.compress()?;
        dict.set("SMask", d.add_object(m));
    }
    let mut s = Stream::new(dict, rgb);
    s.compress()?;
    Ok(d.add_object(s))
}

fn jpeg(d: &mut Document, data: Vec<u8>, w: u32, h: u32, gray: bool) -> ObjectId {
    d.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "BitsPerComponent" => 8, "ColorSpace" => if gray { "DeviceGray" } else { "DeviceRGB" }, "Filter" => "DCTDecode" }, data).with_compression(false))
}

/// Draw something on top of a page, at a place given as shares of what is seen.
fn put(d: &mut Document, page: ObjectId, what: ObjectId, at: Area01, clear: Option<f32>) -> Result<()> {
    let (b, r) = page_box(d, page);
    let m = into_page(b, r, at).map(|v| format!("{v:.4}")).join(" ");
    let name = format!("Gy{}", what.0);
    let gs = clear.map(|a| (format!("Gg{}", (a * 100.0) as u32), d.add_object(dictionary! { "Type" => "ExtGState", "ca" => a, "CA" => a })));
    add_resource(d, page, "XObject", &name, what)?;
    let mut c = String::from("q ");
    if let Some((n, id)) = &gs {
        add_resource(d, page, "ExtGState", n, *id)?;
        c += &format!("/{n} gs ");
    }
    c += &format!("{m} cm /{name} Do Q\n");
    on_top(d, page, c.into_bytes())
}

/// Add drawing instructions after the ones of the page, which may have left things turned or clipped.
fn on_top(d: &mut Document, page: ObjectId, c: Vec<u8>) -> Result<()> {
    let old = d.get_page_contents(page);
    let a = d.add_object(Stream::new(dictionary! {}, b"q\n".to_vec()));
    let b = d.add_object(Stream::new(dictionary! {}, [b"\nQ\n".to_vec(), c].concat()));
    let list: Vec<Object> = std::iter::once(a).chain(old).chain([b]).map(Object::Reference).collect();
    d.get_dictionary_mut(page)?.set("Contents", list);
    Ok(())
}

fn add_resource(d: &mut Document, page: ObjectId, kind: &str, name: &str, id: ObjectId) -> Result<()> {
    // pages often share their resources, so each gets its own copy first
    let res = d.get_dictionary(page)?.get(b"Resources").ok().and_then(|r| d.dereference(r).ok()).and_then(|r| r.1.as_dict().ok()).cloned().unwrap_or_default();
    let mut group = res.get(kind.as_bytes()).ok().and_then(|r| d.dereference(r).ok()).and_then(|r| r.1.as_dict().ok()).cloned().unwrap_or_default();
    group.set(name, id);
    let mut res = res;
    res.set(kind, group);
    d.get_dictionary_mut(page)?.set("Resources", res);
    Ok(())
}

/// A picture of the file as pixels. `None` for kinds that are better left alone.
fn pixels(d: &Document, s: &Stream) -> Option<DynamicImage> {
    let num = |k: &[u8]| d.dereference(s.dict.get(k).ok()?).ok()?.1.as_i64().ok();
    let (w, h) = (num(b"Width")? as u32, num(b"Height")? as u32);
    if w == 0 || h == 0 || w as u64 * h as u64 > 400_000_000 || s.dict.get(b"ImageMask").is_ok_and(|m| m.as_bool().unwrap_or(false)) {
        return None;
    }
    let filters = s.filters().unwrap_or_default();
    let cs = s.dict.get(b"ColorSpace").ok().and_then(|c| d.dereference(c).ok()).map(|c| c.1);
    let parts = |o: &Object| -> usize {
        match o {
            Object::Name(n) => match n.as_slice() { b"DeviceRGB" | b"CalRGB" | b"RGB" => 3, b"DeviceGray" | b"CalGray" | b"G" => 1, b"DeviceCMYK" | b"CMYK" => 4, _ => 0 },
            Object::Array(a) => match a.first().and_then(|n| n.as_name().ok()) {
                Some(b"ICCBased") => a.get(1).and_then(|r| d.dereference(r).ok()).and_then(|r| r.1.as_stream().ok()).and_then(|s| s.dict.get(b"N").ok()?.as_i64().ok()).unwrap_or(0) as usize,
                Some(b"CalRGB") => 3,
                Some(b"CalGray") => 1,
                _ => 0,
            },
            _ => 0,
        }
    };
    let n = cs.map_or(0, parts);
    match filters.as_slice() {
        [b"DCTDecode"] if n == 3 || n == 1 || n == 0 => {
            let img = image::load_from_memory_with_format(&s.content, image::ImageFormat::Jpeg).ok()?;
            Some(if n == 1 { DynamicImage::ImageLuma8(img.to_luma8()) } else { img })
        }
        [b"JPXDecode"] => pic::decode_jp2(&s.content).ok(),
        [] | [b"FlateDecode"] | [b"LZWDecode"] if num(b"BitsPerComponent") == Some(8) => {
            let data = s.get_plain_content().ok()?;
            let want = w as usize * h as usize;
            match (n, cs) {
                (3, _) if data.len() >= want * 3 => RgbImage::from_raw(w, h, data[..want * 3].to_vec()).map(DynamicImage::ImageRgb8),
                (1, _) if data.len() >= want => GrayImage::from_raw(w, h, data[..want].to_vec()).map(DynamicImage::ImageLuma8),
                (0, Some(Object::Array(a))) if a.first().and_then(|n| n.as_name().ok()) == Some(b"Indexed") && data.len() >= want => {
                    let base = d.dereference(a.get(1)?).ok().map(|b| parts(b.1))?;
                    let table = match d.dereference(a.get(3)?).ok()?.1 { Object::String(t, _) => t.clone(), Object::Stream(t) => t.get_plain_content().ok()?, _ => return None };
                    let at = |i: u8| -> Option<[u8; 3]> { let i = i as usize * base; match base { 3 => Some([*table.get(i)?, *table.get(i + 1)?, *table.get(i + 2)?]), 1 => Some([*table.get(i)?; 3]), _ => None } };
                    let mut o = RgbImage::new(w, h);
                    for (p, i) in o.pixels_mut().zip(&data) {
                        p.0 = at(*i)?;
                    }
                    Some(DynamicImage::ImageRgb8(o))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Every picture of the file, with the largest size any page could show it at.
fn shown(d: &Document) -> HashMap<ObjectId, f32> {
    let mut all = HashMap::new();
    for p in d.page_iter() {
        let (w, h) = seen(d, p);
        let mut todo: Vec<Dictionary> = d.get_dictionary(p).ok().and_then(|p| p.get(b"Resources").ok()).and_then(|r| d.dereference(r).ok()).and_then(|r| r.1.as_dict().ok()).cloned().into_iter().collect();
        let mut forms = HashSet::new();
        while let Some(r) = todo.pop() {
            let Some(x) = r.get(b"XObject").ok().and_then(|x| d.dereference(x).ok()).and_then(|x| x.1.as_dict().ok()) else { continue };
            for (_, o) in x.iter() {
                let Ok(id) = o.as_reference() else { continue };
                let Some(s) = d.get_object(id).ok().and_then(|o| o.as_stream().ok()) else { continue };
                match s.dict.get(b"Subtype").and_then(|n| n.as_name()) {
                    Ok(b"Image") => { let e = all.entry(id).or_insert(0f32); *e = e.max(w.max(h)); }
                    Ok(b"Form") if forms.insert(id) => todo.extend(s.dict.get(b"Resources").ok().and_then(|r| d.dereference(r).ok()).and_then(|r| r.1.as_dict().ok()).cloned()),
                    _ => {}
                }
            }
        }
    }
    all
}

/// Make the pictures in the file smaller. Says how many changed.
fn shrink(d: &mut Document, dpi: f32, quality: u8, cx: Cx) -> Result<usize> {
    let all: Vec<(ObjectId, f32)> = shown(d).into_iter().collect();
    let done = std::sync::atomic::AtomicUsize::new(0);
    let new: Vec<(ObjectId, Vec<u8>, u32, u32, bool, Option<(ObjectId, Vec<u8>)>)> = all.par_iter().filter_map(|(id, side)| {
        let k = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        (cx.say)(k as f32 / all.len() as f32);
        if cx.cancel.is_cancelled() {
            return None;
        }
        let s = d.get_object(*id).ok()?.as_stream().ok()?;
        let img = pixels(d, s)?;
        let most = (side / 72.0 * dpi).max(64.0);
        let long = img.width().max(img.height()) as f32;
        let img = if long > most * 1.1 { img.resize((img.width() as f32 * most / long).round().max(1.0) as u32, (img.height() as f32 * most / long).round().max(1.0) as u32, image::imageops::FilterType::CatmullRom) } else { img };
        let gray = matches!(img, DynamicImage::ImageLuma8(_));
        let data = pic::jpg(&img, quality).ok()?;
        // drawings with few colours are often smaller as they were
        if data.len() as f64 > s.content.len() as f64 * 0.92 {
            return None;
        }
        let mask = s.dict.get(b"SMask").ok().and_then(|m| m.as_reference().ok()).and_then(|m| {
            let ms = d.get_object(m).ok()?.as_stream().ok()?;
            let g = pixels(d, ms)?;
            (g.width() > img.width()).then(|| (m, g.resize_exact(img.width(), img.height(), image::imageops::FilterType::Triangle).to_luma8().into_raw()))
        });
        Some((*id, data, img.width(), img.height(), gray, mask))
    }).collect();
    cx.go_on()?;
    let n = new.len();
    for (id, data, w, h, gray, mask) in new {
        let s = d.get_object_mut(id)?.as_stream_mut()?;
        for k in [&b"DecodeParms"[..], b"Decode", b"Filter", b"Intent"] {
            s.dict.remove(k);
        }
        s.dict.set("Width", w as i64);
        s.dict.set("Height", h as i64);
        s.dict.set("BitsPerComponent", 8);
        s.dict.set("ColorSpace", if gray { "DeviceGray" } else { "DeviceRGB" });
        s.set_content(data);
        s.dict.set("Filter", "DCTDecode");
        s.allows_compression = false;
        if let Some((m, data)) = mask {
            let s = d.get_object_mut(m)?.as_stream_mut()?;
            s.dict.remove(b"DecodeParms");
            s.dict.remove(b"Filter");
            s.dict.set("Width", w as i64);
            s.dict.set("Height", h as i64);
            s.set_plain_content(data);
            s.compress()?;
        }
    }
    Ok(n)
}

/// Keep one copy of streams that are there several times.
fn same_once(d: &mut Document) {
    use sha2::Digest;
    let mut first: HashMap<[u8; 32], ObjectId> = HashMap::new();
    let mut twin: HashMap<ObjectId, ObjectId> = HashMap::new();
    for (id, o) in &d.objects {
        if let Object::Stream(s) = o {
            if s.content.len() < 256 {
                continue;
            }
            let mut h = sha2::Sha256::new();
            h.update(format!("{:?}", s.dict));
            h.update(&s.content);
            match first.entry(h.finalize().into()) {
                std::collections::hash_map::Entry::Occupied(e) => { twin.insert(*id, *e.get()); }
                std::collections::hash_map::Entry::Vacant(e) => { e.insert(*id); }
            }
        }
    }
    if !twin.is_empty() {
        d.traverse_objects(|o| if let Object::Reference(r) = o { if let Some(t) = twin.get(r) { *r = *t; } });
    }
}

fn compress(src: &Path, st: &Step, to: &To, password: &str, cx: Cx) -> Result<PathBuf> {
    let max = st.num(0).filter(|m| *m > 1000.0);
    let dst = to.file("pdf");
    let go = |dpi: f32, q: u8, strip: bool, say: &(dyn Fn(f32) + Sync)| -> Result<u64> {
        let mut d = open(src, password)?;
        shrink(&mut d, dpi, q, Cx { say, cancel: cx.cancel })?;
        same_once(&mut d);
        if strip {
            // what no reader shows
            for o in d.objects.values_mut() {
                let dict = match o { Object::Dictionary(d) => d, Object::Stream(s) => &mut s.dict, _ => continue };
                for k in [&b"PieceInfo"[..], b"Thumb", b"Metadata", b"StructParents"] {
                    dict.remove(k);
                }
            }
            let c = d.catalog_mut()?;
            c.remove(b"StructTreeRoot");
            c.remove(b"MarkInfo");
        }
        save(&mut d, &dst)?;
        Ok(std::fs::metadata(&dst)?.len())
    };
    let Some(max) = max else {
        match st.arg(0) {
            "light" => go(220.0, 84, false, cx.say)?,
            "strong" => go(96.0, 48, true, cx.say)?,
            "lossless" => { let mut d = open(src, password)?; same_once(&mut d); save(&mut d, &dst)?; 0 }
            _ => go(150.0, 70, false, cx.say)?,
        };
        return Ok(dst);
    };
    if std::fs::metadata(src)?.len() as f64 <= max && password.is_empty() {
        std::fs::copy(src, &dst)?;
        return Ok(dst);
    }
    let tries = [(200.0, 80), (150.0, 68), (120.0, 55), (96.0, 44), (72.0, 34), (54.0, 26)];
    for (i, (dpi, q)) in tries.iter().enumerate() {
        let say = |f: f32| (cx.say)((i as f32 + f) / 9.0);
        if go(*dpi, *q, i > 1, &say)? as f64 <= max {
            return Ok(dst);
        }
    }
    // what is left is not pictures: redraw the pages
    for (i, (dpi, q)) in [(110.0, 45), (80.0, 32), (60.0, 24)].into_iter().enumerate() {
        let say = |f: f32| (cx.say)((6.0 + i as f32 + f) / 9.0);
        let mut d = redraw(src, password, dpi, q, false, &|_| true, &|_, i| Ok(i), Cx { say: &say, cancel: cx.cancel })?;
        save(&mut d, &dst)?;
        if std::fs::metadata(&dst)?.len() as f64 <= max {
            return Ok(dst);
        }
    }
    let _ = std::fs::remove_file(&dst);
    bail!("This PDF can not be made that small")
}

/// Turn some pages into pictures of themselves, keeping their words findable.
#[allow(clippy::too_many_arguments)]
fn redraw(src: &Path, password: &str, dpi: f32, q: u8, gray: bool, which: &dyn Fn(usize) -> bool, change: &dyn Fn(usize, DynamicImage) -> Result<DynamicImage>, cx: Cx) -> Result<Document> {
    let mut d = open(src, password)?;
    let p = Pages::from_bytes(&std::fs::read(src)?, password)?;
    let all: Vec<ObjectId> = d.page_iter().collect();
    for (i, id) in all.iter().enumerate() {
        cx.go_on()?;
        (cx.say)(i as f32 / all.len() as f32);
        if !which(i) {
            continue;
        }
        let img = change(i, p.draw_at(i as u32, dpi)?)?;
        let img = if gray { DynamicImage::ImageLuma8(img.to_luma8()) } else { img };
        let (w, h) = seen(&d, *id);
        let x = jpeg(&mut d, pic::jpg(&img, q)?, img.width(), img.height(), gray);
        let page = d.get_dictionary_mut(*id)?;
        for k in [&b"Annots"[..], b"Rotate", b"CropBox", b"Group", b"TrimBox", b"BleedBox", b"ArtBox"] {
            page.remove(k);
        }
        page.set("MediaBox", vec![0.into(), 0.into(), real(w), real(h)]);
        page.set("Resources", dictionary! { "XObject" => dictionary! { "Im" => x } });
        let c = d.add_object(Stream::new(dictionary! {}, format!("q {w:.3} 0 0 {h:.3} 0 0 cm /Im Do Q").into_bytes()));
        d.get_dictionary_mut(*id)?.set("Contents", c);
    }
    Ok(d)
}

/// One page for each picture.
pub fn from_pictures(files: &[PathBuf], dst: &Path, page: &str, cx: Cx) -> Result<()> {
    let mut d = Document::with_version("1.7");
    let mut ids = Vec::new();
    for (i, f) in files.iter().enumerate() {
        cx.go_on()?;
        (cx.say)(i as f32 / files.len() as f32);
        // scans come with many pages in one file
        for img in pic::open_all(f)? {
            ids.push(picture_page(&mut d, &img, page, (files.len() == 1).then_some(f).map(|f| f.as_path()))?);
        }
    }
    let root = d.add_object(dictionary! { "Type" => "Catalog" });
    d.trailer.set("Root", root);
    set_pages(&mut d, &ids)?;
    save(&mut d, dst)
}

/// One picture for each page, each page as large as it is told in points.
fn picture_pages(files: &[PathBuf], sizes: &[(f32, f32)], dst: &Path) -> Result<()> {
    let mut d = Document::with_version("1.7");
    let mut ids = Vec::new();
    for (f, s) in files.iter().zip(sizes) { ids.push(picture_page(&mut d, &pic::open(f)?, &format!("{}x{}", s.0, s.1), None)?); }
    let root = d.add_object(dictionary! { "Type" => "Catalog" });
    d.trailer.set("Root", root);
    set_pages(&mut d, &ids)?;
    save(&mut d, dst)
}

fn real(v: f32) -> Object {
    Object::Real(v as _)
}

fn picture_page(d: &mut Document, img: &DynamicImage, page: &str, _src: Option<&Path>) -> Result<ObjectId> {
    let img = &gyre_engines::native::flatten(img.clone());
    let (w, h) = (img.width() as f32, img.height() as f32);
    let exact = page.split_once('x').and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?)));
    let (mut pw, mut ph) = match page { "a4" => (595.28, 841.89), "letter" => (612.0, 792.0), "a3" => (841.89, 1190.55), "a5" => (419.53, 595.28), "legal" => (612.0, 1008.0), _ => exact.unwrap_or_default() };
    let edge = if pw > 0.0 && exact.is_none() { 28.0 } else { 0.0 };
    if pw == 0.0 {
        // 150 dots per inch, and never larger than a page can be
        let k = (72.0f32 / 150.0).min(14_000.0 / w.max(h));
        (pw, ph) = (w * k, h * k);
    } else if exact.is_none() && w > h {
        std::mem::swap(&mut pw, &mut ph);
    }
    let k = ((pw - edge * 2.0) / w).min((ph - edge * 2.0) / h);
    let j = pic::jpg(img, 90)?;
    let flat = { let mut s = Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "BitsPerComponent" => 8, "ColorSpace" => "DeviceRGB" }, img.to_rgb8().into_raw()); s.compress()?; s };
    // screenshots stay exact when that costs next to nothing
    let x = if flat.content.len() < j.len() * 5 / 4 { d.add_object(flat) } else { jpeg(d, j, img.width(), img.height(), false) };
    let c = d.add_object(Stream::new(dictionary! {}, format!("q {:.3} 0 0 {:.3} {:.3} {:.3} cm /Im Do Q", w * k, h * k, (pw - w * k) / 2.0, (ph - h * k) / 2.0).into_bytes()));
    Ok(d.add_object(dictionary! { "Type" => "Page", "MediaBox" => vec![0.into(), 0.into(), real(pw), real(ph)], "Resources" => dictionary! { "XObject" => dictionary! { "Im" => x } }, "Contents" => c }))
}

fn pictures(src: &Path, st: &Step, to: &To, password: &str, cx: Cx) -> Result<Vec<PathBuf>> {
    let _ = st;
    let d = open(src, password)?;
    let mut all: Vec<(ObjectId, f32)> = shown(&d).into_iter().collect();
    all.sort_by_key(|a| a.0);
    let dir = to.folder("pictures")?;
    let mut n = 0;
    for (i, (id, _)) in all.iter().enumerate() {
        cx.go_on()?;
        (cx.say)(i as f32 / all.len().max(1) as f32);
        let s = d.get_object(*id)?.as_stream()?;
        let name = |e: &str| dir.join(format!("{} {:03}.{e}", to.stem, n + 1));
        let mask = s.dict.get(b"SMask").ok().and_then(|m| m.as_reference().ok()).and_then(|m| pixels(&d, d.get_object(m).ok()?.as_stream().ok()?));
        match (s.filters().unwrap_or_default().as_slice(), &mask) {
            ([b"DCTDecode"], None) => std::fs::write(name("jpg"), &s.content)?,
            ([b"JPXDecode"], None) => std::fs::write(name("jp2"), &s.content)?,
            _ => {
                let Some(img) = pixels(&d, s) else { continue };
                let img = match mask {
                    Some(m) => {
                        let m = m.resize_exact(img.width(), img.height(), image::imageops::FilterType::Triangle).to_luma8();
                        let mut o = img.to_rgba8();
                        o.pixels_mut().zip(m.pixels()).for_each(|(p, m)| p[3] = m[0]);
                        DynamicImage::ImageRgba8(o)
                    }
                    None => img,
                };
                img.save(name("png"))?;
            }
        }
        n += 1;
    }
    if n == 0 {
        let _ = std::fs::remove_dir(&dir);
        bail!("There are no pictures in this PDF");
    }
    Ok(vec![dir])
}

// ---------- stamps ----------

/// Words that Helvetica can write, in the encoding PDF expects.
fn latin(t: &str) -> Option<Vec<u8>> {
    let (b, _, bad) = encoding_rs::WINDOWS_1252.encode(t);
    (!bad).then(|| b.iter().flat_map(|c| if matches!(c, b'(' | b')' | b'\\') { vec![b'\\', *c] } else { vec![*c] }).collect())
}

fn helvetica(d: &mut Document, bold: bool) -> ObjectId {
    d.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => if bold { "Helvetica-Bold" } else { "Helvetica" }, "Encoding" => "WinAnsiEncoding" })
}

/// How wide Helvetica writes something, at size 1.
pub fn width(t: &str) -> f32 {
    t.chars().map(|c| match c {
        'i' | 'j' | 'l' | '\'' | '|' => 0.222,
        ' ' | '.' | ',' | ':' | ';' | '/' | '\\' | '!' | 'I' | 'f' | 't' | '[' | ']' => 0.278,
        '(' | ')' | '-' | 'r' => 0.333,
        'c' | 'k' | 's' | 'v' | 'x' | 'y' | 'z' | 'J' => 0.5,
        'w' | 'C' | 'D' | 'H' | 'N' | 'R' | 'U' => 0.722,
        'A' | 'B' | 'E' | 'K' | 'P' | 'S' | 'V' | 'X' | 'Y' | '&' => 0.667,
        'F' | 'T' | 'Z' => 0.611,
        'G' | 'O' | 'Q' => 0.778,
        'm' | 'M' => 0.833,
        'W' => 0.944,
        c if c as u32 > 0x2e80 => 1.0,
        _ => 0.556,
    }).sum()
}

/// `stamp text "Draft"`, `stamp numbers`, `stamp picture logo.png`, with `size=`, `clear=`, `colour=`, `at=` and `pages=`.
fn stamp(d: &mut Document, st: &Step) -> Result<()> {
    let opt = |k: &str| st.args.iter().find_map(|a| a.strip_prefix(&format!("{k}=")));
    let all: Vec<ObjectId> = d.page_iter().collect();
    let which = choose(opt("pages").unwrap_or("all"), all.len())?;
    let clear = opt("clear").and_then(number).map(|v| (v as f32 / 100.0).clamp(0.02, 1.0));
    match st.arg(0) {
        "numbers" => {
            let font = helvetica(d, false);
            // `1`, `1/9` or `Page 1`
            let how = st.arg(1);
            let first = opt("from").and_then(number).unwrap_or(1.0) as usize;
            for (k, i) in which.iter().enumerate() {
                let page = all[*i];
                let (n, last) = (k + first, which.len() + first - 1);
                let t = match how { "of" | "1/9" => format!("{n} / {last}"), "page" => format!("Page {n}"), _ => n.to_string() };
                let (w, h) = seen(d, page);
                let size = (w.min(h) * 0.018).clamp(7.0, 16.0);
                let wide = width(&t) * size;
                let x = match opt("at").unwrap_or("bottom") { a if a.contains("left") => w * 0.06, a if a.contains("right") => w * 0.94 - wide, _ => (w - wide) / 2.0 };
                let y = if opt("at").is_some_and(|a| a.contains("top")) { h * 0.955 } else { h * 0.032 };
                words(d, page, font, &latin(&t).unwrap_or_default(), size, x, y, 0.0, [0.25; 3], None)?;
            }
        }
        "picture" => {
            let img = pic::open(Path::new(st.arg(1))).map_err(|_| anyhow!("The picture for the stamp is not there"))?;
            let id = picture(d, &img)?;
            let k = opt("size").and_then(number).unwrap_or(40.0) as f32 / 100.0;
            for i in which {
                let (w, h) = seen(d, all[i]);
                let tall = k * w * img.height() as f32 / img.width() as f32 / h;
                let (x, y) = corner(opt("at").unwrap_or("middle"), k, tall);
                put(d, all[i], id, (x, y, k, tall), Some(clear.unwrap_or(0.35)))?;
            }
        }
        t => {
            let t = if t == "text" || t.is_empty() { st.arg(1) } else { t };
            if t.trim().is_empty() {
                bail!("Say what to write on the pages");
            }
            let c = opt("colour").and_then(paint::colour).unwrap_or([0.5; 3]);
            let font = helvetica(d, true);
            let plain = latin(t);
            let drawn = if plain.is_none() {
                // other scripts are drawn as a picture
                let l = crate::svg::Letters { font: "Segoe UI".into(), size: 160.0, weight: 700, fill: format!("#{:02x}{:02x}{:02x}", (c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8), edge: None };
                let w = (l.width(t) + 40.0).ceil() as u32;
                let s = format!("{}{}</svg>", crate::svg::open(w, 230), l.lines(&[t.to_string()], w as f32 / 2.0, 10.0, "middle"));
                let img = DynamicImage::ImageRgba8(crate::svg::draw(&s, w, 230)?);
                Some((picture(d, &img)?, w as f32 / 230.0))
            } else {
                None
            };
            for i in which {
                let (w, h) = seen(d, all[i]);
                let across = opt("at").is_none_or(|a| a == "across");
                let long = if across { (w * w + h * h).sqrt() * 0.62 } else { w * 0.3 };
                let size = opt("size").and_then(number).map(|v| v as f32).unwrap_or((long / width(t).max(0.5) / 1.06).min(h * 0.18));
                match (&plain, &drawn) {
                    (Some(b), _) => {
                        let wide = width(t) * size * 1.06;
                        let turn = if across { (h / w).atan() } else { 0.0 };
                        let (x, y) = if across { (w / 2.0 - turn.cos() * wide / 2.0 + turn.sin() * size * 0.35, h / 2.0 - turn.sin() * wide / 2.0 - turn.cos() * size * 0.35) } else { let (x, y) = corner(opt("at").unwrap_or(""), wide / w, size / h); (x * w, h - (y * h + size * 0.8)) };
                        words(d, all[i], font, b, size, x, y, turn, c, Some(clear.unwrap_or(0.16)))?;
                    }
                    (_, Some((id, shape))) => {
                        let (kw, kh) = (0.7, 0.7 * w / shape / h);
                        put(d, all[i], *id, ((1.0 - kw) / 2.0, (1.0 - kh) / 2.0, kw, kh), Some(clear.unwrap_or(0.16)))?;
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

fn corner(at: &str, w: f32, h: f32) -> (f32, f32) {
    let x = if at.contains("left") { 0.05 } else if at.contains("right") { 0.95 - w } else { (1.0 - w) / 2.0 };
    let y = if at.contains("top") { 0.04 } else if at.contains("bottom") { 0.96 - h } else { (1.0 - h) / 2.0 };
    (x, y)
}

/// Write on a page as it is seen: `x` from the left and `y` from the bottom, in points.
#[allow(clippy::too_many_arguments)]
fn words(d: &mut Document, page: ObjectId, font: ObjectId, t: &[u8], size: f32, x: f32, y: f32, turn: f32, c: [f32; 3], clear: Option<f32>) -> Result<()> {
    let (b, r) = page_box(d, page);
    let (w, h) = seen(d, page);
    let m = into_page(b, r, (0.0, 0.0, 1.0, 1.0));
    // points as seen, to points of the page
    let m = [m[0] / w, m[1] / w, m[2] / h, m[3] / h, m[4], m[5]];
    let name = format!("Gf{}", font.0);
    add_resource(d, page, "Font", &name, font)?;
    let mut o = format!("q {} cm ", m.map(|v| format!("{v:.5}")).join(" "));
    if let Some(a) = clear {
        let id = d.add_object(dictionary! { "Type" => "ExtGState", "ca" => a, "CA" => a });
        let n = format!("Gg{}", id.0);
        add_resource(d, page, "ExtGState", &n, id)?;
        o += &format!("/{n} gs ");
    }
    let (s, k) = turn.sin_cos();
    o += &format!("{:.3} {:.3} {:.3} rg BT /{name} {size:.2} Tf {k:.5} {s:.5} {:.5} {k:.5} {x:.2} {y:.2} Tm (", c[0], c[1], c[2], -s);
    let mut o = o.into_bytes();
    o.extend_from_slice(t);
    o.extend_from_slice(b") Tj ET Q\n");
    on_top(d, page, o)
}

// ---------- passwords ----------

fn lock(d: &mut Document, pw: &str, to: &Path) -> Result<()> {
    use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
    use lopdf::{EncryptionState, EncryptionVersion, Permissions};
    d.prune_objects();
    d.compress();
    d.version = "1.7".into();
    if d.trailer.get(b"ID").is_err() {
        let id = Object::String(crate::win::random(16)?, lopdf::StringFormat::Hexadecimal);
        d.trailer.set("ID", vec![id.clone(), id]);
    }
    let key = crate::win::random(32)?;
    let f: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), f)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: pw,
        user_password: pw,
        permissions: Permissions::all(),
    })?;
    d.encrypt(&state)?;
    d.save(to)?;
    Ok(())
}

// ---------- colours, forms, traces ----------

fn lum(c: &[f32]) -> f32 {
    match c {
        [r, g, b] => 0.2126 * r + 0.7152 * g + 0.0722 * b,
        [c, m, y, k] => { let f = |v: f32| (1.0 - v) * (1.0 - k); 0.2126 * f(*c) + 0.7152 * f(*m) + 0.0722 * f(*y) }
        [g] => *g,
        _ => 0.0,
    }
}

fn gray(src: &Path, to: &To, password: &str, cx: Cx) -> Result<PathBuf> {
    let mut d = open(src, password)?;
    let colourful = |d: &Document, o: &Object| -> Option<usize> {
        // how many numbers a named colour space takes, when they mean red, green, blue or ink
        match d.dereference(o).ok()?.1 {
            Object::Name(n) => match n.as_slice() { b"DeviceRGB" | b"CalRGB" => Some(3), b"DeviceCMYK" => Some(4), _ => None },
            Object::Array(a) => match a.first()?.as_name().ok()? {
                b"ICCBased" => d.dereference(a.get(1)?).ok()?.1.as_stream().ok()?.dict.get(b"N").ok()?.as_i64().ok().map(|n| n as usize).filter(|n| *n > 1),
                b"CalRGB" => Some(3),
                _ => None,
            },
            _ => None,
        }
    };
    let names = |d: &Document, res: Option<&Object>| -> HashSet<Vec<u8>> {
        let r = res.and_then(|r| d.dereference(r).ok()).and_then(|r| r.1.as_dict().ok());
        let cs = r.and_then(|r| r.get(b"ColorSpace").ok()).and_then(|c| d.dereference(c).ok()).and_then(|c| c.1.as_dict().ok());
        cs.into_iter().flat_map(|c| c.iter()).filter(|(_, o)| colourful(d, o).is_some()).map(|(n, _)| n.clone()).chain([b"DeviceRGB".to_vec(), b"DeviceCMYK".to_vec()]).collect()
    };
    let turn = |data: &[u8], names: &HashSet<Vec<u8>>| -> Option<Vec<u8>> {
        let mut c = Content::decode(data).ok()?;
        let (mut fill, mut line) = (false, false);
        for o in &mut c.operations {
            let v: Vec<f32> = o.operands.iter().filter_map(|v| v.as_float().ok()).collect();
            let new = match o.operator.as_str() {
                "rg" | "k" => Some(("g", lum(&v))),
                "RG" | "K" => Some(("G", lum(&v))),
                "cs" => { fill = o.operands.first().and_then(|n| n.as_name().ok()).is_some_and(|n| names.contains(n)); if fill { *o = Operation::new("cs", vec!["DeviceGray".into()]); } None }
                "CS" => { line = o.operands.first().and_then(|n| n.as_name().ok()).is_some_and(|n| names.contains(n)); if line { *o = Operation::new("CS", vec!["DeviceGray".into()]); } None }
                "sc" | "scn" if fill && v.len() >= 3 => Some(("g", lum(&v))),
                "SC" | "SCN" if line && v.len() >= 3 => Some(("G", lum(&v))),
                _ => None,
            };
            if let Some((n, l)) = new {
                *o = Operation::new(n, vec![real((l * 1000.0).round() / 1000.0)]);
            }
        }
        c.encode().ok()
    };
    let all: Vec<ObjectId> = d.page_iter().collect();
    for p in &all {
        let n = names(&d, d.get_dictionary(*p)?.get(b"Resources").ok());
        if let Some(c) = turn(&d.get_page_content(*p), &n) {
            let id = d.add_object(Stream::new(dictionary! {}, c));
            d.get_dictionary_mut(*p)?.set("Contents", id);
        }
    }
    let ids: Vec<ObjectId> = d.objects.keys().copied().collect();
    for id in ids {
        let Ok(Object::Stream(s)) = d.get_object(id) else { continue };
        match s.dict.get(b"Subtype").and_then(|n| n.as_name()) {
            Ok(b"Form") => {
                let n = names(&d, s.dict.get(b"Resources").ok());
                if let Some(c) = s.get_plain_content().ok().and_then(|c| turn(&c, &n)) {
                    let s = d.get_object_mut(id)?.as_stream_mut()?;
                    s.dict.remove(b"DecodeParms");
                    s.dict.remove(b"Filter");
                    s.set_plain_content(c);
                }
            }
            Ok(b"Image") => {
                let Some(img) = pixels(&d, s).filter(|i| !matches!(i, DynamicImage::ImageLuma8(_))) else { continue };
                let photo = s.filters().is_ok_and(|f| f.contains(&&b"DCTDecode"[..]) || f.contains(&&b"JPXDecode"[..]));
                let g = DynamicImage::ImageLuma8(img.to_luma8());
                let j = if photo { Some(pic::jpg(&g, 88)?) } else { None };
                let s = d.get_object_mut(id)?.as_stream_mut()?;
                s.dict.remove(b"DecodeParms");
                s.dict.remove(b"Filter");
                s.dict.set("ColorSpace", "DeviceGray");
                s.dict.set("BitsPerComponent", 8);
                s.dict.set("Width", g.width() as i64);
                s.dict.set("Height", g.height() as i64);
                match j {
                    Some(j) => { s.set_content(j); s.dict.set("Filter", "DCTDecode"); s.allows_compression = false; }
                    None => s.set_plain_content(g.to_luma8().into_raw()),
                }
            }
            _ => {}
        }
    }
    let dst = to.file("pdf");
    save(&mut d, &dst)?;
    // gradients and spot colours are written in too many ways, so look whether any colour is left
    let p = Pages::open(&dst)?;
    let left: Vec<usize> = (0..p.count() as usize).filter(|i| p.draw(*i as u32, 160).is_ok_and(|i| i.to_rgb8().pixels().filter(|p| p.0.iter().max().unwrap_or(&0) - p.0.iter().min().unwrap_or(&0) > 24).count() > 6)).collect();
    if !left.is_empty() {
        let mut d = redraw(&dst, "", 200.0, 82, true, &|i| left.contains(&i), &|_, i| Ok(i), cx)?;
        save(&mut d, &dst)?;
    }
    Ok(dst)
}

/// Make notes, stamps and filled fields part of the page.
fn flatten(d: &mut Document) -> Result<()> {
    let all: Vec<ObjectId> = d.page_iter().collect();
    for page in all {
        let list: Vec<Object> = d.get_dictionary(page)?.get(b"Annots").ok().and_then(|a| d.dereference(a).ok()).and_then(|a| a.1.as_array().ok()).cloned().unwrap_or_default();
        let (mut keep, mut draw) = (Vec::new(), Vec::new());
        for a in list {
            let Some(dict) = d.dereference(&a).ok().and_then(|a| a.1.as_dict().ok()).cloned() else { continue };
            let kind = dict.get(b"Subtype").and_then(|n| n.as_name()).unwrap_or_default().to_vec();
            if kind == b"Link" {
                keep.push(a);
                continue;
            }
            let hidden = dict.get(b"F").and_then(|f| f.as_i64()).unwrap_or(0) & 0b10_0010 != 0;
            if kind == b"Popup" || hidden {
                continue;
            }
            let Some(rect) = dict.get(b"Rect").ok().and_then(|r| four(d, r)) else { continue };
            let look = (|| {
                let ap = d.dereference(dict.get(b"AP").ok()?).ok()?.1.as_dict().ok()?;
                let n = ap.get(b"N").ok()?;
                match d.dereference(n).ok()?.1 {
                    Object::Stream(_) => n.as_reference().ok(),
                    Object::Dictionary(states) => states.get(dict.get(b"AS").ok()?.as_name().ok()?).ok()?.as_reference().ok(),
                    _ => None,
                }
            })();
            if let Some(id) = look {
                draw.push((id, rect));
            }
        }
        for (id, r) in draw {
            let s = d.get_object(id)?.as_stream()?;
            let b = s.dict.get(b"BBox").ok().and_then(|b| four(d, b)).unwrap_or([0.0, 0.0, r[2] - r[0], r[3] - r[1]]);
            let m: Vec<f32> = s.dict.get(b"Matrix").ok().and_then(|m| m.as_array().ok()).map(|m| m.iter().filter_map(|v| v.as_float().ok()).collect()).unwrap_or_default();
            let m = if let [a, b, c, d, e, f] = m[..] { [a, b, c, d, e, f] } else { [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] };
            // where its box lands once its own matrix has done its work
            let c = [(b[0], b[1]), (b[2], b[1]), (b[0], b[3]), (b[2], b[3])].map(|(x, y)| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]));
            let (x0, x1) = c.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.0), h.max(p.0)));
            let (y0, y1) = c.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.1), h.max(p.1)));
            let (sx, sy) = ((r[2] - r[0]) / (x1 - x0).max(1e-3), (r[3] - r[1]) / (y1 - y0).max(1e-3));
            let s = d.get_object_mut(id)?.as_stream_mut()?;
            s.dict.set("Type", "XObject");
            s.dict.set("Subtype", "Form");
            let name = format!("Ga{}", id.0);
            add_resource(d, page, "XObject", &name, id)?;
            on_top(d, page, format!("q {sx:.5} 0 0 {sy:.5} {:.3} {:.3} cm /{name} Do Q\n", r[0] - x0 * sx, r[1] - y0 * sy).into_bytes())?;
        }
        let p = d.get_dictionary_mut(page)?;
        if keep.is_empty() { p.remove(b"Annots"); } else { p.set("Annots", keep); }
    }
    d.catalog_mut()?.remove(b"AcroForm");
    Ok(())
}

/// Take out who made it, with what and when, and everything that runs by itself.
fn clean(d: &mut Document) {
    d.trailer.remove(b"Info");
    d.trailer.remove(b"ID");
    for o in d.objects.values_mut() {
        let dict = match o { Object::Dictionary(d) => d, Object::Stream(s) => &mut s.dict, _ => continue };
        for k in [&b"Metadata"[..], b"PieceInfo", b"LastModified", b"AA"] {
            dict.remove(k);
        }
        // notes carry the name of whoever wrote them
        if dict.has(b"Rect") {
            dict.remove(b"T").filter(|_| dict.has(b"FT")).map(|t| dict.set("T", t));
            dict.remove(b"M");
            dict.remove(b"CreationDate");
        }
        let runs = |o: &Object| o.as_dict().is_ok_and(|a| a.get(b"S").and_then(|s| s.as_name()).is_ok_and(|s| matches!(s, b"JavaScript" | b"Launch")));
        for k in [&b"OpenAction"[..], b"A"] {
            if dict.get(k).is_ok_and(runs) {
                dict.remove(k);
            }
        }
    }
    let names = d.catalog().ok().and_then(|c| c.get(b"Names").ok()).and_then(|n| d.dereference(n).ok()).and_then(|n| n.1.as_dict().ok()).cloned();
    if let (Some(mut n), Ok(c)) = (names, d.catalog_mut()) {
        n.remove(b"JavaScript");
        n.remove(b"EmbeddedFiles");
        c.set("Names", n);
    }
}

/// The part of a page that is not empty, as shares of it.
fn ink(img: &DynamicImage) -> Option<Area01> {
    let g = img.to_luma8();
    let (w, h) = g.dimensions();
    let back = g.get_pixel(0, 0)[0];
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (x, y, p) in g.enumerate_pixels() {
        if p[0].abs_diff(back) > 18 {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    (x1 > x0 && y1 > y0).then(|| (x0 as f32 / w as f32, y0 as f32 / h as f32, (x1 - x0) as f32 / w as f32, (y1 - y0) as f32 / h as f32))
}

fn crop(d: &mut Document, src: &Path, password: &str, how: &str, cx: Cx) -> Result<()> {
    let all: Vec<ObjectId> = d.page_iter().collect();
    let area = match how {
        "" | "trim" => {
            let p = Pages::from_bytes(&std::fs::read(src)?, password)?;
            let mut b: Option<[f32; 4]> = None;
            for i in 0..all.len() {
                cx.go_on()?;
                (cx.say)(i as f32 / all.len() as f32);
                if let Some(a) = ink(&p.draw(i as u32, 400)?) {
                    let o = b.unwrap_or([1.0, 1.0, 0.0, 0.0]);
                    b = Some([o[0].min(a.0), o[1].min(a.1), o[2].max(a.0 + a.2), o[3].max(a.1 + a.3)]);
                }
            }
            let b = b.ok_or_else(|| anyhow!("The pages are empty"))?;
            let m = 0.025;
            let (x, y) = ((b[0] - m).max(0.0), (b[1] - m).max(0.0));
            (x, y, (b[2] + m).min(1.0) - x, (b[3] + m).min(1.0) - y)
        }
        t if t.contains(',') => parse_area(t).ok_or_else(|| anyhow!("\"{t}\" is not a part of a page"))?,
        t => { let m = number(t).filter(|m| (0.0..45.0).contains(m)).ok_or_else(|| anyhow!("\"{t}\" is not a margin"))? as f32 / 100.0; (m, m, 1.0 - m * 2.0, 1.0 - m * 2.0) }
    };
    for p in all {
        let (b, r) = page_box(d, p);
        let m = into_page(b, r, area);
        let (x, y) = ([m[4], m[4] + m[0] + m[2]], [m[5], m[5] + m[1] + m[3]]);
        let v = [x[0].min(x[1]), y[0].min(y[1]), x[0].max(x[1]), y[0].max(y[1])].map(real).to_vec();
        let page = d.get_dictionary_mut(p)?;
        for k in [&b"TrimBox"[..], b"BleedBox", b"ArtBox"] {
            page.remove(k);
        }
        page.set("MediaBox", v.clone());
        page.set("CropBox", v);
    }
    Ok(())
}

// ---------- reading what is on a page ----------

/// Put the words of scanned pages behind their pictures, so they can be searched and copied.
fn searchable(src: &Path, to: &To, password: &str, cx: Cx) -> Result<PathBuf> {
    let mut d = open(src, password)?;
    let p = Pages::from_bytes(&std::fs::read(src)?, password)?;
    let text = layout::read(src, password)?;
    let all: Vec<ObjectId> = d.page_iter().collect();
    let font = helvetica(&mut d, false);
    let mut n = 0;
    for (i, page) in all.iter().enumerate() {
        cx.go_on()?;
        (cx.say)(i as f32 / all.len() as f32);
        if text.get(i).is_some_and(|t| !t.words.is_empty()) {
            continue;
        }
        let img = p.draw_at(i as u32, 200.0)?;
        let found: Vec<win::Word> = win::read_words(&img)?.into_iter().flatten().collect();
        if found.is_empty() {
            continue;
        }
        n += 1;
        let (b, r) = page_box(&d, *page);
        let (w, h) = seen(&d, *page);
        let m = into_page(b, r, (0.0, 0.0, 1.0, 1.0));
        let m = [m[0] / w, m[1] / w, m[2] / h, m[3] / h, m[4], m[5]];
        let k = w / img.width() as f32;
        let name = format!("Gf{}", font.0);
        add_resource(&mut d, *page, "Font", &name, font)?;
        let mut o = format!("q {} cm BT 3 Tr ", m.map(|v| format!("{v:.5}")).join(" ")).into_bytes();
        for f in &found {
            let Some(t) = latin(&f.text) else { continue };
            let size = (f.at.h * k).max(2.0);
            let stretch = (f.at.w as f32 * k / (width(&f.text) * size).max(0.1) * 100.0).clamp(20.0, 400.0);
            o.extend(format!("/{name} {size:.2} Tf {stretch:.1} Tz 1 0 0 1 {:.2} {:.2} Tm (", f.at.x as f32 * k, h - (f.at.y as f32 + f.at.h as f32 * 0.82) * k).into_bytes());
            o.extend(t);
            o.extend_from_slice(b" ) Tj ");
        }
        o.extend_from_slice(b"ET Q\n");
        on_top(&mut d, *page, o)?;
    }
    if n == 0 {
        bail!("Every page of this PDF can already be searched");
    }
    let dst = to.file("pdf");
    save(&mut d, &dst)?;
    Ok(dst)
}

/// `redact personal`, or `redact 1:10,20,30,5 2:…` with areas in percent. What is under them is gone for good.
fn redact(src: &Path, st: &Step, to: &To, password: &str, cx: Cx) -> Result<PathBuf> {
    let mut areas: BTreeMap<usize, Vec<Area01>> = BTreeMap::new();
    if matches!(st.arg(0), "" | "personal") {
        let p = Pages::from_bytes(&std::fs::read(src)?, password)?;
        let text = layout::read(src, password)?;
        for i in 0..p.count() as usize {
            cx.go_on()?;
            (cx.say)(i as f32 / p.count() as f32 * 0.4);
            let found: Vec<(String, Area01)> = match text.get(i).filter(|t| !t.words.is_empty()) {
                Some(t) => t.words.iter().map(|w| (w.text.clone(), (w.x / t.w, (w.y - w.size * 0.95) / t.h, w.w / t.w, w.size * 1.25 / t.h))).collect(),
                None => {
                    let img = p.draw_at(i as u32, 200.0)?;
                    let (w, h) = (img.width() as f32, img.height() as f32);
                    win::read_words(&img)?.into_iter().flatten().map(|f| (f.text, (f.at.x / w, f.at.y / h, f.at.w / w, f.at.h / h))).collect()
                }
            };
            let hit = paint::personal(&found.iter().map(|f| f.0.as_str()).collect::<Vec<_>>());
            let v: Vec<Area01> = found.iter().zip(hit).filter(|f| f.1).map(|f| f.0 .1).collect();
            if !v.is_empty() {
                areas.insert(i, v);
            }
        }
        if areas.is_empty() {
            bail!("No e-mail, phone or card number was found");
        }
    } else {
        for a in &st.args {
            let (p, a) = a.split_once(':').ok_or_else(|| anyhow!("Say where, such as 1:10,20,30,5"))?;
            let (Ok(p), Some(a)) = (p.parse::<usize>(), parse_area(a)) else { bail!("\"{a}\" is not a part of a page") };
            areas.entry(p.max(1) - 1).or_default().push(a);
        }
    }
    let cover = |i: usize, img: DynamicImage| -> Result<DynamicImage> {
        let (w, h) = (img.width() as f32, img.height() as f32);
        let v: Vec<Area> = areas.get(&i).into_iter().flatten().map(|a| Area { x: (a.0 * w).max(0.0), y: (a.1 * h).max(0.0), w: a.2 * w, h: a.3 * h }).collect();
        Ok(paint::cover(&img, &v, true))
    };
    let half = |f: f32| (cx.say)(0.4 + f * 0.6);
    let mut d = redraw(src, password, 200.0, 86, false, &|i| areas.contains_key(&i), &cover, Cx { say: &half, cancel: cx.cancel })?;
    let dst = to.file("pdf");
    save(&mut d, &dst)?;
    Ok(dst)
}

/// PDF/A-2b, the kind that offices keep: nothing that runs, nothing from outside, and every font inside.
fn archive(src: &Path, to: &To, password: &str, cx: Cx) -> Result<PathBuf> {
    let first = open(src, password)?;
    let whole = |d: &Document, id: ObjectId| -> bool {
        d.get_page_fonts(id).is_ok_and(|f| f.values().all(|f| {
            let f = f.get(b"DescendantFonts").ok().and_then(|x| d.dereference(x).ok()).and_then(|x| x.1.as_array().ok()).and_then(|a| d.dereference(a.first()?).ok()).and_then(|x| x.1.as_dict().ok()).unwrap_or(f);
            if f.get(b"Subtype").and_then(|s| s.as_name()).is_ok_and(|s| s == b"Type3") {
                return true;
            }
            f.get(b"FontDescriptor").ok().and_then(|x| d.dereference(x).ok()).and_then(|x| x.1.as_dict().ok()).is_some_and(|x| x.has(b"FontFile") || x.has(b"FontFile2") || x.has(b"FontFile3"))
        }))
    };
    let bad: HashSet<usize> = first.page_iter().enumerate().filter(|(_, p)| !whole(&first, *p)).map(|p| p.0).collect();
    drop(first);
    // a page whose fonts are missing becomes a picture, which always looks the same
    let mut d = redraw(src, password, 220.0, 88, false, &|i| bad.contains(&i), &|_, i| Ok(i), cx)?;
    flatten(&mut d)?;
    clean(&mut d);
    let icc = pic::srgb_profile();
    let icc = d.add_object(Stream::new(dictionary! { "N" => 3 }, icc));
    let out = d.add_object(dictionary! { "Type" => "OutputIntent", "S" => "GTS_PDFA1", "OutputConditionIdentifier" => Object::string_literal("sRGB"), "Info" => Object::string_literal("sRGB"), "DestOutputProfile" => icc });
    let xmp = "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\"><pdfaid:part>2</pdfaid:part><pdfaid:conformance>B</pdfaid:conformance></rdf:Description></rdf:RDF></x:xmpmeta>\n<?xpacket end=\"w\"?>";
    let m = d.add_object(Stream::new(dictionary! { "Type" => "Metadata", "Subtype" => "XML" }, xmp.as_bytes().to_vec()).with_compression(false));
    let c = d.catalog_mut()?;
    c.set("OutputIntents", vec![Object::Reference(out)]);
    c.set("Metadata", m);
    let id = Object::String(win::random(16)?, lopdf::StringFormat::Hexadecimal);
    d.trailer.set("ID", vec![id.clone(), id]);
    d.version = "1.7".into();
    let dst = to.file("pdf");
    save(&mut d, &dst)?;
    Ok(dst)
}

/// Pages as pictures.
pub fn draw(src: &Path, password: &str, dpi: f32, cx: Cx, each: &mut dyn FnMut(usize, usize, DynamicImage) -> Result<()>) -> Result<usize> {
    let p = Pages::from_bytes(&std::fs::read(src)?, password).map_err(|e| if open(src, password).is_err_and(|e| e.is::<Locked>()) { anyhow!(Locked) } else { e })?;
    let n = p.count() as usize;
    for i in 0..n {
        cx.go_on()?;
        (cx.say)(i as f32 / n as f32);
        each(i, n, p.draw_at(i as u32, dpi)?)?;
    }
    Ok(n)
}

/// A PDF that stays open, for windows that show its pages.
pub struct Book(Pages);
impl Book {
    pub fn open(src: &Path, password: &str) -> Result<Book> {
        Pages::from_bytes(&std::fs::read(src)?, password).map(Book).map_err(|e| if open(src, password).is_err_and(|e| e.is::<Locked>()) { anyhow!(Locked) } else { e })
    }
    pub fn count(&self) -> usize {
        self.0.count() as usize
    }
    pub fn small(&self, page: usize, side: u32) -> Result<DynamicImage> {
        let (w, h) = self.0.size(page as u32)?;
        self.0.draw(page as u32, (side as f32 * (w / h).min(1.0)).round() as u32)
    }
}

/// One page for a window, this many pixels on its longest side, and how many pages there are.
pub fn one(src: &Path, password: &str, page: usize, side: u32) -> Result<(DynamicImage, usize)> {
    let p = Pages::from_bytes(&std::fs::read(src)?, password).map_err(|e| if open(src, password).is_err_and(|e| e.is::<Locked>()) { anyhow!(Locked) } else { e })?;
    let n = p.count() as usize;
    let i = page.min(n.saturating_sub(1)) as u32;
    let (w, h) = p.size(i)?;
    Ok((p.draw(i, (side as f32 * (w / h).min(1.0)).round() as u32)?, n))
}

/// `to png`, `to jpg 300`, `to svg`, `to tiff`, `to cbz`.
pub fn to_pictures(src: &Path, target: &str, st: &Step, to: &To, password: &str, cx: Cx) -> Result<Vec<PathBuf>> {
    let dpi = st.num(1).unwrap_or_else(|| prefs::num("pdf.dpi")).clamp(20.0, 1200.0) as f32;
    let save = |img: &DynamicImage, p: &Path| pic::save(img, p, &pic::Save::default(), None, Cx { say: &|_| {}, cancel: cx.cancel });
    match target {
        "svg" => {
            let v = layout::svgs(src, password)?;
            if let [one] = &v[..] {
                let p = to.file("svg");
                std::fs::write(&p, one)?;
                return Ok(vec![p]);
            }
            let dir = to.folder("pages")?;
            for (i, s) in v.iter().enumerate() {
                std::fs::write(dir.join(format!("{} {:03}.svg", to.stem, i + 1)), s)?;
            }
            Ok(vec![dir])
        }
        "tiff" => {
            let mut v = Vec::new();
            draw(src, password, dpi, cx, &mut |_, _, i| { v.push(i); Ok(()) })?;
            let p = to.file("tiff");
            pic::save_tiff(&v, &p)?;
            Ok(vec![p])
        }
        "cbz" => {
            let p = to.file("cbz");
            let mut z = zip::ZipWriter::new(std::fs::File::create(&p)?);
            let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            draw(src, password, dpi, cx, &mut |i, _, img| {
                z.start_file(format!("{:04}.jpg", i + 1), o)?;
                std::io::Write::write_all(&mut z, &pic::jpg(&img, 88)?)?;
                Ok(())
            })?;
            z.finish()?;
            Ok(vec![p])
        }
        // all pages under each other in one picture
        t if st.has("long") => {
            let mut dpi = if st.num(1).is_some() { dpi } else { dpi.min(150.0) };
            let (tall, wide) = { let d = open(src, password)?; d.page_iter().map(|p| seen(&d, p)).fold((0.0f32, 0.0f32), |a, s| (a.0 + s.1, a.1.max(s.0))) };
            // no format takes more lines than this
            let most = match t { "webp" => 16_000.0, "jpg" => 65_000.0, _ => 90_000.0 };
            dpi = dpi.min(most / (tall / 72.0)).min((380e6 / (tall as f64 / 72.0) / (wide as f64 / 72.0)).sqrt() as f32);
            if dpi < 30.0 { bail!("This PDF is too long for one picture") }
            let mut all = Vec::new();
            draw(src, password, dpi, cx, &mut |_, _, i| { all.push(i.to_rgb8()); Ok(()) })?;
            let w = all.iter().map(|i| i.width()).max().unwrap_or(1);
            let mut o = RgbImage::from_pixel(w, all.iter().map(|i| i.height()).sum(), image::Rgb([255; 3]));
            let mut y = 0;
            for i in &all { image::imageops::replace(&mut o, i, ((w - i.width()) / 2) as i64, y); y += i.height() as i64; }
            let p = to.file(t);
            save(&DynamicImage::ImageRgb8(o), &p)?;
            Ok(vec![p])
        }
        t => {
            let (mut dir, mut one) = (None, None);
            draw(src, password, dpi, cx, &mut |i, n, img| {
                if n == 1 {
                    let p = to.file(t);
                    save(&img, &p)?;
                    one = Some(p);
                    return Ok(());
                }
                if dir.is_none() {
                    dir = Some(to.folder("pages")?);
                }
                let wide = n.to_string().len().max(2);
                save(&img, &dir.as_ref().context("no folder")?.join(format!("{} {:0wide$}.{t}", to.stem, i + 1)))
            })?;
            Ok(one.or(dir).into_iter().collect())
        }
    }
}

/// What the file says about itself.
/// The words of its own a PDF has: title, author and the others.
pub fn info(src: &Path, password: &str) -> Result<Vec<(String, String)>> {
    let d = open(src, password)?;
    let i = d.trailer.get(b"Info").ok().and_then(|i| d.dereference(i).ok()).and_then(|i| i.1.as_dict().ok());
    Ok(["Title", "Author", "Subject", "Keywords"].iter().filter_map(|k| Some((k.to_string(), lopdf::decode_text_string(d.dereference(i?.get(k.as_bytes()).ok()?).ok()?.1).ok()?))).collect())
}

pub fn facts(src: &Path, password: &str) -> Result<Vec<(String, String)>> {
    let d = open(src, password)?;
    let n = d.page_iter().count();
    let (w, h) = seen(&d, d.page_iter().next().context("no pages")?);
    let mut v = vec![("Pages".to_string(), n.to_string()), ("Page size".to_string(), format!("{:.0} x {:.0} mm", w / 72.0 * 25.4, h / 72.0 * 25.4))];
    let info = d.trailer.get(b"Info").ok().and_then(|i| d.dereference(i).ok()).and_then(|i| i.1.as_dict().ok());
    for k in ["Title", "Author", "Subject", "Keywords", "Creator", "Producer", "CreationDate", "ModDate"] {
        if let Some(t) = info.and_then(|i| i.get(k.as_bytes()).ok()).and_then(|t| d.dereference(t).ok()).and_then(|t| lopdf::decode_text_string(t.1).ok()).filter(|t| !t.trim().is_empty()) {
            let t = if k.ends_with("Date") { let n: String = t.chars().filter(char::is_ascii_digit).collect(); if n.len() >= 8 { format!("{}-{}-{}", &n[..4], &n[4..6], &n[6..8]) } else { t } } else { t };
            v.push((match k { "CreationDate" => "Made on", "ModDate" => "Changed on", "Creator" => "Made with", "Producer" => "Written by", k => k }.to_string(), t));
        }
    }
    Ok(v)
}

/// A clear picture the size of a page, for the editor.
pub fn blank(w: u32, h: u32) -> DynamicImage {
    DynamicImage::ImageRgba8(RgbaImage::new(w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Temp;

    /// Three pages: red with a white border, green, and blue.
    fn sample(t: &Temp) -> PathBuf {
        let f: Vec<PathBuf> = [([200u8, 40, 40], "a.jpg"), ([40, 170, 60], "b.png"), ([40, 60, 200], "c.jpg")].iter().map(|(c, n)| {
            let p = t.0.join(n);
            image::RgbImage::from_fn(400, 300, |x, y| if *n == "a.jpg" && !((60..340).contains(&x) && (60..240).contains(&y)) { image::Rgb([255; 3]) } else { image::Rgb(*c) }).save(&p).unwrap();
            p
        }).collect();
        let p = t.0.join("three.pdf");
        from_pictures(&f, &p, "fit", crate::tests::cx()).unwrap();
        p
    }

    fn go(src: &Path, t: &Temp, how: &str, password: &str) -> Result<Vec<PathBuf>> {
        let r = crate::recipe::Recipe::parse(how)?;
        Ok(step(src, &r.0[0], &To::new(&t.0, src, "x"), password, crate::tests::cx())?.expect("a PDF step"))
    }

    /// The colour in the middle of every page.
    fn middle(p: &Path, password: &str) -> Vec<[u8; 3]> {
        let mut v = Vec::new();
        draw(p, password, 50.0, crate::tests::cx(), &mut |_, _, i| { let i = i.to_rgb8(); v.push(i.get_pixel(i.width() / 2, i.height() / 2).0); Ok(()) }).unwrap();
        v
    }
    fn near(a: [u8; 3], b: [u8; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 14)
    }

    #[test]
    fn pages_move_as_asked() {
        let t = Temp::new().unwrap();
        let p = sample(&t);
        let (r, g, b) = ([200, 40, 40], [40, 170, 60], [40, 60, 200]);
        for (how, want) in [("pages reverse", vec![b, g, r]), ("pages keep 2-3", vec![g, b]), ("pages remove 2", vec![r, b]), ("pages odd", vec![r, b]), ("pages double", vec![r, r, g, g, b, b]), ("pages last", vec![b]), ("pages order 3 1", vec![b, r]), ("pages a4", vec![r, g, b]), ("rotate left", vec![r, g, b]), ("flatten", vec![r, g, b]), ("clean", vec![r, g, b])] {
            let m = middle(&go(&p, &t, how, "").unwrap()[0], "");
            assert!(m.len() == want.len() && m.iter().zip(&want).all(|(a, b)| near(*a, *b)), "{how}: {m:?}");
        }
        assert_eq!(std::fs::read_dir(&go(&p, &t, "pages split", "").unwrap()[0]).unwrap().count(), 3);
        assert_eq!(middle(&go(&p, &t, "pages two", "").unwrap()[0], "").len(), 2);
        assert!(go(&p, &t, "pages keep 9", "").is_err());
        let j = t.0.join("j.pdf");
        join(&[p.clone(), p], &j, crate::tests::cx()).unwrap();
        assert_eq!(middle(&j, "").len(), 6);
    }

    #[test]
    fn gray_and_smaller_pages_keep_their_pictures() {
        let t = Temp::new().unwrap();
        let p = sample(&t);
        for how in ["gray", "compress strong", "compress 60kb", "archive", "stamp numbers", "crop trim"] {
            let Ok(v) = go(&p, &t, how, "") else { panic!("{how}") };
            let m = middle(&v[0], "");
            assert!(m.len() == 3 && m.iter().all(|c| c != &[255, 255, 255] && c != &[0, 0, 0]), "{how}: {m:?}");
            if how == "gray" { assert!(m.iter().all(|c| c[0].abs_diff(c[1]) < 3 && c[1].abs_diff(c[2]) < 3), "{m:?}"); }
        }
    }

    #[test]
    fn a_locked_file_asks_for_its_password() {
        let t = Temp::new().unwrap();
        let p = sample(&t);
        let l = &go(&p, &t, "password set \"pass wörd\"", "").unwrap()[0];
        assert!(go(l, &t, "rotate", "").unwrap_err().is::<Locked>() && go(l, &t, "rotate", "wrong").unwrap_err().is::<Locked>());
        let o = go(l, &t, "password remove", "pass wörd").unwrap();
        assert_eq!(middle(&o[0], "").len(), 3);
    }
}
