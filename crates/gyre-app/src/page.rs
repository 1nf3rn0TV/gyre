//! The text of a sticky note: paragraphs with bold words, titles, dots and boxes to tick. On the disk it is plain Markdown.

use std::time::Instant;

pub const BOLD: u8 = 1;
pub const SLANT: u8 = 2;
pub const UNDER: u8 = 4;
pub const STRIKE: u8 = 8;
pub const MARKED: u8 = 16;
const SIGNS: [(u8, &str); 5] = [(BOLD, "**"), (UNDER, "__"), (STRIKE, "~~"), (MARKED, "=="), (SLANT, "*")];

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Kind {
    #[default]
    Plain,
    Title,
    Dot,
    Todo,
    Done,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Para {
    pub kind: Kind,
    pub text: Vec<char>,
    pub look: Vec<u8>,
}

/// Paragraph and letter.
pub type Pos = (usize, usize);

fn read_line(t: &str) -> Para {
    let low = t.get(..6).map(str::to_ascii_lowercase);
    let (kind, rest) = match low.as_deref() {
        Some("- [ ] ") => (Kind::Todo, &t[6..]),
        Some("- [x] ") => (Kind::Done, &t[6..]),
        _ => if let Some(r) = t.strip_prefix("# ") { (Kind::Title, r) } else if let Some(r) = t.strip_prefix("- ") { (Kind::Dot, r) } else { (Kind::Plain, t) },
    };
    let c: Vec<char> = rest.chars().collect();
    let mut p = Para { kind, ..Default::default() };
    let (mut i, mut on) = (0, 0u8);
    'next: while i < c.len() {
        if c[i] == '\\' && c.get(i + 1).is_some_and(|c| c.is_ascii_punctuation()) {
            p.text.push(c[i + 1]);
            p.look.push(on);
            i += 2;
            continue;
        }
        for (bit, sign) in SIGNS {
            let s: Vec<char> = sign.chars().collect();
            let is = |at: usize| c[at.min(c.len())..].starts_with(&s) && (at == 0 || c[at - 1] != '\\' || at >= 2 && c[at - 2] == '\\');
            if !is(i) { continue; }
            let tight = |at: Option<&char>| at.is_some_and(|c| !c.is_whitespace());
            // a sign only counts when it stands next to a word, and has another one that ends it
            let fits = if on & bit != 0 { tight(i.checked_sub(1).and_then(|k| c.get(k))) } else { tight(c.get(i + s.len())) && (i + s.len() + 1..c.len()).any(|k| is(k) && tight(c.get(k - 1))) };
            if fits {
                on ^= bit;
                i += s.len();
                continue 'next;
            }
        }
        p.text.push(c[i]);
        p.look.push(on);
        i += 1;
    }
    p
}

fn write_line(p: &Para) -> String {
    let mut out = String::from(match p.kind { Kind::Plain => "", Kind::Title => "# ", Kind::Dot => "- ", Kind::Todo => "- [ ] ", Kind::Done => "- [x] " });
    if p.kind == Kind::Plain && (p.text.starts_with(&['#', ' ']) || p.text.starts_with(&['-', ' '])) { out.push('\\'); }
    // a space only belongs to bold words when it stands between two of them
    let n = p.text.len();
    let look: Vec<u8> = (0..n).map(|i| {
        if !p.text[i].is_whitespace() { return p.look[i]; }
        let side = |mut r: Box<dyn Iterator<Item = usize>>| r.find(|k| !p.text[*k].is_whitespace()).map_or(0, |k| p.look[k]);
        p.look[i] & side(Box::new((0..i).rev())) & side(Box::new(i + 1..n))
    }).collect();
    let mut open: Vec<(u8, &str)> = vec![];
    for i in 0..=n {
        let want = look.get(i).copied().unwrap_or(0);
        if let Some(at) = open.iter().position(|o| want & o.0 == 0) { for o in open.drain(at..).rev() { out += o.1; } }
        for s in SIGNS { if want & s.0 != 0 && !open.iter().any(|o| o.0 == s.0) { out += s.1; open.push(s); } }
        let Some(c) = p.text.get(i) else { break };
        let twice = |c: char| p.text.get(i + 1) == Some(&c) || i > 0 && p.text[i - 1] == c || !open.is_empty();
        if matches!(c, '*' | '\\') || matches!(c, '_' | '~' | '=') && twice(*c) { out.push('\\'); }
        out.push(*c);
    }
    out
}

