//! What the settings change.

use serde::{Deserialize, Serialize};

use crate::client::Secret;
use crate::config::{
    ApprovalPolicy, Arbiter, ContextPolicy, ModelTier, ProviderType, VoiceSettings,
};
/// What `/settings` changes.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettingsRequest {
    /// Answers with the input limit it gives.
    ContextPolicy(ContextPolicy),
    /// Brought within `config::bounds`, as every number below.
    MaxAgentsAtWork(usize),
    /// Answers with the minutes saved, after the bounds.
    IdleScreenMinutes(u32),
    /// Answers with the seconds saved, after the bounds.
    ModelTimeout(u32),
    /// Answers with the tries saved, after the bounds.
    MaxAttempts(u32),
    /// The share of the input limit, in percent, at which a chat's context is compacted.
    /// Answers with the percent saved, after the bounds of 60 to 80.
    AutoCompactPercent(u64),
    MemoryChars(usize),
    /// Answers with the characters saved, after the bounds.
    WorkHistoryChars(usize),
    /// Members of one team at work at once. Answers with the number saved, after the bounds.
    TeamAtOnce(u32),
    /// Characters a task's text, its acceptance or its brief may take in a team's plan
    /// (`limits.plan_text_chars`). Answers with the number saved, after the bounds.
    PlanTextChars(u32),
    /// Seconds within which a turn a restart cut off goes on by itself. Answers with the
    /// seconds saved, after the bounds.
    ResumeWithinSeconds(u32),
    /// Turns whose tool outputs stay whole while old ones are dropped
    /// (`limits.drop_keep_turns`). Answers with the number saved, after the bounds.
    DropKeepTurns(u32),
    /// Deletes the log files. Answers with the bytes freed.
    ClearLogs,
    /// Removes these keys of `config.yml`, each a `SettingRow` key, so each takes its
    /// default again. Providers, secrets and memory are kept.
    Reset(Vec<String>),
    /// Sets one key of `config.yml`, as a dotted path, to a value written as in the file.
    /// Refused unless the file still loads with it. Answers with the value saved.
    Config {
        key: String,
        value: String,
    },
    Switch {
        switch: Switch,
        on: bool,
    },
    /// The version control branch prefix; empty adds none.
    BranchPrefix(String),
    /// Sets the whole group of safety settings a preset names, in one save. Balanced
    /// takes Sandbox while a plugin confines commands and Auto without one.
    Preset(crate::config::Preset),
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
        kind: ProviderType,
        name: Option<String>,
        base_url: String,
        api_key: Option<Secret>,
    },
    /// Starts the sign-in of a plugin's kind of provider, by the kind's id. Answers with
    /// the page to open in the browser; the status tells how it ends.
    SignIn {
        kind: String,
    },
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
    /// Sets a setting the plugin's manifest describes (`PluginInfo::fields`), or clears it
    /// back to its default with none; the value must fit the field's kind.
    PluginSetting {
        plugin: String,
        key: String,
        value: Option<String>,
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
    /// Whether a turn whose provider cannot serve it now waits and goes on by itself.
    WaitForProvider,
    /// Whether the files a command changes are recorded.
    RecordChanges,
    /// Whether the agent is asked to propose a fix to a skill the user corrected it on.
    SkillNudges,
    /// Whether teams run at all.
    Teams,
    /// Whether a chat keeps the model's reasoning and tool calls; off keeps the answers.
    RecordReasoning,
    /// Whether clients hide the keys and tokens found in a chat's text until clicked.
    HideKeys,
    /// One of the switches that keep a chat's context small.
    Saver(Saver),
}

/// A switch that keeps the context a chat sends small, each a key of `limits`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Saver {
    /// `drop_old_outputs`: earlier turns' tool outputs go as stubs once the user writes.
    DropOldOutputs,
    /// `stub_results`: old long results go as stubs when that pays for the cache.
    StubResults,
    /// `shape_output`: known commands' output is sent without passing tests and progress.
    ShapeOutput,
    /// `compact_early`: compacts between turns past 60% of the input limit.
    CompactEarly,
    /// `stable_prefix`: tool descriptions stay fixed until the next compaction.
    StablePrefix,
}

/// Which provider a check asks: one typed in a form and not saved yet, or a saved one.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderTarget {
    New {
        kind: ProviderType,
        base_url: String,
        api_key: Option<Secret>,
    },
    Saved {
        name: String,
    },
}
