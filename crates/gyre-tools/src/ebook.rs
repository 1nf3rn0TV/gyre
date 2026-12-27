//! Books: EPUB, FictionBook and Kindle.

use crate::doc::{self, html_body, words, Block, Doc, Run, Runs};
use crate::office::{join, pack, Pack};
use crate::xml::{self, esc, El, Node};
use anyhow::{anyhow, bail, Result};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

pub fn epub(p: &Path) -> Result<Doc> {
    let mut z = Pack::open(p)?;
    // fonts may be scrambled, text may not
    if z.xml("META-INF/encryption.xml").is_some_and(|x| x.all("CipherReference").iter().any(|c| c.attr("URI").is_some_and(|u| u.ends_with("html") || u.ends_with(".htm")))) {
        bail!("This book is copy protected");
    }
    let opf = z.xml("META-INF/container.xml").and_then(|x| x.find("rootfile")?.attr("full-path").map(String::from)).or_else(|| z.names.iter().find(|n| n.ends_with(".opf")).cloned()).ok_or_else(|| anyhow!("This book is damaged"))?;
    let x = z.xml(&opf).ok_or_else(|| anyhow!("This book is damaged"))?;
    let dir = opf.rsplit_once('/').map_or("", |d| d.0).to_string();
    let items: HashMap<&str, &El> = x.all("item").into_iter().filter_map(|i| Some((i.attr("id")?, i))).collect();
    let mut d = Doc { title: x.find("title").map(|t| t.text().trim().into()).unwrap_or_default(), author: x.find("creator").map(|t| t.text().trim().into()).unwrap_or_default(), blocks: Vec::new() };
    let z = RefCell::new(z);
    for r in x.all("itemref") {
        let Some(i) = r.attr("idref").and_then(|i| items.get(i)) else { continue };
        if i.attr("properties").is_some_and(|p| p.split(' ').any(|p| p == "nav")) { continue; }
        let Some(name) = i.attr("href").map(|h| join(&dir, &doc::percent(h))) else { continue };
        let Some(t) = z.borrow_mut().text(&name) else { continue };
        let own = name.rsplit_once('/').map_or("", |d| d.0).to_string();
        let part = doc::html(&t, &|n| z.borrow_mut().get(&join(&own, &doc::percent(n))));
        if !part.blocks.is_empty() {
            d.blocks.push(Block::Break);
            d.blocks.extend(part.blocks);
        }
    }
    Ok(d)
}

/// The cover of a book, for a picture of it.
pub fn cover(p: &Path) -> Option<Vec<u8>> {
    let mut z = Pack::open(p).ok()?;
    let opf = z.xml("META-INF/container.xml")?.find("rootfile")?.attr("full-path")?.to_string();
    let x = z.xml(&opf)?;
    let id = x.all("meta").into_iter().find(|m| m.attr("name") == Some("cover")).and_then(|m| m.attr("content")).map(String::from);
    let href = x.all("item").into_iter().find(|i| i.attr("properties").is_some_and(|p| p.contains("cover-image")) || (id.is_some() && i.attr("id") == id.as_deref()))?.attr("href")?.to_string();
    z.get(&join(opf.rsplit_once('/').map_or("", |d| d.0), &doc::percent(&href)))
}

