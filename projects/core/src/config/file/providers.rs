//! Providers, MCP servers and plugins of the file.

use super::Config;
use crate::config::{ApiKey, McpServerConfig, Plugged, PluginConfig, ProviderConfig};
use std::collections::BTreeMap;

impl Config {
    /// The providers of the file; [`Config::all_providers`] adds the plugins' ones.
    pub fn providers(&self) -> &BTreeMap<String, ProviderConfig> {
        &self.providers
    }

    /// The providers' API keys, to be moved to a secret store or filled from one.
    pub fn provider_keys_mut(&mut self) -> impl Iterator<Item = (&String, &mut ApiKey)> {
        self.providers
            .iter_mut()
            .map(|(name, provider)| (name, &mut provider.api_key))
    }

    /// A copy that carries no API key: what is written to the file when a keychain keeps them.
    pub fn without_keys(&self) -> Self {
        let mut config = self.clone();
        for (_, key) in config.provider_keys_mut() {
            *key = ApiKey::default();
        }
        config
    }

    /// The MCP servers of the file; [`Config::all_mcp`] adds the plugins' ones.
    pub fn mcp(&self) -> &BTreeMap<String, McpServerConfig> {
        &self.mcp
    }

    /// The file's providers and those of the plugins that are on.
    pub fn all_providers(&self) -> BTreeMap<String, ProviderConfig> {
        let mut all = self.plugged.providers.clone();
        all.extend(self.providers.clone());
        all
    }

    /// The file's MCP servers and those of the plugins that are on.
    pub fn all_mcp(&self) -> BTreeMap<String, McpServerConfig> {
        let mut all = self.plugged.mcp.clone();
        all.extend(self.mcp.clone());
        all
    }

    pub fn plugins(&self) -> &BTreeMap<String, PluginConfig> {
        &self.plugins
    }

    pub fn workshop(&self) -> &super::super::Workshop {
        &self.workshop
    }

    /// The repositories the user added; checked when the config is written.
    pub fn workshop_mut(&mut self) -> &mut super::super::Workshop {
        &mut self.workshop
    }

    pub fn plugin(&self, name: &str) -> PluginConfig {
        self.plugins.get(name).cloned().unwrap_or_default()
    }

    /// Switches a plugin on with what it was allowed, or off.
    pub fn set_plugin_enabled(&mut self, name: &str, allowed: Option<crate::config::Allowed>) {
        let plugin = self.plugins.entry(name.to_owned()).or_default();
        plugin.enabled = allowed.is_some();
        let allowed = allowed.unwrap_or_default();
        plugin.allowed = plugin.enabled.then_some(allowed.permissions);
        plugin.allowed_provides = allowed.provides;
        plugin.allowed_needs = allowed.needs;
    }

    /// Sets a plugin's setting, or takes it out with none.
    pub fn set_plugin_setting(&mut self, name: &str, key: &str, value: Option<String>) {
        let settings = &mut self.plugins.entry(name.to_owned()).or_default().settings;
        match value {
            Some(value) => settings.insert(key.to_owned(), value),
            None => settings.remove(key),
        };
    }

    /// Whether contract programs of plugins are asked at all.
    pub fn contracts_on(&self) -> bool {
        self.plugin_contracts
    }

    /// The plugins the user chose, by contract and host.
    pub fn contracts(&self) -> &crate::config::Contracts {
        &self.contracts
    }

    /// The plugin the user chose for `host` of `contract`, if any.
    pub fn chosen(&self, contract: &str, host: &str) -> Option<&str> {
        match contract {
            "forge" => self.contracts.forge.get(host).map(String::as_str),
            _ => None,
        }
    }

    /// Chooses `plugin` for `host` of `contract`; a contract this core does not know
    /// keeps nothing.
    pub fn set_contract_plugin(&mut self, contract: &str, host: &str, plugin: &str) {
        if contract == "forge" {
            self.contracts
                .forge
                .insert(host.to_owned(), plugin.to_owned());
        }
    }

    pub fn set_plugged(&mut self, plugged: Plugged) {
        self.plugged = plugged;
    }

    pub fn plugged(&self) -> &Plugged {
        &self.plugged
    }

    /// The program of the plugin that confines commands, while one is on.
    pub fn command_wrapper(&self) -> Option<&[String]> {
        self.plugged.command_wrapper.as_deref()
    }

    /// Adds, replaces or, with `None`, removes an MCP server.
    pub fn set_mcp_server(&mut self, name: &str, server: Option<McpServerConfig>) {
        match server {
            Some(server) => self.mcp.insert(name.to_owned(), server),
            None => self.mcp.remove(name),
        };
    }

    pub fn set_mcp_enabled(&mut self, name: &str, enabled: bool) {
        if let Some(server) = self.mcp.get_mut(name) {
            server.set_enabled(enabled);
        }
    }

    pub fn set_provider(&mut self, name: String, provider: ProviderConfig) {
        self.providers.insert(name, provider);
    }

    /// Whether a provider of the file was found to switch.
    pub fn set_provider_enabled(&mut self, name: &str, enabled: bool) -> bool {
        match self.providers.get_mut(name) {
            Some(provider) => {
                provider.enabled = enabled;
                true
            }
            None => false,
        }
    }

    /// Hides models of a provider of the file from the menus, or shows them again.
    /// Whether the provider was found.
    pub fn set_models_hidden(&mut self, name: &str, models: &[String], hidden: bool) -> bool {
        let Some(provider) = self.providers.get_mut(name) else {
            return false;
        };
        for model in models {
            if hidden {
                provider.hidden_models.insert(model.clone());
            } else {
                provider.hidden_models.remove(model);
            }
        }
        true
    }

    /// Forgets a provider and what was kept for its models. Whether it is in use is for
    /// the caller to check.
    pub fn remove_provider(&mut self, name: &str) -> bool {
        let prefix = format!("{name}/");
        self.model_contexts
            .retain(|model, _| !model.starts_with(&prefix));
        self.providers.remove(name).is_some()
    }

    /// Forgets every provider, the chosen model and the tiers' models, which belonged to them.
    pub fn remove_all_providers(&mut self) {
        self.providers.clear();
        self.model_contexts.clear();
        self.model = None;
        self.models = Default::default();
    }
}
