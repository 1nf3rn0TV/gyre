//! Making code and web files smaller, or readable again.

use crate::kind::ext_of;
use crate::recipe::Step;
use crate::xml::{self, esc, Node};
use crate::To;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// Script without comments and needless spaces. Names stay as they are, and a line end stays wherever it could matter.
pub fn js(src: &str) -> String {
    let c: Vec<char> = src.chars().collect();
    let mut o = String::with_capacity(src.len() * 3 / 4);
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '\\') || c as u32 > 127;
    let mut i = 0;
    let (mut space, mut line) = (false, false);
    // for each open `${`, how many braces are open inside it
    let mut deep: Vec<u32> = Vec::new();
    let template = |i: &mut usize, o: &mut String, deep: &mut Vec<u32>| {
        while *i < c.len() {
            match c[*i] {
                '\\' => { o.push('\\'); o.extend(c.get(*i + 1)); *i += 2; }
                '`' => { o.push('`'); *i += 1; return; }
                '$' if c.get(*i + 1) == Some(&'{') => { *o += "${"; *i += 2; deep.push(0); return; }
                k => { o.push(k); *i += 1; }
            }
        }
    };
    while i < c.len() {
        let k = c[i];
        if k.is_whitespace() { space = true; line |= k == '\n'; i += 1; continue; }
        if k == '/' && c.get(i + 1) == Some(&'/') { while i < c.len() && c[i] != '\n' { i += 1; } continue; }
        if k == '/' && c.get(i + 1) == Some(&'*') {
            let keep = c.get(i + 2) == Some(&'!');
            let from = i;
            i += 2;
            while i < c.len() && !(c[i - 1] == '*' && c[i] == '/' && i > from + 2) { line |= c[i] == '\n'; i += 1; }
            i += 1;
            if keep { o.extend(&c[from..i.min(c.len())]); o.push('\n'); (space, line) = (false, false); } else { space = true; }
            continue;
        }
        let last = o.chars().next_back();
        if let Some(p) = last {
            // a line end closes a statement unless the lines clearly go on
            let ends = word(p) || matches!(p, ')' | ']' | '}' | '"' | '\'' | '`' | '+' | '-' | '/');
            let starts = word(k) || matches!(k, '(' | '[' | '{' | '"' | '\'' | '`' | '+' | '-' | '/' | '!' | '~' | '#' | '@');
            if line && ends && starts { o.push('\n'); }
            else if space && (word(p) && word(k) || p == k && matches!(k, '+' | '-') || matches!((p, k), ('/', '/') | ('/', '*') | ('+', '-') | ('-', '+')) || p.is_ascii_digit() && k == '.') { o.push(' '); }
        }
        (space, line) = (false, false);
        match k {
            '"' | '\'' => {
                o.push(k); i += 1;
                while i < c.len() { o.push(c[i]); if c[i] == '\\' { i += 1; o.extend(c.get(i)); } else if c[i] == k { i += 1; break; } i += 1; }
            }
            '`' => { o.push('`'); i += 1; template(&mut i, &mut o, &mut deep); }
            '{' => { if let Some(d) = deep.last_mut() { *d += 1; } o.push('{'); i += 1; }
            '}' => {
                o.push('}'); i += 1;
                match deep.last_mut() { Some(0) => { deep.pop(); template(&mut i, &mut o, &mut deep); } Some(d) => *d -= 1, None => {} }
            }
            '/' if pattern(&o) => {
                o.push('/'); i += 1;
                let mut set = false;
                while i < c.len() && c[i] != '\n' {
                    o.push(c[i]);
                    match c[i] { '\\' => { i += 1; o.extend(c.get(i)); } '[' => set = true, ']' => set = false, '/' if !set => { i += 1; break; } _ => {} }
                    i += 1;
                }
            }
            _ => { o.push(k); i += 1; }
        }
    }
    o
}

