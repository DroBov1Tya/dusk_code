//! What this terminal keeps for itself, beside the config as the desktop keeps
//! `gui.json`: the chats pinned to the top of the list, the version that ran last, and
//! whether the first run's welcome is done. Presentation only; no core setting is here.
//! A damaged or missing file reads as the defaults.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// The file's name in the config folder.
pub const FILE: &str = "tui.json";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prefs {
    /// Chats pinned to the top of the list, by thread id.
    pub pinned: Vec<String>,
    /// The version that ran last, to say once what an update brought; empty before the
    /// first start.
    pub seen_version: String,
    /// The first run's welcome was finished or skipped, so it never shows again.
    pub welcome_done: bool,
}

impl Prefs {
    /// Where the file is: the config folder of this user.
    pub fn path() -> Option<PathBuf> {
        match dusk_core::app::Paths::from_home() {
            Ok(paths) => Some(paths.config_root().join(FILE)),
            Err(error) => {
                tracing::warn!("no place for the terminal's preferences: {error:#}");
                None
            }
        }
    }

    pub fn load() -> Self {
        Self::path().map_or_else(Self::default, |path| Self::read(&path))
    }

    pub fn read(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) else {
            tracing::warn!("{} is damaged; the defaults stand", path.display());
            return Self::default();
        };
        let pinned = map
            .get("pinned")
            .and_then(Value::as_array)
            .map(|ids| {
                ids.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Self {
            pinned,
            seen_version: map
                .get("seen_version")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            welcome_done: map
                .get("welcome_done")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }
    }

    /// Changes the preferences and keeps them. A file that cannot be written costs only
    /// the next start's preferences, so it is logged.
    pub fn change(edit: impl FnOnce(&mut Prefs)) -> Prefs {
        let Some(path) = Self::path() else {
            let mut prefs = Self::default();
            edit(&mut prefs);
            return prefs;
        };
        let mut prefs = Self::read(&path);
        edit(&mut prefs);
        if let Err(error) = prefs.write(&path) {
            tracing::warn!("cannot keep the terminal's preferences: {error:#}");
        }
        prefs
    }

    /// Writes the file whole, keys this build does not know kept as they were.
    pub fn write(&self, path: &Path) -> anyhow::Result<()> {
        let mut map = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Map<String, Value>>(&text).ok())
            .unwrap_or_default();
        map.insert("pinned".into(), json!(self.pinned));
        map.insert("seen_version".into(), json!(self.seen_version));
        map.insert("welcome_done".into(), json!(self.welcome_done));
        let text = serde_json::to_string_pretty(&Value::Object(map))?;
        let partial = path.with_extension("partial");
        std::fs::write(&partial, text)?;
        std::fs::rename(&partial, path)?;
        Ok(())
    }

    /// Pins or unpins one chat; a pin goes on top of the others.
    pub fn pin(&mut self, thread_id: &str, pinned: bool) {
        self.pinned.retain(|id| id != thread_id);
        if pinned {
            self.pinned.insert(0, thread_id.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file is read back as written, keys of another build stay, and a damaged one
    /// gives the defaults instead of failing the start.
    #[test]
    fn prefs_round_trip_and_survive_damage() {
        let dir = std::env::temp_dir().join(format!("dusk-tui-prefs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        std::fs::write(&path, r#"{"future": 3, "pinned": ["a", 4]}"#).unwrap();
        let mut prefs = Prefs::read(&path);
        assert_eq!(prefs.pinned, ["a"]);
        prefs.pin("b", true);
        prefs.pin("a", false);
        prefs.seen_version = "1.2.3".into();
        prefs.welcome_done = true;
        prefs.write(&path).unwrap();
        assert_eq!(Prefs::read(&path), prefs);
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(kept["future"], 3);
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(Prefs::read(&path), Prefs::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
