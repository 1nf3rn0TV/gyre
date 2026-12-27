//! RTF, and the files of old Word, old PowerPoint and Hangul, which keep their text in their own ways.

use crate::doc::{self, words, Block, Doc, Run, Runs};
use crate::office::Pack;
use crate::xml::El;
use anyhow::{anyhow, bail, Result};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;

#[derive(Clone, Default)]
struct State {
    look: Run,
    skip: bool,
    /// What the letters go to when it is not the page.
    to: To,
    page: u32,
    uc: usize,
    hidden: bool,
}
#[derive(Clone, Copy, Default, PartialEq)]
enum To { #[default] Page, Field, Mark, Styles, Fonts, Picture, Title, Author }

fn code_page(n: u32) -> &'static encoding_rs::Encoding {
    match n {
        932 => encoding_rs::SHIFT_JIS, 936 => encoding_rs::GBK, 949 => encoding_rs::EUC_KR, 950 => encoding_rs::BIG5, 874 => encoding_rs::WINDOWS_874,
        1250 => encoding_rs::WINDOWS_1250, 1251 => encoding_rs::WINDOWS_1251, 1253 => encoding_rs::WINDOWS_1253, 1254 => encoding_rs::WINDOWS_1254, 1255 => encoding_rs::WINDOWS_1255, 1256 => encoding_rs::WINDOWS_1256, 1257 => encoding_rs::WINDOWS_1257, 1258 => encoding_rs::WINDOWS_1258,
        10000 => encoding_rs::MACINTOSH, 65001 => encoding_rs::UTF_8, _ => encoding_rs::WINDOWS_1252,
    }
}

#[derive(Default)]
struct Reader {
    out: Vec<Block>,
    line: Runs,
    bytes: Vec<u8>,
    // of the paragraph
    style: u32,
    outline: Option<u8>,
    level: u8,
    mark: String,
    table: bool,
    row: Vec<Runs>,
    cell: Runs,
    rows: Vec<Vec<Runs>>,
    rule: bool,
    // of the file
    styles: HashMap<u32, String>,
    style_now: (u32, String),
    fonts: HashMap<u32, u32>,
    font_now: u32,
    field: String,
    hex: String,
    bin: Vec<u8>,
    goal: f32,
    title: String,
    author: String,
}