/// Whether a slash after this starts a pattern and not a division.
fn pattern(o: &str) -> bool {
    let t = o.trim_end();
    let Some(p) = t.chars().next_back() else { return true };
    if matches!(p, ')' | ']' | '}' | '"' | '\'' | '`') { return false; }
    let last: String = t.chars().rev().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '$')).collect::<Vec<_>>().into_iter().rev().collect();
    last.is_empty() || matches!(last.as_str(), "return" | "typeof" | "case" | "in" | "of" | "delete" | "void" | "throw" | "new" | "else" | "do" | "await" | "yield")
}

pub fn css(src: &str) -> String {
    let c: Vec<char> = src.chars().collect();
    let (mut o, mut i, mut space) = (String::with_capacity(src.len() * 3 / 4), 0, false);
    // inside brackets a space around + and - means something
    let mut round = 0;
    while i < c.len() {
        let k = c[i];
        if k.is_whitespace() { space = true; i += 1; continue; }
        if k == '/' && c.get(i + 1) == Some(&'*') {
            let (from, keep) = (i, c.get(i + 2) == Some(&'!'));
            i += 2;
            while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') { i += 1; }
            i += 2;
            if keep { o.extend(&c[from..i.min(c.len())]); }
            continue;
        }
        if space {
            let p = o.chars().next_back().unwrap_or('{');
            let tight = |k: char| matches!(k, '{' | '}' | ';' | ',') || round == 0 && matches!(k, '>' | '~');
            // `a :hover` and `a:hover` are different, but `color: red` is not
            if !tight(p) && !tight(k) && p != ':' && !(p == '(' || k == ')') && !(k == '!' ) { o.push(' '); }
            space = false;
        }
        match k {
            '"' | '\'' => { o.push(k); i += 1; while i < c.len() { o.push(c[i]); if c[i] == '\\' { i += 1; o.extend(c.get(i)); } else if c[i] == k { break; } i += 1; } i += 1; }
            '}' => { if o.ends_with(';') { o.pop(); } o.push('}'); i += 1; }
            '(' => {
                round += 1; o.push('('); i += 1;
                if o.ends_with("url(") && !matches!(c[i..].iter().find(|c| !c.is_whitespace()), Some('"' | '\'')) { while i < c.len() && c[i] != ')' { o.push(c[i]); i += 1; } }
            }
            ')' => { round -= 1; o.push(')'); i += 1; }
            _ => { o.push(k); i += 1; }
        }
    }
    o
}

/// Whether spaces inside this tag are shown as they are.
fn keeps(n: &str) -> bool {
    matches!(n, "pre" | "textarea" | "script" | "style" | "code")
}

