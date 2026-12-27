//! Subtitles and song texts.

use anyhow::{bail, Result};

#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    /// Seconds.
    pub from: f64,
    pub to: f64,
    pub text: String,
}

/// `01:02:03,450`, `2:03.45`, `[02:03.45]`.
fn time(t: &str) -> Option<f64> {
    let t = t.trim().trim_matches(['[', ']', '<', '>']).replace(',', ".");
    let mut v = 0.0;
    let mut any = false;
    for p in t.split(':') {
        v = v * 60.0 + p.trim().parse::<f64>().ok()?;
        any = true;
    }
    (any && v >= 0.0).then_some(v)
}

/// Words without markup.
fn plain(t: &str) -> String {
    let mut o = String::new();
    let mut deep = 0;
    let t = t.replace("\\N", "\n").replace("\\n", "\n").replace("\\h", " ");
    for c in t.chars() {
        match c {
            '<' | '{' => deep += 1,
            '>' | '}' if deep > 0 => deep -= 1,
            c if deep == 0 => o.push(c),
            _ => {}
        }
    }
    let o = o.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    o.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// Read cues from any kind; the extension only helps when the text itself does not say.
pub fn read(src: &str, ext: &str) -> Vec<Cue> {
    let mut v: Vec<Cue> = Vec::new();
    let low = src.trim_start().to_ascii_lowercase();
    if src.contains("[Events]") || matches!(ext, "ass" | "ssa") {
        let mut place = (1, 2, 9);
        let mut on = false;
        for l in src.lines() {
            if l.trim_start().starts_with('[') {
                on = l.trim().eq_ignore_ascii_case("[events]");
            } else if let Some(f) = l.strip_prefix("Format:").filter(|_| on) {
                let at = |n: &str| f.split(',').position(|x| x.trim().eq_ignore_ascii_case(n));
                place = (at("Start").unwrap_or(1), at("End").unwrap_or(2), at("Text").unwrap_or(9));
            } else if let Some(d) = l.strip_prefix("Dialogue:") {
                let f: Vec<&str> = d.splitn(place.2 + 1, ',').collect();
                if let (Some(a), Some(b), Some(t)) = (f.get(place.0).and_then(|t| time(t)), f.get(place.1).and_then(|t| time(t)), f.get(place.2)) {
                    v.push(Cue { from: a, to: b, text: plain(t) });
                }
            }
        }
        v.sort_by(|a, b| a.from.total_cmp(&b.from));
    } else if low.starts_with("<sami") || ext == "smi" {
        for p in src.split("<SYNC").chain(src.split("<sync")).skip(1) {
            let Some(ms) = p.split_once('=').and_then(|(_, r)| r.trim_start_matches('"').split(|c: char| !c.is_ascii_digit()).next()?.parse::<f64>().ok()) else { continue };
            let body = p.split_once('>').map_or("", |x| x.1).replace("<br>", "\n").replace("<BR>", "\n").replace("<br/>", "\n");
            v.push(Cue { from: ms / 1000.0, to: ms / 1000.0 + 4.0, text: plain(&body) });
        }
        ends(&mut v);
    } else if low.contains("<tt") && low.contains("<p ") || matches!(ext, "ttml" | "dfxp") {
        for p in src.split("<p ").skip(1) {
            let get = |k: &str| p.split_once(&format!("{k}=\"")).and_then(|(_, r)| r.split('"').next()).and_then(|t| t.strip_suffix('s').and_then(|t| t.parse().ok()).or_else(|| time(t)));
            let body = p.split_once('>').map_or("", |x| x.1).split("</p>").next().unwrap_or("").replace("<br/>", "\n").replace("<br />", "\n");
            if let (Some(a), Some(b)) = (get("begin"), get("end")) {
                v.push(Cue { from: a, to: b, text: plain(&body) });
            }
        }
    } else if ext == "lrc" || src.lines().filter(|l| l.starts_with('[')).filter(|l| l.split(']').next().and_then(time).is_some()).count() > 1 {
        for l in src.lines() {
            // one line of a song may come back at several times
            let mut rest = l.trim();
            let mut at = Vec::new();
            while let Some((t, r)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
                if let Some(t) = time(t) {
                    at.push(t);
                }
                rest = r.trim_start();
            }
            v.extend(at.into_iter().map(|t| Cue { from: t, to: t + 5.0, text: plain(rest) }));
        }
        v.sort_by(|a, b| a.from.total_cmp(&b.from));
        ends(&mut v);
    } else if src.lines().any(|l| l.contains("-->")) {
        let lines: Vec<&str> = src.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            if let Some((a, b)) = lines[i].split_once("-->") {
                let to = b.split_whitespace().next().unwrap_or("");
                let mut text = Vec::new();
                i += 1;
                while i < lines.len() && !lines[i].trim().is_empty() && !lines[i].contains("-->") {
                    text.push(lines[i]);
                    i += 1;
                }
                // without an empty line in between, the number of the next cue has slipped in
                if i < lines.len() && lines[i].contains("-->") && text.last().is_some_and(|t| t.trim().parse::<u32>().is_ok()) {
                    text.pop();
                }
                if let (Some(a), Some(b)) = (time(a), time(to)) {
                    v.push(Cue { from: a, to: b, text: plain(&text.join("\n")) });
                }
            } else {
                i += 1;
            }
        }
    } else if src.lines().any(|l| l.starts_with('{') && l.contains("}{")) {
        // MicroDVD counts frames; the first cue may say how many go in a second
        let mut fps = 23.976;
        for l in src.lines() {
            let mut p = l.splitn(3, '}');
            let n = |s: Option<&str>| s.and_then(|s| s.trim_start_matches('{').parse::<f64>().ok());
            if let (Some(a), Some(b), Some(t)) = (n(p.next()), n(p.next()), p.next()) {
                if a == 1.0 && b == 1.0 {
                    fps = t.trim().parse().unwrap_or(fps);
                } else {
                    v.push(Cue { from: a / fps, to: b / fps, text: plain(&t.replace('|', "\n")) });
                }
            }
        }
    } else {
        // SBV: two times on a line, then the words
        for b in src.split("\n\n") {
            if let Some((t, text)) = b.trim_start().split_once('\n') {
                if let Some((a, b)) = t.split_once(',').and_then(|(a, b)| Some((time(a)?, time(b)?))) {
                    v.push(Cue { from: a, to: b, text: plain(text) });
                }
            }
        }
    }
    v.retain(|c| !c.text.is_empty());
    v
}

