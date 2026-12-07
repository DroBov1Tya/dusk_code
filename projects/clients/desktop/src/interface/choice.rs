//! The interface the user chose, kept in `desktop-interface.json` beside the window's
//! look: it belongs to this app, not to the core's config, since only this app starts
//! interfaces.

use std::{ffi::OsStr, fs, io::ErrorKind, path::PathBuf};

use anyhow::Result;
use gpui_kit::Global;
use serde_json::{Value, json};

/// The name `use` and `--interface` give the app's own window.
const NATIVE: &str = "native";

/// The longest plugin name read from the file, a flag or a host line.
const MAX_NAME: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    /// The app's own window.
    #[default]
    Native,
    /// The interface of the plugin with this name.
    Plugin(String),
}

impl Choice {
    /// `native` or a plugin's name, as `use` and `--interface` say it. Whether such a
    /// plugin is here is the core's to answer; this only keeps out what no name is.
    pub fn parse(text: &str) -> Option<Self> {
        if text == NATIVE {
            return Some(Self::Native);
        }
        let named = !text.is_empty()
            && text.len() <= MAX_NAME
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            && !text.starts_with(['-', '.']);
        named.then(|| Self::Plugin(text.to_owned()))
    }

    /// What the file says. 0.79.0 wrote `"default"` and `"compact"`: the second is the
    /// `compact` plugin now.
    fn read(bytes: &[u8]) -> Option<Self> {
        match serde_json::from_slice::<Value>(bytes).ok()? {
            Value::String(old) => match old.as_str() {
                "default" => Some(Self::Native),
                "compact" => Some(Self::Plugin("compact".to_owned())),
                _ => None,
            },
            Value::Object(saved) => match saved.get("interface")?.as_str()? {
                NATIVE => Some(Self::Native),
                "plugin" => Self::parse(saved.get("name")?.as_str()?)
                    .filter(|choice| *choice != Self::Native),
                _ => None,
            },
            _ => None,
        }
    }

    fn written(&self) -> Value {
        match self {
            Self::Native => json!({ "interface": NATIVE }),
            Self::Plugin(name) => json!({ "interface": "plugin", "name": name }),
        }
    }
}

/// The saved choice and its file.
pub struct Preference {
    file: PathBuf,
    pub saved: Choice,
}

impl Global for Preference {}

impl Preference {
    /// A file that is missing or says nothing known is the native window.
    pub fn load(file: PathBuf) -> Self {
        let saved = match fs::read(&file) {
            Ok(bytes) => Choice::read(&bytes).unwrap_or_else(|| {
                tracing::warn!("the saved interface is not one this app knows; using native");
                Choice::Native
            }),
            Err(error) => {
                if error.kind() != ErrorKind::NotFound {
                    tracing::warn!("cannot read the saved interface: {error}");
                }
                Choice::Native
            }
        };
        Self { file, saved }
    }

    pub fn save(&mut self, choice: Choice) -> Result<()> {
        if choice == self.saved {
            return Ok(());
        }
        let text = serde_json::to_vec(&choice.written())?;
        dusk_core::app::write_private(&self.file, &text)?;
        self.saved = choice;
        Ok(())
    }
}

/// The interface of this launch: the saved one, unless a flag says otherwise for this
/// launch only. `--native` forces the app's window, `--interface <name>` a plugin's (or
/// `native`), and `--workbench` is `--interface compact` for one more release. The
/// screenshot tool always draws the native window.
pub fn for_launch<S: AsRef<OsStr>>(
    saved: Choice,
    args: impl IntoIterator<Item = S>,
    screenshots: bool,
) -> Choice {
    if screenshots {
        return Choice::Native;
    }
    let mut choice = saved;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let Some(arg) = arg.as_ref().to_str() else {
            continue;
        };
        let named = match arg {
            "--native" => Some(NATIVE.to_owned()),
            "--workbench" => Some("compact".to_owned()),
            "--interface" => args
                .next()
                .and_then(|name| name.as_ref().to_str().map(str::to_owned)),
            _ => arg.strip_prefix("--interface=").map(str::to_owned),
        };
        if let Some(named) = named {
            match Choice::parse(&named) {
                Some(asked) => choice = asked,
                None => tracing::warn!("--interface names no interface; ignored"),
            }
        }
    }
    choice
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin(name: &str) -> Choice {
        Choice::Plugin(name.to_owned())
    }

    #[test]
    fn the_file_reads_both_shapes_and_nothing_else() {
        assert_eq!(Choice::read(br#""default""#), Some(Choice::Native));
        assert_eq!(Choice::read(br#""compact""#), Some(plugin("compact")));
        assert_eq!(
            Choice::read(br#"{"interface":"native"}"#),
            Some(Choice::Native)
        );
        assert_eq!(
            Choice::read(br#"{"interface":"plugin","name":"hello-interface"}"#),
            Some(plugin("hello-interface"))
        );
        for bad in [
            &br#"{"interface":"plugin"}"#[..],
            br#"{"interface":"plugin","name":"../x"}"#,
            br#"{"interface":"plugin","name":"native"}"#,
            br#"{"interface":"plugin","name":""}"#,
            br#""workbench""#,
            b"invalid",
            b"7",
        ] {
            assert_eq!(Choice::read(bad), None, "{}", String::from_utf8_lossy(bad));
        }
        for choice in [Choice::Native, plugin("compact")] {
            let text = serde_json::to_vec(&choice.written()).unwrap();
            assert_eq!(Choice::read(&text), Some(choice));
        }
    }

    #[test]
    fn a_flag_is_for_one_launch_and_the_last_one_wins() {
        let none: [&str; 0] = [];
        assert_eq!(for_launch(plugin("a"), none, false), plugin("a"));
        assert_eq!(for_launch(plugin("a"), ["-psn_1"], false), plugin("a"));
        assert_eq!(for_launch(plugin("a"), ["--native"], false), Choice::Native);
        assert_eq!(
            for_launch(Choice::Native, ["--workbench"], false),
            plugin("compact")
        );
        assert_eq!(
            for_launch(Choice::Native, ["--interface", "b"], false),
            plugin("b")
        );
        assert_eq!(
            for_launch(plugin("a"), ["--interface=native"], false),
            Choice::Native
        );
        assert_eq!(
            for_launch(Choice::Native, ["--native", "--interface=b"], false),
            plugin("b")
        );
        // A flag without a name, or with one that is none, changes nothing.
        assert_eq!(for_launch(plugin("a"), ["--interface"], false), plugin("a"));
        assert_eq!(
            for_launch(plugin("a"), ["--interface", "-x/y"], false),
            plugin("a")
        );
        assert_eq!(
            for_launch(plugin("a"), ["--interface=b"], true),
            Choice::Native
        );
    }
}
