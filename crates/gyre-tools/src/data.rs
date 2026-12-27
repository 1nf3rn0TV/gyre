//! Files that hold data: JSON, YAML, TOML, XML, plist, INI, contacts and calendars.

use crate::kind::ext_of;
use crate::recipe::Step;
use crate::xml::{self, esc, El, Node};
use crate::{sheet, Cx, To};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub fn read(p: &Path) -> Result<Value> {
    let ext = ext_of(p);
    let raw = std::fs::read(p)?;
    if raw.starts_with(b"bplist") {
        return bplist(&raw).ok_or_else(|| anyhow!("This file is damaged"));
    }
    parse(&crate::text::decode(&raw), &ext)
}

pub fn parse(t: &str, ext: &str) -> Result<Value> {
    let t = t.trim_start_matches('\u{feff}');
    Ok(match ext {
        "json" | "geojson" | "topojson" | "ipynb" => json(t)?,
        "jsonl" | "ndjson" => Value::Array(t.lines().filter(|l| !l.trim().is_empty()).enumerate().map(|(i, l)| serde_json::from_str(l).with_context(|| format!("Line {} is not JSON", i + 1))).collect::<Result<_>>()?),
        "yaml" | "yml" => {
            let docs: Vec<Value> = serde_yaml_ng::Deserializer::from_str(t).map(|d| { let v: serde_yaml_ng::Value = serde::Deserialize::deserialize(d)?; Ok(yaml(v)) }).collect::<Result<_, serde_yaml_ng::Error>>().map_err(|e| anyhow!("This YAML has a mistake: {e}"))?;
            if docs.len() == 1 { docs.into_iter().next().unwrap_or_default() } else { Value::Array(docs) }
        }
        "toml" => serde_json::to_value(toml::from_str::<toml::Table>(t).map_err(|e| anyhow!("This TOML has a mistake: {}", e.message()))?).map(dates)?,
        "xml" | "plist" => {
            let x = xml::xml(t);
            let root = x.els().next().ok_or_else(|| anyhow!("There is no XML in this file"))?;
            if root.is("plist") { root.els().next().map(plist).unwrap_or_default() } else { Value::Object([(root.name.clone(), from_xml(root))].into_iter().collect()) }
        }
        "ini" => ini(t),
        "vcf" => cards(t, "VCARD"),
        "ics" => cards(t, "VEVENT"),
        "csv" => sheet::value(&[sheet::Sheet { name: String::new(), rows: sheet::csv(t, sheet::separator(t)) }]),
        e => bail!("Gyre can not read {e} as data"),
    })
}

/// JSON, also with comments and a comma too many, as settings files often have them.
fn json(t: &str) -> Result<Value> {
    let first = serde_json::from_str(t);
    let Err(e) = first else { return Ok(first?) };
    let b: Vec<char> = t.chars().collect();
    let (mut o, mut i) = (String::with_capacity(t.len()), 0);
    while i < b.len() {
        match (b[i], b.get(i + 1)) {
            ('"', _) => { let s = i; i += 1; while i < b.len() && b[i] != '"' { i += 1 + (b[i] == '\\') as usize; } i += 1; o.extend(&b[s..i.min(b.len())]); }
            ('/', Some('/')) => while i < b.len() && b[i] != '\n' { i += 1 },
            ('/', Some('*')) => { i += 2; while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') { i += 1; } i += 2; }
            (',', _) if b[i + 1..].iter().find(|c| !c.is_whitespace()).is_some_and(|c| matches!(c, '}' | ']')) => i += 1,
            (c, _) => { o.push(c); i += 1; }
        }
    }
    if let Ok(v) = serde_json::from_str(&o) { return Ok(v); }
    // some tools write one thing after the other
    let many: Result<Vec<Value>, _> = serde_json::Deserializer::from_str(&o).into_iter().collect();
    match many { Ok(v) if v.len() > 1 => Ok(Value::Array(v)), _ => bail!("This JSON has a mistake in line {}, column {}", e.line(), e.column()) }
}

fn yaml(v: serde_yaml_ng::Value) -> Value {
    use serde_yaml_ng::Value as Y;
    match v {
        Y::Null => Value::Null,
        Y::Bool(b) => b.into(),
        Y::Number(n) => n.as_i64().map(Value::from).or_else(|| n.as_u64().map(Value::from)).or_else(|| n.as_f64().and_then(serde_json::Number::from_f64).map(Value::Number)).unwrap_or(Value::Null),
        Y::String(s) => s.into(),
        Y::Sequence(s) => Value::Array(s.into_iter().map(yaml).collect()),
        Y::Mapping(m) => Value::Object(m.into_iter().map(|(k, v)| (match yaml(k) { Value::String(s) => s, k => k.to_string() }, yaml(v))).collect()),
        Y::Tagged(t) => yaml(t.value),
    }
}

/// The TOML reader hands out dates in a wrapper of its own.
fn dates(v: Value) -> Value {
    match v {
        Value::Object(m) if m.len() == 1 && m.contains_key("$__toml_private_datetime") => m.into_iter().next().map(|m| m.1).unwrap_or_default(),
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, v)| (k, dates(v))).collect()),
        Value::Array(a) => Value::Array(a.into_iter().map(dates).collect()),
        v => v,
    }
}

