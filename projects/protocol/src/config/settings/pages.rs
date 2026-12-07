//! The settings pages every client lists: their groups, their order, their names and the
//! line under each title. Kept here so the three clients read the same; each lists only
//! the pages it has, in this order.

/// A group of the settings menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsGroup {
    /// What the agent is and works with.
    Agent,
    /// What the agents may do and reach.
    Safety,
    /// What is kept about the user and their projects.
    Workspace,
    /// The app itself.
    App,
}

impl SettingsGroup {
    pub const ALL: [Self; 4] = [Self::Agent, Self::Safety, Self::Workspace, Self::App];

    pub fn label(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::Safety => "Safety",
            Self::Workspace => "Workspace",
            Self::App => "App",
        }
    }
}

/// A page of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    Models,
    Chat,
    Agents,
    Skills,
    Tools,
    Mcp,
    /// The pages plugins add; listed while one does.
    Plugins,
    Voice,
    Approvals,
    /// What the operating system lets the app do.
    Permissions,
    WebAccess,
    Secrets,
    Limits,
    Memory,
    AboutMe,
    VersionControl,
    /// The repositories of skills and plugins added beside the official store.
    StoreSources,
    Appearance,
    Notifications,
    Keyboard,
    Updates,
    Usage,
    Advanced,
}

impl SettingsPage {
    /// Every page in the order of the menu, group after group.
    pub const ALL: [Self; 23] = [
        Self::Models,
        Self::Chat,
        Self::Agents,
        Self::Skills,
        Self::Tools,
        Self::Mcp,
        Self::Plugins,
        Self::Voice,
        Self::Approvals,
        Self::Permissions,
        Self::WebAccess,
        Self::Secrets,
        Self::Limits,
        Self::Memory,
        Self::AboutMe,
        Self::VersionControl,
        Self::StoreSources,
        Self::Appearance,
        Self::Notifications,
        Self::Keyboard,
        Self::Updates,
        Self::Usage,
        Self::Advanced,
    ];

    pub fn group(self) -> SettingsGroup {
        match self {
            Self::Models
            | Self::Chat
            | Self::Agents
            | Self::Skills
            | Self::Tools
            | Self::Mcp
            | Self::Plugins
            | Self::Voice => SettingsGroup::Agent,
            Self::Approvals
            | Self::Permissions
            | Self::WebAccess
            | Self::Secrets
            | Self::Limits => SettingsGroup::Safety,
            Self::Memory | Self::AboutMe | Self::VersionControl | Self::StoreSources => {
                SettingsGroup::Workspace
            }
            Self::Appearance
            | Self::Notifications
            | Self::Keyboard
            | Self::Updates
            | Self::Usage
            | Self::Advanced => SettingsGroup::App,
        }
    }

    /// The page's name in the menu and over the page.
    pub fn label(self) -> &'static str {
        match self {
            Self::Models => "Models",
            Self::Chat => "Chat",
            Self::Agents => "Agents",
            Self::Skills => "Skills",
            Self::Tools => "Tools",
            Self::Mcp => "MCP",
            Self::Plugins => "Plugins",
            Self::Voice => "Voice",
            Self::Approvals => "Approvals",
            Self::Permissions => "Permissions",
            Self::WebAccess => "Web access",
            Self::Secrets => "Secrets",
            Self::Limits => "Limits",
            Self::Memory => "Memory",
            Self::AboutMe => "About me",
            Self::VersionControl => "Version control",
            Self::StoreSources => "Store sources",
            Self::Appearance => "Appearance",
            Self::Notifications => "Notifications",
            Self::Keyboard => "Keyboard",
            Self::Updates => "Updates",
            Self::Usage => "System usage",
            Self::Advanced => "Advanced",
        }
    }

    /// Other names a client gives the page, and words people look for it by.
    pub fn keywords(self) -> &'static str {
        match self {
            Self::Approvals => "access permissions",
            Self::Permissions => "screen recording accessibility microphone privacy setup",
            Self::WebAccess => "browser server network",
            Self::Secrets => "keys tokens keychain",
            Self::Memory => "personalize",
            Self::Usage => "system",
            Self::Appearance => "theme",
            _ => "",
        }
    }

    /// What the page is for, in one line under its title.
    pub fn about(self) -> &'static str {
        match self {
            Self::Models => "What new chats start with, and the providers behind them.",
            Self::Chat => "How a new chat starts, when it compacts, and how it saves context.",
            Self::Agents => "The agents, and which of them may ask which.",
            Self::Skills => "What the agents may load when a task needs it.",
            Self::Tools => "What the agents may use in each mode.",
            Self::Mcp => "MCP servers and the tools they add.",
            Self::Plugins => "Each plugin's own settings, in a tab of its own.",
            Self::Voice => "Speech to text and text to speech.",
            Self::Approvals => "What the agents may do without asking.",
            Self::Permissions => "What your system lets duskcode do, checked as you watch.",
            Self::WebAccess => "Open the chats in a browser, on this machine or your network.",
            Self::Secrets => "Keys and tokens, kept in the system keychain.",
            Self::Limits => "How many agents run at once, and how long a model call may take.",
            Self::Memory => {
                "What is remembered between chats, the work history of each project, and fixes to skills."
            }
            Self::AboutMe => "What the agents know about you, and snippets for @names.",
            Self::VersionControl => "Branches the agents create, and how they are named.",
            Self::StoreSources => "Repositories of skills and plugins you added beside the store.",
            Self::Appearance => "How the app looks.",
            Self::Notifications => "How you hear that a chat needs you.",
            Self::Keyboard => "Shortcuts for the places you go most.",
            Self::Updates => "The version you run and the newest one.",
            Self::Usage => "What duskcode takes from this machine.",
            Self::Advanced => {
                "Logs, what a chat records and where files open. The defaults suit most work."
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The menu draws each group once, so its pages must stand together in group order.
    #[test]
    fn pages_follow_their_groups() {
        let groups: Vec<_> = SettingsPage::ALL.iter().map(|page| page.group()).collect();
        let mut sorted = groups.clone();
        sorted.sort_by_key(|group| SettingsGroup::ALL.iter().position(|g| g == group));
        assert_eq!(groups, sorted);
    }
}
