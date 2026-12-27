//! Files of Word, PowerPoint, LibreOffice, Pages and friends, which are all zip files with XML in them.

use crate::doc::{self, words, Block, Doc, Run, Runs};
use crate::xml::{self, esc, El, Node};
use crate::{layout, Cx};
use anyhow::{anyhow, bail, Result};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::path::Path;

/// A zip file whose parts are read by name.
pub struct Pack {
    z: zip::ZipArchive<Cursor<Vec<u8>>>,
    pub names: Vec<String>,
}

impl Pack {
    pub fn open(p: &Path) -> Result<Pack> {
        Pack::from(std::fs::read(p)?)
    }
    pub fn from(b: Vec<u8>) -> Result<Pack> {
        if b.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) {
            bail!("This file is locked with a password");
        }
        let z = zip::ZipArchive::new(Cursor::new(b)).map_err(|_| anyhow!("This file is damaged"))?;
        let names = z.file_names().filter_map(|n| n.ok().map(|n| n.into_owned())).collect();
        Ok(Pack { z, names })
    }
    pub fn get(&mut self, name: &str) -> Option<Vec<u8>> {
        let name = name.trim_start_matches('/').replace('\\', "/");
        let i = self.names.iter().position(|n| *n == name).or_else(|| self.names.iter().position(|n| n.eq_ignore_ascii_case(&name)))?;
        let own = self.names[i].clone();
        let f = self.z.by_name(&own).ok()?;
        // a small file can unpack to one that fills the memory
        let mut out = Vec::new();
        f.take(1 << 30).read_to_end(&mut out).ok()?;
        Some(out)
    }
    pub fn text(&mut self, name: &str) -> Option<String> {
        self.get(name).map(|b| crate::text::decode(&b))
    }
    pub fn xml(&mut self, name: &str) -> Option<El> {
        self.text(name).map(|t| xml::xml(&t))
    }
    /// What the ids in a part point to.
    fn links(&mut self, part: &str) -> HashMap<String, String> {
        let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
        let Some(x) = self.xml(&format!("{dir}{}_rels/{file}.rels", if dir.is_empty() { "" } else { "/" })) else { return HashMap::new() };
        x.all("Relationship").iter().filter_map(|r| {
            let t = r.attr("Target")?;
            let t = if r.attr("TargetMode") == Some("External") { t.to_string() } else { join(dir, t) };
            Some((r.attr("Id")?.to_string(), t))
        }).collect()
    }
}

/// `word` and `../media/a.png` make `media/a.png`.
pub fn join(dir: &str, t: &str) -> String {
    if let Some(t) = t.strip_prefix('/') {
        return t.into();
    }
    let mut p: Vec<&str> = dir.split('/').filter(|d| !d.is_empty()).collect();
    for s in t.split('/') {
        match s { ".." => { p.pop(); } "." | "" => {} s => p.push(s) }
    }
    p.join("/")
}

fn facts(z: &mut Pack, d: &mut Doc, part: &str) {
    if let Some(x) = z.xml(part) {
        d.title = x.find("title").map(|t| t.text().trim().to_string()).unwrap_or_default();
        d.author = x.find("creator").map(|t| t.text().trim().to_string()).unwrap_or_default();
    }
}

// ---------- Word ----------

#[derive(Default, Clone)]
struct Look {
    head: Option<u8>,
    quote: bool,
    code: bool,
    bold: bool,
    italic: bool,
    list: Option<(String, u8)>,
}

struct Word<'a> {
    z: &'a mut Pack,
    links: HashMap<String, String>,
    styles: HashMap<String, Look>,
    /// For each list and level: whether it has numbers, and where they start.
    lists: HashMap<(String, u8), (bool, u32)>,
    at: HashMap<(String, u8), u32>,
    out: Vec<Block>,
}

fn on(p: &El, name: &str) -> Option<bool> {
    p.child(name).map(|e| !matches!(e.attr("val"), Some("0" | "false" | "none" | "off")))
}

pub fn docx(p: &Path) -> Result<Doc> {
    let mut z = Pack::open(p)?;
    let main = z.links("").into_values().find(|t| t.ends_with("document.xml") || t.ends_with("document2.xml")).unwrap_or("word/document.xml".into());
    let x = z.xml(&main).ok_or_else(|| anyhow!("This document has no text in it"))?;
    let dir = main.rsplit_once('/').map_or("", |d| d.0).to_string();
    let mut styles: HashMap<String, Look> = HashMap::new();
    if let Some(s) = z.xml(&format!("{dir}/styles.xml")) {
        let all: HashMap<String, &El> = s.all("style").into_iter().filter_map(|e| Some((e.attr("styleId")?.to_string(), e))).collect();
        for (id, first) in &all {
            let mut l = Look::default();
            let mut e = *first;
            for _ in 0..12 {
                let name = e.child("name").and_then(|n| n.attr("val")).unwrap_or_default().to_lowercase();
                let ppr = e.child("pPr");
                l.head = l.head.or_else(|| ppr.and_then(|p| p.child("outlineLvl")).and_then(|o| o.attr("val")?.parse::<u8>().ok()).filter(|o| *o < 9).map(|o| o + 1)).or_else(|| if name == "title" { Some(1) } else { name.strip_prefix("heading ").and_then(|n| n.parse().ok()) });
                l.quote |= name.contains("quote");
                l.code |= name.contains("code") || name.contains("preformatted") || name == "plain text";
                if let Some(r) = e.child("rPr") {
                    l.bold |= on(r, "b") == Some(true);
                    l.italic |= on(r, "i") == Some(true);
                }
                if let (None, Some(n)) = (&l.list, ppr.and_then(|p| p.child("numPr"))) {
                    l.list = n.child("numId").and_then(|i| i.attr("val")).filter(|i| *i != "0").map(|i| (i.to_string(), n.child("ilvl").and_then(|l| l.attr("val")?.parse().ok()).unwrap_or(0)));
                }
                match e.child("basedOn").and_then(|b| b.attr("val")).and_then(|b| all.get(b)) { Some(n) => e = n, None => break }
            }
            // headings and quotes look that way by themselves
            if l.head.is_some() { l.bold = false; l.italic = false; }
            if l.quote { l.italic = false; }
            styles.insert(id.clone(), l);
        }
    }
    let mut lists = HashMap::new();
    if let Some(n) = z.xml(&format!("{dir}/numbering.xml")) {
        let base: HashMap<&str, &El> = n.all("abstractNum").into_iter().filter_map(|a| Some((a.attr("abstractNumId")?, a))).collect();
        for num in n.all("num") {
            let Some(id) = num.attr("numId") else { continue };
            let Some(a) = num.child("abstractNumId").and_then(|a| a.attr("val")).and_then(|a| base.get(a)) else { continue };
            for l in a.els().filter(|l| l.is("lvl")) {
                let Some(k) = l.attr("ilvl").and_then(|k| k.parse::<u8>().ok()) else { continue };
                let numbered = !matches!(l.child("numFmt").and_then(|f| f.attr("val")), Some("bullet" | "none") | None);
                let start = l.child("start").and_then(|s| s.attr("val")?.parse().ok()).unwrap_or(1);
                lists.insert((id.to_string(), k), (numbered, start));
            }
            for o in num.els().filter(|o| o.is("lvlOverride")) {
                if let (Some(k), Some(s)) = (o.attr("ilvl").and_then(|k| k.parse::<u8>().ok()), o.child("startOverride").and_then(|s| s.attr("val")?.parse().ok())) {
                    lists.entry((id.to_string(), k)).or_insert((true, s)).1 = s;
                }
            }
        }
    }
    let links = z.links(&main);
    let mut w = Word { z: &mut z, links, styles, lists, at: HashMap::new(), out: Vec::new() };
    w.body(x.find("body").unwrap_or(&x));
    let mut d = Doc { blocks: w.out, ..Default::default() };
    for part in ["footnotes", "endnotes"] {
        let part = format!("{dir}/{part}.xml");
        if let Some(n) = z.xml(&part) {
            let links = z.links(&part);
            let mut w = Word { z: &mut z, links, styles: HashMap::new(), lists: HashMap::new(), at: HashMap::new(), out: Vec::new() };
            for f in n.els().flat_map(|r| r.els()).filter(|f| f.attr("type").is_none()) {
                let from = w.out.len();
                w.body(f);
                if let Some(Block::Para(r)) = w.out.get_mut(from) { r.insert(0, Run::plain(format!("[{}] ", f.attr("id").unwrap_or_default()))); }
            }
            if !w.out.is_empty() {
                d.blocks.push(Block::Rule);
                d.blocks.extend(w.out);
            }
        }
    }
    // lines of code are one paragraph each
    let mut out: Vec<Block> = Vec::new();
    for b in d.blocks {
        match (out.last_mut(), b) {
            (Some(Block::Code(a)), Block::Code(b)) => { a.push('\n'); *a += &b; }
            (_, b) => out.push(b),
        }
    }
    d.blocks = out;
    facts(&mut z, &mut d, "docProps/core.xml");
    Ok(d)
}

