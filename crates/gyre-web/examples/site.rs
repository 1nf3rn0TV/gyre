//! Writes what the website needs to know about the built-in skins: `cargo run -p gyre-web --example site -- site/data`.

fn main() {
    let to = std::path::PathBuf::from(std::env::args().nth(1).expect("where to?"));
    std::fs::create_dir_all(&to).unwrap();
    let skins: Vec<_> = gyre_skin::built_in().iter().map(|s| gyre_web::describe(s).unwrap()).collect();
    std::fs::write(to.join("skins.json"), serde_json::to_string(&skins).unwrap()).unwrap();
    std::fs::write(to.join("prompt.txt"), gyre_skin::skin_prompt(None)).unwrap();
}
