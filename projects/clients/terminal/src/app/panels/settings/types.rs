//! The plain types of the settings panel: its categories, rows, switches and hits.

use dusk_protocol::config::{ApprovalPolicy, McpInfo, McpToolInfo, SettingsPage};

/// A row of the MCP list: a server, or one of its tools under it.
#[derive(Clone, Copy)]
pub enum McpRow<'a> {
    Server(&'a McpInfo),
    Tool(&'a McpInfo, &'a McpToolInfo),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingCategory {
    Models,
    /// The mode a chat takes, when it compacts and how it saves context.
    Chat,
    Agents,
    Tools,
    Skills,
    Mcp,
    /// Memory and the work history of each project.
    Personalize,
    Limits,
    /// The approval mode: whether tools ask before leaving their folders and before
    /// commands; and Auto mode's arbiter.
    Access,
    /// The chats served to a browser by this process.
    WebAccess,
    /// Which secrets the keychain holds, never their values.
    Secrets,
    /// What the agents know about the user, and the snippets for @names.
    AboutMe,
    /// The repositories of skills and plugins added beside the store.
    StoreSources,
    /// The prefix of the branch names the tool creates.
    VersionControl,
    /// How the app looks and behaves on screen.
    Appearance,
    /// Whether the app tells that a chat needs you, and rings the bell.
    Notifications,
    Updates,
    System,
    /// Log files, and where traces and the thread record are set.
    Advanced,
}

impl SettingCategory {
    /// In the protocol's order, so the list reads as the other apps' menus do.
    pub const ALL: [Self; 19] = [
        Self::Models,
        Self::Chat,
        Self::Agents,
        Self::Skills,
        Self::Tools,
        Self::Mcp,
        Self::Access,
        Self::WebAccess,
        Self::Secrets,
        Self::Limits,
        Self::Personalize,
        Self::AboutMe,
        Self::VersionControl,
        Self::StoreSources,
        Self::Appearance,
        Self::Notifications,
        Self::Updates,
        Self::System,
        Self::Advanced,
    ];

    /// The settings page this category is, whose name and group every app shares.
    pub fn page(self) -> SettingsPage {
        match self {
            Self::Models => SettingsPage::Models,
            Self::Chat => SettingsPage::Chat,
            Self::WebAccess => SettingsPage::WebAccess,
            Self::Secrets => SettingsPage::Secrets,
            Self::AboutMe => SettingsPage::AboutMe,
            Self::StoreSources => SettingsPage::StoreSources,
            Self::Agents => SettingsPage::Agents,
            Self::Tools => SettingsPage::Tools,
            Self::Skills => SettingsPage::Skills,
            Self::Mcp => SettingsPage::Mcp,
            Self::Personalize => SettingsPage::Memory,
            Self::Limits => SettingsPage::Limits,
            Self::Access => SettingsPage::Approvals,
            Self::VersionControl => SettingsPage::VersionControl,
            Self::Appearance => SettingsPage::Appearance,
            Self::Notifications => SettingsPage::Notifications,
            Self::Updates => SettingsPage::Updates,
            Self::System => SettingsPage::Usage,
            Self::Advanced => SettingsPage::Advanced,
        }
    }

    pub fn name(self) -> String {
        self.page().label().to_lowercase()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SwitchKind {
    Agent,
    Tool,
    Skill,
    Mcp,
    Memory,
    WorkHistory,
    /// Off, the agent is not asked to propose fixes to skills.
    SkillNudges,
    /// On is the dev channel, off the stable one.
    DevChannel,
    /// On sets this approval policy.
    Approvals(ApprovalPolicy),
    /// Off writes no logs and sends no traces.
    Logging,
    /// Off, chats compact only with `/compact`.
    AutoCompact,
    WaitForProvider,
    RecordChanges,
    /// Off, TEAM mode plans on a board and runs no team.
    Teams,
    /// Off, a chat keeps only the model's answers.
    RecordReasoning,
    /// One of the switches that keep a chat's context small.
    Saver(dusk_protocol::client::Saver),
    Notifications,
    SoundNotifications,
    /// Off, the keys found in a chat are drawn as they are.
    HideKeys,
}

/// One row of the agent tree, with what is needed to draw the traces to it.
pub struct AgentRow {
    pub name: String,
    pub description: String,
    pub version: Option<i64>,
    pub enabled: bool,
    /// The agents it may ask.
    pub links: Vec<String>,
    /// On, and every agent above it too: only then can it be asked.
    pub active: bool,
    pub depth: usize,
    /// For each level above this row: whether the trace goes on below it.
    pub rails: Vec<bool>,
    /// The last of its siblings.
    pub last: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub enum EditTarget {
    Skill(String),
    /// An agent's AGENT.md, by the agent's name.
    Agent(String),
    /// `None` for a server not saved yet.
    Mcp(Option<String>),
    /// Auto mode's review prompt.
    ArbiterPrompt,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileButton {
    Save,
    Revert,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    /// A row of the list, by its index.
    Row(usize),
    /// The switch on a row.
    Switch(usize),
    Button(FileButton),
    MemorySize {
        row: usize,
        more: bool,
    },
    /// A choice of the open picker, by its index among those shown.
    Pick(usize),
}

pub struct SettingsHit {
    pub row: u16,
    pub left: u16,
    pub right: u16,
    pub target: HitTarget,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list must keep the protocol's order, or it reads unlike the other apps.
    #[test]
    fn categories_follow_the_protocol_order() {
        let order = |category: &SettingCategory| {
            SettingsPage::ALL
                .iter()
                .position(|page| *page == category.page())
        };
        let positions: Vec<_> = SettingCategory::ALL.iter().map(order).collect();
        assert!(positions.iter().all(Option::is_some));
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