impl Word<'_> {
    fn body(&mut self, b: &El) {
        for e in b.els() {
            match e.local() {
                "p" => self.para(e),
                "tbl" => self.table(e),
                "sdt" | "sdtContent" | "ins" | "smartTag" | "customXml" => self.body(e),
                _ => {}
            }
        }
    }
    fn table(&mut self, t: &El) {
        let mut rows = Vec::new();
        for r in t.els().filter(|r| r.is("tr")) {
            let mut row = Vec::new();
            for c in r.els().flat_map(|c| if c.is("sdt") { c.child("sdtContent").into_iter().flat_map(|s| s.els()).collect::<Vec<_>>() } else { vec![c] }).filter(|c| c.is("tc")) {
                let old = std::mem::take(&mut self.out);
                self.body(c);
                let own = std::mem::replace(&mut self.out, old);
                let mut runs: Runs = Vec::new();
                for b in own {
                    match b {
                        Block::Para(r) | Block::Head(_, r) | Block::Quote(r) | Block::Item { runs: r, .. } => {
                            if !runs.is_empty() { runs.push(Run::plain("\n")); }
                            runs.extend(r);
                        }
                        Block::Table(t) => for r in t { runs.push(Run::plain("\n")); r.into_iter().for_each(|c| { runs.extend(c); runs.push(Run::plain(" ")); }) },
                        p @ Block::Picture { .. } => self.out.push(p),
                        _ => {}
                    }
                }
                row.push(runs);
                let wide = c.child("tcPr").and_then(|p| p.child("gridSpan")).and_then(|s| s.attr("val")?.parse().ok()).unwrap_or(1usize);
                (1..wide.min(60)).for_each(|_| row.push(Vec::new()));
            }
            rows.push(row);
        }
        self.out.push(Block::Table(rows));
    }
    fn para(&mut self, p: &El) {
        let ppr = p.child("pPr");
        let style = ppr.and_then(|p| p.child("pStyle")).and_then(|s| s.attr("val")).and_then(|s| self.styles.get(s)).cloned().unwrap_or_default();
        let head = ppr.and_then(|p| p.child("outlineLvl")).and_then(|o| o.attr("val")?.parse::<u8>().ok()).filter(|o| *o < 9).map(|o| o + 1).or(style.head);
        let own = ppr.and_then(|p| p.child("numPr")).and_then(|n| Some((n.child("numId")?.attr("val")?.to_string(), n.child("ilvl").and_then(|l| l.attr("val")?.parse().ok()).unwrap_or(0))));
        let list = own.or(style.list.clone()).filter(|l| l.0 != "0");
        if ppr.and_then(|p| on(p, "pageBreakBefore")) == Some(true) {
            self.out.push(Block::Break);
        }
        let look = Run { bold: style.bold, italic: style.italic, ..Default::default() };
        let mut line: Runs = Vec::new();
        let mut after = Vec::new();
        self.runs(p, &look, &mut line, &mut after);
        let rule = ppr.and_then(|p| p.child("pBdr")).and_then(|b| b.child("bottom")).is_some();
        if words(&line).trim().is_empty() {
            if rule { self.out.push(Block::Rule); }
            if style.code { self.out.push(Block::Code(String::new())); }
        } else if style.code {
            self.out.push(Block::Code(words(&line)));
        } else if let Some(h) = head {
            self.out.push(Block::Head(h.min(6), line.into_iter().map(|r| Run { bold: false, ..r }).collect()));
        } else if style.quote {
            self.out.push(Block::Quote(line));
        } else if let Some((id, level)) = list {
            let (numbered, start) = self.lists.get(&(id.clone(), level)).copied().unwrap_or((false, 1));
            let n = self.at.entry((id.clone(), level)).and_modify(|n| *n += 1).or_insert(start);
            let number = numbered.then_some(*n);
            self.at.retain(|k, _| k.0 != id || k.1 <= level);
            self.out.push(Block::Item { level, number, runs: line });
        } else {
            self.out.push(Block::Para(line));
        }
        self.out.extend(after);
    }
    fn runs(&mut self, e: &El, look: &Run, line: &mut Runs, after: &mut Vec<Block>) {
        for k in e.els() {
            match k.local() {
                "r" => self.run(k, look, line, after),
                "hyperlink" => {
                    let to = k.attr("id").and_then(|i| self.links.get(i)).cloned();
                    self.runs(k, &Run { link: to.or(look.link.clone()), ..look.clone() }, line, after);
                }
                "fldSimple" | "ins" | "smartTag" | "sdt" | "sdtContent" | "bdo" | "dir" | "customXml" => self.runs(k, look, line, after),
                "oMath" | "oMathPara" => line.push(Run { text: k.text(), italic: true, ..look.clone() }),
                _ => {}
            }
        }
    }
    fn run(&mut self, r: &El, look: &Run, line: &mut Runs, after: &mut Vec<Block>) {
        let mut l = look.clone();
        if let Some(p) = r.child("rPr") {
            if on(p, "vanish") == Some(true) {
                return;
            }
            if let Some(s) = p.child("rStyle").and_then(|s| s.attr("val")).and_then(|s| self.styles.get(s)) {
                l.bold |= s.bold;
                l.italic |= s.italic;
                l.code |= s.code;
            }
            l.bold = on(p, "b").unwrap_or(l.bold);
            l.italic = on(p, "i").unwrap_or(l.italic);
            l.strike = on(p, "strike").unwrap_or(l.strike);
            l.under = on(p, "u").unwrap_or(l.under) && l.link.is_none();
        }
        self.inside(r, &l, line, after);
    }
    fn inside(&mut self, r: &El, l: &Run, line: &mut Runs, after: &mut Vec<Block>) {
        for k in r.els() {
            let mut say = |t: &str| line.push(Run { text: t.into(), ..l.clone() });
            match k.local() {
                "t" => say(&k.text()),
                "tab" | "ptab" => say("\t"),
                "br" if k.attr("type") == Some("page") => after.push(Block::Break),
                "br" | "cr" => say("\n"),
                "noBreakHyphen" => say("-"),
                "sym" => say("•"),
                "footnoteReference" | "endnoteReference" => say(&format!("[{}]", k.attr("id").unwrap_or_default())),
                "AlternateContent" => { if let Some(c) = k.child("Choice").or(k.child("Fallback")) { self.inside(c, l, line, after) } }
                "drawing" | "pict" | "object" => {
                    let id = k.find("blip").and_then(|b| b.attr("embed").or(b.attr("link"))).or_else(|| k.find("imagedata").and_then(|b| b.attr("id")));
                    let wide = k.find("extent").and_then(|e| e.attr("cx")?.parse::<f32>().ok()).map_or(0.0, |w| (w / 5_760_000.0).min(1.0));
                    if let Some(p) = id.and_then(|i| self.links.get(i).cloned()).and_then(|p| self.z.get(&p)).and_then(|b| doc::picture(b, wide)) {
                        after.push(p);
                    }
                    if let Some(t) = k.find("txbxContent") {
                        let old = std::mem::take(&mut self.out);
                        self.body(t);
                        after.extend(std::mem::replace(&mut self.out, old));
                    }
                }
                _ => {}
            }
        }
    }
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const DOC: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG: &str = "http://schemas.openxmlformats.org/package/2006";

pub fn pack(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for (n, b) in files {
        let plain = n == "mimetype" || n.ends_with(".png") || n.ends_with(".jpg");
        z.start_file(n.as_str(), o.compression_method(if plain { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated }))?;
        z.write_all(b)?;
    }
    Ok(z.finish()?.into_inner())
}

fn core(d: &Doc) -> String {
    format!("{HEAD}<cp:coreProperties xmlns:cp=\"{PKG}/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator></cp:coreProperties>", esc(&d.title), esc(&d.author))
}

fn rels(r: &[(String, String, String)]) -> String {
    let all: String = r.iter().map(|(id, kind, to)| format!("<Relationship Id=\"{id}\" Type=\"{kind}\" Target=\"{}\"{}/>", esc(to), if kind.ends_with("/hyperlink") { " TargetMode=\"External\"" } else { "" })).collect();
    format!("{HEAD}<Relationships xmlns=\"{PKG}/relationships\">{all}</Relationships>")
}

fn size_of(data: &[u8]) -> (f32, f32) {
    image::ImageReader::new(Cursor::new(data)).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok()).map_or((640.0, 480.0), |(w, h)| (w as f32, h as f32))
}

