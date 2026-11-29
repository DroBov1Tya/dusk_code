//! What the settings change.

use serde::{Deserialize, Serialize};

use crate::client::Secret;
use crate::config::{
    ApprovalPolicy, Arbiter, ContextPolicy, ModelTier, ProviderKind, VoiceSettings,
};
/// What `/settings` changes.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettingsRequest {
    /// Answers with the input limit it gives.
    ContextPolicy(ContextPolicy),
    MaxAgentsAtWork(usize),
    /// Answers with the minutes saved, after the config's bounds.
    IdleScreenMinutes(u32),
    /// Answers with the seconds saved, after the config's bounds.
    ModelTimeout(u32),
    /// Answers with the tries saved, after the config's bounds.
    MaxAttempts(u32),
    /// The share of the input limit, in percent, at which a chat's context is compacted.
    /// Answers with the percent saved, after the bounds of 60 to 80.
    AutoCompactPercent(u64),
    MemoryChars(usize),
    /// Answers with the characters saved, after the config's bounds.
    WorkHistoryChars(usize),
    Switch {
        switch: Switch,
        on: bool,
    },
    /// The version control branch prefix; empty adds none.
    BranchPrefix(String),
    /// How auto mode's arbiter judges; empty fields go back to the defaults.
    Arbiter(Arbiter),
    /// Chooses the model of a subagent tier as `provider/model` of a connected provider;
    /// `None` unsets it, which is the asking chat's model. New chats keep their model.
    ModelTier {
        tier: ModelTier,
        model: Option<String>,
    },
    /// Answers with the mode switched to.
    NextMode,
    /// Switches to the mode of this name.
    Mode(String),
    /// Saves a provider; a model is chosen with `/model`.
    Connect {
        kind: ProviderKind,
        name: Option<String>,
        base_url: String,
        api_key: Option<Secret>,
    },
    /// Starts a sign-in with a ChatGPT account. Answers with the page to open in the
    /// browser; the status tells how it ends.
    SignInChatGpt,
    /// Asks a provider for its models and balance, to see whether it answers; nothing is
    /// saved. Answers with `Response::Provider`.
    CheckProvider(ProviderTarget),
    /// Rebuilds a saved provider's connection, with a new key when one is given, and checks
    /// it. Answers with `Response::Provider`.
    ReconnectProvider {
        name: String,
        api_key: Option<Secret>,
    },
    /// Forgets a provider. Refused while its model is the chosen one.
    RemoveProvider {
        name: String,
    },
    /// Switches a saved provider on or off; its key stays. Off is refused while its model
    /// is the chosen one.
    ProviderEnabled {
        name: String,
        enabled: bool,
    },
    /// The titles of the chats whose own model runs on a provider, for a client to warn
    /// before it removes or switches the provider off: they move to the last chosen model.
    /// Answers with `Response::Names`.
    ProviderChats {
        name: String,
    },
    /// Hides models of a saved provider from the model menus, or shows them again. A
    /// hidden model stays usable where it is already chosen.
    ModelsHidden {
        provider: String,
        models: Vec<String>,
        hidden: bool,
    },
    /// Forgets every provider and the chosen model.
    RemoveAllProviders,
    /// Keeps a secret in the system keychain; only the names the core knows are taken.
    SetSecret {
        name: String,
        value: Secret,
    },
    DeleteSecret {
        name: String,
    },
    /// Saves the speech servers; their keys go through `SetSecret`.
    Voice(VoiceSettings),
    PluginEnabled {
        name: String,
        enabled: bool,
    },
    /// Chooses the plugin a contract goes to for one host.
    SetContractPlugin {
        contract: String,
        host: String,
        plugin: String,
    },
    /// Kept in memory for this run only, never in the config file.
    PluginSecret {
        plugin: String,
        key: String,
        value: Secret,
    },
}

/// What a switch in the settings turns on or off.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Switch {
    Agent(String),
    Tool(String),
    Skill(String),
    /// A skill pack, by `SkillPack::name`; off hides all its skills.
    SkillPack(String),
    Mcp(String),
    Memory,
    WorkHistory,
    DevChannel,
    /// On sets the policy, off goes back to asking.
    Approvals(ApprovalPolicy),
    Logging,
    /// Whether clients notify at all.
    Notifications,
    /// Whether notifications ring the terminal bell.
    SoundNotifications,
    /// Whether the core compacts a chat's context on its own as it fills up.
    AutoCompact,
}

/// Which provider a check asks: one typed in a form and not saved yet, or a saved one.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderTarget {
    New {
        kind: ProviderKind,
        base_url: String,
        api_key: Option<Secret>,
    },
    Saved {
        name: String,
    },
}
