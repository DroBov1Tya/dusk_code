//! What the user configures: policies, memory, providers, secrets, speech, MCP servers, plugins
//! and the profile.
//!
//! - `settings`: the settings window, its pages and rows;
//! - `preset`: the safety settings as one choice;
//! - `provider`: provider kinds, secrets and model tiers;
//! - `voice`: speech endpoints and local speech models;
//! - `extension`: MCP servers and plugins found at runtime;
//! - `bounds`: the bounds of the numeric settings;
//! - `time_format`: how the clients write when a message was sent.

mod arbiter;
pub mod bounds;
mod extension;
mod memory;
mod mention;
mod policy;
mod preset;
mod provider;
mod settings;
mod time_format;
mod version_control;
mod voice;

pub use arbiter::{Arbiter, MAX_ARBITER_PROMPT_CHARS};
pub use extension::{
    AddedFrom, FieldKind, McpInfo, McpState, McpStatus, McpToolInfo, PluginField, PluginInfo,
};
pub use memory::{Memory, WorkHistory, default_memory_chars, yes};
pub use mention::{MAX_NAME_CHARS, ME, Profile, ProfileFile, Snippet, find, is_name, is_name_char};
pub use policy::{ApprovalPolicy, ContextPolicy, ContextPreset, NO_SANDBOX, UNKNOWN_WINDOW};
pub use preset::{Preset, PresetSettings};
pub use provider::{
    HUGGINGFACE, MOVED_KINDS, ModelTier, ModelTiers, ProviderKind, ProviderType, RESERVED_NAME,
    RESERVED_NAME_WARNING, SecretInfo, SecretsInfo, TierState, TierStates, is_model_name,
    is_reserved_name,
};
pub use settings::{
    ModeInfo, SearchHit, SettingRow, Settings, SettingsGroup, SettingsPage, ToolInfo, ToolKind,
    search,
};
pub use time_format::{LocalTime, TimeFormat, full_date};
pub use version_control::VersionControl;
pub use voice::{
    LocalState, MAX_RECORDING_BYTES, MAX_SPEECH_CHARS, STT_KEY, SpeechKind, TTS_KEY, VoiceEndpoint,
    VoiceModel, VoiceModels, VoiceSettings,
};
