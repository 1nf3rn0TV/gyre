//! Spreadsheets and tables: Excel, LibreOffice, CSV, and what other files give when read as tables.

use crate::doc::{self, Block, Doc, Run};
use crate::kind::ext_of;
use crate::recipe::Step;
use crate::xml::{esc, El};
use crate::{prefs, print, Cx, To};
use anyhow::{anyhow, bail, Result};
use calamine::{Data, Reader};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Cell {
    #[default]
    Empty,
    Text(String),
    Num(f64),
    Bool(bool),
    /// Days since the end of 1899, as Excel counts, and whether it has a time.
    Date(f64),
}

impl Cell {
    /// Words from a text file, which may stand for a number.
    pub fn guess(t: &str, comma: bool) -> Cell {
        let s = t.trim();
        if s.is_empty() {
            return Cell::Empty;
        }
        if !prefs::on("table.numbers") {
            return Cell::Text(t.into());
        }
        match s {
            "true" | "TRUE" => return Cell::Bool(true),
            "false" | "FALSE" => return Cell::Bool(false),
            _ => {}
        }
        // phone numbers, postcodes and long ids are not for counting
        let digits = s.trim_start_matches('-');
        let id = digits.len() > 1 && digits.starts_with('0') && !digits[1..].starts_with(['.', ',']);
        let plain = s.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'-' | b'.' | b',' | b'e' | b'E')) && s.bytes().any(|b| b.is_ascii_digit()) && !s.starts_with(['e', 'E']);
        if plain && !id && digits.bytes().filter(u8::is_ascii_digit).count() < 16 {
            let n = if comma { s.replace(',', ".") } else { s.into() };
            if let Ok(n) = n.parse::<f64>() {
                return Cell::Num(n);
            }
        }
        Cell::Text(t.into())
    }
    pub fn text(&self) -> String {
        match self {
            Cell::Empty => String::new(),
            Cell::Text(t) => t.clone(),
            Cell::Num(n) => number(*n),
            Cell::Bool(b) => b.to_string(),
            Cell::Date(d) => date(*d),
        }
    }
    fn value(&self) -> Value {
        match self {
            Cell::Empty => Value::Null,
            Cell::Num(n) if n.fract() == 0.0 && n.abs() < 9e15 => Value::from(*n as i64),
            Cell::Num(n) => serde_json::Number::from_f64(*n).map_or(Value::Null, Value::Number),
            Cell::Bool(b) => Value::Bool(*b),
            c => Value::String(c.text()),
        }
    }
}

fn number(n: f64) -> String {
    // 0.1 + 0.2 should not show its last digits
    let r: f64 = format!("{n:.14e}").parse().unwrap_or(n);
    format!("{r}")
}

fn date(d: f64) -> String {
    let secs = (d * 86400.0).round() as i64;
    let (day, s) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let clock = if s % 60 == 0 { format!("{:02}:{:02}", s / 3600, s / 60 % 60) } else { format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) };
    if day == 0 {
        return clock;
    }
    let (y, m, dd) = crate::exif::date(day - 25569);
    if s == 0 { format!("{y:04}-{m:02}-{dd:02}") } else { format!("{y:04}-{m:02}-{dd:02} {clock}") }
}

pub type Rows = Vec<Vec<Cell>>;

#[derive(Debug, Clone, Default)]
pub struct Sheet {
    pub name: String,
    pub rows: Rows,
}

pub fn from_text(tables: Vec<(String, Vec<Vec<String>>)>) -> Vec<Sheet> {
    tables.into_iter().map(|(name, r)| Sheet { name, rows: r.into_iter().map(|r| r.iter().map(|c| Cell::guess(c, false)).collect()).collect() }).collect()
}

/// The sign between columns that splits the first lines most evenly.
pub fn separator(t: &str) -> u8 {
    let lines: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).take(20).collect();
    let score = |s: u8| {
        let n: Vec<usize> = lines.iter().map(|l| { let mut q = false; l.bytes().filter(|b| { if *b == b'"' { q = !q; } *b == s && !q }).count() }).collect();
        let first = n.first().copied().unwrap_or(0);
        (n.iter().filter(|c| **c == first && first > 0).count(), first)
    };
    [b',', b';', b'\t', b'|'].into_iter().rev().max_by_key(|s| score(*s)).filter(|s| score(*s).1 > 0).unwrap_or(b',')
}

