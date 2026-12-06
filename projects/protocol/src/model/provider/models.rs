//! The models a provider offers.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::{
    config::ProviderKind,
    model::{ProviderErrorKind, RateLimits},
};

/// A configured provider as a check found it: its models, or why it did not answer.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderStatus {
    pub name: String,
    /// The kind of API it speaks, which says what its models take, such as the levels of
    /// effort; an older core that does not tell it reads as the default.
    #[serde(default)]
    pub kind: ProviderKind,
    pub models: Result<Vec<Model>, String>,
    /// What is left on the account; none when the provider does not tell it.
    #[serde(default)]
    pub balance: Option<Result<Balance, String>>,
    /// The rate limits its last answer reported; none when it reported nothing.
    #[serde(default)]
    pub limits: Option<RateLimits>,
    /// Off: the provider is kept with its key but not asked, so `models` is empty.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Why `models` failed, when the core can tell; the text there says it in full.
    #[serde(default)]
    pub failure: Option<CheckFailure>,
    /// Model IDs the user hid from the model menus; the settings still list them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
}

/// What kind of failure a provider check met, so a client can say it plainly.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckFailure {
    /// No connection, or no answer in time.
    Unreachable,
    /// HTTP 401 or 403: the key was refused.
    Refused,
    /// An answer, but not a model list of the OpenAI API.
    NotCompatible,
}

impl ProviderStatus {
    /// Whether the user hid this model ID from the model menus.
    pub fn is_hidden(&self, model: &str) -> bool {
        self.hidden.iter().any(|id| id == model)
    }

    /// A provider that is switched off: not asked, with nothing to offer.
    pub fn disabled(name: String) -> Self {
        Self {
            name,
            kind: ProviderKind::default(),
            models: Ok(Vec::new()),
            balance: None,
            limits: None,
            enabled: false,
            failure: None,
            hidden: Vec::new(),
        }
    }
}

fn yes() -> bool {
    true
}

/// What a client tells the user when removing or switching off provider `provider` moves
/// `chats`, the chats whose own model runs on it, to the last chosen model; `None` when
/// no chat runs on it.
pub fn chats_moved_note(provider: &str, chats: &[String]) -> Option<String> {
    match chats {
        [] => None,
        [chat] => Some(format!(
            "The chat \"{chat}\" runs on {provider}; it will move to the last chosen model."
        )),
        _ => Some(format!(
            "{} chats run on {provider}; they will move to the last chosen model.",
            chats.len()
        )),
    }
}

/// How a configured provider's calls went, as the turns that used it since the core
/// started found. Every field holds until the provider turns healthy or failing or fails
/// for another reason, so the status is not sent again on every call.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderHealth {
    pub name: String,
    pub calls: CallHealth,
}

/// Whether a provider's calls are answered. Times are Unix milliseconds.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CallHealth {
    /// Its newest call was answered, and every one since `since`.
    Answering { since: i64 },
    /// Its calls fail with `kind`, the first of them at `since`; `last_answered` is when
    /// one was answered before, if any was since the core started.
    Failing {
        kind: ProviderErrorKind,
        since: i64,
        last_answered: Option<i64>,
    },
}

impl CallHealth {
    /// "answering", or how it fails and for how long: "Provider unreachable, since 3m 0s
    /// ago". `now` is in the unit of `since`.
    pub fn text(&self, now: i64) -> String {
        match self {
            Self::Answering { .. } => "answering".to_owned(),
            Self::Failing { kind, since, .. } => format!(
                "{}, since {} ago",
                kind.label(),
                crate::thread::duration_words(now.saturating_sub(*since))
            ),
        }
    }
}

/// Money left on a provider account, as the provider wrote it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Balance {
    /// A decimal number; none when the key has no spending limit.
    pub left: Option<String>,
    /// Such as `USD` or `CNY`.
    pub currency: String,
}

impl Balance {
    pub fn text(&self) -> String {
        match &self.left {
            Some(left) => format!("{left} {}", self.currency),
            None => "no limit".into(),
        }
    }
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    /// Maximum input tokens, when the provider's catalogue reports it.
    pub context_window: Option<u64>,
    /// Maximum output tokens of one call, when the catalogue reports it.
    pub max_output: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_names_one_chat_and_counts_more() {
        assert_eq!(chats_moved_note("qwen", &[]), None);
        let one = chats_moved_note("qwen", &["Fix the build".into()]).unwrap();
        assert!(one.contains("\"Fix the build\"") && one.contains("qwen"));
        let two = chats_moved_note("qwen", &["a".into(), "b".into()]).unwrap();
        assert!(two.starts_with("2 chats"));
    }

    #[test]
    fn health_reads_as_answering_or_how_it_fails() {
        let answering = CallHealth::Answering { since: 0 };
        assert_eq!(answering.text(500_000), "answering");
        let failing = CallHealth::Failing {
            kind: ProviderErrorKind::Overloaded,
            since: 1_000,
            last_answered: None,
        };
        assert_eq!(
            failing.text(181_000),
            "Provider overloaded, since 3m 0s ago"
        );
    }

    #[test]
    fn a_status_from_an_older_core_has_no_limits() {
        let old: ProviderStatus =
            serde_json::from_str(r#"{"name":"a","models":{"Ok":[]}}"#).unwrap();
        assert_eq!(old.limits, None);
    }
}