pub fn read(b: &[u8]) -> Doc {
    let mut r = Reader::default();
    let mut st = State { uc: 1, page: 1252, ..Default::default() };
    let mut base = 1252;
    let mut stack: Vec<State> = Vec::new();
    let mut i = 0;
    let mut drop = 0;
    while i < b.len() {
        match b[i] {
            b'{' => { r.letters(&st); stack.push(st.clone()); i += 1; }
            b'}' => {
                r.letters(&st);
                let old = st.clone();
                st = stack.pop().unwrap_or_default();
                r.closed(&old, &mut st);
                i += 1;
            }
            b'\\' => {
                i += 1;
                match b.get(i) {
                    None => break,
                    Some(b'\'') => {
                        let v = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
                        i += 3;
                        if drop > 0 { drop -= 1; } else if let Some(v) = v { if !st.skip { r.bytes.push(v); } }
                    }
                    Some(c) if c.is_ascii_alphabetic() => {
                        let s = i;
                        while i < b.len() && b[i].is_ascii_alphabetic() { i += 1; }
                        let word = std::str::from_utf8(&b[s..i]).unwrap_or_default();
                        let n0 = i;
                        if b.get(i) == Some(&b'-') { i += 1; }
                        while i < b.len() && b[i].is_ascii_digit() { i += 1; }
                        let n: Option<i32> = std::str::from_utf8(&b[n0..i]).ok().and_then(|n| n.parse().ok());
                        if b.get(i) == Some(&b' ') { i += 1; }
                        if word == "bin" {
                            let k = n.unwrap_or(0).max(0) as usize;
                            let end = (i + k).min(b.len());
                            if st.to == To::Picture { r.bin.extend(&b[i..end]); }
                            i = end;
                        } else if word == "u" {
                            r.letters(&st);
                            if !st.skip { let c = n.unwrap_or(0) as u16; r.unit(c, &st); }
                            drop = st.uc;
                        } else {
                            // letters in several bytes may not be cut by a change of look
                            r.letters(&st);
                            drop = 0;
                            if word == "ansicpg" { base = n.unwrap_or(1252) as u32; st.page = base; }
                            r.word(word, n, &mut st, base);
                        }
                    }
                    Some(c) => {
                        match c {
                            b'\\' | b'{' | b'}' => { if drop > 0 { drop -= 1 } else if !st.skip { r.bytes.push(*c) } }
                            b'~' => { r.letters(&st); r.say("\u{a0}", &st) }
                            b'_' => { r.letters(&st); r.say("-", &st) }
                            b'*' => { r.letters(&st); if !b[i + 1..].starts_with(b"\\shppict") && !b[i + 1..].starts_with(b"\\fldinst") { st.skip = true; } }
                            b'\r' | b'\n' => { r.letters(&st); r.word("par", None, &mut st, base) }
                            _ => {}
                        }
                        i += 1;
                    }
                }
            }
            b'\r' | b'\n' => i += 1,
            c => {
                if drop > 0 { drop -= 1 } else if st.to == To::Picture { r.hex.push(c as char) } else if !st.skip { r.bytes.push(c) }
                i += 1;
            }
        }
    }
    r.letters(&st);
    r.par();
    r.end_table();
    let mut d = Doc { title: r.title, author: r.author, ..Default::default() };
    for b in r.out {
        match (d.blocks.last_mut(), b) {
            (Some(Block::Code(a)), Block::Code(b)) => { a.push('\n'); *a += &b; }
            (_, b) => d.blocks.push(b),
        }
    }
    d
}

