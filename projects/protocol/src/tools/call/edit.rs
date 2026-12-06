//! The tools that change a file directly, as every client names and follows them.

/// Replaces one exact piece of a file.
pub const EDIT_FILE: &str = "edit_file";
/// Writes a whole file.
pub const WRITE_FILE: &str = "write_file";

/// Whether `tool` changes a file directly, so a client shows what it writes.
pub fn is_edit_tool(tool: &str) -> bool {
    matches!(tool, EDIT_FILE | WRITE_FILE)
}
