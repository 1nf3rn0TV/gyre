//! Mail: single messages, Outlook files and whole mailboxes.

use crate::doc::{self, Block, Doc, Run};
use crate::kind::ext_of;
use crate::{Cx, To};
use anyhow::{anyhow, bail, Result};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

#[derive(Default, Debug)]
pub struct Mail {
    pub subject: String,
    pub from: String,
    pub to: String,
    pub cc: String,
    pub date: String,
    pub html: String,
    pub text: String,
    pub files: Vec<(String, Vec<u8>)>,
    /// Pictures the text shows, by the name it calls them.
    pub inside: HashMap<String, Vec<u8>>,
}

fn eml(b: &[u8]) -> Result<Mail> {
    use mail_parser::{Address, MessageParser, MimeHeaders, PartType};
    let m = MessageParser::default().parse(b).ok_or_else(|| anyhow!("This is not a mail"))?;
    let who = |a: Option<&Address>| -> String {
        a.map(|a| a.iter().map(|a| match (a.name(), a.address()) { (Some(n), Some(m)) => format!("{n} <{m}>"), (n, m) => n.or(m).unwrap_or_default().to_string() }).collect::<Vec<_>>().join(", ")).unwrap_or_default()
    };
    let mut o = Mail { subject: m.subject().unwrap_or_default().into(), from: who(m.from()), to: who(m.to()), cc: who(m.cc()), date: m.date().map(|d| format!("{:04}-{:02}-{:02} {:02}:{:02}", d.year, d.month, d.day, d.hour, d.minute)).unwrap_or_default(), ..Default::default() };
    let whole = |t: &PartType| matches!(t, PartType::Html(_));
    if let Some(i) = m.html_body.first().filter(|i| m.parts.get(**i as usize).is_some_and(|p| whole(&p.body))) {
        if let Some(PartType::Html(h)) = m.parts.get(*i as usize).map(|p| &p.body) { o.html = h.to_string(); }
    }
    o.text = m.body_text(0).unwrap_or_default().into_owned();
    for (i, a) in m.attachments().enumerate() {
        let kind = a.content_type().map(|c| format!("{}/{}", c.ctype(), c.subtype().unwrap_or_default())).unwrap_or_default();
        let ext = match kind.as_str() { "image/jpeg" => "jpg", "image/png" => "png", "image/gif" => "gif", "application/pdf" => "pdf", "message/rfc822" => "eml", "text/plain" => "txt", "text/html" => "html", "text/calendar" => "ics", _ => "bin" };
        let name = a.attachment_name().map(clean).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("attachment {}.{ext}", i + 1));
        let data = a.contents().to_vec();
        if let Some(id) = a.content_id() { o.inside.insert(id.trim_matches(['<', '>']).into(), data.clone()); }
        o.files.push((name, data));
    }
    Ok(o)
}

/// A name that is safe to use for a file.
pub fn clean(n: &str) -> String {
    let n: String = n.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    let n: String = n.trim_matches(['.', ' ']).chars().take(110).collect();
    if ["con", "prn", "aux", "nul"].contains(&n.to_lowercase().as_str()) { format!("{n} file") } else { n }
}

fn utf16(b: &[u8]) -> String {
    String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).trim_end_matches('\0').into()
}

/// Windows counts tenths of microseconds since 1601.
fn when(t: i64) -> String {
    let s = t / 10_000_000 - 11_644_473_600;
    let (y, m, d) = crate::exif::date(s.div_euclid(86400));
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", s.rem_euclid(86400) / 3600, s.rem_euclid(3600) / 60)
}

