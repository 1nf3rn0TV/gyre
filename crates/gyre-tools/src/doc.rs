//! One shape for every document, so that anything that can be read can also be written as anything else.

use crate::kind::ext_of;
use crate::xml::{self, esc, El, Node};
use crate::{ebook, helper, layout, mail, office, pdf, pic, print, rtf, text, Cx, To};
use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub under: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

impl Run {
    pub fn plain(t: impl Into<String>) -> Run {
        Run { text: t.into(), ..Default::default() }
    }
    pub fn same_look(&self, o: &Run) -> bool {
        (self.bold, self.italic, self.under, self.strike, self.code, &self.link) == (o.bold, o.italic, o.under, o.strike, o.code, &o.link)
    }
}

pub type Runs = Vec<Run>;

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Head(u8, Runs),
    Para(Runs),
    Item { level: u8, number: Option<u32>, runs: Runs },
    Quote(Runs),
    Code(String),
    Table(Vec<Vec<Runs>>),
    /// `wide` is how much of the line it takes, 0 when not known.
    Picture { data: Vec<u8>, ext: String, wide: f32 },
    Rule,
    /// A new page, slide or chapter.
    Break,
}

#[derive(Debug, Clone, Default)]
pub struct Doc {
    pub title: String,
    pub author: String,
    pub blocks: Vec<Block>,
}

pub fn words(r: &[Run]) -> String {
    r.iter().map(|r| r.text.as_str()).collect()
}

impl Doc {
    pub fn push(&mut self, r: Runs) {
        if !words(&r).trim().is_empty() {
            self.blocks.push(Block::Para(r));
        }
    }
    /// A name for it: its title, else its first heading.
    pub fn name(&self) -> Option<String> {
        if !self.title.trim().is_empty() {
            return Some(self.title.trim().into());
        }
        self.blocks.iter().find_map(|b| match b { Block::Head(_, r) => Some(words(r).trim().to_string()), _ => None }).filter(|t| !t.is_empty())
    }
    pub fn pictures(&self) -> impl Iterator<Item = (&Vec<u8>, &str)> {
        self.blocks.iter().filter_map(|b| match b { Block::Picture { data, ext, .. } => Some((data, ext.as_str())), _ => None })
    }
}

/// What Pandoc reads that Gyre does not.
pub const RARE: &[(&str, &str)] = &[("tex", "latex"), ("latex", "latex"), ("rst", "rst"), ("org", "org"), ("textile", "textile"), ("mediawiki", "mediawiki"), ("wiki", "mediawiki"), ("dokuwiki", "dokuwiki"), ("typ", "typst"), ("docbook", "docbook"), ("dbk", "docbook"), ("opml", "opml"), ("muse", "muse"), ("t2t", "t2t"), ("creole", "creole"), ("djot", "djot"), ("dj", "djot"), ("man", "man"), ("ris", "ris"), ("bib", "biblatex"), ("adoc", "asciidoc"), ("asciidoc", "asciidoc"), ("jats", "jats")];

pub fn read(src: &Path, password: &str, cx: Cx) -> Result<Doc> {
    let ext = ext_of(src);
    let mut d = match ext.as_str() {
        "pdf" => layout::doc(src, password, cx)?,
        "docx" | "docm" | "dotx" | "dotm" => office::docx(src)?,
        "odt" | "ott" | "fodt" => office::odt(src)?,
        "pptx" | "pptm" | "ppsx" | "potx" => office::pptx(src)?,
        "odp" | "otp" | "fodp" => office::odp(src)?,
        "doc" | "dot" | "wps" => rtf::doc(src)?,
        "ppt" | "pps" => rtf::ppt(src)?,
        "hwp" | "hwpx" | "hwt" => rtf::hwp(src)?,
        "rtf" => rtf::read(&std::fs::read(src)?),
        "md" | "markdown" | "mdx" | "mdown" => md(&text::read(src)?, src.parent()),
        "html" | "htm" | "xhtml" | "shtml" => html(&text::read(src)?, &|n| beside(src.parent(), n)),
        "mht" | "mhtml" | "eml" | "msg" => mail::doc(src)?,
        "epub" => ebook::epub(src)?,
        "fb2" | "fbz" => ebook::fb2(src)?,
        "mobi" | "azw" | "azw3" | "prc" | "pdb" => ebook::mobi(src)?,
        "pages" | "key" | "numbers" => office::iwork(src, cx)?,
        "xps" | "oxps" => office::xps(src)?,
        "ipynb" => notebook(&text::read(src)?)?,
        e if RARE.iter().any(|r| r.0 == e) => {
            let exe = helper::need(helper::Helper::Pandoc)?;
            let from = RARE.iter().find(|r| r.0 == e).map_or("markdown", |r| r.1);
            let o = gyre_engines::tools::hidden_command(exe).args(["-f", from, "-t", "html", "--embed-resources", "--standalone", "--wrap=none", "--sandbox=false"]).arg(src).current_dir(src.parent().unwrap_or(Path::new("."))).output()?;
            if !o.status.success() {
                bail!("{}", String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("Pandoc can not read this file"));
            }
            html(&String::from_utf8_lossy(&o.stdout), &|n| beside(src.parent(), n))
        }
        _ => plain(&text::read(src)?),
    };
    tidy(&mut d);
    if d.blocks.is_empty() {
        bail!("There is nothing to read in this file");
    }
    Ok(d)
}