fn from_xml(e: &El) -> Value {
    let mut m = Map::new();
    e.attrs.iter().for_each(|(k, v)| { m.insert(format!("@{k}"), v.clone().into()); });
    for k in e.els() {
        let v = from_xml(k);
        match m.get_mut(&k.name) {
            Some(Value::Array(a)) => a.push(v),
            Some(o) => { let old = o.take(); *o = Value::Array(vec![old, v]); }
            None => { m.insert(k.name.clone(), v); }
        }
    }
    let t: String = e.kids.iter().filter_map(|k| match k { Node::Text(t) => Some(t.as_str()), _ => None }).collect();
    let t = t.trim();
    if m.is_empty() { return t.into(); }
    if !t.is_empty() { m.insert("#text".into(), t.into()); }
    Value::Object(m)
}

fn plist(e: &El) -> Value {
    match e.name.as_str() {
        "dict" => { let k: Vec<&El> = e.els().collect(); Value::Object(k.chunks_exact(2).map(|p| (p[0].text(), plist(p[1]))).collect()) }
        "array" => Value::Array(e.els().map(plist).collect()),
        "true" => true.into(),
        "false" => false.into(),
        "integer" => e.text().trim().parse::<i64>().map(Value::from).unwrap_or_default(),
        "real" => e.text().trim().parse::<f64>().ok().and_then(serde_json::Number::from_f64).map_or(Value::Null, Value::Number),
        _ => e.text().into(),
    }
}