pub fn to_docx(d: &Doc) -> Result<Vec<u8>> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut r: Vec<(String, String, String)> = [("styles", "styles.xml"), ("numbering", "numbering.xml")].iter().enumerate().map(|(i, (k, f))| (format!("rId{}", i + 1), format!("{DOC}/{k}"), f.to_string())).collect();
    let mut body = String::new();
    let mut nums = String::new();
    let mut num = 1;
    // for each level: which list it is in and the last number
    let mut open: Vec<Option<(u32, u32)>> = Vec::new();
    let runs = |line: &[Run], r: &mut Vec<(String, String, String)>| -> String {
        let mut o = String::new();
        for x in line {
            let mut p = String::new();
            if x.link.is_some() { p += "<w:rStyle w:val=\"Hyperlink\"/>"; }
            if x.code { p += "<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Consolas\"/>"; }
            if x.bold { p += "<w:b/>"; }
            if x.italic { p += "<w:i/>"; }
            if x.strike { p += "<w:strike/>"; }
            if x.under { p += "<w:u w:val=\"single\"/>"; }
            let mut t = String::new();
            for (i, l) in x.text.replace("\r\n", "\n").split('\n').enumerate() {
                if i > 0 { t += "<w:br/>"; }
                for (j, s) in l.split('\t').enumerate() {
                    if j > 0 { t += "<w:tab/>"; }
                    if !s.is_empty() { t += &format!("<w:t xml:space=\"preserve\">{}</w:t>", esc(s)); }
                }
            }
            let own = format!("<w:r>{}{t}</w:r>", if p.is_empty() { p } else { format!("<w:rPr>{p}</w:rPr>") });
            match &x.link {
                Some(l) => { let id = format!("rId{}", r.len() + 1); r.push((id.clone(), format!("{DOC}/hyperlink"), l.clone())); o += &format!("<w:hyperlink r:id=\"{id}\">{own}</w:hyperlink>"); }
                None => o += &own,
            }
        }
        o
    };
    let para = |style: &str, more: &str, t: &str| format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/>{more}</w:pPr>{t}</w:p>");
    for b in &d.blocks {
        if !matches!(b, Block::Item { .. }) {
            open.clear();
        }
        match b {
            Block::Head(l, t) => body += &para(&format!("Heading{}", (*l).clamp(1, 6)), "", &runs(t, &mut r)),
            Block::Para(t) => body += &format!("<w:p>{}</w:p>", runs(t, &mut r)),
            Block::Quote(t) => body += &para("Quote", "", &runs(t, &mut r)),
            Block::Code(t) => t.replace("\r\n", "\n").split('\n').for_each(|l| body += &para("Code", "", &runs(&[Run::plain(l)], &mut r))),
            Block::Item { level, number, runs: t } => {
                let l = (*level).min(8) as usize;
                open.truncate(l + 1);
                open.resize(l + 1, None);
                let id = match (number, open[l]) {
                    (None, _) => 1,
                    (Some(n), Some((id, last))) if *n == last + 1 => { open[l] = Some((id, *n)); id }
                    (Some(n), _) => {
                        num += 1;
                        nums += &format!("<w:num w:numId=\"{num}\"><w:abstractNumId w:val=\"1\"/><w:lvlOverride w:ilvl=\"{l}\"><w:startOverride w:val=\"{n}\"/></w:lvlOverride></w:num>");
                        open[l] = Some((num, *n));
                        num
                    }
                };
                body += &para("ListParagraph", &format!("<w:numPr><w:ilvl w:val=\"{l}\"/><w:numId w:val=\"{id}\"/></w:numPr>"), &runs(t, &mut r));
            }
            Block::Table(t) => {
                let cols = t.iter().map(Vec::len).max().unwrap_or(1).max(1);
                let w = 9026 / cols;
                body += &format!("<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/><w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblLook w:val=\"04A0\" w:firstRow=\"1\"/></w:tblPr><w:tblGrid>{}</w:tblGrid>", format!("<w:gridCol w:w=\"{w}\"/>").repeat(cols));
                for (i, row) in t.iter().enumerate() {
                    body += if i == 0 && t.len() > 1 { "<w:tr><w:trPr><w:tblHeader/></w:trPr>" } else { "<w:tr>" };
                    for k in 0..cols {
                        let c = row.get(k).map(|c| runs(c, &mut r)).unwrap_or_default();
                        body += &format!("<w:tc><w:tcPr><w:tcW w:w=\"{w}\" w:type=\"dxa\"/>{}</w:tcPr><w:p><w:pPr><w:spacing w:before=\"40\" w:after=\"40\"/></w:pPr>{c}</w:p></w:tc>", if i == 0 && t.len() > 1 { "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F1F0F5\"/>" } else { "" });
                    }
                    body += "</w:tr>";
                }
                body += "</w:tbl><w:p/>";
            }
            Block::Picture { data, ext, wide } => {
                let n = files.len() + 1;
                let id = format!("rId{}", r.len() + 1);
                r.push((id.clone(), format!("{DOC}/image"), format!("media/image{n}.{ext}")));
                files.push((format!("word/media/image{n}.{ext}"), data.clone()));
                let (pw, ph) = size_of(data);
                let mut w = if *wide > 0.0 { wide * 5_760_000.0 } else { (pw * 9525.0).min(5_760_000.0) };
                let mut h = w * ph / pw.max(1.0);
                if h > 8_400_000.0 { w *= 8_400_000.0 / h; h = 8_400_000.0; }
                let (w, h) = (w as i64, h as i64);
                body += &format!("<w:p><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{w}\" cy=\"{h}\"/><wp:docPr id=\"{n}\" name=\"Picture {n}\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"Picture {n}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{id}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>");
            }
            Block::Rule => body += "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"C8C5D2\"/></w:pBdr></w:pPr></w:p>",
            Block::Break => body += "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>",
        }
    }
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let doc = format!("{HEAD}<w:document xmlns:w=\"{W}\" xmlns:r=\"{DOC}\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>");
    let heads: String = [36, 30, 26, 24, 22, 22].iter().enumerate().map(|(i, s)| format!("<w:style w:type=\"paragraph\" w:styleId=\"Heading{0}\"><w:name w:val=\"heading {0}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before=\"{1}\" w:after=\"80\"/><w:outlineLvl w:val=\"{i}\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"{s}\"/></w:rPr></w:style>", i + 1, if i == 0 { 240 } else { 280 })).collect();
    let styles = format!("{HEAD}<w:styles xmlns:w=\"{W}\"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:eastAsia=\"Yu Gothic\" w:cs=\"Arial\"/><w:sz w:val=\"22\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"140\" w:line=\"271\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>{heads}<w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\"><w:name w:val=\"List Paragraph\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"60\"/></w:pPr></w:style><w:style w:type=\"paragraph\" w:styleId=\"Quote\"><w:name w:val=\"Quote\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:pBdr><w:left w:val=\"single\" w:sz=\"18\" w:space=\"10\" w:color=\"C8C5D2\"/></w:pBdr><w:ind w:left=\"400\"/></w:pPr><w:rPr><w:i/><w:color w:val=\"55525F\"/></w:rPr></w:style><w:style w:type=\"paragraph\" w:styleId=\"Code\"><w:name w:val=\"Code\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F4F3F7\"/><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:rPr><w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Consolas\"/><w:noProof/><w:sz w:val=\"19\"/></w:rPr></w:style><w:style w:type=\"character\" w:styleId=\"Hyperlink\"><w:name w:val=\"Hyperlink\"/><w:rPr><w:color w:val=\"4B34C4\"/><w:u w:val=\"single\"/></w:rPr></w:style><w:style w:type=\"table\" w:styleId=\"TableGrid\"><w:name w:val=\"Table Grid\"/><w:tblPr><w:tblBorders>{}</w:tblBorders><w:tblCellMar><w:left w:w=\"108\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style></w:styles>", ["top", "left", "bottom", "right", "insideH", "insideV"].map(|s| format!("<w:{s} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"C8C5D2\"/>")).concat());
    let level = |bullet: bool| -> String { (0..9).map(|i| format!("<w:lvl w:ilvl=\"{i}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{}\"/><w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>", if bullet { "bullet" } else { "decimal" }, if bullet { ["•", "◦", "▪"][i % 3].to_string() } else { format!("%{}.", i + 1) }, 720 + i * 360)).collect() };
    let numbering = format!("{HEAD}<w:numbering xmlns:w=\"{W}\"><w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{}</w:abstractNum><w:abstractNum w:abstractNumId=\"1\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{}</w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>{nums}</w:numbering>", level(true), level(false));
    let types = format!("{HEAD}<Types xmlns=\"{PKG}/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpg\" ContentType=\"image/jpeg\"/><Default Extension=\"gif\" ContentType=\"image/gif\"/>{}<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>", [("document", "document.main"), ("styles", "styles"), ("numbering", "numbering")].map(|(f, k)| format!("<Override PartName=\"/word/{f}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.{k}+xml\"/>")).concat());
    let top = rels(&[("rId1".into(), format!("{DOC}/officeDocument"), "word/document.xml".into()), ("rId2".into(), format!("{PKG}/relationships/metadata/core-properties"), "docProps/core.xml".into())]);
    let mut all: Vec<(String, Vec<u8>)> = [("[Content_Types].xml", types), ("_rels/.rels", top), ("docProps/core.xml", core(d)), ("word/document.xml", doc), ("word/styles.xml", styles), ("word/numbering.xml", numbering), ("word/_rels/document.xml.rels", rels(&r))].into_iter().map(|(n, t)| (n.to_string(), t.into_bytes())).collect();
    all.extend(files);
    pack(&all)
}