/// A picture that lies next to the file. Nothing is fetched from the internet.
fn beside(dir: Option<&Path>, name: &str) -> Option<Vec<u8>> {
    if name.contains("://") || name.starts_with("//") {
        return None;
    }
    let p = dir?.join(percent(name.split(['?', '#']).next()?));
    (p.metadata().ok()?.len() < 60_000_000).then(|| std::fs::read(p).ok())?
}

pub fn percent(t: &str) -> String {
    let b = t.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match (b[i], t.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => { out.push(v); i += 3; }
            (c, _) => { out.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Join runs that look the same, and drop what is empty.
fn tidy(d: &mut Doc) {
    let fix = |r: &mut Runs| {
        let mut out: Runs = Vec::new();
        for x in r.drain(..) {
            match out.last_mut() {
                _ if x.text.is_empty() => {}
                Some(l) if l.same_look(&x) => l.text += &x.text,
                _ => out.push(x),
            }
        }
        *r = out;
    };
    for b in &mut d.blocks {
        match b {
            Block::Head(_, r) | Block::Para(r) | Block::Quote(r) | Block::Item { runs: r, .. } => fix(r),
            Block::Table(t) => t.iter_mut().flatten().for_each(fix),
            _ => {}
        }
    }
    d.blocks.retain(|b| match b {
        Block::Head(_, r) | Block::Para(r) | Block::Quote(r) => !words(r).trim().is_empty(),
        Block::Table(t) => t.iter().flatten().any(|c| !words(c).trim().is_empty()),
        Block::Code(t) => !t.trim().is_empty(),
        _ => true,
    });
    d.blocks.dedup_by(|a, b| matches!((a, b), (Block::Break, Block::Break)));
    while matches!(d.blocks.last(), Some(Block::Break)) {
        d.blocks.pop();
    }
    while matches!(d.blocks.first(), Some(Block::Break)) {
        d.blocks.remove(0);
    }
}

// ---------- plain text ----------

pub fn plain(t: &str) -> Doc {
    let mut d = Doc::default();
    for (i, page) in t.split('\u{c}').enumerate() {
        if i > 0 {
            d.blocks.push(Block::Break);
        }
        // text that was wrapped by hand has long lines and empty lines between paragraphs
        let page = page.replace("\r\n", "\n");
        let lines: Vec<&str> = page.lines().collect();
        let full = lines.iter().filter(|l| (55..=100).contains(&l.chars().count())).count();
        let wrapped = lines.iter().any(|l| l.trim().is_empty()) && lines.iter().all(|l| l.chars().count() <= 100) && full * 3 > lines.len();
        if wrapped {
            for p in page.split("\n\n") {
                let art = p.lines().any(|l| l.starts_with("   ") || l.contains("  "));
                if art { d.blocks.push(Block::Code(p.trim_end().into())) } else { d.push(vec![Run::plain(p.lines().map(str::trim).collect::<Vec<_>>().join(" "))]) }
            }
        } else {
            lines.iter().for_each(|l| d.push(vec![Run::plain(l.trim_end())]));
        }
    }
    d
}

pub fn to_text(d: &Doc) -> String {
    let mut o = String::new();
    let mut last_item = false;
    for b in &d.blocks {
        let item = matches!(b, Block::Item { .. });
        if !o.is_empty() && !(item && last_item) {
            o += "\r\n";
        }
        last_item = item;
        match b {
            Block::Head(_, r) | Block::Para(r) => o += &words(r).replace('\n', "\r\n"),
            Block::Quote(r) => o += &format!("    {}", words(r)),
            Block::Item { level, number, runs } => o += &format!("{}{} {}", "    ".repeat(*level as usize), number.map_or("-".into(), |n| format!("{n}.")), words(runs)),
            Block::Code(t) => o += &t.replace("\r\n", "\n").replace('\n', "\r\n"),
            Block::Table(t) => {
                let rows: Vec<String> = t.iter().map(|r| r.iter().map(|c| words(c).replace(['\n', '\t'], " ")).collect::<Vec<_>>().join("\t")).collect();
                o += &rows.join("\r\n");
            }
            Block::Rule => o += "----------",
            Block::Picture { .. } | Block::Break => {}
        }
        o += "\r\n";
    }
    o.trim().to_string() + "\r\n"
}

// ---------- Markdown ----------

pub fn md(t: &str, dir: Option<&Path>) -> Doc {
    use pulldown_cmark::{html::push_html, Options, Parser};
    let mut t = t.trim_start_matches('\u{feff}').to_string();
    let mut d0 = Doc::default();
    // notes at the top between two lines of dashes
    if t.starts_with("---\n") || t.starts_with("---\r\n") {
        if let Some(e) = t[4..].find("\n---") {
            for l in t[4..4 + e].lines() {
                if let Some((k, v)) = l.split_once(':') {
                    let v = v.trim().trim_matches(['"', '\'']).to_string();
                    match k.trim() { "title" => d0.title = v, "author" => d0.author = v, _ => {} }
                }
            }
            t = t[4 + e + 4..].to_string();
        }
    }
    let mut h = String::new();
    push_html(&mut h, Parser::new_ext(&t, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_FOOTNOTES));
    let mut d = html(&h, &|n| beside(dir, n));
    (d.title, d.author) = (d0.title, d0.author);
    d
}

fn md_esc(t: &str) -> String {
    let mut o = String::new();
    for c in t.chars() {
        if matches!(c, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>') { o.push('\\'); }
        o.push(c);
    }
    o
}

fn md_runs(r: &[Run], cell: bool) -> String {
    let mut o = String::new();
    for r in r {
        let (a, core) = (r.text.len() - r.text.trim_start().len(), r.text.trim());
        if core.is_empty() {
            o += &r.text;
            continue;
        }
        let mut t = if r.code { format!("`{core}`") } else { md_esc(core) };
        if r.strike { t = format!("~~{t}~~"); }
        if r.italic { t = format!("*{t}*"); }
        if r.bold { t = format!("**{t}**"); }
        if let Some(l) = &r.link { t = format!("[{t}]({})", l.replace(' ', "%20").replace(')', "%29")); }
        o += &r.text[..a];
        o += &t;
        o += &r.text[a + core.len()..];
    }
    let o = o.replace("\r\n", "\n");
    if cell { o.replace('\n', "<br>").replace('|', "\\|") } else { o.replace('\n', "  \n") }
}

/// Pictures go to a folder next to the file, or into the text when there is none.
pub fn to_md(d: &Doc, pictures: Option<(&Path, &str)>) -> Result<String> {
    let mut o = String::new();
    let mut n = 0;
    let mut last_item = false;
    // for each level of a list, whether it has numbers
    let mut kinds: Vec<Option<bool>> = Vec::new();
    let headed = d.blocks.iter().take(3).any(|b| matches!(b, Block::Head(1, _)));
    if !d.title.trim().is_empty() && !headed {
        o += &format!("# {}\n\n", md_esc(d.title.trim()));
    }
    for b in &d.blocks {
        let item = matches!(b, Block::Item { .. });
        if last_item && !item {
            o.push('\n');
        }
        last_item = item;
        if let Block::Item { level, number, .. } = b {
            let l = *level as usize;
            kinds.truncate(l + 1);
            kinds.resize(l + 1, None);
            if kinds[l].is_some_and(|k| k != number.is_some()) {
                o.push('\n');
            }
            kinds[l] = Some(number.is_some());
        } else {
            kinds.clear();
        }
        match b {
            Block::Head(l, r) => o += &format!("{} {}\n\n", "#".repeat((*l).clamp(1, 6) as usize), md_runs(r, false).trim().replace("  \n", " ")),
            Block::Para(r) => {
                let t = md_runs(r, false).trim().to_string();
                // a line that would turn into something else
                let t = if t.starts_with(['#', '+', '-']) || t.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.len() < 4 && n.bytes().all(|c| c.is_ascii_digit())) { t.replacen(['#', '+', '-', '.'], &format!("\\{}", t.chars().find(|c| "#+-.".contains(*c)).unwrap_or('-')), 1) } else { t };
                o += &(t + "\n\n");
            }
            Block::Quote(r) => o += &format!("> {}\n\n", md_runs(r, false).trim().replace('\n', "\n> ")),
            Block::Item { level, number, runs } => o += &format!("{}{} {}\n", "    ".repeat(*level as usize), number.map_or("-".into(), |n| format!("{n}.")), md_runs(runs, false).trim()),
            Block::Code(t) => o += &format!("```\n{}\n```\n\n", t.replace("\r\n", "\n").trim_end()),
            Block::Table(t) => {
                let cols = t.iter().map(Vec::len).max().unwrap_or(0);
                for (i, r) in t.iter().enumerate() {
                    let c: Vec<String> = (0..cols).map(|k| r.get(k).map(|c| md_runs(c, true).trim().to_string()).unwrap_or_default()).collect();
                    o += &format!("| {} |\n", c.join(" | "));
                    if i == 0 {
                        o += &format!("|{}\n", " --- |".repeat(cols));
                    }
                }
                o.push('\n');
            }
            Block::Picture { data, ext, .. } => {
                n += 1;
                match pictures {
                    Some((dir, name)) => {
                        std::fs::create_dir_all(dir)?;
                        std::fs::write(dir.join(format!("{n:03}.{ext}")), data)?;
                        o += &format!("![]({}/{n:03}.{ext})\n\n", name.replace(' ', "%20"));
                    }
                    None => o += &format!("![]({})\n\n", data_link(data, ext)),
                }
            }
            Block::Rule => o += "---\n\n",
            Block::Break => {}
        }
    }
    Ok(o.trim_end().to_string() + "\n")
}

// ---------- HTML ----------

pub fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            o.push(if k <= c.len() { A[(v >> (18 - 6 * k)) as usize & 63] as char } else { '=' });
        }
    }
    o
}

