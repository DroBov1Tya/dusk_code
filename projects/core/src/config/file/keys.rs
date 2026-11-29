//! Keys of the file by their dotted path, such as `limits.max_attempts`: which rows differ
//! from the default, removing keys so they take it again, and setting one as typed.

use super::Config;
use anyhow::{Context, Result, anyhow, ensure};
use dusk_protocol::config::SettingRow;
use serde_json::Value;

/// Sections whose plain values may be set by key beside the rows' keys: the tuning keys
/// that only the file holds. Providers, MCP servers, plugins and secrets are not among
/// them; their own requests check what a typed value cannot.
const TUNING: [&str; 2] = ["limits.", "thread."];

/// Row keys that are set only through their own request, which checks more than the file:
/// that the sandbox exists, that the mode is there, that the provider is connected.
const OWN_REQUEST: [&str; 5] = [
    "approvals",
    "mode",
    "models.strong",
    "models.default",
    "models.weak",
];

impl Config {
    /// The keys of the rows whose value differs from the default: those a reset changes.
    pub fn changed_keys(&self) -> Vec<String> {
        let Ok(tree) = self.tree() else {
            return Vec::new();
        };
        SettingRow::ALL
            .into_iter()
            .filter_map(SettingRow::key)
            .filter(|key| lookup(&tree, key).is_some())
            .filter(|key| {
                let mut reset = tree.clone();
                remove(&mut reset, key);
                // A key whose removal does not load is never offered for a reset.
                self.load_tree(&reset)
                    .and_then(|config| config.tree())
                    .is_ok_and(|reset| reset != tree)
            })
            .map(str::to_owned)
            .collect()
    }

    /// This config with the keys removed, each one of a row, so each takes its default.
    pub fn reset_keys(&self, keys: &[String]) -> Result<Self> {
        let mut tree = self.tree()?;
        for key in keys {
            ensure!(
                SettingRow::of_key(key).is_some(),
                "{key} is not a setting a reset may remove"
            );
            remove(&mut tree, key);
        }
        self.load_tree(&tree)
    }

    /// This config with one key set to a value written as in the file, and the value it
    /// holds afterwards. Only a row's key or a tuning key the file has can be set, and only
    /// to a plain value.
    pub fn set_key(&self, key: &str, value: &str) -> Result<(Self, String)> {
        let mut tree = self.tree()?;
        let key = key.trim();
        let tuning = TUNING.iter().any(|section| key.starts_with(section))
            && lookup(&tree, key).is_some_and(|value| !value.is_object() && !value.is_array());
        let row = SettingRow::of_key(key).is_some() && !OWN_REQUEST.contains(&key);
        ensure!(
            tuning || row,
            "{key} cannot be set here; /settings lists what can"
        );
        let typed: Value = serde_saphyr::from_str(value.trim())
            .map_err(|_| anyhow!("{key}: the value is not a plain value"))?;
        ensure!(
            !typed.is_object() && !typed.is_array(),
            "{key} takes a single value, not a list or a map"
        );
        insert(&mut tree, key, typed.clone())?;
        let config = self
            .load_tree(&tree)
            .with_context(|| format!("{key} was not set"))?;
        let saved = lookup(&config.tree()?, key).cloned().unwrap_or(typed);
        let shown = match saved {
            Value::String(text) => text,
            Value::Null => "none".to_owned(),
            other => other.to_string(),
        };
        Ok((config, shown))
    }

    fn tree(&self) -> Result<Value> {
        serde_json::to_value(self).context("cannot read the settings as keys")
    }

    /// Loads a changed tree as the file would be loaded, so its checks and bounds apply.
    fn load_tree(&self, tree: &Value) -> Result<Self> {
        let yaml = serde_saphyr::to_string(tree).context("cannot encode the settings")?;
        let mut config = Self::parse(yaml.as_bytes())?;
        config.plugged = self.plugged.clone();
        Ok(config)
    }
}

fn lookup<'a>(tree: &'a Value, key: &str) -> Option<&'a Value> {
    key.split('.').try_fold(tree, |node, part| node.get(part))
}

