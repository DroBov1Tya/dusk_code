//! The text of a catalog entry.

use serde::{Deserialize, Serialize};

/// A skill's or an agent's file as a client edits it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeText {
    pub name: String,
    /// The front matter fields with plain values, by name, such as `description` and
    /// `license`.
    pub metadata: Vec<(String, String)>,
    /// The whole file, front matter included.
    pub text: String,
    /// The other files of its folder, relative to it, such as `references/api.md`; a
    /// nested skill's or agent's folder is not among them.
    #[serde(default)]
    pub files: Vec<String>,
}
