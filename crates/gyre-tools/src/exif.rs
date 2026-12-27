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
            // Comments begin with an eight-byte encoding name. A byte-order mark
            // in the comment itself takes precedence over the camera's TIFF order.
            7 if count >= 8 => {
                let raw = &self.0[at..at + count];
                let (prefix, b) = raw.split_at(8);
                let t = match prefix {
                    b"UNICODE\0" => {
                        let order = if self.0[0] == b'I' { encoding_rs::UTF_16LE } else { encoding_rs::UTF_16BE };
                        order.decode(b).0
                    }
                    b"JIS\0\0\0\0\0" if b.contains(&0x1b) => encoding_rs::ISO_2022_JP.decode(b).0,
                    b"JIS\0\0\0\0\0" => encoding_rs::SHIFT_JIS.decode(b).0,
                    b"ASCII\0\0\0" | b"\0\0\0\0\0\0\0\0" => String::from_utf8_lossy(b),
                    _ => String::from_utf8_lossy(raw),
                };
                t.trim_matches(|c: char| c == '\0' || c.is_whitespace()).chars().filter(|c| !c.is_control()).take(400).collect()
            }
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

    /// Notes with nothing in them.
    pub fn empty() -> Exif {
        Exif(vec![b'I', b'I', b'*', 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    }

    fn b16(&self, v: u16) -> [u8; 2] {
        if self.0[0] == b'I' { v.to_le_bytes() } else { v.to_be_bytes() }
    }
    fn b32(&self, v: u32) -> [u8; 4] {
        if self.0[0] == b'I' { v.to_le_bytes() } else { v.to_be_bytes() }
    }
    /// The lines of one table as they stand, and where the next table is.
    fn table(&self, at: usize) -> Option<(Vec<[u8; 12]>, u32)> {
        let n = self.u16(at)? as usize;
        let v = (0..n).map(|i| self.0.get(at + 2 + i * 12..at + 14 + i * 12)?.try_into().ok()).collect::<Option<Vec<[u8; 12]>>>()?;
        Some((v, self.u32(at + 2 + n * 12).unwrap_or(0)))
    }
    fn append(&mut self, b: &[u8]) -> u32 {
        if self.0.len() % 2 == 1 { self.0.push(0); }
        let at = self.0.len() as u32;
        self.0.extend(b);
        at
    }
    fn add_table(&mut self, mut v: Vec<[u8; 12]>, next: u32) -> u32 {
        let little = self.0[0] == b'I';
        v.sort_by_key(|e| if little { u16::from_le_bytes([e[0], e[1]]) } else { u16::from_be_bytes([e[0], e[1]]) });
        let mut b = self.b16(v.len() as u16).to_vec();
        b.extend(v.concat());
        b.extend(self.b32(next));
        self.append(&b)
    }

    /// Write words in a line, or take the line out when they are empty. Everything else stays where it is: what is new
    /// goes to the end, so the notes only the maker of the camera can read keep working.
    pub fn set(&mut self, group: &str, id: u16, text: &str) -> Result<()> {
        let bad = || anyhow!("The notes in this picture are damaged");
        let main = self.u32(4).ok_or_else(bad)? as usize;
        let (mut top, next) = self.table(main).ok_or_else(bad)?;
        let line = |s: &Exif, id: u16, kind: u16, n: u32, v: [u8; 4]| -> [u8; 12] { let mut e = [0; 12]; e[..2].copy_from_slice(&s.b16(id)); e[2..4].copy_from_slice(&s.b16(kind)); e[4..8].copy_from_slice(&s.b32(n)); e[8..].copy_from_slice(&v); e };
        let new = if text.is_empty() { None } else {
            // a comment says which alphabet it uses; the other lines are plain words
            let body = if id == 0x9286 { let mut b = b"UNICODE\0".to_vec(); for u in text.encode_utf16() { b.extend(self.b16(u)); } b } else { [text.as_bytes(), &[0]].concat() };
            let n = body.len() as u32;
            let v = if n <= 4 { let mut v = [0; 4]; v[..body.len()].copy_from_slice(&body); v } else { let at = self.append(&body); self.b32(at) };
            Some(line(self, id, if id == 0x9286 { 7 } else { 2 }, n, v))
        };
        let own = |e: &[u8; 12], id: u16, s: &Exif| e[..2] == s.b16(id);
        if group == "main" {
            top.retain(|e| !own(e, id, self));
            top.extend(new);
        } else {
            let old = top.iter().find(|e| own(e, 0x8769, self)).map(|e| { let b = [e[8], e[9], e[10], e[11]]; if self.0[0] == b'I' { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) } });
            let (mut sub, more) = old.and_then(|at| self.table(at as usize)).unwrap_or_default();
            if new.is_none() && sub.is_empty() { return Ok(()); }
            sub.retain(|e| !own(e, id, self));
            sub.extend(new);
            let at = self.add_table(sub, more);
            top.retain(|e| !own(e, 0x8769, self));
            top.push(line(self, 0x8769, 4, 1, self.b32(at)));
        }
        let at = self.add_table(top, next);
        let at = self.b32(at);
        self.0[4..8].copy_from_slice(&at);
        Ok(())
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

/// A date someone wrote, as cameras write it.
pub fn day(t: &str) -> Option<String> {
    let v: Vec<i64> = t.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let (y, m, d) = (*v.first()?, *v.get(1)?, *v.get(2)?);
    // 27.12.2026 is as good as 2026-12-27
    let (y, d) = if y < 100 && d >= 1000 { (d, y) } else { (y, d) };
    let (h, mi, s) = (v.get(3).copied().unwrap_or(12), v.get(4).copied().unwrap_or(0), v.get(5).copied().unwrap_or(0));
    ((1000..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) && h < 24 && mi < 60 && s < 60).then(|| format!("{y:04}:{m:02}:{d:02} {h:02}:{mi:02}:{s:02}"))
}

/// Change only the notes of a file and leave everything else as it is. `None` when the format is not one Gyre can do this for.
pub fn swap(file: &[u8], notes: &Exif) -> Result<Option<Vec<u8>>> {
    if notes.0.len() > 65_000 { return Err(anyhow!("There is too much to write in this picture")); }
    if file.starts_with(&[0xff, 0xd8]) {
        let (parts, rest) = jpeg_parts(file)?;
        let mut out = vec![0xff, 0xd8];
        let mut add = |m: u8, body: &[u8]| { out.extend([0xff, m]); out.extend(((body.len() + 2) as u16).to_be_bytes()); out.extend(body); };
        for (m, body) in parts.iter().filter(|p| p.0 == 0xe0) { add(*m, body); }
        add(0xe1, &[b"Exif\0\0", &notes.0[..]].concat());
        for (m, body) in parts.iter().filter(|p| p.0 != 0xe0 && !(p.0 == 0xe1 && p.1.starts_with(b"Exif"))) { add(*m, body); }
        out.extend(rest);
        return Ok(Some(out));
    }
    if file.starts_with(b"\x89PNG") {
        let mut out = file[..8].to_vec();
        for (t, body) in png_parts(file)? {
            if &t != b"eXIf" { chunk(&mut out, &t, body); }
            if &t == b"IHDR" { chunk(&mut out, b"eXIf", &notes.0); }
        }
        return Ok(Some(out));
    }
    if file.starts_with(b"RIFF") && file.get(8..12) == Some(b"WEBP") {
        let mut parts: Vec<([u8; 4], Vec<u8>)> = riff_parts(file).into_iter().filter(|p| &p.0 != b"EXIF").map(|p| (p.0, p.1.to_vec())).collect();
        if !parts.iter().any(|p| &p.0 == b"VP8X") {
            // the short form has no room for notes, so it gets the long one
            let img = image::load_from_memory(file)?;
            let (w, h) = (img.width() - 1, img.height() - 1);
            let mut v = vec![if img.color().has_alpha() { 0x10 } else { 0 }, 0, 0, 0];
            v.extend(&w.to_le_bytes()[..3]);
            v.extend(&h.to_le_bytes()[..3]);
            parts.insert(0, (*b"VP8X", v));
        }
        if let Some((_, v)) = parts.iter_mut().find(|p| &p.0 == b"VP8X") { v[0] |= 0b1000; }
        let at = parts.iter().position(|p| &p.0 == b"XMP ").unwrap_or(parts.len());
        parts.insert(at, (*b"EXIF", notes.0.clone()));
        return Ok(Some(riff(&parts)));
    }
    Ok(None)
}

fn chunk(out: &mut Vec<u8>, t: &[u8; 4], body: &[u8]) {
    out.extend((body.len() as u32).to_be_bytes());
    let from = out.len();
    out.extend(t);
    out.extend(body);
    let mut crc = flate2::Crc::new();
    crc.update(&out[from..]);
    out.extend(crc.sum().to_be_bytes());
}

fn riff(parts: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    for (t, p) in parts {
        body.extend(t);
        body.extend((p.len() as u32).to_le_bytes());
        body.extend(p);
        if p.len() & 1 == 1 { body.push(0); }
    }
    [&b"RIFF"[..], &(body.len() as u32).to_le_bytes(), &body].concat()
}

/// Note how many dots go on an inch, so a print comes out at its true size.
pub fn dots(file: &[u8], dpi: u16) -> Vec<u8> {
    if file.starts_with(&[0xff, 0xd8]) {
        let head = [&[0xff, 0xe0, 0, 16][..], b"JFIF\0\x01\x01\x01", &dpi.to_be_bytes(), &dpi.to_be_bytes(), &[0, 0]].concat();
        let own = file.get(2..4) == Some(&[0xff, 0xe0]) && file.get(6..11) == Some(b"JFIF\0");
        let from = if own { 4 + u16::from_be_bytes([file[4], file[5]]) as usize } else { 2 };
        return [&file[..2], &head, file.get(from..).unwrap_or_default()].concat();
    }
    if file.starts_with(b"\x89PNG") {
        let per = ((dpi as f64 / 0.0254).round() as u32).to_be_bytes();
        let Ok(parts) = png_parts(file) else { return file.to_vec() };
        let mut out = file[..8].to_vec();
        for (t, body) in parts {
            if &t != b"pHYs" { chunk(&mut out, &t, body); }
            if &t == b"IHDR" { chunk(&mut out, b"pHYs", &[&per[..], &per, &[1]].concat()); }
        }
        return out;
    }
    file.to_vec()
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
        let mut add = |t: &[u8; 4], body: &[u8]| chunk(&mut out, t, body);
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
        return Ok(Some(riff(&parts)));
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
    fn comments_hide_the_encoding_and_respect_their_own_byte_order() {
        let mut e = Exif::empty();
        let mut read = |b: &[u8]| {
            let at = e.append(b) as usize;
            e.text(7, at, b.len())
        };
        assert_eq!(read(b"ASCII\0\0\0Hello\0"), "Hello");
        assert_eq!(read(b"UNICODE\0\xfe\xff\0\xc9\0t\0\xe9\0\0"), "Été");
        assert_eq!(read(b"UNICODE\0\xc9\0t\0\xe9\0"), "Été");
        assert_eq!(read(b"JIS\0\0\0\0\0\x82\xa0"), "あ");
        assert_eq!(read(b"\0\0\0\0\0\0\0\0Hello"), "Hello");
        assert_eq!(read(b"ASCII is text"), "ASCII is text");
        e.set("exif", 0x9286, "Été à 東京").unwrap();
        let tag = e.tags().into_iter().find(|t| t.id == 0x9286).unwrap();
        assert_eq!(&e.0[tag.at..tag.at + 8], b"UNICODE\0");
        assert_eq!(tag.text, "Été à 東京");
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