pub fn html(src: &str) -> String {
    let mut o = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(at) = rest.find('<') {
        squeeze(&rest[..at], &mut o);
        rest = &rest[at..];
        if rest.starts_with("<!--") {
            let end = rest.find("-->").map_or(rest.len(), |e| e + 3);
            // old browsers read these
            if rest.starts_with("<!--[if") { o += &rest[..end]; }
            rest = &rest[end..];
            continue;
        }
        let end = tag_end(rest);
        let tag = &rest[..end];
        let name: String = tag[1..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
        let mut quote = None;
        let mut gap = false;
        for c in tag.chars() {
            if quote.is_none() && c.is_whitespace() { gap = true; continue; }
            if gap && !matches!(c, '>' | '=') && !o.ends_with('=') { o.push(' '); }
            gap = false;
            match quote { Some(q) if q == c => quote = None, None if matches!(c, '"' | '\'') => quote = Some(c), _ => {} }
            o.push(c);
        }
        rest = &rest[end..];
        if keeps(&name) && !tag.ends_with("/>") {
            let close = format!("</{name}");
            let stop = rest.to_ascii_lowercase().find(&close).unwrap_or(rest.len());
            let body = &rest[..stop];
            match name.as_str() {
                "style" => o += &css(body),
                "script" if !tag.contains("type=") || tag.contains("javascript") || tag.contains("module") => o += &js(body),
                "script" if tag.contains("json") => o += &serde_json::from_str::<serde_json::Value>(body).map_or(body.into(), |v| v.to_string()),
                _ => o += body,
            }
            rest = &rest[stop..];
        }
    }
    squeeze(rest, &mut o);
    o.trim().to_string()
}

fn tag_end(t: &str) -> usize {
    let mut q = None;
    for (i, c) in t.char_indices() {
        match (q, c) { (Some(x), c) if x == c => q = None, (None, '"' | '\'') => q = Some(c), (None, '>') => return i + 1, _ => {} }
    }
    t.len()
}

/// Several spaces are one on a page.
fn squeeze(t: &str, o: &mut String) {
    let mut gap = false;
    for c in t.chars() {
        if c.is_whitespace() && c != '\u{a0}' { gap = true; continue; }
        if gap { o.push(' '); }
        gap = false;
        o.push(c);
    }
    if gap && !o.ends_with(' ') { o.push(' '); }
}

/// XML without the space between tags.
pub fn xml_small(src: &str) -> String {
    let (head, x) = (first_lines(src), xml::xml(src));
    let mut o = head;
    // text mixed with tags keeps its spaces
    fn go(e: &xml::El, o: &mut String) {
        let mixed = e.kids.iter().any(|k| matches!(k, Node::Text(t) if !t.trim().is_empty()));
        for k in &e.kids {
            match k {
                Node::Text(t) if mixed || e.kids.len() == 1 => *o += &esc(t),
                Node::Text(_) => {}
                Node::El(k) => { open(k, o); if k.kids.is_empty() { *o += "/>"; } else { o.push('>'); go(k, o); *o += &format!("</{}>", k.name); } }
            }
        }
    }
    go(&x, &mut o);
    o
}

fn open(k: &xml::El, o: &mut String) {
    *o += &format!("<{}", k.name);
    k.attrs.iter().for_each(|(a, v)| *o += &format!(" {a}=\"{}\"", esc(v)));
}

fn first_lines(src: &str) -> String {
    let mut o = String::new();
    let t = src.trim_start();
    if t.starts_with("<?xml") { if let Some(e) = t.find("?>") { o += &t[..e + 2]; o.push('\n'); } }
    if let Some(d) = t.get(..t.len().min(3000)).unwrap_or(t).find("<!DOCTYPE") { if let Some(e) = t[d..].find('>') { if !t[d..d + e].contains('[') { o += &t[d..d + e + 1]; o.push('\n'); } } }
    o
}

pub fn xml_pretty(src: &str) -> String {
    let (head, x) = (first_lines(src), xml::xml(src));
    let mut o = head;
    fn go(e: &xml::El, deep: usize, o: &mut String) {
        for k in e.els() {
            *o += &"  ".repeat(deep);
            open(k, o);
            let words: String = k.kids.iter().filter_map(|k| match k { Node::Text(t) => Some(t.as_str()), _ => None }).collect();
            if k.kids.is_empty() { *o += "/>\n"; }
            else if k.els().next().is_none() { *o += &format!(">{}</{}>\n", esc(words.trim()), k.name); }
            else if !words.trim().is_empty() { o.push('>'); mixed(k, o); *o += &format!("</{}>\n", k.name); }
            else { *o += ">\n"; go(k, deep + 1, o); *o += &format!("{}</{}>\n", "  ".repeat(deep), k.name); }
        }
    }
    fn mixed(e: &xml::El, o: &mut String) {
        for k in &e.kids {
            match k { Node::Text(t) => *o += &esc(t), Node::El(k) => { open(k, o); if k.kids.is_empty() { *o += "/>"; } else { o.push('>'); mixed(k, o); *o += &format!("</{}>", k.name); } } }
        }
    }
    go(&x, 0, &mut o);
    o
}

/// A drawing without what the drawing program left in it, and with shorter numbers.
pub fn svg(src: &str) -> String {
    fn junk(n: &str) -> bool {
        n.starts_with("sodipodi:") || n.starts_with("inkscape:") || n.starts_with("sketch:") || n.starts_with("serif:") || n.starts_with("xmlns:sodipodi") || n.starts_with("xmlns:inkscape") || n.starts_with("xmlns:sketch") || n.starts_with("xmlns:serif") || n.starts_with("xmlns:cc") || n.starts_with("xmlns:rdf") || n.starts_with("xmlns:dc") || matches!(n, "metadata" | "sodipodi:namedview" | "data-name" | "enable-background" | "xml:space" | "version")
    }
    fn short(v: &str) -> String {
        let (mut o, mut i) = (String::new(), 0);
        let b = v.as_bytes();
        while i < b.len() {
            if b[i].is_ascii_digit() || b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
                let s = i;
                let mut dot = false;
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.' && !dot) { dot |= b[i] == b'.'; i += 1; }
                let n = &v[s..i];
                if dot && !matches!(b.get(i), Some(b'e' | b'E')) {
                    let t = format!("{:.3}", n.parse::<f64>().unwrap_or(0.0));
                    let t = t.trim_end_matches('0').trim_end_matches('.');
                    let t = if t.starts_with("0.") { &t[1..] } else { t };
                    // two numbers must not grow together
                    if t.starts_with(|c: char| c.is_ascii_digit()) && s > 0 && b[s - 1].is_ascii_digit() || o.ends_with(|c: char| c.is_ascii_digit() || c == '.') { o.push(' '); }
                    o += t;
                } else { if o.ends_with(|c: char| c.is_ascii_digit()) && b[s] == b'.' { o.push(' '); } o += n; }
            } else { let c = v[i..].chars().next().unwrap_or(' '); o.push(c); i += c.len_utf8(); }
        }
        o
    }
    fn go(e: &xml::El, text: bool, o: &mut String) {
        for k in &e.kids {
            match k {
                Node::Text(t) if text => *o += &esc(t),
                Node::Text(t) => *o += &esc(t.trim()),
                Node::El(k) if junk(&k.name) => {}
                Node::El(k) => {
                    let text = text || matches!(k.name.as_str(), "text" | "tspan" | "style" | "title" | "desc");
                    if matches!(k.name.as_str(), "g" | "defs") && k.kids.iter().all(|k| matches!(k, Node::Text(t) if t.trim().is_empty())) && k.attr("id").is_none() { continue; }
                    *o += &format!("<{}", k.name);
                    for (a, v) in k.attrs.iter().filter(|a| !junk(&a.0)) {
                        let v = if matches!(a.as_str(), "d" | "points" | "transform" | "viewBox" | "x" | "y" | "cx" | "cy" | "r" | "rx" | "ry" | "x1" | "x2" | "y1" | "y2" | "width" | "height" | "stroke-width") { short(v.split_whitespace().collect::<Vec<_>>().join(" ").as_str()) } else { v.clone() };
                        *o += &format!(" {a}=\"{}\"", esc(&v));
                    }
                    if k.kids.is_empty() { *o += "/>"; } else {
                        o.push('>');
                        if k.name == "style" { *o += &esc(&css(&k.text())); } else { go(k, text, o); }
                        *o += &format!("</{}>", k.name);
                    }
                }
            }
        }
    }
    let mut o = String::new();
    go(&xml::xml(src), false, &mut o);
    o
}