pub fn to_epub(d: &Doc, title: &str) -> Result<Vec<u8>> {
    // chapters start at the highest heading that comes up more than once
    let count = |l: u8| d.blocks.iter().filter(|b| matches!(b, Block::Head(k, _) if *k == l)).count();
    let top = (1..=6).find(|l| count(*l) > 1).unwrap_or(1);
    let mut parts: Vec<(Option<String>, Vec<Block>)> = vec![(None, Vec::new())];
    for b in &d.blocks {
        let start = match b { Block::Head(l, r) if *l <= top => Some(words(r).split_whitespace().collect::<Vec<_>>().join(" ")), _ => None };
        let only_head = parts.last().is_some_and(|p| p.1.iter().all(|b| matches!(b, Block::Break)));
        match (start, b) {
            (Some(t), b) => { if only_head { if let Some(p) = parts.last_mut() { p.0 = Some(t); p.1 = vec![b.clone()]; } } else { parts.push((Some(t), vec![b.clone()])) } }
            (None, Block::Break) if !only_head && count(top) == 0 => parts.push((None, Vec::new())),
            (None, Block::Break) => {}
            (None, b) => if let Some(p) = parts.last_mut() { p.1.push(b.clone()) },
        }
    }
    parts.retain(|p| !p.1.is_empty());
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let (mut items, mut spine, mut nav, mut ncx) = (String::new(), String::new(), String::new(), String::new());
    let mut pics: Vec<(String, Vec<u8>)> = Vec::new();
    for (i, (name, blocks)) in parts.iter().enumerate() {
        let body = html_body(blocks, &mut |b, e| { let n = format!("p{}.{e}", pics.len() + 1); pics.push((n.clone(), b.to_vec())); format!("images/{n}") });
        let f = format!("c{:03}.xhtml", i + 1);
        let t = name.clone().unwrap_or_else(|| if i == 0 { title.into() } else { format!("{}", i + 1) });
        files.push((format!("OEBPS/{f}"), format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"book.css\"/></head><body>\n{body}</body></html>", esc(&t)).into_bytes()));
        items += &format!("<item id=\"c{i}\" href=\"{f}\" media-type=\"application/xhtml+xml\"/>");
        spine += &format!("<itemref idref=\"c{i}\"/>");
        nav += &format!("<li><a href=\"{f}\">{}</a></li>", esc(&t));
        ncx += &format!("<navPoint id=\"n{i}\" playOrder=\"{}\"><navLabel><text>{}</text></navLabel><content src=\"{f}\"/></navPoint>", i + 1, esc(&t));
    }
    let front = matches!(d.blocks.first(), Some(Block::Picture { .. }));
    for (i, (n, b)) in pics.into_iter().enumerate() {
        items += &format!("<item id=\"p{i}\" href=\"images/{n}\" media-type=\"{}\"{}/>", doc::mime(n.rsplit('.').next().unwrap_or("png")), if i == 0 && front { " properties=\"cover-image\"" } else { "" });
        files.push((format!("OEBPS/images/{n}"), b));
    }
    use sha2::Digest;
    let h = sha2::Sha256::digest(files.iter().flat_map(|f| f.1.clone()).collect::<Vec<u8>>());
    let hx: String = h.iter().take(16).map(|b| format!("{b:02x}")).collect();
    let id = format!("urn:uuid:{}-{}-4{}-8{}-{}", &hx[..8], &hx[8..12], &hx[13..16], &hx[17..20], &hx[20..32]);
    let (now, lang) = (date(), language(d));
    let opf = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"id\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:identifier id=\"id\">{id}</dc:identifier><dc:title>{}</dc:title>{}<dc:language>{lang}</dc:language><meta property=\"dcterms:modified\">{now}</meta>{}</metadata><manifest><item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/><item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/><item id=\"css\" href=\"book.css\" media-type=\"text/css\"/>{items}</manifest><spine toc=\"ncx\">{spine}</spine></package>", esc(title), if d.author.is_empty() { String::new() } else { format!("<dc:creator>{}</dc:creator>", esc(&d.author)) }, if front { "<meta name=\"cover\" content=\"p0\"/>" } else { "" });
    let css = "body{line-height:1.55;margin:0 1em}h1,h2,h3{line-height:1.25;margin:1.6em 0 .6em;page-break-after:avoid}p{margin:0 0 .8em}img{max-width:100%}.pic{text-align:center}table{border-collapse:collapse;margin:1em 0}td,th{border:1px solid #bbb;padding:.3em .6em;text-align:left}pre{white-space:pre-wrap;font-size:.88em}blockquote{margin:1em 1.5em;font-style:italic}";
    let mut all: Vec<(String, Vec<u8>)> = [
        ("mimetype", "application/epub+zip".to_string()),
        ("META-INF/container.xml", "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>".into()),
        ("OEBPS/content.opf", opf),
        ("OEBPS/nav.xhtml", format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\"><head><title>{0}</title></head><body><nav epub:type=\"toc\"><h1>{0}</h1><ol>{nav}</ol></nav></body></html>", esc(title))),
        ("OEBPS/toc.ncx", format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\"><head><meta name=\"dtb:uid\" content=\"{id}\"/></head><docTitle><text>{}</text></docTitle><navMap>{ncx}</navMap></ncx>", esc(title))),
        ("OEBPS/book.css", css.into()),
    ].into_iter().map(|(n, t)| (n.to_string(), t.into_bytes())).collect();
    all.extend(files);
    pack(&all)
}

