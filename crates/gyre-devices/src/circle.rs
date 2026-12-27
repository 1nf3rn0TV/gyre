//! Who belongs together. There is no account and no server that knows it:
//! every device has a key of its own, and a device that is in vouches for the ones that join.

use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use iroh::{PublicKey, SecretKey, Signature};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// What a device says about itself, signed by itself.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Card {
    pub id: String,
    pub name: String,
    /// `pc`, `laptop`, `phone`, `tablet` or `server`.
    pub kind: String,
    /// Milliseconds since 1970. The newest one counts.
    pub at: u64,
    pub sig: String,
}

/// Somebody who is in says that this device is in, or no longer.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Vouch {
    pub id: String,
    pub at: u64,
    pub gone: bool,
    pub by: String,
    pub sig: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Member {
    pub card: Card,
    pub vouch: Vouch,
}

pub fn now() -> u64 {
    std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64)
}

pub fn sign(key: &SecretKey, words: &[u8]) -> String {
    B64.encode(key.sign(words).to_bytes())
}
/// Whether this device said these words.
pub fn right(by: &str, words: &[u8], sig: &str) -> bool {
    let s = B64.decode(sig).ok().and_then(|s| <[u8; 64]>::try_from(s).ok());
    let (Ok(k), Some(s)) = (PublicKey::from_str(by), s) else { return false };
    k.verify(words, &Signature::from_bytes(&s)).is_ok()
}

/// Names are shown to people: no line breaks and nothing endless.
pub fn tidy(name: &str) -> String {
    name.chars().filter(|c| !c.is_control() && !('\u{202a}'..='\u{202e}').contains(c) && !('\u{2066}'..='\u{2069}').contains(c)).take(40).collect::<String>().trim().to_string()
}

impl Card {
    pub fn new(key: &SecretKey, name: &str, kind: &str, at: u64) -> Card {
        let mut c = Card { id: key.public().to_string(), name: tidy(name), kind: kind.into(), at, sig: String::new() };
        c.sig = sign(key, c.words().as_bytes());
        c
    }
    fn words(&self) -> String {
        serde_json::json!(["gyre card", self.id, self.name, self.kind, self.at]).to_string()
    }
    pub fn holds(&self) -> bool {
        self.name == tidy(&self.name) && self.kind.len() < 20 && right(&self.id, self.words().as_bytes(), &self.sig)
    }
}

impl Vouch {
    pub fn new(key: &SecretKey, id: &str, gone: bool, at: u64) -> Vouch {
        let mut v = Vouch { id: id.into(), at, gone, by: key.public().to_string(), sig: String::new() };
        v.sig = sign(key, v.words().as_bytes());
        v
    }
    fn words(&self) -> String {
        serde_json::json!(["gyre vouch", self.id, self.at, self.gone, self.by]).to_string()
    }
    pub(crate) fn holds(&self) -> bool {
        right(&self.by, self.words().as_bytes(), &self.sig)
    }
}

/// Everything this device knows about itself and the others.
pub struct Circle {
    pub key: SecretKey,
    pub me: Card,
    /// My own devices, with those that were taken out.
    pub mine: Vec<Member>,
    /// Devices of other people.
    pub friends: Vec<Card>,
    pub mail: Option<Mail>,
    /// The address this device was signed out from. What others say about it does not count then.
    pub off: String,
    file: PathBuf,
}

/// Signed in with this address.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Mail {
    pub address: String,
    #[serde(default)]
    pub waits: bool,
    /// Those that can say yes while it waits.
    #[serde(default)]
    pub on: Vec<Card>,
}

#[derive(Serialize, Deserialize, Default)]
struct Kept {
    key: String,
    me: Card,
    #[serde(default)]
    mine: Vec<Member>,
    #[serde(default)]
    friends: Vec<Card>,
    #[serde(default)]
    mail: Option<Mail>,
    #[serde(default)]
    off: String,
}