/// Arabic, Hebrew and the like are written from the right. The first letter decides.
pub fn from_right(t: &[char]) -> bool {
    let right = |c: char| matches!(c as u32, 0x590..=0x8FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFC | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF);
    t.iter().find(|c| c.is_alphabetic()).is_some_and(|c| right(*c))
}

type State = (Vec<Para>, Pos);

pub struct Page {
    pub all: Vec<Para>,
    pub at: Pos,
    pub mark: Pos,
    /// How the next letter looks, when that was chosen without picking words.
    pub next: Option<u8>,
    back: Vec<State>,
    forth: Vec<State>,
    kept: Option<Instant>,
}

impl Page {
    pub fn read(t: &str) -> Page {
        let all: Vec<Para> = t.replace("\r\n", "\n").split('\n').map(read_line).collect();
        let at = (all.len() - 1, all[all.len() - 1].text.len());
        Page { all, at, mark: at, next: None, back: vec![], forth: vec![], kept: None }
    }
    pub fn write(&self) -> String {
        self.all.iter().map(write_line).collect::<Vec<_>>().join("\n")
    }
    pub fn empty(&self) -> bool {
        self.all.iter().all(|p| p.text.iter().all(|c| c.is_whitespace()))
    }
    /// The first words, for the name of the file.
    pub fn title(&self) -> String {
        let t: String = self.all.iter().find(|p| p.text.iter().any(|c| !c.is_whitespace())).map(|p| p.text.iter().collect()).unwrap_or_default();
        let mut out = String::new();
        for w in t.split_whitespace() {
            if !out.is_empty() && out.chars().count() + w.chars().count() > 38 { break; }
            if !out.is_empty() { out.push(' '); }
            out.extend(w.chars().take(38));
        }
        out
    }
    pub fn picked(&self) -> (Pos, Pos) {
        (self.at.min(self.mark), self.at.max(self.mark))
    }
    pub fn put_at(&mut self, p: Pos, hold: bool) {
        self.at = p;
        if !hold { self.mark = p; }
        self.next = None;
    }

    /// Remember this state for Ctrl + Z. Letters typed in one go are one step.
    fn keep(&mut self, typing: bool) {
        if !typing || self.kept.is_none_or(|t| t.elapsed().as_millis() > 900) {
            self.back.push((self.all.clone(), self.at));
            if self.back.len() > 200 { self.back.remove(0); }
        }
        self.kept = typing.then(Instant::now);
        self.forth.clear();
    }
    pub fn undo(&mut self, forth: bool) {
        let s = if forth { self.forth.pop() } else { self.back.pop() };
        let Some((all, at)) = s else { return };
        let now = (std::mem::replace(&mut self.all, all), self.at);
        if forth { self.back.push(now) } else { self.forth.push(now) }
        (self.at, self.mark, self.kept) = (at, at, None);
    }

    fn cut_out(&mut self) {
        let (a, b) = self.picked();
        if a == b { return; }
        let tail = self.all[b.0].text.split_off(b.1);
        let look = self.all[b.0].look.split_off(b.1);
        self.all.drain(a.0 + 1..=b.0);
        let p = &mut self.all[a.0];
        p.text.truncate(a.1);
        p.look.truncate(a.1);
        p.text.extend(tail);
        p.look.extend(look);
        (self.at, self.mark) = (a, a);
    }

    pub fn type_in(&mut self, t: &str) {
        self.keep(t.chars().count() == 1);
        let look = self.next.unwrap_or_else(|| {
            let (a, b) = self.picked();
            let l = &self.all[a.0].look;
            if a != b { l.get(a.1).copied().unwrap_or(0) } else { a.1.checked_sub(1).and_then(|i| l.get(i)).copied().unwrap_or(0) }
        });
        self.cut_out();
        for (i, part) in t.replace("\r\n", "\n").replace('\t', "    ").split('\n').enumerate() {
            if i > 0 { self.split(); }
            // lists and titles keep their look when they are pasted at the start of a line
            let line = if t.contains('\n') && self.at.1 == 0 && self.all[self.at.0].text.is_empty() { read_line(part) } else { Para { text: part.chars().collect(), look: vec![look; part.chars().count()], kind: Kind::Plain } };
            let p = &mut self.all[self.at.0];
            if line.kind != Kind::Plain { p.kind = line.kind; }
            let n = line.text.len();
            p.text.splice(self.at.1..self.at.1, line.text);
            p.look.splice(self.at.1..self.at.1, line.look);
            self.at.1 += n;
        }
        self.mark = self.at;
        self.next = self.next.filter(|_| t.chars().count() == 1);
        // "- ", "[] " and "# " at the start of a line make a list, a box or a title
        let p = &mut self.all[self.at.0];
        if t == " " && p.kind == Kind::Plain {
            let head: String = p.text[..self.at.1].iter().collect();
            let kind = match head.as_str() { "- " | "* " => Kind::Dot, "[] " | "[ ] " => Kind::Todo, "# " => Kind::Title, _ => return };
            p.kind = kind;
            p.text.drain(..self.at.1);
            p.look.drain(..self.at.1);
            self.at.1 = 0;
            self.mark = self.at;
        }
    }

