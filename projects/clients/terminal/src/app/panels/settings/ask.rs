//! What the later pages of the settings ask of the session: the defaults of new chats,
//! the arbiter, the secrets, the web server, the store sources and the profile.

use dusk_protocol::config::{ModelTier, Profile};

/// One request of the settings panel. It has no `Debug`, so a secret it carries is
/// never printed by accident.
pub enum SettingsAsk {
    /// The mode the chat takes, by name.
    Mode(String),
    /// The model new chats start with; an open chat keeps its own.
    DefaultModel(String),
    /// The effort new chats start with, as the core names it.
    DefaultEffort(String),
    /// A subagent tier's model; `None` answers on the chat's.
    Tier(ModelTier, Option<String>),
    /// Reads the providers' models into the open picker.
    LoadModels,
    /// Auto mode's arbiter: `None` model judges on the chat's, `None` prompt keeps the
    /// built-in one.
    Arbiter {
        model: Option<String>,
        prompt: Option<String>,
    },
    /// Keeps a secret in the keychain. The value goes to the core and nowhere else.
    SetSecret {
        name: String,
        value: String,
    },
    DeleteSecret(String),
    /// Reads a store source's list without adding it.
    ProbeSource {
        url: String,
        key: String,
    },
    AddSource {
        url: String,
        key: String,
    },
    RemoveSource(String),
    /// Starts (`true`) or stops the web server of this process.
    Web(bool),
    ClearLogs,
    RemoveAllProviders,
    /// The profile with the files' send marks as they are now.
    SaveProfile(Profile),
    DeleteSnippet(String),
}
