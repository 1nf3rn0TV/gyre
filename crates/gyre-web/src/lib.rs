//! Gyre's skin code for a web page. A page writes text into memory, calls a function, and reads text back.
//! Results are JSON, so no binding generator is needed.

use gyre_skin::{hex, Kind, Skin, SkinError, Value};
use serde_json::{json, Value as Json};

pub fn describe(skin: &Skin) -> Result<Json, SkinError> {
    let vars: Vec<Json> = skin
        .vars
        .iter()
        .map(|v| {
            let mut j = match (&v.kind, &v.value) {
                (Kind::Color, Value::Color(c)) => json!({ "kind": "color", "value": hex(*c) }),
                (Kind::Number { min, max, step }, Value::Number(n)) => json!({ "kind": "number", "value": n, "min": min, "max": max, "step": step }),
                (Kind::Toggle, Value::Toggle(b)) => json!({ "kind": "toggle", "value": b }),
                (Kind::Choice(l), Value::Choice(i)) => json!({ "kind": "choice", "value": i, "options": l }),
                (_, Value::Font(f)) => json!({ "kind": "font", "value": f }),
                _ => Json::Null,
            };
            j["name"] = json!(v.name);
            j["label"] = json!(v.label);
            j
        })
        .collect();
    Ok(json!({
        "id": skin.id, "name": skin.name, "author": skin.author, "about": skin.about, "license": skin.license,
        "label_radius": skin.shape.label_radius, "plated": skin.plated(), "plate": skin.shape.plate, "twist": skin.shape.twist, "open_turn": skin.shape.open_turn,
        "ink": hex(skin.page.ink), "paper": hex(skin.page.paper), "page_font": skin.page.font,
        "vars": vars, "shader": gyre_skin::to_web(skin)?, "text": skin.to_text(),
    }))
}

fn change(skin: &mut Skin, changes: &Json) {
    let Some(changes) = changes.as_object() else { return };
    for (name, new) in changes {
        let Some(var) = skin.var(name) else { continue };
        let value = match var.kind {
            Kind::Color => new.as_str().and_then(gyre_skin::parse_hex).map(Value::Color),
            Kind::Number { .. } => new.as_f64().map(|n| Value::Number(n as f32)),
            Kind::Toggle => new.as_bool().map(Value::Toggle),
            Kind::Choice(_) => new.as_u64().map(|n| Value::Choice(n as usize)),
            Kind::Font => new.as_str().map(|s| Value::Font(s.into())),
        };
        if let Some(v) = value {
            skin.set(name, v);
        }
    }
}

/// A skin's text in, everything a page needs to draw it out, or why it does not work and what to tell the AI.
pub fn read(text: &str) -> Json {
    match Skin::from_text(text).and_then(|s| describe(&s)) {
        Ok(j) => json!({ "ok": j }),
        Err(e) => {
            let line = if let SkinError::Shader { line, .. } = &e { json!(line) } else { Json::Null };
            json!({ "error": e.to_string(), "line": line, "fix": gyre_skin::fix_prompt(&e, text) })
        }
    }
}

/// `{ "text": a skin, "changes": { "accent": "#00ff88" } }` in, the skin's text with those changes out.
pub fn share(input: &str) -> Json {
    let Ok(j) = serde_json::from_str::<Json>(input) else { return Json::Null };
    match Skin::from_text(j["text"].as_str().unwrap_or("")) {
        Ok(mut s) => {
            change(&mut s, &j["changes"]);
            json!(s.to_shared_text())
        }
        Err(_) => Json::Null,
    }
}

/// The AI prompt, starting from this skin if it is one.
pub fn prompt(text: &str) -> Json {
    json!(gyre_skin::skin_prompt(Skin::from_text(text).ok().as_ref()))
}

/// Memory for the page to write into. It is given back by `gyre_call`.
#[no_mangle]
pub extern "C" fn gyre_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8
}