/// Apple's binary property list.
fn bplist(b: &[u8]) -> Option<Value> {
    let t = b.get(b.len().checked_sub(32)?..)?;
    let (os, rs) = (t[6] as usize, t[7] as usize);
    let num = |b: &[u8]| b.iter().fold(0u64, |n, v| n << 8 | *v as u64);
    let (n, top, table) = (num(&t[8..16]) as usize, num(&t[16..24]) as usize, num(&t[24..32]) as usize);
    struct R<'a> { b: &'a [u8], os: usize, rs: usize, n: usize, table: usize }
    impl R<'_> {
        fn num(&self, at: usize, n: usize) -> Option<u64> { Some(self.b.get(at..at + n)?.iter().fold(0u64, |n, v| n << 8 | *v as u64)) }
        fn obj(&self, i: usize, deep: u32) -> Option<Value> {
            if i >= self.n || deep > 60 { return None; }
            let at = self.num(self.table + i * self.os, self.os)? as usize;
            let m = *self.b.get(at)?;
            let (mut len, mut at) = ((m & 15) as usize, at + 1);
            if len == 15 && m >> 4 > 3 { let k = 1usize << (self.b.get(at)? & 15); len = self.num(at + 1, k)? as usize; at += 1 + k; }
            Some(match m >> 4 {
                0 => match m { 8 => false.into(), 9 => true.into(), _ => Value::Null },
                1 => { let k = 1usize << (m & 15); Value::from(self.num(at + k.saturating_sub(8), k.min(8))? as i64) }
                2 => { let v = self.num(at, 1 << (m & 15))?; let f = if m & 15 == 2 { f32::from_bits(v as u32) as f64 } else { f64::from_bits(v) }; serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number) }
                3 => { let s = f64::from_bits(self.num(at, 8)?) as i64 + 978_307_200; let (y, mo, d) = crate::exif::date(s.div_euclid(86400)); let s = s.rem_euclid(86400); format!("{y:04}-{mo:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60).into() }
                4 => crate::doc::base64(self.b.get(at..at + len)?).into(),
                5 => String::from_utf8_lossy(self.b.get(at..at + len)?).into_owned().into(),
                6 => String::from_utf16_lossy(&self.b.get(at..at + len * 2)?.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()).into(),
                10 | 12 => Value::Array((0..len).map(|k| self.obj(self.num(at + k * self.rs, self.rs)? as usize, deep + 1)).collect::<Option<_>>()?),
                13 => Value::Object((0..len).map(|k| Some((self.obj(self.num(at + k * self.rs, self.rs)? as usize, deep + 1)?.as_str()?.to_string(), self.obj(self.num(at + (len + k) * self.rs, self.rs)? as usize, deep + 1)?))).collect::<Option<_>>()?),
                _ => Value::Null,
            })
        }
    }
    R { b, os, rs, n, table }.obj(top, 0)
}

fn ini(t: &str) -> Value {
    let mut m = Map::new();
    let mut at = String::new();
    for l in t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with([';', '#'])) {
        if let Some(s) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            at = s.trim().into();
            m.entry(at.clone()).or_insert_with(|| Value::Object(Map::new()));
        } else if let Some((k, v)) = l.split_once('=') {
            let v = v.trim().trim_matches('"').into();
            match m.get_mut(&at) { Some(Value::Object(o)) => { o.insert(k.trim().into(), v); } _ => { m.insert(k.trim().into(), v); } }
        }
    }
    Value::Object(m)
}

