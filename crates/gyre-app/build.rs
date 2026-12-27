use std::hash::{Hash, Hasher};

fn main() {
    // compiled skins are kept on disk, so they must be made again when the shared shader code changes
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for f in ["prelude.glsl", "epilogue.glsl", "shader.rs"] {
        let p = format!("../gyre-skin/src/{f}");
        println!("cargo:rerun-if-changed={p}");
        std::fs::read_to_string(&p).unwrap_or_default().hash(&mut h);
    }
    println!("cargo:rustc-env=GYRE_SHADER_STAMP={:016x}", h.finish());

    // shaders compiled by an earlier build with `gyre --bake crates/gyre-app/baked.bin`
    println!("cargo:rerun-if-changed=baked.bin");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("baked.bin");
    std::fs::write(out, std::fs::read("baked.bin").unwrap_or_default()).unwrap();

    // what is new in this version, for the window that says so
    let notes = format!("../../.github/releases/v{}.md", env!("CARGO_PKG_VERSION"));
    println!("cargo:rerun-if-changed={notes}");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("notes.md");
    std::fs::write(out, std::fs::read(&notes).unwrap_or_default()).unwrap();

    println!("cargo:rerun-if-changed=../../assets/gyre.ico");
    println!("cargo:rerun-if-changed=gyre.manifest");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut r = winresource::WindowsResource::new();
        r.set("ProductName", "Gyre").set("FileDescription", "Gyre").set("LegalCopyright", "Apache-2.0, the Gyre authors");
        r.set_manifest_file("gyre.manifest");
        if std::path::Path::new("../../assets/gyre.ico").exists() {
            r.set_icon("../../assets/gyre.ico");
        }
        if let Err(e) = r.compile() {
            println!("cargo:warning=no icon in the exe: {e}");
        }
    }
}
