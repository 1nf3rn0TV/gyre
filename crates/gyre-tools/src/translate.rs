//! Another language for documents, web pages, tables and subtitles. Files that can be changed in place are, so only the
//! words are new and everything else stays where it was.

use crate::ai::{self, Brain};
use crate::doc::{self, Block, Run, Runs};
use crate::kind::{ext_of, Kind};
use crate::xml::{esc, unescape};
use crate::{prefs, subs, text, win, Cx, To};
use anyhow::{anyhow, bail, Context, Result};
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

// ---------- languages ----------

/// The sign that files and Windows use, and the name in English, which is how a model is asked.
pub struct Language(pub &'static str, pub &'static str);

macro_rules! languages { ($($c:literal $n:literal),* $(,)?) => { &[$(Language($c, $n)),*] }; }
/// What Hy-MT3 knows. Other models know most of them.
pub static LANGUAGES: &[Language] = languages![
    "en" "English", "fr" "French", "es" "Spanish", "de" "German", "it" "Italian", "pt" "Portuguese", "nl" "Dutch", "pl" "Polish", "ar" "Arabic", "tr" "Turkish", "ru" "Russian", "uk" "Ukrainian",
    "hi" "Hindi", "zh" "Chinese", "zh-Hant" "Traditional Chinese", "yue" "Cantonese", "ja" "Japanese", "ko" "Korean", "vi" "Vietnamese", "th" "Thai", "id" "Indonesian", "ms" "Malay", "tl" "Filipino",
    "sv" "Swedish", "da" "Danish", "nb" "Norwegian", "nn" "Norwegian Nynorsk", "fi" "Finnish", "is" "Icelandic", "et" "Estonian", "lv" "Latvian", "lt" "Lithuanian", "cs" "Czech", "sk" "Slovak", "sl" "Slovenian",
    "hr" "Croatian", "sr" "Serbian", "mk" "Macedonian", "bg" "Bulgarian", "ro" "Romanian", "hu" "Hungarian", "el" "Greek", "sq" "Albanian", "be" "Belarusian", "he" "Hebrew", "yi" "Yiddish", "fa" "Persian",
    "ur" "Urdu", "ps" "Pashto", "ku" "Kurdish", "ckb" "Central Kurdish", "bn" "Bengali", "ta" "Tamil", "te" "Telugu", "mr" "Marathi", "gu" "Gujarati", "pa" "Punjabi", "kn" "Kannada", "ml" "Malayalam",
    "or" "Odia", "as" "Assamese", "ne" "Nepali", "si" "Sinhala", "sd" "Sindhi", "sa" "Sanskrit", "km" "Khmer", "lo" "Lao", "my" "Burmese", "bo" "Tibetan", "ug" "Uyghur", "kk" "Cyrillic Kazakh",
    "kk-Arab" "Arabic Kazakh", "mn" "Cyrillic Mongolian", "mn-Mong" "Traditional Mongolian", "ky" "Kyrgyz", "uz" "Uzbek", "tk" "Turkmen", "tg" "Tajik", "tt" "Tatar", "ba" "Bashkir", "az" "Azerbaijani",
    "hy" "Armenian", "ka" "Georgian", "ga" "Irish", "gd" "Scottish Gaelic", "cy" "Welsh", "ca" "Catalan", "gl" "Galician", "eu" "Basque", "af" "Afrikaans", "lb" "Luxembourgish", "mt" "Maltese",
    "eo" "Esperanto", "jv" "Javanese", "su" "Sundanese", "ceb" "Cebuano", "war" "Waray", "sw" "Swahili", "am" "Amharic", "so" "Somali", "mg" "Malagasy", "ht" "Haitian Creole",
];

impl Language {
    /// Written from right to left.
    fn leftward(&self) -> bool {
        matches!(self.0, "ar" | "he" | "yi" | "fa" | "ur" | "ps" | "ckb" | "sd" | "ug" | "kk-Arab")
    }
    /// Written without spaces between words.
    fn dense(&self) -> bool {
        matches!(self.0, "zh" | "zh-Hant" | "yue" | "ja" | "th" | "lo" | "km" | "my" | "bo")
    }
}

/// The language for `fr`, `French`, `fr-CA`, or the one in the settings when nothing is said.
pub fn language(words: &str) -> Result<&'static Language> {
    let w = words.trim();
    let w = if w.is_empty() || w == "auto" { prefs::get("ai.to") } else { w.to_string() };
    let w = if w.is_empty() || w == "auto" { win::language() } else { w }.replace('_', "-").to_lowercase();
    if let Some(l) = LANGUAGES.iter().find(|l| l.0.eq_ignore_ascii_case(&w) || l.1.eq_ignore_ascii_case(&w)) { return Ok(l); }
    let w = match w.as_str() {
        "zh-tw" | "zh-hk" | "zh-mo" | "chinese traditional" => "zh-Hant",
        "no" | "nb-no" | "bokmal" | "bokmål" => "nb",
        "fil" | "fil-ph" | "tagalog" => "tl",
        "kazakh" => "kk",
        "mongolian" => "mn",
        "farsi" => "fa",
        "simplified chinese" | "mandarin" => "zh",
        "ku-arab-iq" => "ckb",
        w if w.starts_with("zh-hant") => "zh-Hant",
        w => w.split('-').next().unwrap_or_default(),
    };
    LANGUAGES.iter().find(|l| l.0.eq_ignore_ascii_case(w)).ok_or_else(|| anyhow!("Gyre does not know the language \"{}\"", words.trim()))
}

/// How the new file is told apart from the old one.
pub fn word(words: &str) -> String {
    language(words).map_or("translated".into(), |l| l.1.to_string())
}

// ---------- asking ----------

/// One thing to translate.
#[derive(Default, Clone)]
struct Ask {
    text: String,
    /// Better left as it was than with a sign missing, such as a link in Markdown.
    strict: bool,
}

/// Signs that have to come back just as they went: tags, code, links and places for a value.
fn signs(t: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut i = 0;
    let end = |from: usize, c: char| t[from..].find(c).map(|e| from + e + 1);
    while i < t.len() {
        let rest = &t[i..];
        let c = rest.chars().next().unwrap_or(' ');
        let to = match c {
            '<' if rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') => end(i + 1, '>'),
            '{' => end(i + 1, '}'),
            '`' => end(i + 1, '`'),
            ']' if rest.starts_with("](") => end(i + 2, ')'),
            'h' if rest.starts_with("http://") || rest.starts_with("https://") => Some(i + rest.find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | '<' | '"' | '>') || !c.is_ascii()).unwrap_or(rest.len())),
            _ => None,
        };
        match to {
            // the full stop after a link belongs to the sentence
            Some(e) => { v.push(t[i..e].trim_end_matches(['.', ',', ';', ':', '!', '?']).to_string()); i = e; }
            None => i += c.len_utf8(),
        }
    }
    v.sort();
    v
}

/// Whether there is something to translate at all. Numbers, addresses and codes stay as they are.
fn worth(t: &str) -> bool {
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let words: Vec<String> = t.split_whitespace().map(bare).filter(|w| w.chars().any(char::is_alphabetic)).collect();
    match &words[..] {
        [] => false,
        _ if words.iter().all(|w| w.contains("://") || w.contains('@') || w.starts_with("www.")) => false,
        // A4, USD, v2.0, IMG_2041.jpg
        [w] => !(w.is_ascii() && (w.chars().any(|c| c.is_ascii_digit() || c == '_') || w.len() <= 4 && w.len() > 1 && w.chars().all(|c| c.is_ascii_uppercase()))),
        _ => true,
    }
}

/// How much work a text is. Letters that are not Latin count for more.
fn weight(t: &str) -> usize {
    t.chars().map(|c| if (c as u32) < 0x250 { 2 } else { 5 }).sum::<usize>() / 2
}
const MOST: usize = 1700;
const MANY: usize = 24;

fn question(to: &Language, t: &str) -> String {
    format!("Translate the following text into {}. Note that you should **only output the translated result without any additional explanation**:\n\n{t}", to.1)
}

/// The numbered parts of an answer.
fn parts(answer: &str, n: usize) -> Vec<Option<String>> {
    let mut at = 0;
    (1..=n).map(|i| {
        let open = format!("<s{i}>");
        let from = at + answer[at..].find(&open)? + open.len();
        let rest = &answer[from..];
        // one that is not closed goes on until the next one
        let end = rest.find(&format!("</s{i}>")).or_else(|| rest.find(&format!("<s{}>", i + 1)))?;
        at = from + end;
        Some(rest[..end].trim().to_string())
    }).collect()
}

/// Whether an answer can be the translation of this.
fn fits(from: &str, to: &str) -> bool {
    !to.trim().is_empty() && weight(to) <= weight(from) * 5 + 120 && (from.contains('\n') || !to.contains('\n')) && signs(from) == signs(to)
}

/// Long texts go in pieces that end where a sentence does, and never inside a tag.
fn cut(t: &str) -> Vec<&str> {
    let mut v = Vec::new();
    let (mut from, mut good, mut size, mut open) = (0, 0, 0, 0i32);
    let mut it = t.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        size += if (c as u32) < 0x250 { 2 } else { 5 };
        if t[i..].starts_with("<b") { open += 1; }
        if t[i..].starts_with("</b") { open -= 1; }
        let next = it.peek().map_or(t.len(), |n| n.0);
        let over = matches!(c, '。' | '！' | '？' | '\n') || matches!(c, '.' | '!' | '?' | '…') && t[next..].starts_with(char::is_whitespace);
        if over && open <= 0 { good = next; }
        if size / 2 > MOST && good > from { v.push(&t[from..good]); from = good; size = 2 * weight(&t[good..next]); }
    }
    if from < t.len() { v.push(&t[from..]); }
    v
}

/// Translate everything. What the model does not manage is `None`, and stays as it was.
fn all(asks: &[Ask], to: &Language, brain: &Brain, cx: Cx) -> Result<Vec<Option<String>>> {
    // the same words get the same answer, and only once
    let mut texts: Vec<&str> = Vec::new();
    let mut known: HashMap<&str, usize> = HashMap::new();
    // for each question its pieces, with the space around them
    let plan: Vec<Vec<(usize, &str, &str)>> = asks.iter().map(|a| {
        if !worth(&a.text) { return vec![]; }
        cut(&a.text).into_iter().map(|p| {
            let core = p.trim();
            let at = p.len() - p.trim_start().len();
            let i = *known.entry(core).or_insert_with(|| { texts.push(core); texts.len() - 1 });
            (i, &p[..at], &p[at + core.len()..])
        }).collect()
    }).collect();
    let mut lots: Vec<Vec<usize>> = Vec::new();
    let mut heavy = MOST;
    for (i, t) in texts.iter().enumerate() {
        let w = weight(t) + 12;
        if heavy + w > MOST || lots.last().is_none_or(|l| l.len() >= MANY) { lots.push(vec![]); heavy = 0; }
        heavy += w;
        if let Some(l) = lots.last_mut() { l.push(i); }
    }
    let whole = texts.iter().map(|t| weight(t)).sum::<usize>().max(1) as f32;
    let done = Mutex::new((vec![None::<String>; texts.len()], 0f32));
    let (next, failed) = (AtomicUsize::new(0), Mutex::new(None));
    let one = |i: usize| -> Result<Option<String>> {
        let t = texts[i];
        let most = weight(t) * 5 + 400;
        let mut loose = None;
        for tagged in [false, true] {
            cx.go_on()?;
            let (a, _) = brain.say(&question(to, &if tagged { format!("<s1>{t}</s1>") } else { t.to_string() }), most, cx, &mut |_| {})?;
            let Some(a) = (if tagged { parts(&a, 1).remove(0) } else { Some(a) }) else { continue };
            if fits(t, &a) { return Ok(Some(a)); }
            // the words are right, only a tag got lost on the way
            if !a.is_empty() && weight(&a) <= weight(t) * 5 + 120 && (t.contains('\n') || !a.contains('\n')) { loose = Some(a); }
        }
        Ok(loose)
    };
    let work = || -> Result<()> {
        while let Some(lot) = lots.get(next.fetch_add(1, Relaxed)) {
            cx.go_on()?;
            let size = lot.iter().map(|i| weight(texts[*i])).sum::<usize>().max(1) as f32;
            let tell = |f: f32| (cx.say)(((done.lock().unwrap_or_else(|e| e.into_inner()).1 + size * f) / whole).clamp(0.0, 1.0));
            let mut got = vec![None; lot.len()];
            if lot.len() > 1 {
                let t: String = lot.iter().enumerate().map(|(k, i)| format!("<s{}>{}</s{}>\n", k + 1, texts[*i], k + 1)).collect();
                let (a, _) = brain.say(&question(to, t.trim_end()), weight(&t) * 4 + 600, cx, &mut |t| tell(0.95 * t.matches("</s").count() as f32 / lot.len() as f32))?;
                got = parts(&a, lot.len());
            }
            for (k, i) in lot.iter().enumerate() {
                let a = match got[k].take() { Some(a) if fits(texts[*i], &a) => Some(a), _ => one(*i)? };
                done.lock().unwrap_or_else(|e| e.into_inner()).0[*i] = a;
            }
            done.lock().unwrap_or_else(|e| e.into_inner()).1 += size;
            tell(0.0);
        }
        Ok(())
    };
    std::thread::scope(|s| for _ in 0..brain.hands().min(lots.len()) {
        s.spawn(|| if let Err(e) = work() {
            next.store(lots.len(), Relaxed);
            failed.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(e);
        });
    });
    cx.go_on()?;
    if let Some(e) = failed.into_inner().unwrap_or_else(|e| e.into_inner()) { return Err(e); }
    let got = done.into_inner().unwrap_or_else(|e| e.into_inner()).0;
    if texts.is_empty() { bail!("There are no words to translate in this file") }
    if got.iter().all(Option::is_none) { bail!("The AI on this PC gave no translation that can be used. Try another model") }
    Ok(asks.iter().zip(&plan).map(|(a, p)| {
        if p.is_empty() { return None; }
        let mut o = String::new();
        for (i, before, after) in p { o += before; o += got[*i].as_ref()?; o += after; }
        (!a.strict || signs(&a.text) == signs(&o)).then_some(o)
    }).collect())
}

