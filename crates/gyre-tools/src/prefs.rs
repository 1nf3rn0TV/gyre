//! What can be tuned, in one table. The settings page and the setup are drawn from it, and every tool reads it.

use crate::recipe::{number, Step};
use std::collections::BTreeMap;
use std::sync::{OnceLock, RwLock};

pub enum How {
    /// Value and what is shown.
    Pick(&'static [(&'static str, &'static str)]),
    Slide { min: f32, max: f32, step: f32, unit: &'static str },
    Switch,
    /// A folder on this PC.
    Folder,
    /// A line to write, with what stands in it while it is empty.
    Text(&'static str),
    /// A key or several together. True when it has to work in every app.
    Key(bool),
}

pub struct Opt {
    pub key: &'static str,
    pub name: &'static str,
    pub says: &'static str,
    pub how: How,
    pub usual: &'static str,
}

pub const fn pick(key: &'static str, name: &'static str, says: &'static str, usual: &'static str, of: &'static [(&'static str, &'static str)]) -> Opt {
    Opt { key, name, says, how: How::Pick(of), usual }
}
pub const fn slide(key: &'static str, name: &'static str, says: &'static str, usual: &'static str, min: f32, max: f32, step: f32, unit: &'static str) -> Opt {
    Opt { key, name, says, how: How::Slide { min, max, step, unit }, usual }
}
pub const fn switch(key: &'static str, name: &'static str, says: &'static str, usual: &'static str) -> Opt {
    Opt { key, name, says, how: How::Switch, usual }
}

/// `cuda` is only shown on a PC with an NVIDIA card.
const DEVICE: &[(&str, &str)] = &[("auto", "Automatic"), ("cuda", "CUDA"), ("0", "First card"), ("1", "Second card"), ("cpu", "Processor")];

pub static UPSCALE: &[Opt] = &[
    slide("upscale.scale", "Size", "How much larger a picture gets when you do not say", "2", 2.0, 8.0, 1.0, "x"),
    pick("upscale.save", "Save as", "The format of the result", "same", &[("same", "Same as before"), ("png", "PNG"), ("jpg", "JPG"), ("webp", "WebP")]),
    pick("upscale.tile", "Tile size", "Smaller tiles need less graphics memory", "0", &[("0", "Automatic"), ("64", "64"), ("128", "128"), ("256", "256"), ("512", "512")]),
    pick("upscale.device", "Runs on", "Which part of this PC does the work", "auto", DEVICE),
    switch("upscale.twice", "Two passes", "Goes over the picture twice for very small ones", "no"),
    switch("upscale.best", "Extra care", "Looks at the picture eight ways. Takes eight times as long", "no"),
    Opt { key: "upscale.folder", name: "Your own models", says: "A folder with .param and .bin models. The ones of Upscayl work", how: How::Folder, usual: "" },
];
pub static CUTOUT: &[Opt] = &[
    slide("cutout.edge", "Soft edge", "Blurs the border a little", "0", 0.0, 12.0, 0.5, "px"),
    slide("cutout.grow", "Grow or shrink", "Moves the border out, or in to remove a rim", "0", -8.0, 8.0, 0.5, "px"),
    switch("cutout.clean", "Clean the rim", "Takes the colour of the old background out of hair and edges", "yes"),
    switch("cutout.trim", "Cut to the subject", "Removes the empty room around it", "no"),
    pick("cutout.save", "Save as", "Both keep the clear parts", "png", &[("png", "PNG"), ("webp", "WebP")]),
    pick("cutout.device", "Runs on", "Which part of this PC does the work", "auto", &[("auto", "Automatic"), ("cuda", "CUDA"), ("cpu", "Processor")]),
];
pub static SMOOTH: &[Opt] = &[
    pick("smooth.gif", "GIF speed", "Frames per second of a smooth GIF", "50", &[("25", "25"), ("33", "33"), ("50", "50")]),
    pick("smooth.video", "Video speed", "Frames per second of a smooth video", "60", &[("48", "48"), ("50", "50"), ("60", "60"), ("120", "120")]),
    switch("smooth.cuts", "Keep cuts sharp", "Never blends two scenes together", "yes"),
    switch("smooth.loop", "Smooth the loop", "Draws frames between the end of a GIF and its start", "yes"),
    switch("smooth.best", "Extra care", "Better frames, much slower", "no"),
    pick("smooth.device", "Runs on", "Which part of this PC does the work", "auto", DEVICE),
];
pub static SPEECH: &[Opt] = &[
    pick("speech.language", "Language", "Automatic listens to the first seconds", "auto", &[
        ("auto", "Automatic"), ("en", "English"), ("fr", "French"), ("es", "Spanish"), ("de", "German"), ("it", "Italian"), ("pt", "Portuguese"), ("nl", "Dutch"), ("pl", "Polish"),
        ("ar", "Arabic"), ("tr", "Turkish"), ("ru", "Russian"), ("uk", "Ukrainian"), ("hi", "Hindi"), ("zh", "Chinese"), ("ja", "Japanese"), ("ko", "Korean"),
    ]),
    switch("speech.english", "Translate to English", "Writes English whatever is spoken", "no"),
    pick("speech.device", "Runs on", "Which part of this PC does the work", "auto", &[("auto", "Automatic"), ("cuda", "CUDA"), ("cpu", "Processor")]),
    slide("speech.line", "Line length", "Characters in one line of subtitles", "42", 20.0, 90.0, 1.0, ""),
];
pub static TRANSLATE: &[Opt] = &[
    pick("ai.to", "Into", "What Translate makes of a file when no language is picked", "auto", &[
        ("auto", "Language of Windows"), ("en", "English"), ("fr", "French"), ("es", "Spanish"), ("de", "German"), ("it", "Italian"), ("pt", "Portuguese"), ("nl", "Dutch"), ("pl", "Polish"), ("cs", "Czech"),
        ("sv", "Swedish"), ("da", "Danish"), ("nb", "Norwegian"), ("fi", "Finnish"), ("el", "Greek"), ("hu", "Hungarian"), ("ro", "Romanian"), ("uk", "Ukrainian"), ("ru", "Russian"), ("tr", "Turkish"),
        ("ar", "Arabic"), ("he", "Hebrew"), ("fa", "Persian"), ("hi", "Hindi"), ("bn", "Bengali"), ("ur", "Urdu"), ("zh", "Chinese"), ("zh-Hant", "Traditional Chinese"), ("ja", "Japanese"), ("ko", "Korean"),
        ("vi", "Vietnamese"), ("th", "Thai"), ("id", "Indonesian"),
    ]),
    pick("ai.device", "Runs on", "A graphics card is many times faster", "auto", &[("auto", "Automatic"), ("cpu", "Processor")]),
    pick("ai.by", "Done by", "Automatic takes this module when it is there, else Ollama or LM Studio", "auto", &[("auto", "Automatic"), ("module", "This module"), ("other", "Another AI")]),
    Opt { key: "ai.server", name: "Address of the other AI", says: "Only one on this PC or in your own network", how: How::Text("found by itself"), usual: "" },
    Opt { key: "ai.model", name: "Its model", says: "Empty takes one that fits", how: How::Text("such as qwen3:4b"), usual: "" },
];
pub static VIDEO: &[Opt] = &[
    pick("video.quality", "Video quality", "Better looks need larger files", "good", &[("small", "Small"), ("good", "Good"), ("best", "Best")]),
    pick("video.encoder", "Films are made by", "A graphics card is faster (NVENC, AMF or Quick Sync), the processor makes smaller files", "cpu", &[("cpu", "Processor"), ("gpu", "Graphics card")]),
    switch("video.read", "Read films on the card", "Helps when the processor is weak, slows a strong one down", "no"),
    pick("gif.width", "GIF size", "Longest side of a GIF made from a video", "560", &[("360", "360"), ("480", "480"), ("560", "560"), ("800", "800"), ("1200", "1200"), ("0", "Same as the video")]),
    pick("gif.fps", "GIF frames", "Frames per second of a GIF made from a video", "20", &[("10", "10"), ("15", "15"), ("20", "20"), ("25", "25"), ("33", "33"), ("50", "50")]),
];
pub static LINKS: &[Opt] = &[pick("link.sharp", "Sharpness of floating films", "The most a film may have when it plays from a link. Less is easier on a slow connection", "1080", &[("1080", "1080p"), ("720", "720p"), ("480", "480p"), ("360", "360p")])];
/// How downloads are made.
pub static LOADS: &[Opt] = &[
    Opt { key: "load.folder", name: "Folder", says: "Empty means your Downloads", how: How::Folder, usual: "" },
    pick("load.name", "Name", "How the files are called", "title", &[("title", "Title"), ("by", "Channel and title"), ("date", "Date and title"), ("id", "Title and ID"), ("own", "Own pattern")]),
    Opt { key: "load.pattern", name: "Own pattern", says: "With the words of yt-dlp, such as %(title)s", how: How::Text("%(uploader)s - %(title)s"), usual: "" },
    pick("load.codec", "Films should", "H.264 plays on everything and goes up to 1080p. Sharper films only come in newer formats", "fit", &[("fit", "Play everywhere"), ("best", "Look best"), ("small", "Be small")]),
    switch("load.cover", "Cover", "The picture of the film goes into the file", "yes"),
    switch("load.details", "Details", "Title, channel, date and chapters go into the file", "yes"),
    pick("load.subs", "Subtitles", "When the film has them", "no", &[("no", "None"), ("in", "In the film"), ("by", "Next to it")]),
    Opt { key: "load.lang", name: "Languages", says: "Two letters each, such as en, fr. Write all for every one", how: How::Text("en"), usual: "en" },
    switch("load.auto", "Also subtitles made by a computer", "They have mistakes, but most films have them", "no"),
    pick("load.ads", "Ads inside the film", "Viewers mark them on SponsorBlock, for YouTube only", "no", &[("no", "Keep"), ("mark", "Mark as chapters"), ("cut", "Cut out")]),
    switch("load.split", "One file for each chapter", "Next to the whole film", "no"),
    pick("load.cookies", "Signed in as", "For films that only you may see. Chrome and Edge do not let other programs read their sign-in", "no", &[("no", "Nobody"), ("firefox", "Me in Firefox"), ("file", "A cookies file")]),
    Opt { key: "load.cookiefile", name: "Cookies file", says: "The whole path of a cookies.txt", how: How::Text("C:\\Users\\me\\cookies.txt"), usual: "" },
    slide("load.many", "Downloads at the same time", "", "3", 1.0, 8.0, 1.0, ""),
    slide("load.pieces", "Pieces at the same time", "More can be faster, until a site gets angry", "4", 1.0, 16.0, 1.0, ""),
    slide("load.limit", "Speed limit", "0 is as fast as it goes", "0", 0.0, 100.0, 1.0, "MB/s"),
    Opt { key: "load.extra", name: "More for yt-dlp", says: "Any of its options, as you would type them", how: How::Text("--geo-bypass"), usual: "" },
];
/// What the page for downloads remembers.
static LOADED: &[Opt] = &[pick("load.kind", "", "", "film", &[]), pick("load.most", "", "", "0", &[]), pick("load.film", "", "", "mp4", &[]), pick("load.song", "", "", "mp3", &[]), pick("load.bits", "", "", "best", &[])];
/// What the window for the phone remembers.
static LENT: &[Opt] = &[
    pick("lend.way", "", "", "wifi", &[("wifi", ""), ("pc", ""), ("host", ""), ("cloud", "")]), pick("lend.host", "", "", "auto", &[("auto", "")]), pick("lend.keep", "", "", "1440", &[]),
    Opt { key: "lend.cloud", name: "", says: "", how: How::Text(""), usual: "" }, pick("lend.days", "", "", "7", &[]),
];
/// How this PC talks to the other devices of a person.
pub static DEVICES: &[Opt] = &[
    pick("dev.reach", "Find my devices", "Near means only in the same network, and nothing goes to any server", "far", &[("far", "Everywhere"), ("near", "Near"), ("off", "Off")]),
    Opt { key: "dev.folder", name: "Folder", says: "What comes in goes here. Empty means your Downloads", how: How::Folder, usual: "" },
    switch("dev.ask", "Ask for my own devices too", "Friends always have to wait for your yes", "no"),
    Opt { key: "dev.relay", name: "Your own relay", says: "Only for networks that let no direct way through. Empty means the public ones of iroh, which are slow", how: How::Text("https://relay.example.org"), usual: "" },
];
pub static PICTURES: &[Opt] = &[
    slide("jpg.quality", "JPG quality", "88 looks the same as the original to most eyes", "88", 40.0, 100.0, 1.0, ""),
    slide("webp.quality", "WebP quality", "", "82", 40.0, 100.0, 1.0, ""),
    slide("avif.quality", "AVIF quality", "", "70", 30.0, 100.0, 1.0, ""),
    switch("picture.info", "Keep photo info", "Date, camera and place stay in the new file", "yes"),
    pick("pdf.page", "PDF pages from pictures", "", "fit", &[("fit", "Size of the picture"), ("a4", "A4"), ("letter", "Letter")]),
    slide("pdf.dpi", "Pictures from PDF", "Dots per inch", "200", 72.0, 600.0, 1.0, "dpi"),
];

pub static TABLES: &[Opt] = &[
    switch("table.numbers", "Numbers in tables", "A cell such as 3.50 becomes a number to count with. Off keeps every letter as it is", "yes"),
    pick("table.page", "Tables on paper", "", "auto", &[("auto", "By their width"), ("up", "Upright"), ("side", "Sideways")]),
    switch("table.fit", "All columns on one page", "Off keeps the size of the letters, and wide tables go on to a next page", "yes"),
];

/// Every group, with its title.
pub static ALL: &[(&str, &[Opt])] = &[("Pictures", PICTURES), ("Tables", TABLES), ("Video and sound", VIDEO), ("Smooth motion", SMOOTH), ("Upscale", UPSCALE), ("Background", CUTOUT), ("Speech to text", SPEECH), ("Translation", TRANSLATE), ("Films from links", LINKS), ("Downloads", LOADS), ("Devices", DEVICES), ("", LOADED), ("", LENT)];

type Group = (&'static str, &'static [Opt]);
static MORE: OnceLock<&'static [Group]> = OnceLock::new();

/// The app has settings of its own, kept in the same place.
pub fn also(groups: &'static [Group]) {
    let _ = MORE.set(groups);
}

/// Every group there is, with those of the app.
pub fn groups() -> impl Iterator<Item = &'static Group> {
    ALL.iter().chain(MORE.get().copied().unwrap_or_default())
}

static SET: RwLock<BTreeMap<String, String>> = RwLock::new(BTreeMap::new());

/// Take over what the user chose.
pub fn load(map: BTreeMap<String, String>) {
    if let Ok(mut s) = SET.write() {
        *s = map;
    }
}
pub fn set(key: &str, value: &str) {
    if let Ok(mut s) = SET.write() {
        if opt(key).is_some_and(|o| o.usual == value) { s.remove(key) } else { s.insert(key.into(), value.into()) };
    }
}
/// Only what differs from the usual.
pub fn saved() -> BTreeMap<String, String> {
    SET.read().map(|s| s.clone()).unwrap_or_default()
}
pub fn opt(key: &str) -> Option<&'static Opt> {
    groups().flat_map(|g| g.1).find(|o| o.key == key)
}
pub fn get(key: &str) -> String {
    let now = chosen(key);
    if !crate::policy::any() { return now; }
    crate::policy::fixed(key, &now).unwrap_or(now)
}
/// What the person chose, whatever the company says.
fn chosen(key: &str) -> String {
    SET.read().ok().and_then(|s| s.get(key).cloned()).unwrap_or_else(|| opt(key).map_or(String::new(), |o| o.usual.into()))
}
pub fn num(key: &str) -> f64 {
    number(&get(key)).or_else(|| number(opt(key)?.usual)).unwrap_or(0.0)
}
pub fn on(key: &str) -> bool {
    get(key) == "yes"
}

/// A step may say it itself, as in `upscale 4x model=fast`.
pub fn of(st: &Step, group: &str, name: &str) -> String {
    let say = format!("{name}=");
    st.args.iter().find_map(|a| a.strip_prefix(&say)).map(String::from).unwrap_or_else(|| get(&format!("{group}.{name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_is_one_of_the_choices() {
        let mut seen = std::collections::HashSet::new();
        for o in ALL.iter().flat_map(|g| g.1) {
            assert!(seen.insert(o.key), "{}", o.key);
            match o.how {
                How::Pick(l) => assert!(l.is_empty() || l.iter().any(|c| c.0 == o.usual), "{}", o.key),
                How::Slide { min, max, .. } => assert!((min..=max).contains(&(number(o.usual).unwrap() as f32)), "{}", o.key),
                How::Switch => assert!(matches!(o.usual, "yes" | "no"), "{}", o.key),
                How::Folder => assert_eq!(o.usual, ""),
                How::Text(_) | How::Key(_) => {}
            }
        }
    }

    #[test]
    fn a_step_wins_over_the_settings() {
        let s = &crate::recipe::Recipe::parse("upscale 4x model=fast tile=64").unwrap().0[0];
        assert_eq!((of(s, "upscale", "model").as_str(), of(s, "upscale", "tile").as_str(), of(s, "upscale", "device").as_str()), ("fast", "64", "auto"));
    }
}