// ---------- LibreOffice ----------

struct Odf {
    z: Option<Pack>,
    text: HashMap<String, Run>,
    para: HashMap<String, (Look, bool)>,
    /// Which levels of a list style have numbers.
    lists: HashMap<String, Vec<bool>>,
    out: Vec<Block>,
}

fn odf(p: &Path) -> Result<(Odf, El, Doc)> {
    let b = std::fs::read(p)?;
    let (mut z, x) = if b.starts_with(b"PK") {
        let mut z = Pack::from(b)?;
        if z.text("META-INF/manifest.xml").is_some_and(|m| m.contains("encryption-data")) {
            bail!("This file is locked with a password");
        }
        let x = z.xml("content.xml").ok_or_else(|| anyhow!("This document has no text in it"))?;
        (Some(z), x)
    } else {
        (None, xml::xml(&crate::text::decode(&b)))
    };
    let more = z.as_mut().and_then(|z| z.xml("styles.xml"));
    let mut o = Odf { z: None, text: HashMap::new(), para: HashMap::new(), lists: HashMap::new(), out: Vec::new() };
    for root in more.iter().chain([&x]) {
        for s in root.all("style") {
            let Some(name) = s.attr("style:name") else { continue };
            let t = s.child("text-properties");
            let has = |k: &str, v: &str| t.and_then(|t| t.attr(k)).is_some_and(|a| a.contains(v));
            let line = |k: &str| t.and_then(|t| t.attr(k)).is_some_and(|a| a != "none");
            let look = Run { bold: has("font-weight", "bold"), italic: has("font-style", "italic"), under: line("text-underline-style"), strike: line("text-line-through-style"), code: has("style:font-name", "Mono") || has("style:font-name", "Consolas") || has("style:font-name", "Courier"), ..Default::default() };
            if s.attr("style:family") == Some("text") {
                o.text.insert(name.into(), look);
            } else if s.attr("style:family") == Some("paragraph") {
                let own = format!("{name} {}", s.attr("parent-style-name").unwrap_or_default()).to_lowercase();
                let up = s.attr("parent-style-name").and_then(|p| o.para.get(p)).map(|p| p.0.clone()).unwrap_or_default();
                let l = Look { quote: up.quote || own.contains("quot"), code: up.code || own.contains("preformatted") || own.contains("code"), bold: look.bold || up.bold, italic: look.italic || up.italic, ..Default::default() };
                let brk = s.child("paragraph-properties").and_then(|p| p.attr("break-before")) == Some("page");
                o.para.insert(name.into(), (l, brk));
            }
        }
        for l in root.all("list-style") {
            if let Some(n) = l.attr("style:name") {
                o.lists.insert(n.into(), l.els().map(|k| k.is("list-level-style-number")).collect());
            }
        }
    }
    let mut d = Doc::default();
    if let Some(m) = z.as_mut().and_then(|z| z.xml("meta.xml")) {
        d.title = m.find("title").map(|t| t.text()).unwrap_or_default();
        d.author = m.find("creator").or(m.find("initial-creator")).map(|t| t.text()).unwrap_or_default();
    }
    o.z = z;
    Ok((o, x, d))
}

pub fn odt(p: &Path) -> Result<Doc> {
    let (mut o, x, mut d) = odf(p)?;
    let body = x.find("body").and_then(|b| b.child("text")).ok_or_else(|| anyhow!("This document has no text in it"))?;
    o.body(body);
    for b in o.out {
        match (d.blocks.last_mut(), b) {
            (Some(Block::Code(a)), Block::Code(b)) => { a.push('\n'); *a += &b; }
            (_, b) => d.blocks.push(b),
        }
    }
    Ok(d)
}

impl Odf {
    fn body(&mut self, b: &El) {
        for e in b.els() {
            match e.local() {
                "p" => self.para(e, None),
                "h" => self.para(e, Some(Into::Head(e.attr("outline-level").and_then(|l| l.parse().ok()).unwrap_or(1)))),
                "list" => self.list(e, 0, None),
                "table" => self.table(e),
                "section" | "index-body" | "table-of-content" | "tracked-changes" if !e.is("tracked-changes") => self.body(e),
                "frame" | "g" | "custom-shape" | "text-box" => self.frame(e),
                "soft-page-break" => {}
                _ => {}
            }
        }
    }
    fn table(&mut self, e: &El) {
        let mut rows = Vec::new();
        e.walk(&mut |r| if r.is("table-row") { rows.push(r) });
        let mut t = Vec::new();
        for r in rows {
            let mut row: Vec<Runs> = Vec::new();
            for c in r.els().filter(|c| c.is("table-cell") || c.is("covered-table-cell")) {
                let old = std::mem::take(&mut self.out);
                self.body(c);
                let own = std::mem::replace(&mut self.out, old);
                let mut runs: Runs = Vec::new();
                for b in own {
                    if let Block::Para(r) | Block::Head(_, r) | Block::Item { runs: r, .. } | Block::Quote(r) = b {
                        if !runs.is_empty() { runs.push(Run::plain("\n")); }
                        runs.extend(r);
                    }
                }
                let n = c.attr("number-columns-repeated").and_then(|n| n.parse().ok()).unwrap_or(1usize).min(64);
                (0..n).for_each(|_| row.push(runs.clone()));
            }
            t.push(row);
        }
        self.out.push(Block::Table(t));
    }
    fn list(&mut self, e: &El, level: u8, style: Option<String>) {
        let style = e.attr("text:style-name").map(String::from).or(style);
        let numbered = style.as_ref().and_then(|s| self.lists.get(s)).and_then(|l| l.get(level as usize)).copied().unwrap_or(false);
        let mut n = 0;
        for i in e.els().filter(|i| i.is("list-item") || i.is("list-header")) {
            n = i.attr("start-value").and_then(|s| s.parse().ok()).unwrap_or(n + 1);
            let mut first = true;
            for k in i.els() {
                match k.local() {
                    "list" => self.list(k, level + 1, style.clone()),
                    "p" | "h" if first => { self.para(k, Some(Into::Item(level, numbered.then_some(n)))); first = false; }
                    "p" | "h" => self.para(k, None),
                    _ => {}
                }
            }
        }
    }
    fn para(&mut self, e: &El, into: Option<Into>) {
        let (look, brk) = e.attr("text:style-name").and_then(|s| self.para.get(s)).cloned().unwrap_or_default();
        if brk {
            self.out.push(Block::Break);
        }
        let head = matches!(into, Some(Into::Head(_)));
        let base = Run { bold: look.bold && !head, italic: look.italic && !head && !look.quote, ..Default::default() };
        let (mut line, mut after) = (Vec::new(), Vec::new());
        self.runs(e, &base, &mut line, &mut after);
        let empty = words(&line).trim().is_empty();
        if look.code {
            self.out.push(Block::Code(words(&line)));
        } else if !empty {
            self.out.push(match into {
                Some(Into::Head(l)) => Block::Head(l.clamp(1, 6), line),
                Some(Into::Item(level, number)) => Block::Item { level, number, runs: line },
                None if look.quote => Block::Quote(line),
                None => Block::Para(line),
            });
        }
        self.out.extend(after);
    }
    fn runs(&mut self, e: &El, look: &Run, line: &mut Runs, after: &mut Vec<Block>) {
        for k in &e.kids {
            match k {
                Node::Text(t) => line.push(Run { text: t.replace(['\n', '\r'], " "), ..look.clone() }),
                Node::El(k) => match k.local() {
                    "span" => {
                        let s = k.attr("text:style-name").and_then(|s| self.text.get(s)).cloned().unwrap_or_default();
                        self.runs(k, &Run { bold: look.bold | s.bold, italic: look.italic | s.italic, under: look.under | s.under, strike: look.strike | s.strike, code: look.code | s.code, ..look.clone() }, line, after);
                    }
                    "a" => self.runs(k, &Run { link: k.attr("href").map(String::from), ..look.clone() }, line, after),
                    "s" => line.push(Run { text: " ".repeat(k.attr("text:c").and_then(|c| c.parse().ok()).unwrap_or(1usize).min(500)), ..look.clone() }),
                    "tab" => line.push(Run { text: "\t".into(), ..look.clone() }),
                    "line-break" => line.push(Run { text: "\n".into(), ..look.clone() }),
                    "note" => { line.push(Run { text: format!("[{}]", k.child("note-citation").map(|c| c.text()).unwrap_or_default()), ..look.clone() }); if let Some(b) = k.child("note-body") { after.push(Block::Quote(vec![Run::plain(b.text())])); } }
                    "frame" | "g" | "custom-shape" => { let old = std::mem::take(&mut self.out); self.frame(k); after.extend(std::mem::replace(&mut self.out, old)); }
                    "annotation" | "bookmark" => {}
                    _ => self.runs(k, look, line, after),
                },
            }
        }
    }
    fn frame(&mut self, f: &El) {
        let wide = f.attr("svg:width").map_or(0.0, |w| { let n: f32 = w.trim_end_matches(char::is_alphabetic).parse().unwrap_or(0.0); (n * if w.ends_with("in") { 2.54 } else if w.ends_with("mm") { 0.1 } else if w.ends_with("pt") { 0.0353 } else { 1.0 } / 16.0).min(1.0) });
        // a frame holds the same thing in several forms, best first
        for k in f.els() {
            match k.local() {
                "image" => {
                    let data = match k.attr("href") { Some(h) => self.z.as_mut().and_then(|z| z.get(h.trim_start_matches("./"))), None => k.child("binary-data").map(|b| doc::unbase64(&b.text())) };
                    if let Some(p) = data.and_then(|d| doc::picture(d, wide)) {
                        self.out.push(p);
                        return;
                    }
                }
                "text-box" | "g" | "frame" | "custom-shape" => self.body(k),
                "table" => self.table(k),
                "p" => self.para(k, None),
                "list" => self.list(k, 0, None),
                _ => {}
            }
        }
    }
}
enum Into { Head(u8), Item(u8, Option<u32>) }