pub fn unbase64(t: &str) -> Vec<u8> {
    let mut o = Vec::with_capacity(t.len() * 3 / 4);
    let (mut v, mut n) = (0u32, 0);
    for c in t.bytes() {
        let k = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, b'=' => break, _ => continue };
        v = v << 6 | k as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            o.push((v >> n) as u8);
        }
    }
    o
}

pub fn mime(ext: &str) -> &'static str {
    match ext { "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", "svg" => "image/svg+xml", "webp" => "image/webp", "bmp" => "image/bmp", _ => "image/png" }
}

fn data_link(d: &[u8], ext: &str) -> String {
    format!("data:{};base64,{}", mime(ext), base64(d))
}

/// What kind of picture these bytes are.
pub fn sniff(b: &[u8]) -> Option<&'static str> {
    Some(match b {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xff, 0xd8, ..] => "jpg",
        [b'G', b'I', b'F', ..] => "gif",
        [b'B', b'M', ..] => "bmp",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        [0xd7, 0xcd, 0xc6, 0x9a, ..] => "wmf",
        [1, 0, 0, 0, ..] if b.len() > 44 && &b[40..44] == b" EMF" => "emf",
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => "tiff",
        _ if b.iter().take(300).collect::<Vec<_>>().windows(4).any(|w| w.iter().map(|c| **c).eq(*b"<svg")) => "svg",
        _ => return None,
    })
}