impl Reader {
    fn letters(&mut self, st: &State) {
        if !self.bytes.is_empty() {
            let b = std::mem::take(&mut self.bytes);
            let t = code_page(st.page).decode_without_bom_handling(&b).0.into_owned();
            self.say(&t, st);
        }
    }
    fn unit(&mut self, c: u16, st: &State) {
        // letters beyond the first plane come as two halves
        if (0xd800..0xdc00).contains(&c) {
            self.style_now.0 = c as u32 | 1 << 31;
        } else if (0xdc00..0xe000).contains(&c) && self.style_now.0 >> 31 == 1 {
            let hi = self.style_now.0 as u16;
            self.style_now.0 = 0;
            self.say(&String::from_utf16_lossy(&[hi, c]), st);
        } else {
            self.say(&String::from_utf16_lossy(&[c]), st);
        }
    }
    fn say(&mut self, t: &str, st: &State) {
        if st.skip {
            return;
        }
        match st.to {
            To::Page if !st.hidden => match self.line.last_mut() {
                Some(l) if l.same_look(&st.look) => l.text += t,
                _ => self.line.push(Run { text: t.into(), ..st.look.clone() }),
            },
            To::Field => self.field += t,
            To::Mark => self.mark += t,
            To::Styles => for c in t.chars() { if c == ';' { let (n, s) = std::mem::take(&mut self.style_now); self.styles.insert(n, s.trim().to_lowercase()); } else { self.style_now.1.push(c) } },
            To::Title => self.title += t,
            To::Author => self.author += t,
            _ => {}
        }
    }
    /// A group ended, so what it gathered can be used.
    fn closed(&mut self, old: &State, st: &mut State) {
        if old.to == To::Field && st.to != To::Field {
            let f = std::mem::take(&mut self.field);
            if let Some(u) = f.trim().strip_prefix("HYPERLINK") {
                st.look.link = u.split('"').nth(1).map(String::from).or_else(|| Some(u.trim().into())).filter(|u| u.contains(':'));
            }
        }
        if old.to == To::Picture && st.to != To::Picture {
            let h: Vec<u8> = self.hex.bytes().filter(u8::is_ascii_hexdigit).collect();
            let mut data = std::mem::take(&mut self.bin);
            if data.is_empty() {
                data = h.chunks_exact(2).filter_map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
            }
            self.hex.clear();
            // old drawings come without their first bytes
            if doc::sniff(&data).is_none() && data.len() > 40 && data[0] == 1 && data[2] == 9 {
                let mut h = vec![0xd7, 0xcd, 0xc6, 0x9a, 0, 0, 0, 0, 0, 0];
                let (w, t) = ((self.goal.max(1000.0) / 1.44) as i16, (self.goal.max(1000.0) / 1.44) as i16);
                h.extend(w.to_le_bytes());
                h.extend(t.to_le_bytes());
                h.extend(1000u16.to_le_bytes());
                h.extend([0; 4]);
                let sum = h.chunks_exact(2).fold(0u16, |s, c| s ^ u16::from_le_bytes([c[0], c[1]]));
                h.extend(sum.to_le_bytes());
                h.extend(data);
                data = h;
            }
            if let Some(p) = doc::picture(data, (self.goal / 9072.0).min(1.0)) {
                self.out.push(p);
            }
            self.goal = 0.0;
        }
    }
    fn word(&mut self, w: &str, n: Option<i32>, st: &mut State, base: u32) {
        let on = n != Some(0);
        match w {
            "fonttbl" => st.to = To::Fonts,
            "stylesheet" => st.to = To::Styles,
            "colortbl" | "header" | "footer" | "headerl" | "headerr" | "headerf" | "footerl" | "footerr" | "footerf" | "nonshppict" | "xe" | "tc" | "objdata" | "object" | "generator" | "listtable" | "listoverridetable" | "pn" | "themedata" | "datastore" | "latentstyles" | "rsidtbl" | "operator" | "comment" | "doccomm" | "company" | "creatim" | "revtim" | "printim" | "buptim" => st.skip |= w != "object",
            "info" => st.to = To::Fonts,
            "title" => { if st.to == To::Fonts { st.to = To::Title } }
            "author" => { if st.to == To::Fonts { st.to = To::Author } }
            "fldinst" => { st.to = To::Field; st.skip = false }
            "pntext" | "listtext" => { st.to = To::Mark; self.mark.clear() }
            "pict" => { st.to = To::Picture; self.hex.clear(); self.bin.clear() }
            "shppict" => st.skip = false,
            "picwgoal" => self.goal = n.unwrap_or(0) as f32,
            "f" => { let f = n.unwrap_or(0) as u32; if st.to == To::Fonts { self.font_now = f } else { st.page = self.fonts.get(&f).copied().filter(|p| *p != 0).unwrap_or(base) } }
            "fcharset" => { let p = match n.unwrap_or(1) { 0 => 1252, 128 => 932, 129 => 949, 134 => 936, 136 => 950, 161 => 1253, 162 => 1254, 163 => 1258, 177 => 1255, 178 => 1256, 186 => 1257, 204 => 1251, 222 => 874, 238 => 1250, 77 => 10000, _ => 0 }; self.fonts.insert(self.font_now, p); }
            "uc" => st.uc = n.unwrap_or(1).max(0) as usize,
            "plain" => st.look = Run { link: st.look.link.clone(), ..Default::default() },
            "b" => st.look.bold = on,
            "i" => st.look.italic = on,
            "ul" | "uldb" | "ulw" | "uld" => st.look.under = on && st.look.link.is_none(),
            "ulnone" => st.look.under = false,
            "strike" | "striked" => st.look.strike = on,
            "v" => st.hidden = on,
            "s" => if st.to == To::Styles { self.style_now = (n.unwrap_or(0) as u32, String::new()) } else { self.style = n.unwrap_or(0) as u32 },
            "outlinelevel" => self.outline = n.filter(|n| *n < 9).map(|n| n as u8 + 1),
            "ilvl" => self.level = n.unwrap_or(0) as u8,
            "pard" => { self.style = 0; self.outline = None; self.level = 0; self.table = false; self.rule = false; }
            "brdrb" => self.rule = true,
            "intbl" => self.table = true,
            _ if st.skip || st.to != To::Page => {}
            "par" | "sect" => self.par(),
            "line" => self.say("\n", st),
            "tab" => self.say("\t", st),
            "page" => { self.par(); self.end_table(); self.out.push(Block::Break) }
            "cell" | "nestcell" => { let l = std::mem::take(&mut self.line); if !self.cell.is_empty() && !l.is_empty() { self.cell.push(Run::plain("\n")); } self.cell.extend(l); self.row.push(std::mem::take(&mut self.cell)); self.mark.clear(); }
            "row" | "nestrow" => { self.rows.push(std::mem::take(&mut self.row)); self.table = false; }
            "emdash" => self.say("—", st),
            "endash" => self.say("–", st),
            "bullet" => self.say("•", st),
            "lquote" => self.say("‘", st),
            "rquote" => self.say("’", st),
            "ldblquote" => self.say("“", st),
            "rdblquote" => self.say("”", st),
            "emspace" | "enspace" | "qmspace" => self.say(" ", st),
            _ => {}
        }
    }
    fn end_table(&mut self) {
        if !self.rows.is_empty() {
            self.out.push(Block::Table(std::mem::take(&mut self.rows)));
        }
    }
    fn par(&mut self) {
        let line = std::mem::take(&mut self.line);
        let mark = std::mem::take(&mut self.mark);
        if self.table {
            if !self.cell.is_empty() { self.cell.push(Run::plain("\n")); }
            self.cell.extend(line);
            return;
        }
        self.end_table();
        let style = self.styles.get(&self.style).cloned().unwrap_or_default();
        if words(&line).trim().is_empty() {
            if self.rule { self.out.push(Block::Rule); }
            if style.contains("code") { self.out.push(Block::Code(String::new())); }
            return;
        }
        let head = self.outline.or_else(|| style.strip_prefix("heading ").and_then(|n| n.trim().parse().ok()));
        let mark = mark.trim();
        self.out.push(if let Some(h) = head {
            Block::Head(h.clamp(1, 6), line.into_iter().map(|r| Run { bold: false, ..r }).collect())
        } else if style.contains("code") || style.contains("preformatted") {
            Block::Code(words(&line))
        } else if style.contains("quote") {
            Block::Quote(line)
        } else if !mark.is_empty() {
            Block::Item { level: self.level, number: mark.trim_end_matches(['.', ')']).parse().ok(), runs: line }
        } else {
            Block::Para(line)
        });
    }
}