pub fn odp(p: &Path) -> Result<Doc> {
    let (mut o, x, mut d) = odf(p)?;
    for page in x.all("page") {
        o.out.push(Block::Break);
        for f in page.els().filter(|f| matches!(f.local(), "frame" | "custom-shape" | "g")) {
            let title = matches!(f.attr("presentation:class"), Some("title"));
            let old = std::mem::take(&mut o.out);
            o.frame(f);
            let own = std::mem::replace(&mut o.out, old);
            o.out.extend(own.into_iter().map(|b| match b { Block::Para(r) if title => Block::Head(2, r), b => b }));
        }
    }
    d.blocks = o.out;
    Ok(d)
}

pub fn to_odt(d: &Doc) -> Result<Vec<u8>> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut body = String::new();
    let runs = |line: &[Run]| -> String {
        let mut o = String::new();
        for r in line {
            let mut t = String::new();
            let mut gap = false;
            for c in r.text.replace("\r\n", "\n").chars() {
                match c {
                    '\n' => t += "<text:line-break/>",
                    '\t' => t += "<text:tab/>",
                    ' ' if gap => t += "<text:s/>",
                    c => t += &esc(&c.to_string()),
                }
                gap = c == ' ';
            }
            let bits = r.bold as u8 | (r.italic as u8) << 1 | (r.under as u8) << 2 | (r.strike as u8) << 3 | (r.code as u8) << 4;
            if bits > 0 { t = format!("<text:span text:style-name=\"T{bits}\">{t}</text:span>"); }
            if let Some(l) = &r.link { t = format!("<text:a xlink:type=\"simple\" xlink:href=\"{}\">{t}</text:a>", esc(l)); }
            o += &t;
        }
        o
    };
    let mut i = 0;
    let mut tables = 0;
    while i < d.blocks.len() {
        match &d.blocks[i] {
            Block::Item { .. } => { let end = d.blocks[i..].iter().position(|b| !matches!(b, Block::Item { .. })).map_or(d.blocks.len(), |e| i + e); odt_list(&d.blocks[i..end], 0, &runs, &mut body); i = end; continue; }
            Block::Head(l, r) => { let l = (*l).clamp(1, 6); body += &format!("<text:h text:style-name=\"Heading_20_{l}\" text:outline-level=\"{l}\">{}</text:h>", runs(r)); }
            Block::Para(r) => body += &format!("<text:p text:style-name=\"Text_20_body\">{}</text:p>", runs(r)),
            Block::Quote(r) => body += &format!("<text:p text:style-name=\"Quotations\">{}</text:p>", runs(r)),
            Block::Code(t) => t.replace("\r\n", "\n").split('\n').for_each(|l| { let lead = l.len() - l.trim_start_matches(' ').len(); body += &format!("<text:p text:style-name=\"Preformatted_20_Text\">{}{}</text:p>", if lead > 0 { format!("<text:s text:c=\"{lead}\"/>") } else { String::new() }, runs(&[Run::plain(&l[lead..])])); }),
            Block::Table(t) => {
                tables += 1;
                let cols = t.iter().map(Vec::len).max().unwrap_or(1).max(1);
                body += &format!("<table:table table:name=\"Table{tables}\"><table:table-column table:number-columns-repeated=\"{cols}\"/>");
                for (k, r) in t.iter().enumerate() {
                    body += "<table:table-row>";
                    for c in 0..cols { body += &format!("<table:table-cell table:style-name=\"{}\" office:value-type=\"string\"><text:p>{}</text:p></table:table-cell>", if k == 0 && t.len() > 1 { "CH" } else { "C" }, r.get(c).map(|c| runs(c)).unwrap_or_default()); }
                    body += "</table:table-row>";
                }
                body += "</table:table><text:p/>";
            }
            Block::Picture { data, ext, wide } => {
                let n = files.len() + 1;
                let (pw, ph) = size_of(data);
                let mut w = if *wide > 0.0 { wide * 16.0 } else { (pw / 96.0 * 2.54).min(16.0) };
                let mut h = w * ph / pw.max(1.0);
                if h > 23.0 { w *= 23.0 / h; h = 23.0; }
                files.push((format!("Pictures/{n}.{ext}"), data.clone()));
                body += &format!("<text:p text:style-name=\"Text_20_body\"><draw:frame draw:name=\"p{n}\" text:anchor-type=\"as-char\" svg:width=\"{w:.2}cm\" svg:height=\"{h:.2}cm\"><draw:image xlink:href=\"Pictures/{n}.{ext}\" xlink:type=\"simple\" xlink:show=\"embed\" xlink:actuate=\"onLoad\"/></draw:frame></text:p>");
            }
            Block::Rule => body += "<text:p text:style-name=\"Rule\"/>",
            Block::Break => body += "<text:p text:style-name=\"Break\"/>",
        }
        i += 1;
    }
    const NS: &str = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:draw=\"urn:oasis:names:tc:opendocument:xmlns:drawing:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\" office:version=\"1.3\"";
    let spans: String = (1u8..32).map(|b| format!("<style:style style:name=\"T{b}\" style:family=\"text\"><style:text-properties{}{}{}{}{}/></style:style>", if b & 1 > 0 { " fo:font-weight=\"bold\"" } else { "" }, if b & 2 > 0 { " fo:font-style=\"italic\"" } else { "" }, if b & 4 > 0 { " style:text-underline-style=\"solid\"" } else { "" }, if b & 8 > 0 { " style:text-line-through-style=\"solid\"" } else { "" }, if b & 16 > 0 { " style:font-name=\"Consolas\" fo:font-family=\"Consolas\"" } else { "" })).collect();
    let level = |k: usize, num: bool| format!("<text:list-level-style-{} text:level=\"{}\" {}><style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" fo:text-indent=\"-0.6cm\" fo:margin-left=\"{:.1}cm\"/></style:list-level-properties></text:list-level-style-{0}>", if num { "number" } else { "bullet" }, k + 1, if num { "style:num-format=\"1\" style:num-suffix=\".\"".to_string() } else { format!("text:bullet-char=\"{}\"", ["•", "◦", "▪"][k % 3]) }, 1.2 + k as f32 * 0.6);
    let list = |n: &str, num: bool| format!("<text:list-style style:name=\"{n}\">{}</text:list-style>", (0..9).map(|k| level(k, num)).collect::<String>());
    let cell = |n: &str, fill: &str| format!("<style:style style:name=\"{n}\" style:family=\"table-cell\"><style:table-cell-properties fo:padding=\"0.12cm\" fo:border=\"0.5pt solid #c8c5d2\"{fill}/></style:style>");
    let content = format!("{HEAD}<office:document-content {NS}><office:automatic-styles>{spans}{}{}{}{}<style:style style:name=\"Break\" style:family=\"paragraph\"><style:paragraph-properties fo:break-before=\"page\"/></style:style></office:automatic-styles><office:body><office:text>{body}</office:text></office:body></office:document-content>", list("LB", false), list("LN", true), cell("C", ""), cell("CH", " fo:background-color=\"#f1f0f5\""));
    let p = |n: &str, up: &str, pp: &str, tp: &str| format!("<style:style style:name=\"{n}\" style:display-name=\"{}\" style:family=\"paragraph\"{up}><style:paragraph-properties {pp}/><style:text-properties {tp}/></style:style>", n.replace("_20_", " "));
    let up = " style:parent-style-name=\"Standard\"";
    let heads: String = [18, 15, 13, 12, 11, 11].iter().enumerate().map(|(i, s)| p(&format!("Heading_20_{}", i + 1), &format!("{up} style:default-outline-level=\"{}\"", i + 1), "fo:margin-top=\"0.5cm\" fo:margin-bottom=\"0.15cm\" fo:keep-with-next=\"always\"", &format!("fo:font-size=\"{s}pt\" fo:font-weight=\"bold\""))).collect();
    let styles = format!("{HEAD}<office:document-styles {NS}><office:styles>{}{}{heads}{}{}{}</office:styles><office:automatic-styles><style:page-layout style:name=\"pm\"><style:page-layout-properties fo:page-width=\"21cm\" fo:page-height=\"29.7cm\" fo:margin=\"2.5cm\"/></style:page-layout></office:automatic-styles><office:master-styles><style:master-page style:name=\"Standard\" style:page-layout-name=\"pm\"/></office:master-styles></office:document-styles>", p("Standard", "", "", "fo:font-size=\"11pt\" fo:font-family=\"Calibri\""), p("Text_20_body", up, "fo:margin-bottom=\"0.25cm\" fo:line-height=\"115%\"", ""), p("Quotations", up, "fo:margin-left=\"0.8cm\" fo:border-left=\"2pt solid #c8c5d2\" fo:padding-left=\"0.3cm\" fo:margin-bottom=\"0.25cm\"", "fo:font-style=\"italic\""), p("Preformatted_20_Text", up, "fo:background-color=\"#f4f3f7\"", "style:font-name=\"Consolas\" fo:font-family=\"Consolas\" fo:font-size=\"9.5pt\""), p("Rule", up, "fo:border-bottom=\"0.75pt solid #c8c5d2\" fo:margin-bottom=\"0.3cm\"", ""));
    let meta = format!("{HEAD}<office:document-meta {NS}><office:meta><dc:title>{}</dc:title><dc:creator>{}</dc:creator></office:meta></office:document-meta>", esc(&d.title), esc(&d.author));
    let kind = "application/vnd.oasis.opendocument.text";
    let man: String = files.iter().map(|f| (f.0.clone(), doc::mime(f.0.rsplit('.').next().unwrap_or("png")))).chain(["content.xml", "styles.xml", "meta.xml"].map(|f| (f.to_string(), "text/xml"))).map(|(f, t)| format!("<manifest:file-entry manifest:full-path=\"{f}\" manifest:media-type=\"{t}\"/>")).collect();
    let man = format!("{HEAD}<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\"><manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.3\" manifest:media-type=\"{kind}\"/>{man}</manifest:manifest>");
    let mut all: Vec<(String, Vec<u8>)> = [("mimetype", kind.to_string()), ("content.xml", content), ("styles.xml", styles), ("meta.xml", meta), ("META-INF/manifest.xml", man)].into_iter().map(|(n, t)| (n.to_string(), t.into_bytes())).collect();
    all.extend(files);
    pack(&all)
}

