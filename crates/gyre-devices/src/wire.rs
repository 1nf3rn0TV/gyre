//! What two devices say to each other: a length, then JSON. Files follow as plain bytes in streams of their own.

use crate::circle::{Card, Member};
use anyhow::{bail, Context, Result};
use iroh::endpoint::{RecvStream, SendStream};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

/// No message is longer, however many files there are.
const MOST: usize = 64 << 20;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Item {
    /// With `/` between folders.
    pub path: String,
    pub size: u64,
    /// When it was last changed, in milliseconds since 1970.
    #[serde(default)]
    pub at: u64,
    #[serde(default)]
    pub folder: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Msg {
    Hello { card: Card, mine: Vec<Member>, #[serde(default)] mail: String },
    Offer { id: String, items: Vec<Item>, #[serde(default)] text: String, #[serde(default)] small: String },
    /// So many bytes have arrived by now.
    Far { have: u64 },
    /// What is there already: file, part of it, bytes of that part.
    Yes { have: Vec<(u32, u32, u32)> },
    No { why: String },
    /// Everything arrived.
    Done,
}

/// Files travel in parts of this size, so that several lines can carry one file.
pub const PART: u64 = 4 << 20;
/// How many parts a file has. An empty one has to be made as well.
pub fn parts(size: u64) -> u32 {
    size.div_ceil(PART).max(1) as u32
}
/// The bytes in this part.
pub fn long(size: u64, part: u32) -> u32 {
    size.saturating_sub(part as u64 * PART).min(PART) as u32
}

/// The first words of a stream with a part of a file.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Head {
    pub id: String,
    pub item: u32,
    pub part: u32,
    pub from: u32,
}

/// A device that signed in with the same mail knocks.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Join {
    pub card: Card,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Joined {
    /// A person has to say yes.
    Waits,
    In,
    No,
}

/// Linking two devices with a code.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Link {
    Knock { proof: String, card: Card },
    /// Who it is that showed the code, signed for this one connection.
    Me { card: Card, sig: String, mine: bool },
    Yes { mine: Vec<Member> },
    No,
}

pub async fn say<T: Serialize>(s: &mut SendStream, t: &T) -> Result<()> {
    let b = serde_json::to_vec(t)?;
    if b.len() > MOST { bail!("These are too many files at once"); }
    s.write_all(&(b.len() as u32).to_le_bytes()).await?;
    s.write_all(&b).await?;
    Ok(())
}

pub async fn hear<T: DeserializeOwned>(r: &mut RecvStream) -> Result<T> {
    let mut n = [0u8; 4];
    r.read_exact(&mut n).await?;
    let n = u32::from_le_bytes(n) as usize;
    if n > MOST { bail!("too long"); }
    // memory grows with what arrives, not with what was promised
    let mut b = Vec::with_capacity(n.min(1 << 16));
    while b.len() < n {
        let c = r.read_chunk((n - b.len()).min(1 << 20)).await?.context("ended early")?;
        b.extend_from_slice(&c);
    }
    Ok(serde_json::from_slice(&b)?)
}

/// A path from another device, made harmless: it stays inside, and Windows can write it.
pub fn safe(path: &str) -> Option<std::path::PathBuf> {
    let mut out = std::path::PathBuf::new();
    for p in path.split(['/', '\\']) {
        if p.is_empty() || p == "." { continue; }
        if p == ".." { return None; }
        let mut n: String = p.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
        while n.ends_with(['.', ' ']) { n.pop(); }
        let stem = n.split('.').next().unwrap_or("").trim().to_uppercase();
        let port = |a: &str| stem.strip_prefix(a).is_some_and(|r| r.chars().count() == 1 && r.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c)));
        if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str()) || port("COM") || port("LPT") { n.insert(0, '_'); }
        if n.is_empty() { n.push('_'); }
        // Windows counts 255 to a name
        while n.encode_utf16().count() > 200 { n.pop(); }
        out.push(n);
    }
    (out.components().count() > 0 && out.components().count() < 60).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_from_elsewhere_stays_inside() {
        let s = |t: &str| safe(t).map(|p| p.to_string_lossy().replace('\\', "/"));
        assert_eq!(s("Holiday/Day 1/a.jpg").as_deref(), Some("Holiday/Day 1/a.jpg"));
        assert_eq!(s("C:\\Windows\\x.dll").as_deref(), Some("C_/Windows/x.dll"));
        assert_eq!(s("/etc/passwd").as_deref(), Some("etc/passwd"));
        assert_eq!(s("a.txt:hidden").as_deref(), Some("a.txt_hidden"));
        assert_eq!(s("nul.txt/com1/COM12/con ").as_deref(), Some("_nul.txt/_com1/COM12/_con"));
        assert_eq!(s("tail. . /x").as_deref(), Some("tail/x"));
        assert_eq!((s("../a"), s("a/../../b"), s(""), s("///")), (None, None, None, None));
        assert!(safe(&"é".repeat(300)).unwrap().to_string_lossy().chars().count() == 200);
    }
}