pub fn write(d: &Doc) -> String {
    fn text(t: &str) -> String {
        let mut o = String::new();
        for c in t.replace("\r\n", "\n").chars() {
            match c {
                '\\' | '{' | '}' => { o.push('\\'); o.push(c) }
                '\n' => o += "\\line ",
                '\t' => o += "\\tab ",
                ' '..='~' => o.push(c),
                c => c.encode_utf16(&mut [0; 2]).iter().for_each(|u| o += &format!("\\u{}?", *u as i16)),
            }
        }
        o
    }
    let runs = |r: &[Run]| -> String {
        r.iter().map(|r| {
            let mut a = String::new();
            for (on, w) in [(r.bold, "\\b"), (r.italic, "\\i"), (r.under, "\\ul"), (r.strike, "\\strike"), (r.code, "\\f1")] { if on { a += w; } }
            let t = if a.is_empty() { text(&r.text) } else { format!("{{{a} {}}}", text(&r.text)) };
            match &r.link { Some(l) => format!("{{\\field{{\\*\\fldinst HYPERLINK \"{}\"}}{{\\fldrslt {{\\ul\\cf1 {t}}}}}}}", text(l)), None => t }
        }).collect()
    };
    let mut o = String::from("{\\rtf1\\ansi\\ansicpg1252\\deff0\\uc1{\\fonttbl{\\f0\\fswiss\\fcharset0 Calibri;}{\\f1\\fmodern\\fcharset0 Consolas;}}{\\colortbl;\\red75\\green52\\blue196;\\red85\\green82\\blue95;\\red200\\green197\\blue210;}{\\stylesheet{\\s0 Normal;}");
    let size = [36, 30, 26, 24, 22, 22];
    size.iter().enumerate().for_each(|(i, s)| o += &format!("{{\\s{0}\\sb280\\sa80\\keepn\\outlinelevel{i}\\b\\fs{s} heading {0};}}", i + 1));
    o += &format!("{{\\s20\\li400\\i Quote;}}{{\\s21\\f1\\fs19 Code;}}}}{{\\info{{\\title {}}}{{\\author {}}}}}\\paperw11906\\paperh16838\\margl1440\\margr1440\\margt1440\\margb1440\\f0\\fs22\n", text(&d.title), text(&d.author));
    for b in &d.blocks {
        match b {
            Block::Head(l, r) => { let l = (*l).clamp(1, 6) as usize; o += &format!("\\pard\\s{l}\\sb280\\sa80\\keepn\\outlinelevel{}{{\\b\\fs{} {}}}\\par\n", l - 1, size[l - 1], runs(r)); }
            Block::Para(r) => o += &format!("\\pard\\sa140\\sl271\\slmult1 {}\\par\n", runs(r)),
            Block::Quote(r) => o += &format!("\\pard\\s20\\li400\\sa140 {{\\cf2 {}}}\\par\n", runs(r)),
            Block::Code(t) => t.replace("\r\n", "\n").split('\n').for_each(|l| o += &format!("\\pard\\s21 {{\\f1\\fs19 {}}}\\par\n", text(l))),
            Block::Item { level, number, runs: r } => o += &format!("\\pard\\sa60\\ilvl{level}\\li{}\\fi-360 {{\\pntext {}\\tab}}{}\\par\n", 720 + *level as u32 * 360, number.map_or("\\u8226?".into(), |n| format!("{n}.")), runs(r)),
            Block::Table(t) => {
                let cols = t.iter().map(Vec::len).max().unwrap_or(1).max(1);
                for r in t {
                    o += "\\trowd\\trgaph108\\trleft0";
                    for k in 1..=cols { o += &format!("{}\\cellx{}", ["t", "l", "b", "r"].map(|s| format!("\\clbrdr{s}\\brdrs\\brdrw10\\brdrcf3")).concat(), 9026 * k / cols); }
                    o.push('\n');
                    for k in 0..cols { o += &format!("\\pard\\intbl {}\\cell\n", r.get(k).map(|c| runs(c)).unwrap_or_default()); }
                    o += "\\row\n";
                }
                o += "\\pard\\par\n";
            }
            Block::Picture { data, ext, wide } => {
                let (w, h) = image::ImageReader::new(Cursor::new(data)).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok()).unwrap_or((640, 480));
                let gw = if *wide > 0.0 { wide * 9072.0 } else { (w as f32 * 15.0).min(9072.0) };
                let (kind, hex): (&str, String) = match ext.as_str() {
                    "jpg" => ("jpegblip", data.iter().map(|b| format!("{b:02x}")).collect()),
                    "png" => ("pngblip", data.iter().map(|b| format!("{b:02x}")).collect()),
                    _ => { let Some(p) = image::load_from_memory(data).ok().and_then(|i| crate::pic::png(&i, &crate::pic::Save::default()).ok()) else { continue }; ("pngblip", p.iter().map(|b| format!("{b:02x}")).collect()) }
                };
                o += &format!("\\pard\\sa140 {{\\pict\\{kind}\\picw{w}\\pich{h}\\picwgoal{:.0}\\pichgoal{:.0}\n{hex}}}\\par\n", gw, gw * h as f32 / w.max(1) as f32);
            }
            Block::Rule => o += "\\pard\\brdrb\\brdrs\\brdrw10\\brdrcf3\\par\n",
            Block::Break => o += "\\page\n",
        }
    }
    o + "}"
}

