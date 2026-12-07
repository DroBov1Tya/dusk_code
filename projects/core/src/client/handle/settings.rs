//! The settings a client changes.

use super::super::{Client, unexpected};
use anyhow::Result;
use dusk_protocol::{
    client::{Request, Response, Secret, SettingsRequest, Switch},
    config::{ContextPolicy, ProviderType},
};

/// The calls that change `/settings`.
pub struct Settings<'a>(pub(in crate::client) &'a Client);

impl Settings<'_> {
    /// Returns the input limit the policy gives.
    pub async fn context_policy(&self, policy: ContextPolicy) -> Result<u64> {
        self.number(SettingsRequest::ContextPolicy(policy)).await
    }

    pub async fn max_agents_at_work(&self, limit: usize) -> Result<()> {
        self.done(SettingsRequest::MaxAgentsAtWork(limit)).await
    }

    /// Returns the minutes saved, after the config's bounds.
    pub async fn idle_screen_minutes(&self, minutes: u32) -> Result<u64> {
        self.number(SettingsRequest::IdleScreenMinutes(minutes))
            .await
    }

    /// Seconds a model call may stay silent before it is given up on.
    pub async fn model_timeout(&self, seconds: u32) -> Result<()> {
        self.done(SettingsRequest::ModelTimeout(seconds)).await
    }

    /// Tries of one model call that wrote nothing, the first included.
    pub async fn max_attempts(&self, attempts: u32) -> Result<()> {
        self.done(SettingsRequest::MaxAttempts(attempts)).await
    }

    /// Returns the percent saved, after the bounds of 60 to 80.
    pub async fn auto_compact_percent(&self, percent: u64) -> Result<u64> {
        self.number(SettingsRequest::AutoCompactPercent(percent))
            .await
    }

    pub async fn memory_chars(&self, chars: usize) -> Result<()> {
        self.done(SettingsRequest::MemoryChars(chars)).await
    }

    /// Returns the characters saved, after the config's bounds.
    pub async fn work_history_chars(&self, chars: usize) -> Result<u64> {
        self.number(SettingsRequest::WorkHistoryChars(chars)).await
    }

    /// Returns the members saved, after the bounds.
    pub async fn team_at_once(&self, at_once: u32) -> Result<u64> {
        self.number(SettingsRequest::TeamAtOnce(at_once)).await
    }

    /// Returns the characters saved, after the bounds.
    pub async fn plan_text_chars(&self, chars: u32) -> Result<u64> {
        self.number(SettingsRequest::PlanTextChars(chars)).await
    }

    /// Returns the seconds saved, after the bounds.
    pub async fn resume_within_seconds(&self, seconds: u32) -> Result<u64> {
        self.number(SettingsRequest::ResumeWithinSeconds(seconds))
            .await
    }

    /// Turns whose tool outputs stay whole while old ones are dropped; returns the number
    /// saved.
    pub async fn drop_keep_turns(&self, turns: u32) -> Result<u64> {
        self.number(SettingsRequest::DropKeepTurns(turns)).await
    }

    /// Empties the log files; returns the bytes freed.
    pub async fn clear_logs(&self) -> Result<u64> {
        self.number(SettingsRequest::ClearLogs).await
    }

    /// Removes these keys of `config.yml`, so each takes its default.
    pub async fn reset(&self, keys: Vec<String>) -> Result<()> {
        self.done(SettingsRequest::Reset(keys)).await
    }

    /// Sets one key of `config.yml` as typed; returns the value saved.
    pub async fn config(&self, key: &str, value: &str) -> Result<String> {
        let request = SettingsRequest::Config {
            key: key.to_owned(),
            value: value.to_owned(),
        };
        match self.0.call(Request::Settings(request)).await? {
            Response::Text(saved) => Ok(saved),
            other => Err(unexpected(other)),
        }
    }

    pub async fn switch(&self, switch: Switch, on: bool) -> Result<()> {
        self.done(SettingsRequest::Switch { switch, on }).await
    }

    /// Sets the whole group of safety settings a preset names.
    pub async fn preset(&self, preset: dusk_protocol::config::Preset) -> Result<()> {
        self.done(SettingsRequest::Preset(preset)).await
    }

    /// The version control branch prefix; empty adds none.
    pub async fn branch_prefix(&self, prefix: &str) -> Result<()> {
        self.done(SettingsRequest::BranchPrefix(prefix.to_owned()))
            .await
    }

    /// How auto mode's arbiter judges; empty fields go back to the defaults.
    pub async fn arbiter(&self, arbiter: dusk_protocol::config::Arbiter) -> Result<()> {
        self.done(SettingsRequest::Arbiter(arbiter)).await
    }

    /// The model of a subagent tier as `provider/model`; `None` unsets it, which is the
    /// asking chat's model.
    pub async fn model_tier(
        &self,
        tier: dusk_protocol::config::ModelTier,
        model: Option<&str>,
    ) -> Result<()> {
        self.done(SettingsRequest::ModelTier {
            tier,
            model: model.map(str::to_owned),
        })
        .await
    }

    /// Returns the mode switched to.
    pub async fn next_mode(&self) -> Result<String> {
        self.0
            .text(Request::Settings(SettingsRequest::NextMode))
            .await
    }

    pub async fn mode(&self, name: &str) -> Result<()> {
        self.done(SettingsRequest::Mode(name.to_owned())).await
    }

    /// The page to open in the browser to sign in to a plugin's kind of provider.
    pub async fn sign_in(&self, kind: &str) -> Result<String> {
        let request = SettingsRequest::SignIn {
            kind: kind.to_owned(),
        };
        self.0.text(Request::Settings(request)).await
    }

    /// Saves a provider and returns the name it was saved under.
    pub async fn connect(
        &self,
        kind: ProviderType,
        name: Option<String>,
        base_url: String,
        api_key: Option<String>,
    ) -> Result<String> {
        let api_key = api_key.map(Secret);
        let request = SettingsRequest::Connect {
            kind,
            name,
            base_url,
            api_key,
        };
        self.0.text(Request::Settings(request)).await
    }

    /// Forgets a provider; refused while its model is the chosen one.
    pub async fn remove_provider(&self, name: &str) -> Result<()> {
        let name = name.to_owned();
        self.done(SettingsRequest::RemoveProvider { name }).await
    }

    /// Switches a saved provider on or off; off is refused while its model is the chosen one.
    pub async fn provider_enabled(&self, name: &str, enabled: bool) -> Result<()> {
        let name = name.to_owned();
        self.done(SettingsRequest::ProviderEnabled { name, enabled })
            .await
    }

    /// The titles of the chats whose own model runs on provider `name`.
    pub async fn provider_chats(&self, name: &str) -> Result<Vec<String>> {
        let name = name.to_owned();
        match self
            .0
            .call(Request::Settings(SettingsRequest::ProviderChats { name }))
            .await?
        {
            Response::Names(names) => Ok(names),
            other => Err(unexpected(other)),
        }
    }

    /// Hides models of a saved provider from the model menus, or shows them again.
    pub async fn models_hidden(
        &self,
        provider: &str,
        models: Vec<String>,
        hidden: bool,
    ) -> Result<()> {
        let provider = provider.to_owned();
        self.done(SettingsRequest::ModelsHidden {
            provider,
            models,
            hidden,
        })
        .await
    }

    /// Asks a provider whether it answers; nothing is saved.
    pub async fn check_provider(
        &self,
        target: dusk_protocol::client::ProviderTarget,
    ) -> Result<dusk_protocol::model::ProviderStatus> {
        let request = SettingsRequest::CheckProvider(target);
        match self.0.call(Request::Settings(request)).await? {
            Response::Provider(status) => Ok(status),
            other => Err(unexpected(other)),
        }
    }

    /// Builds a saved provider's connection anew, with a new key when given, and checks it.
    pub async fn reconnect_provider(
        &self,
        name: &str,
        api_key: Option<&str>,
    ) -> Result<dusk_protocol::model::ProviderStatus> {
        let request = SettingsRequest::ReconnectProvider {
            name: name.to_owned(),
            api_key: api_key.map(|key| Secret(key.to_owned())),
        };
        match self.0.call(Request::Settings(request)).await? {
            Response::Provider(status) => Ok(status),
            other => Err(unexpected(other)),
        }
    }

    /// Forgets every provider and the chosen model.
    pub async fn remove_all_providers(&self) -> Result<()> {
        self.done(SettingsRequest::RemoveAllProviders).await
    }

    /// Keeps the Hugging Face token in the system keychain.
    pub async fn set_secret(&self, name: &str, value: &str) -> Result<()> {
        let request = SettingsRequest::SetSecret {
            name: name.to_owned(),
            value: Secret(value.to_owned()),
        };
        self.done(request).await
    }

    /// Saves the speech servers; their keys go through `set_secret`.
    pub async fn set_voice(&self, voice: dusk_protocol::config::VoiceSettings) -> Result<()> {
        self.done(SettingsRequest::Voice(voice)).await
    }

    pub async fn delete_secret(&self, name: &str) -> Result<()> {
        let name = name.to_owned();
        self.done(SettingsRequest::DeleteSecret { name }).await
    }

    pub async fn plugin_enabled(&self, name: &str, enabled: bool) -> Result<()> {
        let name = name.to_owned();
        self.done(SettingsRequest::PluginEnabled { name, enabled })
            .await
    }

    /// Chooses the plugin a contract goes to for one host.
    pub async fn contract_plugin(&self, contract: &str, host: &str, plugin: &str) -> Result<()> {
        self.done(SettingsRequest::SetContractPlugin {
            contract: contract.to_owned(),
            host: host.to_owned(),
            plugin: plugin.to_owned(),
        })
        .await
    }

    /// Kept for this run only, never written to the config file.
    /// Sets a setting the plugin's manifest describes, or clears it with none.
    pub async fn plugin_setting(&self, plugin: &str, key: &str, value: Option<&str>) -> Result<()> {
        let (plugin, key) = (plugin.to_owned(), key.to_owned());
        let value = value.map(str::to_owned);
        self.done(SettingsRequest::PluginSetting { plugin, key, value })
            .await
    }

    pub async fn plugin_secret(&self, plugin: &str, key: &str, value: &str) -> Result<()> {
        let (plugin, key) = (plugin.to_owned(), key.to_owned());
        let value = Secret(value.to_owned());
        self.done(SettingsRequest::PluginSecret { plugin, key, value })
            .await
    }

    async fn number(&self, request: SettingsRequest) -> Result<u64> {
        match self.0.call(Request::Settings(request)).await? {
            Response::Number(number) => Ok(number),
            other => Err(unexpected(other)),
        }
    }

    async fn done(&self, request: SettingsRequest) -> Result<()> {
        self.0.done(Request::Settings(request)).await
    }
}