// ---------- words with a look ----------

/// Words that look alike, or something that comes back as it was.
#[derive(Clone, Debug)]
struct Bit {
    text: String,
    look: usize,
    kept: bool,
}

/// What came back: the words, their look, and which kept bit it is.
type Said = Vec<(String, usize, Option<usize>)>;

/// A paragraph as one text, where what looks different stands in tags.
fn mark(bits: &[Bit]) -> (String, Vec<usize>, usize) {
    let mut long: HashMap<usize, usize> = HashMap::new();
    for b in bits.iter().filter(|b| !b.kept) { *long.entry(b.look).or_default() += b.text.trim().chars().count(); }
    let base = bits.iter().filter(|b| !b.kept).map(|b| b.look).max_by_key(|l| (long[l], std::cmp::Reverse(*l))).unwrap_or(0);
    let plain = |b: &Bit| !b.kept && (b.look == base || !b.text.chars().any(char::is_alphanumeric));
    // a word in every colour is more tags than words
    let many = bits.iter().filter(|b| !plain(b)).count() > 12 && !bits.iter().any(|b| b.kept);
    let (mut o, mut marks) = (String::new(), Vec::new());
    for (i, b) in bits.iter().enumerate() {
        if plain(b) || many { o += &b.text; continue; }
        let core = b.text.trim();
        let at = b.text.len() - b.text.trim_start().len();
        marks.push(i);
        o += &format!("{}<b{n}>{core}</b{n}>{}", &b.text[..at], &b.text[at + core.len()..], n = marks.len());
    }
    (o, marks, base)
}

fn bare(t: &str) -> String {
    let (mut o, mut rest) = (String::new(), t);
    while let Some(i) = rest.find("<b").into_iter().chain(rest.find("</b")).min() {
        o += &rest[..i];
        let inner = rest[i..].trim_start_matches(['<', '/', 'b']);
        match inner.find('>').filter(|e| *e > 0 && inner[..*e].bytes().all(|b| b.is_ascii_digit())) {
            Some(e) => rest = &inner[e + 1..],
            None => { o += &rest[i..i + 2]; rest = &rest[i + 2..]; }
        }
    }
    o + rest
}

/// The way back. Nothing when a kept thing went missing, since then the paragraph is better left alone.
fn unmark(answer: &str, bits: &[Bit], marks: &[usize], base: usize) -> Option<Said> {
    let read = || -> Option<Said> {
        let (mut v, mut rest, mut seen): (Said, _, _) = (Vec::new(), answer, vec![false; marks.len()]);
        let mut from: Vec<Option<usize>> = Vec::new();
        while let Some(i) = rest.find("<b") {
            let n: usize = rest[i + 2..].split('>').next()?.parse().ok()?;
            let b = marks.get(n.checked_sub(1)?)?;
            if std::mem::replace(&mut seen[n - 1], true) { return None; }
            if i > 0 { v.push((rest[..i].into(), base, None)); from.push(None); }
            let inner = &rest[i + format!("<b{n}>").len()..];
            let end = inner.find(&format!("</b{n}>"))?;
            if inner[..end].contains("<b") { return None; }
            v.push(if bits[*b].kept { (bits[*b].text.clone(), bits[*b].look, Some(*b)) } else { (inner[..end].into(), bits[*b].look, None) });
            from.push(Some(*b));
            rest = &inner[end + format!("</b{n}>").len()..];
        }
        if rest.contains("</b") || seen.contains(&false) { return None; }
        if !rest.is_empty() { v.push((rest.into(), base, None)); from.push(None); }
        // a space beside a tag goes back to the words it stood with, so that no line runs out under it
        for i in 1..v.len() {
            let (a, b) = v.split_at_mut(i);
            let (a, b) = (&mut a[i - 1], &mut b[0]);
            match (from[i - 1], from[i]) {
                (Some(k), None) if !bits[k].kept && bits[k].text.ends_with(char::is_whitespace) => { let n = b.0.len() - b.0.trim_start().len(); a.0 += &b.0[..n]; b.0.drain(..n); }
                (None, Some(k)) if !bits[k].kept && bits[k].text.starts_with(char::is_whitespace) => { let n = a.0.trim_end().len(); let t = a.0.split_off(n); b.0.insert_str(0, &t); }
                _ => {}
            }
        }
        Some(v)
    };
    read().or_else(|| (!marks.iter().any(|m| bits[*m].kept)).then(|| vec![(bare(answer), base, None)]))
}

// ---------- files made of tags ----------

enum Bite<'a> {
    Open(&'a str, Range<usize>),
    Close(&'a str, Range<usize>),
    Single(&'a str, Range<usize>),
    Text(Range<usize>),
}

const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];

/// Every tag and every text, with where it stands. Comments and the like are left out.
fn bites(s: &str, html: bool) -> Vec<Bite<'_>> {
    let b = s.as_bytes();
    let (mut v, mut i, mut from) = (Vec::new(), 0, 0);
    let past = |i: usize, end: &str| s[i..].find(end).map_or(s.len(), |e| i + e + end.len());
    while i < b.len() {
        if b[i] != b'<' { i += 1; continue; }
        let next = b.get(i + 1).copied().unwrap_or(0);
        if !(next.is_ascii_alphabetic() || matches!(next, b'/' | b'!' | b'?' | b'_')) { i += 1; continue; }
        if i > from { v.push(Bite::Text(from..i)); }
        let end = match next {
            b'!' if s[i..].starts_with("<!--") => past(i, "-->"),
            b'!' if s[i..].starts_with("<![CDATA[") => past(i, "]]>"),
            b'?' if !html => past(i, "?>"),
            _ => {
                let (mut e, mut q) = (i + 1, 0u8);
                while e < b.len() && (q != 0 || b[e] != b'>') { if q != 0 { if b[e] == q { q = 0; } } else if matches!(b[e], b'"' | b'\'') { q = b[e]; } e += 1; }
                (e + 1).min(b.len())
            }
        };
        if matches!(next, b'!' | b'?') { i = end; from = end; continue; }
        let at = if next == b'/' { i + 2 } else { i + 1 };
        let long = s[at..end].find(|c: char| c.is_whitespace() || matches!(c, '/' | '>')).unwrap_or(end - at);
        let name = &s[at..at + long];
        let low = name.to_ascii_lowercase();
        if next == b'/' {
            v.push(Bite::Close(name, i..end));
        } else if s[i..end].ends_with("/>") && !(html && matches!(low.as_str(), "script" | "style" | "div" | "p" | "a" | "span" | "title")) || html && VOID.contains(&low.as_str()) {
            v.push(Bite::Single(name, i..end));
        } else {
            v.push(Bite::Open(name, i..end));
            // what stands in these is no text of the page
            if html && matches!(low.as_str(), "script" | "style") {
                let close = format!("</{low}");
                let to = b[end..].windows(close.len()).position(|w| w.eq_ignore_ascii_case(close.as_bytes())).map_or(s.len(), |e| end + e);
                i = to;
                from = to;
                continue;
            }
        }
        i = end;
        from = end;
    }
    if from < b.len() { v.push(Bite::Text(from..b.len())); }
    v
}

/// Where the value of an attribute stands, without its quotes.
fn attr(s: &str, tag: &Range<usize>, name: &str) -> Option<Range<usize>> {
    let b = s.as_bytes();
    let mut i = tag.start + 1;
    while i < tag.end && !b[i].is_ascii_whitespace() { i += 1; }
    while i < tag.end {
        while i < tag.end && (b[i].is_ascii_whitespace() || b[i] == b'/') { i += 1; }
        let n = i;
        while i < tag.end && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>') { i += 1; }
        let is = &s[n..i];
        while i < tag.end && b[i].is_ascii_whitespace() { i += 1; }
        if b.get(i) != Some(&b'=') { if i == n { i += 1; } continue; }
        i += 1;
        while i < tag.end && b[i].is_ascii_whitespace() { i += 1; }
        let r = match b.get(i) {
            Some(q @ (b'"' | b'\'')) => { let e = s[i + 1..tag.end].find(*q as char).map_or(tag.end, |e| i + 1 + e); let r = i + 1..e; i = e + 1; r }
            _ => { let e = s[i..tag.end].find(|c: char| c.is_whitespace() || c == '>').map_or(tag.end, |e| i + e); let r = i..e; i = e; r }
        };
        if is.eq_ignore_ascii_case(name) { return Some(r); }
    }
    None
}

type Edits = Vec<(Range<usize>, String)>;

fn apply(s: &str, mut e: Edits) -> String {
    e.sort_by_key(|e| (e.0.start, e.0.end));
    let (mut o, mut at) = (String::with_capacity(s.len() + s.len() / 4), 0);
    for (r, t) in e {
        if r.start < at { continue; }
        o += &s[at..r.start];
        o += &t;
        at = r.end;
    }
    o + &s[at..]
}

/// Something in a file that is translated as one.
struct Piece {
    bits: Vec<Bit>,
    strict: bool,
    /// Puts the new words where the old ones were.
    put: Box<dyn Fn(&Said, &mut Edits)>,
}

/// All the words of one value, such as an attribute.
fn single(at: Range<usize>, t: String, escape: bool) -> Piece {
    Piece { bits: vec![Bit { text: t, look: 0, kept: false }], strict: false, put: Box::new(move |s, e| { let t = join(s); e.push((at.clone(), if escape { esc(&t) } else { t })); }) }
}
fn join(s: &Said) -> String {
    s.iter().map(|s| s.0.as_str()).collect()
}

// ---------- Word, PowerPoint and Excel ----------

#[derive(Default, Clone)]
struct RunAt {
    at: Range<usize>,
    props: Option<Range<usize>>,
    kids: usize,
    /// The link around it.
    link: Option<usize>,
}
struct Words {
    open: Range<usize>,
    at: Range<usize>,
    run: Option<usize>,
    /// The first thing in its run.
    first: bool,
}

/// How the words of a run look, without what says nothing about it, such as the language for the spelling.
fn look_of(props: &str) -> String {
    let mut o = String::new();
    for b in bites(props, false) {
        let (Bite::Open(n, r) | Bite::Single(n, r)) = b else { continue };
        let n = n.rsplit(':').next().unwrap_or(n);
        if matches!(n, "lang" | "noProof" | "rtl" | "bCs" | "iCs" | "szCs" | "kern" | "webHidden") { continue; }
        let mut t = props[r].to_string();
        for a in ["lang", "altLang", "dirty", "err", "smtClean", "noProof", "smtId"] {
            while let Some(v) = attr(&t, &(0..t.len()), a) {
                let from = t[..v.start].rfind(char::is_whitespace).unwrap_or(v.start);
                t.replace_range(from..(v.end + 1).min(t.len()), "");
            }
        }
        o += &t.split_whitespace().collect::<Vec<_>>().join(" ").replace(" />", "/>").replace(" >", ">");
    }
    if matches!(o.as_str(), "<w:rPr>" | "<a:rPr>" | "<rPr>" | "<w:rPr/>" | "<a:rPr/>" | "<rPr/>") { String::new() } else { o }
}