/// Items of one level and everything under them, as lists inside lists.
fn odt_list(items: &[Block], level: u8, runs: &dyn Fn(&[Run]) -> String, o: &mut String) {
    let of = |b: &Block| match b { Block::Item { level, number, .. } => (*level, number.is_some()), _ => (0, false) };
    let mut i = 0;
    while i < items.len() {
        let numbered = of(&items[i]).1 && of(&items[i]).0 <= level;
        *o += &format!("<text:list text:style-name=\"{}\">", if numbered { "LN" } else { "LB" });
        let mut last = None;
        while i < items.len() {
            let Block::Item { level: l, number, runs: r } = &items[i] else { break };
            if *l <= level {
                if number.is_some() != numbered { break; }
                let start = match (number, last) { (Some(n), None) if *n != 1 => format!(" text:start-value=\"{n}\""), (Some(n), Some(p)) if *n != p + 1 => format!(" text:start-value=\"{n}\""), _ => String::new() };
                last = *number;
                *o += &format!("<text:list-item{start}><text:p text:style-name=\"Standard\">{}</text:p>", runs(r));
                i += 1;
            } else {
                *o += "<text:list-item>";
            }
            let end = items[i..].iter().position(|b| of(b).0 <= level).map_or(items.len(), |e| i + e);
            if end > i {
                odt_list(&items[i..end], level + 1, runs, o);
                i = end;
            }
            *o += "</text:list-item>";
        }
        *o += "</text:list>";
    }
}

// ---------- PowerPoint ----------

pub fn pptx(p: &Path) -> Result<Doc> {
    let mut z = Pack::open(p)?;
    let x = z.xml("ppt/presentation.xml").ok_or_else(|| anyhow!("There are no slides in this file"))?;
    let links = z.links("ppt/presentation.xml");
    let mut d = Doc::default();
    for s in x.all("sldId") {
        let Some(part) = s.attr("r:id").and_then(|i| links.get(i)) else { continue };
        let Some(slide) = z.xml(part) else { continue };
        let own = z.links(part);
        d.blocks.push(Block::Break);
        if let Some(t) = slide.find("spTree") {
            shapes(t, &own, &mut z, &mut d.blocks);
        }
        if let Some(n) = own.values().find(|v| v.contains("notesSlide")).cloned().and_then(|n| z.xml(&n)) {
            let t: Vec<String> = n.all("sp").iter().filter(|s| s.find("ph").and_then(|p| p.attr("type")) == Some("body")).flat_map(|s| s.all("p")).map(|p| p.text()).filter(|t| !t.trim().is_empty()).collect();
            if !t.is_empty() { d.blocks.push(Block::Quote(vec![Run::plain(t.join("\n"))])); }
        }
    }
    facts(&mut z, &mut d, "docProps/core.xml");
    Ok(d)
}

fn shapes(t: &El, links: &HashMap<String, String>, z: &mut Pack, out: &mut Vec<Block>) {
    for s in t.els() {
        match s.local() {
            "sp" => {
                let ph = s.find("ph");
                let kind = ph.map(|p| p.attr("type").unwrap_or("obj"));
                if matches!(kind, Some("sldNum" | "dt" | "ftr")) {
                    continue;
                }
                let title = matches!(kind, Some("title" | "ctrTitle"));
                for p in s.child("txBody").into_iter().flat_map(|b| b.els()).filter(|p| p.is("p")) {
                    let line = slide_runs(p, links);
                    if words(&line).trim().is_empty() { continue; }
                    let pp = p.child("pPr");
                    let level = pp.and_then(|p| p.attr("lvl")?.parse().ok()).unwrap_or(0);
                    let own = pp.is_some_and(|p| p.child("buChar").is_some() || p.child("buAutoNum").is_some());
                    let item = own || (matches!(kind, Some("body" | "obj")) && !pp.is_some_and(|p| p.child("buNone").is_some()));
                    out.push(if title { Block::Head(2, line) } else if item { Block::Item { level, number: None, runs: line } } else { Block::Para(line) });
                }
            }
            "grpSp" => shapes(s, links, z, out),
            "pic" => {
                let wide = s.find("ext").and_then(|e| e.attr("cx")?.parse::<f32>().ok()).map_or(0.0, |w| (w / 12_192_000.0).min(1.0));
                if let Some(p) = s.find("blip").and_then(|b| b.attr("embed")).and_then(|i| links.get(i)).and_then(|n| z.get(n)).and_then(|b| doc::picture(b, wide)) { out.push(p); }
            }
            "graphicFrame" => {
                if let Some(t) = s.find("tbl") {
                    out.push(Block::Table(t.els().filter(|r| r.is("tr")).map(|r| r.els().filter(|c| c.is("tc")).map(|c| {
                        let mut runs = Vec::new();
                        for p in c.all("p") { if !runs.is_empty() { runs.push(Run::plain("\n")); } runs.extend(slide_runs(p, links)); }
                        runs
                    }).collect()).collect()));
                } else {
                    // charts and diagrams at least give their words
                    let ids: Vec<&String> = s.all("chart").iter().chain(&s.all("relIds")).filter_map(|c| c.attrs.iter().find_map(|a| links.get(&a.1))).collect();
                    for n in ids {
                        let t: Vec<String> = z.xml(n).map(|x| x.all("t").iter().map(|t| t.text()).filter(|t| !t.trim().is_empty()).collect()).unwrap_or_default();
                        if !t.is_empty() { out.push(Block::Para(vec![Run::plain(t.join(", "))])); }
                    }
                }
            }
            "AlternateContent" => { if let Some(c) = s.child("Choice").or(s.child("Fallback")) { shapes(c, links, z, out) } }
            _ => {}
        }
    }
}

fn slide_runs(p: &El, links: &HashMap<String, String>) -> Runs {
    let mut line = Vec::new();
    for r in p.els() {
        match r.local() {
            "r" | "fld" => {
                let pr = r.child("rPr");
                let yes = |k: &str| pr.and_then(|p| p.attr(k)).is_some_and(|v| matches!(v, "1" | "true"));
                let link = pr.and_then(|p| p.child("hlinkClick")).and_then(|h| h.attr("id")).and_then(|i| links.get(i)).filter(|l| l.contains(':')).cloned();
                line.push(Run { bold: yes("b"), italic: yes("i"), under: pr.and_then(|p| p.attr("u")).is_some_and(|u| u != "none"), strike: pr.and_then(|p| p.attr("strike")).is_some_and(|u| u != "noStrike"), link, ..Run::plain(r.child("t").map(|t| t.text()).unwrap_or_default()) });
            }
            "br" => line.push(Run::plain("\n")),
            _ => {}
        }
    }
    line
}