/// Code with one statement on a line and steps for every bracket. For script and styles that were made small.
pub fn pretty(src: &str, ext: &str) -> String {
    let css = ext == "css";
    let c: Vec<char> = src.chars().collect();
    let (mut o, mut deep, mut round, mut i) = (String::new(), 0usize, 0i32, 0);
    let line = |o: &mut String, deep: usize| { while o.ends_with([' ', '\t']) { o.pop(); } if !o.ends_with('\n') && !o.is_empty() { o.push('\n'); } *o += &"  ".repeat(deep); };
    while i < c.len() {
        let k = c[i];
        match k {
            '"' | '\'' | '`' => { o.push(k); i += 1; while i < c.len() { o.push(c[i]); if c[i] == '\\' { i += 1; o.extend(c.get(i)); } else if c[i] == k { break; } i += 1; } }
            '/' if c.get(i + 1) == Some(&'*') => { let s = i; i += 2; while i < c.len() && !(c[i] == '/' && c[i - 1] == '*' && i > s + 2) { i += 1; } o.extend(&c[s..(i + 1).min(c.len())]); line(&mut o, deep); }
            '/' if !css && c.get(i + 1) == Some(&'/') => { while i < c.len() && c[i] != '\n' { o.push(c[i]); i += 1; } line(&mut o, deep); }
            '/' if !css && pattern(&o) => { o.push('/'); i += 1; let mut set = false; while i < c.len() && c[i] != '\n' { o.push(c[i]); match c[i] { '\\' => { i += 1; o.extend(c.get(i)); } '[' => set = true, ']' => set = false, '/' if !set => break, _ => {} } i += 1; } }
            '{' => {
                if !o.is_empty() && !o.ends_with([' ', '\n', '(', '[', '$']) { o.push(' '); }
                o.push('{');
                if c[i + 1..].iter().find(|c| !c.is_whitespace()) == Some(&'}') { while c.get(i) != Some(&'}') { i += 1; } o.push('}'); } else { deep += 1; line(&mut o, deep); }
            }
            '}' => {
                deep = deep.saturating_sub(1);
                line(&mut o, deep);
                o.push('}');
                let next = c[i + 1..].iter().find(|c| !c.is_whitespace());
                if css || !matches!(next, Some(',' | ';' | ')' | ']' | '.' | '(' | '`')) {
                    let rest: String = c[i + 1..].iter().skip_while(|c| c.is_whitespace()).take(7).collect();
                    if !css && ["else", "catch", "finally", "while"].iter().any(|w| rest.starts_with(w)) { o.push(' '); } else { line(&mut o, deep); if css && deep == 0 { o.push('\n'); } }
                }
            }
            ';' if round == 0 => { o.push(';'); line(&mut o, deep); }
            ',' => { o.push(','); if c.get(i + 1).is_some_and(|c| !c.is_whitespace()) { o.push(' '); } }
            ':' if css && deep > 0 && round == 0 => { o.push(':'); if c.get(i + 1).is_some_and(|c| !c.is_whitespace() && *c != ':') && c[i..].iter().find(|c| matches!(c, '{' | ';' | '}')) != Some(&'{') { o.push(' '); } }
            '\n' => { if !css && round == 0 && !o.trim_end_matches(' ').ends_with(['\n', '{', ',', '(', '[', '=']) { line(&mut o, deep); } }
            ' ' | '\t' | '\r' => if !o.ends_with([' ', '\n']) { o.push(' ') },
            _ => { round += match k { '(' | '[' => 1, ')' | ']' => -1, _ => 0 }; o.push(k); }
        }
        i += 1;
    }
    let mut t: String = o.lines().map(str::trim_end).collect::<Vec<_>>().join("\n");
    while t.contains("\n\n\n") { t = t.replace("\n\n\n", "\n\n"); }
    t.trim().to_string() + "\n"
}