/// The name of a style for lines of code.
fn coded(style: &str) -> bool {
    let s = style.to_lowercase();
    ["code", "preformatted", "verbatim"].iter().any(|n| s.contains(n))
}

/// The `w:val` of the first tag with this name.
fn attr_in<'a>(props: &'a str, tag: &str) -> &'a str {
    bites(props, false).into_iter().find_map(|b| match b { Bite::Single(n, r) if n == tag => attr(props, &r, "w:val"), _ => None }).map_or("", |r| &props[r])
}

/// Written in a font for code. Courier is for letters too, so it only counts between other words.
fn typed(props: &str) -> (bool, bool) {
    let has = |n: &[&str]| n.iter().any(|n| props.contains(n));
    let style = attr_in(props, "w:rStyle").to_lowercase();
    (["code", "verbatim", "keyboard"].iter().any(|n| style.contains(n)) || has(&["Consolas", " Mono", "Menlo", "Monaco", "Cascadia Code", "Source Code", "Fira Code"]), has(&["Courier"]))
}

/// The properties of a run for a script that goes from right to left, where Word looks at other ones.
fn leftward(props: &str) -> String {
    let mut p = props.to_string();
    if p.is_empty() { return "<w:rPr><w:rtl/></w:rPr>".into(); }
    if p.contains("<w:rtl") { return p; }
    if p.contains("<w:b/>") && !p.contains("<w:bCs") { p = p.replacen("<w:b/>", "<w:b/><w:bCs/>", 1); }
    if p.contains("<w:i/>") && !p.contains("<w:iCs") { p = p.replacen("<w:i/>", "<w:i/><w:iCs/>", 1); }
    if let Some(i) = p.find("<w:sz ").filter(|_| !p.contains("<w:szCs")) {
        if let Some(e) = p[i..].find("/>") { let s = p[i..i + e + 2].replacen("<w:sz ", "<w:szCs ", 1); p.insert_str(i + e + 2, &s); }
    }
    // it has a place of its own in the order Word wants
    let at = ["<w:cs/>", "<w:em ", "<w:lang", "<w:eastAsianLayout", "<w:specVanish", "<w:oMath", "</w:rPr>"].iter().filter_map(|n| p.find(n)).min().unwrap_or(p.len());
    p.insert_str(at, "<w:rtl/>");
    p
}

/// The paragraphs of a part of a Word file (`w:`), of a slide or a drawing (`a:`), or the cells of a table (no letter).
fn office(s: &str, p: &str, to: &Language, keep: &[String]) -> Vec<Piece> {
    let n = |k: &str| if p.is_empty() { k.to_string() } else { format!("{p}:{k}") };
    let (r, t, props) = (n("r"), n("t"), n("rPr"));
    let mut runs: Vec<RunAt> = Vec::new();
    let mut links: Vec<Range<usize>> = Vec::new();
    let mut out: Vec<Vec<Words>> = vec![vec![]];
    let (mut run, mut link, mut words, mut skip): (Option<usize>, Option<usize>, Option<Range<usize>>, Option<(String, usize)>) = (None, None, None, None);
    let mut code = false;
    for b in bites(s, false) {
        let (name, at, kind) = match b { Bite::Open(n, r) => (n, r, 0), Bite::Close(n, r) => (n, r, 1), Bite::Single(n, r) => (n, r, 2), Bite::Text(at) => {
            if let (Some(open), None, false) = (&words, &skip, code) {
                let first = run.is_none_or(|r: usize| runs[r].kids == 1);
                if let Some(v) = out.last_mut() { v.push(Words { open: open.clone(), at, run, first }); }
            }
            continue;
        } };
        // properties, numbers of pages and how to say a word in Japanese are not for reading
        if let Some((n, d)) = &mut skip {
            if name == n { match kind { 0 => *d += 1, 1 => *d -= 1, _ => {} } }
            if *d == 0 {
                if name == props { if let Some(r) = run { if let Some(p) = &mut runs[r].props { p.end = at.end; } } }
                skip = None;
            }
            continue;
        }
        let local = name.rsplit(':').next().unwrap_or(name);
        if name == props {
            if kind == 2 { if let Some(r) = run { runs[r].props.get_or_insert(at); } continue; }
            if kind == 0 { if let Some(r) = run { runs[r].props.get_or_insert(at); } skip = Some((name.into(), 1)); }
            continue;
        }
        if kind == 0 && matches!(local, "fld" | "rPh" | "phoneticPr" | "delText" | "instrText" | "del" | "moveFrom") {
            skip = Some((name.into(), 1));
            out.push(vec![]);
            continue;
        }
        if name == t {
            match kind { 0 => { words = Some(at); if let Some(r) = run { runs[r].kids += 1; } } 1 => words = None, _ => {} }
            continue;
        }
        if name == r {
            match kind {
                0 => { runs.push(RunAt { at, link, ..Default::default() }); run = Some(runs.len() - 1); }
                1 => { if let Some(r) = run { runs[r].at.end = at.end; } run = None; }
                _ => {}
            }
            continue;
        }
        match (local, kind) {
            ("hyperlink", 0) => { links.push(at); link = Some(links.len() - 1); continue; }
            ("hyperlink", 1) => { if let Some(l) = link { links[l].end = at.end; } link = None; continue; }
            ("proofErr" | "bookmarkStart" | "bookmarkEnd" | "commentRangeStart" | "commentRangeEnd" | "lastRenderedPageBreak" | "smartTag" | "smartTagPr" | "ins" | "permStart" | "permEnd", _) => continue,
            _ => {}
        }
        match (local, kind) {
            ("pStyle", 2) => code = attr(s, &at, "w:val").is_some_and(|r| coded(&s[r])),
            ("p", 1) => code = false,
            _ => {}
        }
        // anything else, such as a tab, a picture or the end of the paragraph, comes between
        if let Some(r) = run { if kind != 1 { runs[r].kids += 1; } }
        if out.last().is_some_and(|v| !v.is_empty()) { out.push(vec![]); }
    }
    let word = p == "w";
    let mut v = Vec::new();
    for w in out.into_iter().filter(|w| !w.is_empty()) {
        // the same look has the same number
        let mut looks: Vec<(String, Option<usize>, String, String)> = Vec::new();
        let mut bits: Vec<Bit> = Vec::new();
        let mut alone = true;
        let fonts: Vec<(bool, bool)> = w.iter().map(|x| x.run.and_then(|r| runs[r].props.clone()).map_or((false, false), |p| typed(&s[p]))).collect();
        let plain = fonts.iter().zip(&w).any(|(f, x)| !f.0 && !f.1 && !s[x.at.clone()].trim().is_empty());
        for (x, font) in w.iter().zip(&fonts) {
            let (raw, l) = x.run.map_or((String::new(), None), |r| (runs[r].props.clone().map_or(String::new(), |p| s[p].to_string()), runs[r].link));
            let mut key = look_of(&raw);
            if let Some(l) = l { key = format!("{l} {key}"); }
            let raw = if word && to.leftward() { leftward(&raw) } else { raw };
            alone &= x.run.is_some();
            let look = looks.iter().position(|k| k.0 == key).unwrap_or_else(|| {
                looks.push((key, l, format!("<{r}>{raw}<{t}{}>", if p == "a" { "" } else { " xml:space=\"preserve\"" }), format!("</{t}></{r}>")));
                looks.len() - 1
            });
            let text = unescape(&s[x.at.clone()], false);
            let kept = (font.0 || font.1 && plain) && !text.trim().is_empty();
            match bits.last_mut().filter(|b| b.look == look && b.kept == kept) { Some(b) => b.text += &text, None => bits.push(Bit { text, look, kept }) }
        }
        let whole: String = bits.iter().map(|b| b.text.as_str()).collect();
        if keep.iter().any(|k| *k == whole) { continue; }
        // new runs stand in front of the first old one, or behind it when it holds something else too
        let first = w[0].run.map(|r| (runs[r].clone(), w[0].first));
        let at = first.as_ref().and_then(|(r, f)| match (f, r.link) {
            (true, Some(l)) => runs.iter().find(|x| x.link == Some(l)).filter(|x| x.at == r.at).map(|_| links[l].start),
            (true, None) => Some(r.at.start),
            (false, None) => Some(r.at.end),
            _ => None,
        }).filter(|_| alone);
        // a run with nothing but these words goes, others lose their words
        let mut old: Vec<Range<usize>> = w.iter().map(|x| match x.run { Some(r) if runs[r].kids == 1 => runs[r].at.clone(), _ => x.at.clone() }).collect();
        // so does a link that held nothing else
        let tags: HashMap<usize, (String, String)> = looks.iter().filter_map(|l| l.1).map(|l| {
            let t = &s[links[l].start..];
            (l, (t[..t.find('>').map_or(0, |e| e + 1)].to_string(), format!("</{}>", n("hyperlink"))))
        }).collect();
        for (l, t) in &tags {
            let inside: usize = w.iter().zip(&old).filter(|(x, o)| x.run.is_some_and(|r| runs[r].link == Some(*l) && runs[r].at == **o)).map(|(_, o)| o.len()).sum();
            if inside + t.0.len() + t.1.len() == links[*l].len() { old.push(links[*l].clone()); }
        }
        let nodes: Vec<(Range<usize>, Range<usize>)> = w.iter().map(|x| (x.open.clone(), x.at.clone())).collect();
        let turn = word && to.leftward();
        let keeps = p != "a" && !s[w[0].open.clone()].contains("xml:space");
        let one = bits.len() == 1;
        v.push(Piece { bits, strict: false, put: Box::new(move |said, e| {
            if let Some(at) = at.filter(|_| !one || turn) {
                let (mut o, mut now) = (String::new(), None);
                for x in said.iter().filter(|x| !x.0.is_empty()) {
                    let l = &looks[x.1];
                    if l.1 != now {
                        if let Some(l) = now { o += &tags[&l].1; }
                        if let Some(l) = l.1 { o += &tags[&l].0; }
                        now = l.1;
                    }
                    o += &format!("{}{}{}", l.2, esc(&x.0), l.3);
                }
                if let Some(l) = now { o += &tags[&l].1; }
                e.push((at..at, o));
                e.extend(old.iter().map(|r| (r.clone(), String::new())));
                return;
            }
            if keeps { e.push((nodes[0].0.end - 1..nodes[0].0.end - 1, " xml:space=\"preserve\"".into())); }
            e.push((nodes[0].1.clone(), esc(&join(said))));
            e.extend(nodes[1..].iter().map(|n| (n.1.clone(), String::new())));
        }) });
    }
    v
}

/// Paragraphs from right to left.
fn turn_round(s: &str, p: &str) -> String {
    const BEFORE: &[&str] = &["pStyle", "keepNext", "keepLines", "pageBreakBefore", "framePr", "widowControl", "numPr", "suppressLineNumbers", "pBdr", "shd", "tabs", "suppressAutoHyphens", "kinsoku", "wordWrap", "overflowPunct", "topLinePunct", "autoSpaceDE", "autoSpaceDN"];
    let all = bites(s, false);
    let (para, props, table) = (format!("{p}:p"), format!("{p}:pPr"), format!("{p}:tblPr"));
    let mut e: Edits = Vec::new();
    for (i, b) in all.iter().enumerate() {
        // the first column of a table stands on the right as well
        match b {
            Bite::Open(n, r) | Bite::Single(n, r) if p == "a" && *n == table => { if attr(s, r, "rtl").is_none() { let k = r.start + 1 + n.len(); e.push((k..k, " rtl=\"1\"".into())); } continue; }
            Bite::Single(n, r) if *n == table => { e.push((r.clone(), format!("<{table}><w:bidiVisual/></{table}>"))); continue; }
            Bite::Open(n, r) if *n == table => {
                let mut to = r.end;
                for b in &all[i + 1..] { match b { Bite::Single(n, r) if matches!(*n, "w:tblStyle" | "w:tblpPr" | "w:tblOverlap") => to = r.end, Bite::Single(n, _) if *n == "w:bidiVisual" => { to = 0; break; } _ => break } }
                if to > 0 { e.push((to..to, "<w:bidiVisual/>".into())); }
                continue;
            }
            _ => {}
        }
        let Bite::Open(n, at) = b else { continue };
        if *n != para { continue; }
        if p == "w" { if let Some(Bite::Single(n, r)) = all.get(i + 2) { if *n == "w:pStyle" && attr(s, r, "w:val").is_some_and(|r| coded(&s[r])) { continue; } } }
        match all.get(i + 1) {
            Some(Bite::Open(n, r) | Bite::Single(n, r)) if *n == props && p == "a" => if attr(s, r, "rtl").is_none() {
                let k = r.start + 1 + n.len();
                e.push((k..k, " rtl=\"1\"".into()));
                if attr(s, r, "algn").is_none() { e.push((k..k, " algn=\"r\"".into())); }
            },
            Some(Bite::Single(n, r)) if *n == props => e.push((r.clone(), format!("<{props}><w:bidi/></{props}>"))),
            Some(Bite::Open(n, r)) if *n == props => {
                let (mut deep, mut to) = (0, r.end);
                for b in &all[i + 2..] {
                    let (n, r, k) = match b { Bite::Open(n, r) => (*n, r, 1), Bite::Close(n, r) => (*n, r, -1), Bite::Single(n, r) => (*n, r, 0), Bite::Text(_) => continue };
                    if deep == 0 && (k == -1 || !BEFORE.contains(&n.trim_start_matches("w:"))) { if n == "w:bidi" { to = 0; } break; }
                    deep += k;
                    if deep == 0 { to = r.end; }
                }
                if to > 0 { e.push((to..to, "<w:bidi/>".into())); }
            }
            _ => e.push((at.end..at.end, if p == "a" { "<a:pPr algn=\"r\" rtl=\"1\"/>".into() } else { format!("<{props}><w:bidi/></{props}>") })),
        }
    }
    apply(s, e)
}

