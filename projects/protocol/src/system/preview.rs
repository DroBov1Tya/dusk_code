//! What a web link's page says of itself, for its hover card: text only, never a picture
//! or a script of the page.

use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkPreview {
    /// The page's `<title>`, its spaces folded.
    pub title: String,
    /// Its `description` or `og:description`, its spaces folded.
    pub description: String,
}
