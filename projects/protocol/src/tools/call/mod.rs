//! How every client names and follows a tool call: what the call is doing in words, and
//! the tools that change a file directly, and the server of an MCP server's tool.

mod edit;
mod mcp;
mod phrase;

pub use edit::{EDIT_FILE, WRITE_FILE, is_edit_tool};
pub use mcp::{MCP_SEPARATOR, mcp_call};
pub use phrase::{is_agent_tool, phrase};