// ---------- old Word ----------

fn u16_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as u32)
}
fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

type Cfb = cfb::CompoundFile<Cursor<Vec<u8>>>;

fn open(p: &Path) -> Result<Cfb> {
    cfb::CompoundFile::open(Cursor::new(std::fs::read(p)?)).map_err(|_| anyhow!("This file is damaged"))
}
fn stream(c: &mut Cfb, name: &str) -> Option<Vec<u8>> {
    let mut v = Vec::new();
    c.open_stream(name).ok()?.read_to_end(&mut v).ok()?;
    Some(v)
}

pub fn doc(p: &Path) -> Result<Doc> {
    let b = std::fs::read(p)?;
    // many files called .doc are something else
    if b.starts_with(b"{\\rtf") { return Ok(read(&b)); }
    if b.starts_with(b"PK") { return crate::office::docx(p); }
    if !b.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) {
        let t = crate::text::decode(&b);
        return Ok(if t.trim_start().starts_with('<') { doc::html(&t, &|_| None) } else { doc::plain(&t) });
    }
    let mut c = open(p)?;
    let main = stream(&mut c, "/WordDocument").ok_or_else(|| anyhow!("This document has no text in it"))?;
    let flags = u16_at(&main, 10).unwrap_or(0);
    if flags & 0x100 != 0 {
        bail!("This file is locked with a password");
    }
    let table = stream(&mut c, if flags & 0x200 != 0 { "/1Table" } else { "/0Table" }).unwrap_or_default();
    let text = (|| -> Option<String> {
        let (at, len) = (u32_at(&main, 0x1a2)? as usize, u32_at(&main, 0x1a6)? as usize);
        let mut x = table.get(at..at + len)?;
        while x.first() == Some(&1) { x = x.get(3 + u16_at(x, 1)? as usize..)?; }
        let x = x.get(5..)?;
        let n = (x.len() - 4) / 12;
        let mut left = u32_at(&main, 0x4c)? as usize;
        let mut out = String::new();
        for i in 0..n {
            let len = ((u32_at(x, i * 4 + 4)? - u32_at(x, i * 4)?) as usize).min(left);
            left -= len;
            let fc = u32_at(x, (n + 1) * 4 + i * 8 + 2)?;
            if fc & 0x4000_0000 != 0 {
                let s = (fc & 0x3fff_ffff) as usize / 2;
                out += &encoding_rs::WINDOWS_1252.decode_without_bom_handling(main.get(s..(s + len).min(main.len()))?).0;
            } else {
                let u: Vec<u16> = main.get(fc as usize..(fc as usize + len * 2).min(main.len()))?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                out += &String::from_utf16_lossy(&u);
            }
        }
        Some(out)
    })().ok_or_else(|| anyhow!("This document is damaged"))?;
    Ok(marked(&text))
}