/// A line lasts until the next one when nobody says for how long.
fn ends(v: &mut [Cue]) {
    for i in 0..v.len().saturating_sub(1) {
        v[i].to = v[i].to.max(v[i].from + 0.2).min(v[i + 1].from.max(v[i].from + 0.05));
    }
}

fn stamp(t: f64, dot: char) -> String {
    let ms = (t.max(0.0) * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}{dot}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn write(cues: &[Cue], ext: &str) -> Result<String> {
    let mut o = String::new();
    match ext {
        "srt" => for (i, c) in cues.iter().enumerate() {
            o += &format!("{}\n{} --> {}\n{}\n\n", i + 1, stamp(c.from, ','), stamp(c.to, ','), c.text);
        },
        "vtt" => {
            o += "WEBVTT\n\n";
            for c in cues {
                o += &format!("{} --> {}\n{}\n\n", stamp(c.from, '.'), stamp(c.to, '.'), esc(&c.text));
            }
        }
        "sbv" => for c in cues {
            o += &format!("{},{}\n{}\n\n", &stamp(c.from, '.')[1..], &stamp(c.to, '.')[1..], c.text);
        },
        "ass" => {
            let t = |t: f64| { let c = (t.max(0.0) * 100.0).round() as u64; format!("{}:{:02}:{:02}.{:02}", c / 360_000, c / 6000 % 60, c / 100 % 60, c % 100) };
            o += "[Script Info]\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\nWrapStyle: 0\nScaledBorderAndShadow: yes\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Segoe UI Semibold,64,&H00FFFFFF,&H00FFFFFF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,3,0,2,80,80,70,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";
            for c in cues {
                o += &format!("Dialogue: 0,{},{},Default,,0,0,0,,{}\n", t(c.from), t(c.to), c.text.replace('\n', "\\N"));
            }
        }
        "lrc" => for c in cues {
            let h = (c.from * 100.0).round() as u64;
            o += &format!("[{:02}:{:02}.{:02}]{}\n", h / 6000, h / 100 % 60, h % 100, c.text.replace('\n', " "));
        },
        "smi" => {
            o += "<SAMI>\n<HEAD>\n<STYLE TYPE=\"text/css\"><!--\nP { font-family: sans-serif; text-align: center; }\n.TEXT { Name: Text; lang: en-US; }\n--></STYLE>\n</HEAD>\n<BODY>\n";
            for c in cues {
                o += &format!("<SYNC Start={:.0}><P Class=TEXT>{}\n<SYNC Start={:.0}><P Class=TEXT>&nbsp;\n", c.from * 1000.0, esc(&c.text).replace('\n', "<br>"), c.to * 1000.0);
            }
            o += "</BODY>\n</SAMI>\n";
        }
        "ttml" => {
            o += "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<tt xmlns=\"http://www.w3.org/ns/ttml\" xml:lang=\"en\">\n<body><div>\n";
            for c in cues {
                o += &format!("<p begin=\"{}\" end=\"{}\">{}</p>\n", stamp(c.from, '.'), stamp(c.to, '.'), esc(&c.text).replace('\n', "<br/>"));
            }
            o += "</div></body>\n</tt>\n";
        }
        "txt" | "md" => {
            // one paragraph as long as nobody stops talking
            let mut last: Option<&Cue> = None;
            for c in cues {
                match last {
                    Some(l) if l.text == c.text => continue,
                    Some(l) if c.from - l.to > 2.0 => o += "\n\n",
                    Some(_) => o += "\n",
                    None => {}
                }
                o += &c.text;
                last = Some(c);
            }
            o.push('\n');
        }
        "json" => {
            let v: Vec<_> = cues.iter().map(|c| serde_json::json!({"start": (c.from * 1000.0).round() / 1000.0, "end": (c.to * 1000.0).round() / 1000.0, "text": c.text})).collect();
            o = serde_json::to_string_pretty(&v)? + "\n";
        }
        "csv" => {
            let mut w = csv::Writer::from_writer(vec![]);
            w.write_record(["start", "end", "text"])?;
            for c in cues {
                w.write_record([stamp(c.from, '.'), stamp(c.to, '.'), c.text.clone()])?;
            }
            o = String::from_utf8(w.into_inner()?)?;
        }
        _ => bail!("Gyre can not write subtitles as {ext}"),
    }
    Ok(o)
}

pub fn convert(src: &str, from: &str, to: &str) -> Result<String> {
    let cues = read(src, from);
    if cues.is_empty() {
        bail!("There are no subtitles in this file");
    }
    write(&cues, to)
}

/// Move every line by some seconds, and stretch the time when the speed is off too.
pub fn shift(cues: &mut Vec<Cue>, by: f64, stretch: f64) {
    for c in cues.iter_mut() {
        c.from = c.from * stretch + by;
        c.to = c.to * stretch + by;
    }
    cues.retain(|c| c.to > 0.0);
    cues.iter_mut().for_each(|c| c.from = c.from.max(0.0));
}

/// The strange letters that come from reading UTF-8 as something else, put right.
/// What was said, as text to read: one paragraph until there is a pause.
pub fn prose(cues: &[Cue]) -> String {
    let (mut o, mut long, mut last) = (String::new(), 0, 0.0);
    for c in cues {
        let t = c.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() { continue; }
        let end = o.ends_with(['.', '?', '!', '…', '。']);
        if !o.is_empty() { if (c.from - last > 1.8 && end) || (long > 700 && end) { o += "\n\n"; long = 0; } else { o.push(' '); } }
        long += t.len();
        o += &t;
        last = c.to;
    }
    o + "\n"
}

pub fn mend(t: &str) -> Option<String> {
    let odd = ["Ã©", "Ã¨", "Ã ", "Ã§", "Ã¼", "Ã¶", "Ã¤", "Ã±", "â€™", "â€œ", "â€“", "Â "];
    if !odd.iter().any(|o| t.contains(o)) {
        return None;
    }
    let (b, _, bad) = encoding_rs::WINDOWS_1252.encode(t);
    if bad { None } else { String::from_utf8(b.into_owned()).ok() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_survives_a_round_trip() {
        let cues = vec![Cue { from: 1.5, to: 3.25, text: "Hello & <welcome>".into() }, Cue { from: 3661.0, to: 3663.0, text: "Two\nlines".into() }];
        for ext in ["srt", "vtt", "ass", "sbv", "ttml", "smi", "lrc"] {
            let t = write(&cues, ext).unwrap();
            let back = read(&t, ext);
            assert_eq!(back.len(), 2, "{ext}: {t}");
            assert!((back[0].from - 1.5).abs() < 0.02 && (back[1].from - 3661.0).abs() < 0.02, "{ext}");
            if !matches!(ext, "srt" | "ass" | "sbv" | "lrc") {
                assert_eq!(back[0].text, cues[0].text, "{ext}");
            }
            if ext != "lrc" {
                assert_eq!(back[1].text, "Two\nlines", "{ext}");
                assert!((back[0].to - 3.25).abs() < 0.02, "{ext}");
            }
        }
    }

    #[test]
    fn odd_files_are_read_too() {
        assert_eq!(read("1\n00:00:01,000 --> 00:00:02,000\nA\n2\n00:00:03,000 --> 00:00:04,000\nB\n", "srt").iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        let l = read("[ti:Song]\n[00:01.00][00:05.00]La la\n[00:03.00]Bridge\n", "lrc");
        assert_eq!(l.iter().map(|c| (c.from, c.to)).collect::<Vec<_>>(), [(1.0, 3.0), (3.0, 5.0), (5.0, 10.0)]);
        assert_eq!(read("{1}{1}25\n{25}{50}One|Two", "sub"), [Cue { from: 1.0, to: 2.0, text: "One\nTwo".into() }]);
        assert_eq!(convert("1\n00:00:01,000 --> 00:00:02,000\n<i>Hi</i>\n", "srt", "txt").unwrap(), "Hi\n");
        assert!(convert("nothing", "srt", "vtt").is_err());
        assert_eq!(mend("CafÃ©").as_deref(), Some("Café"));
        assert_eq!(mend("Café"), None);
    }

    #[test]
    fn late_lines_can_be_moved() {
        let mut c = read("1\n00:00:01,000 --> 00:00:02,000\nA\n\n2\n00:00:05,000 --> 00:00:06,000\nB\n", "srt");
        shift(&mut c, -3.0, 1.0);
        assert_eq!(c, [Cue { from: 2.0, to: 3.0, text: "B".into() }]);
    }
}
