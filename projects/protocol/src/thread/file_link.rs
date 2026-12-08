//! A path an agent wrote in a chat, as the core found it on disk: the core resolves it
//! against the chat's folders (`ThreadRequest::ResolvePath`), so every client opens the
//! same file and shows the same full path.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedPath {
    /// The path as it was written, its line and trailing prose cut.
    pub written: String,
    /// The file or folder in full; `None` when nothing is there.
    pub path: Option<PathBuf>,
    /// The chat's folder it was found under; `None` for an absolute or `~/` path.
    pub base: Option<PathBuf>,
    /// From `:42`, `:42:7` or `#L42`.
    pub line: Option<u32>,
    pub column: Option<u32>,
    /// The chat's folders a relative path was looked for in, in order.
    pub looked_in: Vec<PathBuf>,
}

impl ResolvedPath {
    /// What a client says when nothing is there.
    pub fn not_found(&self) -> String {
        let looked: Vec<String> = self
            .looked_in
            .iter()
            .map(|dir| dir.display().to_string())
            .collect();
        match looked.is_empty() {
            true => format!("File not found: {}", self.written),
            false => format!(
                "File not found: {} (looked in {})",
                self.written,
                looked.join(", ")
            ),
        }
    }
}