/// Trace RGBA supplied by the browser worker. The output is length-prefixed UTF-8.
/// # Safety
/// The caller transfers ownership of a buffer from gyre_alloc of exactly len bytes.
#[no_mangle]
pub unsafe extern "C" fn gyre_trace_rgba(ptr: *mut u8, len: usize, w: u32, h: u32, mode: usize, colors: u8, detail: u8) -> *mut u8 {
    let data = Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)).into_vec();
    let style = ["auto","logo","illustration","photo","lineart","bw"].get(mode).copied().unwrap_or("auto");
    let svg = gyre_trace::trace(data,w,h,style,colors.min(32),detail.min(100)).unwrap_or_default();
    let mut out = (svg.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(svg.as_bytes());
    Box::into_raw(out.into_boxed_slice()) as *mut u8
}

/// Runs one function on the text at `ptr`. The answer starts with its length (4 bytes) and is freed with `gyre_free`.
///
/// # Safety
/// `ptr` and `len` must come from `gyre_alloc`.
#[no_mangle]
pub unsafe extern "C" fn gyre_call(what: u32, ptr: *mut u8, len: usize) -> *mut u8 {
    let input = Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len));
    let text = String::from_utf8_lossy(&input);
    let answer = match what {
        0 => read(&text),
        1 => share(&text),
        _ => prompt(&text),
    }
    .to_string();
    let mut out = (answer.len() as u32).to_le_bytes().to_vec();
    out.extend(answer.as_bytes());
    Box::into_raw(out.into_boxed_slice()) as *mut u8
}

/// # Safety
/// `ptr` must come from `gyre_call`, and `len` must be its length plus 4.
#[no_mangle]
pub unsafe extern "C" fn gyre_free(ptr: *mut u8, len: usize) {
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_skin_becomes_a_web_shader() {
        for s in gyre_skin::built_in() {
            let j = read(&s.to_text());
            let code = j["ok"]["shader"].as_str().unwrap_or_else(|| panic!("{}: {j}", s.name));
            assert!(code.starts_with("#version 300 es\n"), "{code:.80}");
            assert!(code.contains("uniform GyreBlock") && code.matches("if (GY_WHEEL) {").count() == 1, "{}", s.name);
            assert_eq!(code.matches("gl_FragCoord").count(), 3, "only the flipped one is left");
        }
    }

    #[test]
    fn mistakes_come_back_with_their_line_and_a_prompt() {
        let text = gyre_skin::built_in()[0].to_text().replacen("vec3 ground(vec2 p) {", "vec3 ground(vec2 p) {\n  nothing(p);", 1);
        let j = read(&text);
        assert!(j["line"].as_u64().is_some_and(|l| l > 0), "{j}");
        assert!(j["fix"].as_str().unwrap().contains("nothing(p)"));
    }

    #[test]
    fn changes_are_written_into_the_shared_text() {
        let text = gyre_skin::built_in()[0].to_text();
        let out = share(&json!({ "text": text, "changes": { "accent": "#00ff88", "glow": 0.5, "nope": 1 } }).to_string());
        let s = Skin::from_text(out.as_str().unwrap()).unwrap();
        assert_eq!((hex(s.color("accent")), s.number("glow")), ("#00ff88".to_string(), 0.5));
    }

    #[test]
    fn the_calls_a_page_makes_give_their_memory_back() {
        let ask = b"not a skin";
        unsafe {
            let p = gyre_alloc(ask.len());
            std::ptr::copy_nonoverlapping(ask.as_ptr(), p, ask.len());
            let out = gyre_call(0, p, ask.len());
            let n = u32::from_le_bytes(*(out as *const [u8; 4])) as usize;
            let j: Json = serde_json::from_slice(std::slice::from_raw_parts(out.add(4), n)).unwrap();
            assert!(j["error"].as_str().unwrap().contains("not a Gyre skin"));
            gyre_free(out, n + 4);
        }
    }
}