pub fn small(t: &str, ext: &str) -> Option<String> {
    Some(match ext {
        "js" | "mjs" | "cjs" => js(t),
        "css" => css(t),
        "html" | "htm" | "xhtml" => html(t),
        "svg" => svg(t),
        "xml" | "plist" => xml_small(t),
        "json" => crate::data::parse(t, "json").ok()?.to_string(),
        _ => return None,
    })
}

pub fn step(src: &Path, st: &Step, to: &To) -> Result<Option<Vec<PathBuf>>> {
    let ext = ext_of(src);
    let t = crate::text::read(src)?;
    let out = match st.verb.as_str() {
        "minify" => match small(&t, &ext) { Some(o) => o, None => return Ok(None) },
        "pretty" => match ext.as_str() { "xml" | "svg" | "plist" => xml_pretty(&t), "json" => serde_json::to_string_pretty(&crate::data::parse(&t, "json")?)? + "\n", "js" | "mjs" | "cjs" | "css" | "jsx" | "tsx" => pretty(&t, &ext), _ => return Ok(None) },
        _ => return Ok(None),
    };
    let p = if st.verb == "minify" && matches!(ext.as_str(), "js" | "mjs" | "cjs" | "css") { crate::free_name(&to.dir, &format!("{}.min", to.stem), &ext) } else { to.file(&ext) };
    std::fs::write(&p, out)?;
    Ok(Some(vec![p]))
}

