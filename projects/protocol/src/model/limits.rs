//! What a provider account may still use: its limits per minute, and the usage windows of a
//! plan or key, such as five hours, a day or a week.

use serde::{Deserialize, Serialize};

use crate::thread::duration_words_secs;

/// The share used from which a window is drawn as a warning.
pub const WARN_PERCENT: u8 = 80;

/// The rate limits of a provider account, as its provider last reported them.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateLimits {
    pub requests: Option<RateLimit>,
    pub tokens: Option<RateLimit>,
    /// The usage windows of a subscription or key, such as ChatGPT's five hours and week
    /// or NanoGPT's day and week; empty for a provider that reports none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plan: Vec<PlanWindow>,
}

/// One usage window: which it is, how much of it is used and when it is empty again.
/// A part the provider does not tell is none, never guessed.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanWindow {
    /// How long the window is, in minutes; none when the provider did not say.
    pub minutes: Option<u64>,
    /// The share used, from 0 to 100.
    pub used_percent: u8,
    /// Seconds until it is empty again, counted when the status was made.
    pub resets_in: Option<u64>,
    /// Which window it is; none when only its length is known, which then names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<WindowKind>,
    /// What was used of how much, in the provider's unit; none when the provider gives
    /// only the share.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<WindowAmount>,
    /// Where the numbers came from; none from an older core.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<WindowSource>,
}

/// The window a provider names.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowKind {
    FiveHour,
    Daily,
    Weekly,
    Monthly,
    /// Another window, by the name the provider gives it.
    Other(String),
}

/// A window's use in the provider's own unit.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowAmount {
    pub used: u64,
    pub limit: u64,
    pub unit: UsageUnit,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageUnit {
    Requests,
    Tokens,
    Images,
    /// Money, in hundredths of a US dollar.
    UsdCents,
}

/// Where a window's numbers came from.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowSource {
    /// The provider's usage or key endpoint, asked when the provider is checked.
    Endpoint,
    /// The headers or stream events of ordinary answers.
    Headers,
}

impl PlanWindow {
    /// Which window it is: the one the provider named, else the one its length says.
    pub fn kind(&self) -> Option<WindowKind> {
        if let Some(kind) = &self.kind {
            return Some(kind.clone());
        }
        match self.minutes? {
            300 => Some(WindowKind::FiveHour),
            1_440 => Some(WindowKind::Daily),
            10_080 => Some(WindowKind::Weekly),
            _ => None,
        }
    }

    /// The window's title, as the clients show it: "5-hour limit", "Weekly",
    /// "Daily limit (images)".
    pub fn name(&self) -> String {
        let name = match (self.kind(), self.minutes) {
            (Some(WindowKind::FiveHour), _) => "5-hour limit".into(),
            (Some(WindowKind::Daily), _) => "Daily limit".into(),
            (Some(WindowKind::Weekly), _) => "Weekly".into(),
            (Some(WindowKind::Monthly), _) => "Monthly limit".into(),
            (Some(WindowKind::Other(name)), _) => name,
            (None, Some(0) | None) => "Plan limit".into(),
            (None, Some(m)) if m.is_multiple_of(1440) => format!("{}-day limit", m / 1440),
            (None, Some(m)) if m.is_multiple_of(60) => format!("{}-hour limit", m / 60),
            (None, Some(m)) => format!("{m}-minute limit"),
        };
        match self.unit() {
            Some(UsageUnit::Images) => format!("{name} (images)"),
            _ => name,
        }
    }

    /// The window in a word or two, for a line of several: "5h", "week", "day images".
    pub fn short(&self) -> String {
        let short = match (self.kind(), self.minutes) {
            (Some(WindowKind::FiveHour), _) => "5h".into(),
            (Some(WindowKind::Daily), _) => "day".into(),
            (Some(WindowKind::Weekly), _) => "week".into(),
            (Some(WindowKind::Monthly), _) => "month".into(),
            (Some(WindowKind::Other(name)), _) => name,
            (None, Some(minutes)) if minutes > 0 => span(minutes),
            (None, _) => "plan".into(),
        };
        match self.unit() {
            Some(UsageUnit::Images) => format!("{short} images"),
            _ => short,
        }
    }

    /// "5h 62% · resets in 2h 10m", or "week 31%" when the provider gave no reset.
    pub fn compact(&self) -> String {
        let mut text = format!("{} {}%", self.short(), self.used_percent.min(100));
        if let Some(seconds) = self.resets_in {
            text.push_str(&format!(" \u{00B7} resets in {}", reset_words(seconds)));
        }
        text
    }

