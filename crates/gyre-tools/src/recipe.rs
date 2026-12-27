//! The small language behind every slice, preset, watched folder and command line call:
//! `resize 1920 | to webp 80 | zip`.

use anyhow::{anyhow, Result};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Step {
    pub verb: String,
    pub args: Vec<String>,
}

impl Step {
    pub fn arg(&self, i: usize) -> &str {
        self.args.get(i).map_or("", String::as_str)
    }
    pub fn num(&self, i: usize) -> Option<f64> {
        number(self.arg(i))
    }
    pub fn num_or(&self, i: usize, d: f64) -> f64 {
        self.num(i).unwrap_or(d)
    }
    pub fn has(&self, word: &str) -> bool {
        self.args.iter().any(|a| a == word)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Recipe(pub Vec<Step>);

/// `1.5`, `1:30`, `50%`, `8mb`. Percentages stay what they are: 50% is 50.
pub fn number(s: &str) -> Option<f64> {
    let s = s.trim().to_ascii_lowercase();
    if let Some((h, m)) = s.rsplit_once(':') {
        return Some(number(h)? * 60.0 + m.parse::<f64>().ok()?);
    }
    for (end, by) in [("gb", 1e9), ("mb", 1e6), ("kb", 1e3), ("%", 1.0), ("x", 1.0), ("px", 1.0), ("ms", 0.001), ("s", 1.0)] {
        if let Some(v) = s.strip_suffix(end) {
            return v.trim().parse::<f64>().ok().map(|v| v * by).filter(|v| v.is_finite());
        }
    }
    s.parse().ok().filter(|v: &f64| v.is_finite())
}

impl Recipe {
    pub fn parse(text: &str) -> Result<Recipe> {
        let (mut steps, mut step) = (Vec::new(), Vec::<String>::new());
        let (mut word, mut quoted, mut any) = (String::new(), false, false);
        let mut chars = text.chars().peekable();
        loop {
            let c = chars.next();
            match c {
                Some('"') => {
                    if quoted && chars.peek() == Some(&'"') {
                        chars.next();
                        word.push('"');
                    } else {
                        quoted = !quoted;
                        any = true;
                    }
                }
                Some('\\') if quoted && chars.peek() == Some(&'n') => {
                    chars.next();
                    word.push('\n');
                }
                Some(c) if quoted => word.push(c),
                c => {
                    let end = c.is_none();
                    if end || c.is_some_and(|c| c.is_whitespace() || c == '|') {
                        if any || !word.is_empty() {
                            step.push(std::mem::take(&mut word));
                            any = false;
                        }
                    } else {
                        word.extend(c);
                    }
                    if end || c == Some('|') {
                        if step.is_empty() && !(end && steps.is_empty()) {
                            return Err(anyhow!("There is an empty step in \"{text}\""));
                        }
                        if !step.is_empty() {
                            let mut all = std::mem::take(&mut step).into_iter();
                            steps.push(Step { verb: all.next().unwrap_or_default().to_lowercase(), args: all.collect() });
                        }
                    }
                    if end {
                        if quoted {
                            return Err(anyhow!("A quote is missing in \"{text}\""));
                        }
                        return Ok(Recipe(steps));
                    }
                }
            }
            if c.is_none() {
                return Err(anyhow!("A quote is missing in \"{text}\""));
            }
        }
    }

    /// What the user still has to give: `?password`, `?text`, `?file:cube`.
    pub fn asks(&self) -> Vec<String> {
        self.0.iter().flat_map(|s| &s.args).filter(|a| a.len() > 1 && a.starts_with('?') && a[1..].starts_with(|c: char| c.is_ascii_lowercase())).cloned().collect()
    }

    /// Put an answer where it was asked for. `?text:Title:title` becomes `title=…`.
    pub fn answer(&mut self, ask: &str, with: &str) {
        let with = match ask.splitn(3, ':').nth(2) { Some(k) if !k.contains(' ') && !ask.starts_with("?file") => format!("{k}={with}"), _ => with.into() };
        self.0.iter_mut().flat_map(|s| &mut s.args).filter(|a| *a == ask).for_each(|a| *a = with.clone());
    }

    pub fn first(&self) -> &str {
        self.0.first().map_or("", |s| &s.verb)
    }
}

impl fmt::Display for Recipe {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (i, s) in self.0.iter().enumerate() {
            write!(f, "{}{}", if i > 0 { " | " } else { "" }, s.verb)?;
            for a in &s.args {
                write!(f, " {}", quote(a))?;
            }
        }
        Ok(())
    }
}

/// Put quotes around a word when it needs them.
pub fn quote(a: &str) -> String {
    if a.is_empty() || a.contains(|c: char| c.is_whitespace() || c == '|' || c == '"') {
        format!("\"{}\"", a.replace('"', "\"\"").replace('\n', "\\n"))
    } else {
        a.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipes_read_back_the_same() {
        let t = r#"resize 1920 | to webp 80 | run "C:\My tools\a.exe" {file} """#;
        let r = Recipe::parse(t).unwrap();
        assert_eq!(r.0.len(), 3);
        assert_eq!(r.0[1], Step { verb: "to".into(), args: vec!["webp".into(), "80".into()] });
        assert_eq!(r.0[2].args, [r"C:\My tools\a.exe", "{file}", ""]);
        assert_eq!(Recipe::parse(&r.to_string()).unwrap(), r);
        let meme = Recipe(vec![Step { verb: "meme".into(), args: vec!["say \"hi\"\nthere".into(), "a|b".into()] }]);
        assert_eq!(Recipe::parse(&meme.to_string()).unwrap(), meme);
    }

    #[test]
    fn broken_recipes_say_so() {
        assert!(Recipe::parse("").unwrap().0.is_empty());
        for bad in ["a || b", "a |", "| a", "text \"half"] {
            assert!(Recipe::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn numbers_come_in_many_shapes() {
        for (t, v) in [("1:30", 90.0), ("8mb", 8e6), ("500 KB", 5e5), ("50%", 50.0), ("2x", 2.0), ("0:01:02.5", 62.5), ("12s", 12.0), ("-90", -90.0)] {
            assert_eq!(number(t), Some(v), "{t}");
        }
        assert_eq!(number("left"), None);
        assert_eq!(number("nan"), None);
    }
}
