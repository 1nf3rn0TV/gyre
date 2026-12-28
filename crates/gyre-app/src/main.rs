#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;
mod app;
mod ask;
mod card;
mod cli;
mod clouds;
mod clip;
mod codes;
mod collage;
mod compile;
mod desk;
mod devices;
mod facts;
mod drop_target;
mod editor;
mod explorer;
mod film;
mod finder;
mod float;
mod formats;
mod give;
mod gpu;
mod hook;
mod icons;
mod jobs;
mod keys;
mod loads;
mod look;
mod marks;
mod mcp;
mod media;
mod options;
mod order;
mod overlay;
mod package;
mod page;
mod pages;
mod paper;
mod remote;
mod rename;
mod tagger;
mod door;
mod phone;
mod pictures;
mod rooms;
mod shelf;
mod shell;
mod shot;
mod sound;
mod speak;
mod sticky;
mod store;
mod studio;
mod surface;
mod table;
mod text;
mod timeline;
mod ui;
mod watch;
mod words;
mod installer;
mod leave;
mod news;
mod notes;
mod setup;
mod update;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // the NVIDIA engine: this Gyre only works through pictures another one hands it
    if args.first().is_some_and(|a| a == "--net") {
        if gyre_tools::neural::main(&args[1..]).is_err() {
            std::process::exit(1);
        }
        return;
    }
    options::start();
    gyre_tools::helper::set_dir(store::modules_dir());
    if args.first().is_some_and(|a| cli::knows(a)) {
        std::process::exit(cli::main(&args));
    }
    let r = match args.first().map(String::as_str) {
        // the setup is this same program under another name
        None if setup::is_setup() || setup::fleeting() => app::run_alone(app::Alone::Setup),
        Some(a) if setup::is_setup() && a.starts_with('/') => setup::quiet(&args),
        Some("--uninstall") if args.iter().any(|a| a == "/S") => setup::leave(true),
        Some("--uninstall") => app::run_alone(app::Alone::Leave),
        Some("--installed") => app::run_new(args.get(1).map_or("", String::as_str)),
        Some("--after-msi") => update::after_msi(&args[1..]),
        Some("--compile-skin") => {
            compile::serve();
            Ok(())
        }
        Some("--bake") => compile::bake(std::path::Path::new(args.get(1).map_or("baked.bin", String::as_str))),
        Some("--remove") => shell::remove(),
        Some("--film") => film::wheel(&args[1..]),
        Some("--film-studio") => film::studio(&args[1..]),
        #[cfg(debug_assertions)]
        Some("--shot-studio" | "--shot-panel") if { speak::listen_for_notes(); false } => Ok(()),
        Some("--shot") => shot::shot(&args[1..]),
        Some("--shot-studio") => shot::studio(&args[1..]),
        Some("--shot-panel") => shot::panel(&args[1..]),
        Some("--check") => shot::check(&args[1..]),
        Some("--pack") => shot::pack(&args[1..]),
        Some("--portraits") => shot::portraits(&args[1..]),
        Some("--slice") => cli::slice(&args[1..]),
        // from the website: gyre://skin/vinyl
        Some("--link") => app::run_link(args.get(1).map_or("", String::as_str)),
        // from the right click menu: gyre --do "to png" file, once for each file
        Some("--do") => app::run_do(args.get(1).map_or("", String::as_str), args.iter().skip(2).map(std::path::PathBuf::from).collect()),
        Some("--go") => app::run_go(args.get(1).map_or("", String::as_str)),
        Some("--open") => app::run(args[1..].iter().map(std::path::PathBuf::from).collect(), true),
        Some("--again") => {
            // started by a Gyre that is closing: wait until it is gone
            std::thread::sleep(std::time::Duration::from_millis(1200));
            if setup::fleeting() { app::run_alone(app::Alone::Setup) } else { app::run(vec![], true) }
        }
        a => app::run(vec![], a == Some("--quiet") || a.is_none() && package::with_windows()),
    };
    if let Err(e) = r {
        eprintln!("{e:#}");
        // a person started this, and there is no other window that could say it
        let alone = matches!(args.first().map(String::as_str), None | Some("--uninstall" | "--after-msi" | "--open" | "--do" | "--go" | "--again" | "--link"));
        if alone && !cfg!(debug_assertions) && !args.iter().any(|a| a == "/S") {
            shell::say(&jobs::plain(&e));
        }
        std::process::exit(1);
    }
}