    /// What was used of how much: "250k of 1M tokens", "$93.46 of $500.00"; none when the
    /// provider gave only the share.
    pub fn amount_text(&self) -> Option<String> {
        let amount = self.amount?;
        Some(match amount.unit {
            UsageUnit::UsdCents => format!("{} of {}", usd(amount.used), usd(amount.limit)),
            unit => {
                let what = match unit {
                    UsageUnit::Requests => "requests",
                    UsageUnit::Tokens => "tokens",
                    _ => "images",
                };
                format!("{} of {} {what}", count(amount.used), count(amount.limit))
            }
        })
    }

    /// The share used from 0 to 1, as exact as the provider told it.
    pub fn fraction(&self) -> f32 {
        match self.amount {
            Some(amount) if amount.limit > 0 => {
                (amount.used as f64 / amount.limit as f64).clamp(0., 1.) as f32
            }
            _ => f32::from(self.used_percent.min(100)) / 100.,
        }
    }

    /// Used so far that it is drawn as a warning.
    pub fn is_warning(&self) -> bool {
        self.used_percent >= WARN_PERCENT
    }

    pub fn is_spent(&self) -> bool {
        self.used_percent >= 100
    }

    fn unit(&self) -> Option<UsageUnit> {
        self.amount.map(|amount| amount.unit)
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

    /// The windows in one line: "5h 62% · resets in 2h 10m, week 31% · resets in 3d 4h";
    /// none without a window.
    pub fn windows_text(&self) -> Option<String> {
        (!self.plan.is_empty()).then(|| {
            let windows: Vec<String> = self.plan.iter().map(PlanWindow::compact).collect();
            windows.join(", ")
        })
    }

    /// The used-up window that is empty again last: the one a request waits for.
    pub fn spent(&self) -> Option<&PlanWindow> {
        self.plan
            .iter()
            .filter(|window| window.is_spent())
            .max_by_key(|window| window.resets_in.unwrap_or(u64::MAX))
    }

    /// Why a request was refused, when a window it reported is used up: "the weekly limit
    /// is used up; it resets in 3d 4h".
    pub fn spent_text(&self) -> Option<String> {
        let window = self.spent()?;
        let name = window.name().to_lowercase();
        let mut text = match name.contains("limit") {
            true => format!("the {name} is used up"),
            false => format!("the {name} limit is used up"),
        };
        if let Some(seconds) = window.resets_in {
            text.push_str(&format!("; it resets in {}", reset_words(seconds)));
        }
        Some(text)
    }

    /// As every client says it: "4 812 of 5 000 requests, 780k of 800k tokens, resets in
    /// 12s", then the windows.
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
            let wait = duration_words_secs(seconds);
            parts.push(format!("resets in {wait}"));
        }
        parts.extend(self.windows_text());
        parts.join(", ")
    }
}