#[derive(Default)]
struct Slide<'a> { title: Option<&'a Runs>, text: Vec<&'a Block>, table: Option<&'a [Vec<Runs>]>, head: Option<&'a Vec<Runs>>, pic: Option<(&'a Vec<u8>, &'a str)>, lines: usize }

pub fn to_pptx(d: &Doc, title: &str) -> Result<Vec<u8>> {
    let mut slides: Vec<Slide> = vec![Slide::default()];
    let blank = |s: &Slide| s.title.is_none() && s.text.is_empty() && s.table.is_none() && s.pic.is_none();
    let long = |b: &Block| { let t = match b { Block::Code(t) => return t.lines().count(), Block::Para(r) | Block::Quote(r) | Block::Item { runs: r, .. } | Block::Head(_, r) => words(r), _ => return 1 }; t.lines().map(|l| 1 + l.chars().count() / 82).sum::<usize>().max(1) };
    let room = 13;
    for b in &d.blocks {
        let last = slides.last().map(|s| (s.title, blank(s))).unwrap_or((None, true));
        let head = last.0;
        let Some(s) = slides.last_mut() else { continue };
        match b {
            Block::Break => if !last.1 { slides.push(Slide::default()) },
            Block::Head(l, r) if *l <= 2 => if last.1 { s.title = Some(r) } else { slides.push(Slide { title: Some(r), ..Default::default() }) },
            Block::Table(t) => {
                let rows = t.get(1..).unwrap_or_default();
                for (i, c) in rows.chunks(11).enumerate().chain(rows.is_empty().then_some((0, &t[..]))) {
                    if i > 0 || slides.last().is_some_and(|s| !s.text.is_empty() || s.table.is_some() || s.pic.is_some()) { slides.push(Slide { title: head, ..Default::default() }); }
                    if let Some(s) = slides.last_mut() { s.table = Some(c); s.head = (!rows.is_empty()).then(|| &t[0]); }
                }
            }
            Block::Picture { data, ext, .. } => {
                if s.pic.is_some() || s.table.is_some() || s.lines > 9 { slides.push(Slide { title: head, ..Default::default() }); }
                if let Some(s) = slides.last_mut() { s.pic = Some((data, ext)); }
            }
            Block::Rule => {}
            b => {
                let n = long(b);
                let max = if s.pic.is_some() { 9 } else { room };
                if s.table.is_some() || (s.lines > 0 && s.lines + n > max) { slides.push(Slide { title: head, ..Default::default() }); }
                if let Some(s) = slides.last_mut() { s.text.push(b); s.lines += n; }
            }
        }
    }
    slides.retain(|s| !blank(s));
    const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut media = 0;
    let runs = |r: &[Run], size: u32, links: &mut Vec<(String, String, String)>, bold: bool| -> String {
        r.iter().map(|r| {
            let link = r.link.as_ref().map(|l| { let id = format!("rId{}", links.len() + 1); links.push((id.clone(), format!("{DOC}/hyperlink"), l.clone())); format!("<a:hlinkClick r:id=\"{id}\"/>") }).unwrap_or_default();
            let pr = format!("<a:rPr lang=\"en-US\" sz=\"{size}\"{}{}{}{} dirty=\"0\">{}{link}</a:rPr>", if r.bold || bold { " b=\"1\"" } else { "" }, if r.italic { " i=\"1\"" } else { "" }, if r.under { " u=\"sng\"" } else { "" }, if r.strike { " strike=\"sngStrike\"" } else { "" }, if r.code { "<a:latin typeface=\"Consolas\"/>" } else { "" });
            r.text.replace("\r\n", "\n").split('\n').map(|t| format!("<a:r>{pr}<a:t>{}</a:t></a:r>", esc(t))).collect::<Vec<_>>().join("<a:br/>")
        }).collect()
    };
    let n = slides.len();
    for (i, s) in slides.iter().enumerate() {
        let mut links = vec![("rId1".to_string(), format!("{DOC}/slideLayout"), "../slideLayouts/slideLayout1.xml".to_string())];
        let mut o = String::new();
        let alone = s.text.is_empty() && s.table.is_none() && s.pic.is_none();
        if let Some(t) = s.title {
            let place = if alone { "<a:off x=\"838200\" y=\"2400000\"/><a:ext cx=\"10515600\" cy=\"1800000\"/>" } else { "<a:off x=\"838200\" y=\"420000\"/><a:ext cx=\"10515600\" cy=\"900000\"/>" };
            o += &format!("<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Title\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm>{place}</a:xfrm></p:spPr><p:txBody><a:bodyPr anchor=\"ctr\"><a:normAutofit/></a:bodyPr><a:lstStyle/><a:p>{}</a:p></p:txBody></p:sp>", runs(t, if alone { 4400 } else { 3200 }, &mut links, true));
        }
        let top = if s.title.is_some() { 1_450_000 } else { 600_000 };
        let tall = 6_858_000 - top - 450_000;
        if !s.text.is_empty() {
            let wide = if s.pic.is_some() { 5_100_000 } else { 10_515_600 };
            let mut t = String::new();
            for b in &s.text {
                t += &match b {
                    Block::Item { level, number, runs: r } => format!("<a:p><a:pPr marL=\"{}\" lvl=\"{level}\" indent=\"-285750\"><a:spcAft><a:spcPts val=\"600\"/></a:spcAft>{}</a:pPr>{}</a:p>", 285_750 + *level as i64 * 342_900, match number { Some(n) => format!("<a:buFont typeface=\"+mj-lt\"/><a:buAutoNum type=\"arabicPeriod\" startAt=\"{n}\"/>"), None => "<a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/>".into() }, runs(r, 1800, &mut links, false)),
                    Block::Code(c) => c.lines().map(|l| format!("<a:p><a:pPr><a:buNone/></a:pPr>{}</a:p>", runs(&[Run { code: true, ..Run::plain(l) }], 1400, &mut links, false))).collect(),
                    Block::Head(_, r) => format!("<a:p><a:pPr><a:spcAft><a:spcPts val=\"600\"/></a:spcAft><a:buNone/></a:pPr>{}</a:p>", runs(r, 2000, &mut links, true)),
                    Block::Para(r) | Block::Quote(r) => format!("<a:p><a:pPr><a:spcAft><a:spcPts val=\"900\"/></a:spcAft><a:buNone/></a:pPr>{}</a:p>", runs(r, 1800, &mut links, false)),
                    _ => String::new(),
                };
            }
            o += &format!("<p:sp><p:nvSpPr><p:cNvPr id=\"3\" name=\"Text\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"838200\" y=\"{top}\"/><a:ext cx=\"{wide}\" cy=\"{tall}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr wrap=\"square\"><a:normAutofit/></a:bodyPr><a:lstStyle/>{t}</p:txBody></p:sp>");
        }
        if let Some(t) = s.table {
            let cols = t.iter().chain(s.head).map(Vec::len).max().unwrap_or(1).max(1);
            let w = 10_515_600 / cols;
            let row = |r: &Vec<Runs>, head: bool, links: &mut Vec<(String, String, String)>| format!("<a:tr h=\"370840\">{}</a:tr>", (0..cols).map(|k| format!("<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p>{}</a:p></a:txBody><a:tcPr/></a:tc>", r.get(k).map(|c| runs(c, 1400, links, head)).unwrap_or_default())).collect::<String>());
            let rows: String = s.head.map(|h| row(h, true, &mut links)).into_iter().chain(t.iter().map(|r| row(r, false, &mut links)).collect::<Vec<_>>()).collect();
            o += &format!("<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"4\" name=\"Table\"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"838200\" y=\"{top}\"/><a:ext cx=\"10515600\" cy=\"{}\"/></p:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr{} bandRow=\"1\"><a:tableStyleId>{{5940675A-B579-460E-94D1-54222C63F5DA}}</a:tableStyleId></a:tblPr><a:tblGrid>{}</a:tblGrid>{rows}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>", 370_840 * (t.len() + 1), if s.head.is_some() { " firstRow=\"1\"" } else { "" }, format!("<a:gridCol w=\"{w}\"/>").repeat(cols));
        }
        if let Some((data, ext)) = s.pic {
            media += 1;
            let id = format!("rId{}", links.len() + 1);
            links.push((id.clone(), format!("{DOC}/image"), format!("../media/image{media}.{ext}")));
            files.push((format!("ppt/media/image{media}.{ext}"), data.clone()));
            let (x, wide) = if s.text.is_empty() { (838_200.0, 10_515_600.0) } else { (6_300_000.0, 5_050_000.0) };
            let (pw, ph) = size_of(data);
            let k = (wide / pw).min(tall as f32 / ph);
            let (w, h) = (pw * k, ph * k);
            o += &format!("<p:pic><p:nvPicPr><p:cNvPr id=\"5\" name=\"Picture\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"{id}\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x=\"{:.0}\" y=\"{:.0}\"/><a:ext cx=\"{w:.0}\" cy=\"{h:.0}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>", x + (wide - w) / 2.0, top as f32 + (tall as f32 - h) / 2.0);
        }
        files.push((format!("ppt/slides/slide{}.xml", i + 1), format!("{HEAD}<p:sld {NS}><p:cSld><p:spTree>{TREE}{o}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>").into_bytes()));
        files.push((format!("ppt/slides/_rels/slide{}.xml.rels", i + 1), rels(&links).into_bytes()));
    }
    const TREE: &str = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>";
    let ids: String = (0..n).map(|i| format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 256 + i, i + 3)).collect();
    let mut r = vec![("rId1".to_string(), format!("{DOC}/slideMaster"), "slideMasters/slideMaster1.xml".to_string()), ("rId2".into(), format!("{DOC}/theme"), "theme/theme1.xml".into())];
    r.extend((0..n).map(|i| (format!("rId{}", i + 3), format!("{DOC}/slide"), format!("slides/slide{}.xml", i + 1))));
    let text = |n: &str, s: u32| format!("<p:{n}>{}</p:{n}>", (1..10).map(|l| format!("<a:lvl{l}pPr algn=\"l\"><a:defRPr sz=\"{s}\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/></a:defRPr></a:lvl{l}pPr>")).collect::<String>());
    let master = format!("{HEAD}<p:sldMaster {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>{TREE}<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Title\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"838200\" y=\"420000\"/><a:ext cx=\"10515600\" cy=\"900000\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"en-US\"/></a:p></p:txBody></p:sp></p:spTree></p:cSld><p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/><p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst><p:txStyles>{}{}{}</p:txStyles></p:sldMaster>", text("titleStyle", 3200), text("bodyStyle", 1800), text("otherStyle", 1800));
    let layout = format!("{HEAD}<p:sldLayout {NS} type=\"titleOnly\"><p:cSld name=\"Title Only\"><p:spTree>{TREE}<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Title\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"en-US\"/></a:p></p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>");
    let colour = |n: &str, c: &str| format!("<a:{n}><a:srgbClr val=\"{c}\"/></a:{n}>");
    let colours: String = [("dk1", "1C1B22"), ("lt1", "FFFFFF"), ("dk2", "3A3745"), ("lt2", "F1F0F5"), ("accent1", "5B3FD6"), ("accent2", "E0457B"), ("accent3", "2E9E8F"), ("accent4", "E5A02D"), ("accent5", "3D7BE0"), ("accent6", "8A8696"), ("hlink", "4B34C4"), ("folHlink", "7A6FA8")].iter().map(|(n, c)| colour(n, c)).collect();
    let font = |n: &str, f: &str| format!("<a:{n}><a:latin typeface=\"{f}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:{n}>");
    let fill = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
    let theme = format!("{HEAD}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"Gyre\"><a:themeElements><a:clrScheme name=\"Gyre\">{colours}</a:clrScheme><a:fontScheme name=\"Gyre\">{}{}</a:fontScheme><a:fmtScheme name=\"Gyre\"><a:fillStyleLst>{}</a:fillStyleLst><a:lnStyleLst>{}</a:lnStyleLst><a:effectStyleLst>{}</a:effectStyleLst><a:bgFillStyleLst>{}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>", font("majorFont", "Segoe UI Semibold"), font("minorFont", "Segoe UI"), fill.repeat(3), format!("<a:ln w=\"6350\">{fill}</a:ln>").repeat(3), "<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(3), fill.repeat(3));
    let over = |p: &str, k: &str| format!("<Override PartName=\"/ppt/{p}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.{k}+xml\"/>");
    let types = format!("{HEAD}<Types xmlns=\"{PKG}/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpg\" ContentType=\"image/jpeg\"/><Default Extension=\"gif\" ContentType=\"image/gif\"/>{}{}{}{}{}<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>", over("presentation", "presentationml.presentation.main"), over("slideMasters/slideMaster1", "presentationml.slideMaster"), over("slideLayouts/slideLayout1", "presentationml.slideLayout"), over("theme/theme1", "theme"), (0..n).map(|i| over(&format!("slides/slide{}", i + 1), "presentationml.slide")).collect::<String>());
    let pres = format!("{HEAD}<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx=\"12192000\" cy=\"6858000\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>");
    let one = |k: &str, t: &str| rels(&[("rId1".into(), format!("{DOC}/{k}"), t.into())]);
    let mut d = d.clone();
    d.title = title.into();
    let mut all: Vec<(String, Vec<u8>)> = [
        ("[Content_Types].xml", types),
        ("_rels/.rels", rels(&[("rId1".into(), format!("{DOC}/officeDocument"), "ppt/presentation.xml".into()), ("rId2".into(), format!("{PKG}/relationships/metadata/core-properties"), "docProps/core.xml".into())])),
        ("docProps/core.xml", core(&d)),
        ("ppt/presentation.xml", pres),
        ("ppt/_rels/presentation.xml.rels", rels(&r)),
        ("ppt/theme/theme1.xml", theme),
        ("ppt/slideMasters/slideMaster1.xml", master),
        ("ppt/slideMasters/_rels/slideMaster1.xml.rels", rels(&[("rId1".into(), format!("{DOC}/slideLayout"), "../slideLayouts/slideLayout1.xml".into()), ("rId2".into(), format!("{DOC}/theme"), "../theme/theme1.xml".into())])),
        ("ppt/slideLayouts/slideLayout1.xml", layout),
        ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", one("slideMaster", "../slideMasters/slideMaster1.xml")),
    ].into_iter().map(|(n, t)| (n.to_string(), t.into_bytes())).collect();
    all.extend(files);
    pack(&all)
}

