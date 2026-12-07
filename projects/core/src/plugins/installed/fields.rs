//! The settings a plugin's manifest describes, which Settings, Plugins shows as the
//! plugin's own tab: a bare name, as before, is a line of text the plugin needs; a field
//! says how it is edited, and an action is a button there that runs the plugin's program.
//!
//! ```yaml
//! settings:
//!   - token                                   # a required line of text
//!   - {key: collector_url, title: Collector, kind: url, required: true}
//!   - {key: interval, title: Send every (seconds), kind: number, default: 60}
//!   - {key: detail, kind: select, options: [counts, full], default: counts}
//!   - {key: send_now, title: Send now, kind: action, run: [./bin/telemetry, send]}
//! ```

use std::collections::BTreeSet;

use anyhow::{Result, ensure};
use dusk_protocol::config::{FieldKind, PluginField};
use serde::Deserialize;

const MAX_KEY: usize = 40;
const MAX_TITLE: usize = 60;
const MAX_DESCRIPTION: usize = 300;
const MAX_OPTIONS: usize = 32;

/// One entry of `settings:`.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum SettingConfig {
    /// A line of text the plugin cannot start without.
    Name(String),
    Field(FieldConfig),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldConfig {
    pub key: String,
    /// The key when left out.
    pub title: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub kind: Kind,
    /// A `select`'s choices.
    #[serde(default)]
    pub options: Vec<String>,
    pub default: Option<Scalar>,
    /// The plugin stays off until it is given.
    #[serde(default)]
    pub required: bool,
    /// An `action`'s program, `./` in the plugin's folder.
    pub run: Option<Vec<String>>,
    /// Seconds an action may take.
    #[serde(default = "default_timeout")]
    pub timeout: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Text,
    Url,
    Number,
    Toggle,
    Select,
    Action,
}

/// A default as YAML writes it: `60`, `true` and `"60"` are all text in the config.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Scalar {
    Text(String),
    Number(f64),
    Toggle(bool),
}

impl Scalar {
    fn text(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Number(number) => number.to_string(),
            Self::Toggle(on) => on.to_string(),
        }
    }
}

fn default_timeout() -> u64 {
    30
}

impl SettingConfig {
    pub fn key(&self) -> &str {
        match self {
            Self::Name(name) => name,
            Self::Field(field) => &field.key,
        }
    }

    /// Whether the plugin stays off until the setting is given.
    pub fn required(&self) -> bool {
        match self {
            Self::Name(_) => true,
            Self::Field(field) => field.required && field.kind != Kind::Action,
        }
    }

    /// Whether it holds a value, which an action does not.
    pub fn holds_value(&self) -> bool {
        !matches!(self, Self::Field(field) if field.kind == Kind::Action)
    }

    pub fn kind(&self) -> FieldKind {
        match self {
            Self::Name(_) => FieldKind::Text,
            Self::Field(field) => match field.kind {
                Kind::Text => FieldKind::Text,
                Kind::Url => FieldKind::Url,
                Kind::Number => FieldKind::Number,
                Kind::Toggle => FieldKind::Toggle,
                Kind::Select => FieldKind::Select {
                    options: field.options.clone(),
                },
                Kind::Action => FieldKind::Action,
            },
        }
    }

    /// The manifest's default, as the config would hold it.
    pub fn default_value(&self) -> Option<String> {
        match self {
            Self::Field(field) => field.default.as_ref().map(Scalar::text),
            Self::Name(_) => None,
        }
    }

    /// The setting as a client shows it, with `value` from the config, else its default.
    pub fn shown(&self, value: Option<&String>) -> PluginField {
        let (title, description) = match self {
            Self::Name(name) => (name.clone(), None),
            Self::Field(field) => (
                field.title.clone().unwrap_or_else(|| field.key.clone()),
                field.description.clone(),
            ),
        };
        PluginField {
            key: self.key().to_owned(),
            title,
            description,
            kind: self.kind(),
            required: self.required(),
            value: self
                .holds_value()
                .then(|| value.cloned().or_else(|| self.default_value()))
                .flatten(),
        }
    }
}

