//! Skin GLSL to HLSL. The skin's code is placed between a prelude (names it can use) and an epilogue
//! (the entry point), so line numbers in errors are moved back to match the skin's own file.

use crate::{Kind, Result, Skin, SkinError};
use naga::{back::hlsl, front::glsl, valid, ShaderStage};

const PRELUDE: &str = include_str!("prelude.glsl");
const EPILOGUE: &str = concat!(include_str!("ring.glsl"), include_str!("epilogue.glsl"));
/// Placed right after the skin's own `ground`, because it calls it.
const BACKDROP: &str =
    " vec3 backdrop(vec2 p, float blur) { if (on_ring) { p = gy_back(p); } if (desktop) { return gy_screen(p, blur); } return ground(p); }";

fn declare(skin: &Skin) -> (String, String) {
    let (mut decl, mut set) = (String::new(), String::new());
    for (i, v) in skin.shader_vars().enumerate() {
        let (ty, get) = match v.kind {
            Kind::Color => ("vec3", format!("gy_var[{i}].rgb")),
            Kind::Number { .. } => ("float", format!("gy_var[{i}].x")),
            Kind::Toggle => ("bool", format!("gy_var[{i}].x > 0.5")),
            Kind::Choice(_) => ("int", format!("int(gy_var[{i}].x + 0.5)")),
            Kind::Font => continue,
        };
        decl.push_str(&format!("{ty} {}; ", v.name));
        set.push_str(&format!("{} = {get}; ", v.name));
    }
    (decl, set)
}