pub fn csv(t: &str, sep: u8) -> Rows {
    let mut r = csv::ReaderBuilder::new().delimiter(sep).has_headers(false).flexible(true).from_reader(t.trim_start_matches('\u{feff}').as_bytes());
    r.records().flatten().map(|r| r.iter().map(|c| Cell::guess(c, sep == b';')).collect()).collect()
}

/// A folder of rare formats aside, everything that has rows and columns in it.
pub fn read(p: &Path, password: &str, cx: Cx) -> Result<Vec<Sheet>> {
    let ext = ext_of(p);
    let one = |rows| Ok(vec![Sheet { name: crate::stem(p), rows }]);
    match ext.as_str() {
        "csv" | "txt" => { let t = crate::text::read(p)?; one(csv(&t, separator(&t))) }
        "tsv" | "tab" => one(csv(&crate::text::read(p)?, b'\t')),
        "pdf" => {
            let t = crate::layout::tables(p, password)?;
            if t.is_empty() { bail!("There are no tables in this PDF"); }
            Ok(from_text(t))
        }
        "numbers" => bail!("Apple locks Numbers files to its own app. Export it as Excel or CSV from Numbers or icloud.com"),
        "json" | "jsonl" | "ndjson" | "yaml" | "yml" | "toml" | "xml" | "vcf" | "ics" | "plist" | "ini" => Ok(tables(&crate::data::read(p)?, &crate::stem(p))),
        _ if crate::kind::kind_of_ext(&ext) == crate::kind::Kind::Doc => {
            let d = doc::read(p, password, cx)?;
            let mut out: Vec<Sheet> = Vec::new();
            let mut head = String::new();
            for b in &d.blocks {
                match b {
                    Block::Head(_, r) => head = doc::words(r),
                    Block::Table(t) => out.push(Sheet { name: if head.is_empty() { format!("Table {}", out.len() + 1) } else { std::mem::take(&mut head) }, rows: t.iter().map(|r| r.iter().map(|c| Cell::guess(&doc::words(c), false)).collect()).collect() }),
                    _ => {}
                }
            }
            if out.is_empty() { bail!("There are no tables in this document"); }
            Ok(out)
        }
        _ => workbook(p),
    }
}

fn workbook(p: &Path) -> Result<Vec<Sheet>> {
    let mut w = calamine::open_workbook_auto(p).map_err(|e| {
        let e = e.to_string();
        if e.contains("password") { anyhow!("This file is locked with a password. Open it in Excel and save it without one first") } else { anyhow!("This spreadsheet can not be read: {e}") }
    })?;
    let mut out = Vec::new();
    for name in w.sheet_names() {
        let Ok(r) = w.worksheet_range(&name) else { continue };
        let start = r.start().unwrap_or((0, 0));
        let mut rows: Rows = vec![Vec::new(); if r.is_empty() { 0 } else { start.0.min(200) as usize }];
        for l in r.rows() {
            let mut row: Vec<Cell> = vec![Cell::Empty; start.1.min(200) as usize];
            row.extend(l.iter().map(|c| match c {
                Data::Int(n) => Cell::Num(*n as f64),
                Data::Float(n) => Cell::Num(*n),
                Data::String(t) => Cell::Text(t.clone()),
                Data::Bool(b) => Cell::Bool(*b),
                Data::DateTime(d) => Cell::Date(d.as_f64()),
                Data::DateTimeIso(t) | Data::DurationIso(t) => Cell::Text(t.replace('T', " ").trim_end_matches(" 00:00:00").into()),
                Data::Error(e) => Cell::Text(e.to_string()),
                Data::Empty => Cell::Empty,
            }));
            rows.push(row);
        }
        out.push(Sheet { name, rows });
    }
    if out.iter().any(|s| !s.rows.is_empty()) {
        out.retain(|s| !s.rows.is_empty());
    }
    Ok(out)
}

// ---------- tables and nested data ----------

