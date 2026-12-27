//! The app's own settings. They sit in the same table as those of the tools, so every page is drawn the same way.

use gyre_tools::prefs::{self, pick, slide, switch, How, Opt};

const KEYS: &[(&str, &str)] = &[("shift", "Shift"), ("ctrl", "Ctrl"), ("alt", "Alt"), ("space", "Space"), ("tab", "Tab"), ("q", "Q"), ("w", "W"), ("e", "E"), ("none", "None")];

pub static GENERAL: &[Opt] = &[
    pick("app.language", "Language", "", "auto", &[("auto", "Like Windows"), ("en", "English"), ("fr", "Français")]),
    pick("app.updates", "Updates", "Gyre asks GitHub for the newest version. Nothing about you is sent", "auto", &[("auto", "Automatic"), ("ask", "Tell me first"), ("off", "Off")]),
    switch("app.news", "Messages from the maker", "A small card now and then, with news about Gyre", "yes"),
    switch("app.sounds", "Sounds", "A soft tick on every slice, and a tone when work is done", "no"),
];
pub static OPENING: &[Opt] = &[
    pick("key.convert", "Convert wheel", "Pressed while you hold a file", "shift", KEYS),
    pick("key.tools", "Tools wheel", "", "ctrl", KEYS),
    pick("key.actions", "Actions wheel", "", "alt", KEYS),
    pick("key.mine", "Your own wheel", "Once you have made a slice of your own", "none", KEYS),
    switch("wheel.shake", "Shake to open", "Shake a file you are dragging and the wheel opens, no key needed", "no"),
    switch("wheel.hotkey", "Ctrl + Alt + Space", "Opens the wheel for the files picked in Explorer, or for what you copied", "yes"),
];
pub static SAVING: &[Opt] = &[
    pick("save.where", "Save results", "", "beside", &[("beside", "Next to the file"), ("folder", "In one folder"), ("ask", "Ask every time"), ("replace", "Replace the file")]),
    Opt { key: "save.folder", name: "That folder", says: "Used when results go in one folder", how: How::Folder, usual: "" },
    switch("save.copy", "Copy the result too", "So you can paste it right away", "no"),
    switch("save.show", "Show it in its folder", "Opens the folder when work is done", "no"),
    Opt { key: "save.found", name: "Things from the web", says: "Pictures and links dragged from a browser are saved here first. Empty means Downloads", how: How::Folder, usual: "" },
    slide("save.jobs", "At the same time", "How many films or sounds are worked on together", "1", 1.0, 4.0, 1.0, ""),
];

pub static ALL: &[(&str, &[Opt])] = &[("General", GENERAL), ("Opening the wheel", OPENING), ("Saving", SAVING)];

pub fn start() {
    prefs::also(ALL);
}

/// Call after settings were read or changed.
pub fn apply() {
    crate::words::choose(&prefs::get("app.language"));
    let k = |n: &str| match prefs::get(n).as_str() {
        "shift" => 0x10,
        "ctrl" => 0x11,
        "alt" => 0x12,
        "space" => 0x20,
        "tab" => 0x09,
        "q" => 0x51,
        "w" => 0x57,
        "e" => 0x45,
        _ => 0,
    };
    crate::hook::keys([k("key.convert"), k("key.tools"), k("key.actions"), k("key.mine")], prefs::on("wheel.shake"));
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_setting_has_a_key_of_its_own() {
        let mut seen = std::collections::HashSet::new();
        for o in super::ALL.iter().chain(gyre_tools::prefs::ALL).flat_map(|g| g.1) {
            assert!(seen.insert(o.key), "{}", o.key);
        }
    }
}