fn msg(b: Vec<u8>) -> Result<Mail> {
    let mut c = cfb::CompoundFile::open(Cursor::new(b)).map_err(|_| anyhow!("This mail is damaged"))?;
    let mut parts: HashMap<String, Vec<u8>> = HashMap::new();
    let names: Vec<PathBuf> = c.walk().filter(|e| e.is_stream()).map(|e| e.path().to_path_buf()).collect();
    for n in names {
        let mut v = Vec::new();
        if c.open_stream(&n).and_then(|mut s| s.read_to_end(&mut v)).is_ok() {
            parts.insert(n.to_string_lossy().replace('\\', "/").to_lowercase(), v);
        }
    }
    let raw = |at: &str, id: &str, kind: &str| parts.get(&format!("{at}/__substg1.0_{id}{kind}"));
    let get = |at: &str, id: &str| -> String { raw(at, id, "001f").map(|b| utf16(b)).or_else(|| raw(at, id, "001e").map(|b| crate::text::decode(b).trim_end_matches('\0').into())).unwrap_or_default() };
    let both = |n: String, m: String| if n.is_empty() || n == m { m } else if m.contains('@') { format!("{n} <{m}>") } else { n };
    let mut o = Mail { subject: get("", "0037"), from: both(get("", "0c1a"), Some(get("", "5d01")).filter(|m| m.contains('@')).unwrap_or(get("", "0c1f"))), to: get("", "0e04"), cc: get("", "0e03"), text: get("", "1000"), html: raw("", "1013", "0102").map(|b| crate::text::decode(b)).unwrap_or_else(|| get("", "1013")), ..Default::default() };
    if let Some(p) = parts.get("/__properties_version1.0") {
        // sent, else received
        let t = p.get(32..).unwrap_or_default().chunks_exact(16).filter(|e| matches!(u32::from_le_bytes([e[0], e[1], e[2], e[3]]), 0x0039_0040 | 0x0e06_0040)).map(|e| i64::from_le_bytes(e[8..16].try_into().unwrap_or_default())).find(|t| *t > 0);
        o.date = t.map(when).unwrap_or_default();
    }
    if o.html.is_empty() && o.text.trim().is_empty() {
        if let Some(r) = raw("", "1009", "0102").and_then(|b| unpack_rtf(b)) {
            o.text = doc::to_text(&crate::rtf::read(&r));
        }
    }
    let mut at: Vec<String> = parts.keys().filter_map(|k| k.strip_prefix("/__attach_version1.0_#").and_then(|k| k.split('/').next()).map(|k| format!("/__attach_version1.0_#{k}"))).collect();
    at.sort();
    at.dedup();
    for (i, a) in at.iter().enumerate() {
        let Some(data) = raw(a, "3701", "0102") else { continue };
        let n = [get(a, "3707"), get(a, "3704"), get(a, "3001")].into_iter().map(|n| clean(&n)).find(|n| !n.is_empty()).unwrap_or(format!("attachment {}", i + 1));
        let id = get(a, "3712");
        if !id.is_empty() { o.inside.insert(id, data.clone()); }
        o.files.push((n, data.clone()));
    }
    Ok(o)
}

/// Outlook packs RTF in its own way, with a small window of common words to start from.
fn unpack_rtf(b: &[u8]) -> Option<Vec<u8>> {
    const START: &[u8] = b"{\\rtf1\\ansi\\mac\\deff0\\deftab720{\\fonttbl;}{\\f0\\fnil \\froman \\fswiss \\fmodern \\fscript \\fdecor MS Sans SerifSymbolArialTimes New RomanCourier{\\colortbl\\red0\\green0\\blue0\r\n\\par \\pard\\plain\\f0\\fs20\\b\\i\\u\\tab\\tx";
    let size = u32::from_le_bytes(b.get(4..8)?.try_into().ok()?) as usize;
    if b.get(8..12)? == b"MELA" { return Some(b.get(16..)?.to_vec()); }
    let mut win = vec![b' '; 4096];
    win[..START.len()].copy_from_slice(START);
    let (mut w, mut i) = (START.len(), 16);
    let mut out = Vec::new();
    'all: while i < b.len() && out.len() < size {
        let flags = b[i];
        i += 1;
        for k in 0..8 {
            if flags >> k & 1 == 0 {
                let Some(c) = b.get(i) else { break 'all };
                out.push(*c); win[w] = *c; w = (w + 1) % 4096; i += 1;
            } else {
                let (Some(x), Some(y)) = (b.get(i), b.get(i + 1)) else { break 'all };
                i += 2;
                let (from, len) = ((*x as usize) << 4 | *y as usize >> 4, (*y & 15) as usize + 2);
                if from == w { break 'all; }
                for j in 0..len { let c = win[(from + j) % 4096]; out.push(c); win[w] = c; w = (w + 1) % 4096; }
            }
        }
    }
    Some(out)
}

pub fn read(p: &Path) -> Result<Mail> {
    let b = std::fs::read(p)?;
    if b.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) { msg(b) } else { eml(&b) }
}

fn page(m: &Mail) -> Doc {
    let mut d = if m.html.trim().is_empty() { doc::plain(&m.text) } else { doc::html(&m.html, &|n| { let k = n.strip_prefix("cid:").unwrap_or(n); m.inside.get(k).cloned().or_else(|| m.files.iter().find(|f| f.0 == k).map(|f| f.1.clone())) }) };
    let row = |k: &str, v: &str| (!v.trim().is_empty()).then(|| vec![vec![Run { bold: true, ..Run::plain(k) }], vec![Run::plain(v)]]);
    let shown: Vec<&str> = m.files.iter().map(|f| f.0.as_str()).collect();
    let rows: Vec<_> = [row("From", &m.from), row("To", &m.to), row("Copy", &m.cc), row("Date", &m.date), row("Files", &shown.join(", "))].into_iter().flatten().collect();
    let mut top = vec![Block::Head(1, vec![Run::plain(if m.subject.is_empty() { "No subject" } else { &m.subject })])];
    if !rows.is_empty() { top.push(Block::Table(rows)); }
    top.append(&mut d.blocks);
    Doc { title: m.subject.clone(), author: m.from.clone(), blocks: top }
}

pub fn doc(p: &Path) -> Result<Doc> {
    if matches!(ext_of(p).as_str(), "mht" | "mhtml") {
        // a saved web page
        let b = std::fs::read(p)?;
        let m = mail_parser::MessageParser::default().parse(&b).ok_or_else(|| anyhow!("This page is damaged"))?;
        use mail_parser::{MimeHeaders, PartType};
        let mut pics: HashMap<String, Vec<u8>> = HashMap::new();
        for a in &m.parts {
            if let Some(l) = a.content_location() { pics.insert(l.to_string(), a.contents().to_vec()); }
        }
        let h = m.parts.iter().find_map(|p| match &p.body { PartType::Html(h) => Some(h.to_string()), _ => None }).ok_or_else(|| anyhow!("There is no page in this file"))?;
        return Ok(doc::html(&h, &|n| pics.get(n).cloned()));
    }
    Ok(page(&read(p)?))
}

pub fn attachments(p: &Path, to: &To) -> Result<Vec<PathBuf>> {
    let m = read(p)?;
    if m.files.is_empty() {
        bail!("There are no files in this mail");
    }
    if let [(n, b)] = &m.files[..] {
        let own = Path::new(n);
        let f = crate::free_name(&to.dir, &crate::stem(own), &ext_of(own));
        std::fs::write(&f, b)?;
        return Ok(vec![f]);
    }
    let dir = to.folder("files")?;
    put(&dir, &m.files)?;
    Ok(vec![dir])
}

fn put(dir: &Path, files: &[(String, Vec<u8>)]) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (n, b) in files {
        let own = Path::new(n);
        std::fs::write(crate::free_name(dir, &crate::stem(own), &ext_of(own)), b)?;
    }
    Ok(())
}