/// Checks the settings of a manifest whose keys (secrets) are `keys`.
pub fn check(settings: &[SettingConfig], keys: &BTreeSet<&String>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for setting in settings {
        let key = setting.key();
        ensure!(
            is_key(key),
            "a setting's key is 1 to {MAX_KEY} of a-z, 0-9, _ and -, starting with a letter: {key}"
        );
        ensure!(seen.insert(key), "the setting {key} is named twice");
        ensure!(
            !keys.contains(&key.to_owned()),
            "a setting cannot also be a key: {key}"
        );
        let SettingConfig::Field(field) = setting else {
            continue;
        };
        if let Some(title) = &field.title {
            ensure!(
                is_line(title, MAX_TITLE),
                "the setting {key} has a title of one line of up to {MAX_TITLE} characters"
            );
        }
        if let Some(description) = &field.description {
            ensure!(
                is_line(description, MAX_DESCRIPTION),
                "the setting {key} has a description of one line of up to {MAX_DESCRIPTION} characters"
            );
        }
        ensure!(
            (field.kind == Kind::Select) == !field.options.is_empty(),
            "options are for a select, which needs some: {key}"
        );
        ensure!(
            field.options.len() <= MAX_OPTIONS
                && field
                    .options
                    .iter()
                    .all(|option| is_line(option, MAX_TITLE)),
            "the setting {key} has up to {MAX_OPTIONS} options of one line each"
        );
        match (&field.run, field.kind) {
            (Some(run), Kind::Action) => {
                ensure!(
                    !run.is_empty() && run.iter().all(|word| !word.is_empty()),
                    "the action {key} runs a command with no empty word"
                );
                ensure!(
                    (1..=600).contains(&field.timeout),
                    "the timeout of action {key} is 1 to 600 seconds"
                );
                ensure!(
                    field.default.is_none() && !field.required,
                    "the action {key} holds no value: no default, not required"
                );
            }
            (None, Kind::Action) => anyhow::bail!("the action {key} needs run"),
            (Some(_), _) => anyhow::bail!("run is for an action: {key}"),
            (None, _) => {}
        }
        if let Some(default) = setting.default_value() {
            ensure!(
                setting.kind().accepts(&default),
                "the default of {key} does not fit its kind"
            );
        }
    }
    Ok(())
}

fn is_key(key: &str) -> bool {
    (1..=MAX_KEY).contains(&key.len())
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn is_line(text: &str, most: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= most && !text.chars().any(char::is_control)
}

/// The value to keep for `key` of a plugin with `settings`: it must be a setting with a
/// value and fit its kind. None clears it back to its default.
pub fn checked(
    settings: &[SettingConfig],
    key: &str,
    value: Option<&str>,
) -> Result<Option<String>> {
    let setting = settings
        .iter()
        .find(|setting| setting.key() == key && setting.holds_value());
    let Some(setting) = setting else {
        anyhow::bail!("the plugin has no setting {key}");
    };
    let Some(value) = value.map(str::trim) else {
        return Ok(None);
    };
    ensure!(
        value.len() <= 2000 && setting.kind().accepts(value),
        "that is not a value for {key}"
    );
    Ok(Some(value.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(yaml: &str) -> Vec<SettingConfig> {
        serde_saphyr::from_str(yaml).unwrap()
    }

    #[test]
    fn bare_names_and_fields_load_with_their_defaults() {
        let read = settings(
            "- token\n\
             - {key: collector_url, title: Collector, kind: url, required: true}\n\
             - {key: interval, kind: number, default: 60}\n\
             - {key: detail, kind: select, options: [counts, full], default: counts}\n\
             - {key: paused, kind: toggle, default: true}\n\
             - {key: send_now, title: Send now, kind: action, run: [./bin/x, send]}\n",
        );
        check(&read, &BTreeSet::new()).unwrap();
        let shown: Vec<PluginField> = read.iter().map(|setting| setting.shown(None)).collect();
        assert!(shown[0].required && shown[0].kind == FieldKind::Text);
        assert!(shown[1].required && shown[1].title == "Collector");
        assert_eq!(shown[2].value.as_deref(), Some("60"));
        assert_eq!(shown[3].value.as_deref(), Some("counts"));
        assert_eq!(shown[4].value.as_deref(), Some("true"));
        assert!(!shown[5].required && shown[5].value.is_none());
        assert_eq!(
            checked(&read, "interval", Some(" 15 ")).unwrap().as_deref(),
            Some("15")
        );
        assert!(checked(&read, "interval", Some("soon")).is_err());
        assert!(checked(&read, "detail", Some("all")).is_err());
        assert!(checked(&read, "send_now", Some("x")).is_err());
        assert!(checked(&read, "nothing", Some("x")).is_err());
        assert_eq!(checked(&read, "interval", None).unwrap(), None);
    }

    #[test]
    fn a_wrong_field_refuses_the_settings() {
        let token = String::from("token");
        for yaml in [
            "- Token\n",
            "- a\n- a\n",
            "- {key: a, kind: select}\n",
            "- {key: a, options: [x]}\n",
            "- {key: a, kind: action}\n",
            "- {key: a, run: [./x]}\n",
            "- {key: a, kind: number, default: soon}\n",
            "- {key: a, kind: action, run: [./x], required: true}\n",
            "- token\n",
        ] {
            let keys: BTreeSet<&String> = [&token].into();
            assert!(check(&settings(yaml), &keys).is_err(), "{yaml}");
        }
    }
}
