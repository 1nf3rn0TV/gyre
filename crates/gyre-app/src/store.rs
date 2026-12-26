//! What Gyre remembers: which skin is on, what was changed in it, and skins people added.

use anyhow::{Context, Result};
use gyre_skin::Skin;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

fn beside_exe() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    dir.join("portable.txt").exists().then(|| dir.join("data"))
}

fn known(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Gyre")
}

/// Settings and added skins. A file called `portable.txt` beside the exe keeps them beside it too.
pub fn home() -> PathBuf {
    std::env::var_os("GYRE_HOME").map(PathBuf::from).or_else(beside_exe).unwrap_or_else(|| known("APPDATA"))
}

pub fn cache_dir() -> PathBuf {
    let own = std::env::var_os("GYRE_HOME").map(PathBuf::from).or_else(beside_exe);
    own.unwrap_or_else(|| known("LOCALAPPDATA")).join("shaders")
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
}

impl Settings {
    pub fn load() -> Settings {
        let t: Table = std::fs::read_to_string(home().join("settings.toml")).ok().and_then(|s| s.parse().ok()).unwrap_or_default();
        Settings {
            skin: t.get("skin").and_then(Value::as_str).unwrap_or("spiral-glass").to_string(),
            paused: t.get("paused").and_then(Value::as_bool).unwrap_or(false),
            changes: t.get("changes").and_then(Value::as_table).cloned().unwrap_or_default(),
        }
    }

    pub fn save(&self) -> Result<()> {
        let mut t = Table::new();
        t.insert("skin".into(), Value::String(self.skin.clone()));
        t.insert("paused".into(), Value::Boolean(self.paused));
        t.insert("changes".into(), Value::Table(self.changes.clone()));
        write(&home().join("settings.toml"), &t.to_string())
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

/// Write to a second file first, so a crash half way never leaves a broken one.
fn write(path: &Path, text: &str) -> Result<()> {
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
/// opening one from its folder tells why.
pub fn all_skins() -> Vec<Entry> {
    let mut out: Vec<Entry> = gyre_skin::built_in().into_iter().map(|skin| Entry { skin, built_in: true }).collect();
    let mut mine: Vec<Skin> = std::fs::read_dir(skins_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|d| read_skin(&d.path()).ok())
        .filter(|s| !out.iter().any(|o| o.skin.id == s.id))
        .collect();
    mine.sort_by_key(|s| s.name.to_lowercase());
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