/// Nested data as tables: every list of things becomes a sheet.
pub fn tables(v: &Value, name: &str) -> Vec<Sheet> {
    fn flat(v: &Value, at: &str, out: &mut Vec<(String, Cell)>) {
        match v {
            Value::Object(m) if !m.is_empty() => m.iter().for_each(|(k, v)| flat(v, &if at.is_empty() { k.clone() } else { format!("{at}.{k}") }, out)),
            Value::Array(a) if a.iter().all(|v| !v.is_object() && !v.is_array()) => out.push((at.into(), Cell::Text(a.iter().map(plain).collect::<Vec<_>>().join(", ")))),
            Value::Null => out.push((at.into(), Cell::Empty)),
            Value::Bool(b) => out.push((at.into(), Cell::Bool(*b))),
            Value::Number(n) => out.push((at.into(), n.as_f64().filter(|f| f.abs() < 9e15).map_or_else(|| Cell::Text(n.to_string()), Cell::Num))),
            Value::String(s) => out.push((at.into(), Cell::Text(s.clone()))),
            v => out.push((at.into(), Cell::Text(v.to_string()))),
        }
    }
    fn plain(v: &Value) -> String {
        match v { Value::String(s) => s.clone(), Value::Null => String::new(), v => v.to_string() }
    }
    fn list(a: &[Value], name: &str) -> Sheet {
        // rows that are lists already
        if a.iter().all(Value::is_array) {
            return Sheet { name: name.into(), rows: a.iter().map(|r| r.as_array().into_iter().flatten().map(|v| { let mut o = Vec::new(); flat(v, "", &mut o); o.pop().map(|c| c.1).unwrap_or_default() }).collect()).collect() };
        }
        let mut cols: Vec<String> = Vec::new();
        let mut seen = std::collections::HashMap::new();
        let rows: Vec<Vec<(String, Cell)>> = a.iter().map(|v| { let mut o = Vec::new(); flat(v, if v.is_object() { "" } else { "value" }, &mut o); o }).collect();
        for (k, _) in rows.iter().flatten() {
            if !seen.contains_key(k) { seen.insert(k.clone(), cols.len()); cols.push(k.clone()); }
        }
        let mut out: Rows = vec![cols.iter().map(|c| Cell::Text(c.clone())).collect()];
        for r in rows {
            let mut row = vec![Cell::Empty; cols.len()];
            r.into_iter().for_each(|(k, c)| row[seen[&k]] = c);
            out.push(row);
        }
        Sheet { name: name.into(), rows: out }
    }
    match v {
        Value::Array(a) => vec![list(a, name)],
        Value::Object(m) => {
            // one root element around everything
            if m.len() == 1 {
                if let Some((k, v @ Value::Object(_))) = m.iter().next() { return tables(v, k); }
            }
            let mut out = Vec::new();
            let mut rest = Vec::new();
            for (k, v) in m {
                match v {
                    Value::Array(a) if a.iter().any(|v| v.is_object() || v.is_array()) => out.push(list(a, k)),
                    v => flat(v, k, &mut rest),
                }
            }
            if !rest.is_empty() {
                let rows = std::iter::once(vec![Cell::Text("Name".into()), Cell::Text("Value".into())]).chain(rest.into_iter().map(|(k, c)| vec![Cell::Text(k), c])).collect();
                out.insert(0, Sheet { name: if out.is_empty() { name.into() } else { "Facts".into() }, rows });
            }
            out
        }
        v => vec![list(std::slice::from_ref(v), name)],
    }
}

/// Rows as a list of things, named by the first row.
fn things(rows: &Rows) -> Value {
    let Some(head) = rows.first() else { return Value::Array(Vec::new()) };
    let mut names: Vec<String> = Vec::new();
    let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
    for i in 0..wide {
        let n = head.get(i).map(|c| c.text().trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("column {}", i + 1));
        let k = names.iter().filter(|m| **m == n || m.starts_with(&format!("{n} ("))).count();
        names.push(if k == 0 { n } else { format!("{n} ({})", k + 1) });
    }
    Value::Array(rows[1..].iter().filter(|r| r.iter().any(|c| *c != Cell::Empty)).map(|r| Value::Object(names.iter().enumerate().map(|(i, n)| (n.clone(), r.get(i).map(Cell::value).unwrap_or(Value::Null))).collect::<Map<_, _>>())).collect())
}

