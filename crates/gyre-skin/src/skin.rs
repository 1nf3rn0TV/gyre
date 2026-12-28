use crate::{Result, SkinError, MAX_VARS, SPLIT};
use toml::{Table, Value as Toml};

/// What kind of control a setting gets, and what it can hold.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Color,
    Number { min: f32, max: f32, step: f32 },
    Toggle,
    Choice(Vec<String>),
    Font,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Color([f32; 3]),
    Number(f32),
    Toggle(bool),
    Choice(usize),
    Font(String),
}

/// One setting. Its name is also the variable's name in the shader.
#[derive(Debug, Clone, PartialEq)]
pub struct Var {
    pub name: String,
    pub label: String,
    pub kind: Kind,
    pub default: Value,
    pub value: Value,
}

/// The parts of the wheel's shape the app has to know about to place text and read the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// Where slice text sits, as a fraction of the wheel's radius.
    pub label_radius: f32,
    /// The width of the plate under a name, as a part of the slice's width there. 0 when the skin draws none.
    pub plate: f32,
    /// How much slices curve: extra angle, in radians, per unit of radius.
    pub twist: f32,
    /// How far slices are turned back, in radians, when the wheel starts to open.
    pub open_turn: f32,
}

/// Colours and font for the studio page while this skin is shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub ink: [f32; 3],
    pub paper: [f32; 3],
    pub font: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Skin {
    pub id: String,
    pub name: String,
    pub author: String,
    pub about: String,
    pub license: String,
    pub shape: Shape,
    pub page: Page,
    pub vars: Vec<Var>,
    pub glsl: String,
    /// `skin.toml` as written, so a skin can be copied without losing comments.
    pub settings: String,
}

/// Settings every skin has. If a skin leaves one out, this is what it gets.
const COMMON: &str = r##"
accent = { kind = "color", label = "Accent", value = "#ff1626" }
text = { kind = "color", label = "Text", value = "#f5f5f7" }
text_picked = { kind = "color", label = "Picked text", value = "#ffffff" }
text_center = { kind = "color", label = "Centre text", value = "#f5f5f7" }
font = { kind = "font", label = "Font", value = "Segoe UI Variable Display" }
font_size = { kind = "number", label = "Text size", value = 16, min = 11, max = 24, step = 0.5 }
font_weight = { kind = "number", label = "Text weight", value = 600, min = 300, max = 900, step = 50 }
size = { kind = "number", label = "Wheel size", value = 210, min = 140, max = 300, step = 5 }
speed = { kind = "number", label = "Speed", value = 1.0, min = 0.0, max = 3.0 }
"##;

/// Names the shader already uses, so a setting cannot take them.
const TAKEN: &[&str] = &[
    "time", "open", "count", "on_ring", "radius", "progress", "mouse", "mouse_on", "desktop", "hash", "noise", "fbm", "heat",
    "label_half", "cover", "lay", "progress_arc", "slice_at", "backdrop", "wheel", "ground", "main", "TAU", "Slice",
];

fn bad(m: impl Into<String>) -> SkinError {
    SkinError::Settings(m.into())
}

pub fn parse_hex(s: &str) -> Option<[f32; 3]> {
    let h = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if !h.is_ascii() {
        return None;
    }
    let full = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => h.to_string(),
        _ => return None,
    };
    let n = u32::from_str_radix(&full, 16).ok()?;
    Some([(n >> 16) as f32 / 255.0, (n >> 8 & 255) as f32 / 255.0, (n & 255) as f32 / 255.0])
}

pub fn hex(c: [f32; 3]) -> String {
    let b = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{:02x}{:02x}{:02x}", b[0], b[1], b[2])
}

/// A folder-safe id from a name: "Neon Rain!" becomes "neon-rain".
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 40 {
            break;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() { "skin".into() } else { out }
}

fn num(t: &Table, key: &str) -> Option<f32> {
    match t.get(key)? {
        Toml::Float(f) => Some(*f as f32),
        Toml::Integer(i) => Some(*i as f32),
        _ => None,
    }
    .filter(|f| f.is_finite())
}

fn text(t: &Table, key: &str, fallback: &str, max: usize) -> String {
    let s = t.get(key).and_then(Toml::as_str).unwrap_or(fallback);
    s.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
}