/// Text with the marks Word puts between paragraphs, cells and fields.
fn marked(t: &str) -> Doc {
    let mut d = Doc::default();
    let mut line = String::new();
    let (mut row, mut rows): (Vec<Runs>, Vec<Vec<Runs>>) = (Vec::new(), Vec::new());
    // inside the hidden half of a field
    let mut deep = 0;
    let mut fields: Vec<bool> = Vec::new();
    for c in t.chars() {
        match c {
            '\u{13}' => { fields.push(true); deep += 1; }
            '\u{14}' => if fields.last() == Some(&true) { if let Some(f) = fields.last_mut() { *f = false; } deep -= 1; },
            '\u{15}' => if fields.pop() == Some(true) { deep -= 1; },
            _ if deep > 0 => {}
            '\r' | '\u{c}' => {
                if !rows.is_empty() && row.is_empty() { d.blocks.push(Block::Table(std::mem::take(&mut rows))); }
                if row.is_empty() { d.push(vec![Run::plain(std::mem::take(&mut line))]); } else { line.push('\n'); }
                if c == '\u{c}' { d.blocks.push(Block::Break); }
            }
            '\u{7}' => {
                if line.is_empty() && !row.is_empty() { rows.push(std::mem::take(&mut row)); } else { row.push(vec![Run::plain(std::mem::take(&mut line))]); }
            }
            '\u{b}' => line.push('\n'),
            '\u{1e}' => line.push('-'),
            c if c < ' ' && c != '\t' => {}
            c => line.push(c),
        }
    }
    if !rows.is_empty() { d.blocks.push(Block::Table(rows)); }
    d.push(vec![Run::plain(line)]);
    d
}