/// A picture every program can show: old Windows drawings and rare kinds become PNG.
pub fn picture(data: Vec<u8>, wide: f32) -> Option<Block> {
    let ext = sniff(&data)?;
    if matches!(ext, "png" | "jpg" | "gif") {
        return Some(Block::Picture { data, ext: ext.into(), wide });
    }
    let t = crate::Temp::new().ok()?;
    let p = t.0.join(format!("a.{ext}"));
    std::fs::write(&p, &data).ok()?;
    let img = pic::open(&p).ok()?;
    Some(Block::Picture { data: pic::png(&img, &pic::Save::default()).ok()?, ext: "png".into(), wide })
}

struct Maker<'a> {
    d: Doc,
    line: Runs,
    look: Run,
    /// What the text goes into once a block ends: heading level, quote, item.
    lists: Vec<Option<u32>>,
    into: Vec<Into_>,
    fetch: &'a dyn Fn(&str) -> Option<Vec<u8>>,
}
#[derive(Clone, Copy, PartialEq)]
enum Into_ { Head(u8), Quote, Item, Para }

pub fn html(t: &str, fetch: &dyn Fn(&str) -> Option<Vec<u8>>) -> Doc {
    let tree = xml::html(t);
    let mut m = Maker { d: Doc::default(), line: Vec::new(), look: Run::default(), lists: Vec::new(), into: vec![Into_::Para], fetch };
    if let Some(t) = tree.find("title") {
        m.d.title = t.text().split_whitespace().collect::<Vec<_>>().join(" ");
    }
    if let Some(a) = tree.all("meta").into_iter().find(|m| m.attr("name").is_some_and(|n| n.eq_ignore_ascii_case("author"))) {
        m.d.author = a.attr("content").unwrap_or_default().into();
    }
    m.kids(tree.find("body").unwrap_or(&tree));
    m.flush();
    m.d
}

