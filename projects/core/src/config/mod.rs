//! The settings in `config.yml`: providers, MCP servers, plugins, what threads record
//! and which tools and skills are on.
//! `LiveConfig` keeps the current copy in memory and writes changes back. `file` is the
//! file as a whole, `section` each of its sections.

mod file;
pub mod live;
mod section;

use self::section::{contracts, mcp, plugins, providers, sections, workshop};

pub use contracts::Contracts;
pub use dusk_protocol::config::{Arbiter, ContextPolicy, UNKNOWN_WINDOW, VersionControl};
pub use dusk_protocol::model::Effort;
pub use file::Config;
pub use mcp::{
    HttpServerConfig, McpServerConfig, StdioServerConfig, mcp_server_yaml, parse_mcp_server,
};
pub use plugins::{Allowed, Plugged, PluginConfig};
pub use providers::{ApiKey, BalanceApi, Price, ProviderConfig, ProviderKind, ProviderType};
pub use sections::{
    Appearance, ApprovalPolicy, CoreSection, DEFAULT_MODEL_TIMEOUT_SECONDS, Limits, Logging,
    Memory, RecordMode, Team, ThreadConfig, WorkHistory, clamp_auto_compact_percent,
};
pub use workshop::{Mirror, Workshop, is_word};
