//! How much the agent does on its own, as one choice: a preset sets the whole group of
//! safety settings at once. The group is small because the settings are: the approval
//! mode decides what runs without a yes, and the other two cost nothing and are what
//! makes a wrong step visible and undoable, so every preset keeps them on and says so.

use serde::{Deserialize, Serialize};

use super::ApprovalPolicy;

/// One choice for the whole group, from the least the agent does alone to the most.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    AskFirst,
    Balanced,
    FullTrust,
}

/// The group a preset sets: every field, each time.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetSettings {
    /// `approvals`.
    pub approvals: ApprovalPolicy,
    /// `hide_keys`.
    pub hide_keys: bool,
    /// `limits.record_changes`.
    pub record_changes: bool,
}

impl Preset {
    pub const ALL: [Self; 3] = [Self::AskFirst, Self::Balanced, Self::FullTrust];

    pub fn title(self) -> &'static str {
        match self {
            Self::AskFirst => "Ask first",
            Self::Balanced => "Balanced",
            Self::FullTrust => "Full trust",
        }
    }

    /// What working with it is like, in one line.
    pub fn about(self) -> &'static str {
        match self {
            Self::AskFirst => {
                "The agent edits your project on its own and asks before each command."
            }
            Self::Balanced => {
                "The agent works without stopping inside your project and asks before it \
                 steps outside."
            }
            Self::FullTrust => {
                "The agent runs commands and edits files anywhere without asking. Nothing \
                 stops for a yes; you are in charge of what it is pointed at."
            }
        }
    }

    /// What the preset sets. Balanced confines commands where the system can (`sandbox`),
    /// and hands the requests to the arbiter where it cannot.
    pub fn settings(self, sandbox: bool) -> PresetSettings {
        let approvals = match self {
            Self::AskFirst => ApprovalPolicy::Ask,
            Self::Balanced if sandbox => ApprovalPolicy::Sandbox,
            Self::Balanced => ApprovalPolicy::Arbiter,
            Self::FullTrust => ApprovalPolicy::FullAccess,
        };
        PresetSettings {
            approvals,
            hide_keys: true,
            record_changes: true,
        }
    }

    /// The preset whose settings these are, if they are one's.
    pub fn matching(settings: PresetSettings, sandbox: bool) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|preset| preset.settings(sandbox) == settings)
    }
}

impl PresetSettings {
    /// Each setting as a line a person reads: its name and the value it gets.
    pub fn lines(self) -> [(&'static str, String); 3] {
        let on = |on: bool| if on { "on" } else { "off" }.to_owned();
        [
            ("Approval mode", self.approvals.title().to_owned()),
            ("Hide keys in chat", on(self.hide_keys)),
            ("Record file changes", on(self.record_changes)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_presets_differ_and_each_is_found_by_its_settings() {
        for sandbox in [true, false] {
            for preset in Preset::ALL {
                let settings = preset.settings(sandbox);
                assert_eq!(Preset::matching(settings, sandbox), Some(preset));
            }
        }
        let custom = PresetSettings {
            hide_keys: false,
            ..Preset::FullTrust.settings(true)
        };
        assert_eq!(Preset::matching(custom, true), None);
    }

    /// The most permissive choice is whole: nothing is left asking behind it.
    #[test]
    fn full_trust_is_full_access_and_balanced_follows_the_system() {
        assert_eq!(
            Preset::FullTrust.settings(false).approvals,
            ApprovalPolicy::FullAccess
        );
        assert_eq!(
            Preset::Balanced.settings(true).approvals,
            ApprovalPolicy::Sandbox
        );
        assert_eq!(
            Preset::Balanced.settings(false).approvals,
            ApprovalPolicy::Arbiter
        );
        assert_eq!(
            Preset::AskFirst.settings(true).approvals,
            ApprovalPolicy::Ask
        );
    }
}
