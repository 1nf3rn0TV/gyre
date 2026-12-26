//! Rules a shader must follow before it is translated. They exist so that a skin from a stranger can be
//! slow or ugly at worst: every loop has a known end, and nothing outside the shader can be reached.

use crate::{Result, SkinError};

const MAX_BYTES: usize = 48 * 1024;
const MAX_LOOP: u32 = 128;
const MAX_STEPS: u64 = 100_000;

fn fail<T>(line: usize, message: impl Into<String>) -> Result<T> {
    Err(SkinError::Shader { line: line as u32, message: message.into() })
}

/// The source with comments blanked out, line breaks kept.
fn strip(src: &str) -> String {
    let b = src.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i..].starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if b[i..].starts_with(b"/*") {
            i += 2;
            while i < b.len() && !b[i..].starts_with(b"*/") {
                if b[i] == b'\n' {
                    out.push(b'\n');
                }
                i += 1;
            }
            i = (i + 2).min(b.len());
            out.push(b' ');
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

fn tokens(src: &str) -> Vec<(usize, &str)> {
    let (mut out, mut line, mut i) = (Vec::new(), 1, 0);
    let b = src.as_bytes();
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
        } else if c.is_ascii_whitespace() {
            i += 1;
        } else if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' {
            let s = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.') {
                i += 1;
            }
            out.push((line, &src[s..i]));
        } else {
            let two = src.get(i..i + 2).filter(|t| ["++", "+=", "<=", "--", "-="].contains(t));
            let n = two.map_or(1, |_| 2);
            out.push((line, &src[i..i + n]));
            i += n;
        }
    }
    out
}

pub fn check_source(src: &str) -> Result<()> {
    if src.len() > MAX_BYTES {
        return fail(1, "the shader is too long: 48 KB at most");
    }
    if let Some(i) = src.lines().position(|l| !l.is_ascii()) {
        return fail(i + 1, "only plain ASCII characters are allowed, in comments too");
    }
    let clean = strip(src);
    for (i, l) in clean.lines().enumerate() {
        let l = l.trim_start();
        if let Some(d) = l.strip_prefix('#') {
            if !d.trim_start().starts_with("define") {
                return fail(i + 1, "only #define is allowed, no other # lines");
            }
            if d.contains("for") && d.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == "for") {
                return fail(i + 1, "no loops inside #define");
            }
        }
        if l.contains("##") || l.trim_end().ends_with('\\') {
            return fail(i + 1, "no ## and no line ending in \\");
        }
    }
    let t = tokens(&clean);
    let mut steps: u64 = 1;
    for (i, &(line, w)) in t.iter().enumerate() {
        match w {
            "while" | "do" => return fail(line, "no while loops: use for (int i = 0; i < 32; i++)"),
            "goto" | "asm" => return fail(line, format!("\"{w}\" is not allowed")),
            "layout" | "uniform" | "buffer" | "shared" | "sampler2D" | "texture" | "textureLod" | "image2D" => {
                return fail(line, format!("\"{w}\" is not available: read the desktop with backdrop(p, blur)"));
            }
            _ if w.starts_with("gy_") => return fail(line, "names starting with gy_ belong to Gyre"),
            "for" => {
                let head: Vec<&str> = t[i + 1..].iter().take(13).map(|x| x.1).collect();
                let bound = loop_bound(&head);
                let Some((name, n)) = bound else {
                    return fail(line, "write loops exactly like for (int i = 0; i < 32; i++), with a plain number as the end");
                };
                if n > MAX_LOOP {
                    return fail(line, format!("this loop runs {n} times: {MAX_LOOP} at most"));
                }
                steps = steps.saturating_mul(n.max(1) as u64);
                if changes_inside(&t[i + 1..], name) {
                    return fail(line, format!("the loop may not change \"{name}\" inside its body"));
                }
            }
            _ => {}
        }
    }
    if steps > MAX_STEPS {
        return fail(1, format!("all loops multiplied together make {steps} steps: {MAX_STEPS} at most"));
    }
    for (name, kind) in [("wheel", "vec4"), ("ground", "vec3")] {
        let found = t.windows(5).any(|w| w[0].1 == kind && w[1].1 == name && w[2].1 == "(" && w[3].1 == "vec2");
        if !found {
            return fail(1, format!("the shader must have a function {kind} {name}(vec2 p)"));
        }
    }
    Ok(())
}

/// `( int i = 0 ; i < 32 ; i ++ )` and nothing else.
fn loop_bound<'a>(h: &[&'a str]) -> Option<(&'a str, u32)> {
    let n = *h.get(2)?;
    let whole = |s: &str| s.parse::<u32>().ok();
    let ok = h[0] == "(" && h[1] == "int" && h.get(3)? == &"=" && h.get(5)? == &";" && h.get(6)? == &n && h.get(9)? == &";";
    let from = whole(h.get(4)?)?;
    let to = whole(h.get(8)?)? + match *h.get(7)? {
        "<" => 0,
        "<=" => 1,
        _ => return None,
    };
    let step = (h.get(10)? == &n && h.get(11)? == &"++") || (h.get(10)? == &"++" && h.get(11)? == &n);
    (ok && step && h.get(12)? == &")").then_some((n, to.saturating_sub(from)))
}

fn changes_inside(t: &[(usize, &str)], name: &str) -> bool {
    let mut depth = 0;
    let body = t.iter().skip_while(|x| x.1 != ")").skip(1);
    let mut words = Vec::new();
    for (_, w) in body {
        match *w {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ => {}
        }
        words.push(*w);
        if (depth == 0 && (*w == "}" || *w == ";")) || depth < 0 {
            break;
        }
    }
    words.windows(3).any(|w| {
        let set = |a: &str, b: &str| matches!(a, "++" | "--" | "+=" | "-=") || (a == "=" && b != "=");
        (w[1] == name && set(w[2], "") && w[0] != "." && w[2] != "=")
            || (w[0] == name && set(w[1], w[2]))
            || (matches!(w[0], "++" | "--") && w[1] == name)
            || (w[0] == name && matches!(w[1], "*" | "/") && w[2] == "=")
    })
}
