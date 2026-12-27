//! Photos that move: the short film phones hide behind a picture, and making such a photo from a picture and a film.

use anyhow::{anyhow, bail, Result};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Whether there is likely a film inside, from a look at both ends of the file.
pub fn has(f: &Path) -> bool {
    let look = || -> std::io::Result<bool> {
        let mut r = std::fs::File::open(f)?;
        let len = r.metadata()?.len();
        let mut b = vec![0; 96 << 10];
        let n = r.read(&mut b)?;
        let any = |b: &[u8]| [&b"MotionPhoto"[..], b"MicroVideo"].iter().any(|w| b.windows(w.len()).any(|x| x == *w));
        if any(&b[..n]) { return Ok(true); }
        r.seek(SeekFrom::Start(len.saturating_sub(4096)))?;
        let n = r.read(&mut b)?;
        Ok(any(&b[..n]))
    };
    look().unwrap_or(false)
}

/// The film behind a picture.
pub fn film(b: &[u8]) -> Option<&[u8]> {
    let size = |i: usize| b.get(i..i + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]) as usize);
    // a film begins with a box called `ftyp`; the picture itself may do so too, at its very start
    let from = b.windows(4).enumerate().filter(|(_, w)| w == b"ftyp").map(|(i, _)| i).filter(|i| *i > 512).map(|i| i - 4).find(|i| size(*i).is_some_and(|n| (12..=256).contains(&n)))?;
    // walk over its boxes, so what stands behind it is left out
    let (mut at, mut film) = (from, false);
    while let (Some(n), Some(name)) = (size(at), b.get(at + 4..at + 8)) {
        if !name.iter().all(|c| c.is_ascii_alphanumeric() || *c == b' ') { break; }
        let n = match n { 0 => b.len() - at, 1 => usize::try_from(u64::from_be_bytes(b.get(at + 8..at + 16)?.try_into().ok()?)).ok()?, n => n };
        if n < 8 || at + n > b.len() { break; }
        film |= name == b"moov";
        at += n;
    }
    film.then(|| &b[from..at])
}

/// A photo as Android writes it: a JPEG, a note about the film, and the film behind it.
pub fn make(jpg: &[u8], film: &[u8]) -> Result<Vec<u8>> {
    if !jpg.starts_with(&[0xff, 0xd8]) { bail!("The picture has to be a JPEG") }
    if film.get(4..8) != Some(b"ftyp") { return Err(anyhow!("The film has to be an MP4")); }
    let note = format!("http://ns.adobe.com/xap/1.0/\0<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description xmlns:GCamera=\"http://ns.google.com/photos/1.0/camera/\" xmlns:Container=\"http://ns.google.com/photos/1.0/container/\" xmlns:Item=\"http://ns.google.com/photos/1.0/container/item/\" GCamera:MotionPhoto=\"1\" GCamera:MotionPhotoVersion=\"1\" GCamera:MotionPhotoPresentationTimestampUs=\"0\" GCamera:MicroVideo=\"1\" GCamera:MicroVideoVersion=\"1\" GCamera:MicroVideoOffset=\"{0}\"><Container:Directory><rdf:Seq><rdf:li rdf:parseType=\"Resource\"><Container:Item Item:Mime=\"image/jpeg\" Item:Semantic=\"Primary\" Item:Length=\"0\" Item:Padding=\"0\"/></rdf:li><rdf:li rdf:parseType=\"Resource\"><Container:Item Item:Mime=\"video/mp4\" Item:Semantic=\"MotionPhoto\" Item:Length=\"{0}\" Item:Padding=\"0\"/></rdf:li></rdf:Seq></Container:Directory></rdf:Description></rdf:RDF></x:xmpmeta>", film.len());
    // the notes of the camera come first, as every reader expects
    let mut at = 2;
    while jpg.get(at) == Some(&0xff) && matches!(jpg.get(at + 1), Some(0xe0 | 0xe1)) {
        if jpg[at + 1] == 0xe1 && !jpg[at + 4..].starts_with(b"Exif") { break; }
        at += 2 + u16::from_be_bytes([jpg[at + 2], jpg[at + 3]]) as usize;
    }
    let mut o = jpg[..at].to_vec();
    o.extend([0xff, 0xe1]);
    o.extend(((note.len() + 2) as u16).to_be_bytes());
    o.extend(note.as_bytes());
    o.extend(&jpg[at..]);
    o.extend(film);
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_goes_in_and_comes_out_again() {
        let mut film = Vec::new();
        for (name, body) in [(b"ftyp", &b"mp42\0\0\0\0isom"[..]), (b"moov", &[7; 40]), (b"mdat", &[9; 900])] {
            film.extend(((body.len() + 8) as u32).to_be_bytes());
            film.extend(name);
            film.extend(body);
        }
        let mut jpg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpg).encode(&[120; 64 * 64 * 3], 64, 64, image::ExtendedColorType::Rgb8).unwrap();
        let mut b = make(&jpg, &film).unwrap();
        assert_eq!(self::film(&b), Some(&film[..]));
        assert_eq!(image::load_from_memory(&b).unwrap().width(), 64);
        // what another maker puts behind it stays out
        b.extend(b"\0\0\0\x05SEFH\0\0MotionPhoto_Data");
        assert_eq!(self::film(&b), Some(&film[..]));
        assert_eq!(self::film(&jpg), None);
    }
}
