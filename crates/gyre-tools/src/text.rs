//! Reading text whatever its encoding.

use anyhow::Result;
use std::path::Path;

pub fn read(p: &Path) -> Result<String> {
    Ok(decode(&std::fs::read(p)?))
}

pub fn decode(b: &[u8]) -> String {
    if let Some((e, n)) = encoding_rs::Encoding::for_bom(b) {
        return tidy(e.decode_without_bom_handling(&b[n..]).0.into_owned());
    }
    // UTF-16 without a mark has a zero in nearly every other byte
    let zeros = |odd: usize| b.iter().skip(odd).step_by(2).take(400).filter(|v| **v == 0).count();
    if b.len() > 8 {
        let half = (b.len() / 2).min(400);
        if zeros(1) > half * 3 / 5 {
            return tidy(encoding_rs::UTF_16LE.decode_without_bom_handling(b).0.into_owned());
        }
        if zeros(0) > half * 3 / 5 {
            return tidy(encoding_rs::UTF_16BE.decode_without_bom_handling(b).0.into_owned());
        }
    }
    if let Ok(t) = std::str::from_utf8(b) {
        return tidy(t.into());
    }
    tidy(guess(b).decode_without_bom_handling(b).0.into_owned())
}

/// The old alphabet a text was written in, judged by how its letters follow each other.
fn guess(b: &[u8]) -> &'static encoding_rs::Encoding {
    let mut d = chardetng::EncodingDetector::new();
    d.feed(&b[..b.len().min(1 << 20)], true);
    d.guess(None, false)
}

/// Put right a text whose letters came out as nonsense. `None` when there is nothing to mend.
pub fn mend(b: &[u8]) -> Option<String> {
    let plain = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b);
    let Ok(t) = std::str::from_utf8(plain) else { return Some(decode(b)) };
    let mut any = false;
    let out: Vec<String> = t.split('\n').map(|l| match line(l) { Some(n) => { any = true; n } None => l.into() }).collect();
    any.then(|| out.join("\n"))
}

/// One line that was read in the wrong alphabet and saved like that.
fn line(l: &str) -> Option<String> {
    use encoding_rs::*;
    if l.is_ascii() { return None; }
    // read as an old alphabet although it was UTF-8: "Ã©" for "é"
    for e in [WINDOWS_1252, WINDOWS_1251, WINDOWS_1256, WINDOWS_1250, WINDOWS_1253, WINDOWS_1254, WINDOWS_1255] {
        let (b, _, bad) = e.encode(l);
        if bad { continue; }
        if let Ok(t) = std::str::from_utf8(&b) { if t.chars().count() < l.chars().count() { return Some(line(t).unwrap_or_else(|| t.into())); } }
    }
    // read as Western although it was Arabic, Russian, Greek or Hebrew: words of nothing but accents
    let odd = l.chars().filter(|c| ('\u{c0}'..='\u{ff}').contains(c)).count();
    let own = l.chars().filter(|c| c.is_ascii_alphabetic()).count();
    if odd < 4 || own * 3 > odd { return None; }
    let (b, _, bad) = WINDOWS_1252.encode(l);
    if bad { return None; }
    let e = guess(&b);
    let (t, bad) = e.decode_without_bom_handling(&b);
    (!bad && e != WINDOWS_1252 && t.chars().filter(|c| *c as u32 > 0x36f && c.is_alphabetic()).count() * 2 > odd).then(|| t.into_owned())
}

fn tidy(t: String) -> String {
    if t.contains('\r') { t.replace("\r\n", "\n").replace('\r', "\n") } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonsense_becomes_words_again() {
        let twice = |t: &str| encoding_rs::WINDOWS_1252.decode_without_bom_handling(t.as_bytes()).0.into_owned();
        assert_eq!(mend(twice("Été à la plage, déjà vu").as_bytes()).unwrap(), "Été à la plage, déjà vu");
        let arabic = "مرحبا بكم في المدينة الجميلة";
        let old = encoding_rs::WINDOWS_1256.encode(arabic).0.into_owned();
        assert_eq!(mend(&old).unwrap(), arabic);
        let seen = encoding_rs::WINDOWS_1252.decode_without_bom_handling(&old).0.into_owned();
        assert_eq!(mend(format!("Title\n{seen}\nend").as_bytes()).unwrap(), format!("Title\n{arabic}\nend"));
        let russian = encoding_rs::WINDOWS_1251.encode("Привет, как дела сегодня?").0.into_owned();
        assert_eq!(decode(&russian), "Привет, как дела сегодня?");
        for fine in ["Été à la plage", "plain", "مرحبا", "Ça va, Zoë?", "ÇÀÉÈ"] { assert_eq!(mend(fine.as_bytes()), None, "{fine}"); }
    }

    #[test]
    fn every_encoding_reads_the_same() {
        let want = "Été\nñandú";
        let wide: Vec<u8> = want.replace('\n', "\r\n").encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(decode(want.as_bytes()), want);
        assert_eq!(decode(&[&[0xff, 0xfe], &wide[..]].concat()), want);
        assert_eq!(decode(b"\xc9t\xe9\r\n\xf1and\xfa"), want);
        let long: Vec<u8> = "plain words in wide letters".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(decode(&long), "plain words in wide letters");
    }
}
