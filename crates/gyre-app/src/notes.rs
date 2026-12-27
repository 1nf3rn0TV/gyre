//! What the maker of Gyre writes to people: release notes and small messages. Both are Markdown files in the
//! repository, with a few lines on top:
//!
//! ```text
//! ---
//! title: The big one
//! picture: ring.webp
//! button: See the new wheel | https://1nf3rn0tv.github.io/gyre/
//! ---
//! Text with **bold**, lists, links and pictures.
//! ```

use gyre_tools::prefs;
use pulldown_cmark::{Event as E, HeadingLevel, Options, Parser, Tag, TagEnd};
use serde_json::Value;
use std::sync::Mutex;

/// Where pictures of a note are when it names only a file.
const PICTURES: &str = "https://1nf3rn0tv.github.io/gyre/news/";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    /// The version for release notes, or the name of the message.
    pub id: String,
    pub release: bool,
    pub date: String,
    pub title: String,
    pub picture: String,
    /// What it says, and the address it opens.
    pub button: Option<(String, String)>,
    pub text: String,
}

impl Note {
    pub fn read(id: &str, release: bool, date: &str, raw: &str) -> Note {
        let raw = raw.replace("\r\n", "\n");
        let mut n = Note { id: id.into(), release, date: date.into(), ..Note::default() };
        let (head, text) = raw.strip_prefix("---\n").and_then(|r| r.split_once("\n---")).unwrap_or(("", &raw));
        n.text = text.trim().to_string();
        for (k, v) in head.lines().filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim(), v.trim())) {
            match k {
                "title" => n.title = v.into(),
                "date" => n.date = v.into(),
                "picture" => n.picture = if v.starts_with("https://") { v.into() } else { format!("{PICTURES}{v}") },
                // only the web: a message can never start something on this PC
                "button" => n.button = v.split_once('|').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).filter(|b| b.1.starts_with("https://")),
                _ => {}
            }
        }
        if n.title.is_empty() {
            n.title = if release { format!("Gyre {id}") } else { "A message from Gyre".into() };
        }
        // what only matters on the download page
        if release {
            for s in ["\n## Install", "\n## Code signing policy"] {
                if let Some(i) = n.text.find(s) {
                    let after = n.text[i + 4..].find("\n## ").map(|e| i + 4 + e);
                    n.text = format!("{}{}", n.text[..i].trim_end(), after.map_or("", |e| &n.text[e..]));
                }
            }
        }
        n
    }

    /// The beginning of it, as one plain line.
    pub fn start(&self) -> String {
        let mut out = String::new();
        for b in blocks(&self.text) {
            if let Block::Text { spans, .. } = b {
                out = spans.into_iter().map(|s| s.text).collect();
                break;
            }
        }
        out
    }
}

/// `[{"id": "0.2.0", "date": "2026-12-27", "text": "..."}]`
pub fn list(v: &Value, release: bool) -> Vec<Note> {
    let get = |n: &Value, k: &str| n.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    v.as_array().into_iter().flatten().take(50).map(|n| Note::read(&get(n, "id"), release, &get(n, "date"), &get(n, "text"))).filter(|n| !n.id.is_empty()).collect()
}

/// The notes of this version, which came inside the exe.
pub fn mine() -> Note {
    Note::read(env!("CARGO_PKG_VERSION"), true, "", include_str!(concat!(env!("OUT_DIR"), "/notes.md")))
}

/// Everything known by now: notes of releases and messages, the newest first.
static KNOWN: Mutex<Vec<Note>> = Mutex::new(Vec::new());

pub fn learn(more: Vec<Note>) {
    let mut k = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    for n in more {
        k.retain(|o| (o.release, &o.id) != (n.release, &n.id));
        k.push(n);
    }
}

/// Release notes from the newest to the oldest, with those of this version.
pub fn releases() -> Vec<Note> {
    let mut v: Vec<Note> = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|n| n.release).cloned().collect();
    if !v.iter().any(|n| n.id == env!("CARGO_PKG_VERSION")) {
        v.push(mine());
    }
    v.sort_by_key(|n| std::cmp::Reverse(version(&n.id)));
    v
}

/// Messages this person has not seen yet. Nobody gets the old ones when they start with Gyre.
pub fn unread(messages: &[Note]) -> Vec<Note> {
    let seen = prefs::get("app.read");
    messages.iter().filter(|n| !n.release && n.id > seen).cloned().collect()
}

/// This message was opened or closed, and with it all older ones.
pub fn was_read(id: &str) {
    if id > prefs::get("app.read").as_str() {
        prefs::set("app.read", id);
        crate::app::hand(crate::app::Event::Changed);
    }
}

pub fn version(v: &str) -> [u32; 3] {
    let mut it = v.trim_start_matches('v').split(['.', '-', '+']).map(|p| p.parse().unwrap_or(0));
    [(); 3].map(|_| it.next().unwrap_or(0))
}

// ---------- Markdown ----------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub slant: bool,
    pub code: bool,
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// `level` 1 to 3 is a heading, 0 is text. `mark` stands before the line of a list, `deep` is how far in it is.
    Text { level: u8, mark: String, deep: u8, quote: bool, spans: Vec<Span> },
    Code(String),
    Picture(String),
    Line,
}

