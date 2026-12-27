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
    if let Ok(t) = std::str::from_utf8(b) {
        return tidy(t.into());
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
    tidy(encoding_rs::WINDOWS_1252.decode_without_bom_handling(b).0.into_owned())
}

fn tidy(t: String) -> String {
    if t.contains('\r') { t.replace("\r\n", "\n").replace('\r', "\n") } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;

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