// ---------- old PowerPoint ----------

pub fn ppt(p: &Path) -> Result<Doc> {
    if std::fs::read(p)?.starts_with(b"PK") { return crate::office::pptx(p); }
    let mut c = open(p)?;
    if c.exists("/EncryptedSummary") { bail!("This file is locked with a password"); }
    let b = stream(&mut c, "/PowerPoint Document").ok_or_else(|| anyhow!("There are no slides in this file"))?;
    // the outline of every slide, then what stands on the slides themselves
    let mut outline: Vec<Vec<(u32, String)>> = Vec::new();
    let mut own: Vec<Vec<(u32, String)>> = Vec::new();
    fn walk(b: &[u8], at: Option<&mut Vec<(u32, String)>>, outline: &mut Vec<Vec<(u32, String)>>, own: &mut Vec<Vec<(u32, String)>>, list: bool, deep: u32) {
        let mut i = 0;
        let mut kind = 4;
        let mut at = at;
        while let (Some(v), Some(t), Some(n)) = (u16_at(b, i), u16_at(b, i + 2), u32_at(b, i + 4)) {
            let end = (i + 8).saturating_add(n as usize).min(b.len());
            let x = &b[i + 8..end];
            let text = match t { 4000 => Some(String::from_utf16_lossy(&x.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())), 4008 => Some(encoding_rs::WINDOWS_1252.decode_without_bom_handling(x).0.into_owned()), _ => None };
            if t == 3999 { kind = u32_at(x, 0).unwrap_or(4); }
            if t == 1011 && list { outline.push(Vec::new()); }
            if let Some(s) = text {
                let to = if list { outline.last_mut() } else { at.as_deref_mut() };
                if let Some(o) = to { o.push((kind, s)); }
            }
            if v & 15 == 15 && deep < 40 {
                match t {
                    1006 => { let mut s = Vec::new(); walk(x, Some(&mut s), outline, own, false, deep + 1); own.push(s); }
                    // the first list holds the slides, the others masters and notes
                    4080 if v >> 4 == 0 => walk(x, None, outline, own, true, deep + 1),
                    4080 | 1016 | 1008 => {}
                    _ => walk(x, at.as_deref_mut(), outline, own, list, deep + 1),
                }
            }
            i = end;
        }
    }
    walk(&b, None, &mut outline, &mut own, false, 0);
    let mut d = Doc::default();
    for i in 0..outline.len().max(own.len()) {
        d.blocks.push(Block::Break);
        for (k, t) in outline.get(i).into_iter().chain(own.get(i)).flatten() {
            for l in t.split('\r').map(|l| l.replace('\u{b}', "\n")).filter(|l| !l.trim().is_empty() && l.trim() != "*") {
                let r = vec![Run::plain(l)];
                d.blocks.push(match k { 0 | 6 => Block::Head(2, r), 1 | 7 | 8 => Block::Item { level: 0, number: None, runs: r }, _ => Block::Para(r) });
            }
        }
    }
    Ok(d)
}

// ---------- Hangul ----------

