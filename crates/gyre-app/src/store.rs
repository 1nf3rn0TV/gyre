//! What Gyre remembers: which skin is on, what was changed in it, and skins people added.

use anyhow::{Context, Result};
use gyre_skin::Skin;
use crate::watch::Then;
use gyre_tools::{menu, prefs};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

fn beside_exe() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    dir.join("portable.txt").exists().then(|| dir.join("data"))
}

/// Everything in one folder, when there is one for that: for tests, beside a portable Gyre, or in the package of the Store.
fn own() -> Option<PathBuf> {
    std::env::var_os("GYRE_HOME").map(PathBuf::from).or_else(beside_exe).or_else(crate::package::data)
}

fn known(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Gyre")
}

/// Settings and added skins. A file called `portable.txt` beside the exe keeps them beside it too.
pub fn home() -> PathBuf {
    own().unwrap_or_else(|| known("APPDATA"))
}

pub fn cache_dir() -> PathBuf {
    own().unwrap_or_else(|| known("LOCALAPPDATA")).join("shaders")
}

/// Free programs and models that tools use. They are big, so they stay on this PC.
pub fn modules_dir() -> PathBuf {
    own().unwrap_or_else(|| known("LOCALAPPDATA")).join("modules")
}

/// The list and the pictures of the workshop, so they are there at once next time.
pub fn workshop_dir() -> PathBuf {
    own().unwrap_or_else(|| known("LOCALAPPDATA")).join("workshop")
}

/// Small pictures of downloads.
pub fn thumbs_dir() -> PathBuf {
    own().unwrap_or_else(|| known("LOCALAPPDATA")).join("thumbs")
}

/// Drawings of the editor, until the work with them is done.
pub fn edits_dir() -> PathBuf {
    std::env::temp_dir().join("Gyre edits")
}

/// Results that were only copied. The clipboard points at them.
pub fn copies_dir() -> PathBuf {
    std::env::temp_dir().join("Gyre copies")
}

pub fn skins_dir() -> PathBuf {
    home().join("skins")
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Settings {
    pub skin: String,
    pub paused: bool,
    /// Per skin: what this person changed.
    pub changes: Table,
    pub hidden_skins: std::collections::BTreeSet<String>,
    /// The version whose news were read.
    pub seen: String,
}

impl Settings {
    pub fn load() -> Settings {
        Settings::read(&std::fs::read_to_string(home().join("settings.toml")).unwrap_or_default())
    }

    /// Settings as text, from the file or from someone's export. The tools and the wheels learn theirs at once.
    pub fn read(text: &str) -> Settings {
        let t: Table = text.parse().unwrap_or_default();
        let list = |v: Option<&Value>| -> Vec<String> { v.and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default() };
        prefs::load(t.get("options").and_then(Value::as_table).map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect::<BTreeMap<_, _>>()).unwrap_or_default());
        let w = t.get("wheel").and_then(Value::as_table);
        menu::change(menu::Changes {
            order: w.and_then(|w| w.get("order")?.as_table()).map(|o| o.iter().map(|(k, v)| (k.clone(), list(Some(v)))).collect()).unwrap_or_default(),
            hidden: list(w.and_then(|w| w.get("hidden"))).into_iter().collect(),
            own: w.and_then(|w| w.get("own")?.as_array()).into_iter().flatten().filter_map(|o| {
                let get = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
                Some(menu::Own { label: get("label"), recipe: get("recipe"), kinds: get("kinds") }).filter(|o| menu::check(&o.recipe).is_ok())
            }).collect(),
        });
        crate::watch::set(t.get("watch").and_then(Value::as_array).into_iter().flatten().filter_map(|o| {
            let get = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
            Some(crate::watch::Rule { folder: PathBuf::from(get("folder")), name: get("name"), recipe: get("recipe"), kinds: get("kinds"), on: o.get("on").and_then(Value::as_bool).unwrap_or(true), then: Then::read(&get("then")), deep: o.get("deep").and_then(Value::as_bool).unwrap_or(false), only: get("only"), out: PathBuf::from(get("out")), called: get("called") }).filter(|r| r.folder.is_absolute() && crate::watch::steps(&r.recipe).is_ok())
        }).collect());
        Settings {
            skin: t.get("skin").and_then(Value::as_str).unwrap_or("spiral-glass").to_string(),
            paused: t.get("paused").and_then(Value::as_bool).unwrap_or(false),
            seen: t.get("seen").and_then(Value::as_str).unwrap_or_default().to_string(),
            hidden_skins: list(t.get("hidden_skins")).into_iter().filter(|id| id != "spiral-glass").collect(),
            changes: t.get("changes").and_then(Value::as_table).cloned().unwrap_or_default(),
        }
    }

    pub fn save(&self) -> Result<()> {
        write(&home().join("settings.toml"), &self.to_text())
    }

    pub fn to_text(&self) -> String {
        let mut t = Table::new();
        t.insert("skin".into(), Value::String(self.skin.clone()));
        t.insert("paused".into(), Value::Boolean(self.paused));
        t.insert("changes".into(), Value::Table(self.changes.clone()));
        t.insert("hidden_skins".into(), Value::Array(self.hidden_skins.iter().cloned().map(Value::String).collect()));
        t.insert("seen".into(), Value::String(self.seen.clone()));
        t.insert("options".into(), Value::Table(prefs::saved().into_iter().map(|(k, v)| (k, Value::String(v))).collect()));
        let c = menu::changes();
        let words = |v: Vec<String>| Value::Array(v.into_iter().map(Value::String).collect());
        let mut hidden: Vec<String> = c.hidden.into_iter().collect();
        hidden.sort();
        let mut w = Table::new();
        w.insert("order".into(), Value::Table(c.order.into_iter().map(|(k, v)| (k, words(v))).collect()));
        w.insert("hidden".into(), words(hidden));
        w.insert("own".into(), Value::Array(c.own.into_iter().map(|o| {
            Value::Table([("label", o.label), ("recipe", o.recipe), ("kinds", o.kinds)].into_iter().map(|(k, v)| (k.to_string(), Value::String(v))).collect())
        }).collect()));
        t.insert("wheel".into(), Value::Table(w));
        t.insert("watch".into(), Value::Array(crate::watch::rules().into_iter().map(|r| {
            let mut o: Table = [("folder", r.folder.display().to_string()), ("name", r.name), ("recipe", r.recipe), ("kinds", r.kinds), ("then", r.then.id().into()), ("only", r.only), ("out", r.out.display().to_string()), ("called", r.called)].into_iter().filter(|(k, v)| !v.is_empty() || matches!(*k, "folder" | "name" | "recipe" | "kinds")).map(|(k, v)| (k.to_string(), Value::String(v))).collect();
            o.insert("on".into(), Value::Boolean(r.on));
            o.insert("deep".into(), Value::Boolean(r.deep));
            Value::Table(o)
        }).collect()));
        t.to_string()
    }

    pub fn shows(&self, entry: &Entry) -> bool {
        !entry.built_in || !self.hidden_skins.contains(&entry.skin.id)
    }

    pub fn remember(&mut self, skin: &Skin) {
        let c = skin.changes();
        if c.is_empty() {
            self.changes.remove(&skin.id);
        } else {
            self.changes.insert(skin.id.clone(), Value::Table(c));
        }
    }

    /// Put this person's changes back on a skin.
    pub fn dress(&self, skin: &mut Skin) {
        if let Some(c) = self.changes.get(&skin.id).and_then(Value::as_table) {
            skin.apply(c);
        }
    }
}

