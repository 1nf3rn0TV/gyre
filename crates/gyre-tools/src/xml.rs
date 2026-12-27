//! A small, forgiving reader for XML and HTML that gives a tree.

#[derive(Debug, Clone)]
pub enum Node {
    El(El),
    Text(String),
}

#[derive(Debug, Clone, Default)]
pub struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Node>,
}

fn local(n: &str) -> &str {
    n.rsplit(':').next().unwrap_or(n)
}

impl El {
    /// The name without what stands before the colon.
    pub fn is(&self, name: &str) -> bool {
        local(&self.name) == name
    }
    pub fn local(&self) -> &str {
        local(&self.name)
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == name).or_else(|| self.attrs.iter().find(|a| local(&a.0) == name)).map(|a| a.1.as_str())
    }
    pub fn els(&self) -> impl Iterator<Item = &El> {
        self.kids.iter().filter_map(|k| match k { Node::El(e) => Some(e), _ => None })
    }
    pub fn child(&self, name: &str) -> Option<&El> {
        self.els().find(|e| e.is(name))
    }
    /// The first one with this name, however deep.
    pub fn find(&self, name: &str) -> Option<&El> {
        self.els().find_map(|e| if e.is(name) { Some(e) } else { e.find(name) })
    }
    pub fn all<'a>(&'a self, name: &str) -> Vec<&'a El> {
        let mut out = Vec::new();
        self.walk(&mut |e| if e.is(name) { out.push(e) });
        out
    }
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a El)) {
        for e in self.els() {
            f(e);
            e.walk(f);
        }
    }
    pub fn text(&self) -> String {
        let mut s = String::new();
        self.gather(&mut s);
        s
    }
    fn gather(&self, s: &mut String) {
        for k in &self.kids {
            match k {
                Node::Text(t) => s.push_str(t),
                Node::El(e) => e.gather(s),
            }
        }
    }
}

const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];
const DEEP: usize = 400;

pub fn xml(src: &str) -> El {
    parse(src, false)
}
pub fn html(src: &str) -> El {
    parse(src, true)
}

fn parse(src: &str, html: bool) -> El {
    let mut open: Vec<El> = vec![El::default()];
    let mut lost = 0usize;
    let mut i = 0;
    let b = src.as_bytes();
    fn close(open: &mut Vec<El>) {
        if open.len() > 1 {
            let e = open.pop().unwrap_or_default();
            if let Some(p) = open.last_mut() {
                p.kids.push(Node::El(e));
            }
        }
    }
    while i < b.len() {
        if b[i] != b'<' {
            let end = src[i..].find('<').map_or(b.len(), |e| i + e);
            let t = unescape(&src[i..end], html);
            if !t.is_empty() {
                if let Some(p) = open.last_mut() { p.kids.push(Node::Text(t)); }
            }
            i = end;
            continue;
        }
        let rest = &src[i..];
        let skip = |end: &str| rest.find(end).map_or(b.len(), |e| i + e + end.len());
        if rest.starts_with("<!--") {
            i = skip("-->");
        } else if rest.starts_with("<![CDATA[") {
            let end = skip("]]>");
            let t = &src[i + 9..end.saturating_sub(3).max(i + 9)];
            if let Some(p) = open.last_mut() { p.kids.push(Node::Text(t.into())); }
            i = end;
        } else if rest.starts_with("<!") || rest.starts_with("<?") {
            i = skip(">");
        } else if rest.starts_with("</") {
            let end = skip(">");
            let mut name = src[i + 2..end - 1].trim().to_string();
            if html {
                name = name.to_lowercase();
            }
            if lost > 0 {
                lost -= 1;
            } else if let Some(at) = open.iter().rposition(|e| e.name == name).filter(|a| *a > 0) {
                // a table cell does not end because of something outside it
                while open.len() > at {
                    close(&mut open);
                }
            } else if html && name == "p" {
                if let Some(p) = open.last_mut() { p.kids.push(Node::El(El { name, ..Default::default() })); }
            }
            i = end;
        } else if !b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_' || *c >= 128) {
            if let Some(p) = open.last_mut() { p.kids.push(Node::Text("<".into())); }
            i += 1;
        } else {
            let (e, end, own) = tag(src, i, html);
            i = end;
            if html {
                implied(&mut open, &e.name, close);
            }
            let raw = html && matches!(e.name.as_str(), "script" | "style" | "textarea" | "title" | "noscript" | "xmp");
            if raw && !own {
                let stop = format!("</{}", e.name);
                let low = src[i..].as_bytes().windows(stop.len()).position(|w| w.eq_ignore_ascii_case(stop.as_bytes())).map_or(b.len(), |p| i + p);
                let mut e = e;
                let t = &src[i..low];
                e.kids.push(Node::Text(if e.name == "title" || e.name == "textarea" { unescape(t, true) } else { t.into() }));
                i = src[low..].find('>').map_or(b.len(), |p| low + p + 1);
                if let Some(p) = open.last_mut() { p.kids.push(Node::El(e)); }
            } else if own || (html && VOID.contains(&e.name.as_str())) {
                if let Some(p) = open.last_mut() { p.kids.push(Node::El(e)); }
            } else if open.len() > DEEP {
                lost += 1;
            } else {
                open.push(e);
            }
        }
    }
    while open.len() > 1 {
        close(&mut open);
    }
    open.pop().unwrap_or_default()
}

