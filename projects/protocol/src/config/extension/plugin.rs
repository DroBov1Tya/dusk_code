//! The plugins found at runtime, as the plugins window lists them.

use serde::{Deserialize, Serialize};

/// A plugin as `/settings` shows it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginInfo {
    pub name: String,
    /// The title clients show for it, such as on its tab, when its manifest gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub version: String,
    /// The Dusk Code version it was written for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duskcode_version: Option<String>,
    pub description: String,
    pub enabled: bool,
    /// What it brings, such as `mcp` or `hooks`.
    pub parts: Vec<String>,
    /// Settings it asks for that the config does not give.
    pub missing_settings: Vec<String>,
    /// Its secret settings and whether each is set for this session.
    pub secrets: Vec<(String, bool)>,
    /// What it may do, one line each, as the user allows it by switching it on.
    #[serde(default)]
    pub permissions: Vec<String>,
    /// The systems it runs on; all when empty.
    #[serde(default)]
    pub platforms: Vec<crate::plugin::Os>,
    /// The clients it is for; all when empty, the desktop app alone for an interface.
    #[serde(default, deserialize_with = "crate::plugin::known_clients")]
    pub clients: Vec<crate::plugin::Client>,
    /// Hosts it serves where another plugin that is on serves them too and this one is
    /// not the routed one: the client offers "Use for {host}" for each.
    #[serde(default)]
    pub choose: Vec<String>,
    /// The title of the desktop interface it brings, when it brings one; the desktop app
    /// lists it as a choice in Settings → Appearance → Interface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<String>,
    /// Why it cannot load, when it cannot.
    pub problem: Option<String>,
    /// The settings its manifest describes, with their values, for its tab under
    /// Settings, Plugins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<PluginField>,
}

impl PluginInfo {
    /// What clients call it: its title, else its name.
    pub fn label(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.name)
    }

    /// Whether it is for `client`, and so shows in that client's lists.
    pub fn supports(&self, client: crate::plugin::Client) -> bool {
        crate::plugin::supports(&self.clients, self.interface.is_some(), client)
    }
}

/// One setting of a plugin, as its manifest describes it, with the value it has.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginField {
    /// The key under `plugins.<name>.settings`, or the id of an action.
    pub key: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub kind: FieldKind,
    /// The plugin stays off until it is given.
    #[serde(default)]
    pub required: bool,
    /// The value in the config, else the manifest's default; none for an action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// What a setting holds, and so how a client edits it. Values are text in the config:
/// `true` or `false` for a toggle, a number in decimal.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Text,
    /// An http or https address.
    Url,
    Number,
    Toggle,
    Select {
        options: Vec<String>,
    },
    /// A button that runs the plugin's program, pressed as a plugin button is
    /// (`PluginRequest::Press` with the field's key).
    Action,
}

impl FieldKind {
    /// Whether `value` fits this kind; an action holds none.
    pub fn accepts(&self, value: &str) -> bool {
        match self {
            Self::Text => !value.chars().any(char::is_control),
            Self::Url => {
                (value.starts_with("https://") || value.starts_with("http://"))
                    && !value.chars().any(|c| c.is_control() || c.is_whitespace())
            }
            Self::Number => value.parse::<f64>().is_ok_and(f64::is_finite),
            Self::Toggle => value == "true" || value == "false",
            Self::Select { options } => options.iter().any(|option| option == value),
            Self::Action => false,
        }
    }
}
