//! The `plugins:` section: which plugins are on and the settings each one is given, and
//! what the plugins that are on add to the config while the core runs.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::super::{McpServerConfig, ProviderConfig};

/// A plugin as the user set it up. Found plugins stay off until switched on, since a
/// plugin runs programs of its own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginConfig {
    #[serde(default)]
    pub enabled: bool,
    /// Handed to the plugin's programs, such as a bot's token.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, String>,
    /// What the user allowed when switching it on; an update that asks for more keeps
    /// it off until it is switched on again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed: Option<dusk_protocol::plugin::Permissions>,
    /// The contracts the user agreed to along with `allowed`; the same rule applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_provides: Option<dusk_protocol::plugin::Provides>,
    /// For an interface plugin: the needs the user agreed to along with `allowed`, none
    /// when they never agreed to an interface; the same rule applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_needs: Option<Vec<crate::client::Need>>,
}

/// What the user agrees to by switching a plugin on: what its manifest asks for then.
#[derive(Debug, Clone, Default)]
pub struct Allowed {
    pub permissions: dusk_protocol::plugin::Permissions,
    pub provides: Option<dusk_protocol::plugin::Provides>,
    /// Its interface's needs, when it brings an interface.
    pub needs: Option<Vec<crate::client::Need>>,
}

/// What the plugins that are on add: kept in memory only, never written to the file.
/// An entry of the file wins over a plugin's of the same name.
#[derive(Clone, Default)]
pub struct Plugged {
    pub providers: BTreeMap<String, ProviderConfig>,
    pub mcp: BTreeMap<String, McpServerConfig>,
    /// The program every confined command starts through, `./` resolved to its plugin's
    /// folder: the first plugin that is on and names one (`tools::console::wrapper`).
    pub command_wrapper: Option<Vec<String>>,
}