impl Circle {
    /// Read it, or begin a new one.
    pub fn open(file: &Path, name: &str, kind: &str) -> Result<Circle> {
        if let Ok(b) = std::fs::read(file) {
            // a file that cannot be read any more, from another account or PC, is kept beside the new one
            let old = serde_json::from_slice::<Kept>(&b).ok().and_then(|k| {
                let key = SecretKey::from_bytes(&crate::vault::open(&k.key).ok()?.try_into().ok()?);
                (key.public().to_string() == k.me.id).then_some(Circle { key, me: k.me, mine: k.mine, friends: k.friends, mail: k.mail, off: k.off, file: file.into() })
            });
            if let Some(c) = old { return Ok(c); }
            let _ = std::fs::rename(file, file.with_extension("old"));
        }
        let key = SecretKey::generate();
        Ok(Circle { me: Card::new(&key, name, kind, now()), key, mine: vec![], friends: vec![], mail: None, off: String::new(), file: file.into() })
    }
    /// Whether anybody was ever linked with this device.
    pub fn alone(&self) -> bool {
        self.friends.is_empty() && self.others().is_empty()
    }
    pub fn save(&self) -> Result<()> {
        let k = Kept { key: crate::vault::shut(&self.key.to_bytes())?, me: self.me.clone(), mine: self.mine.clone(), friends: self.friends.clone(), mail: self.mail.clone(), off: self.off.clone() };
        if let Some(d) = self.file.parent() { std::fs::create_dir_all(d)?; }
        let new = self.file.with_extension("new");
        std::fs::write(&new, serde_json::to_vec_pretty(&k)?)?;
        std::fs::rename(&new, &self.file).context("devices.json could not be written")
    }

    pub fn call(&mut self, name: &str, kind: &str) {
        self.me = Card::new(&self.key, name, kind, now().max(self.me.at + 1));
    }

    fn is_in(&self, id: &str) -> bool {
        id == self.me.id || self.mine.iter().any(|m| m.vouch.id == id && !m.vouch.gone)
    }
    /// My other devices.
    pub fn others(&self) -> Vec<&Card> {
        self.mine.iter().filter(|m| !m.vouch.gone && m.vouch.id != self.me.id).map(|m| &m.card).collect()
    }
    /// Some for a device that may talk to this one, and whether it is mine.
    pub fn knows(&self, id: &str) -> Option<(Card, bool)> {
        self.others().into_iter().find(|c| c.id == id).map(|c| (c.clone(), true)).or_else(|| self.friends.iter().find(|c| c.id == id).map(|c| (c.clone(), false)))
    }

    /// Take this device in.
    pub fn take(&mut self, card: &Card) {
        let at = self.mine.iter().find(|m| m.vouch.id == card.id).map_or(0, |m| m.vouch.at + 1).max(now());
        self.friends.retain(|f| f.id != card.id);
        self.put(Member { card: card.clone(), vouch: Vouch::new(&self.key, &card.id, false, at) });
    }
    /// Take it out again, here and for everybody who hears of it.
    pub fn put_out(&mut self, id: &str) {
        self.friends.retain(|f| f.id != id);
        if let Some(m) = self.mine.iter().find(|m| m.vouch.id == id).cloned() {
            self.put(Member { vouch: Vouch::new(&self.key, id, true, now().max(m.vouch.at + 1)), card: m.card });
        }
    }
    /// Forget every other device. They are not told by this.
    pub fn leave(&mut self) {
        (self.mine, self.friends, self.mail) = (vec![], vec![], None);
    }

    fn put(&mut self, m: Member) {
        match self.mine.iter_mut().find(|o| o.vouch.id == m.vouch.id) {
            Some(o) => *o = m,
            None => self.mine.push(m),
        }
    }

    /// What to tell another device of mine.
    pub fn tell(&self) -> Vec<Member> {
        let mut v = self.mine.clone();
        for m in &mut v { if m.vouch.id == self.me.id { m.card = self.me.clone(); } }
        v
    }

    /// The same as if this one was mine already. Nothing is kept: whether it is, it says itself.
    pub fn tell_with(&mut self, card: &Card) -> Vec<Member> {
        let was = (self.mine.clone(), self.friends.clone());
        self.take(card);
        let v = self.tell();
        (self.mine, self.friends) = was;
        v
    }