/// Contacts and events share one way of writing: `NAME;OPTION=x:value`, long lines broken with a space.
fn cards(t: &str, kind: &str) -> Value {
    let t = t.replace("\n ", "").replace("\n\t", "").replace("=\n", "");
    let mut out = Vec::new();
    let mut now: Option<Map<String, Value>> = None;
    let mut deep = 0;
    for l in t.lines() {
        let l = l.trim_end();
        let up = l.to_ascii_uppercase();
        if up == format!("BEGIN:{kind}") { now = Some(Map::new()); deep = 0; continue; }
        if up == format!("END:{kind}") { out.extend(now.take().map(Value::Object)); continue; }
        if up.starts_with("BEGIN:") { deep += 1; continue; }
        if up.starts_with("END:") { deep -= 1; continue; }
        let (Some(m), Some((head, v))) = (now.as_mut(), l.split_once(':')) else { continue };
        if deep > 0 { continue; }
        let mut parts = head.split(';');
        let name = parts.next().unwrap_or_default().rsplit('.').next().unwrap_or_default().to_ascii_uppercase();
        let opts: Vec<String> = parts.map(|p| p.to_ascii_uppercase()).collect();
        let mut v = v.to_string();
        if opts.iter().any(|o| o.contains("QUOTED-PRINTABLE")) { v = quoted(&v); }
        let plain = v.replace("\\n", "\n").replace("\\N", "\n").replace("\\,", ",").replace("\\;", ";").replace("\\\\", "\\");
        let kind = opts.iter().flat_map(|o| o.trim_start_matches("TYPE=").split(',')).map(|o| o.trim_matches('"')).find(|o| matches!(*o, "HOME" | "WORK" | "CELL" | "MOBILE" | "FAX")).map(|k| match k { "HOME" => " home", "WORK" => " work", "FAX" => " fax", _ => " mobile" }).unwrap_or("");
        let (key, val) = match name.as_str() {
            "VERSION" | "PRODID" | "REV" | "DTSTAMP" | "PHOTO" | "LOGO" | "SEQUENCE" | "CLASS" | "TRANSP" | "CREATED" | "LAST-MODIFIED" => continue,
            _ if name.starts_with("X-") => continue,
            "FN" => ("Name".to_string(), plain),
            "N" => { let p: Vec<&str> = v.split(';').collect(); for (k, i) in [("Last name", 0), ("First name", 1)] { if let Some(x) = p.get(i).filter(|x| !x.is_empty()) { m.insert(k.into(), (*x).into()); } } continue }
            "TEL" => (format!("Phone{kind}"), plain.trim_start_matches("tel:").into()),
            "EMAIL" => (format!("E-mail{kind}"), plain),
            "ADR" => (format!("Address{kind}"), v.split(';').map(|p| p.trim().replace("\\n", " ").replace("\\,", ",")).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")),
            "ORG" => ("Company".into(), v.replace(';', ", ").trim_end_matches(", ").into()),
            "TITLE" => ("Job".into(), plain),
            "BDAY" => ("Birthday".into(), day(&plain)),
            "URL" => ("Website".into(), plain),
            "NOTE" => ("Note".into(), plain),
            "SUMMARY" => ("Title".into(), plain),
            "DTSTART" => ("Start".into(), day(&plain)),
            "DTEND" => ("End".into(), day(&plain)),
            "LOCATION" => ("Place".into(), plain),
            "DESCRIPTION" => ("Text".into(), plain),
            "RRULE" => ("Repeats".into(), plain),
            "UID" => ("Id".into(), plain),
            "STATUS" => ("Status".into(), plain.to_lowercase()),
            "ORGANIZER" => ("Organiser".into(), plain.trim_start_matches("mailto:").into()),
            "ATTENDEE" => ("People".into(), plain.trim_start_matches("mailto:").into()),
            n => { let mut c = n.to_lowercase(); if let Some(f) = c.get_mut(..1) { f.make_ascii_uppercase(); } (c, plain) }
        };
        match m.get_mut(&key) { Some(Value::String(o)) => { *o += ", "; *o += &val; } _ => { m.insert(key, val.into()); } }
    }
    Value::Array(out)
}

fn quoted(t: &str) -> String {
    let b = t.as_bytes();
    let (mut o, mut i) = (Vec::new(), 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'=', Some(v)) => { o.push(v); i += 3; } (c, _) => { o.push(c); i += 1; } }
    }
    crate::text::decode(&o)
}

/// `20270101T093000Z` as people write it.
fn day(t: &str) -> String {
    let d: String = t.chars().filter(char::is_ascii_digit).collect();
    match d.len() {
        8 => format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]),
        12.. if t.as_bytes().get(8) == Some(&b'T') => format!("{}-{}-{} {}:{}", &d[..4], &d[4..6], &d[6..8], &d[8..10], &d[10..12]),
        _ => t.into(),
    }
}

// ---------- writing ----------

pub fn write(v: &Value, target: &str) -> Result<String> {
    Ok(match target {
        "json" => serde_json::to_string_pretty(v)? + "\n",
        "jsonl" => match v { Value::Array(a) => a.iter().map(|v| v.to_string() + "\n").collect(), v => v.to_string() + "\n" },
        "yaml" => serde_yaml_ng::to_string(v)?,
        "toml" => {
            // the top of a TOML file is always a table, and nothing can be empty
            let v = match v { Value::Object(_) => v.clone(), v => Value::Object([("items".to_string(), v.clone())].into_iter().collect()) };
            toml::to_string_pretty(&full(v).unwrap_or_default()).map_err(|e| anyhow!("TOML has no way to write this: {e}"))?
        }
        "xml" => {
            let (name, v) = match v { Value::Object(m) if m.len() == 1 => m.iter().next().map(|(k, v)| (tag(k), v)).filter(|(_, v)| !v.is_array()).unwrap_or(("root".into(), v)), v => ("root".into(), v) };
            let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
            to_xml(&name, v, 0, &mut o);
            o
        }
        t => bail!("Data can not become {t}"),
    })
}

