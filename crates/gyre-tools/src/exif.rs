//! The notes a camera leaves in a picture: reading them, moving their dates, taking them out.

use anyhow::{anyhow, Result};

/// A block of notes, always starting with `II*` or `MM*`.
#[derive(Debug, Clone, PartialEq)]
pub struct Exif(pub Vec<u8>);

#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub group: &'static str,
    pub id: u16,
    pub text: String,
    kind: u16,
    at: usize,
    count: usize,
}

const NAMES: &[(&str, u16, &str)] = &[
    ("main", 0x010f, "Camera brand"), ("main", 0x0110, "Camera"), ("main", 0x0112, "Orientation"), ("main", 0x0131, "Software"), ("main", 0x0132, "Changed"),
    ("main", 0x010e, "Description"), ("main", 0x013b, "Author"), ("main", 0x8298, "Copyright"), ("exif", 0x829a, "Exposure time"), ("exif", 0x829d, "Aperture"),
    ("exif", 0x8827, "ISO"), ("exif", 0x9003, "Taken"), ("exif", 0x9004, "Digitised"), ("exif", 0x920a, "Focal length"), ("exif", 0xa405, "Focal length (35 mm)"),
    ("exif", 0x9209, "Flash"), ("exif", 0xa433, "Lens brand"), ("exif", 0xa434, "Lens"), ("exif", 0xa430, "Owner"), ("exif", 0xa431, "Serial number"),
    ("exif", 0x9286, "Comment"), ("exif", 0x9011, "Time zone"),
];

impl Tag {
    pub fn name(&self) -> Option<&'static str> {
        NAMES.iter().find(|n| n.0 == self.group && n.1 == self.id).map(|n| n.2)
    }
}

impl Exif {
    /// Find the notes in any picture file.
    pub fn find(file: &[u8]) -> Option<Exif> {
        let tiff = |b: &[u8]| b.starts_with(b"II*\0") || b.starts_with(b"MM\0*");
        if file.starts_with(&[0xff, 0xd8]) {
            for (mark, body) in jpeg_parts(file).ok()?.0 {
                if mark == 0xe1 && body.starts_with(b"Exif\0\0") && tiff(&body[6..]) {
                    return Some(Exif(body[6..].to_vec()));
                }
            }
            return None;
        }
        if file.starts_with(b"\x89PNG") {
            return png_parts(file).ok()?.into_iter().find(|p| &p.0 == b"eXIf" && tiff(p.1)).map(|p| Exif(p.1.to_vec()));
        }
        if file.starts_with(b"RIFF") {
            let e = riff_parts(file).into_iter().find(|p| &p.0 == b"EXIF")?.1;
            let e = e.strip_prefix(b"Exif\0\0").unwrap_or(e);
            return tiff(e).then(|| Exif(e.to_vec()));
        }
        if tiff(file) {
            return Some(Exif(file.to_vec()));
        }
        // HEIC and AVIF keep them as they are somewhere in the file
        let at = file.windows(10).position(|w| w.starts_with(b"Exif\0\0") && tiff(&w[6..]))? + 6;
        Some(Exif(file[at..(at + 65_000).min(file.len())].to_vec()))
    }