pub fn value(s: &[Sheet]) -> Value {
    match s {
        [one] => things(&one.rows),
        all => Value::Object(all.iter().map(|s| (s.name.clone(), things(&s.rows))).collect()),
    }
}

// ---------- writing ----------

fn to_csv(rows: &Rows, sep: u8) -> Result<String> {
    let mut w = csv::WriterBuilder::new().delimiter(sep).flexible(true).terminator(csv::Terminator::CRLF).from_writer(Vec::new());
    for r in rows {
        let r: Vec<String> = r.iter().map(|c| match c { Cell::Num(n) if sep == b';' => number(*n).replace('.', ","), c => c.text() }).collect();
        if r.is_empty() { w.write_record([""])?; } else { w.write_record(&r)?; }
    }
    Ok(String::from_utf8(w.into_inner().map_err(|e| anyhow!("{e}"))?)?)
}

/// What Excel on this computer expects between columns.
fn excel_separator() -> u8 {
    use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SLIST};
    let mut b = [0u16; 8];
    let n = unsafe { GetLocaleInfoEx(None, LOCALE_SLIST, Some(&mut b)) };
    if n > 1 && b[0] < 128 { b[0] as u8 } else { b',' }
}

fn sheet_name(n: &str, used: &mut Vec<String>) -> String {
    let base: String = n.chars().map(|c| if "[]:*?/\\".contains(c) { ' ' } else { c }).take(28).collect();
    let base = base.trim().trim_matches('\'').to_string();
    let base = if base.is_empty() { "Sheet".into() } else { base };
    let mut n = base.clone();
    let mut i = 2;
    while used.iter().any(|u| u.eq_ignore_ascii_case(&n)) { n = format!("{base} {i}"); i += 1; }
    used.push(n.clone());
    n
}

/// Whether the first row names the columns.
fn has_head(r: &Rows) -> bool {
    r.len() > 1 && r[0].iter().all(|c| matches!(c, Cell::Text(_) | Cell::Empty)) && r[0].iter().any(|c| matches!(c, Cell::Text(_)))
}

pub fn xlsx(s: &[Sheet], dst: &Path) -> Result<()> {
    use rust_xlsxwriter::{Format, Workbook};
    let mut w = Workbook::new();
    let head = Format::new().set_bold().set_background_color("F1F0F5");
    let (day, time, clock) = (Format::new().set_num_format("yyyy-mm-dd"), Format::new().set_num_format("yyyy-mm-dd hh:mm"), Format::new().set_num_format("hh:mm"));
    let mut used = Vec::new();
    for s in s {
        if s.rows.len() > 1_048_576 { bail!("Excel has room for 1 048 576 rows, and this has {}", s.rows.len()); }
        let sheet = w.add_worksheet().set_name(sheet_name(&s.name, &mut used))?;
        let top = has_head(&s.rows);
        for (y, r) in s.rows.iter().enumerate() {
            for (x, c) in r.iter().enumerate().take(16_384) {
                let (y, x) = (y as u32, x as u16);
                match c {
                    Cell::Text(t) if y == 0 && top => { sheet.write_with_format(y, x, t.as_str(), &head)?; }
                    // Excel holds no more than this in one cell
                    Cell::Text(t) => { sheet.write(y, x, t.chars().take(32_767).collect::<String>())?; }
                    Cell::Num(n) => { sheet.write(y, x, *n)?; }
                    Cell::Bool(b) => { sheet.write(y, x, *b)?; }
                    Cell::Date(d) => { sheet.write_with_format(y, x, *d, if d.fract() == 0.0 { &day } else if *d < 1.0 { &clock } else { &time })?; }
                    Cell::Empty => {}
                }
            }
        }
        if top { sheet.set_freeze_panes(1, 0)?; }
        sheet.set_autofit_max_width(420).autofit();
        // the measuring does not know how wide a date is once it is written out
        for x in 0..s.rows.iter().map(Vec::len).max().unwrap_or(0).min(16_384) {
            let longest = s.rows.iter().filter_map(|r| match r.get(x) { Some(Cell::Date(d)) => Some(if d.fract() == 0.0 { 11.5 } else if *d < 1.0 { 7.0 } else { 17.0 }), _ => None }).fold(0.0, f64::max);
            let words = s.rows.iter().filter_map(|r| r.get(x)).filter(|c| !matches!(c, Cell::Date(_))).map(|c| c.text().lines().map(|l| l.chars().count()).max().unwrap_or(0)).max().unwrap_or(0) as f64 + 1.0;
            if longest > words { sheet.set_column_width(x as u16, longest)?; }
        }
    }
    w.save(dst)?;
    Ok(())
}