impl Maker<'_> {
    fn flush(&mut self) {
        let mut r = std::mem::take(&mut self.line);
        if let Some(f) = r.first_mut() { f.text = f.text.trim_start().into(); }
        if let Some(l) = r.last_mut() { l.text = l.text.trim_end().into(); }
        if words(&r).trim().is_empty() {
            return;
        }
        let b = match self.into.last().copied().unwrap_or(Into_::Para) {
            Into_::Head(l) => Block::Head(l, r),
            Into_::Quote => Block::Quote(r),
            Into_::Para => Block::Para(r),
            Into_::Item => {
                // only the first paragraph of an item gets its mark
                if let Some(k) = self.into.last_mut() { *k = Into_::Para; }
                let number = self.lists.last_mut().and_then(|n| n.as_mut()).map(|n| { *n += 1; *n - 1 });
                Block::Item { level: self.lists.len().saturating_sub(1).min(8) as u8, number, runs: r }
            }
        };
        self.d.blocks.push(b);
    }
    fn say(&mut self, t: &str) {
        let mut out = String::new();
        let mut gap = self.line.last().is_none_or(|r| r.text.ends_with([' ', '\n']));
        for c in t.chars() {
            if c.is_ascii_whitespace() {
                if !gap { out.push(' '); }
                gap = true;
            } else {
                out.push(c);
                gap = false;
            }
        }
        if !out.is_empty() {
            self.line.push(Run { text: out, ..self.look.clone() });
        }
    }
    fn kids(&mut self, e: &El) {
        for k in &e.kids {
            match k {
                Node::Text(t) => self.say(t),
                Node::El(e) => self.el(e),
            }
        }
    }
    fn with(&mut self, e: &El, f: impl Fn(&mut Run)) {
        let old = self.look.clone();
        f(&mut self.look);
        self.kids(e);
        self.look = old;
    }
    fn within(&mut self, e: &El, into: Into_) {
        self.flush();
        self.into.push(into);
        self.kids(e);
        self.flush();
        self.into.pop();
    }
    fn el(&mut self, e: &El) {
        let style = e.attr("style").unwrap_or_default().to_lowercase().replace(' ', "");
        if style.contains("display:none") || e.attr("hidden").is_some() {
            return;
        }
        match e.name.as_str() {
            "script" | "style" | "head" | "noscript" | "template" | "iframe" | "object" | "svg" | "button" | "select" => {}
            "br" => { self.line.push(Run { text: "\n".into(), ..self.look.clone() }) }
            "hr" => { self.flush(); self.d.blocks.push(Block::Rule); }
            "b" | "strong" => self.with(e, |r| r.bold = true),
            "i" | "em" | "cite" | "dfn" | "var" => self.with(e, |r| r.italic = true),
            "u" | "ins" => self.with(e, |r| r.under = true),
            "s" | "strike" | "del" => self.with(e, |r| r.strike = true),
            "code" | "kbd" | "samp" | "tt" => self.with(e, |r| r.code = true),
            "a" => { let l = e.attr("href").filter(|h| !h.is_empty() && !h.starts_with('#') && !h.to_lowercase().starts_with("javascript:")).map(String::from); self.with(e, |r| if l.is_some() { r.link = l.clone() }) }
            "span" | "font" if style.contains("font-weight:bold") || style.contains("font-weight:7") || style.contains("font-style:italic") => self.with(e, |r| { r.bold |= style.contains("font-weight"); r.italic |= style.contains("font-style:italic"); }),
            "input" if e.attr("type") == Some("checkbox") => self.say(if e.attr("checked").is_some() { "☑ " } else { "☐ " }),
            "img" | "image" => {
                let src = e.attr("src").or_else(|| e.attr("href")).unwrap_or_default();
                let data = match src.strip_prefix("data:") { Some(d) => d.split_once(',').map(|(h, b)| if h.contains("base64") { unbase64(b) } else { percent(b).into_bytes() }), None => (self.fetch)(src) };
                let wide = e.attr("width").and_then(|w| w.trim_end_matches("px").parse::<f32>().ok()).map_or(0.0, |w| (w / 640.0).min(1.0));
                match data.and_then(|d| picture(d, wide)) {
                    Some(p) => { self.flush(); self.d.blocks.push(p); }
                    None => if let Some(a) = e.attr("alt").filter(|a| !a.trim().is_empty()) { self.say(&format!("[{a}]")) },
                }
            }
            n @ ("h1" | "h2" | "h3" | "h4" | "h5" | "h6") => self.within(e, Into_::Head(n.as_bytes()[1] - b'0')),
            "blockquote" => self.within(e, Into_::Quote),
            "ul" | "menu" | "ol" => {
                self.flush();
                self.lists.push((e.name == "ol").then(|| e.attr("start").and_then(|s| s.parse().ok()).unwrap_or(1)));
                self.kids(e);
                self.flush();
                self.lists.pop();
            }
            "li" => { if self.lists.is_empty() { self.lists.push(None); self.within(e, Into_::Item); self.lists.pop(); } else { self.within(e, Into_::Item) } }
            "dt" => { self.flush(); self.with(e, |r| r.bold = true); self.flush(); }
            "pre" => { self.flush(); self.d.blocks.push(Block::Code(e.text().trim_matches('\n').into())); }
            "table" => {
                self.flush();
                let rows = own_rows(e);
                // pages from the past use tables only to put things in places
                let layout = rows.iter().all(|r| r.len() < 2) || e.els().any(|_| false) || rows.iter().flatten().any(|c| c.find("table").is_some() || c.find("p").is_some_and(|_| c.all("p").len() > 3) || c.find("h1").is_some());
                if layout {
                    rows.into_iter().flatten().for_each(|c| { self.flush(); self.kids(c); });
                    return self.flush();
                }
                let mut t = Vec::new();
                for r in rows {
                    let mut row = Vec::new();
                    for c in r {
                        let old = (std::mem::take(&mut self.line), std::mem::take(&mut self.d.blocks), self.look.clone());
                        self.kids(c);
                        self.flush();
                        let own = std::mem::replace(&mut self.d.blocks, old.1);
                        self.line = old.0;
                        self.look = old.2;
                        let mut runs: Runs = Vec::new();
                        for b in own {
                            let (mark, r) = match b { Block::Para(r) | Block::Head(_, r) | Block::Quote(r) => ("", r), Block::Item { runs, .. } => ("• ", runs), Block::Code(t) => ("", vec![Run { code: true, ..Run::plain(t) }]), _ => continue };
                            if !runs.is_empty() { runs.push(Run::plain("\n")); }
                            if !mark.is_empty() { runs.push(Run::plain(mark)); }
                            runs.extend(r);
                        }
                        row.push(runs);
                        for _ in 1..c.attr("colspan").and_then(|n| n.parse().ok()).unwrap_or(1).min(50) { row.push(Vec::new()); }
                    }
                    t.push(row);
                }
                self.d.blocks.push(Block::Table(t));
            }
            "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "aside" | "nav" | "figure" | "figcaption" | "address" | "dd" | "dl" | "form" | "fieldset" | "details" | "summary" | "center" | "caption" | "tr" | "td" => {
                self.flush();
                if style.contains("page-break-before:always") && !self.d.blocks.is_empty() {
                    self.d.blocks.push(Block::Break);
                }
                self.kids(e);
                self.flush();
                if style.contains("page-break-after:always") {
                    self.d.blocks.push(Block::Break);
                }
            }
            _ => self.kids(e),
        }
    }
}