/// Every message of a mailbox as a page of its own, in the folders it had.
pub fn unpack(p: &Path, target: &str, to: &To, cx: Cx) -> Result<PathBuf> {
    let dir = to.folder("mails")?;
    let mut n = 0;
    let mut save = |at: &Path, m: Mail| -> Result<()> {
        cx.go_on()?;
        std::fs::create_dir_all(at)?;
        let name = clean(&format!("{} {}", m.date.replace(':', "."), if m.subject.is_empty() { "No subject" } else { &m.subject }));
        let t = To { dir: at.into(), stem: name.clone(), word: String::new(), draft: false };
        doc::write(&page(&m), target, &t)?;
        if !m.files.is_empty() { put(&at.join(format!("{name} files")), &m.files)?; }
        n += 1;
        (cx.say)(1.0 - 1.0 / (1.0 + n as f32 / 60.0));
        Ok(())
    };
    let r = if ext_of(p) == "mbox" { mbox(&std::fs::read(p)?, &dir, &mut save) } else { pst(p, &dir, &mut save) };
    if n == 0 {
        let _ = std::fs::remove_dir_all(&dir);
        r?;
        bail!("There are no mails in this file");
    }
    r?;
    Ok(dir)
}

fn mbox(b: &[u8], dir: &Path, save: &mut dyn FnMut(&Path, Mail) -> Result<()>) -> Result<()> {
    let mut from = 0;
    let starts: Vec<usize> = std::iter::once(0).chain(b.windows(6).enumerate().filter(|(_, w)| *w == b"\nFrom ").map(|w| w.0 + 1)).chain([b.len()]).collect();
    for s in starts.into_iter().skip(1) {
        let m = &b[from..s];
        from = s;
        let body = m.iter().position(|c| *c == b'\n').map_or(&m[..0], |i| &m[i + 1..]);
        if let Ok(m) = eml(body) { save(dir, m)?; }
    }
    Ok(())
}