// ---------- others ----------

/// Pages, Keynote and Numbers keep a picture of themselves for Finder. Older ones keep a whole PDF.
pub fn iwork(p: &Path, cx: Cx) -> Result<Doc> {
    let mut z = Pack::open(p)?;
    if let Some(x) = z.xml("index.xml").or_else(|| z.xml("index.apxl")) {
        let mut d = Doc::default();
        x.all("p").iter().for_each(|p| d.push(vec![Run::plain(p.text())]));
        if !d.blocks.is_empty() {
            return Ok(d);
        }
    }
    let pdf = z.names.iter().find(|n| n.to_lowercase().ends_with("preview.pdf")).cloned();
    if let Some(b) = pdf.and_then(|n| z.get(&n)) {
        let t = crate::Temp::new()?;
        let f = t.0.join("a.pdf");
        std::fs::write(&f, b)?;
        return layout::doc(&f, "", cx);
    }
    let mut n: Vec<String> = z.names.iter().filter(|n| n.to_lowercase().ends_with(".jpg") && n.to_lowercase().contains("preview")).cloned().collect();
    n.sort_by_key(|n| (n.contains("micro") || n.contains("web"), n.len()));
    let b = n.first().and_then(|n| z.get(n)).ok_or_else(|| anyhow!("Apple locks these files to its own apps, and this one has no preview inside. Export it as PDF or Word from Pages, Numbers or Keynote, or on icloud.com"))?;
    // only the first page is there, as a picture
    let img = image::load_from_memory(&b)?;
    let mut d = Doc::default();
    if let Ok(t) = crate::win::read_text(&img) {
        t.lines().for_each(|l| d.push(vec![Run::plain(l)]));
    }
    d.blocks.extend(doc::picture(b, 1.0));
    Ok(d)
}

pub fn xps(p: &Path) -> Result<Doc> {
    let mut z = Pack::open(p)?;
    let number = |n: &str| n.rsplit('/').next().unwrap_or(n).chars().filter(char::is_ascii_digit).collect::<String>().parse::<u32>().unwrap_or(0);
    let mut pages: Vec<String> = z.names.iter().filter(|n| n.to_lowercase().ends_with(".fpage")).cloned().collect();
    pages.sort_by_key(|n| (n.rsplit_once('/').map(|d| d.0.to_string()), number(n)));
    let mut d = Doc::default();
    for n in pages {
        let Some(x) = z.xml(&n) else { continue };
        d.blocks.push(Block::Break);
        let mut lines: Vec<(f32, f32, String)> = x.all("Glyphs").iter().filter_map(|g| Some((g.attr("OriginY")?.parse().ok()?, g.attr("OriginX")?.parse().ok()?, g.attr("UnicodeString")?.trim_start_matches("{}").to_string()))).collect();
        lines.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut last = f32::MIN;
        let mut line = String::new();
        for (y, _, t) in lines {
            if (y - last).abs() > 3.0 && !line.is_empty() {
                d.push(vec![Run::plain(std::mem::take(&mut line))]);
            }
            if !line.is_empty() && !line.ends_with(' ') && !t.starts_with(' ') { line.push(' '); }
            line += &t;
            last = y;
        }
        d.push(vec![Run::plain(line)]);
    }
    Ok(d)
}