fn parse_var(name: &str, v: &Toml) -> Result<Var> {
    let ok = name.len() <= 24
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !name.starts_with("gy_");
    if !ok {
        return Err(bad(format!("setting \"{name}\": use lowercase letters, digits and _ only, 24 at most")));
    }
    if TAKEN.contains(&name) {
        return Err(bad(format!("setting \"{name}\": this name is already used by Gyre, pick another")));
    }
    let t = v.as_table().ok_or_else(|| bad(format!("setting \"{name}\": write it as {{ kind = ..., value = ... }}")))?;
    let need = |what: &str| bad(format!("setting \"{name}\": {what}"));
    let raw = t.get("value").ok_or_else(|| need("value is missing"))?;
    let (kind, value) = match t.get("kind").and_then(Toml::as_str).unwrap_or("") {
        "color" => {
            let c = raw.as_str().and_then(parse_hex).ok_or_else(|| need("value must be a colour like \"#ff1626\""))?;
            (Kind::Color, Value::Color(c))
        }
        "number" => {
            let v = num(t, "value").ok_or_else(|| need("value must be a number"))?;
            let min = num(t, "min").unwrap_or(0.0);
            let max = num(t, "max").unwrap_or(1.0);
            if max <= min {
                return Err(need("max must be bigger than min"));
            }
            let step = num(t, "step").unwrap_or((max - min) / 100.0).max(0.0001);
            (Kind::Number { min, max, step }, Value::Number(v.clamp(min, max)))
        }
        "toggle" => (Kind::Toggle, Value::Toggle(raw.as_bool().ok_or_else(|| need("value must be true or false"))?)),
        "choice" => {
            let list: Vec<String> = t
                .get("options")
                .and_then(Toml::as_array)
                .map(|a| a.iter().filter_map(Toml::as_str).map(str::to_string).take(8).collect())
                .unwrap_or_default();
            if list.len() < 2 {
                return Err(need("options needs at least two names"));
            }
            let at = raw.as_str().and_then(|s| list.iter().position(|o| o == s));
            let at = at.ok_or_else(|| need("value must be one of the options"))?;
            (Kind::Choice(list), Value::Choice(at))
        }
        "font" => (Kind::Font, Value::Font(raw.as_str().ok_or_else(|| need("value must be a font name"))?.to_string())),
        other => return Err(need(&format!("kind \"{other}\" is not one of color, number, toggle, choice, font"))),
    };
    let nice = name.replace('_', " ");
    Ok(Var { name: name.into(), label: text(t, "label", &nice, 28), kind, default: value.clone(), value })
}

/// Replace what follows `value =` in a line like `a = { kind = "font", value = "B, C" }`.
fn with_value(line: &str, new: &str) -> Option<String> {
    let mut quoted = false;
    let mut start = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            ',' | '}' if start.is_some() => return start.map(|s: usize| format!("{}{new}{}{}", &line[..s], if c == '}' { " " } else { "" }, &line[i..])),
            'v' if start.is_none() && line[i..].starts_with("value") => {
                let rest = line[i + 5..].trim_start().strip_prefix('=')?.trim_start();
                start = Some(line.len() - rest.len());
            }
            _ => {}
        }
    }
    None
}

impl Skin {
    pub fn parse(id: &str, settings: &str, glsl: &str) -> Result<Skin> {
        let root: Table = settings.parse().map_err(|e: toml::de::Error| {
            let line = e.span().map(|s| settings[..s.start.min(settings.len())].matches('\n').count() + 1);
            bad(match line {
                Some(l) => format!("skin.toml line {l}: {}", e.message()),
                None => format!("skin.toml: {}", e.message()),
            })
        })?;
        match root.get("gyre").and_then(Toml::as_integer) {
            Some(1) => {}
            Some(n) => return Err(bad(format!("this skin is made for Gyre skin version {n}, this Gyre knows version 1"))),
            None => return Err(bad("skin.toml must start with gyre = 1")),
        }
        let empty = Table::new();
        let sub = |k: &str| root.get(k).and_then(Toml::as_table).unwrap_or(&empty);
        let (info, wheel, page) = (sub("skin"), sub("wheel"), sub("page"));
        let name = text(info, "name", "", 40);
        if name.is_empty() {
            return Err(bad("[skin] needs a name"));
        }

        let mut vars = Vec::new();
        for (n, v) in sub("vars") {
            vars.push(parse_var(n, v)?);
        }
        for (n, v) in &COMMON.parse::<Table>().expect("common settings") {
            let common = parse_var(n, v)?;
            match vars.iter().find(|x| x.name == *n) {
                None => vars.push(common),
                Some(own) if std::mem::discriminant(&own.kind) != std::mem::discriminant(&common.kind) => {
                    let kind = v.get("kind").and_then(Toml::as_str).unwrap_or("");
                    return Err(bad(format!("setting \"{n}\": this one must have kind = \"{kind}\"")));
                }
                _ => {}
            }
        }
        if vars.iter().filter(|v| v.kind != Kind::Font).count() > MAX_VARS {
            return Err(bad(format!("too many settings: {MAX_VARS} at most, counting the ones every skin has")));
        }

        let color = |k: &str, d: [f32; 3]| page.get(k).and_then(Toml::as_str).and_then(parse_hex).unwrap_or(d);
        let skin = Skin {
            id: slug(id),
            name,
            author: text(info, "author", "Unknown", 40),
            about: text(info, "about", "", 160),
            license: text(info, "license", "", 40),
            shape: Shape {
                label_radius: num(wheel, "label_radius").unwrap_or(0.72).clamp(0.45, 1.1),
                plate: num(wheel, "plate").unwrap_or(0.0).clamp(0.0, 1.0),
                twist: num(wheel, "twist").unwrap_or(0.0).clamp(-3.0, 3.0),
                open_turn: num(wheel, "open_turn").unwrap_or(0.6).clamp(-6.0, 6.0),
            },
            page: Page {
                ink: color("ink", [0.96, 0.96, 0.97]),
                paper: color("paper", [0.03, 0.03, 0.04]),
                font: text(page, "font", "Segoe UI Variable Display", 120),
            },
            vars,
            glsl: glsl.replace("\r\n", "\n"),
            settings: settings.replace("\r\n", "\n"),
        };
        crate::check_source(&skin.glsl)?;
        Ok(skin)
    }