fn ods(s: &[Sheet]) -> Result<Vec<u8>> {
    let mut used = Vec::new();
    let mut body = String::new();
    for s in s {
        let cols = s.rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        body += &format!("<table:table table:name=\"{}\"><table:table-column table:number-columns-repeated=\"{cols}\"/>", esc(&sheet_name(&s.name, &mut used)));
        let top = has_head(&s.rows);
        for (y, r) in s.rows.iter().enumerate() {
            body += "<table:table-row>";
            for c in r {
                let t = esc(&c.text()).replace('\n', "</text:p><text:p>");
                let kind = match c {
                    Cell::Empty => { body += "<table:table-cell/>"; continue }
                    Cell::Num(n) => format!("float\" office:value=\"{n}"),
                    Cell::Bool(b) => format!("boolean\" office:boolean-value=\"{b}"),
                    Cell::Date(d) if *d >= 1.0 => format!("date\" office:date-value=\"{}", date(*d).replace(' ', "T")),
                    _ => "string".into(),
                };
                body += &format!("<table:table-cell{} office:value-type=\"{kind}\"><text:p>{t}</text:p></table:table-cell>", if y == 0 && top { " table:style-name=\"H\"" } else { "" });
            }
            if r.is_empty() { body += "<table:table-cell/>"; }
            body += "</table:table-row>";
        }
        body += "</table:table>";
    }
    let kind = "application/vnd.oasis.opendocument.spreadsheet";
    let h = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
    let content = format!("{h}<office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" office:version=\"1.3\"><office:automatic-styles><style:style style:name=\"H\" style:family=\"table-cell\"><style:table-cell-properties fo:background-color=\"#f1f0f5\"/><style:text-properties fo:font-weight=\"bold\"/></style:style></office:automatic-styles><office:body><office:spreadsheet>{body}</office:spreadsheet></office:body></office:document-content>");
    let man = format!("{h}<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\"><manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.3\" manifest:media-type=\"{kind}\"/><manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/></manifest:manifest>");
    crate::office::pack(&[("mimetype".into(), kind.into()), ("content.xml".into(), content.into_bytes()), ("META-INF/manifest.xml".into(), man.into_bytes())])
}

/// Which way the paper lies. `wide` is what suits the table.
pub fn sideways(wide: bool) -> bool {
    match prefs::get("table.page").as_str() { "up" => false, "side" => true, _ => wide }
}

/// Tables that are wider than `most` columns, cut into several. The first column names the rows, so it comes along.
fn apart(s: &[Sheet], most: usize) -> Vec<Sheet> {
    s.iter().flat_map(|t| {
        let wide = t.rows.iter().map(Vec::len).max().unwrap_or(0);
        if wide <= most { return vec![t.clone()]; }
        let rest: Vec<usize> = (1..wide).collect();
        let parts = rest.chunks(most - 1);
        let n = parts.len();
        parts.enumerate().map(|(i, c)| Sheet { name: format!("{} ({}/{n})", t.name, i + 1), rows: t.rows.iter().map(|r| std::iter::once(0).chain(c.iter().copied()).map(|x| r.get(x).cloned().unwrap_or(Cell::Empty)).collect()).collect() }).collect()
    }).collect()
}

