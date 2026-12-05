//! How every client names and follows a tool call: what the call is doing in words, and
//! the tools that change a file directly.

mod edit;
mod phrase;

pub use edit::{EDIT_FILE, WRITE_FILE, is_edit_tool, streamed_path, streamed_string};
pub use phrase::{is_agent_tool, phrase};