fn pst(p: &Path, dir: &Path, save: &mut dyn FnMut(&Path, Mail) -> Result<()>) -> Result<()> {
    use outlook_pst::ltp::prop_context::PropertyValue as V;
    use outlook_pst::messaging::attachment::{Attachment, AttachmentData, UnicodeAttachment};
    use outlook_pst::messaging::folder::Folder;
    use outlook_pst::messaging::message::UnicodeMessage;
    use outlook_pst::messaging::store::{Store, UnicodeStore};
    use outlook_pst::ndb::node_id::NodeId;
    use std::rc::Rc;
    let bad = |_: std::io::Error| anyhow!("This Outlook file is damaged");
    let store: Rc<dyn Store> = outlook_pst::open_store(p).map_err(bad)?;
    // files hang on the newer kind of store only
    let new = outlook_pst::UnicodePstFile::open(p).ok().and_then(|f| UnicodeStore::read(Rc::new(f)).ok());
    fn t(v: Option<&V>) -> String {
        match v { Some(V::Unicode(u)) => u.to_string(), Some(V::String8(u)) => u.to_string(), Some(V::Binary(b)) => crate::text::decode(b.buffer()), _ => String::new() }
    }
    let read = |id: NodeId| -> Option<Mail> {
        let e = store.properties().make_entry_id(id).ok()?;
        let m = store.open_message(&e, None).ok()?;
        let p = m.properties();
        let two = |n: String, a: String| if a.contains('@') && n != a { format!("{n} <{a}>") } else { n };
        let mut o = Mail { subject: t(p.get(0x37)).trim_start_matches(|c: char| (c as u32) < 32).into(), from: two(t(p.get(0xc1a)), t(p.get(0xc1f))), to: t(p.get(0xe04)), cc: t(p.get(0xe03)), text: t(p.get(0x1000)), html: t(p.get(0x1013)), ..Default::default() };
        if let Some(V::Time(d)) = p.get(0x39).or(p.get(0xe06)) { o.date = when(*d); }
        if o.html.is_empty() && o.text.is_empty() {
            if let Some(V::Binary(b)) = p.get(0x1009) { o.text = unpack_rtf(b.buffer()).map(|r| doc::to_text(&crate::rtf::read(&r))).unwrap_or_default(); }
        }
        if let (Some(tab), Some(new)) = (m.attachment_table(), &new) {
            let own = UnicodeMessage::read(new.clone(), &e, None).ok();
            for (i, row) in tab.rows_matrix().enumerate() {
                let Some(a) = own.clone().and_then(|m| UnicodeAttachment::read(m, NodeId::from(u32::from(row.id())), None).ok()) else { continue };
                if let Some(AttachmentData::Binary(b)) = a.data() {
                    let n = [t(a.properties().get(0x3707)), t(a.properties().get(0x3704))].into_iter().map(|n| clean(&n)).find(|n| !n.is_empty()).unwrap_or(format!("attachment {}", i + 1));
                    let id = t(a.properties().get(0x3712));
                    if !id.is_empty() { o.inside.insert(id, b.buffer().to_vec()); }
                    o.files.push((n, b.buffer().to_vec()));
                }
            }
        }
        Some(o)
    };
    let mut todo: Vec<(Rc<dyn Folder>, PathBuf)> = vec![(store.open_folder(&store.properties().ipm_sub_tree_entry_id().map_err(bad)?).map_err(bad)?, dir.to_path_buf())];
    while let Some((f, at)) = todo.pop() {
        if let Some(c) = f.contents_table() {
            for r in c.rows_matrix() {
                if let Some(m) = read(NodeId::from(u32::from(r.id()))) { save(&at, m)?; }
            }
        }
        if let Some(h) = f.hierarchy_table() {
            for r in h.rows_matrix() {
                let Ok(e) = store.properties().make_entry_id(NodeId::from(u32::from(r.id()))) else { continue };
                let Ok(k) = store.open_folder(&e) else { continue };
                let n = k.properties().display_name().map(|n| clean(&n)).unwrap_or_default();
                todo.push((k, at.join(if n.is_empty() { "Folder".into() } else { n })));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_mail_with_a_file() {
        let t = crate::Temp::new().unwrap();
        let p = t.0.join("a.eml");
        std::fs::write(&p, "From: =?utf-8?Q?Andr=C3=A9?= <a@example.com>\r\nTo: b@example.com\r\nSubject: Hello\r\nDate: Tue, 1 Dec 2026 10:20:00 +0000\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\nContent-Type: text/html\r\n\r\n<p>Hi <b>you</b></p>\r\n--x\r\nContent-Type: application/octet-stream; name=\"a:b.txt\"\r\nContent-Disposition: attachment; filename=\"a:b.txt\"\r\nContent-Transfer-Encoding: base64\r\n\r\naGV5\r\n--x--\r\n").unwrap();
        let d = doc::to_text(&doc(&p).unwrap());
        assert!(d.contains("From\tAndré <a@example.com>") && d.contains("2026-12-01 10:20") && d.contains("Hi you"), "{d}");
        let f = attachments(&p, &To::new(&t.0, &p, "")).unwrap();
        assert_eq!((f[0].file_name().unwrap().to_str().unwrap(), std::fs::read(&f[0]).unwrap()), ("a b.txt", b"hey".to_vec()));
        std::fs::write(t.0.join("b.mbox"), "From x\nSubject: one\n\nfirst\n\nFrom y\nSubject: two\n\nsecond\n").unwrap();
        let d = unpack(&t.0.join("b.mbox"), "txt", &To::new(&t.0, Path::new("b.mbox"), ""), crate::tests::cx()).unwrap();
        assert_eq!(std::fs::read_dir(d).unwrap().count(), 2);
    }
}