fn remove(tree: &mut Value, key: &str) {
    let (parent, last) = match key.rsplit_once('.') {
        Some((parent, last)) => (
            parent
                .split('.')
                .try_fold(tree, |node, part| node.get_mut(part)),
            last,
        ),
        None => (Some(tree), key),
    };
    if let Some(Value::Object(map)) = parent {
        map.remove(last);
    }
}

/// Sets the key, making the maps above it that the file leaves out.
fn insert(tree: &mut Value, key: &str, value: Value) -> Result<()> {
    let mut node = tree;
    let mut parts = key.split('.').peekable();
    while let Some(part) = parts.next() {
        let map = node
            .as_object_mut()
            .ok_or_else(|| anyhow!("{key} is not a key of the settings"))?;
        if parts.peek().is_none() {
            map.insert(part.to_owned(), value);
            return Ok(());
        }
        node = map
            .entry(part.to_owned())
            .or_insert_with(|| Value::Object(Default::default()));
    }
    Err(anyhow!("{key} is not a key of the settings"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = "providers:\n  main:\n    kind: openai_compatible\n    base_url: 'https://host/v1'\n    api_key: 'sk-test'\nmcp:\n  docs:\n    command: docs-server\n    args: [--stdio]\neffort: high\nmemory:\n  enabled: false\n  max_chars: 4000\nlimits:\n  max_attempts: 5\n  stub_keep_steps: 4\nthread:\n  record: answer\nlogging:\n  enabled: false\n  traces:\n    endpoint: 'https://collector.example/v1'\n";

    fn parse(yaml: &str) -> Config {
        Config::parse(yaml.as_bytes()).expect("config parses")
    }

    /// A reset writes the whole file back from this tree, so nothing may be lost on the way.
    #[test]
    fn the_tree_loads_back_as_it_was() {
        let config = parse(FULL);
        let tree = config.tree().unwrap();
        assert_eq!(config.load_tree(&tree).unwrap().tree().unwrap(), tree);
    }

    #[test]
    fn a_reset_removes_only_its_keys() {
        assert!(parse("").changed_keys().is_empty());
        let config = parse(FULL);
        let changed = config.changed_keys();
        for key in [
            "effort",
            "memory.enabled",
            "memory.max_chars",
            "limits.max_attempts",
            "thread.record",
            "logging.enabled",
            "logging.traces",
        ] {
            assert!(changed.iter().any(|changed| changed == key), "{key}");
        }
        let reset = config.reset_keys(&changed).unwrap();
        assert!(reset.changed_keys().is_empty());
        // Providers and MCP servers are not settings values; a reset keeps them.
        assert!(reset.providers.contains_key("main"));
        assert!(reset.mcp.contains_key("docs"));
        // A tuning key no row has stays as the file had it.
        assert_eq!(reset.limits.stub_keep_steps, 4);
        assert!(config.reset_keys(&["providers".to_owned()]).is_err());
        // Every row's key loads once removed.
        let every: Vec<String> = SettingRow::ALL
            .into_iter()
            .filter_map(SettingRow::key)
            .map(str::to_owned)
            .collect();
        assert!(config.reset_keys(&every).unwrap().changed_keys().is_empty());
    }

    #[test]
    fn a_typed_key_is_checked() {
        let config = parse(FULL);
        let (set, shown) = config.set_key("limits.stub_keep_steps", "6").unwrap();
        assert_eq!((set.limits.stub_keep_steps, shown.as_str()), (6, "6"));
        let (set, _) = config.set_key("memory.enabled", "true").unwrap();
        assert!(set.memory.enabled);
        let (set, _) = parse("").set_key("work_history.max_chars", "3000").unwrap();
        assert_eq!(set.work_history.max_chars, 3000);
        for (key, value) in [
            ("providers.main.base_url", "'https://elsewhere/v1'"),
            ("mcp.docs.command", "sh"),
            ("approvals", "full_access"),
            ("limits.no_such_key", "1"),
            ("limits.max_attempts", "1000"),
            ("limits.max_attempts", "many"),
            ("memory.enabled", "[true]"),
        ] {
            assert!(config.set_key(key, value).is_err(), "{key}={value}");
        }
    }
}
