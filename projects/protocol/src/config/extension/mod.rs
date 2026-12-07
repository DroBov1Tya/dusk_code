//! What extends the core at runtime, as the settings list it: MCP servers and their tools,
//! and the plugins found.

mod mcp;
mod plugin;

pub use mcp::{AddedFrom, McpInfo, McpState, McpStatus, McpToolInfo};
pub use plugin::{FieldKind, PluginField, PluginInfo};