/// Everything a person set up, with the skins they added, in one file.
pub fn export(to: &Path) -> Result<()> {
    let text = std::fs::read_to_string(home().join("settings.toml"))?;
    let mut z = zip::ZipWriter::new(std::fs::File::create(to)?);
    let how = zip::write::SimpleFileOptions::default();
    let mut put = |name: String, text: &str| -> Result<()> {
        z.start_file(name, how)?;
        Ok(std::io::Write::write_all(&mut z, text.as_bytes())?)
    };
    put("settings.toml".into(), &text)?;
    for e in all_skins().iter().filter(|e| !e.built_in) {
        put(format!("skins/{}/skin.toml", e.skin.id), &e.skin.settings)?;
        put(format!("skins/{}/wheel.glsl", e.skin.id), &e.skin.glsl)?;
    }
    z.finish()?;
    Ok(())
}

/// Take over what `export` wrote. Programs such a file wants to run by itself are left out: it may come from anyone.
/// Gives how many skins came with it.
pub fn import(from: &Path) -> Result<usize> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(from)?)?;
    let mut read = |name: &str| -> Result<String> {
        let mut t = String::new();
        std::io::Read::read_to_string(&mut std::io::Read::take(z.by_name(name)?, 4 << 20), &mut t)?;
        Ok(t)
    };
    let mut t: Table = read("settings.toml").context("there are no settings in it")?.parse()?;
    let runs = |v: &Value| v.get("recipe").and_then(Value::as_str).is_some_and(|r| gyre_tools::recipe::Recipe::parse(r).map_or(true, |r| r.0.iter().any(|s| s.verb == "run")));
    if let Some(own) = t.get_mut("wheel").and_then(|w| w.get_mut("own")).and_then(Value::as_array_mut) {
        own.retain(|v| !runs(v));
    }
    if let Some(w) = t.get_mut("watch").and_then(Value::as_array_mut) {
        w.retain(|v| !runs(v));
    }
    let names: Vec<String> = z.file_names().flatten().map(|n| n.into_owned()).collect();
    let mut n = 0;
    for id in names.iter().filter_map(|n| n.strip_prefix("skins/")?.strip_suffix("/skin.toml")).filter(|i| gyre_skin::slug(i) == **i) {
        let mut read = |f: &str| -> Result<String> {
            let mut t = String::new();
            std::io::Read::read_to_string(&mut std::io::Read::take(z.by_name(&format!("skins/{id}/{f}"))?, 1 << 20), &mut t)?;
            Ok(t)
        };
        let Ok(s) = Skin::parse(id, &read("skin.toml")?, &read("wheel.glsl")?) else { continue };
        let dir = skins_dir().join(id);
        write(&dir.join("skin.toml"), &s.settings)?;
        write(&dir.join("wheel.glsl"), &s.glsl)?;
        n += 1;
    }
    write(&home().join("settings.toml"), &t.to_string())?;
    Ok(n)
}