// ---------- code as a page ----------

/// Code with colours, for a page. It knows words, text, numbers and notes, which is most of what helps the eye.
pub fn colours(t: &str, ext: &str) -> String {
    const WORDS: &str = " abstract and as assert async await begin bool boolean break byte case catch char class const constexpr continue crate def default defer del delete do double dyn elif else end enum export extends extern false final finally float fn for foreach from func function global go goto if impl implements import in inline instanceof int interface internal is lambda let local long loop match mod module move mut namespace native new nil none not null nullptr object of operator or out override package pass private protected pub public raise readonly ref return select self short signed sizeof static string struct super switch template then this throw throws trait true try type typedef typeof uint uniform union unless unsafe unsigned until use using val var varying virtual void volatile when where while with yield select insert update from join order group ";
    let hash = matches!(ext, "py" | "sh" | "rb" | "ps1" | "yaml" | "yml" | "toml" | "ini");
    let dash = matches!(ext, "sql" | "lua");
    let slash = !hash && !dash && !matches!(ext, "html" | "xml");
    let c: Vec<char> = t.chars().collect();
    let (mut o, mut i) = (String::new(), 0);
    let put = |o: &mut String, k: &str, s: &[char]| { let t: String = s.iter().collect(); *o += &format!("<i class=\"{k}\">{}</i>", esc(&t)); };
    while i < c.len() {
        let k = c[i];
        let s = i;
        let two = c.get(i + 1);
        if hash && k == '#' || dash && k == '-' && two == Some(&'-') || slash && k == '/' && two == Some(&'/') || matches!(ext, "bat" | "cmd") && k == ':' && two == Some(&':') {
            while i < c.len() && c[i] != '\n' { i += 1; }
            put(&mut o, "n", &c[s..i]);
        } else if slash && k == '/' && two == Some(&'*') {
            i += 2;
            while i < c.len() && !(c[i - 1] == '*' && c[i] == '/' && i > s + 2) { i += 1; }
            i = (i + 1).min(c.len());
            put(&mut o, "n", &c[s..i]);
        } else if matches!(k, '"' | '`') || k == '\'' && !(ext == "rs" && c.get(i + 2) != Some(&'\'') && two != Some(&'\\')) {
            i += 1;
            while i < c.len() && c[i] != k && (c[i] != '\n' || k == '`') { i += 1 + (c[i] == '\\') as usize; }
            i = (i + 1).min(c.len());
            put(&mut o, "s", &c[s..i]);
        } else if k.is_ascii_digit() {
            while i < c.len() && (c[i].is_alphanumeric() || matches!(c[i], '.' | '_')) { i += 1; }
            put(&mut o, "d", &c[s..i]);
        } else if k.is_alphabetic() || k == '_' {
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') { i += 1; }
            let w: String = c[s..i].iter().collect();
            if WORDS.contains(&format!(" {} ", if ext == "sql" { w.to_lowercase() } else { w.clone() })) { put(&mut o, "k", &c[s..i]); } else if c.get(i) == Some(&'(') { put(&mut o, "f", &c[s..i]); } else { o += &esc(&w); }
        } else {
            o += &esc(&k.to_string());
            i += 1;
        }
    }
    o
}

