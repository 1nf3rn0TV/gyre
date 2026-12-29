//! Writes what the website and the app need to know about skins: `cargo run -p gyre-web --example site -- site/data`.
//!
//! `skins.json` are the skins that come with Gyre. `workshop/` is the community workshop, made from the folder
//! `workshop` of the source: `index.json` is the list the app reads, and every skin has its text, its picture and
//! what a web page needs to draw it.

use gyre_skin::Skin;
use serde_json::{json, Value};
use sha2::Digest;
use std::path::{Path, PathBuf};

fn main() {
    let to = PathBuf::from(std::env::args().nth(1).expect("where to?"));
    std::fs::create_dir_all(&to).unwrap();
    // what a page needs to draw a skin; the outer ring is a program of its own
    let whole = |s: &Skin| -> Result<Value, Box<dyn std::error::Error>> {
        let mut all = gyre_web::describe(s)?;
        all["ring"] = gyre_skin::to_web_ring(s)?.into();
        Ok(all)
    };
    let skins: Vec<_> = gyre_skin::built_in().iter().map(|s| whole(s).unwrap()).collect();
    std::fs::write(to.join("skins.json"), serde_json::to_string(&skins).unwrap()).unwrap();
    std::fs::write(to.join("prompt.txt"), gyre_skin::skin_prompt(None)).unwrap();

    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../workshop");
    let out = to.join("workshop");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();
    let mut list: Vec<Value> = vec![];
    for d in std::fs::read_dir(from).into_iter().flatten().flatten().map(|d| d.path()).filter(|d| d.is_dir() && !d.ends_with("slices")) {
        let id = d.file_name().unwrap().to_string_lossy().into_owned();
        let read = |f: &str| std::fs::read_to_string(d.join(f)).unwrap_or_else(|e| panic!("workshop/{id}/{f}: {e}")).replace("\r\n", "\n");
        let about: Value = serde_json::from_str(&read("meta.json")).unwrap();
        // Keep one source for skins that also ship with Gyre. Their existing IDs are stable across renames.
        let bundled = about["bundled"] == true;
        let skin = if bundled {
            gyre_skin::shipped(&id).unwrap_or_else(|| panic!("workshop/{id} is not a bundled skin"))
        } else {
            let skin = Skin::parse(&id, &read("skin.toml"), &read("wheel.glsl")).unwrap_or_else(|e| panic!("workshop/{id}: {e}"));
            assert_eq!(gyre_skin::slug(&skin.name), id, "the folder of {} has another name", skin.name);
            skin
        };
        let text = skin.to_text().replace("\r\n", "\n");
        Skin::from_text(&text).unwrap_or_else(|e| panic!("workshop/{id}/skin.txt: {e}"));
        let hash: String = sha2::Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        let mut all = whole(&skin).unwrap_or_else(|e| panic!("workshop/{id}: {e}"));
        all["added"] = about["added"].clone();
        let dir = out.join(&id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("skin.txt"), &text).unwrap();
        std::fs::write(dir.join("skin.json"), all.to_string()).unwrap();
        std::fs::copy(d.join("preview.jpg"), dir.join("preview.jpg")).unwrap_or_else(|e| panic!("workshop/{id}/preview.jpg: {e}"));
        list.push(json!({"id": id, "name": skin.name, "author": skin.author, "by": about["by"], "about": skin.about, "license": skin.license, "added": about["added"], "hash": hash, "bundled": bundled}));
    }
    // slices of the wheel that people shared; the tests of gyre-tools look at what they do
    let mut slices: Vec<Value> = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../workshop/slices")).into_iter().flatten().flatten()
        .map(|f| serde_json::from_slice(&std::fs::read(f.path()).unwrap()).unwrap_or_else(|e| panic!("{:?}: {e}", f.path()))).collect();
    slices.sort_by_key(|s| s["name"].as_str().unwrap_or_default().to_lowercase());
    std::fs::write(out.join("slices.json"), json!({"gyre": 1, "slices": slices}).to_string()).unwrap();
    // Newest first, with downloads before bundled skins on the same day.
    list.sort_by_key(|s| (std::cmp::Reverse(s["added"].as_str().unwrap_or_default().to_string()), s["bundled"] == true, s["name"].as_str().unwrap_or_default().to_lowercase()));
    println!("{} skins, {} in the workshop", skins.len(), list.len());
    std::fs::write(out.join("index.json"), json!({"gyre": 1, "skins": list}).to_string()).unwrap();
}
