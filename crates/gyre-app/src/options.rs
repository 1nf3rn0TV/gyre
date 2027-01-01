//! The app's own settings. They sit in the same table as those of the tools, so every page is drawn the same way.

use crate::keys;
use gyre_tools::prefs::{self, pick, slide, switch, How, Opt};

const fn key(key: &'static str, name: &'static str, says: &'static str, usual: &'static str) -> Opt {
    Opt { key, name, says, how: How::Key(false), usual }
}
const WHEELS: &[(&str, &str)] = &[("no", "Off"), ("yes", "Convert"), ("tools", "Tools"), ("actions", "Actions"), ("mine", "Your own")];

pub static GENERAL: &[Opt] = &[
    pick("app.language", "Language", "", "auto", &[("auto", "Like Windows"), ("en", "English"), ("fr", "Français")]),
    pick("app.updates", "Updates", "Gyre asks GitHub for the newest version. Nothing about you is sent", "auto", &[("auto", "Automatic"), ("ask", "Tell me first"), ("off", "Off")]),
    pick("app.menu", "What a right click shows", "Every slice in submenus, or only one entry that opens the wheel", "full", &[("full", "Convert, Tools and Actions"), ("short", "Only the wheel")]),
    switch("app.news", "Messages from the maker", "A small card now and then, with news about Gyre", "yes"),
    switch("app.sounds", "Sounds", "A tick on every slice, and a tone when work is done", "no"),
    pick("app.sound", "Which sounds", "You hear each one when you choose it", "soft", &[("soft", "Soft"), ("wood", "Wood"), ("glass", "Glass"), ("bubble", "Bubble"), ("click", "Click")]),
    slide("app.loud", "How loud", "", "60", 10.0, 100.0, 5.0, "%"),
    Opt { key: "mod.folder", name: "Modules from a folder", says: "For PCs without the internet. Another PC fills the folder with: gyre modules save", how: How::Folder, usual: "" },
];
pub static OPENING: &[Opt] = &[
    key("key.convert", "Convert wheel", "Pressed while you hold a file. Any key, several together, or a side button of the mouse", "shift"),
    key("key.tools", "Tools wheel", "", "ctrl"),
    key("key.actions", "Actions wheel", "", "alt"),
    key("key.mine", "Your own wheel", "Once you have made a slice of your own", "none"),
    Opt { key: "key.clipboard", name: "Clipboard wheel", says: "Use what you copied even when files are selected in Explorer", how: How::Key(true), usual: "none" },
    Opt { key: "key.hotkey", name: "Without dragging", says: "Opens the wheel for the files picked in Explorer, or for what you copied", how: How::Key(true), usual: "ctrl+alt+space" },
    pick("wheel.shake", "Shake to open", "Shake a file you are dragging and this wheel opens, no key needed", "no", WHEELS),
    switch("wheel.scroll", "Scroll to open", "Turn the mouse wheel while you hold a file", "no"),
    switch("wheel.pills", "Names under the wheel", "Move a file over a name to change to that wheel", "yes"),
    pick("wheel.opening", "How it opens", "", "own", &[("own", "As the skin does"), ("grow", "Grow"), ("rise", "Rise"), ("spin", "Spin in"), ("fade", "Fade")]),
    slide("wheel.speed", "How fast it opens", "", "100", 50.0, 200.0, 10.0, "%"),
];
pub static SAVING: &[Opt] = &[
    pick("save.where", "Save results", "", "beside", &[("beside", "Next to the file"), ("folder", "In one folder"), ("ask", "Ask every time"), ("replace", "Replace the file")]),
    Opt { key: "save.folder", name: "That folder", says: "Used when results go in one folder", how: How::Folder, usual: "" },
    Opt { key: "save.name", name: "Names of results", says: "{name} is the name of the file and {word} says what was done. {date} and {time} work too", how: How::Text("{name} {word}"), usual: "" },
    switch("save.copy", "Copy the result too", "So you can paste it right away", "no"),
    switch("save.show", "Show it in its folder", "Opens the folder when work is done", "no"),
    Opt { key: "save.found", name: "Things from the web", says: "Pictures and links dragged from a browser are saved here first. Empty means Downloads", how: How::Folder, usual: "" },
    slide("save.jobs", "At the same time", "How many films or sounds are worked on together", "1", 1.0, 4.0, 1.0, ""),
];

pub static NOTES: &[Opt] = &[
    switch("note.back", "Bring them back", "Notes that were open come back when Gyre starts", "yes"),
    slide("note.size", "Size of the letters", "", "15", 11.0, 30.0, 1.0, ""),
    Opt { key: "note.folder", name: "Folder", says: "Each note is a Markdown file. Empty means Gyre notes in your documents", how: How::Folder, usual: "" },
];
pub static FLOATS: &[Opt] = &[
    switch("float.back", "Bring them back", "Windows that were open come back when Gyre starts. Films wait where they were", "yes"),
    switch("float.bar", "Show in the taskbar", "New windows get a button there", "no"),
    slide("float.loud", "Sound", "How loud a film starts", "80", 0.0, 100.0, 5.0, "%"),
];
pub static AGENTS: &[Opt] = &[
    switch("mcp.on", "AI agents may use Gyre", "Only the AI apps that you added. Off stops all of them at once", "yes"),
    pick("mcp.may", "What they may do with files", "Only new ones: your own files stay as they are", "new", &[("new", "Only make new ones"), ("all", "Change and replace too")]),
];
/// How the next note looks. The notes change these themselves.
static NOTE: &[Opt] = &[pick("note.paper", "", "", "yellow", &[]), switch("note.top", "", "", "yes")];

pub static ALL: &[(&str, &[Opt])] = &[("Sticky notes", NOTES), ("Floating windows", FLOATS), ("AI agents", AGENTS), ("", NOTE), ("General", GENERAL), ("Opening the wheel", OPENING), ("Saving", SAVING)];

pub fn start() {
    prefs::also(ALL);
}

/// Settings that mean nothing until another one is turned on.
pub fn shown(key: &str) -> bool {
    match key {
        "save.folder" => prefs::get("save.where") == "folder",
        "app.menu" => !crate::package::is() && crate::shell::in_menu(),
        // the Store brings new versions
        "app.updates" => !crate::package::is(),
        "load.pattern" => prefs::get("load.name") == "own",
        "load.lang" | "load.auto" => prefs::get("load.subs") != "no",
        "load.cookiefile" => prefs::get("load.cookies") == "file",
        "app.sound" | "app.loud" => prefs::on("app.sounds"),
        _ => true,
    }
}

/// Two wheels can not open with the same key: the one that had it before gives it up.
pub fn one_each(key: &str, value: &str) {
    if value == "none" || !key.starts_with("key.") { return; }
    for o in OPENING.iter().filter(|o| matches!(o.how, How::Key(_)) && o.key != key) {
        if prefs::get(o.key) == value { prefs::set(o.key, "none"); }
    }
}

/// Another app has the shortcut for the wheel already.
pub static CLIP_TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Call after settings were read or changed.
pub fn apply() {
    crate::words::choose(&prefs::get("app.language"));
    let k = |n: &str| keys::read(&prefs::get(n));
    let shake = WHEELS.iter().position(|w| w.0 == prefs::get("wheel.shake")).unwrap_or(0);
    crate::hook::keys([k("key.convert"), k("key.tools"), k("key.actions"), k("key.mine")], shake as u16, prefs::on("wheel.scroll"));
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
