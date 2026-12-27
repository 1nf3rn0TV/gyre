#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod ask;
mod card;
mod compile;
mod desk;
mod drop_target;
mod film;
mod gpu;
mod hook;
mod jobs;
mod look;
mod options;
mod overlay;
mod shell;
mod shot;
mod sound;
mod store;
mod studio;
mod surface;
mod text;
mod ui;
mod words;

fn main() {
    options::start();
    gyre_tools::helper::set_dir(store::modules_dir());
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("--compile-skin") => {
            compile::serve();
            Ok(())
        }
        Some("--bake") => compile::bake(std::path::Path::new(args.get(1).map_or("baked.bin", String::as_str))),
        Some("--remove") => shell::remove(),
        Some("--film") => film::wheel(&args[1..]),
        Some("--film-studio") => film::studio(&args[1..]),
        Some("--shot") => shot::shot(&args[1..]),
        Some("--shot-studio") => shot::studio(&args[1..]),
        Some("--check") => shot::check(&args[1..]),
        Some("--open") => app::run(args[1..].iter().map(std::path::PathBuf::from).collect(), true),
        Some("--again") => {
            // started by a Gyre that is closing: wait until it is gone
            std::thread::sleep(std::time::Duration::from_millis(1200));
            app::run(vec![], true)
        }
        a => app::run(vec![], a == Some("--quiet")),
    };
    if let Err(e) = r {
        eprintln!("{e:#}");
        std::process::exit(1);
    }
}