// ---------- web pages, e-books and OpenDocument ----------

struct Tag {
    name: String,
    open: Range<usize>,
    end: usize,
    text: bool,
}
struct Leaf {
    at: Range<usize>,
    text: String,
    chain: Vec<usize>,
    kept: bool,
}

/// The names of the styles that code has in an OpenDocument file.
fn typed_styles(s: &str) -> Vec<String> {
    let (mut v, mut now) = (Vec::new(), String::new());
    for b in bites(s, false) {
        let (Bite::Open(n, r) | Bite::Single(n, r)) = b else { continue };
        let get = |k: &str| attr(s, &r, k).map_or("", |r| &s[r]);
        match n {
            "style:style" => { now = get("style:name").into(); if coded(get("style:parent-style-name")) { v.push(now.clone()); } }
            "style:text-properties" if !now.is_empty() => { let (a, b) = typed(&s[r.clone()]); if a || b { v.push(now.clone()); } }
            _ => {}
        }
    }
    v
}

/// An OpenDocument file read from right to left.
fn turn_styles(s: &str) -> String {
    let all = bites(s, false);
    let mut e: Edits = Vec::new();
    let (mut root, mut family, mut way) = (false, "", "rl-tb");
    for (i, b) in all.iter().enumerate() {
        let (Bite::Open(n, r) | Bite::Single(n, r)) = b else { continue };
        let get = |k: &str| attr(s, r, k).map_or("", |r| &s[r]);
        match *n {
            "style:default-style" | "style:style" => {
                family = get("style:family");
                root = !(*n == "style:style" && !get("style:parent-style-name").is_empty());
                // code is read as ever
                way = if coded(get("style:name")) { root = true; "lr-tb" } else { "rl-tb" };
                // a style without a word about paragraphs gets one
                let inside = matches!(all.get(i + 1), Some(Bite::Open(n, _) | Bite::Single(n, _)) if *n == "style:paragraph-properties");
                if root && family == "paragraph" && !inside && matches!(b, Bite::Open(..)) { e.push((r.end..r.end, format!("<style:paragraph-properties style:writing-mode=\"{way}\"/>"))); }
                if root && family == "paragraph" && matches!(b, Bite::Single(..)) { e.push((r.end - 2..r.end, format!("><style:paragraph-properties style:writing-mode=\"{way}\"/></{n}>"))); }
            }
            "style:paragraph-properties" | "style:table-properties" | "style:page-layout-properties" => {
                if let Some(r) = attr(s, r, "style:writing-mode") { e.push((r, way.into())); }
                else if *n != "style:paragraph-properties" || root && family == "paragraph" { let k = r.start + 1 + n.len(); e.push((k..k, format!(" style:writing-mode=\"{way}\""))); }
            }
            _ => {}
        }
    }
    apply(s, e)
}

/// Text with tags in the middle of it. In a page most tags end a paragraph, and only a few stand inside one.
fn mixed(s: &str, html: bool, open: bool, typed_in: &[String]) -> Vec<Piece> {
    const INLINE: &[&str] = &["a", "abbr", "b", "bdi", "bdo", "big", "cite", "del", "dfn", "em", "font", "i", "ins", "mark", "q", "s", "small", "span", "strike", "strong", "sub", "sup", "time", "u", "emphasis", "strikethrough"];
    let within = |n: &str| if open { matches!(n, "text:span" | "text:a") } else { INLINE.contains(&n) };
    let quiet = |n: &str| if open { n.starts_with("text:bookmark") || n.starts_with("text:reference-mark") || n.starts_with("text:change") || n == "text:soft-page-break" } else { n == "wbr" };
    let atom = |n: &str| matches!(n, "code" | "kbd" | "samp" | "var" | "tt");
    let never = |n: &str| matches!(n, "pre" | "script" | "style" | "svg" | "math" | "textarea" | "noscript" | "binary" | "description" | "metadata") || n == "head" && !html;
    let still = |at: &Range<usize>| attr(s, at, "translate").is_some_and(|r| s[r].eq_ignore_ascii_case("no")) || attr(s, at, "class").is_some_and(|r| s[r].split_whitespace().any(|c| c == "notranslate"));
    let all = bites(s, html);
    let code = |at: &Range<usize>| attr(s, at, "text:style-name").is_some_and(|r| coded(&s[r.clone()]) || typed_in.iter().any(|t| *t == s[r.clone()]));
    let mut tags: Vec<Tag> = Vec::new();
    let mut chain: Vec<usize> = Vec::new();
    // how much of the chain was open before the paragraph began, and how many paragraphs of a document are open
    let (mut outer, mut para) = (0, 0);
    let mut leaves: Vec<Vec<Leaf>> = vec![vec![]];
    let mut v: Vec<Piece> = Vec::new();
    let mut i = 0;
    while i < all.len() {
        let (name, at, kind) = match &all[i] {
            Bite::Text(r) => {
                if !open || para > 0 {
                    for t in &chain { tags[*t].text = true; }
                    let raw = unescape(&s[r.clone()], html);
                    let mut t = String::new();
                    for c in raw.chars() { if matches!(c, ' ' | '\n' | '\r' | '\t') { if !t.ends_with(' ') { t.push(' '); } } else { t.push(c); } }
                    if let Some(l) = leaves.last_mut() { l.push(Leaf { at: r.clone(), text: t, chain: chain[outer..].to_vec(), kept: false }); }
                }
                i += 1;
                continue;
            }
            Bite::Open(n, r) => (n.to_ascii_lowercase(), r.clone(), 0),
            Bite::Close(n, r) => (n.to_ascii_lowercase(), r.clone(), 1),
            Bite::Single(n, r) => (n.to_ascii_lowercase(), r.clone(), 2),
        };
        if !open && kind != 1 {
            for a in ["alt", "title", "placeholder", "aria-label"] { if let Some(r) = attr(s, &at, a) { v.push(single(r.clone(), unescape(&s[r], html), true)); } }
            let is = |a: &str, of: &[&str]| attr(s, &at, a).is_some_and(|r| of.iter().any(|o| s[r.clone()].eq_ignore_ascii_case(o)));
            if name == "meta" && (is("name", &["description", "twitter:title", "twitter:description"]) || is("property", &["og:title", "og:description"])) { if let Some(r) = attr(s, &at, "content") { v.push(single(r.clone(), unescape(&s[r], html), true)); } }
            if name == "input" && is("type", &["submit", "button", "reset"]) { if let Some(r) = attr(s, &at, "value") { v.push(single(r.clone(), unescape(&s[r], html), true)); } }
        }
        if kind == 0 && (if open { matches!(name.as_str(), "text:p" | "text:span") && code(&at) } else { atom(&name) || never(&name) || still(&at) }) {
            // to its end, whatever is inside
            let (mut d, mut k) = (1, i + 1);
            while k < all.len() {
                match &all[k] { Bite::Open(n, _) if n.eq_ignore_ascii_case(&name) => d += 1, Bite::Close(n, _) if n.eq_ignore_ascii_case(&name) => { d -= 1; if d == 0 { break; } } _ => {} }
                k += 1;
            }
            let end = match all.get(k) { Some(Bite::Close(_, r)) => r.end, _ => s.len() };
            if atom(&name) || within(&name) {
                let t: String = all[i + 1..k.min(all.len())].iter().filter_map(|b| match b { Bite::Text(r) => Some(unescape(&s[r.clone()], html)), _ => None }).collect();
                for t in &chain { tags[*t].text = true; }
                if let Some(l) = leaves.last_mut() { l.push(Leaf { at: at.start..end, text: t.split_whitespace().collect::<Vec<_>>().join(" "), chain: chain[outer..].to_vec(), kept: true }); }
            } else {
                leaves.push(vec![]);
                outer = chain.len();
            }
            i = k + 1;
            continue;
        }
        i += 1;
        if quiet(&name) { if kind == 2 { tags.push(Tag { name, open: at.clone(), end: at.end, text: false }); } continue; }
        if within(&name) {
            match kind {
                0 => { tags.push(Tag { name, open: at, end: 0, text: false }); chain.push(tags.len() - 1); }
                1 => if let Some(k) = chain.iter().rposition(|t| tags[*t].name == name) {
                    tags[chain[k]].end = at.end;
                    // one that was open before this paragraph ends it
                    if k < outer { leaves.push(vec![]); }
                    chain.remove(k);
                    outer = if k < outer { chain.len() } else { outer };
                },
                _ => {}
            }
            continue;
        }
        if open && matches!(name.as_str(), "text:p" | "text:h") { match kind { 0 => para += 1, 1 => para -= 1, _ => {} } }
        leaves.push(vec![]);
        outer = chain.len();
    }
    for mut l in leaves {
        // the space at both ends stays in the file as it is
        while l.first().is_some_and(|x| !x.kept && x.text.trim().is_empty()) { l.remove(0); }
        while l.last().is_some_and(|x| !x.kept && x.text.trim().is_empty()) { l.pop(); }
        if l.is_empty() || l.iter().any(|x| x.chain.iter().any(|t| tags[*t].end == 0)) { continue; }
        let same = (0..).take_while(|k| l[0].chain.get(*k).is_some_and(|t| l.iter().all(|x| x.chain.get(*k) == Some(t)))).count();
        let from = l[0].chain.get(same).map_or(l[0].at.start, |t| tags[*t].open.start);
        let last = &l[l.len() - 1];
        let to = last.chain.get(same).map_or(last.at.end, |t| tags[*t].end);
        // places to jump to have no words, but links lead there
        let (mut empty, mut past) = (String::new(), from);
        for t in &tags { if !t.text && t.open.start >= past && t.end <= to && t.end > 0 { empty += &s[t.open.start..t.end]; past = t.end; } }
        let (mut looks, mut bits): (Vec<Vec<usize>>, Vec<Bit>) = (Vec::new(), Vec::new());
        let mut kept: HashMap<usize, String> = HashMap::new();
        let mut names: HashMap<usize, (String, String)> = HashMap::new();
        for x in &l {
            let look = x.chain[same..].to_vec();
            for t in &look { names.entry(*t).or_insert_with(|| (s[tags[*t].open.clone()].to_string(), format!("</{}>", &s[tags[*t].open.start + 1..][..tags[*t].name.len()]))); }
            let k = looks.iter().position(|k| *k == look).unwrap_or_else(|| { looks.push(look); looks.len() - 1 });
            if x.kept { kept.insert(bits.len(), s[x.at.clone()].to_string()); }
            match bits.last_mut().filter(|b| b.look == k && !b.kept && !x.kept) { Some(b) => b.text += &x.text, None => bits.push(Bit { text: x.text.clone(), look: k, kept: x.kept }) }
        }
        if !bits.iter().any(|b| !b.kept && worth(&b.text)) { continue; }
        v.push(Piece { bits, strict: false, put: Box::new(move |said, e| {
            let mut o = empty.clone();
            let mut now: &[usize] = &[];
            for x in said.iter().filter(|x| !x.0.is_empty()) {
                let l = &looks[x.1];
                let n = now.iter().zip(l).take_while(|(a, b)| a == b).count();
                now[n..].iter().rev().for_each(|t| o += &names[t].1);
                l[n..].iter().for_each(|t| o += &names[t].0);
                now = l;
                match x.2.and_then(|k| kept.get(&k)) { Some(k) => o += k, None => o += &esc(&x.0) }
            }
            now.iter().rev().for_each(|t| o += &names[t].1);
            e.push((from..to, o));
        }) });
    }
    v
}