    /// Take over what another device knows. True when something was new.
    /// The word of a device that is in counts. A stranger has to bring the word of one that is in.
    pub fn hear(&mut self, from: &str, theirs: &[Member]) -> bool {
        let mut any = false;
        loop {
            let mut more = false;
            for m in theirs {
                if m.card.id != m.vouch.id || !m.card.holds() || !m.vouch.holds() || !self.is_in(from) && !self.is_in(&m.vouch.by) { continue; }
                let old = self.mine.iter().find(|o| o.vouch.id == m.vouch.id).cloned();
                let mut new = old.clone().unwrap_or_else(|| m.clone());
                if m.vouch.at > new.vouch.at { new.vouch = m.vouch.clone(); }
                if m.card.at > new.card.at { new.card = m.card.clone(); }
                if old.as_ref() != Some(&new) { self.put(new); more = true; }
            }
            any |= more;
            if !more { return any; }
        }
    }
    /// This device was taken out by another one.
    pub fn out(&self) -> bool {
        self.mine.iter().any(|m| m.vouch.id == self.me.id && m.vouch.gone)
    }
    /// A newer name of somebody who is known.
    pub fn renamed(&mut self, c: &Card) -> bool {
        if !c.holds() { return false; }
        let old = self.mine.iter_mut().map(|m| &mut m.card).chain(self.friends.iter_mut()).find(|o| o.id == c.id && o.at < c.at);
        old.map(|o| *o = c.clone()).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(name: &str) -> Circle {
        Circle::open(&std::env::temp_dir().join(format!("gyre-circle-{}-{name}.json", std::process::id())), name, "pc").unwrap()
    }
    fn names(c: &Circle) -> Vec<String> {
        let mut v: Vec<String> = c.others().iter().map(|o| o.name.clone()).collect();
        v.sort();
        v
    }

    #[test]
    fn who_belongs_together_spreads_by_itself() {
        let (mut a, mut b, mut c, mut d) = (one("a"), one("b"), one("c"), one("d"));
        // a and b link, c and d link, then b and c: everybody belongs together
        for (x, y) in [(&mut a, &mut b), (&mut c, &mut d)] { x.take(&y.me); y.take(&x.me); }
        b.take(&c.me.clone());
        c.take(&b.me.clone());
        let (tb, tc) = (b.tell(), c.tell());
        assert!(b.hear(&c.me.id, &tc) && c.hear(&b.me.id, &tb));
        assert_eq!((names(&b), names(&c)), (vec!["a".to_string(), "c".into(), "d".into()], vec!["a".to_string(), "b".into(), "d".into()]));
        assert!(a.hear(&b.me.id, &b.tell()) && !a.hear(&b.me.id, &b.tell()));
        assert_eq!(names(&a), ["b", "c", "d"]);
        // a new name goes round, an old one does not come back
        let old = d.tell();
        d.call("the new d", "laptop");
        assert!(c.renamed(&d.me) && a.hear(&c.me.id, &c.tell()) && !a.hear(&c.me.id, &old));
        assert_eq!(names(&a), ["b", "c", "the new d"]);
        // one that is taken out stays out, and its word no longer counts
        a.put_out(&d.me.id);
        assert!(b.hear(&a.me.id, &a.tell()));
        let mut e = one("e");
        d.take(&e.me);
        e.take(&d.me);
        assert!(!b.hear(&d.me.id, &d.tell()), "d is out and cannot bring e in");
        assert_eq!(names(&b), ["a", "c"]);
        assert!(d.hear(&c.me.id, &a.tell()) && d.out());
        // one that joined elsewhere brings the word of a device that is in
        let mut f = one("f");
        a.take(&f.me);
        f.take(&a.me);
        f.hear(&a.me.id, &a.tell());
        assert!(b.hear(&f.me.id, &f.tell()));
        assert_eq!(names(&b), ["a", "c", "f"]);
    }

    #[test]
    fn a_stranger_and_a_forger_stay_out() {
        let (mut a, mut b, mut x) = (one("a2"), one("b2"), one("x2"));
        a.take(&b.me);
        b.take(&a.me);
        x.take(&a.me);
        x.take(&x.me.clone());
        assert!(!a.hear(&x.me.id, &x.tell()));
        let mut t = b.tell();
        t[0].vouch.id = x.me.id.clone();
        t[0].card = x.me.clone();
        assert!(!a.hear(&x.me.id, &t), "a signature belongs to one device only");
        let mut c = b.me.clone();
        c.name = "Bank".into();
        c.at += 5;
        assert!(!a.renamed(&c));
        assert_eq!(tidy("  Yu\nme\u{202e} "), "Yume");
    }

    #[test]
    fn the_key_is_kept_and_not_in_the_clear() {
        let mut a = one("keep");
        a.take(&one("other").me);
        a.save().unwrap();
        let text = std::fs::read_to_string(&a.file).unwrap();
        let hex: String = a.key.to_bytes().iter().map(|b| format!("{b:02x}")).collect();
        assert!(!text.contains(&hex));
        let b = one("keep");
        assert_eq!((b.me.clone(), names(&b)), (a.me.clone(), vec!["other".to_string()]));
        std::fs::remove_file(&a.file).unwrap();
    }
}