/// A wait until a window resets: "12s", "2h 10m", and over a day "3d 4h".
pub fn reset_words(seconds: u64) -> String {
    const DAY: u64 = 86_400;
    match seconds {
        0..DAY => duration_words_secs(seconds),
        _ => match seconds % DAY / 3600 {
            0 => format!("{}d", seconds / DAY),
            hours => format!("{}d {hours}h", seconds / DAY),
        },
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

fn usd(cents: u64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn window(minutes: u64, used_percent: u8, resets_in: Option<u64>) -> PlanWindow {
        PlanWindow {
            minutes: Some(minutes),
            used_percent,
            resets_in,
            ..PlanWindow::default()
        }
    }

    #[test]
    fn limits_read_as_one_line() {
        let limit = |limit, remaining, resets_in| {
            Some(RateLimit {
                limit,
                remaining,
                resets_in,
            })
        };
        let both = RateLimits {
            requests: limit(5_000, 4_812, Some(1)),
            tokens: limit(800_000, 780_000, Some(12)),
            plan: Vec::new(),
        };
        assert_eq!(
            both.text(),
            "4 812 of 5 000 requests, 780k of 800k tokens, resets in 12s"
        );
        assert_eq!(both.windows_text(), None);
        let tokens = RateLimits {
            requests: None,
            tokens: limit(u64::MAX, 1_540_000, None),
            plan: Vec::new(),
        };
        assert_eq!(tokens.text(), "1.5M of 18446744073709.5M tokens");
        let plan = RateLimits {
            requests: None,
            tokens: None,
            plan: vec![
                window(300, 62, Some(7_800)),
                window(10_080, 31, Some(3 * 86_400 + 4 * 3_600 + 59)),
            ],
        };
        assert_eq!(
            plan.text(),
            "5h 62% \u{00B7} resets in 2h 10m, week 31% \u{00B7} resets in 3d 4h"
        );
        assert_eq!(plan.used(), Some(0.62));
        assert_eq!(plan.spent_text(), None);
    }

    #[test]
    fn windows_are_named_by_kind_then_by_length() {
        let names: Vec<String> = [
            Some(300),
            Some(10_080),
            Some(1_440),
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
                ..PlanWindow::default()
            }
            .name()
        })
        .collect();
        assert_eq!(
            names,
            [
                "5-hour limit",
                "Weekly",
                "Daily limit",
                "2-day limit",
                "2-hour limit",
                "90-minute limit",
                "Plan limit",
                "Plan limit"
            ]
        );
        let images = PlanWindow {
            kind: Some(WindowKind::Daily),
            used_percent: 20,
            amount: Some(WindowAmount {
                used: 2,
                limit: 10,
                unit: UsageUnit::Images,
            }),
            ..PlanWindow::default()
        };
        assert_eq!(images.name(), "Daily limit (images)");
        assert_eq!(images.compact(), "day images 20%");
        assert_eq!(images.amount_text().as_deref(), Some("2 of 10 images"));
        let other = PlanWindow {
            kind: Some(WindowKind::Other("Search".into())),
            minutes: Some(60),
            ..PlanWindow::default()
        };
        assert_eq!(
            (other.name(), other.short()),
            ("Search".into(), "Search".into())
        );
    }

    #[test]
    fn the_fraction_prefers_the_amount_and_stays_within_one() {
        let tokens = PlanWindow {
            used_percent: 25,
            amount: Some(WindowAmount {
                used: 250_000,
                limit: 1_000_000,
                unit: UsageUnit::Tokens,
            }),
            ..PlanWindow::default()
        };
        assert_eq!(tokens.fraction(), 0.25);
        assert_eq!(tokens.amount_text().as_deref(), Some("250k of 1M tokens"));
        let over = PlanWindow {
            used_percent: 100,
            amount: Some(WindowAmount {
                used: 1_200,
                limit: 1_000,
                unit: UsageUnit::Requests,
            }),
            ..PlanWindow::default()
        };
        assert_eq!(over.fraction(), 1.);
        let money = PlanWindow {
            amount: Some(WindowAmount {
                used: 9_346,
                limit: 50_000,
                unit: UsageUnit::UsdCents,
            }),
            ..PlanWindow::default()
        };
        assert_eq!(money.amount_text().as_deref(), Some("$93.46 of $500.00"));
        assert_eq!(window(300, 0, None).fraction(), 0.);
        assert!(window(300, 80, None).is_warning() && !window(300, 79, None).is_warning());
    }

    #[test]
    fn the_spent_window_that_resets_last_says_why_a_request_failed() {
        let limits = RateLimits {
            requests: None,
            tokens: None,
            plan: vec![
                window(300, 100, Some(600)),
                window(10_080, 100, Some(2 * 86_400)),
                window(1_440, 50, Some(60)),
            ],
        };
        assert_eq!(
            limits.spent_text().as_deref(),
            Some("the weekly limit is used up; it resets in 2d")
        );
        let five = RateLimits {
            plan: vec![window(300, 100, Some(7_800))],
            ..limits.clone()
        };
        assert_eq!(
            five.spent_text().as_deref(),
            Some("the 5-hour limit is used up; it resets in 2h 10m")
        );
        let unknown = RateLimits {
            plan: vec![window(300, 100, None)],
            ..limits
        };
        assert_eq!(
            unknown.spent_text().as_deref(),
            Some("the 5-hour limit is used up")
        );
    }

    #[test]
    fn a_window_from_an_older_core_reads_without_the_new_parts() {
        let old: PlanWindow =
            serde_json::from_str(r#"{"minutes":300,"used_percent":5,"resets_in":null}"#).unwrap();
        assert_eq!(old, window(300, 5, None));
        let new = serde_json::to_value(PlanWindow {
            kind: Some(WindowKind::Other("Search".into())),
            source: Some(WindowSource::Endpoint),
            ..window(60, 1, None)
        })
        .unwrap();
        assert_eq!(new["kind"], serde_json::json!({"other": "Search"}));
        assert_eq!(new["source"], "endpoint");
    }
}