pub fn page(s: &[Sheet], title: &str) -> Doc {
    let mut d = Doc { title: title.into(), ..Default::default() };
    for t in s {
        if s.len() > 1 { d.blocks.push(Block::Head(2, vec![Run::plain(&*t.name)])); }
        let wide = t.rows.iter().map(|r| r.iter().rposition(|c| *c != Cell::Empty).map_or(0, |p| p + 1)).max().unwrap_or(0);
        d.blocks.push(Block::Table(t.rows.iter().filter(|r| r.iter().any(|c| *c != Cell::Empty)).map(|r| (0..wide).map(|i| vec![Run::plain(r.get(i).map(Cell::text).unwrap_or_default())]).collect()).collect()));
    }
    d
}

/// Write sheets in another format. `how` holds the choices of the slice.
pub fn write(s: &[Sheet], target: &str, how: &Step, to: &To) -> Result<Vec<PathBuf>> {
    let p = to.file(target);
    match target {
        "xlsx" => xlsx(s, &p)?,
        "ods" => std::fs::write(&p, ods(s)?)?,
        "csv" | "tsv" => {
            let sep = if target == "tsv" { b'\t' } else if how.has("excel") { excel_separator() } else if how.has("semicolon") { b';' } else { b',' };
            // one file has room for one table
            let mark = if how.has("excel") { "\u{feff}" } else { "" };
            if let [one] = s {
                std::fs::write(&p, format!("{mark}{}", to_csv(&one.rows, sep)?))?;
            } else {
                let dir = to.folder("sheets")?;
                for t in s { std::fs::write(crate::free_name(&dir, &crate::mail::clean(&t.name), target), format!("{mark}{}", to_csv(&t.rows, sep)?))?; }
                return Ok(vec![dir]);
            }
        }
        "pdf" => {
            let side = sideways(s.iter().flat_map(|s| &s.rows).map(Vec::len).max().unwrap_or(1) > 6);
            // letters keep their size when the columns go on to a next page
            let parts = if prefs::on("table.fit") { vec![] } else { apart(s, if side { 9 } else { 6 }) };
            let s = if parts.is_empty() { s } else { &parts[..] };
            let d = page(s, &to.stem);
            let wide = s.iter().flat_map(|s| &s.rows).map(Vec::len).max().unwrap_or(1);
            let h = doc::to_html(&d, &to.stem).replace("</head>", &format!("<style>@page{{size:A4{};margin:12mm}}body{{max-width:none;padding:0;font-size:{}px}}table{{width:100%}}tr{{break-inside:avoid}}table~h2{{break-before:{}}}</style></head>", if side { " landscape" } else { "" }, if prefs::on("table.fit") { (15 - wide.min(18) / 3).max(8) } else { 13 }, if parts.is_empty() { "auto" } else { "page" }));
            print::html(&h, &p)?;
        }
        "html" => std::fs::write(&p, doc::to_html(&page(s, &to.stem), &to.stem))?,
        "md" => std::fs::write(&p, doc::to_md(&page(s, ""), None)?)?,
        "txt" => std::fs::write(&p, s.iter().map(|t| to_csv(&t.rows, b'\t')).collect::<Result<Vec<_>>>()?.join("\r\n"))?,
        "json" | "yaml" | "toml" | "xml" | "jsonl" => std::fs::write(&p, crate::data::write(&value(s), target)?)?,
        t => bail!("A table can not become {t}"),
    }
    Ok(vec![p])
}

pub fn convert(src: &Path, target: &str, how: &Step, to: &To, password: &str, cx: Cx) -> Result<Vec<PathBuf>> {
    let ext = ext_of(src);
    if print::office_can(&ext, target) {
        let p = to.file(target);
        if print::office(src, &p, target).is_ok() {
            return Ok(vec![p]);
        }
    }
    let mut s = read(src, password, cx)?;
    if target == "docx" || target == "pptx" || target == "odt" {
        return Ok(vec![doc::write(&page(&s, &to.stem), target, to)?]);
    }
    if how.has("first") { s.truncate(1); }
    write(&s, target, how, to)
}