/// Which elements end when a new one starts, since HTML lets writers leave ends out.
fn implied(open: &mut Vec<El>, new: &str, close: fn(&mut Vec<El>)) {
    let ends: &[&str] = match new {
        "li" => &["li"],
        "dt" | "dd" => &["dt", "dd"],
        "tr" => &["td", "th", "tr"],
        "td" | "th" => &["td", "th"],
        "tbody" | "tfoot" | "thead" => &["td", "th", "tr", "tbody", "thead"],
        "option" => &["option"],
        "p" | "div" | "ul" | "ol" | "table" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "pre" | "hr" | "section" | "article" | "form" | "dl" => &["p"],
        _ => return,
    };
    let wall: &[&str] = match new { "li" => &["ul", "ol", "menu"], "tr" | "td" | "th" | "tbody" | "tfoot" | "thead" => &["table"], _ => &["div", "td", "th", "li", "table", "body", "section", "article", "blockquote"] };
    let from = open.iter().rposition(|e| wall.contains(&e.name.as_str())).unwrap_or(0);
    if let Some(at) = open.iter().enumerate().skip(from + 1).find(|(_, e)| ends.contains(&e.name.as_str())).map(|e| e.0) {
        while open.len() > at {
            close(open);
        }
    }
}

fn tag(src: &str, at: usize, html: bool) -> (El, usize, bool) {
    let b = src.as_bytes();
    let mut i = at + 1;
    let word = |i: &mut usize, stop: &dyn Fn(u8) -> bool| { let s = *i; while *i < b.len() && !stop(b[*i]) { *i += 1; } &src[s..*i] };
    let name = word(&mut i, &|c| c.is_ascii_whitespace() || c == b'>' || c == b'/');
    let mut e = El { name: if html { name.to_lowercase() } else { name.into() }, ..Default::default() };
    let mut own = false;
    loop {
        word(&mut i, &|c| !c.is_ascii_whitespace());
        match b.get(i) {
            None => break,
            Some(b'>') => { i += 1; break; }
            Some(b'/') => { i += 1; own = b.get(i) == Some(&b'>'); }
            Some(_) => {
                let s = i;
                let k = word(&mut i, &|c| c.is_ascii_whitespace() || c == b'=' || c == b'>' || c == b'/').to_string();
                word(&mut i, &|c| !c.is_ascii_whitespace());
                let mut v = "";
                if b.get(i) == Some(&b'=') {
                    i += 1;
                    word(&mut i, &|c| !c.is_ascii_whitespace());
                    match b.get(i) {
                        Some(q @ (b'"' | b'\'')) => { let q = *q; i += 1; v = word(&mut i, &|c| c == q); i += 1; }
                        _ => v = word(&mut i, &|c| c.is_ascii_whitespace() || c == b'>'),
                    }
                }
                if i == s {
                    i += 1;
                }
                if !k.is_empty() {
                    e.attrs.push((if html { k.to_lowercase() } else { k }, unescape(v, html)));
                }
            }
        }
    }
    (e, i.min(b.len()), own)
}

