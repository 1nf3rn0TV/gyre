use gyre_skin::*;

const TOML: &str = "gyre = 1\n[skin]\nname = \"Test\"\n[vars]\naccent = { kind = \"color\", value = \"#336699\" }\nfizz = { kind = \"number\", value = 0.5, min = 0, max = 2 }\nbig = { kind = \"toggle\", value = true }\nmood = { kind = \"choice\", options = [\"calm\", \"wild\"], value = \"wild\" }\n";
const GLSL: &str = "vec3 ground(vec2 p) {\n  return accent * fizz;\n}\nvec4 wheel(vec2 p) {\n  vec4 o = vec4(0.0);\n  if (big && mood == 1) { lay(o, backdrop(p, 0.05), cover(length(p) - 1.0)); }\n  return o;\n}\n";

fn with(glsl: &str) -> Result<String> {
    Skin::parse("t", TOML, glsl).and_then(|s| to_hlsl(&s)).map(|h| h.source)
}
fn wheel(body: &str) -> String {
    format!("vec3 ground(vec2 p) {{ return accent; }}\nvec4 wheel(vec2 p) {{\n{body}\n}}\n")
}
fn refused(glsl: &str) -> (u32, String) {
    match with(glsl) {
        Err(SkinError::Shader { line, message }) => (line, message),
        other => panic!("should be refused: {other:?}"),
    }
}

#[test]
fn every_built_in_skin_translates() {
    let all = built_in();
    assert_eq!(all[0].name, "Spiral glass", "the default comes first");
    assert_eq!(all.len(), 160);
    let mut ids = std::collections::HashSet::new();
    let mut names = std::collections::HashSet::new();
    for skin in &all {
        assert!(ids.insert(&skin.id), "duplicate skin id {}", skin.id);
        assert!(names.insert(skin.name.to_lowercase()), "duplicate skin name {}", skin.name);
    }
    for s in &all {
        let h = to_hlsl(s).unwrap_or_else(|e| panic!("{}: {e}", s.name)).source;
        assert!(h.contains("gyDesktop.SampleLevel(gyLinear"), "{} reads the desktop", s.name);
        assert!(!h.contains("nagaSampler"), "no sampler heap: Direct3D 11 has none");
    }
}

#[test]
fn the_example_in_the_guide_is_a_working_skin() {
    let guide = include_str!("../../../docs/skins.md");
    let s = Skin::from_text(guide).expect("example parses");
    assert_eq!(s.name, "Soft ring");
    to_hlsl(&s).expect("example translates");
}

#[test]
fn all_kinds_of_settings_reach_the_shader() {
    with(GLSL).unwrap();
    let s = Skin::parse("t", TOML, GLSL).unwrap();
    let u = s.uniforms();
    assert_eq!(u[0], [0.2, 0.4, 0.6, 1.0]);
    assert_eq!((u[1][0], u[2][0], u[3][0]), (0.5, 1.0, 1.0));
    assert_eq!(s.number("font_size"), 16.0, "common settings are filled in");
}

#[test]
fn a_skin_survives_being_sent_as_text() {
    for s in built_in() {
        let mut back = Skin::from_text(&s.to_text()).unwrap();
        back.id = s.id.clone();
        assert_eq!(back.vars, s.vars);
        assert_eq!(back.glsl.trim(), s.glsl.trim());
    }
}

#[test]
fn an_ai_answer_with_chatter_around_it_still_works() {
    let sent = format!("Sure! Here is your skin:\n\n```toml\n{TOML}\n{SPLIT}\n{GLSL}```\n\nHope you like it, it uses `wheel`!\n");
    assert_eq!(Skin::from_text(&sent).unwrap().name, "Test");
    let split = format!("```toml\n{TOML}```\n{SPLIT}\n```glsl\n{GLSL}```\nEnjoy.\n").replace('\n', "\r\n");
    to_hlsl(&Skin::from_text(&split).unwrap()).unwrap();
    assert!(matches!(Skin::from_text("hello"), Err(SkinError::Format(_))));
}

#[test]
fn changes_are_kept_apart_from_the_skin() {
    let mut s = built_in().remove(0);
    assert!(s.changes().is_empty());
    s.set("accent", Value::Color(parse_hex("#00ff88").unwrap()));
    s.set("glow", Value::Number(99.0));
    s.set("glow", Value::Toggle(true));
    s.set("nope", Value::Number(1.0));
    let saved = s.changes();
    assert_eq!(saved.len(), 2);
    let mut fresh = built_in().remove(0);
    fresh.apply(&saved);
    assert_eq!(hex(fresh.color("accent")), "#00ff88");
    assert_eq!(fresh.number("glow"), 2.0, "kept inside its range");
}

