//! The kinds of provider: the APIs the core speaks, and the kinds plugins bring.

use serde::{Deserialize, Serialize};

/// An API the core speaks to a model server.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderKind {
    /// Chat Completions, as OpenAI defined it and most servers speak it.
    #[default]
    #[serde(rename = "openai_compatible")]
    OpenAiCompatible,
    /// The Responses API, as OpenAI defined it.
    #[serde(rename = "responses")]
    Responses,
    /// The Anthropic Messages API.
    #[serde(rename = "anthropic")]
    Anthropic,
    /// The Google AI Gemini API.
    #[serde(rename = "google")]
    Google,
}

impl ProviderKind {
    /// The names a plugin's kind may not take.
    pub const NAMES: [&str; 4] = ["openai_compatible", "responses", "anthropic", "google"];

    /// The provider's own API, for a form to fill in; none for a custom one.
    pub fn base_url(self) -> Option<&'static str> {
        match self {
            Self::OpenAiCompatible | Self::Responses => None,
            Self::Anthropic => Some("https://api.anthropic.com/v1"),
            Self::Google => Some("https://generativelanguage.googleapis.com/v1beta"),
        }
    }
}

/// What a provider's `kind:` names: an API the core speaks, or a kind a plugin brings,
/// by the kind's id in the plugin's manifest.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ProviderType {
    Builtin(ProviderKind),
    Plugin(String),
}

impl Default for ProviderType {
    fn default() -> Self {
        Self::Builtin(ProviderKind::default())
    }
}

impl From<ProviderKind> for ProviderType {
    fn from(kind: ProviderKind) -> Self {
        Self::Builtin(kind)
    }
}

impl ProviderType {
    /// The kind's name as `config.yml` writes it.
    pub fn name(&self) -> String {
        match self {
            Self::Builtin(kind) => serde_json::to_value(kind)
                .ok()
                .and_then(|name| name.as_str().map(str::to_owned))
                .unwrap_or_default(),
            Self::Plugin(id) => id.clone(),
        }
    }
}

/// Kinds that were built in once and are now brought by a plugin of the Workshop: the
/// kind's id, the plugin and its title, and what the kind was used for.
pub const MOVED_KINDS: [(&str, &str, &str, &str); 2] = [
    ("chatgpt", "openai", "OpenAI", "your ChatGPT account"),
    ("openai", "openai", "OpenAI", "your OpenAI API key"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_builtin_name_reads_as_the_api_and_any_other_as_a_plugins_kind() {
        let read = |name: &str| serde_json::from_value::<ProviderType>(name.into()).unwrap();
        assert_eq!(
            read("anthropic"),
            ProviderType::Builtin(ProviderKind::Anthropic)
        );
        assert_eq!(read("chatgpt"), ProviderType::Plugin("chatgpt".into()));
        assert_eq!(read("chatgpt").name(), "chatgpt");
        assert_eq!(read("responses").name(), "responses");
        assert_eq!(
            serde_json::to_value(ProviderType::Plugin("chatgpt".into())).unwrap(),
            "chatgpt"
        );
    }
}
