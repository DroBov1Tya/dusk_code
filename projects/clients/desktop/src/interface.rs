//! The choice of desktop renderer belongs to the launcher, so both windows can change it.
use std::{ffi::OsStr, fs, io::ErrorKind, path::PathBuf};

use anyhow::Result;
use gpui_kit::Global;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Interface {
    #[default]
    Default,
    Compact,
}

pub struct Preference {
    file: PathBuf,
    pub selected: Interface,
}

impl Global for Preference {}

impl Preference {
    pub fn load(file: PathBuf) -> Self {
        let selected = match fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                tracing::warn!("invalid desktop interface preference: {error}");
                Interface::Default
            }),
            Err(error) => {
                if error.kind() != ErrorKind::NotFound {
                    tracing::warn!("cannot read the desktop interface preference: {error}");
                }
                Interface::Default
            }
        };
        Self { file, selected }
    }

    pub fn save(&mut self, choice: Interface) -> Result<()> {
        dusk_core::app::write_private(&self.file, &serde_json::to_vec(&choice)?)?;
        self.selected = choice;
        Ok(())
    }
}

pub fn for_launch<S: AsRef<OsStr>>(
    saved: Interface,
    args: impl IntoIterator<Item = S>,
    screenshots: bool,
) -> Interface {
    if screenshots {
        return Interface::Default;
    }
    args.into_iter().fold(saved, |choice, arg| {
        if arg.as_ref() == "--native" {
            Interface::Default
        } else if arg.as_ref() == "--workbench" {
            Interface::Compact
        } else {
            choice
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_compact_and_back_survive_a_relaunch() {
        let dir = std::env::temp_dir().join(format!("dusk-interface-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("desktop-interface.json");
        let mut preference = Preference::load(file.clone());
        assert_eq!(preference.selected, Interface::Default);
        for choice in [Interface::Compact, Interface::Default] {
            preference.save(choice).unwrap();
            preference = Preference::load(file.clone());
            assert_eq!(preference.selected, choice);
        }
        fs::write(&file, b"invalid").unwrap();
        assert_eq!(Preference::load(file.clone()).selected, Interface::Default);
        fs::remove_dir_all(dir).unwrap();
        assert!(preference.save(Interface::Compact).is_err());
        assert_eq!(preference.selected, Interface::Default);
    }

    #[test]
    fn normal_launch_uses_preference_and_explicit_overrides_last_one_launch() {
        use Interface::{Compact, Default};
        assert_eq!(for_launch(Compact, ["-psn_123"], false), Compact);
        assert_eq!(for_launch(Compact, ["--native"], false), Default);
        assert_eq!(for_launch(Default, ["--workbench"], false), Compact);
        assert_eq!(for_launch(Compact, ["--workbench"], true), Default);
    }
}
