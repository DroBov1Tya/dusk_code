//! What the next request of a thread carries, part by part.

use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextReport {
    /// The size of the next request, as the sidebar counts it.
    pub total: u64,
    pub limit: u64,
    pub sections: Vec<ContextSection>,
    /// What each source category contributed, largest first; empty when nothing was
    /// broken down.
    #[serde(default)]
    pub sources: Vec<ContextSource>,
    /// How many times the thread's context was compacted.
    #[serde(default)]
    pub compactions: u32,
    /// Estimated tokens each request carries less because old tool results are sent as
    /// stubs or command output shaped; zero when none was.
    #[serde(default)]
    pub saved_tokens: u64,
}

impl ContextReport {
    /// The line every client shows under its context numbers once something was saved.
    pub fn saved_line(&self) -> Option<String> {
        (self.saved_tokens > 0).then(|| {
            format!(
                "Saved about {} tokens in this chat",
                crate::thread::short_count(self.saved_tokens)
            )
        })
    }
}

/// One source category's share of the request; only categories with tokens are listed.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextSource {
    pub category: String,
    pub tokens: u64,
}

/// A part of the request; its tokens are estimated, the total may be the provider's.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextSection {
    pub name: String,
    pub tokens: u64,
    /// What it is made of, largest first.
    pub items: Vec<(String, u64)>,
    /// Per-item detail, where the section has it (skills, MCP tools); empty otherwise.
    #[serde(default)]
    pub details: Vec<ContextItemDetail>,
    /// Which source category the section's tokens belong to, for `sources`; empty for
    /// sections that only break down what another section already counted.
    #[serde(default)]
    pub category: String,
}

/// One item's share and how often it is used, so clients can show both.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextItemDetail {
    pub name: String,
    /// What it is: `skill` or `mcp tool`.
    pub kind: String,
    pub tokens: u64,
    /// Uses across all threads.
    pub uses_total: u64,
    /// Uses in the reported thread; zero when no thread was given.
    pub uses_in_chat: u64,
}