fn full(v: Value) -> Option<Value> {
    match v {
        Value::Null => None,
        Value::Object(m) => Some(Value::Object(m.into_iter().filter_map(|(k, v)| Some((k, full(v)?))).collect())),
        Value::Array(a) => Some(Value::Array(a.into_iter().filter_map(full).collect())),
        v => Some(v),
    }
}

/// A name XML allows.
fn tag(k: &str) -> String {
    let n: String = k.chars().map(|c| if c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':') { c } else { '_' }).collect();
    if n.starts_with(|c: char| c.is_alphabetic() || c == '_') { n } else { format!("_{n}") }
}

fn to_xml(name: &str, v: &Value, deep: usize, o: &mut String) {
    let pad = "  ".repeat(deep);
    let plain = |v: &Value| match v { Value::String(s) => esc(s), Value::Null => String::new(), v => v.to_string() };
    match v {
        Value::Array(a) => a.iter().for_each(|v| to_xml(if deep == 0 { "root" } else { name }, &if deep == 0 { Value::Object([("item".to_string(), v.clone())].into_iter().collect()) } else { v.clone() }, deep, o)),
        Value::Object(m) => {
            *o += &format!("{pad}<{name}");
            m.iter().filter(|(k, v)| k.starts_with('@') && !v.is_object() && !v.is_array()).for_each(|(k, v)| *o += &format!(" {}=\"{}\"", tag(&k[1..]), plain(v)));
            let kids: Vec<_> = m.iter().filter(|(k, _)| !k.starts_with('@') && *k != "#text").collect();
            let text = m.get("#text").map(plain).unwrap_or_default();
            if kids.is_empty() && text.is_empty() { *o += "/>\n"; return; }
            *o += &format!(">{text}");
            if !kids.is_empty() {
                o.push('\n');
                kids.into_iter().for_each(|(k, v)| if v.is_array() && v.as_array().is_some_and(Vec::is_empty) { } else { to_xml(&tag(k), v, deep + 1, o) });
                *o += &pad;
            }
            *o += &format!("</{name}>\n");
        }
        v => *o += &match plain(v) { t if t.is_empty() => format!("{pad}<{name}/>\n"), t => format!("{pad}<{name}>{t}</{name}>\n") },
    }
}