/// Now, as `2026-12-27T10:20:30Z`.
pub fn date() -> String {
    let s = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs() as i64);
    let (y, m, d) = crate::exif::date(s / 86400);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600 % 24, s / 60 % 60, s % 60)
}

/// A guess at the language from its smallest words.
pub fn language(d: &Doc) -> &'static str {
    let t = doc::to_text(d).to_lowercase();
    let t: String = t.chars().take(40_000).collect();
    if let Some(c) = t.chars().filter(|c| c.is_alphabetic()).take(400).fold(HashMap::<&str, u32>::new(), |mut m, c| { let k = match c as u32 { 0x400..=0x4ff => "ru", 0x3040..=0x30ff => "ja", 0xac00..=0xd7af => "ko", 0x4e00..=0x9fff => "zh", 0x600..=0x6ff => "ar", 0x590..=0x5ff => "he", 0x370..=0x3ff => "el", _ => "" }; *m.entry(k).or_default() += 1; m }).into_iter().filter(|m| !m.0.is_empty()).max_by_key(|m| m.1).filter(|m| m.1 > 60) {
        return c.0;
    }
    let w: Vec<&str> = t.split(|c: char| !c.is_alphabetic()).collect();
    let n = |l: &[&str]| w.iter().filter(|w| l.contains(w)).count();
    [("en", n(&["the", "and", "of", "is", "that"])), ("fr", n(&["le", "les", "et", "des", "une", "est"])), ("de", n(&["der", "die", "und", "das", "ist"])), ("es", n(&["el", "los", "y", "una", "es"])), ("it", n(&["il", "che", "di", "sono", "è"])), ("pt", n(&["o", "os", "não", "uma", "é"])), ("nl", n(&["het", "een", "van", "en"]))].into_iter().rev().max_by_key(|l| l.1).filter(|l| l.1 > 0).map_or("en", |l| l.0)
}

// ---------- FictionBook ----------