/// The language a page says it is in, and the way it is read.
fn page_language(s: &str, to: &Language) -> String {
    let Some(at) = bites(s, true).into_iter().find_map(|b| match b { Bite::Open(n, r) if n.eq_ignore_ascii_case("html") => Some(r), _ => None }) else { return s.into() };
    let mut e: Edits = Vec::new();
    let end = at.end - 1;
    let mut found = false;
    for a in ["lang", "xml:lang"] { if let Some(r) = attr(s, &at, a) { e.push((r, to.0.into())); found = true; } }
    if !found { e.push((end..end, format!(" lang=\"{}\"", to.0))); }
    let way = if to.leftward() { "rtl" } else { "ltr" };
    match attr(s, &at, "dir") { Some(r) => e.push((r, way.into())), None if to.leftward() => e.push((end..end, " dir=\"rtl\"".into())), None => {} }
    apply(s, e)
}

// ---------- lines ----------

/// A new text over as many lines as the old one had, none much longer than the others.
fn wrap(t: &str, lines: usize, dense: bool) -> Vec<String> {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = t.chars().count();
    if lines < 2 || n < if dense { 14 } else { 34 } { return vec![t]; }
    if dense && !t.contains(' ') {
        let c: Vec<char> = t.chars().collect();
        let each = n.div_ceil(lines);
        return c.chunks(each).map(|c| c.iter().collect()).collect();
    }
    let (mut v, mut now, mut left) = (Vec::<String>::new(), String::new(), n);
    for w in t.split(' ') {
        let aim = left as f32 / (lines - v.len()) as f32;
        let (a, b) = (now.chars().count(), w.chars().count() + 1);
        if !now.is_empty() && v.len() + 1 < lines && (a + b) as f32 - aim > aim - a as f32 { left = left.saturating_sub(a + 1); v.push(std::mem::take(&mut now)); }
        if !now.is_empty() { now.push(' '); }
        now += w;
    }
    v.push(now);
    v
}

/// The lines of a film, joined as sentences are. People who talk to each other keep a line each.
fn spoken(s: &str, lines: &[Range<usize>], brk: &'static str, dense: bool) -> Vec<Piece> {
    let talk = lines.len() > 1 && lines.iter().filter(|l| s[(*l).clone()].trim_start().starts_with(['-', '–', '—'])).count() > 1;
    if talk {
        return lines.iter().map(|l| {
            let t = &s[l.clone()];
            let at = l.start + t.len() - t.trim_start_matches(['-', '–', '—', ' ', '\u{a0}']).len();
            single(at..l.end, s[at..l.end].to_string(), false)
        }).collect();
    }
    let Some((first, last)) = lines.first().zip(lines.last()) else { return vec![] };
    let at = first.start..last.end;
    let n = lines.len();
    let t = lines.iter().map(|l| s[l.clone()].trim()).collect::<Vec<_>>().join(" ");
    vec![Piece { bits: vec![Bit { text: t, look: 0, kept: false }], strict: false, put: Box::new(move |s, e| e.push((at.clone(), wrap(&join(s), n, dense).join(brk)))) }]
}

/// Where each line stands, without its end.
fn lines(s: &str) -> Vec<Range<usize>> {
    let mut at = 0;
    s.split_inclusive('\n').map(|l| { let r = at..at + l.trim_end_matches(['\n', '\r']).len(); at += l.len(); r }).collect()
}

fn subtitles(s: &str, ext: &str, dense: bool) -> Vec<Piece> {
    let all = lines(s);
    let mut v = Vec::new();
    if matches!(ext, "ass" | "ssa") {
        for l in all {
            let t = &s[l.clone()];
            if !t.starts_with("Dialogue:") { continue; }
            let Some(at) = t.match_indices(',').nth(8).map(|c| l.start + c.0 + 1) else { continue };
            let mut from = at;
            while s[from..l.end].starts_with('{') { match s[from..l.end].find('}') { Some(e) => from += e + 1, None => break } }
            // shapes are drawn with numbers
            if s[at..from].contains("\\p1") || s[at..from].contains("\\p2") || s[from..l.end].contains("\\p1") { continue; }
            let (mut parts, mut k) = (Vec::new(), from);
            for (i, _) in s[from..l.end].match_indices("\\N") { parts.push(k..from + i); k = from + i + 2; }
            parts.push(k..l.end);
            v.extend(spoken(s, &parts, "\\N", dense));
        }
        return v;
    }
    if ext == "lrc" {
        for l in all {
            let mut from = l.start;
            while s[from..l.end].starts_with('[') { match s[from..l.end].find(']') { Some(e) => from += e + 1, None => break } }
            // [ar:Someone] says who sings
            if from > l.start && from < l.end { v.push(single(from..l.end, s[from..l.end].to_string(), false)); }
        }
        return v;
    }
    let mut i = 0;
    while i < all.len() {
        if !s[all[i].clone()].contains("-->") { i += 1; continue; }
        let from = i + 1;
        i = from;
        while i < all.len() && !s[all[i].clone()].trim().is_empty() && !s[all[i].clone()].contains("-->") { i += 1; }
        v.extend(spoken(s, &all[from..i], "\n", dense));
    }
    v
}

/// The marks before the words of a line: `> `, `- `, `12. `, `[x] `, `## `.
fn marker(l: &str) -> usize {
    let mut at = l.len() - l.trim_start().len();
    loop {
        let r = &l[at..];
        let n = r.bytes().take_while(u8::is_ascii_digit).count();
        let h = r.bytes().take_while(|b| *b == b'#').count();
        let long = if r.starts_with('>') { 1 } else if (1..=6).contains(&h) && r[h..].starts_with(' ') { h + 1 } else if ["- ", "* ", "+ ", "• "].iter().any(|m| r.starts_with(m)) { r.find(' ').unwrap_or(0) + 1 } else if ["[ ] ", "[x] ", "[X] "].iter().any(|m| r.starts_with(m)) { 4 } else if let Some(e) = r.strip_prefix("[^").and_then(|t| t.find("]: ")).filter(|e| *e < 40) { e + 5 } else if (1..=4).contains(&n) && (r[n..].starts_with(". ") || r[n..].starts_with(") ")) { n + 2 } else { return at };
        at += long;
        at += l[at..].len() - l[at..].trim_start().len();
    }
}

fn markdown(s: &str) -> Vec<Piece> {
    let all = lines(s);
    let get = |i: usize| all.get(i).map_or("", |r: &Range<usize>| &s[r.clone()]);
    let mut v = Vec::new();
    let mut i = 0;
    // what stands above the text, between two lines of dashes
    if get(0).trim_end() == "---" {
        if let Some(e) = (1..all.len()).find(|i| matches!(get(*i).trim_end(), "---" | "...")) {
            for k in 1..e {
                let Some((name, t)) = get(k).split_once(": ") else { continue };
                let core = t.trim().trim_matches(['"', '\'']);
                if !matches!(name, "title" | "subtitle" | "description" | "summary" | "excerpt") || core.is_empty() || core.starts_with(['|', '>', '[', '{', '&', '*']) { continue; }
                let at = all[k].start + name.len() + 2 + t.find(core).unwrap_or(0);
                // a colon would end the value where no quotes are around it
                let bare = !t.trim().starts_with(['"', '\'']);
                let quote = t.trim().chars().next().unwrap_or(' ');
                let long = core.len();
                v.push(Piece { bits: vec![Bit { text: core.into(), look: 0, kept: false }], strict: true, put: Box::new(move |s, e| {
                    let t = join(s);
                    let odd = bare && (t.contains(": ") || t.contains(" #") || t.starts_with(['"', '\'', '[', '{', '*', '&', '!', '%', '@', '`']));
                    e.push((at..at + long, if odd { format!("\"{}\"", t.replace('"', "\\\"")) } else if quote == '"' { t.replace('"', "\\\"") } else if quote == '\'' { t.replace('\'', "''") } else { t }));
                }) });
            }
            i = e + 1;
        }
    }
    let fence = |l: &str| ["```", "~~~"].into_iter().find(|f| l[marker(l)..].starts_with(f));
    let table = |l: &str| l.trim_start().starts_with('|');
    let alone = |l: &str| { let t = l.trim(); t.is_empty() || t.chars().all(|c| matches!(c, '-' | '=' | '*' | '_' | ' ' | '|' | ':')) || t.starts_with('<') && t.ends_with('>') && !bites(t, true).iter().any(|b| matches!(b, Bite::Text(_))) || t.starts_with('[') && !t.starts_with("[^") && t.contains("]: ") };
    let mut listed = false;
    while i < all.len() {
        let l = get(i);
        if let Some(f) = fence(l) { listed &= l.starts_with(' '); i += 1; while i < all.len() && !get(i).trim_start().trim_start_matches('>').trim_start().starts_with(f) { i += 1; } i += 1; continue; }
        if alone(l) { i += 1; continue; }
        if table(l) {
            listed &= l.starts_with(' ');
            let r = all[i].clone();
            let (mut from, mut code) = (r.start, false);
            let mut cells = Vec::new();
            for (k, c) in l.char_indices() { match c { '`' => code = !code, '|' if !code && !l[..k].ends_with('\\') => { cells.push(from..r.start + k); from = r.start + k + 1; } _ => {} } }
            cells.push(from..r.end);
            for c in cells {
                let t = &s[c.clone()];
                let core = t.trim();
                if core.is_empty() { continue; }
                let at = c.start + t.len() - t.trim_start().len();
                v.push(Piece { strict: true, ..single(at..at + core.len(), core.to_string(), false) });
            }
            i += 1;
            continue;
        }
        let m = marker(l);
        let item = m > l.len() - l.trim_start().len();
        // a line far to the right under nothing is code
        if !item && !listed && l.starts_with("    ") && (i == 0 || get(i - 1).trim().is_empty()) { i += 1; continue; }
        if item && !l.trim_start().starts_with(['>', '#']) { listed = true; } else if !l.starts_with(' ') && (i == 0 || get(i - 1).trim().is_empty()) { listed = false; }
        // the lines that go on with it belong to the same sentence
        let head = l.trim_start().starts_with('#');
        let mut parts = vec![all[i].start + m..all[i].end];
        while !head && i + 1 < all.len() {
            let (now, next) = (get(i), get(i + 1));
            let quote = |l: &str| l.trim_start().starts_with('>');
            if now.ends_with("  ") || now.ends_with('\\') || alone(next) || table(next) || fence(next).is_some() || !quote(next) && marker(next) > next.len() - next.trim_start().len() || quote(next) != quote(l) { break; }
            i += 1;
            parts.push(all[i].start + marker(next)..all[i].end);
        }
        i += 1;
        let at = parts[0].start..parts.last().map_or(0, |p| p.end);
        let tail = if s[at.clone()].ends_with("  ") { "  " } else { "" };
        let t = parts.iter().map(|p| s[p.clone()].trim()).collect::<Vec<_>>().join(" ");
        v.push(Piece { bits: vec![Bit { text: t, look: 0, kept: false }], strict: true, put: Box::new(move |said, e| e.push((at.clone(), join(said) + tail))) });
    }
    v
}

fn plain(s: &str, dense: bool) -> Vec<Piece> {
    let all = lines(s);
    let mut v = Vec::new();
    let mut i = 0;
    while i < all.len() {
        let from = i;
        while i < all.len() && !s[all[i].clone()].trim().is_empty() { i += 1; }
        let block = &all[from..i];
        i += 1;
        if block.is_empty() { continue; }
        // a mail or an old book breaks its lines at a width, everything else says something in each line
        let long: Vec<usize> = block.iter().map(|l| s[l.clone()].chars().count()).collect();
        let most = long.iter().copied().max().unwrap_or(0);
        let broken = block.len() > 1 && (48..=130).contains(&most) && long[..long.len() - 1].iter().all(|l| *l * 10 >= most * 6) && !block.iter().any(|l| { let t = &s[l.clone()]; marker(t) > t.len() - t.trim_start().len() });
        if broken {
            let at = block[0].start..block[block.len() - 1].end;
            let t = block.iter().map(|l| s[l.clone()].trim()).collect::<Vec<_>>().join(" ");
            v.push(Piece { bits: vec![Bit { text: t, look: 0, kept: false }], strict: false, put: Box::new(move |said, e| {
                let t = join(said);
                e.push((at.clone(), wrap(&t, t.chars().count().div_ceil(if dense { most / 2 } else { most }), dense).join("\n")));
            }) });
            continue;
        }
        for l in block {
            let t = &s[l.clone()];
            let m = l.start + marker(t);
            v.push(single(m..l.end, s[m..l.end].trim_end().to_string(), false));
        }
    }
    v
}

// ---------- whole files ----------