/// Rows of a table as contacts or events.
fn to_cards(v: &Value, target: &str) -> Result<String> {
    let Value::Array(rows) = v else { bail!("This needs a table with one row for each") };
    let e = |t: &str| t.replace('\\', "\\\\").replace('\n', "\\n").replace(',', "\\,").replace(';', "\\;");
    let mut o = String::new();
    if target == "ics" { o += "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Gyre//EN\r\n"; }
    let mut n = 0;
    for r in rows {
        let Value::Object(m) = r else { continue };
        let get = |names: &[&str]| m.iter().find(|(k, v)| !v.is_null() && names.iter().any(|n| k.to_lowercase() == *n)).map(|(_, v)| match v { Value::String(s) => s.clone(), v => v.to_string() }).filter(|t| !t.trim().is_empty());
        if target == "vcf" {
            let (first, last) = (get(&["first name", "firstname", "given name", "prénom", "prenom"]).unwrap_or_default(), get(&["last name", "lastname", "surname", "family name", "nom"]).unwrap_or_default());
            let Some(name) = get(&["name", "full name", "fn", "nom complet"]).or_else(|| Some(format!("{first} {last}").trim().to_string()).filter(|n| !n.is_empty())) else { continue };
            o += &format!("BEGIN:VCARD\r\nVERSION:3.0\r\nN:{};{};;;\r\nFN:{}\r\n", e(&last), e(&first), e(&name));
            for (k, v) in m {
                let v = match v { Value::String(s) if !s.trim().is_empty() => s.clone(), Value::Number(n) => n.to_string(), _ => continue };
                let k = k.to_lowercase();
                let kind = if k.contains("work") || k.contains("pro") { ";TYPE=WORK" } else if k.contains("home") { ";TYPE=HOME" } else if k.contains("mobile") || k.contains("cell") { ";TYPE=CELL" } else { "" };
                let field = if k.starts_with("phone") || k.starts_with("tel") || k.starts_with("tél") || k.starts_with("mobile") { "TEL" } else if k.starts_with("e-mail") || k.starts_with("email") || k.starts_with("mail") { "EMAIL" } else if k.starts_with("address") || k.starts_with("adresse") { o += &format!("ADR{kind}:;;{};;;;\r\n", e(&v)); continue } else if matches!(k.as_str(), "company" | "organisation" | "organization" | "org" | "entreprise") { "ORG" } else if matches!(k.as_str(), "job" | "title" | "poste") { "TITLE" } else if k.starts_with("birthday") { "BDAY" } else if matches!(k.as_str(), "website" | "url" | "site") { "URL" } else if k.starts_with("note") { "NOTE" } else { continue };
                v.split(", ").take(if matches!(field, "TEL" | "EMAIL") { 9 } else { 1 }).for_each(|p| o += &format!("{field}{}:{}\r\n", if matches!(field, "TEL" | "EMAIL") { kind } else { "" }, e(if matches!(field, "TEL" | "EMAIL") { p } else { &v })));
            }
            o += "END:VCARD\r\n";
        } else {
            let Some(start) = get(&["start", "date", "begin", "dtstart", "début", "debut", "start date"]) else { continue };
            let stamp = |t: &str| { let d: String = t.chars().filter(char::is_ascii_digit).collect(); match d.len() { 8 => format!(";VALUE=DATE:{d}"), 12 => format!(":{}T{}00", &d[..8], &d[8..]), 14 => format!(":{}T{}", &d[..8], &d[8..]), _ => String::new() } };
            let s = stamp(&start);
            if s.is_empty() { continue; }
            let title = get(&["title", "summary", "name", "subject", "titre", "nom"]).unwrap_or_else(|| "Event".into());
            o += &format!("BEGIN:VEVENT\r\nUID:{}\r\nDTSTAMP:{}\r\nDTSTART{s}\r\n", get(&["id", "uid"]).unwrap_or_else(|| format!("gyre-{n}-{}", crate::net::hash(format!("{title}{start}").as_bytes()).get(..16).unwrap_or_default())), crate::ebook::date().replace(['-', ':'], ""));
            if let Some(x) = get(&["end", "dtend", "fin", "end date"]).map(|t| stamp(&t)).filter(|t| !t.is_empty()) { o += &format!("DTEND{x}\r\n"); }
            o += &format!("SUMMARY:{}\r\n", e(&title));
            for (k, names) in [("LOCATION", &["place", "location", "lieu"][..]), ("DESCRIPTION", &["text", "description", "note", "notes"])] { if let Some(t) = get(names) { o += &format!("{k}:{}\r\n", e(&t)); } }
            if let Some(t) = get(&["repeats", "rrule"]) { o += &format!("RRULE:{t}\r\n"); }
            o += "END:VEVENT\r\n";
        }
        n += 1;
    }
    if n == 0 { bail!("{}", if target == "vcf" { "The table needs a column called Name" } else { "The table needs a column called Start with dates" }); }
    if target == "ics" { o += "END:VCALENDAR\r\n"; }
    Ok(o)
}