pub fn hwp(p: &Path) -> Result<Doc> {
    let b = std::fs::read(p)?;
    let mut d = Doc::default();
    if b.starts_with(b"PK") {
        let mut z = Pack::from(b)?;
        let mut parts: Vec<String> = z.names.iter().filter(|n| n.starts_with("Contents/section") && n.ends_with(".xml")).cloned().collect();
        parts.sort_by_key(|n| (n.len(), n.clone()));
        for n in parts {
            if let Some(x) = z.xml(&n) { hwpx(&x, &mut d.blocks); }
        }
        return Ok(d);
    }
    if b.starts_with(b"HWP Document File V") {
        bail!("This is a Hangul file from before 2000. Open it in Hangul or its free viewer and save it again");
    }
    let mut c = open(p)?;
    let flags = stream(&mut c, "/FileHeader").and_then(|h| u32_at(&h, 36)).ok_or_else(|| anyhow!("This is not a Hangul document"))?;
    if flags & 2 != 0 { bail!("This file is locked with a password"); }
    for n in 0.. {
        let Some(raw) = stream(&mut c, &format!("/BodyText/Section{n}")) else { break };
        let data = if flags & 1 != 0 { let mut o = Vec::new(); flate2::read::DeflateDecoder::new(&raw[..]).read_to_end(&mut o).ok(); o } else { raw };
        let mut i = 0;
        while let Some(h) = u32_at(&data, i) {
            let (tag, mut len) = (h & 0x3ff, (h >> 20) as usize);
            i += 4;
            if len == 0xfff { len = u32_at(&data, i).unwrap_or(0) as usize; i += 4; }
            let end = (i + len).min(data.len());
            if tag == 67 {
                let u: Vec<u16> = data[i..end].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                let mut t = Vec::new();
                let mut k = 0;
                while k < u.len() {
                    match u[k] {
                        0 | 24..=31 => k += 1,
                        10 => { t.push(10); k += 1 }
                        13 => k += 1,
                        9 => { t.push(9); k += 8 }
                        // the rest stand for drawings, tables and notes, and take eight places
                        1..=23 => k += 8,
                        c => { t.push(c); k += 1 }
                    }
                }
                d.push(vec![Run::plain(String::from_utf16_lossy(&t))]);
            }
            i = end;
        }
    }
    if d.blocks.is_empty() {
        if let Some(t) = stream(&mut c, "/PrvText") {
            let u: Vec<u16> = t.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u).lines().for_each(|l| d.push(vec![Run::plain(l)]));
        }
    }
    Ok(d)
}

fn hwpx(x: &El, out: &mut Vec<Block>) {
    for e in x.els() {
        match e.local() {
            "p" => {
                let mut line = String::new();
                let mut after = Vec::new();
                for r in e.els().filter(|r| r.is("run")) {
                    for k in r.els() {
                        match k.local() {
                            "t" => line += &k.text(),
                            "tbl" => after.push(Block::Table(k.els().filter(|r| r.is("tr")).map(|r| r.els().filter(|c| c.is("tc")).map(|c| vec![Run::plain(c.all("t").iter().map(|t| t.text()).collect::<Vec<_>>().join("\n"))]).collect()).collect())),
                            _ => { if let Some(s) = k.find("subList") { hwpx(s, &mut after) } }
                        }
                    }
                }
                if !line.trim().is_empty() { out.push(Block::Para(vec![Run::plain(line)])); }
                out.extend(after);
            }
            _ => hwpx(e, out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_other_programs_write() {
        let d = read(b"{\\rtf1\\ansi\\ansicpg1251{\\fonttbl{\\f0\\fcharset204 Arial;}{\\f1\\fcharset0 Arial;}}\\f0 \\'cf\\'f0\\'e8\\par\\f1 caf\\'e9 {\\b bold}\\u8364?\\par{\\*\\junk nope}\\trowd\\cellx1\\cellx2\\intbl a\\cell b\\cell\\row\\pard end}");
        assert_eq!(doc::to_text(&d), "При\r\n\r\ncafé bold€\r\n\r\na\tb\r\n\r\nend\r\n");
    }

    #[test]
    fn old_word_marks() {
        let d = marked("Title\rSee \u{13} HYPERLINK \"x\" \u{14}this\u{15} now\ra\u{7}b\u{7}\u{7}c\u{7}d\u{7}\u{7}after\r");
        assert_eq!(doc::to_text(&d), "Title\r\n\r\nSee this now\r\n\r\na\tb\r\nc\td\r\n\r\nafter\r\n");
    }
}