/// `&amp;` and friends to letters.
pub fn unescape(t: &str, html: bool) -> String {
    if !t.contains('&') {
        return t.into();
    }
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(i) = rest.find('&') {
        out += &rest[..i];
        rest = &rest[i..];
        let end = rest.char_indices().take(12).find(|c| c.1 == ';').map(|c| c.0);
        let found = end.and_then(|e| {
            let n = &rest[1..e];
            if let Some(n) = n.strip_prefix('#') {
                let v = match n.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok()?, None => n.parse().ok()? };
                // old pages mean the Windows letters here
                if (128..160).contains(&v) {
                    return encoding_rs::WINDOWS_1252.decode(&[v as u8]).0.chars().next();
                }
                return char::from_u32(v);
            }
            Some(match n {
                "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'',
                _ if !html => return None,
                "nbsp" => '\u{a0}', "copy" => '©', "reg" => '®', "trade" => '™', "hellip" => '…', "ndash" => '–', "mdash" => '—', "lsquo" => '‘', "rsquo" => '’', "sbquo" => '‚', "ldquo" => '“', "rdquo" => '”', "bdquo" => '„', "laquo" => '«', "raquo" => '»', "bull" => '•', "middot" => '·', "deg" => '°', "euro" => '€', "pound" => '£', "yen" => '¥', "cent" => '¢', "sect" => '§', "para" => '¶', "times" => '×', "divide" => '÷', "plusmn" => '±', "frac12" => '½', "frac14" => '¼', "frac34" => '¾', "sup2" => '²', "sup3" => '³', "micro" => 'µ', "larr" => '←', "rarr" => '→', "uarr" => '↑', "darr" => '↓', "shy" => '\u{ad}', "ensp" => '\u{2002}', "emsp" => '\u{2003}', "thinsp" => '\u{2009}', "zwnj" => '\u{200c}', "zwj" => '\u{200d}', "le" => '≤', "ge" => '≥', "ne" => '≠', "infin" => '∞', "dagger" => '†', "iexcl" => '¡', "iquest" => '¿', "ordf" => 'ª', "ordm" => 'º',
                "szlig" => 'ß', "aelig" => 'æ', "AElig" => 'Æ', "oelig" => 'œ', "OElig" => 'Œ', "oslash" => 'ø', "Oslash" => 'Ø', "aring" => 'å', "Aring" => 'Å', "eth" => 'ð', "thorn" => 'þ',
                // a letter and the name of its mark
                n => {
                    let mut c = n.chars();
                    let l = c.next()?;
                    let marks = match c.as_str() { "grave" => "àèìòùÀÈÌÒÙ", "acute" => "áéíóúÁÉÍÓÚýÝ", "circ" => "âêîôûÂÊÎÔÛ", "uml" => "äëïöüÄËÏÖÜÿ", "tilde" => "ãñõÃÑÕ", "cedil" => "çÇ", _ => return None };
                    let plain = match c.as_str() { "acute" => "aeiouAEIOUyY", "uml" => "aeiouAEIOUy", "tilde" => "anoANO", "cedil" => "cC", _ => "aeiouAEIOU" };
                    marks.chars().nth(plain.chars().position(|p| p == l)?)?
                }
            })
        });
        match (found, end) {
            (Some(c), Some(e)) => { out.push(c); rest = &rest[e + 1..]; }
            _ => { out.push('&'); rest = &rest[1..]; }
        }
    }
    out + rest
}

pub fn esc(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => o += "&amp;",
            '<' => o += "&lt;",
            '>' => o += "&gt;",
            '"' => o += "&quot;",
            // these are not allowed in XML at all
            c if (c as u32) < 32 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => o.push(c),
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_trees_and_sloppy_pages() {
        let x = xml("<?xml version='1.0'?><a:r x=\"1&amp;2\"><b/>hi <c>there</c><![CDATA[<x>]]></a:r>");
        let r = x.child("r").unwrap();
        assert_eq!((r.attr("x"), r.text().as_str()), (Some("1&2"), "hi there<x>"));
        let h = html("<ul><li>one<li>two <b>bold</ul><p>a<p>b &eacute;&nbsp;&#8364; & c<script>if (a<b) {}</script><table><tr><td>1<td>2<tr><td>3</table>");
        assert_eq!(h.all("li").len(), 2);
        assert_eq!(h.all("p").len(), 2);
        assert_eq!(h.all("p")[1].text().split("if").next().unwrap(), "b é\u{a0}€ & c");
        assert_eq!(h.all("tr").len(), 2);
        assert_eq!(h.all("td").len(), 3);
        // thousands of elements inside each other must not run out of room
        html(&"<div>".repeat(100_000));
        xml(&"<a>".repeat(100_000));
    }
}