/// A text of a file with what is to be translated in it.
struct Part {
    name: String,
    text: String,
    pieces: Vec<Piece>,
}

/// Translate all parts at once, so that the same words get the same answer everywhere.
fn turn(parts: Vec<Part>, to: &Language, cx: Cx) -> Result<Vec<(String, String)>> {
    let marks: Vec<Vec<_>> = parts.iter().map(|p| p.pieces.iter().map(|p| mark(&p.bits)).collect()).collect();
    let asks: Vec<Ask> = parts.iter().zip(&marks).flat_map(|(p, m)| p.pieces.iter().zip(m).map(|(p, m)| Ask { text: m.0.clone(), strict: p.strict })).collect();
    if !asks.iter().any(|a| worth(&a.text)) { bail!("There are no words to translate in this file") }
    let brain = ai::brain(cx)?;
    let mut said = all(&asks, to, &brain, cx)?.into_iter();
    Ok(parts.into_iter().zip(marks).map(|(p, m)| {
        let mut e = Vec::new();
        for (x, (_, marks, base)) in p.pieces.iter().zip(m) {
            if let Some(s) = said.next().flatten().and_then(|t| unmark(&t, &x.bits, &marks, base)) { (x.put)(&s, &mut e); }
        }
        (p.name, apply(&p.text, e))
    }).collect())
}

fn number_of(n: &str) -> u32 {
    n.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
}

/// Names of columns that formulas and pivots go by. Excel calls a file damaged when a heading says something else.
fn columns(z: &[(String, Vec<u8>)]) -> Vec<String> {
    let mut v = Vec::new();
    for (n, b) in z.iter().filter(|f| f.0.starts_with("xl/tables/") || f.0.starts_with("xl/pivotCache/pivotCacheDefinition")) {
        let t = String::from_utf8_lossy(b);
        let of = if n.starts_with("xl/tables/") { "tableColumn" } else { "cacheField" };
        for b in bites(&t, false) { if let Bite::Open(n, r) | Bite::Single(n, r) = b { if n == of { if let Some(r) = attr(&t, &r, "name") { v.push(unescape(&t[r], false)); } } } }
    }
    v
}

/// Documents that are a zip with pages in it.
fn package(src: &Path, ext: &str, to: &To, lang: &Language, cx: Cx) -> Result<PathBuf> {
    use std::io::Read;
    use zip::{write::SimpleFileOptions, CompressionMethod};
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(src)?)).map_err(|_| anyhow!("This document is damaged, or it has a password"))?;
    let mut all: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..z.len() {
        cx.go_on()?;
        let mut f = z.by_index(i).map_err(|_| anyhow!("This document has a password"))?;
        if f.is_dir() { continue; }
        let mut b = Vec::new();
        f.by_ref().take(1 << 30).read_to_end(&mut b)?;
        all.push((f.name()?.to_string(), b));
    }
    let keep = columns(&all);
    let odf = matches!(ext, "odt" | "ott" | "ods" | "ots" | "odp" | "otp");
    let typed_in: Vec<String> = if odf { all.iter().filter(|f| f.0 == "content.xml" || f.0 == "styles.xml").flat_map(|f| typed_styles(&text::decode(&f.1))).collect() } else { vec![] };
    let mut parts = Vec::new();
    let mut order: Vec<&(String, Vec<u8>)> = all.iter().collect();
    // slide 2 comes before slide 10, so a sentence stands next to the one before it
    order.sort_by_key(|f| (f.0.rsplit_once('/').map(|d| d.0.to_string()), number_of(&f.0)));
    for (n, b) in order {
        let base = n.rsplit('/').next().unwrap_or(n);
        let how = match n.split('/').next().unwrap_or_default() {
            _ if odf => if n == "content.xml" || n == "styles.xml" { "odf" } else { continue },
            "word" if n.ends_with(".xml") && n.matches('/').count() == 1 && ["document", "header", "footer", "footnotes", "endnotes", "comments"].iter().any(|k| base.starts_with(k)) && !base.contains("Ext") && !base.contains("Ids") => "w",
            "word" | "xl" | "ppt" if n.ends_with(".xml") && ["/charts/chart", "/diagrams/data", "/diagrams/drawing", "/drawings/drawing", "ppt/slides/slide", "ppt/notesSlides/"].iter().any(|k| n.contains(k)) => "a",
            "xl" if n == "xl/sharedStrings.xml" || n.starts_with("xl/worksheets/sheet") || n.starts_with("xl/comments") => "",
            _ if ext == "epub" && matches!(base.rsplit('.').next(), Some("xhtml" | "html" | "htm" | "ncx" | "opf")) => "html",
            _ => continue,
        };
        let text = text::decode(b);
        if n.starts_with("xl/worksheets/") && !text.contains("inlineStr") { continue; }
        let pieces = match how {
            "odf" => mixed(&text, false, true, &typed_in),
            "html" if base.ends_with(".opf") => named(&text, &["dc:title", "dc:description"]),
            "html" => mixed(&text, !text.trim_start_matches('\u{feff}').starts_with("<?xml") && !base.ends_with(".ncx"), false, &[]),
            p => office(&text, p, lang, &keep),
        };
        parts.push(Part { name: n.clone(), text, pieces });
    }
    let mut new: HashMap<String, String> = turn(parts, lang, cx)?.into_iter().collect();
    for (n, t) in &mut new {
        if lang.leftward() && n.starts_with("word/") && !n.contains("/charts/") && !n.contains("/diagrams/") { *t = turn_round(t, "w"); }
        if lang.leftward() && n.starts_with("ppt/slides/") { *t = turn_round(t, "a"); }
        if ext == "epub" && !n.ends_with(".opf") && !n.ends_with(".ncx") { *t = page_language(t, lang); }
        if lang.leftward() && odf { *t = turn_styles(t); }
        if n.ends_with(".opf") { *t = tongue_of(t, "dc:language", lang.0); }
    }
    let p = to.file(ext);
    let mut w = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&p)?));
    for (n, b) in &all {
        let o = SimpleFileOptions::default().compression_method(if n == "mimetype" { CompressionMethod::Stored } else { CompressionMethod::Deflated });
        w.start_file(n.as_str(), o)?;
        let b = match (new.get(n), n.as_str()) {
            (t, s) if lang.leftward() && s.starts_with("xl/worksheets/sheet") => {
                let t = t.cloned().unwrap_or_else(|| text::decode(b));
                let e = bites(&t, false).into_iter().filter_map(|b| match b { Bite::Open(n, r) | Bite::Single(n, r) if n == "sheetView" && attr(&t, &r, "rightToLeft").is_none() => Some((r.start + 10..r.start + 10, " rightToLeft=\"1\"".to_string())), _ => None }).collect();
                apply(&t, e).into_bytes()
            }
            (Some(t), _) => t.as_bytes().to_vec(),
            // the spelling is checked in the new language from now on
            (None, "word/styles.xml") => spelling(&text::decode(b), lang.0).into_bytes(),
            _ => b.clone(),
        };
        std::io::Write::write_all(&mut w, &b)?;
    }
    w.finish()?;
    Ok(p)
}

fn spelling(s: &str, code: &str) -> String {
    let e = bites(s, false).into_iter().filter_map(|b| match b { Bite::Single(n, r) if n == "w:lang" => attr(s, &r, if matches!(code, "ar" | "he" | "fa" | "ur") { "w:bidi" } else if matches!(code, "ja" | "zh" | "zh-Hant" | "ko") { "w:eastAsia" } else { "w:val" }), _ => None }).map(|r| (r, code.to_string())).collect();
    apply(s, e)
}

/// What stands in these tags and nowhere else, such as the title of an e-book.
fn named(s: &str, tags: &[&str]) -> Vec<Piece> {
    let (mut v, mut on) = (Vec::new(), false);
    for b in bites(s, false) {
        match b { Bite::Open(n, _) => on = tags.contains(&n), Bite::Text(r) if on => v.push(single(r.clone(), unescape(&s[r], false), true)), _ => on = false }
    }
    v
}

fn tongue_of(s: &str, tag: &str, code: &str) -> String {
    let (mut e, mut on) = (Vec::new(), false);
    for b in bites(s, false) { match b { Bite::Open(n, _) => on = n == tag, Bite::Text(r) if on => e.push((r, code.to_string())), _ => on = false } }
    apply(s, e)
}

/// A document of any other kind, through the one shape Gyre has for all of them.
fn through(src: &Path, target: &str, to: &To, lang: &Language, password: &str, cx: Cx) -> Result<PathBuf> {
    let mut d = doc::read(src, password, Cx { say: &|_| {}, cancel: cx.cancel })?;
    fn each<'a>(d: &'a mut [Block], f: &mut dyn FnMut(&'a mut Runs)) {
        for b in d {
            match b { Block::Head(_, r) | Block::Para(r) | Block::Quote(r) | Block::Item { runs: r, .. } => f(r), Block::Table(t) => t.iter_mut().flatten().for_each(&mut *f), _ => {} }
        }
    }
    let mut all: Vec<(Vec<Run>, Vec<Bit>)> = Vec::new();
    let mut gather = |r: &Runs| {
        let (mut looks, mut bits): (Vec<Run>, Vec<Bit>) = (Vec::new(), Vec::new());
        for x in r {
            let k = looks.iter().position(|l| l.same_look(x)).unwrap_or_else(|| { looks.push(x.clone()); looks.len() - 1 });
            bits.push(Bit { text: x.text.clone(), look: k, kept: x.code });
        }
        all.push((looks, bits));
    };
    each(&mut d.blocks, &mut |r| gather(r));
    gather(&vec![Run::plain(&d.title)]);
    let marks: Vec<_> = all.iter().map(|a| mark(&a.1)).collect();
    let asks: Vec<Ask> = marks.iter().map(|m| Ask { text: m.0.clone(), strict: false }).collect();
    if !asks.iter().any(|a| worth(&a.text)) { bail!("There are no words to translate in this file") }
    let brain = ai::brain(cx)?;
    let said = self::all(&asks, lang, &brain, cx)?;
    let mut new = all.iter().zip(&marks).zip(said).map(|(((looks, bits), (_, marks, base)), s)| unmark(&s?, bits, marks, *base).map(|s| s.into_iter().filter(|x| !x.0.is_empty()).map(|x| Run { text: x.0, ..looks[x.1].clone() }).collect::<Runs>()));
    each(&mut d.blocks, &mut |r| if let Some(n) = new.next().flatten() { *r = n; });
    if let Some(t) = new.next().flatten() { d.title = doc::words(&t); }
    doc::write(&d, target, to)
}

fn table(s: &str, sep: u8, lang: &Language, cx: Cx) -> Result<String> {
    let mut r = csv::ReaderBuilder::new().delimiter(sep).has_headers(false).flexible(true).from_reader(s.trim_start_matches('\u{feff}').as_bytes());
    let mut rows: Vec<Vec<String>> = r.records().collect::<Result<Vec<_>, _>>()?.iter().map(|r| r.iter().map(str::to_string).collect()).collect();
    let asks: Vec<Ask> = rows.iter().flatten().map(|c| Ask { text: c.clone(), strict: false }).collect();
    if !asks.iter().any(|a| worth(&a.text)) { bail!("There are no words to translate in this file") }
    let brain = ai::brain(cx)?;
    for (c, new) in rows.iter_mut().flatten().zip(all(&asks, lang, &brain, cx)?) { if let Some(n) = new { *c = n; } }
    let mut w = csv::WriterBuilder::new().delimiter(sep).flexible(true).terminator(csv::Terminator::Any(b'\n')).from_writer(Vec::new());
    for r in &rows { if r.is_empty() { w.write_record([""])?; } else { w.write_record(r)?; } }
    Ok(String::from_utf8(w.into_inner().map_err(|e| anyhow!("{e}"))?)?)
}

/// In a picture a sentence breaks where the picture ends, so its lines belong together until one is finished.
fn flow(t: &str) -> String {
    let mut o = String::new();
    for l in t.lines().map(str::trim) {
        let over = o.trim_end().ends_with(['.', '!', '?', ':', ';', '。', '！', '？', '…']) || o.trim_end().ends_with(|c: char| c.is_ascii_digit()) || o.ends_with('\n') || o.is_empty();
        let new = l.is_empty() || marker(l) > 0 || l.starts_with(|c: char| c.is_ascii_digit());
        if over || new { if !o.is_empty() { o.push('\n'); } } else { o.push(' '); }
        o += l;
    }
    o
}

/// The words of a picture, only to be read.
pub fn say(t: &str, to: &str, cx: Cx) -> Result<String> {
    let lang = language(to)?;
    let t = &flow(t);
    Ok(turn(vec![Part { name: String::new(), text: t.into(), pieces: plain(t, lang.dense()) }], lang, cx)?.remove(0).1)
}