/// Where the body of `vec3 ground(vec2 p) { ... }` ends.
fn end_of_ground(src: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(at) = src[from..].find("ground") {
        let at = from + at;
        from = at + 6;
        let before = src[..at].trim_end();
        if !before.ends_with("vec3") || src[..at].rsplit('\n').next().is_some_and(|l| l.contains("//")) {
            continue;
        }
        let mut depth = 0;
        for (i, c) in src[at..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(at + i + 1);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// Direct3D shader source and the name of its entry point.
pub struct Hlsl {
    pub source: String,
    pub entry: String,
}

fn understand(skin: &Skin, backdrop: &str, epilogue: &str) -> Result<(naga::Module, valid::ModuleInfo)> {
    crate::check_source(&skin.glsl)?;
    let (decl, set) = declare(skin);
    let mut body = skin.glsl.clone();
    let end = end_of_ground(&body)
        .ok_or(SkinError::Shader { line: 1, message: "could not find where ground() ends".into() })?;
    body.insert_str(end, backdrop);
    let head = format!("{PRELUDE}{decl}\n");
    let first = head.matches('\n').count() as u32;
    let lines = body.lines().count() as u32;
    let source = format!("{head}{body}\n{}", epilogue.replace("/*VARS*/", &set));

    let at = |span: naga::Span, message: String| {
        let line = if span.is_defined() { span.location(&source).line_number } else { 0 };
        let line = line.saturating_sub(first).clamp(1, lines.max(1));
        SkinError::Shader { line, message }
    };
    let module = glsl::Frontend::default()
        .parse(&glsl::Options::from(ShaderStage::Fragment), &source)
        .map_err(|e| {
            let first = &e.errors[0];
            at(first.meta, first.kind.to_string())
        })?;
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
        .validate(&module)
        .map_err(|e| {
            let span = e.spans().next().map(|s| s.0).unwrap_or_default();
            let mut why = e.as_inner().to_string();
            let mut inner: Option<&dyn std::error::Error> = std::error::Error::source(e.as_inner());
            while let Some(s) = inner {
                why = s.to_string();
                inner = s.source();
            }
            // naga's words for a function call that comes after a return. It points at the function, not at the call
            if why.contains("not visited by the appropriate statement") {
                why = "part of this function comes after a return, so it never runs: remove that return, or everything after it".into();
            }
            at(span, why)
        })?;
    Ok((module, info))
}

fn broken(e: impl std::fmt::Display) -> SkinError {
    SkinError::Shader { line: 1, message: format!("could not translate the shader: {e}") }
}

pub fn to_hlsl(skin: &Skin) -> Result<Hlsl> {
    let (module, info) = understand(skin, BACKDROP, EPILOGUE)?;
    let options = hlsl::Options {
        shader_model: hlsl::ShaderModel::V5_0,
        restrict_indexing: true,
        force_loop_bounding: false,
        zero_initialize_workgroup_memory: false,
        ..Default::default()
    };
    let mut out = String::new();
    let pipeline = hlsl::PipelineOptions::default();
    let info = hlsl::Writer::new(&mut out, &options, &pipeline)
        .write(&module, &info, None)
        .map_err(broken)?;
    let entry = match info.entry_point_names.into_iter().next() {
        Some(Ok(name)) => name,
        Some(Err(e)) => return Err(broken(e)),
        None => return Err(broken("no entry point")),
    };
    Ok(Hlsl { source: connect_desktop(&out)?, entry })
}

/// The prelude's `gy_desktop` is a stand-in: here it becomes a read of the blurred desktop picture.
fn connect_desktop(hlsl: &str) -> Result<String> {
    let lost = || SkinError::Shader { line: 1, message: "internal: desktop reader not found".into() };
    let at = hlsl.find("float4 gy_desktop(").ok_or_else(lost)?;
    let open = at + hlsl[at..].find('{').ok_or_else(lost)?;
    let close = open + hlsl[open..].find("\n}").ok_or_else(lost)?;
    let args = &hlsl[at + "float4 gy_desktop(".len()..open];
    let names: Vec<&str> = args.trim().trim_end_matches(')').split(',').filter_map(|a| a.split_whitespace().last()).collect();
    let [uv, lod] = names[..] else { return Err(lost()) };
    Ok(format!(
        "Texture2D<float4> gyDesktop : register(t0);\nSamplerState gyLinear : register(s0);\n{}{{\n    return gyDesktop.SampleLevel(gyLinear, {uv}, {lod});{}",
        &hlsl[..open],
        &hlsl[close..]
    ))
}

/// The same skin for a web page: GLSL for WebGL 2. The page fills the uniform block `GyreBlock` with the same
/// numbers the app uses, sets `gyHeight` to the height of what it draws on, and defines `GY_WHEEL` as `true`, or as
/// `false` for a second, much smaller program that draws the background alone.
#[cfg(feature = "web")]
pub fn to_web(skin: &Skin) -> Result<String> {
    let mut text = web_text(skin, " vec3 backdrop(vec2 p, float blur) { return ground(p); }", include_str!("epilogue_web.glsl"))?;
    // the last call of wheel() is ours, and the condition around it becomes a word the page can switch off
    let lost = || broken("wheel not found");
    let call = text.rfind("= wheel(").ok_or_else(lost)?;
    let at = text[..call].rfind("if (").ok_or_else(lost)?;
    let end = at + text[at..].find('{').ok_or_else(lost)?;
    text.replace_range(at..end, "if (GY_WHEEL) ");
    finish_web(&text)
}

/// The outer ring of the same skin, to lay over the wheel. It is see-through everywhere else.
#[cfg(feature = "web")]
pub fn to_web_ring(skin: &Skin) -> Result<String> {
    let text = web_text(
        skin,
        " vec3 backdrop(vec2 p, float blur) { if (on_ring) { p = gy_back(p); } return ground(p); }",
        concat!(include_str!("ring.glsl"), include_str!("epilogue_ring.glsl")),
    )?;
    finish_web(&text)
}

#[cfg(feature = "web")]
fn web_text(skin: &Skin, backdrop: &str, epilogue: &str) -> Result<String> {
    use naga::back::glsl as out;
    let (module, info) = understand(skin, backdrop, epilogue)?;
    let options = out::Options { version: out::Version::Embedded { version: 300, is_webgl: true }, ..Default::default() };
    let pipeline = out::PipelineOptions { shader_stage: ShaderStage::Fragment, entry_point: "main".into(), multiview: None };
    let mut text = String::new();
    out::Writer::new(&mut text, &module, &info, &options, &pipeline, Default::default()).map_err(broken)?.write().map_err(broken)?;
    let lost = |what: &str| broken(format!("{what} not found"));

    // one known name for the block, whatever the translator called it
    let at = text.find("uniform ").ok_or_else(|| lost("uniforms"))? + 8;
    let end = at + text[at..].find([' ', '{']).ok_or_else(|| lost("uniforms"))?;
    text.replace_range(at..end, "GyreBlock");

    Ok(text)
}

/// Windows counts pixels from the top, WebGL from the bottom.
#[cfg(feature = "web")]
fn finish_web(text: &str) -> Result<String> {
    let text = text.replace("gl_FragCoord", "gyCoord");
    let (first, rest) = text.split_once('\n').ok_or_else(|| broken("version not found"))?;
    Ok(format!(
        "{first}\nprecision highp float;\nprecision highp int;\nuniform highp float gyHeight;\n\
         #define gyCoord vec4(gl_FragCoord.x, gyHeight - gl_FragCoord.y, gl_FragCoord.zw)\n{rest}"
    ))
}