pub fn fb2(p: &Path) -> Result<Doc> {
    let mut b = std::fs::read(p)?;
    if b.starts_with(b"PK") {
        let mut z = Pack::from(b)?;
        let n = z.names.iter().find(|n| n.ends_with(".fb2")).cloned().ok_or_else(|| anyhow!("There is no book in this file"))?;
        b = z.get(&n).unwrap_or_default();
    }
    // the first line says which letters the file is written in
    let head = String::from_utf8_lossy(&b[..b.len().min(200)]).to_lowercase();
    let t = match head.split("encoding=").nth(1).and_then(|e| e.get(1..)).and_then(|e| e.split(['"', '\'']).next()).and_then(|e| encoding_rs::Encoding::for_label(e.as_bytes())) { Some(e) => e.decode(&b).0.into_owned(), None => crate::text::decode(&b) };
    let x = xml::xml(&t);
    let bins: HashMap<String, Vec<u8>> = x.all("binary").into_iter().filter_map(|b| Some((b.attr("id")?.to_string(), doc::unbase64(&b.text())))).collect();
    let info = x.find("title-info");
    let mut d = Doc { title: info.and_then(|i| i.find("book-title")).map(|t| t.text().trim().into()).unwrap_or_default(), author: info.and_then(|i| i.find("author")).map(|a| ["first-name", "middle-name", "last-name", "nickname"].iter().filter_map(|k| Some(a.child(k)?.text().trim().to_string())).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")).unwrap_or_default(), blocks: Vec::new() };
    if let Some(c) = info.and_then(|i| i.find("coverpage")).and_then(|c| c.find("image")) { fb_picture(c, &bins, &mut d.blocks); }
    for b in x.all("body") { fb(b, 0, &bins, &mut d.blocks); }
    let mut out: Vec<Block> = Vec::new();
    for b in d.blocks {
        match (out.last_mut(), b) {
            (Some(Block::Code(a)), Block::Code(b)) => { a.push('\n'); *a += &b; }
            (_, b) => out.push(b),
        }
    }
    d.blocks = out;
    Ok(d)
}

fn fb_picture(e: &El, bins: &HashMap<String, Vec<u8>>, out: &mut Vec<Block>) {
    out.extend(e.attr("href").and_then(|h| bins.get(h.trim_start_matches('#'))).and_then(|b| doc::picture(b.clone(), 0.0)));
}

fn fb(e: &El, deep: u8, bins: &HashMap<String, Vec<u8>>, out: &mut Vec<Block>) {
    for k in e.els() {
        match k.local() {
            "section" => fb(k, deep + 1, bins, out),
            "title" => { let mut r: Runs = Vec::new(); for p in k.els().filter(|p| p.is("p")) { if !r.is_empty() { r.push(Run::plain("\n")); } fb_runs(p, &Run::default(), &mut r); } out.push(Block::Head(deep.clamp(1, 6), r)); }
            "subtitle" => { let mut r = Vec::new(); fb_runs(k, &Run::default(), &mut r); out.push(Block::Head((deep + 2).min(6), r)); }
            "p" | "v" | "text-author" => {
                let mut r = Vec::new();
                fb_runs(k, &Run::default(), &mut r);
                if r.iter().all(|r| r.code) && !r.is_empty() { out.push(Block::Code(words(&r).replace('\u{a0}', " "))); continue; }
                // the format has no lists, so they are written with their marks
                let t = words(&r);
                let lead = t.chars().take_while(|c| *c == '\u{a0}').count();
                let s = &t[lead * 2..];
                let mark = s.split_once('\u{a0}').filter(|(m, _)| *m == "•" || m.strip_suffix('.').is_some_and(|n| n.parse::<u32>().is_ok()));
                if let Some((m, rest)) = mark {
                    let mut cut = t.len() - rest.len();
                    while cut > 0 { let n = cut.min(r[0].text.len()); r[0].text.drain(..n); cut -= n; if r[0].text.is_empty() { r.remove(0); } }
                    out.push(Block::Item { level: (lead / 4) as u8, number: m.trim_end_matches('.').parse().ok(), runs: r });
                } else {
                    for i in k.all("image") { fb_picture(i, bins, out); }
                    out.push(Block::Para(r));
                }
            }
            "cite" | "epigraph" => { let from = out.len(); fb(k, deep, bins, out); out[from..].iter_mut().for_each(|b| if let Block::Para(r) = b { *b = Block::Quote(std::mem::take(r)) }); }
            "poem" | "stanza" | "annotation" => fb(k, deep, bins, out),
            "image" => fb_picture(k, bins, out),
            "table" => out.push(Block::Table(k.all("tr").iter().map(|r| r.els().map(|c| { let mut r = Vec::new(); fb_runs(c, &Run::default(), &mut r); r }).collect()).collect())),
            _ => {}
        }
    }
}

fn fb_runs(e: &El, look: &Run, out: &mut Runs) {
    for k in &e.kids {
        match k {
            Node::Text(t) => out.push(Run { text: t.replace(['\n', '\r'], " "), ..look.clone() }),
            Node::El(k) => {
                let mut l = look.clone();
                match k.local() {
                    "strong" => l.bold = true,
                    "emphasis" => l.italic = true,
                    "strikethrough" => l.strike = true,
                    "code" => l.code = true,
                    "a" => l.link = k.attr("href").filter(|h| !h.starts_with('#')).map(String::from),
                    _ => {}
                }
                fb_runs(k, &l, out);
            }
        }
    }
}

pub fn to_fb2(d: &Doc, title: &str) -> String {
    let runs = |r: &[Run]| -> String {
        r.iter().map(|r| {
            let mut t = esc(&r.text).replace('\n', " ");
            for (on, tag) in [(r.code, "code"), (r.strike, "strikethrough"), (r.italic, "emphasis"), (r.bold, "strong")] { if on { t = format!("<{tag}>{t}</{tag}>"); } }
            if let Some(l) = &r.link { t = format!("<a l:href=\"{}\">{t}</a>", esc(l)); }
            t
        }).collect()
    };
    let (mut body, mut bins, mut n) = (String::from("<section>"), String::new(), 0);
    for b in &d.blocks {
        match b {
            Block::Head(l, r) if *l <= 2 => { if body.ends_with("<section>") { body.truncate(body.len() - 9); } else { body += "</section>"; } body += &format!("<section><title><p>{}</p></title>", runs(r)); }
            Block::Head(_, r) => body += &format!("<subtitle>{}</subtitle>", runs(r)),
            Block::Para(r) => body += &format!("<p>{}</p>", runs(r)),
            Block::Quote(r) => body += &format!("<cite><p>{}</p></cite>", runs(r)),
            Block::Item { level, number, runs: r } => body += &format!("<p>{}{}\u{a0}{}</p>", "\u{a0}".repeat(*level as usize * 4), number.map_or("•".into(), |n| format!("{n}.")), runs(r)),
            Block::Code(t) => t.lines().for_each(|l| body += &format!("<p><code>{}</code></p>", esc(l).replace(' ', "\u{a0}"))),
            Block::Table(t) => body += &format!("<table>{}</table>", t.iter().map(|r| format!("<tr>{}</tr>", r.iter().map(|c| format!("<td>{}</td>", runs(c))).collect::<String>())).collect::<String>()),
            Block::Picture { data, ext, .. } => { n += 1; body += &format!("<image l:href=\"#p{n}.{ext}\"/>"); bins += &format!("<binary id=\"p{n}.{ext}\" content-type=\"{}\">{}</binary>", doc::mime(ext), doc::base64(data)); }
            Block::Rule | Block::Break => body += "<empty-line/>",
        }
    }
    if body.ends_with("<section>") { body += "<empty-line/>"; }
    body += "</section>";
    let (first, last) = d.author.rsplit_once(' ').unwrap_or(("", &d.author));
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<FictionBook xmlns=\"http://www.gribuser.ru/xml/fictionbook/2.0\" xmlns:l=\"http://www.w3.org/1999/xlink\"><description><title-info><genre>unrecognised</genre><author><first-name>{}</first-name><last-name>{}</last-name></author><book-title>{}</book-title><lang>{}</lang></title-info><document-info><author><nickname>Gyre</nickname></author><date>{}</date><id>gyre</id><version>1.0</version></document-info></description><body>{body}</body>{bins}</FictionBook>\n", esc(first), esc(last), esc(title), language(d), &date()[..10])
}

// ---------- Kindle ----------

pub fn mobi(p: &Path) -> Result<Doc> {
    let m = mobi::Mobi::from_path(p).map_err(|_| anyhow!("This book can not be read. Books from the Kindle shop are copy protected"))?;
    if !matches!(m.encryption(), mobi::headers::Encryption::No) {
        bail!("This book is copy protected");
    }
    let pics: Vec<Vec<u8>> = m.image_records().into_iter().map(|r| r.content.to_vec()).collect();
    let t = m.content_as_string_lossy().replace("<mbp:pagebreak", "<hr class=\"b\"").replace("recindex=", "src=");
    let mut d = doc::html(&t, &|n| {
        // `00012` in old books, `kindle:embed:000C` in base 32 in new ones
        let i = match n.strip_prefix("kindle:embed:") { Some(k) => usize::from_str_radix(k.split('?').next()?, 32).ok()?, None => n.parse().ok()? };
        pics.get(i.checked_sub(1)?).cloned()
    });
    d.title = m.title();
    d.author = m.author().unwrap_or_default();
    Ok(d)
}