/// How a text was kept in its file.
#[derive(Clone, Copy)]
struct Kept {
    /// Lines end as they do in Notepad.
    crlf: bool,
    /// It says at its start that it is UTF-8, or it was not and says so from now on.
    sign: bool,
}

/// A text with its lines ending in one way, whatever alphabet it says it is in.
fn open(src: &Path) -> Result<(String, Kept)> {
    let b = std::fs::read(src)?;
    let head = String::from_utf8_lossy(&b[..b.len().min(2000)]).to_lowercase();
    let named = |k: &str| head.split(k).nth(1).map(|t| t.trim_start_matches(['"', '\'']).split(['"', '\'', ';', '>', ' ']).next().unwrap_or_default()).and_then(|n| encoding_rs::Encoding::for_label(n.as_bytes()));
    let tags = head.trim_start_matches('\u{feff}').trim_start().starts_with('<');
    let old = (tags && std::str::from_utf8(&b).is_err()).then(|| named("encoding=").or_else(|| named("charset="))).flatten();
    let t = match old { Some(e) => e.decode(&b).0.replace("\r\n", "\n"), None => text::decode(&b) };
    let utf8 = std::str::from_utf8(&b).is_ok() && !b.contains(&0);
    Ok((t.trim_start_matches('\u{feff}').to_string(), Kept { crlf: b.windows(2).any(|w| w == b"\r\n") || b.windows(4).any(|w| w == b"\r\0\n\0"), sign: b.starts_with(b"\xef\xbb\xbf") || !utf8 && !tags }))
}

fn save(t: &str, how: Kept, ext: &str, to: &To) -> Result<PathBuf> {
    let p = to.file(ext);
    let t = if how.crlf { t.replace('\n', "\r\n") } else { t.to_string() };
    std::fs::write(&p, if how.sign { format!("\u{feff}{t}") } else { t })?;
    Ok(p)
}

/// The file says what alphabet it is in, and from now on that is UTF-8.
fn utf8(s: &str) -> String {
    let mut e: Edits = Vec::new();
    if s.trim_start().starts_with("<?xml") {
        let end = s.find("?>").unwrap_or(0);
        if let Some(i) = s[..end].find("encoding=") { let q = i + 10; if let Some(n) = s[q..end].find(['"', '\'']) { e.push((q..q + n, "utf-8".into())); } }
    }
    for b in bites(s, true) {
        match b {
            Bite::Single(n, r) | Bite::Open(n, r) if n.eq_ignore_ascii_case("meta") => {
                if let Some(c) = attr(s, &r, "charset") { e.push((c, "utf-8".into())); }
                if let Some(c) = attr(s, &r, "content") { if let Some(i) = s[c.clone()].to_ascii_lowercase().find("charset=") { e.push((c.start + i + 8..c.end, "utf-8".into())); } }
            }
            Bite::Open(n, _) if n.eq_ignore_ascii_case("body") => break,
            _ => {}
        }
    }
    apply(s, e)
}

/// What a file becomes when it can not stay what it is.
pub fn target(ext: &str) -> &str {
    match ext {
        "docx" | "docm" | "pptx" | "pptm" | "ppsx" | "xlsx" | "xlsm" | "odt" | "ott" | "ods" | "ots" | "odp" | "otp" | "epub" | "html" | "htm" | "xhtml" | "shtml" | "fb2" | "md" | "markdown" | "mdx" | "mdown" | "csv" | "tsv" | "tab" => ext,
        "dotx" => "docx",
        "dotm" => "docm",
        "potx" => "pptx",
        "xltx" => "xlsx",
        "mobi" | "azw" | "azw3" | "prc" | "pdb" | "fbz" => "epub",
        _ => "docx",
    }
}

