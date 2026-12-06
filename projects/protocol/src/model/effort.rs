//! How hard a model reasons.

use anyhow::{Context, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config::ProviderKind;

/// Reasoning effort. Off is explicit; the provider default omits `reasoning_effort`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Off,
    /// `minimal` was a level of its own once; a config or a thread that still holds it
    /// reads as this one.
    #[serde(alias = "minimal")]
    Low,
    Medium,
    High,
    Xhigh,
    Max,
    Ultra,
}

impl Effort {
    pub const ALL: [Self; 7] = [
        Self::Off,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Xhigh,
        Self::Max,
        Self::Ultra,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
            Self::Ultra => "ultra",
        }
    }

    /// OpenAI-compatible APIs call explicit Off `none`.
    pub fn wire_name(self) -> &'static str {
        match self {
            Self::Off => "none",
            other => other.name(),
        }
    }

    /// What a subagent thinks at: what its asker chose, medium when it chose nothing.
    /// Off and the provider's default are the user's choice for every thread, so they stay.
    pub fn for_subagent(chat: Option<Self>, asked: Option<Self>) -> Option<Self> {
        match chat {
            None | Some(Self::Off) => chat,
            Some(_) => Some(asked.unwrap_or(Self::Medium)),
        }
    }

    /// For a step that only carries out a plan: low at most, never above this level.
    pub fn light(self) -> Self {
        match self {
            Self::Off | Self::Low => self,
            _ => Self::Low,
        }
    }

    /// The levels a picker marks, lowest first: the ones that ask a model to think.
    pub const LEVELS: [Self; 5] = [Self::Low, Self::Medium, Self::High, Self::Xhigh, Self::Max];

    /// The marked levels a model of a provider of `kind` tells apart, lowest first; empty
    /// for a model that takes no level at all. A level above the last one is sent as the
    /// last one, so a picker need not offer it.
    pub fn levels(kind: ProviderKind, model: &str) -> &'static [Self] {
        match kind {
            // The Messages API takes each of them by its own name.
            ProviderKind::Anthropic => &Self::LEVELS,
            // Gemini 3 and later take low and high, the middle being the model's own
            // default; the earlier models refuse a level.
            ProviderKind::Google if gemini_takes_levels(model) => &Self::LEVELS[..3],
            ProviderKind::Google => &[],
            // OpenAI's own scale ends at xhigh.
            ProviderKind::OpenAi | ProviderKind::ChatGpt => &Self::LEVELS[..4],
            // Any server may stand behind it: the level goes as written.
            ProviderKind::OpenAiCompatible => &Self::LEVELS,
        }
    }

    /// This level as a model that tells only `levels` apart takes it: itself when
    /// marked there, else the nearest marked one, the higher of two as near.
    pub fn nearest(self, levels: &[Self]) -> Option<Self> {
        let rank = |level: Self| Self::ALL.iter().position(|known| *known == level);
        let own = rank(self)?;
        levels.iter().copied().min_by_key(|level| {
            let rank = rank(*level).unwrap_or(0);
            (rank.abs_diff(own), rank < own)
        })
    }

    /// `default` omits the parameter: the provider decides.
    pub fn parse(text: &str) -> Result<Option<Self>> {
        if text == "default" {
            return Ok(None);
        }
        // The level `minimal` once was reads as the lowest.
        let text = if text == "minimal" { "low" } else { text };
        Self::ALL
            .into_iter()
            .find(|effort| effort.name() == text)
            .map(Some)
            .with_context(|| {
                format!(
                    "unknown effort {text}; off, low, medium, high, xhigh, max, ultra or default"
                )
            })
    }
}

/// Gemini 3 and later take a thinking level; the 1.x and 2.x models refuse one.
pub fn gemini_takes_levels(model: &str) -> bool {
    model.starts_with("gemini-") && !model.starts_with("gemini-1") && !model.starts_with("gemini-2")
}

#[cfg(test)]
mod tests {
    use super::Effort;
    use crate::config::ProviderKind;

    #[test]
    fn minimal_reads_as_low_wherever_it_is_still_written() {
        assert_eq!(Effort::parse("minimal").unwrap(), Some(Effort::Low));
        let read: Effort = serde_json::from_str("\"minimal\"").unwrap();
        assert_eq!(read, Effort::Low);
        assert_eq!(serde_json::to_string(&read).unwrap(), "\"low\"");
        assert!(Effort::ALL.iter().all(|effort| effort.name() != "minimal"));
    }

    #[test]
    fn a_picker_marks_only_the_levels_a_model_tells_apart() {
        use Effort::{High, Low, Max, Medium, Xhigh};
        let all = [Low, Medium, High, Xhigh, Max];
        assert_eq!(
            Effort::levels(ProviderKind::Anthropic, "claude-opus-4-5"),
            all
        );
        assert_eq!(Effort::levels(ProviderKind::OpenAiCompatible, "any"), all);
        assert_eq!(Effort::levels(ProviderKind::OpenAi, "gpt-5"), &all[..4]);
        assert_eq!(
            Effort::levels(ProviderKind::ChatGpt, "gpt-5-codex"),
            &all[..4]
        );
        assert_eq!(
            Effort::levels(ProviderKind::Google, "gemini-3-pro"),
            &all[..3]
        );
        assert!(Effort::levels(ProviderKind::Google, "gemini-2.5-pro").is_empty());
    }

    #[test]
    fn a_level_a_model_does_not_mark_stands_at_the_nearest_one() {
        use Effort::{High, Low, Max, Medium, Off, Ultra, Xhigh};
        let three = [Low, Medium, High];
        assert_eq!(Max.nearest(&three), Some(High));
        assert_eq!(Ultra.nearest(&[Low, Medium, High, Xhigh, Max]), Some(Max));
        assert_eq!(Medium.nearest(&three), Some(Medium));
        assert_eq!(Off.nearest(&three), Some(Low));
        assert_eq!(High.nearest(&[]), None);
    }

    #[test]
    fn a_subagent_effort_is_dropped_where_the_chat_sends_none() {
        // The provider's default or Off: the model is not asked to reason at a level, so
        // the asker's level is quietly left out instead of refused.
        for chat in [None, Some(Effort::Off)] {
            assert_eq!(Effort::for_subagent(chat, Some(Effort::High)), chat);
        }
        let chat = Some(Effort::High);
        assert_eq!(
            Effort::for_subagent(chat, Some(Effort::Low)),
            Some(Effort::Low)
        );
        assert_eq!(Effort::for_subagent(chat, None), Some(Effort::Medium));
    }
}