pub fn page(t: &str, ext: &str, title: &str) -> String {
    let body = colours(t.trim_end(), ext);
    // a colour that goes over a line end is closed and opened again
    let mut open = String::new();
    let lines: String = body.lines().map(|l| {
        let row = format!("<div>{open}{l}{}</div>", if ends_open(&format!("{open}{l}")) { "</i>" } else { "" });
        let all = format!("{open}{l}");
        open = if ends_open(&all) { all.rfind("<i class=").map(|a| all[a..a + 13].to_string()).unwrap_or_default() } else { String::new() };
        row
    }).collect();
    format!("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>{0}</title><style>@page{{size:A4;margin:14mm 12mm}}body{{font:12px/1.55 Consolas,'Cascadia Mono',monospace;margin:0;color:#24222c;background:#fff}}h1{{font:600 15px 'Segoe UI',sans-serif;margin:0 0 14px}}pre{{margin:0;counter-reset:l}}div{{counter-increment:l;padding-left:46px;position:relative;white-space:pre-wrap;overflow-wrap:anywhere;min-height:1.55em}}div:before{{content:counter(l);position:absolute;left:0;width:32px;text-align:right;color:#a5a2b0}}i{{font-style:normal}}.n{{color:#7d7a89;font-style:italic}}.s{{color:#1c7c54}}.d{{color:#b45a10}}.k{{color:#5b3fd6;font-weight:600}}.f{{color:#2563b0}}</style></head><body><h1>{0}</h1><pre>{lines}</pre></body></html>\n", esc(title))
}

fn ends_open(t: &str) -> bool {
    t.matches("<i class=").count() > t.matches("</i>").count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_gets_smaller_and_means_the_same() {
        assert_eq!(js("// note\nconst a = 1 ;\nlet  b = a + +1\nfoo( )\n"), "const a=1;let b=a+ +1\nfoo()");
        assert_eq!(js("x = y / 2; /* c */ r = /a\\/ [/ ]b/g . test( s )"), "x=y/2;r=/a\\/ [/ ]b/g.test(s)");
        assert_eq!(js("`a ${ b + `c ${ {d : 1} } ` }  e`"), "`a ${b+`c ${{d:1}} `}  e`");
        assert_eq!(js("return\nx\n'a // b'"), "return\nx\n'a // b'");
        assert_eq!(js("a = 'it\\'s'  ; // x"), "a='it\\'s';");
    }

    #[test]
    fn styles_get_smaller() {
        assert_eq!(css("/* x */ a > b , c :hover {\n color : red ;\n width: calc(100% - 2 * 3px);\n margin: 0 auto !important;\n}\n"), "a>b,c :hover{color :red;width:calc(100% - 2 * 3px);margin:0 auto!important}");
        assert_eq!(css("a{content:\"a  b\";background:url( x y.png )}"), "a{content:\"a  b\";background:url( x y.png )}");
    }

    #[test]
    fn pages_and_drawings_get_smaller() {
        assert_eq!(html("<!-- x -->\n<p  class = \"a  b\">Some   <b>bold</b>\n text</p>\n<pre>  a\n b</pre><style> a { b : c } </style>"), "<p class=\"a  b\">Some <b>bold</b> text</p> <pre>  a\n b</pre><style>a{b :c}</style>");
        let s = svg("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:inkscape=\"x\" viewBox=\"0 0 10 10\">\n <metadata>x</metadata><g></g>\n <path d=\"M 0.123456 1.50000 L 10 0.5 1.5.25\" inkscape:label=\"a\"/></svg>");
        assert_eq!(s, "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><path d=\"M .123 1.5 L 10 .5 1.5 .25\"/></svg>");
        assert_eq!(xml_pretty("<a><b x=\"1\"/><c>t</c></a>"), "<a>\n  <b x=\"1\"/>\n  <c>t</c>\n</a>\n");
        assert_eq!(xml_small("<a>\n  <b x=\"1\"/>\n  <c> t </c>\n</a>"), "<a><b x=\"1\"/><c> t </c></a>");
    }

    #[test]
    fn small_code_can_be_read_again() {
        assert_eq!(pretty("a{b:c;d:e}f:hover{g:h}", "css"), "a {\n  b: c;\n  d: e\n}\n\nf:hover {\n  g: h\n}\n");
        assert_eq!(pretty("if(a){b();c({d:1})}else{e()}", "js"), "if(a) {\n  b();\n  c( {\n    d:1\n  })\n} else {\n  e()\n}\n".replace("c( {", "c({"));
        assert!(page("a /* b\nc */ d", "js", "x").contains("<div><i class=\"n\">c */</i> d</div>"));
    }
}