/// Write to a second file first, so a crash half way never leaves a broken one.
pub fn write(path: &Path, text: &str) -> Result<()> {
    let dir = path.parent().context("no folder")?;
    std::fs::create_dir_all(dir).with_context(|| format!("could not make {}", dir.display()))?;
    let tmp = path.with_extension("new");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub struct Entry {
    pub skin: Skin,
    pub built_in: bool,
}

/// Skins that ship with Gyre, then the ones this person added, by name. Broken ones are left out here;
/// opening one from its folder tells why. One this person added stays when a newer Gyre brings one of the same name.
pub fn all_skins() -> Vec<Entry> {
    let mut mine: Vec<Skin> = std::fs::read_dir(skins_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|d| read_skin(&d.path()).ok())
        .collect();
    mine.sort_by_key(|s| s.name.to_lowercase());
    let mut out: Vec<Entry> = gyre_skin::built_in().into_iter().filter(|s| !mine.iter().any(|m| m.id == s.id)).map(|skin| Entry { skin, built_in: true }).collect();
    out.extend(mine.into_iter().map(|skin| Entry { skin, built_in: false }));
    out
}

pub fn read_skin(dir: &Path) -> Result<Skin> {
    let id = dir.file_name().and_then(|s| s.to_str()).context("no name")?;
    let get = |f: &str| std::fs::read_to_string(dir.join(f)).with_context(|| format!("{f} is missing"));
    Ok(Skin::parse(id, &get("skin.toml")?, &get("wheel.glsl")?)?)
}

/// Keep a pasted skin. It gets a folder of its own and never replaces another skin.
pub fn add_skin(skin: &mut Skin) -> Result<PathBuf> {
    let taken: Vec<String> = all_skins().into_iter().map(|e| e.skin.id).collect();
    let base = gyre_skin::slug(&skin.name);
    let free = |id: &String| !taken.contains(id) && !skins_dir().join(id).exists();
    let id = std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}-{n}"))).find(free).unwrap_or(base);
    let dir = skins_dir().join(&id);
    write(&dir.join("skin.toml"), &skin.settings)?;
    write(&dir.join("wheel.glsl"), &skin.glsl)?;
    skin.id = id;
    Ok(dir)
}

/// Where a skin came from: its place in the workshop, the text that was published, and the text that was kept.
#[derive(Clone, Debug, PartialEq)]
pub struct From {
    pub id: String,
    pub hash: String,
    pub kept: String,
}

/// A skin on this PC that came from the workshop.
#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    /// Its name on this PC.
    pub here: String,
    pub hash: String,
    /// Whether its files were changed since.
    pub changed: bool,
}

/// Remember that a skin came from the workshop, in a small file beside it.
pub fn came_from(here: &str, f: &From) -> Result<()> {
    write(&skins_dir().join(here).join("workshop.txt"), &format!("{} {} {}\n", f.id, f.hash, f.kept))
}

/// What came from the workshop, by its name there.
pub fn taken() -> std::collections::HashMap<String, Taken> {
    std::fs::read_dir(skins_dir()).into_iter().flatten().flatten().filter_map(|d| {
        let t = std::fs::read_to_string(d.path().join("workshop.txt")).ok()?;
        let [id, hash, kept] = t.split_whitespace().collect::<Vec<_>>().try_into().ok()?;
        let s = read_skin(&d.path()).ok()?;
        Some((id.to_string(), Taken { changed: gyre_tools::net::hash(s.to_text().as_bytes()) != kept, here: s.id, hash: hash.into() }))
    }).collect()
}

/// Put a newer version of a skin over the one that is here.
pub fn renew_skin(skin: &mut Skin, here: &str) -> Result<()> {
    let dir = skins_dir().join(here);
    write(&dir.join("skin.toml"), &skin.settings)?;
    write(&dir.join("wheel.glsl"), &skin.glsl)?;
    skin.id = here.into();
    Ok(())
}
