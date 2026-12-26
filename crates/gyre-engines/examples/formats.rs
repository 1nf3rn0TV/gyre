//! Which file Gyre turns into which: the source of the table in `docs/formats.md`.
//! `cargo run -p gyre-engines --example formats`

use gyre_formats::format::readable_grouped;
use gyre_formats::targets_for;

fn main() {
    for (category, formats) in readable_grouped() {
        println!("## {category:?}");
        for f in formats {
            let to: Vec<_> = targets_for(f).iter().filter(|t| gyre_engines::is_runnable(f, t)).map(|t| t.ext).collect();
            if !to.is_empty() {
                println!("{} ({}) {:?} by {}: {}", f.ext, f.name, f.aliases, gyre_engines::engine_name_for(f, targets_for(f)[0]), to.join(" "));
            }
        }
    }
}