/// The rows of a table and their cells, without those of tables inside it.
pub fn own_rows(t: &El) -> Vec<Vec<&El>> {
    let mut out = Vec::new();
    for e in t.els() {
        match e.local() {
            "tr" => out.push(e.els().filter(|c| matches!(c.local(), "td" | "th")).collect()),
            "thead" | "tbody" | "tfoot" => out.extend(own_rows(e)),
            _ => {}
        }
    }
    out
}

fn html_runs(r: &[Run]) -> String {
    let mut o = String::new();
    for r in r {
        let mut t = esc(&r.text).replace("\r\n", "\n").replace('\n', "<br/>");
        for (on, tag) in [(r.code, "code"), (r.strike, "s"), (r.under && r.link.is_none(), "u"), (r.italic, "em"), (r.bold, "strong")] {
            if on { t = format!("<{tag}>{t}</{tag}>"); }
        }
        if let Some(l) = &r.link { t = format!("<a href=\"{}\">{t}</a>", esc(l)); }
        o += &t;
    }
    o
}

/// The blocks as HTML that is also valid XML. `picture` gives the address of each picture.
pub fn html_body(b: &[Block], picture: &mut dyn FnMut(&[u8], &str) -> String) -> String {
    let mut o = String::new();
    // open lists: whether each is numbered
    let mut lists: Vec<bool> = Vec::new();
    let shut = |o: &mut String, lists: &mut Vec<bool>, to: usize| while lists.len() > to { *o += "</li>"; *o += if lists.pop() == Some(true) { "</ol>\n" } else { "</ul>\n" }; };
    for b in b {
        if !matches!(b, Block::Item { .. }) {
            shut(&mut o, &mut lists, 0);
        }
        match b {
            Block::Head(l, r) => { let l = (*l).clamp(1, 6); o += &format!("<h{l}>{}</h{l}>\n", html_runs(r)); }
            Block::Para(r) => o += &format!("<p>{}</p>\n", html_runs(r)),
            Block::Quote(r) => o += &format!("<blockquote><p>{}</p></blockquote>\n", html_runs(r)),
            Block::Code(t) => o += &format!("<pre><code>{}</code></pre>\n", esc(t)),
            Block::Item { level, number, runs } => {
                let want = *level as usize + 1;
                shut(&mut o, &mut lists, want);
                if lists.len() == want {
                    if lists[want - 1] == number.is_some() { o += "</li>" } else { shut(&mut o, &mut lists, want - 1) }
                }
                while lists.len() < want {
                    let k = number.is_some() && lists.len() + 1 == want;
                    lists.push(k);
                    o += &match number { Some(n) if k && *n != 1 => format!("<ol start=\"{n}\">"), _ if k => "<ol>".into(), _ => "<ul>".to_string() };
                    if lists.len() < want { o += "<li>"; }
                }
                o += &format!("<li>{}", html_runs(runs));
            }
            Block::Table(t) => {
                let cols = t.iter().map(Vec::len).max().unwrap_or(0);
                o += "<table>\n";
                for (i, r) in t.iter().enumerate() {
                    let tag = if i == 0 && t.len() > 1 { "th" } else { "td" };
                    o += "<tr>";
                    for k in 0..cols { o += &format!("<{tag}>{}</{tag}>", r.get(k).map(|c| html_runs(c)).unwrap_or_default()); }
                    o += "</tr>\n";
                }
                o += "</table>\n";
            }
            Block::Picture { data, ext, wide } => { let s = picture(data, ext); o += &format!("<p class=\"pic\"><img src=\"{s}\" alt=\"\"{}/></p>\n", if *wide > 0.0 { format!(" style=\"width:{:.0}%\"", (wide * 100.0).clamp(3.0, 100.0)) } else { String::new() }); }
            Block::Rule => o += "<hr/>\n",
            Block::Break => o += "<div class=\"break\"></div>\n",
        }
    }
    shut(&mut o, &mut lists, 0);
    o
}