pub fn blocks(md: &str) -> Vec<Block> {
    let mut out = vec![];
    let mut now = Span::default();
    let (mut spans, mut level, mut mark, mut quote): (Vec<Span>, u8, String, bool) = (vec![], 0, String::new(), false);
    let mut lists: Vec<Option<u64>> = vec![];
    let (mut code, mut picture): (Option<String>, bool) = (None, false);
    macro_rules! done {
        () => {
            if spans.iter().any(|s| !s.text.trim().is_empty()) {
                out.push(Block::Text { level, mark: std::mem::take(&mut mark), deep: lists.len() as u8, quote, spans: std::mem::take(&mut spans) });
            }
            spans.clear();
            level = 0;
        };
    }
    for e in Parser::new_ext(md, Options::ENABLE_STRIKETHROUGH) {
        match e {
            E::Start(Tag::Heading { level: l, .. }) => { done!(); level = match l { HeadingLevel::H1 => 1, HeadingLevel::H2 => 2, _ => 3 }; }
            E::End(TagEnd::Heading(_) | TagEnd::Paragraph | TagEnd::Item) => { done!(); }
            E::Start(Tag::List(n)) => { done!(); lists.push(n); }
            E::End(TagEnd::List(_)) => { lists.pop(); }
            E::Start(Tag::Item) => {
                mark = match lists.last_mut() { Some(Some(n)) => { *n += 1; format!("{}.", *n - 1) } _ => "•".into() };
            }
            E::Start(Tag::BlockQuote(_)) => quote = true,
            E::End(TagEnd::BlockQuote(_)) => { done!(); quote = false; }
            E::Start(Tag::CodeBlock(_)) => { done!(); code = Some(String::new()); }
            E::End(TagEnd::CodeBlock) => if let Some(c) = code.take() { out.push(Block::Code(c.trim_end().into())); },
            E::Start(Tag::Strong) => now.bold = true,
            E::End(TagEnd::Strong) => now.bold = false,
            E::Start(Tag::Emphasis) => now.slant = true,
            E::End(TagEnd::Emphasis) => now.slant = false,
            E::Start(Tag::Link { dest_url, .. }) => now.link = dest_url.starts_with("https://").then(|| dest_url.to_string()),
            E::End(TagEnd::Link) => now.link = None,
            E::Start(Tag::Image { dest_url, .. }) => {
                picture = true;
                done!();
                out.push(Block::Picture(if dest_url.starts_with("https://") { dest_url.to_string() } else { format!("{PICTURES}{dest_url}") }));
            }
            E::End(TagEnd::Image) => picture = false,
            E::Text(t) => match &mut code {
                Some(c) => c.push_str(&t),
                None if !picture => spans.push(Span { text: t.to_string(), ..now.clone() }),
                None => {}
            },
            E::Code(t) => spans.push(Span { text: t.to_string(), code: true, ..now.clone() }),
            E::SoftBreak => spans.push(Span { text: " ".into(), ..now.clone() }),
            E::HardBreak => spans.push(Span { text: "\n".into(), ..now.clone() }),
            E::Rule => { done!(); out.push(Block::Line); }
            _ => {}
        }
    }
    done!();
    let _ = (level, mark);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_read_with_its_head() {
        let n = Note::read("0.3.0", true, "2027-01-02", "---\r\ntitle: The big one\r\npicture: ring.webp\r\nbutton: See it | https://example.org/a\r\n---\r\n\r\nHello **you**.\r\n\r\n- one\r\n- two\r\n\r\n## Install\r\n\r\n1. x\r\n\r\n## Code signing policy\r\n\r\ny\r\n");
        assert_eq!((n.title.as_str(), n.picture.as_str()), ("The big one", "https://1nf3rn0tv.github.io/gyre/news/ring.webp"));
        assert_eq!(n.button, Some(("See it".into(), "https://example.org/a".into())));
        assert_eq!(n.text, "Hello **you**.\n\n- one\n- two");
        assert_eq!(n.start(), "Hello you.");
        // nothing but the web can be opened
        assert_eq!(Note::read("x", false, "", "---\nbutton: Run | C:\\Windows\\notepad.exe\n---\nHi").button, None);
        assert_eq!(Note::read("x", false, "", "Just words").title, "A message from Gyre");
    }

    #[test]
    fn markdown_becomes_blocks() {
        let b = blocks("# Big\n\nSome *soft* `code` and [a link](https://x.org) or [not](file:///c).\n\n1. one\n2. two\n   - deep\n\n> quoted\n\n![p](a.png)\n\n```\nlet x;\n```\n\n---\n");
        let text = |i: usize| match &b[i] { Block::Text { spans, mark, level, deep, quote, .. } => (*level, mark.clone(), *deep, *quote, spans.iter().map(|s| s.text.as_str()).collect::<String>()), o => panic!("{o:?}") };
        assert_eq!(text(0), (1, "".into(), 0, false, "Big".into()));
        assert_eq!(text(1).4, "Some soft code and a link or not.");
        if let Block::Text { spans, .. } = &b[1] {
            assert_eq!(spans.iter().filter_map(|s| s.link.as_deref()).collect::<Vec<_>>(), ["https://x.org"]);
        }
        assert_eq!((text(2), text(3)), ((0, "1.".into(), 1, false, "one".into()), (0, "2.".into(), 1, false, "two".into())));
        assert_eq!(text(4), (0, "•".into(), 2, false, "deep".into()));
        assert_eq!(text(5).3, true);
        assert_eq!(b[6], Block::Picture("https://1nf3rn0tv.github.io/gyre/news/a.png".into()));
        assert_eq!((&b[7], &b[8]), (&Block::Code("let x;".into()), &Block::Line));
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(version("0.10.0") > version("0.9.9") && version("v1.0") > version("0.99.99") && version("0.2.0") == version("v0.2.0"));
    }
}