    /// Read a skin from one block of text, the way an AI or a friend sends it. Anything around the block,
    /// such as code fences or a sentence of explanation, is ignored.
    pub fn from_text(block: &str) -> Result<Skin> {
        let block = block.replace("\r\n", "\n");
        let missing = |what: &str| SkinError::Format(format!("This text is not a Gyre skin: {what}"));
        let start = block
            .lines()
            .scan(0, |at, l| {
                let here = *at;
                *at += l.len() + 1;
                Some((here, l))
            })
            .find(|(_, l)| l.split_whitespace().collect::<String>() == "gyre=1")
            .map(|(at, _)| at)
            .ok_or_else(|| missing("the line gyre = 1 is missing."))?;
        let rest = &block[start..];
        let mid = rest.find(SPLIT).ok_or_else(|| missing(&format!("the line {SPLIT} is missing.")))?;
        let fence = |s: &str| s.lines().filter(|l| !l.trim_start().starts_with("```")).collect::<Vec<_>>().join("\n");
        let settings = fence(&rest[..mid]);
        let mut glsl = rest[mid + SPLIT.len()..].trim_start_matches('\n').to_string();
        // the shader ends at the closing fence, whatever the AI writes after it
        let mut kept = Vec::new();
        for (i, l) in glsl.lines().enumerate() {
            if l.trim_start().starts_with("```") {
                if i == 0 { continue } else { break }
            }
            kept.push(l);
        }
        glsl = kept.join("\n") + "\n";
        let name = settings.parse::<Table>().ok().and_then(|t| Some(t.get("skin")?.get("name")?.as_str()?.to_string()));
        Skin::parse(&slug(name.as_deref().unwrap_or("skin")), settings.trim_end(), &glsl)
    }

    pub fn to_text(&self) -> String {
        format!("{}\n\n{SPLIT}\n{}", self.settings.trim_end(), self.glsl.trim_start())
    }

    /// The skin as text, with this person's changes as its new starting values.
    pub fn to_shared_text(&self) -> String {
        let mut lines: Vec<String> = self.settings.trim_end().lines().map(String::from).collect();
        let head = |l: &str| l.split('=').next().map(|n| n.trim().to_string());
        for v in self.vars.iter().filter(|v| v.value != v.default) {
            let new = match (&v.value, &v.kind) {
                (Value::Color(c), _) => format!("\"{}\"", hex(*c)),
                (Value::Number(n), _) => format!("{}", (n * 1e4).round() / 1e4),
                (Value::Toggle(b), _) => b.to_string(),
                (Value::Choice(i), Kind::Choice(l)) => Toml::String(l[*i].clone()).to_string(),
                (Value::Font(f), _) => Toml::String(f.clone()).to_string(),
                _ => continue,
            };
            // other sections have lines with the same names, such as the page's font
            let from = lines.iter().position(|l| l.trim() == "[vars]").unwrap_or(lines.len());
            match (from..lines.len()).find(|i| head(&lines[*i]).as_deref() == Some(&v.name)) {
                Some(i) => {
                    if let Some(l) = with_value(&lines[i], &new) {
                        lines[i] = l;
                    }
                }
                // a setting every skin has, which this one did not write down
                None => {
                    let kind = match &v.kind {
                        Kind::Color => "kind = \"color\"".to_string(),
                        Kind::Number { min, max, step } => format!("kind = \"number\", min = {min}, max = {max}, step = {step}"),
                        Kind::Font => "kind = \"font\"".to_string(),
                        _ => continue,
                    };
                    if !lines.iter().any(|l| l.trim() == "[vars]") {
                        lines.push("\n[vars]".into());
                    }
                    let at = lines.iter().position(|l| l.trim() == "[vars]").map_or(lines.len(), |i| i + 1);
                    lines.insert(at, format!("{} = {{ {kind}, label = {}, value = {new} }}", v.name, Toml::String(v.label.clone())));
                }
            }
        }
        format!("{}\n\n{SPLIT}\n{}", lines.join("\n"), self.glsl.trim_start())
    }