#[test]
fn dangerous_shaders_are_refused() {
    for body in [
        "while (true) { }\nreturn vec4(0.0);",
        "for (;;) { }\nreturn vec4(0.0);",
        "for (int i = 0; i < 999999; i++) { }\nreturn vec4(0.0);",
        "int n = 9; for (int i = 0; i < n; i++) { }\nreturn vec4(0.0);",
        "for (int i = 0; i < 9; i++) { i = 0; }\nreturn vec4(0.0);",
        "for (int i = 0; i < 9; i++) i -= 1;\nreturn vec4(0.0);",
        "for (int i = 0; i < 9; i++) { --i; }\nreturn vec4(0.0);",
        "for (int i = 0; i < 128; i++) { for (int j = 0; j < 128; j++) { for (int k = 0; k < 128; k++) { } } }\nreturn vec4(0.0);",
        "return gy_out;",
        "return texture(x, p);",
    ] {
        refused(&wheel(body));
    }
    refused(&format!("#define L for(;;)\n{}", wheel("return vec4(0.0);")));
    refused(&format!("#include \"C:/secret.txt\"\n{}", wheel("return vec4(0.0);")));
    refused(&format!("#define W wh##ile\n{}", wheel("return vec4(0.0);")));
    refused("vec3 ground(vec2 p) { return p.xyx; }");
}

#[test]
fn normal_loops_are_fine() {
    with(&wheel("float s = 0.0; for (int i = 0; i < 9; i++) { s += float(i); if (i == 3) { break; } }\nreturn vec4(s);")).unwrap();
    with(&wheel("float s = 0.0; for (int i = 1; i <= 4; ++i) s += 1.0; // while we wait\nreturn vec4(s);")).unwrap();
}

#[test]
fn errors_point_at_the_line_in_the_skin() {
    let (line, message) = refused("vec3 ground(vec2 p) {\n  return accent;\n}\nvec4 wheel(vec2 p) {\n  float a = 1.0;\n  return vec4(oops);\n}\n");
    assert_eq!(line, 6, "{message}");
    let (line, _) = refused("vec3 ground(vec2 p) {\n  return accent;\n}\nvec4 wheel(vec2 p) {\n  float a = 1.0\n  return vec4(a);\n}\n");
    assert!((5..=6).contains(&line), "line {line}");
}

#[test]
fn an_early_return_is_explained() {
    let (line, message) = refused(&wheel("  return vec4(1.0);\n  float a = noise(p) * 2.0;\n  return vec4(a);"));
    assert!(message.contains("remove that return"), "{message}");
    assert_eq!(line, 2, "the function");
    with(&wheel("  if (p.x > 0.0) return vec4(1.0);\n  float a = noise(p) * 2.0;\n  return vec4(a);")).expect("a return inside an if is fine");
}

#[test]
fn bad_settings_say_what_is_wrong() {
    let say = |vars: &str| Skin::parse("t", &format!("gyre = 1\n[skin]\nname = \"T\"\n[vars]\n{vars}\n"), GLSL).unwrap_err().to_string();
    assert!(say("time = { kind = \"number\", value = 1 }").contains("already used"));
    assert!(say("Big = { kind = \"number\", value = 1 }").contains("lowercase"));
    assert!(say("a = { kind = \"colour\", value = 1 }").contains("not one of"));
    assert!(say("accent = { kind = \"number\", value = 1 }").contains("must have kind"));
    assert!(say("a = {").contains("line"));
    assert!(Skin::parse("t", "gyre = 9\n[skin]\nname=\"T\"", GLSL).unwrap_err().to_string().contains("version 9"));
}

#[test]
fn the_prompt_is_complete_and_the_fix_quotes_the_line() {
    let s = built_in().remove(0);
    let p = skin_prompt(Some(&s));
    assert!(p.ends_with("## My idea\n\n") && p.contains("slice_at") && p.contains("float blade(vec2 p)"));
    let e = SkinError::Shader { line: 2, message: "unknown name".into() };
    assert!(fix_prompt(&e, &format!("x\n{SPLIT}\none\n  two();\n")).contains("two();"));
}

#[test]
fn ids_are_safe_folder_names() {
    assert_eq!(slug("Neon Rain!"), "neon-rain");
    assert_eq!(slug("..\\..\\evil"), "evil");
    assert_eq!(slug("___"), "skin");
}

#[test]
fn a_shared_skin_carries_the_changes() {
    for mut skin in gyre_skin::built_in() {
        let wanted: Vec<(String, Value)> = skin
            .vars
            .iter()
            .map(|v| {
                let new = match (&v.kind, &v.value) {
                    (Kind::Color, _) => Value::Color(gyre_skin::parse_hex("#12ab9f").unwrap()),
                    (Kind::Number { min, step, .. }, _) => Value::Number(min + step),
                    (Kind::Toggle, Value::Toggle(b)) => Value::Toggle(!b),
                    (Kind::Choice(l), _) => Value::Choice(l.len() - 1),
                    _ => Value::Font("Arial, Comic Sans MS".into()),
                };
                (v.name.clone(), new)
            })
            .collect();
        wanted.iter().for_each(|(n, v)| skin.set(n, v.clone()));
        let back = Skin::from_text(&skin.to_shared_text()).unwrap_or_else(|e| panic!("{}: {e}", skin.name));
        for v in &skin.vars {
            let b = back.var(&v.name).unwrap();
            let same = match (&b.default, &v.value) {
                (Value::Number(a), Value::Number(b)) => (a - b).abs() < 1e-3,
                (a, b) => a == b,
            };
            assert!(same, "{} {}: {:?} is not {:?}", skin.name, v.name, b.default, v.value);
            assert_eq!(b.label, v.label);
        }
        assert_eq!(back.glsl.trim(), skin.glsl.trim());
    }
}