pub const CSS: &str = "body{font:16px/1.6 'Segoe UI',system-ui,sans-serif;color:#1c1b22;background:#fff;max-width:46rem;margin:3rem auto;padding:0 1.25rem}h1,h2,h3,h4{line-height:1.25;margin:1.6em 0 .5em;break-after:avoid}h1{font-size:2rem;margin-top:0}img{max-width:100%;height:auto}.pic{break-inside:avoid}table{border-collapse:collapse;margin:1em 0;width:100%}td,th{border:1px solid #d5d3dc;padding:.4em .7em;text-align:left;vertical-align:top}th{background:#f4f3f7}tr{break-inside:avoid}pre{background:#f4f3f7;padding:.9em 1.1em;border-radius:8px;white-space:pre-wrap;overflow-wrap:anywhere}code{font-family:'Cascadia Mono',Consolas,monospace;font-size:.92em}blockquote{border-left:3px solid #c9c4d8;margin:1em 0;padding:.1em 1em;color:#56525f}a{color:#5b3fd6}hr{border:0;border-top:1px solid #d5d3dc;margin:2em 0}@media print{body{margin:0;max-width:none;padding:0;font-size:11pt}.break{break-after:page}pre,table{font-size:.9em}}";

pub fn to_html(d: &Doc, fallback: &str) -> String {
    let title = d.name().unwrap_or_else(|| fallback.into());
    let author = if d.author.is_empty() { String::new() } else { format!("<meta name=\"author\" content=\"{}\">\n", esc(&d.author)) };
    let body = html_body(&d.blocks, &mut |b, e| data_link(b, e));
    format!("<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n{author}<style>{CSS}</style>\n</head>\n<body>\n{body}</body>\n</html>\n", esc(&title))
}

fn notebook(t: &str) -> Result<Doc> {
    let v: serde_json::Value = serde_json::from_str(t).context("This notebook is damaged")?;
    let join = |v: &serde_json::Value| match v { serde_json::Value::Array(a) => a.iter().filter_map(|l| l.as_str()).collect(), v => v.as_str().unwrap_or_default().to_string() };
    let mut d = Doc::default();
    for c in v["cells"].as_array().into_iter().flatten() {
        match c["cell_type"].as_str() {
            Some("markdown") => d.blocks.extend(md(&join(&c["source"]), None).blocks),
            Some("code") => {
                d.blocks.push(Block::Code(join(&c["source"])));
                for o in c["outputs"].as_array().into_iter().flatten() {
                    let data = &o["data"];
                    if let Some(p) = data["image/png"].as_str() {
                        d.blocks.extend(picture(unbase64(p), 0.0));
                    } else {
                        let t = if o["text"].is_null() { join(&data["text/plain"]) } else { join(&o["text"]) };
                        if !t.trim().is_empty() { d.blocks.push(Block::Code(t)); }
                    }
                }
            }
            _ => d.blocks.push(Block::Code(join(&c["source"]))),
        }
    }
    Ok(d)
}

// ---------- in and out ----------

/// Write a document as `target`.
pub fn write(d: &Doc, target: &str, to: &To) -> Result<PathBuf> {
    let dst = to.file(target);
    let title = d.name().unwrap_or_else(|| to.stem.clone());
    match target {
        "txt" => std::fs::write(&dst, to_text(d))?,
        "md" => {
            let name = format!("{} pictures", dst.file_stem().unwrap_or_default().to_string_lossy());
            let dir = dst.with_file_name(&name);
            std::fs::write(&dst, to_md(d, Some((&dir, &name)))?)?;
        }
        "html" => std::fs::write(&dst, to_html(d, &title))?,
        "docx" => std::fs::write(&dst, office::to_docx(d)?)?,
        "odt" => std::fs::write(&dst, office::to_odt(d)?)?,
        "pptx" => std::fs::write(&dst, office::to_pptx(d, &title)?)?,
        "rtf" => std::fs::write(&dst, rtf::write(d))?,
        "epub" => std::fs::write(&dst, ebook::to_epub(d, &title)?)?,
        "fb2" => std::fs::write(&dst, ebook::to_fb2(d, &title))?,
        "pdf" => print::html(&to_html(d, &title), &dst)?,
        t => {
            // the rest goes through Pandoc
            let as_ = RARE.iter().find(|r| r.0 == t).map(|r| r.1).ok_or_else(|| anyhow!("Gyre does not write {} files", t.to_uppercase()))?;
            let exe = helper::need(helper::Helper::Pandoc)?;
            let w = crate::Temp::new()?;
            let h = w.0.join("a.html");
            std::fs::write(&h, to_html(d, &title))?;
            let o = gyre_engines::tools::hidden_command(exe).args(["-f", "html", "-t", as_, "--standalone", "--wrap=none", "-o"]).arg(&dst).arg(&h).output()?;
            if !o.status.success() {
                bail!("{}", String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("Pandoc can not write this file"));
            }
        }
    }
    Ok(dst)
}

