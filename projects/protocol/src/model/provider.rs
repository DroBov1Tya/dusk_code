//! The models a provider offers.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::model::ProviderErrorKind;

/// A configured provider as a check found it: its models, or why it did not answer.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderStatus {
    pub name: String,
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

/// The rate limits of a provider account, as its last answer reported them.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateLimits {
    pub requests: Option<RateLimit>,
    pub tokens: Option<RateLimit>,
    /// A subscription's usage windows, such as ChatGPT's five hours and week, by the
    /// share used; empty for a provider that counts requests and tokens.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plan: Vec<PlanWindow>,
}

/// One usage window of a subscription: how long it is and how much of it is used.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanWindow {
    /// How long the window is, in minutes; none when the provider did not say.
    pub minutes: Option<u64>,
    /// From 0 to 100.
    pub used_percent: u8,
    /// Seconds until it is empty again, counted when the status was made.
    pub resets_in: Option<u64>,
}

impl PlanWindow {
    /// The window's name from its length, as the clients title it: "5-hour limit",
    /// "Weekly"; the provider gives no other.
    pub fn name(&self) -> String {
        match self.minutes {
            Some(0) | None => "Plan limit".into(),
            Some(300) => "5-hour limit".into(),
            Some(10_080) => "Weekly".into(),
            Some(m) if m.is_multiple_of(1440) => format!("{}-day limit", m / 1440),
            Some(m) if m.is_multiple_of(60) => format!("{}-hour limit", m / 60),
            Some(m) => format!("{m}-minute limit"),
        }
    }
}

/// One limit: how much the account may use in the provider's period, and what is left.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateLimit {
    pub limit: u64,
    pub remaining: u64,
    /// Seconds until it is full again, counted when the status was made; none when it
    /// is full or the provider did not say.
    pub resets_in: Option<u64>,
}

impl RateLimits {
    /// The largest share used of any limit, from 0 to 1; none when no limit has a size.
    pub fn used(&self) -> Option<f32> {
        let counted = [&self.requests, &self.tokens]
            .into_iter()
            .flatten()
            .filter(|window| window.limit > 0)
            .map(|window| 1. - window.remaining as f32 / window.limit as f32);
        let plan = self
            .plan
            .iter()
            .map(|window| f32::from(window.used_percent) / 100.);
        counted
            .chain(plan)
            .map(|share| share.clamp(0., 1.))
            .reduce(f32::max)
    }

    /// As every client says it: "4 812 of 5 000 requests, 780k of 800k tokens, resets in 12s".
    pub fn text(&self) -> String {
        let windows = [(&self.requests, "requests"), (&self.tokens, "tokens")];
        let mut parts: Vec<String> = windows
            .iter()
            .filter_map(|(window, what)| Some((window.as_ref()?, what)))
            .map(|(window, what)| {
                let (left, limit) = (count(window.remaining), count(window.limit));
                format!("{left} of {limit} {what}")
            })
            .collect();
        // One time for the line: when the slower of the two is full again.
        let resets_in = windows
            .iter()
            .filter_map(|(window, _)| window.as_ref()?.resets_in)
            .max();
        if let Some(seconds) = resets_in {
            let wait = crate::thread::duration_words_secs(seconds);
            parts.push(format!("resets in {wait}"));
        }
        for window in &self.plan {
            let size = window.minutes.map_or_else(
                || "plan".to_owned(),
                |minutes| format!("{} plan", span(minutes)),
            );
            let mut part = format!("{}% of the {size} limit used", window.used_percent);
            if let Some(seconds) = window.resets_in {
                let wait = crate::thread::duration_words_secs(seconds);
                part.push_str(&format!(" (resets in {wait})"));
            }
            parts.push(part);
        }
        parts.join(", ")
    }
}

/// A window's length as a plan names it: `5h`, `7d`, `90m`.
fn span(minutes: u64) -> String {
    match minutes {
        0..60 => format!("{minutes}m"),
        _ if minutes.is_multiple_of(1440) => format!("{}d", minutes / 1440),
        _ if minutes.is_multiple_of(60) => format!("{}h", minutes / 60),
        _ => format!("{}h {}m", minutes / 60, minutes % 60),
    }
}

/// Exact with the thousands apart up to 9 999, then `780k`, `1.5M`.
fn count(number: u64) -> String {
    let tenths = |unit: u64| {
        let tenths = number / (unit / 10);
        match tenths % 10 {
            0 => (tenths / 10).to_string(),
            rest => format!("{}.{rest}", tenths / 10),
        }
    };
    match number {
        0..1_000 => number.to_string(),
        1_000..10_000 => format!("{} {:03}", number / 1_000, number % 1_000),
        10_000..1_000_000 => format!("{}k", tenths(1_000)),
        _ => format!("{}M", tenths(1_000_000)),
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
    fn limits_read_as_one_line() {
        let window = |limit, remaining, resets_in| {
            Some(RateLimit {
                limit,
                remaining,
                resets_in,
            })
        };
        let both = RateLimits {
            requests: window(5_000, 4_812, Some(1)),
            tokens: window(800_000, 780_000, Some(12)),
            plan: Vec::new(),
        };
        assert_eq!(
            both.text(),
            "4 812 of 5 000 requests, 780k of 800k tokens, resets in 12s"
        );
        let tokens = RateLimits {
            requests: None,
            tokens: window(u64::MAX, 1_540_000, None),
            plan: Vec::new(),
        };
        assert_eq!(tokens.text(), "1.5M of 18446744073709.5M tokens");
        let plan = RateLimits {
            requests: None,
            tokens: None,
            plan: vec![
                PlanWindow {
                    minutes: Some(300),
                    used_percent: 5,
                    resets_in: Some(7_800),
                },
                PlanWindow {
                    minutes: Some(10_080),
                    used_percent: 40,
                    resets_in: None,
                },
            ],
        };
        assert_eq!(
            plan.text(),
            "5% of the 5h plan limit used (resets in 2h 10m), 40% of the 7d plan limit used"
        );
        assert_eq!(plan.used(), Some(0.4));
        let names: Vec<String> = [
            Some(300),
            Some(10_080),
            Some(2_880),
            Some(120),
            Some(90),
            None,
            Some(0),
        ]
        .into_iter()
        .map(|minutes| {
            PlanWindow {
                minutes,
                used_percent: 0,
                resets_in: None,
            }
            .name()
        })
        .collect();
        assert_eq!(
            names,
            [
                "5-hour limit",
                "Weekly",
                "2-day limit",
                "2-hour limit",
                "90-minute limit",
                "Plan limit",
                "Plan limit"
            ]
        );
        // A status saved by an older core has no limits.
        let old: ProviderStatus =
            serde_json::from_str(r#"{"name":"a","models":{"Ok":[]}}"#).unwrap();
        assert_eq!(old.limits, None);
    }
}