    fn split(&mut self) {
        let p = &mut self.all[self.at.0];
        let new = Para { kind: match p.kind { Kind::Dot => Kind::Dot, Kind::Todo | Kind::Done => Kind::Todo, _ => Kind::Plain }, text: p.text.split_off(self.at.1), look: p.look.split_off(self.at.1) };
        self.all.insert(self.at.0 + 1, new);
        self.at = (self.at.0 + 1, 0);
    }
    pub fn enter(&mut self) {
        self.keep(false);
        self.cut_out();
        let p = &mut self.all[self.at.0];
        // Enter in an empty point ends the list
        if p.text.is_empty() && p.kind != Kind::Plain { p.kind = Kind::Plain } else { self.split() }
        self.mark = self.at;
    }

    pub fn left(&self, p: Pos) -> Pos {
        if p.1 > 0 { (p.0, p.1 - 1) } else if p.0 > 0 { (p.0 - 1, self.all[p.0 - 1].text.len()) } else { p }
    }
    pub fn right(&self, p: Pos) -> Pos {
        if p.1 < self.all[p.0].text.len() { (p.0, p.1 + 1) } else if p.0 + 1 < self.all.len() { (p.0 + 1, 0) } else { p }
    }
    /// The start of the word before, or of the next one.
    pub fn word(&self, mut p: Pos, forth: bool) -> Pos {
        loop {
            let q = if forth { self.right(p) } else { self.left(p) };
            if q == p || q.0 != p.0 { return q; }
            p = q;
            let t = &self.all[p.0].text;
            let word = |i: usize| t.get(i).is_some_and(|c| c.is_alphanumeric());
            if word(p.1) && (p.1 == 0 || !word(p.1 - 1)) || p.1 == t.len() { return p; }
        }
    }
    pub fn word_around(&self, p: Pos) -> (Pos, Pos) {
        let t = &self.all[p.0].text;
        let is = |i: usize| t.get(i).is_some_and(|c| c.is_alphanumeric() || *c == '_');
        let (mut a, mut b) = (p.1, p.1);
        while a > 0 && is(a - 1) { a -= 1; }
        while is(b) { b += 1; }
        ((p.0, a), (p.0, b))
    }

    pub fn erase(&mut self, forth: bool, word: bool) {
        self.keep(false);
        if self.at == self.mark {
            let p = &mut self.all[self.at.0];
            if !forth && self.at.1 == 0 && p.kind != Kind::Plain { p.kind = Kind::Plain; return; }
            self.mark = match (forth, word) { (f, true) => self.word(self.at, f), (true, _) => self.right(self.at), _ => self.left(self.at) };
        }
        self.cut_out();
    }