/// One document to another kind.
pub fn convert(src: &Path, target: &str, to: &To, password: &str, cx: Cx) -> Result<PathBuf> {
    let ext = ext_of(src);
    // Office knows its own files best when it is there
    if password.is_empty() && print::office_can(&ext, target) {
        let dst = to.file(target);
        if print::office(src, &dst, target).is_ok() && dst.metadata().is_ok_and(|m| m.len() > 0) {
            return Ok(dst);
        }
        let _ = std::fs::remove_file(&dst);
    }
    if let ("html" | "htm" | "svg", "pdf") = (ext.as_str(), target) {
        // a page goes to the browser as it is
        let dst = to.file("pdf");
        print::page(src, &dst)?;
        return Ok(dst);
    }
    if matches!((ext.as_str(), target), ("pdf", "txt")) {
        let pages = layout::read(src, password)?;
        if pages.iter().any(|p| !p.words.is_empty()) {
            let dst = to.file("txt");
            std::fs::write(&dst, layout::plain(&pages))?;
            return Ok(dst);
        }
    }
    let d = read(src, password, cx)?;
    cx.go_on()?;
    (cx.say)(0.95);
    write(&d, target, to)
}

/// Words, letters, pages and how long it takes to read.
pub fn count(src: &Path, password: &str, cx: Cx) -> Result<Vec<(String, String)>> {
    let d = read(src, password, cx)?;
    let t = to_text(&d);
    // scripts without spaces count by letter
    let dense = t.chars().filter(|c| matches!(*c as u32, 0x3040..=0x30ff | 0x4e00..=0x9fff | 0xac00..=0xd7af)).count();
    let n = t.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() + dense;
    let mut v = vec![("Words".into(), n.to_string()), ("Letters".into(), t.chars().filter(|c| !c.is_whitespace()).count().to_string()), ("Letters and spaces".into(), t.chars().filter(|c| !matches!(c, '\r' | '\n')).count().to_string()), ("Paragraphs".into(), d.blocks.iter().filter(|b| matches!(b, Block::Para(_) | Block::Item { .. } | Block::Quote(_))).count().to_string())];
    if ext_of(src) == "pdf" {
        v.push(("Pages".into(), pdf::facts(src, password)?.into_iter().find(|f| f.0 == "Pages").map(|f| f.1).unwrap_or_default()));
    }
    v.push(("Time to read".into(), format!("{} min", (n as f32 / 230.0).ceil().max(1.0))));
    Ok(v)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const SAMPLE: &str = "# A title\n\nSome **bold** and *slanted* text, `code` and a [link](https://example.com/a).\n\n- one\n- two\n    - inside\n\n1. first\n2. second\n\n> said & done\n\n| Name | Price |\n| --- | --- |\n| Ärmel | 3 € |\n| b\\|c | 4 |\n\n```\nlet a = 1;\n```\n\n## Next\n\nLast words.\n";

    pub fn sample() -> Doc {
        let mut d = md(SAMPLE, None);
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(40, 20, image::Rgb([200, 30, 90])));
        d.blocks.push(Block::Picture { data: pic::png(&img, &pic::Save::default()).unwrap(), ext: "png".into(), wide: 0.5 });
        d.author = "Yume".into();
        d.title = "A title".into();
        d
    }

    #[test]
    fn markdown_goes_round() {
        let d = md(SAMPLE, None);
        assert_eq!(to_md(&d, None).unwrap(), SAMPLE);
        assert!(matches!(&d.blocks[5], Block::Item { level: 0, number: Some(1), .. }), "{:?}", d.blocks[5]);
        assert!(matches!(&d.blocks[4], Block::Item { level: 1, number: None, .. }), "{:?}", d.blocks[4]);
        let again = html(&to_html(&d, "x"), &|_| None);
        assert_eq!(to_md(&again, None).unwrap(), SAMPLE);
        assert!(to_text(&d).contains("Name\tPrice\r\nÄrmel\t3 €"));
    }

    #[test]
    fn base64_goes_round() {
        for n in 0..9u32 {
            let b: Vec<u8> = (0..n).map(|i| (i * 37 + 200) as u8).collect();
            assert_eq!(unbase64(&base64(&b)), b);
        }
    }

    /// Everything Gyre writes, it can read back with the words, the table and the list intact.
    #[test]
    fn every_kind_goes_round() {
        let t = crate::Temp::new().unwrap();
        let d = sample();
        let want = to_text(&d);
        for ext in ["docx", "odt", "rtf", "epub", "fb2", "html", "md"] {
            let to = To::new(&t.0, Path::new("a.md"), "");
            let p = write(&d, ext, &to).unwrap();
            let back = read(&p, "", crate::tests::cx()).unwrap_or_else(|e| panic!("{ext}: {e:#}"));
            let got = to_text(&back);
            assert_eq!(got.trim(), want.trim(), "{ext}");
            assert_eq!(back.pictures().count(), 1, "{ext}");
            let bold = back.blocks.iter().any(|b| matches!(b, Block::Para(r) if r.iter().any(|r| r.bold && r.text.trim() == "bold")));
            assert!(bold, "{ext} lost bold");
            let link = back.blocks.iter().any(|b| matches!(b, Block::Para(r) if r.iter().any(|r| r.link.as_deref() == Some("https://example.com/a"))));
            assert!(link, "{ext} lost the link");
        }
        let p = write(&d, "pptx", &To::new(&t.0, Path::new("a.md"), "")).unwrap();
        let got = to_text(&read(&p, "", crate::tests::cx()).unwrap());
        assert!(got.contains("Ärmel") && got.contains("Last words."), "{got}");
    }
}