pub fn convert(src: &Path, target: &str, how: &Step, to: &To, cx: Cx) -> Result<Vec<PathBuf>> {
    match target {
        "json" | "yaml" | "toml" | "xml" | "jsonl" => {
            let v = read(src)?;
            let p = to.file(target);
            std::fs::write(&p, write(&v, target)?)?;
            Ok(vec![p])
        }
        "vcf" | "ics" => {
            let s = sheet::read(src, "", cx)?;
            let p = to.file(target);
            std::fs::write(&p, to_cards(&sheet::value(&s[..1.min(s.len())]), target)?)?;
            Ok(vec![p])
        }
        t => sheet::write(&sheet::read(src, "", cx)?, t, how, to),
    }
}

/// `pretty`, `minify`, `sort` (names in order) and `check`.
pub fn step(src: &Path, st: &Step, to: &To) -> Result<Option<Vec<PathBuf>>> {
    let ext = ext_of(src);
    let t = crate::text::read(src)?;
    let own = match ext.as_str() { "yml" => "yaml", "ndjson" => "jsonl", "geojson" | "topojson" => "json", e => e }.to_string();
    let out = match (st.verb.as_str(), own.as_str()) {
        ("pretty", "xml" | "plist") => crate::minify::xml_pretty(&t),
        ("minify", "xml" | "plist") => crate::minify::xml_small(&t),
        ("minify", "json") => parse(&t, "json")?.to_string(),
        ("pretty", "json" | "yaml" | "toml" | "jsonl") => write(&parse(&t, &ext)?, &own)?,
        ("sort", _) => write(&sorted(parse(&t, &ext)?), &own)?,
        ("check", _) => { parse(&t, &ext)?; return Ok(Some(Vec::new())) }
        _ => return Ok(None),
    };
    let p = to.file(&ext);
    std::fs::write(&p, out)?;
    Ok(Some(vec![p]))
}

fn sorted(v: Value) -> Value {
    match v {
        Value::Object(m) => { let mut l: Vec<_> = m.into_iter().map(|(k, v)| (k, sorted(v))).collect(); l.sort_by_key(|a| a.0.to_lowercase()); Value::Object(l.into_iter().collect()) }
        Value::Array(a) => Value::Array(a.into_iter().map(sorted).collect()),
        v => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_goes_round() {
        let v = json("{\n // a note\n \"a\": [1, 2.5, \"x\"], /* more */ \"b\": {\"c\": true, \"d\": \"é & <\"},}").unwrap();
        for t in ["json", "yaml", "toml"] { assert_eq!(parse(&write(&v, t).unwrap(), t).unwrap(), v, "{t}"); }
        let x = write(&v, "xml").unwrap();
        assert_eq!(parse(&x, "xml").unwrap()["root"]["b"]["d"], "é & <", "{x}");
        assert!(json("{\"a\": }").unwrap_err().to_string().contains("line 1"));
        assert_eq!(parse("[a]\nx = \"1\"\n; no\n", "ini").unwrap()["a"]["x"], "1");
    }

    #[test]
    fn contacts_and_events() {
        let v = parse("BEGIN:VCARD\nVERSION:3.0\nN:Doe;Ann;;;\nFN:Ann Doe\nTEL;TYPE=CELL:+33 6\nEMAIL;TYPE=WORK:a@example.com\nEND:VCARD\n", "vcf").unwrap();
        assert_eq!((v[0]["Name"].as_str(), v[0]["Phone mobile"].as_str(), v[0]["E-mail work"].as_str()), (Some("Ann Doe"), Some("+33 6"), Some("a@example.com")));
        assert_eq!(parse(&to_cards(&v, "vcf").unwrap(), "vcf").unwrap(), v);
        let v = parse("BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:1\nSUMMARY:Long\n  name\nDTSTART:20270101T093000Z\nBEGIN:VALARM\nDESCRIPTION:no\nEND:VALARM\nEND:VEVENT\nEND:VCALENDAR\n", "ics").unwrap();
        assert_eq!((v[0]["Title"].as_str(), v[0]["Start"].as_str(), v[0].get("Text")), (Some("Long name"), Some("2027-01-01 09:30"), None));
        assert_eq!(parse(&to_cards(&v, "ics").unwrap(), "ics").unwrap(), v);
    }
}