    /// Bold and such for the picked words, or for what is typed next.
    pub fn paint(&mut self, bit: u8) {
        let (a, b) = self.picked();
        if a == b {
            self.next = Some(self.now() ^ bit);
            return;
        }
        self.keep(false);
        let has = self.now() & bit != 0;
        for i in a.0..=b.0 {
            let l = &mut self.all[i].look;
            let (from, to) = (if i == a.0 { a.1 } else { 0 }, if i == b.0 { b.1 } else { l.len() });
            for x in &mut l[from..to] { if has { *x &= !bit } else { *x |= bit } }
        }
    }
    /// The looks that all picked words share.
    pub fn now(&self) -> u8 {
        let (a, b) = self.picked();
        if a == b { return self.next.unwrap_or_else(|| a.1.checked_sub(1).and_then(|i| self.all[a.0].look.get(i)).copied().unwrap_or(0)); }
        (a.0..=b.0).flat_map(|i| { let l = &self.all[i].look; l[if i == a.0 { a.1 } else { 0 }..if i == b.0 { b.1 } else { l.len() }].iter() }).fold(0xFF, |s, x| s & x)
    }
    pub fn kind(&self) -> Kind {
        self.all[self.at.0].kind
    }
    pub fn set_kind(&mut self, k: Kind) {
        self.keep(false);
        let (a, b) = self.picked();
        let same = |x: Kind| x == k || k == Kind::Todo && x == Kind::Done;
        let has = self.all[a.0..=b.0].iter().all(|p| same(p.kind));
        for p in &mut self.all[a.0..=b.0] { p.kind = if has { Kind::Plain } else { k }; }
    }
    pub fn tick(&mut self, i: usize) {
        self.keep(false);
        let p = &mut self.all[i];
        p.kind = if p.kind == Kind::Done { Kind::Todo } else { Kind::Done };
    }

    pub fn copied(&self) -> String {
        let (a, b) = self.picked();
        (a.0..=b.0).map(|i| { let t = &self.all[i].text; t[if i == a.0 { a.1 } else { 0 }..if i == b.0 { b.1 } else { t.len() }].iter().collect::<String>() }).collect::<Vec<_>>().join("\r\n")
    }
    pub fn all(&mut self) {
        self.mark = (0, 0);
        self.at = (self.all.len() - 1, self.all[self.all.len() - 1].text.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_come_back_as_they_were() {
        for t in ["", "# Shopping\n- [ ] milk\n- [x] **bread** and *jam*\n- a __b__ ~~c~~ ==d==\n\nplain", "2 * 3 * 4 = 24", "***both*** **a *b* c**", "مرحبا **بالعالم**", "\\# not a title", "\\- not a point"] {
            assert_eq!(Page::read(t).write().replace("\\*", "*"), t, "{t}");
        }
        // what people write by themselves stays what it is
        for t in [r"C:\_a\*.txt", "a**b", "__init__.py", "** x", "x ==", "snake_case_name", "~~", "\\\\", "1 = 1 == 2", "*", "a \\* b"] {
            let mut p = Page::read("");
            p.type_in(t);
            let back = Page::read(&p.write());
            assert_eq!(back.all, p.all, "{t} written as {}", p.write());
        }
        // bold that ends in a space
        let mut p = Page::read("one two three");
        (p.mark, p.at) = ((0, 4), (0, 8));
        p.paint(BOLD);
        assert_eq!(p.write(), "one **two** three");
        assert_eq!(p.now() & BOLD, BOLD);
    }

    #[test]
    fn typing_lists_and_undo() {
        let mut p = Page::read("");
        for c in "- milk".chars() { p.type_in(&c.to_string()); }
        p.enter();
        for c in "eggs".chars() { p.type_in(&c.to_string()); }
        assert_eq!(p.write(), "- milk\n- eggs");
        p.set_kind(Kind::Todo);
        p.tick(1);
        assert_eq!(p.write(), "- milk\n- [x] eggs");
        p.enter();
        p.enter();
        assert_eq!(p.write(), "- milk\n- [x] eggs\n", "Enter in an empty point ends the list");
        p.erase(false, false);
        assert_eq!(p.at, (1, 4));
        p.erase(false, true);
        assert_eq!(p.write(), "- milk\n- [x] ");
        p.undo(false);
        assert_eq!(p.write(), "- milk\n- [x] eggs");
        p.undo(true);
        p.all();
        p.erase(true, false);
        assert_eq!((p.write().as_str(), p.empty()), ("- ", true));
        let mut p = Page::read("a");
        p.type_in("\n# T\n- [ ] x **y**");
        assert_eq!(p.write(), "a\n# T\n- [ ] x **y**");
        p.put_at((0, 0), false);
        assert_eq!(p.word((2, 0), true), (2, 2));
        assert_eq!(p.word_around((2, 2)), ((2, 2), (2, 3)));
        assert_eq!(Page::read("\n\n  Buy a present for the birthday of my sister on Friday").title(), "Buy a present for the birthday of my");
    }

    #[test]
    fn the_first_letter_says_the_side() {
        let r = |t: &str| from_right(&t.chars().collect::<Vec<_>>());
        assert!(r("שלום abc") && r("1. مرحبا") && !r("abc שלום") && !r("123"));
    }
}