    fn u16(&self, at: usize) -> Option<u16> {
        let b: [u8; 2] = self.0.get(at..at + 2)?.try_into().ok()?;
        Some(if self.0[0] == b'I' { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    }
    fn u32(&self, at: usize) -> Option<u32> {
        let b: [u8; 4] = self.0.get(at..at + 4)?.try_into().ok()?;
        Some(if self.0[0] == b'I' { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    }

    pub fn tags(&self) -> Vec<Tag> {
        let mut out = Vec::new();
        if let Some(at) = self.u32(4) {
            self.walk(at as usize, "main", &mut out, 0);
        }
        out
    }

    fn walk(&self, at: usize, group: &'static str, out: &mut Vec<Tag>, deep: u8) -> Option<()> {
        if deep > 3 {
            return None;
        }
        let n = self.u16(at)? as usize;
        for i in 0..n.min(512) {
            let e = at + 2 + i * 12;
            let (id, kind, count) = (self.u16(e)?, self.u16(e + 2)?, self.u32(e + 4)? as usize);
            let size = match kind { 1 | 2 | 6 | 7 => 1, 3 | 8 => 2, 4 | 9 | 11 => 4, 5 | 10 | 12 => 8, _ => continue };
            let long = count.saturating_mul(size);
            let pos = if long <= 4 { e + 8 } else { self.u32(e + 8)? as usize };
            if pos.saturating_add(long) > self.0.len() {
                continue;
            }
            match (group, id) {
                ("main", 0x8769) => { self.walk(self.u32(e + 8)? as usize, "exif", out, deep + 1); }
                ("main", 0x8825) => { self.walk(self.u32(e + 8)? as usize, "gps", out, deep + 1); }
                _ => out.push(Tag { group, id, kind, at: pos, count, text: self.text(kind, pos, count) }),
            }
        }
        Some(())
    }

    fn ratio(&self, at: usize) -> Option<f64> {
        let (a, b) = (self.u32(at)?, self.u32(at + 4)?);
        (b != 0).then(|| a as f64 / b as f64)
    }

    fn text(&self, kind: u16, at: usize, count: usize) -> String {
        match kind {
            2 | 7 => String::from_utf8_lossy(&self.0[at..at + count]).trim_matches(|c: char| c == '\0' || c.is_whitespace()).chars().filter(|c| !c.is_control()).take(200).collect(),
            3 => (0..count.min(4)).filter_map(|i| self.u16(at + i * 2)).map(|v| v.to_string()).collect::<Vec<_>>().join(" "),
            4 | 9 => (0..count.min(4)).filter_map(|i| self.u32(at + i * 4)).map(|v| v.to_string()).collect::<Vec<_>>().join(" "),
            5 | 10 => (0..count.min(4)).filter_map(|i| self.ratio(at + i * 8)).map(|v| if v > 0.0 && v < 0.5 { format!("1/{:.0}", 1.0 / v) } else { format!("{}", (v * 100.0).round() / 100.0) }).collect::<Vec<_>>().join(" "),
            _ => String::new(),
        }
    }

    /// Where the picture was taken, as latitude and longitude.
    pub fn place(&self) -> Option<(f64, f64)> {
        let tags = self.tags();
        let get = |id: u16| tags.iter().find(|t| t.group == "gps" && t.id == id);
        let deg = |t: &Tag| Some(self.ratio(t.at)? + self.ratio(t.at + 8)? / 60.0 + self.ratio(t.at + 16).unwrap_or(0.0) / 3600.0);
        let lat = deg(get(2).filter(|t| t.count == 3)?)? * if get(1).is_some_and(|t| t.text == "S") { -1.0 } else { 1.0 };
        let lon = deg(get(4).filter(|t| t.count == 3)?)? * if get(3).is_some_and(|t| t.text == "W") { -1.0 } else { 1.0 };
        (lat != 0.0 || lon != 0.0).then_some((lat, lon))
    }

    /// The picture has been turned for real, so the note about turning it must go.
    pub fn upright(mut self) -> Exif {
        for t in self.tags().into_iter().filter(|t| t.id == 0x0112 && t.kind == 3) {
            let one = if self.0[0] == b'I' { [1, 0] } else { [0, 1] };
            self.0[t.at..t.at + 2].copy_from_slice(&one);
        }
        self
    }

    /// Move every date by so many minutes. Returns how many were moved.
    pub fn shift(&mut self, minutes: i64) -> usize {
        let mut n = 0;
        for t in self.tags().into_iter().filter(|t| t.kind == 2 && t.count >= 19) {
            if let Some(new) = shift_date(&self.0[t.at..t.at + 19], minutes) {
                self.0[t.at..t.at + 19].copy_from_slice(new.as_bytes());
                n += 1;
            }
        }
        n
    }

    /// Only the way up, for files whose notes are taken out but that still have to be turned to be seen.
    fn only_turn(&self) -> Option<Exif> {
        let v = self.tags().into_iter().find(|t| t.id == 0x0112)?.text.parse::<u8>().ok().filter(|v| (2..=8).contains(v))?;
        Some(Exif(vec![b'I', b'I', b'*', 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, v, 0, 0, 0, 0, 0, 0, 0]))
    }
}

/// `2026:12:27 18:30:00` moved by some minutes.
pub fn shift_date(d: &[u8], minutes: i64) -> Option<String> {
    let s = std::str::from_utf8(d).ok()?;
    let v: Vec<i64> = s.split([':', ' ', '-', 'T']).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [y, mo, da, h, mi, se] = v[..] else { return None };
    if y < 1 || !(1..=12).contains(&mo) || !(1..=31).contains(&da) {
        return None;
    }
    let all = days(y, mo, da) * 1440 + h * 60 + mi + minutes;
    let (y, mo, da) = date(all.div_euclid(1440));
    let m = all.rem_euclid(1440);
    Some(format!("{y:04}:{mo:02}:{da:02} {:02}:{:02}:{se:02}", m / 60, m % 60))
}

/// Days since 1 January 1970, and back.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
pub fn date(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

type Parts<'a> = (Vec<(u8, &'a [u8])>, &'a [u8]);

/// The parts of a JPEG before the picture itself, and the rest of the file.
fn jpeg_parts(b: &[u8]) -> Result<Parts<'_>> {
    let (mut i, mut out) = (2, Vec::new());
    let bad = || anyhow!("This JPEG is broken");
    loop {
        while b.get(i) == Some(&0xff) && b.get(i + 1) == Some(&0xff) {
            i += 1;
        }
        let (Some(0xff), Some(&mark)) = (b.get(i), b.get(i + 1)) else { return Err(bad()) };
        if mark == 0xda {
            return Ok((out, &b[i..]));
        }
        let n = u16::from_be_bytes([*b.get(i + 2).ok_or_else(bad)?, *b.get(i + 3).ok_or_else(bad)?]) as usize;
        out.push((mark, b.get(i + 4..i + 2 + n).ok_or_else(bad)?));
        i += 2 + n;
    }
}

fn png_parts(b: &[u8]) -> Result<Vec<([u8; 4], &[u8])>> {
    let (mut i, mut out) = (8, Vec::new());
    while i + 12 <= b.len() {
        let n = u32::from_be_bytes(b[i..i + 4].try_into()?) as usize;
        out.push((b[i + 4..i + 8].try_into()?, b.get(i + 8..i + 8 + n).ok_or_else(|| anyhow!("This PNG is broken"))?));
        i += 12 + n;
    }
    Ok(out)
}

fn riff_parts(b: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let (mut i, mut out) = (12, Vec::new());
    while i + 8 <= b.len() {
        let n = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        let Some(body) = b.get(i + 8..i + 8 + n) else { break };
        out.push(([b[i], b[i + 1], b[i + 2], b[i + 3]], body));
        i += 8 + n + (n & 1);
    }
    out
}

/// Put these notes in a file that Gyre wrote. Formats that can not hold them stay as they are.
pub fn put(file: &[u8], notes: &Exif) -> Option<Vec<u8>> {
    rewrite(file, Some(notes)).ok().flatten()
}

/// Take out every note, without touching the picture. `None` when the format is not one Gyre can do this for.
pub fn strip(file: &[u8]) -> Result<Option<Vec<u8>>> {
    let turn = Exif::find(file).and_then(|e| e.only_turn());
    rewrite(file, turn.as_ref())
}

fn rewrite(file: &[u8], notes: Option<&Exif>) -> Result<Option<Vec<u8>>> {
    if file.starts_with(&[0xff, 0xd8]) {
        let (parts, rest) = jpeg_parts(file)?;
        let mut out = vec![0xff, 0xd8];
        let mut add = |m: u8, body: &[u8]| {
            out.extend([0xff, m]);
            out.extend(((body.len() + 2) as u16).to_be_bytes());
            out.extend(body);
        };
        for (m, body) in parts.iter().filter(|p| p.0 == 0xe0) {
            add(*m, body);
        }
        if let Some(n) = notes.filter(|n| n.0.len() < 65_000) {
            add(0xe1, &[b"Exif\0\0", &n.0[..]].concat());
        }
        for (m, body) in parts {
            // keep what is needed to draw it: colour profile, Adobe's colour note, tables
            let keep = match m { 0xe0 => false, 0xe2 => body.starts_with(b"ICC_PROFILE"), 0xee => true, 0xe1..=0xef | 0xfe => false, _ => true };
            if keep {
                add(m, body);
            }
        }
        // phones hide a small film or a second picture after the end
        let end = rest.windows(2).enumerate().filter(|(_, w)| w == &[0xff, 0xd9]).map(|(i, _)| i + 2).next().unwrap_or(rest.len());
        out.extend(&rest[..end]);
        return Ok(Some(out));
    }
    if file.starts_with(b"\x89PNG") {
        let mut out = file[..8].to_vec();
        let mut add = |t: &[u8; 4], body: &[u8]| {
            out.extend((body.len() as u32).to_be_bytes());
            let from = out.len();
            out.extend(t);
            out.extend(body);
            let mut crc = flate2::Crc::new();
            crc.update(&out[from..]);
            out.extend(crc.sum().to_be_bytes());
        };
        for (t, body) in png_parts(file)? {
            if &t == b"IDAT" || !matches!(&t, b"tEXt" | b"zTXt" | b"iTXt" | b"eXIf" | b"tIME" | b"caBX" | b"dSIG") {
                add(&t, body);
            }
            if let (b"IHDR", Some(n)) = (&t, notes) {
                add(b"eXIf", &n.0);
            }
        }
        return Ok(Some(out));
    }
    if file.starts_with(b"RIFF") && file.get(8..12) == Some(b"WEBP") {
        let mut parts: Vec<([u8; 4], Vec<u8>)> = riff_parts(file).into_iter().filter(|p| !matches!(&p.0, b"EXIF" | b"XMP ")).map(|p| (p.0, p.1.to_vec())).collect();
        if let Some((_, v)) = parts.iter_mut().find(|p| &p.0 == b"VP8X") {
            v[0] &= !0b1100;
        }
        let mut body = b"WEBP".to_vec();
        for (t, p) in parts {
            body.extend(t);
            body.extend((p.len() as u32).to_le_bytes());
            body.extend(&p);
            if p.len() & 1 == 1 {
                body.push(0);
            }
        }
        let mut out = b"RIFF".to_vec();
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
        return Ok(Some(out));
    }
    Ok(None)
}

/// Move the dates inside a photo file, leaving the picture as it is.
pub fn shift_file(file: &[u8], minutes: i64) -> Result<Vec<u8>> {
    let mut e = Exif::find(file).ok_or_else(|| anyhow!("This photo has no date inside"))?;
    let old = e.clone();
    if e.shift(minutes) == 0 {
        return Err(anyhow!("This photo has no date inside"));
    }
    // the block keeps its length, so it can go back where it was
    let at = file.windows(old.0.len()).position(|w| w == old.0).ok_or_else(|| anyhow!("This photo has no date inside"))?;
    let mut out = file.to_vec();
    out[at..at + e.0.len()].copy_from_slice(&e.0);
    if file.starts_with(b"\x89PNG") {
        let mut crc = flate2::Crc::new();
        crc.update(&out[at - 4..at + e.0.len()]);
        let end = at + e.0.len();
        out[end..end + 4].copy_from_slice(&crc.sum().to_be_bytes());
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Notes with a camera, a date, a turn and a place.
    pub fn sample(turn: u8) -> Exif {
        let mut b = b"II*\0\x08\0\0\0".to_vec();
        let entry = |id: u16, kind: u16, n: u32, v: u32| [&id.to_le_bytes()[..], &kind.to_le_bytes(), &n.to_le_bytes(), &v.to_le_bytes()].concat();
        // main: 5 entries at 8, ends at 8 + 2 + 60 + 4 = 74
        b.extend(5u16.to_le_bytes());
        b.extend(entry(0x0110, 2, 6, 200));
        b.extend(entry(0x0112, 3, 1, turn as u32));
        b.extend(entry(0x0132, 2, 20, 210));
        b.extend(entry(0x8825, 4, 1, 100));
        b.extend(entry(0x829a, 5, 1, 240));
        b.resize(100, 0);
        b.extend(4u16.to_le_bytes());
        b.extend(entry(1, 2, 2, b'N' as u32));
        b.extend(entry(2, 5, 3, 248));
        b.extend(entry(3, 2, 2, b'W' as u32));
        b.extend(entry(4, 5, 3, 272));
        b.resize(200, 0);
        b.extend(b"Pixel\0");
        b.resize(210, 0);
        b.extend(b"2026:12:31 23:30:00\0");
        b.resize(240, 0);
        for v in [1u32, 125, 43, 1, 36, 1, 0, 1, 3, 1, 30, 1, 0, 1] {
            b.extend(v.to_le_bytes());
        }
        Exif(b)
    }

    fn jpeg(turn: u8) -> Vec<u8> {
        let mut v = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(32, 16, |x, y| image::Rgb([x as u8 * 8, y as u8 * 16, 90]))).write_to(&mut v, image::ImageFormat::Jpeg).unwrap();
        put(&v.into_inner(), &sample(turn)).unwrap()
    }

    #[test]
    fn notes_are_read_moved_and_taken_out() {
        let j = jpeg(6);
        let e = Exif::find(&j).unwrap();
        assert!(e.tags().iter().any(|t| t.name() == Some("Camera") && t.text == "Pixel"));
        let (lat, lon) = e.place().unwrap();
        assert!((lat - 43.6).abs() < 1e-6 && (lon + 3.5).abs() < 1e-6, "{lat} {lon}");

        let moved = shift_file(&j, 60).unwrap();
        assert!(Exif::find(&moved).unwrap().tags().iter().any(|t| t.text == "2027:01:01 00:30:00"));
        assert_eq!(moved.len(), j.len());

        let bare = strip(&j).unwrap().unwrap();
        let left = Exif::find(&bare).unwrap();
        assert_eq!(left.tags().len(), 1, "only which way is up");
        assert!(left.place().is_none());
        assert_eq!(image::load_from_memory(&bare).unwrap(), image::load_from_memory(&j).unwrap());
        assert!(Exif::find(&strip(&jpeg(1)).unwrap().unwrap()).is_none());
    }

    #[test]
    fn png_notes_go_both_ways() {
        let mut v = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(8, 8).write_to(&mut v, image::ImageFormat::Png).unwrap();
        let with = put(&v.into_inner(), &sample(3).upright()).unwrap();
        image::load_from_memory(&with).unwrap();
        assert!(Exif::find(&with).unwrap().place().is_some());
        assert!(shift_file(&with, -1440).is_ok_and(|f| image::load_from_memory(&f).is_ok()));
        assert!(Exif::find(&strip(&with).unwrap().unwrap()).is_none());
    }

    #[test]
    fn dates_cross_months_and_leap_years() {
        assert_eq!(shift_date(b"2024:02:28 23:59:10", 1).unwrap(), "2024:02:29 00:00:10");
        assert_eq!(shift_date(b"2026:01:01 00:00:00", -1).unwrap(), "2025:12:31 23:59:00");
        assert_eq!(shift_date(b"0000:00:00 00:00:00", 5), None);
        for z in [-1000, 0, 59, 60, 20_000] {
            let (y, m, d) = date(z);
            assert_eq!(days(y, m, d), z);
        }
    }

    #[test]
    fn broken_files_do_not_crash() {
        let j = jpeg(6);
        for n in 0..j.len().min(500) {
            let _ = Exif::find(&j[..n]);
            let _ = strip(&j[..n]);
        }
        let mut e = sample(6).0;
        for i in 0..e.len() {
            let old = e[i];
            e[i] = 0xff;
            let x = Exif(e.clone());
            x.tags();
            x.place();
            e[i] = old;
        }
    }
}