/// One file in another language.
pub fn file(src: &Path, kind: Kind, words: &str, to: &To, password: &str, cx: Cx) -> Result<PathBuf> {
    let lang = language(words)?;
    let ext = ext_of(src);
    let one = |t: String, pieces: Vec<Piece>| -> Result<String> { Ok(turn(vec![Part { name: String::new(), text: t, pieces }], lang, cx)?.pop().context("nothing")?.1) };
    if kind == Kind::Subs {
        let (t, how) = open(src)?;
        let p = if matches!(ext.as_str(), "ttml" | "dfxp" | "xml") { mixed(&t, false, false, &[]) } else { subtitles(&t, &ext, lang.dense()) };
        if !p.is_empty() { return save(&utf8(&one(t, p)?), how, &ext, to); }
        // the rarer kinds are read, and written again
        let mut c = subs::read(&t, &ext);
        if c.is_empty() { bail!("There are no subtitles in this file") }
        let asks: Vec<Ask> = c.iter().map(|c| Ask { text: c.text.split_whitespace().collect::<Vec<_>>().join(" "), strict: false }).collect();
        let brain = ai::brain(cx)?;
        for (c, n) in c.iter_mut().zip(all(&asks, lang, &brain, cx)?) { if let Some(n) = n { c.text = wrap(&n, c.text.lines().count(), lang.dense()).join("\n"); } }
        return match subs::write(&c, &ext) { Ok(t) => save(&t, how, &ext, to), Err(_) => save(&subs::write(&c, "srt")?, how, "srt", to) };
    }
    match ext.as_str() {
        // a template with a new name needs a new kind inside too, so it keeps its own
        "docx" | "docm" | "dotx" | "dotm" | "pptx" | "pptm" | "ppsx" | "potx" | "xlsx" | "xlsm" | "xltx" | "odt" | "ott" | "ods" | "ots" | "odp" | "otp" | "epub" => package(src, &ext, to, lang, cx),
        "html" | "htm" | "xhtml" | "shtml" => { let (t, how) = open(src)?; let p = mixed(&t, true, false, &[]); save(&utf8(&page_language(&one(t, p)?, lang)), how, &ext, to) }
        "fb2" => { let (t, how) = open(src)?; let mut p = mixed(&t, false, false, &[]); p.extend(named(&t, &["book-title"])); save(&utf8(&tongue_of(&one(t, p)?, "lang", lang.0)), how, "fb2", to) }
        "md" | "markdown" | "mdx" | "mdown" => { let (t, how) = open(src)?; let p = markdown(&t); save(&one(t, p)?, how, &ext, to) }
        "csv" | "tsv" | "tab" => {
            let (t, how) = open(src)?;
            let sep = if ext == "csv" { crate::sheet::separator(&t) } else { b'\t' };
            // Excel only sees that these are not old letters when the file says so
            save(&table(&t, sep, lang, cx)?, Kept { sign: true, ..how }, &ext, to)
        }
        _ if kind == Kind::Doc && matches!(ext.as_str(), "txt" | "text" | "log" | "nfo" | "me" | "") => { let (t, how) = open(src)?; let p = plain(&t, lang.dense()); save(&one(t, p)?, how, if ext.is_empty() { "txt" } else { &ext }, to) }
        _ => through(src, target(&ext), to, lang, password, cx),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::cx;

    /// A translator that shouts. It leaves tags, code and addresses alone, as a good one does.
    fn shout(q: &str) -> String {
        let t = q.split_once("\n\n").unwrap().1;
        let (mut o, mut i) = (String::new(), 0);
        while i < t.len() {
            let r = &t[i..];
            let n = match r.as_bytes()[0] { b'<' if !r.starts_with("< ") => r.find('>').map(|e| e + 1), b'`' => r[1..].find('`').map(|e| e + 2), b'{' => r.find('}').map(|e| e + 1), b'h' if r.starts_with("http") => Some(r.find([' ', ')', '<']).unwrap_or(r.len())), b'(' if t[..i].ends_with(']') => r.find(')').map(|e| e + 1), _ => None };
            let n = n.unwrap_or(0);
            if n > 0 { o += &r[..n]; i += n; continue; }
            let c = r.chars().next().unwrap();
            o.extend(c.to_uppercase());
            i += c.len_utf8();
        }
        o
    }
    fn hire(f: impl Fn(&str) -> String + Send + 'static) {
        crate::ai::tests::MINE.with(|m| *m.borrow_mut() = Some(crate::ai::tests::pretend(true, f)));
    }
    fn go(name: &str, text: &str, lang: &str) -> String {
        let t = crate::Temp::new().unwrap();
        let p = t.0.join(name);
        std::fs::write(&p, text).unwrap();
        let o = file(&p, crate::kind::kind_of(&p), lang, &To::new(&t.0, &p, &word(lang)), "", cx()).unwrap();
        std::fs::read_to_string(o).unwrap()
    }
    fn whole(xml: &str) {
        let mut r = quick_xml::Reader::from_str(xml);
        r.config_mut().check_end_names = true;
        loop { match r.read_event() { Ok(quick_xml::events::Event::Eof) => return, Ok(_) => {} Err(e) => panic!("{e} in {xml}") } }
    }

    #[test]
    fn languages_go_by_many_names() {
        for (w, n) in [("fr", "French"), ("FR-ca", "French"), ("french", "French"), ("zh-TW", "Traditional Chinese"), ("zh_CN", "Chinese"), ("pt-BR", "Portuguese"), ("no", "Norwegian"), ("Farsi", "Persian")] { assert_eq!(language(w).unwrap().1, n, "{w}"); }
        assert!(language("klingon").is_err() && language("").is_ok());
        assert_eq!(LANGUAGES.len(), 102);
        assert!(crate::prefs::TRANSLATE.iter().any(|o| o.key == "ai.to" && matches!(o.how, crate::prefs::How::Pick(l) if l.iter().skip(1).all(|l| language(l.0).unwrap().1 == l.1))));
    }

    #[test]
    fn numbers_and_codes_stay() {
        for t in ["", "12.5", "A4", "USD", "v2.0", "IMG_2041.jpg", "https://a.example/b", "me@example.org", "- 3 -", "$1,250.00"] { assert!(!worth(t), "{t}"); }
        for t in ["Hello", "a b", "OK then", "Été", "你好", "Total: 12", "I"] { assert!(worth(t), "{t}"); }
        assert_eq!(signs("Run `a b`, see [it](x.md) at https://e.org/a. {0} <b>x</b>"), ["</b>", "<b>", "](x.md)", "`a b`", "https://e.org/a", "{0}"]);
        let long = "One sentence stands here. ".repeat(200);
        let c = cut(&long);
        assert!(c.len() > 2 && c.concat() == long && c.iter().all(|c| weight(c) <= MOST + 80 && c.trim_end().ends_with('.')));
    }

    #[test]
    fn a_page_keeps_its_shape() {
        hire(shout);
        let page = r##"<!DOCTYPE html><html><head><title>My page</title><style>p{color:red}</style><meta name="description" content="About &amp; more"></head>
<body><h1 id="a">Hello <em>big</em> world</h1><p>Run <code>cargo build</code> first, then <a href="/x">read <b>this</b></a>.<br>Next line</p>
<a href="/card"><div>A card</div></a><pre>let a = 1;</pre><script>if (a < b) { say("hi") }</script><p class="notranslate">Gyre</p><img src="a.png" alt="A cat"><p>1 &lt; 2 is true<a id="note"></a> here</p><ul><li>one item</li><li>42</li></ul></body></html>"##;
        let o = go("a.html", page, "de");
        for s in ["<html lang=\"de\">", "<title>MY PAGE</title>", "p{color:red}", "content=\"ABOUT &amp; MORE\"", "<h1 id=\"a\">HELLO <em>BIG</em> WORLD</h1>", "RUN <code>cargo build</code> FIRST, THEN <a href=\"/x\">READ <b>THIS</b></a>.<br>NEXT LINE</p>", "<a href=\"/card\"><div>A CARD</div></a>", "<pre>let a = 1;</pre>", "if (a < b) { say(\"hi\") }", "<p class=\"notranslate\">Gyre</p>", "alt=\"A CAT\"", "<a id=\"note\"></a>1 &lt; 2 IS TRUE HERE", "<li>42</li>"] {
            assert!(o.contains(s), "{s}\nin {o}");
        }
        // an old page in an old alphabet says that it is UTF-8 now
        let t = crate::Temp::new().unwrap();
        let p = t.0.join("old.htm");
        std::fs::write(&p, encoding_rs::WINDOWS_1251.encode("<html><head><meta http-equiv=\"Content-Type\" content=\"text/html; charset=windows-1251\"></head><body><p>Привет, мир</p></body></html>").0).unwrap();
        let o = std::fs::read_to_string(file(&p, Kind::Doc, "de", &To::new(&t.0, &p, "x"), "", cx()).unwrap()).unwrap();
        assert!(o.contains("charset=utf-8\"") && o.contains("<p>ПРИВЕТ, МИР</p>"), "{o}");
        assert!(go("a.html", "<html lang='en'><body><p>Good day</p></body></html>", "ar").starts_with("<html lang='ar' dir=\"rtl\">"));
    }

    #[test]
    fn a_word_file_keeps_every_look() {
        let part = |b: &str| format!("<w:document xmlns:w=\"w\" xmlns:r=\"r\"><w:body>{b}</w:body></w:document>");
        let run = |p: &str, t: &str| format!("<w:r>{p}<w:t xml:space=\"preserve\">{t}</w:t></w:r>");
        let bold = "<w:rPr><w:b/><w:sz w:val=\"28\"/><w:lang w:val=\"en-US\"/></w:rPr>";
        let en = |s: &str, to: &str, f: fn(&str) -> String| {
            hire(f);
            let l = language(to).unwrap();
            let o = turn(vec![Part { name: String::new(), text: s.into(), pieces: office(s, "w", l, &[]) }], l, cx()).unwrap().remove(0).1;
            whole(&o);
            o
        };
        // words cut in pieces by the spelling check are one text, and a tab lies between two
        let s = part(&format!("<w:p><w:pPr><w:rPr><w:b/></w:rPr></w:pPr>{}{}<w:proofErr w:type=\"x\"/>{}<w:r><w:tab/><w:t>next</w:t></w:r></w:p>", run("<w:rPr><w:lang w:val=\"en-GB\"/></w:rPr>", "Hel"), run("", "lo wo"), run("", "rld")));
        let o = en(&s, "fr", shout);
        assert!(o.contains("HELLO WORLD") && o.contains("<w:tab/><w:t xml:space=\"preserve\">NEXT</w:t>"), "{o}");
        // the bold word moves to the front, and its look goes with it
        let s = part(&format!("<w:p>{}{}{}</w:p>", run("", "I see the "), run(bold, "cat"), run("", " now")));
        let o = en(&s, "ja", |_| "<b1>猫</b1>が今見える".into());
        assert!(o.contains(&format!("<w:p>{}{}</w:p>", run(bold, "猫"), run("", "が今見える"))), "{o}");
        // a tag that got lost costs the look, never the words
        let o = en(&s, "de", |_| "Ich sehe die <b1>Katze jetzt".into());
        assert!(o.contains("Ich sehe die Katze jetzt") && !o.contains("b1"), "{o}");
        // a link stays a link
        let s = part(&format!("<w:p>{}<w:hyperlink r:id=\"rId5\">{}</w:hyperlink></w:p>", run("", "Read "), run("", "the guide")));
        let o = en(&s, "fr", shout);
        assert!(o.contains(&format!("{}<w:hyperlink r:id=\"rId5\">{}</w:hyperlink>", run("", "READ "), run("", "THE GUIDE"))), "{o}");
        // the other way round
        let s = part(&format!("<w:p><w:pPr><w:pStyle w:val=\"H\"/><w:jc w:val=\"left\"/></w:pPr>{}{}</w:p><w:p>{}</w:p>", run("", "Good "), run(bold, "day"), run("", "Bye now")));
        let o = turn_round(&en(&s, "ar", |q| if q.contains("Good") { "نهار <b1>سعيد</b1>".into() } else { "وداعا".into() }), "w");
        whole(&o);
        for x in ["<w:pStyle w:val=\"H\"/><w:bidi/><w:jc", "<w:rPr><w:b/><w:bCs/><w:sz w:val=\"28\"/><w:szCs w:val=\"28\"/><w:rtl/><w:lang w:val=\"en-US\"/></w:rPr>", "<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr>"] { assert!(o.contains(x), "{x}\nin {o}"); }
        // the number of a page is no word
        let s = part("<w:p><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>PAGE of pages</w:instrText></w:r><w:r><w:t>Page three</w:t></w:r></w:p>");
        assert!(en(&s, "fr", shout).contains("<w:instrText>PAGE of pages</w:instrText></w:r><w:r><w:t xml:space=\"preserve\">PAGE THREE</w:t>"));
    }

    #[test]
    fn documents_of_every_kind() {
        hire(shout);
        let t = crate::Temp::new().unwrap();
        let d = doc::tests::sample();
        for (ext, b) in [("docx", crate::office::to_docx(&d).unwrap()), ("odt", crate::office::to_odt(&d).unwrap()), ("pptx", crate::office::to_pptx(&d, "x").unwrap()), ("epub", crate::ebook::to_epub(&d, "x").unwrap()), ("rtf", crate::rtf::write(&d).into()), ("fb2", crate::ebook::to_fb2(&d, "x").into_bytes())] {
            let p = t.0.join(format!("a {ext}.{ext}"));
            std::fs::write(&p, b).unwrap();
            let o = file(&p, crate::kind::kind_of(&p), "fr", &To::new(&t.0, &p, "French"), "", cx()).unwrap();
            assert_eq!(o.file_name().unwrap().to_string_lossy(), format!("a {ext} French.{}", target(ext)));
            let (a, b) = (doc::read(&p, "", cx()).unwrap(), doc::read(&o, "", cx()).unwrap());
            let shape = |d: &doc::Doc| d.blocks.iter().map(|b| match b { Block::Table(t) => format!("table {}", t.len()), Block::Code(c) => format!("code {c}"), b => format!("{b:?}").split([' ', '(']).next().unwrap().to_string() }).collect::<Vec<_>>();
            assert_eq!(shape(&a), shape(&b), "{ext}");
            let words = doc::to_text(&b);
            assert!(words.contains("SOME BOLD AND SLANTED TEXT"), "{ext}: {words}");
            let bold: String = b.blocks.iter().filter_map(|b| match b { Block::Para(r) => Some(r), _ => None }).flatten().filter(|r| r.bold && !r.code).map(|r| r.text.trim()).collect();
            assert_eq!(bold, "BOLD", "{ext}");
        }
    }

    #[test]
    fn excel_keeps_the_names_of_columns() {
        hire(shout);
        let t = crate::Temp::new().unwrap();
        let p = t.0.join("a.xlsx");
        let f = |n: &str, s: &str| (n.to_string(), s.as_bytes().to_vec());
        std::fs::write(&p, crate::office::pack(&[
            f("xl/sharedStrings.xml", "<?xml version=\"1.0\"?><sst><si><t>Unit price</t></si><si><t>red apples</t></si><si><r><rPr><b/></rPr><t>Very</t></r><r><t xml:space=\"preserve\"> fresh</t></r><rPh><t>x y</t></rPh></si><si><t>A-12</t></si></sst>"),
            f("xl/tables/table1.xml", "<table><tableColumns><tableColumn id=\"1\" name=\"Unit price\"/></tableColumns></table>"),
            f("xl/worksheets/sheet1.xml", "<worksheet><c t=\"s\"><v>0</v></c><c t=\"inlineStr\"><is><t>two words</t></is></c></worksheet>"),
        ]).unwrap()).unwrap();
        let o = file(&p, Kind::Sheet, "fr", &To::new(&t.0, &p, "French"), "", cx()).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(o).unwrap()).unwrap();
        let mut get = |n: &str| { let mut s = String::new(); std::io::Read::read_to_string(&mut z.by_name(n).unwrap(), &mut s).unwrap(); whole(&s); s };
        let s = get("xl/sharedStrings.xml");
        for x in ["<t>Unit price</t>", "RED APPLES</t>", "<r><rPr><b/></rPr><t xml:space=\"preserve\">VERY</t></r><r><t xml:space=\"preserve\"> FRESH</t></r>", "<t>x y</t>", "<t>A-12</t>"] { assert!(s.contains(x), "{x} in {s}"); }
        assert!(get("xl/worksheets/sheet1.xml").contains("TWO WORDS"));
    }

    #[test]
    fn markdown_and_text() {
        hire(shout);
        let o = go("a.md", "---\ntitle: x y\nslug: a b\n---\n# A title\n\nSome **bold** text that\ngoes on, `let a` and a [link](https://e.org/a).\n\n- one thing\n  - [ ] inside it\n\n1. first step\n\n> said twice\n\n| Name here | N |\n| --- | --- |\n| a\\|b c | `x|y` 4 |\n\n```\nlet a = 1;\n```\n\n    code too\n\n[ref]: https://e.org/b\n[^1]: a small note\n", "fr");
        assert_eq!(o, "---\ntitle: X Y\nslug: a b\n---\n# A TITLE\n\nSOME **BOLD** TEXT THAT GOES ON, `let a` AND A [LINK](https://e.org/a).\n\n- ONE THING\n  - [ ] INSIDE IT\n\n1. FIRST STEP\n\n> SAID TWICE\n\n| NAME HERE | N |\n| --- | --- |\n| A\\|B C | `x|y` 4 |\n\n```\nlet a = 1;\n```\n\n    code too\n\n[ref]: https://e.org/b\n[^1]: A SMALL NOTE\n");
        assert_eq!(go("a.txt", "Shopping list\r\n- two eggs\r\n- 12\r\n\r\n  Bye now\r\n", "fr"), "SHOPPING LIST\r\n- TWO EGGS\r\n- 12\r\n\r\n  BYE NOW\r\n");
        let mail = "This is a letter that was written long ago, when lines\nended at a certain width and nobody thought anything of\nit at all.\n";
        assert_eq!(go("a.txt", mail, "fr").replace('\n', " "), mail.replace('\n', " ").to_uppercase());
        assert_eq!(go("a.csv", "Name;Price\r\n\"red; ripe\";3,50\r\n", "fr"), "\u{feff}NAME;PRICE\r\n\"RED; RIPE\";3,50\r\n");
    }

    #[test]
    fn subtitles_keep_their_times() {
        hire(shout);
        let s = "1\n00:00:01,000 --> 00:00:03,000\nI waited for you all night long,\nand nobody came to the door.\n\n2\n00:00:04,000 --> 00:00:05,000\n- <i>Who is it?</i>\n- Me.\n";
        assert_eq!(go("a.srt", s, "fr"), "1\n00:00:01,000 --> 00:00:03,000\nI WAITED FOR YOU ALL NIGHT LONG,\nAND NOBODY CAME TO THE DOOR.\n\n2\n00:00:04,000 --> 00:00:05,000\n- <i>WHO IS IT?</i>\n- ME.\n");
        assert_eq!(go("a.vtt", "WEBVTT\n\nNOTE for us\n\n00:01.000 --> 00:02.000 line:0\nHello there\n", "fr"), "WEBVTT\n\nNOTE for us\n\n00:01.000 --> 00:02.000 line:0\nHELLO THERE\n");
        let o = go("a.ass", "[Script Info]\nTitle: My film\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,Tom,0,0,0,,{\\an8}Well, hello\\Nmy friend\nDialogue: 0,0:00:03.00,0:00:04.00,Default,,0,0,0,,{\\p1}m 0 0 l 5 5\n", "fr");
        assert!(o.contains("Title: My film") && o.contains(",Tom,0,0,0,,{\\an8}WELL, HELLO MY FRIEND\n") && o.contains("{\\p1}m 0 0 l 5 5"), "{o}");
        assert_eq!(go("a.lrc", "[ar:Some one]\n[00:12.00]Slow and low\n", "fr"), "[ar:Some one]\n[00:12.00]SLOW AND LOW\n");
        assert_eq!(wrap("one two three four five six seven eight nine", 2, false), ["one two three four five", "six seven eight nine"]);
    }

    #[test]
    fn words_in_a_picture_are_sentences() {
        assert_eq!(flow("Me explaining to my\nfriends why I need\nit.\nNEW\n\nCoffee 2.50\nTea 1.80\n- one\n- two\nthings"), "Me explaining to my friends why I need it.\nNEW\n\nCoffee 2.50\nTea 1.80\n- one\n- two things");
    }

    /// A model that forgets things: what it left out is asked again, and what it never says stays.
    #[test]
    fn what_is_missing_is_asked_again() {
        hire(|q| {
            if q.contains("<s2>") { return "Sure! Here it is:\n<s1>EINS HIER</s1>\n<s3>DREI HIER</s3>".into(); }
            if q.contains("two here") { return "ZWEI HIER".into(); }
            String::new()
        });
        assert_eq!(go("a.txt", "one here\ntwo here\nthree here\nfour here\n", "de"), "EINS HIER\nZWEI HIER\nDREI HIER\nfour here\n");
        hire(|_| String::new());
        let t = crate::Temp::new().unwrap();
        let p = t.0.join("a.txt");
        std::fs::write(&p, "some words").unwrap();
        assert!(file(&p, Kind::Doc, "de", &To::new(&t.0, &p, "x"), "", cx()).unwrap_err().to_string().contains("no translation"));
    }
}