/// Things to do with a table that stays a table.
pub fn step(src: &Path, st: &Step, to: &To, password: &str, cx: Cx) -> Result<Option<Vec<PathBuf>>> {
    let ext = ext_of(src);
    let own = match ext.as_str() { "csv" | "tsv" | "ods" => ext.as_str(), "tab" => "tsv", _ => "xlsx" };
    let mut s = read(src, password, cx)?;
    match st.verb.as_str() {
        // each sheet in a file of its own
        "split" => {
            let dir = to.folder("sheets")?;
            for t in &s {
                write(std::slice::from_ref(t), own, st, &To { dir: dir.clone(), stem: crate::mail::clean(&t.name), word: String::new(), draft: false })?;
            }
            return Ok(Some(vec![dir]));
        }
        "tidy" => for t in &mut s { tidy(&mut t.rows) },
        "sort" => {
            let k = st.arg(0).parse::<usize>().unwrap_or(1).max(1) - 1;
            for t in &mut s {
                let from = has_head(&t.rows) as usize;
                let rank = |c: Option<&Cell>| match c { Some(Cell::Num(n) | Cell::Date(n)) => (0, *n, String::new()), Some(Cell::Text(t)) => (1, 0.0, t.to_lowercase()), Some(Cell::Bool(b)) => (2, *b as u8 as f64, String::new()), _ => (3, 0.0, String::new()) };
                t.rows[from..].sort_by(|a, b| { let (a, b) = (rank(a.get(k)), rank(b.get(k))); a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)) });
                if st.has("down") { t.rows[from..].reverse(); }
            }
        }
        // rows become columns
        "turn" => for t in &mut s {
            let wide = t.rows.iter().map(Vec::len).max().unwrap_or(0);
            t.rows = (0..wide).map(|x| t.rows.iter().map(|r| r.get(x).cloned().unwrap_or_default()).collect()).collect();
        },
        _ => return Ok(None),
    }
    write(&s, own, st, to).map(Some)
}

/// Take out empty rows and columns, spaces around words, and rows that come twice.
fn tidy(rows: &mut Rows) {
    for c in rows.iter_mut().flatten() {
        if let Cell::Text(t) = c {
            let n = t.split_whitespace().collect::<Vec<_>>().join(" ");
            *c = if n.is_empty() { Cell::Empty } else { Cell::Text(n) };
        }
    }
    rows.retain(|r| r.iter().any(|c| *c != Cell::Empty));
    let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
    let keep: Vec<bool> = (0..wide).map(|x| rows.iter().any(|r| r.get(x).is_some_and(|c| *c != Cell::Empty))).collect();
    for r in rows.iter_mut() {
        let mut i = 0;
        r.retain(|_| { i += 1; keep[i - 1] });
    }
    let mut seen = std::collections::HashSet::new();
    rows.retain(|r| seen.insert(r.iter().map(Cell::text).collect::<Vec<_>>().join("\u{1f}")));
}

/// Several files in one: as sheets of a workbook, or one table under the other when the columns are the same.
pub fn join(files: &[PathBuf], dst: &To, cx: Cx) -> Result<PathBuf> {
    let mut all: Vec<Sheet> = Vec::new();
    for f in files {
        cx.go_on()?;
        let s = read(f, "", cx)?;
        let many = s.len() > 1;
        all.extend(s.into_iter().map(|s| Sheet { name: if many { format!("{} {}", crate::stem(f), s.name) } else { crate::stem(f) }, rows: s.rows }));
    }
    let same = all.len() > 1 && all.iter().all(|s| has_head(&s.rows) && s.rows[0] == all[0].rows[0]);
    let text = files.iter().all(|f| matches!(ext_of(f).as_str(), "csv" | "tsv" | "tab"));
    if same {
        let mut one = all.remove(0);
        for s in all { one.rows.extend(s.rows.into_iter().skip(1)); }
        let p = write(&[one], if text { "csv" } else { "xlsx" }, &Step::default(), dst)?;
        return p.into_iter().next().ok_or_else(|| anyhow!("nothing"));
    }
    let p = dst.file("xlsx");
    xlsx(&all, &p)?;
    Ok(p)
}