    pub fn var(&self, name: &str) -> Option<&Var> {
        self.vars.iter().find(|v| v.name == name)
    }
    pub fn color(&self, name: &str) -> [f32; 3] {
        match self.var(name).map(|v| &v.value) {
            Some(Value::Color(c)) => *c,
            _ => [1.0; 3],
        }
    }
    pub fn number(&self, name: &str) -> f32 {
        match self.var(name).map(|v| &v.value) {
            Some(Value::Number(n)) => *n,
            _ => 0.0,
        }
    }
    /// Does the drawing have a plate for every name? Then the names stay exactly on them.
    pub fn plated(&self) -> bool {
        self.shape.plate > 0.0 || self.glsl.contains("label_half")
    }
    pub fn font(&self) -> &str {
        match self.var("font").map(|v| &v.value) {
            Some(Value::Font(f)) => f,
            _ => "",
        }
    }

    /// Change a setting. A value of the wrong kind is ignored; numbers are kept inside their range.
    pub fn set(&mut self, name: &str, value: Value) {
        let Some(v) = self.vars.iter_mut().find(|v| v.name == name) else { return };
        v.value = match (&v.kind, value) {
            (Kind::Number { min, max, .. }, Value::Number(n)) if n.is_finite() => Value::Number(n.clamp(*min, *max)),
            (Kind::Color, c @ Value::Color(_)) => c,
            (Kind::Toggle, t @ Value::Toggle(_)) => t,
            (Kind::Choice(list), Value::Choice(i)) if i < list.len() => Value::Choice(i),
            (Kind::Font, f @ Value::Font(_)) => f,
            _ => return,
        };
    }

    /// What this person changed, as a table to save. Settings still at the skin's own value are left out,
    /// so an update to the skin can still improve them.
    pub fn changes(&self) -> Table {
        let mut t = Table::new();
        for v in self.vars.iter().filter(|v| v.value != v.default) {
            let w = match (&v.value, &v.kind) {
                (Value::Color(c), _) => Toml::String(hex(*c)),
                (Value::Number(n), _) => Toml::Float((*n as f64 * 10000.0).round() / 10000.0),
                (Value::Toggle(b), _) => Toml::Boolean(*b),
                (Value::Choice(i), Kind::Choice(l)) => Toml::String(l[*i].clone()),
                (Value::Font(f), _) => Toml::String(f.clone()),
                _ => continue,
            };
            t.insert(v.name.clone(), w);
        }
        t
    }

    pub fn apply(&mut self, changes: &Table) {
        for (name, w) in changes {
            let Some(v) = self.var(name) else { continue };
            let value = match (&v.kind, w) {
                (Kind::Color, Toml::String(s)) => parse_hex(s).map(Value::Color),
                (Kind::Number { .. }, Toml::Float(f)) => Some(Value::Number(*f as f32)),
                (Kind::Number { .. }, Toml::Integer(i)) => Some(Value::Number(*i as f32)),
                (Kind::Toggle, Toml::Boolean(b)) => Some(Value::Toggle(*b)),
                (Kind::Choice(l), Toml::String(s)) => l.iter().position(|o| o == s).map(Value::Choice),
                (Kind::Font, Toml::String(s)) => Some(Value::Font(s.clone())),
                _ => None,
            };
            if let Some(value) = value {
                self.set(&name.clone(), value);
            }
        }
    }

    /// Settings in the order the shader reads them, four numbers each.
    pub fn uniforms(&self) -> [[f32; 4]; MAX_VARS] {
        let mut out = [[0.0; 4]; MAX_VARS];
        for (o, v) in out.iter_mut().zip(self.shader_vars()) {
            *o = match &v.value {
                Value::Color(c) => [c[0], c[1], c[2], 1.0],
                Value::Number(n) => [*n, 0.0, 0.0, 0.0],
                Value::Toggle(b) => [*b as u8 as f32, 0.0, 0.0, 0.0],
                Value::Choice(i) => [*i as f32, 0.0, 0.0, 0.0],
                Value::Font(_) => [0.0; 4],
            };
        }
        out
    }

    pub(crate) fn shader_vars(&self) -> impl Iterator<Item = &Var> {
        self.vars.iter().filter(|v| v.kind != Kind::Font)
    }
}