/// Rows, columns and sheets, for the window with the facts.
pub fn facts(src: &Path, cx: Cx) -> Result<Vec<(String, String)>> {
    let s = read(src, "", cx)?;
    let mut v = vec![("Sheets".to_string(), s.len().to_string())];
    for t in s.iter().take(12) {
        v.push((t.name.clone(), format!("{} rows, {} columns", t.rows.len(), t.rows.iter().map(Vec::len).max().unwrap_or(0))));
    }
    Ok(v)
}

/// The rows of an XML table, for others that read them.
pub fn xml_rows(t: &El) -> Vec<Vec<String>> {
    t.all("row").iter().map(|r| r.els().map(|c| c.text()).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_tables_go_on() {
        let t = Sheet { name: "T".into(), rows: (0..3).map(|y| (0..14).map(|x| Cell::Num((y * 100 + x) as f64)).collect()).collect() };
        let p = apart(&[t.clone()], 6);
        assert_eq!(p.iter().map(|p| (p.name.as_str(), p.rows[1].iter().map(Cell::text).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>(), [("T (1/3)", "100 101 102 103 104 105".into()), ("T (2/3)", "100 106 107 108 109 110".into()), ("T (3/3)", "100 111 112 113".to_string())]);
        assert_eq!(apart(&[t], 14).len(), 1);
    }

    #[test]
    fn numbers_are_told_from_ids() {
        for (t, want) in [("42", Cell::Num(42.0)), ("-3.5", Cell::Num(-3.5)), ("007", Cell::Text("007".into())), ("0.5", Cell::Num(0.5)), ("+33612345678", Cell::Text("+33612345678".into())), ("12345678901234567", Cell::Text("12345678901234567".into())), ("1-2", Cell::Text("1-2".into())), ("", Cell::Empty), ("e5", Cell::Text("e5".into()))] {
            assert_eq!(Cell::guess(t, false), want, "{t}");
        }
        assert_eq!(Cell::guess("3,5", true), Cell::Num(3.5));
        assert_eq!(separator("a;b;c\n1,5;2;3"), b';');
        assert_eq!(separator("one column"), b',');
        assert_eq!((date(46388.0), date(46388.75), date(0.5)), ("2027-01-01".into(), "2027-01-01 18:00".into(), "12:00".into()));
    }

    #[test]
    fn tables_go_round() {
        let t = crate::Temp::new().unwrap();
        let src = t.0.join("a.csv");
        std::fs::write(&src, "Name,Price,When\r\nÄrmel,3.5,2027-01-01\r\n\"a \"\"b\"\", c\",007,\r\n").unwrap();
        let cx = crate::tests::cx();
        let want = value(&read(&src, "", cx).unwrap());
        for ext in ["xlsx", "ods", "tsv", "json", "yaml", "xml"] {
            let p = convert(&src, ext, &Step::default(), &To::new(&t.0, &src, ""), "", cx).unwrap().remove(0);
            let back = value(&read(&p, "", cx).unwrap_or_else(|e| panic!("{ext}: {e:#}")));
            if ext == "xml" { continue; }
            assert_eq!(back, want, "{ext}");
        }
        let j = join(&[src.clone(), src.clone()], &To::new(&t.0, &src, "joined"), cx).unwrap();
        assert_eq!(read(&j, "", cx).unwrap()[0].rows.len(), 5);
        let s = Step { verb: "tidy".into(), args: vec![] };
        let p = step(&j, &s, &To::new(&t.0, &src, "tidy"), "", cx).unwrap().unwrap().remove(0);
        assert_eq!(read(&p, "", cx).unwrap()[0].rows.len(), 3);
    }

    #[test]
    fn nested_things_become_tables() {
        let v: Value = serde_json::from_str(r#"{"shop":{"name":"X","items":[{"id":1,"size":{"w":2}},{"id":2,"tags":["a","b"]}]}}"#).unwrap();
        let s = tables(&v, "a");
        assert_eq!(s.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Facts", "items"]);
        assert_eq!(s[1].rows[0].iter().map(Cell::text).collect::<Vec<_>>(), ["id", "size.w", "tags"]);
        assert_eq!(s[1].rows[2].iter().map(Cell::text).collect::<Vec<_>>(), ["2", "", "a, b"]);
    }
}
