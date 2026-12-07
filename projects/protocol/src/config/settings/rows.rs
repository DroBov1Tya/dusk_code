//! The rows of the settings pages: their names, the line under each and the key of
//! `config.yml` each one sets. Kept here so search finds the same rows in every client,
//! and so the core knows which keys a reset may remove.

use super::SettingsPage;

/// A row of a settings page. A client draws the rows of the pages it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingRow {
    Model,
    Effort,
    ContextWindow,
    ModelByName,
    StrongModel,
    DefaultModel,
    WeakModel,
    Mode,
    AutoCompact,
    CompactAt,
    DropOldOutputs,
    DropKeepTurns,
    StubResults,
    ShapeOutput,
    CompactEarly,
    StablePrefix,
    Approvals,
    ArbiterModel,
    ArbiterPrompt,
    ServeChats,
    OtherDevices,
    HideKeys,
    AgentsAtOnce,
    Teams,
    TeamAtOnce,
    PlanText,
    ModelTimeout,
    Attempts,
    WaitForProvider,
    ResumeWithin,
    Memory,
    MemorySize,
    WorkHistory,
    WorkHistorySize,
    SkillNudges,
    BranchPrefix,
    Theme,
    Sky,
    Mist,
    IdleMinutes,
    Fireflies,
    ReduceMotion,
    EditDiffs,
    AnswerTime,
    MessageTime,
    ComposerGlow,
    LinkPreviews,
    TimeFormat,
    InterfaceSize,
    CodeSize,
    InterfaceFont,
    Notifications,
    Sound,
    NotificationSound,
    DevBuilds,
    LogFiles,
    KeepReasoning,
    RecordChanges,
    OpenFilesWith,
}

impl SettingRow {
    /// Every row, page after page in the order of the menu.
    pub const ALL: [Self; 59] = [
        Self::Model,
        Self::Effort,
        Self::ContextWindow,
        Self::ModelByName,
        Self::StrongModel,
        Self::DefaultModel,
        Self::WeakModel,
        Self::Mode,
        Self::AutoCompact,
        Self::CompactAt,
        Self::DropOldOutputs,
        Self::DropKeepTurns,
        Self::StubResults,
        Self::ShapeOutput,
        Self::CompactEarly,
        Self::StablePrefix,
        Self::Approvals,
        Self::ArbiterModel,
        Self::ArbiterPrompt,
        Self::ServeChats,
        Self::OtherDevices,
        Self::HideKeys,
        Self::AgentsAtOnce,
        Self::Teams,
        Self::TeamAtOnce,
        Self::PlanText,
        Self::ModelTimeout,
        Self::Attempts,
        Self::WaitForProvider,
        Self::ResumeWithin,
        Self::Memory,
        Self::MemorySize,
        Self::WorkHistory,
        Self::WorkHistorySize,
        Self::SkillNudges,
        Self::BranchPrefix,
        Self::Theme,
        Self::Sky,
        Self::Mist,
        Self::IdleMinutes,
        Self::Fireflies,
        Self::ReduceMotion,
        Self::EditDiffs,
        Self::AnswerTime,
        Self::MessageTime,
        Self::ComposerGlow,
        Self::LinkPreviews,
        Self::TimeFormat,
        Self::InterfaceSize,
        Self::CodeSize,
        Self::InterfaceFont,
        Self::Notifications,
        Self::Sound,
        Self::NotificationSound,
        Self::DevBuilds,
        Self::LogFiles,
        Self::KeepReasoning,
        Self::RecordChanges,
        Self::OpenFilesWith,
    ];

    pub fn page(self) -> SettingsPage {
        use SettingsPage as P;
        match self {
            Self::Model
            | Self::Effort
            | Self::ContextWindow
            | Self::ModelByName
            | Self::StrongModel
            | Self::DefaultModel
            | Self::WeakModel => P::Models,
            Self::Mode
            | Self::AutoCompact
            | Self::CompactAt
            | Self::DropOldOutputs
            | Self::DropKeepTurns
            | Self::StubResults
            | Self::ShapeOutput
            | Self::CompactEarly
            | Self::StablePrefix => P::Chat,
            Self::Approvals | Self::ArbiterModel | Self::ArbiterPrompt => P::Approvals,
            Self::ServeChats | Self::OtherDevices => P::WebAccess,
            Self::HideKeys => P::Secrets,
            Self::AgentsAtOnce
            | Self::Teams
            | Self::TeamAtOnce
            | Self::PlanText
            | Self::ModelTimeout
            | Self::Attempts
            | Self::WaitForProvider
            | Self::ResumeWithin => P::Limits,
            Self::Memory
            | Self::MemorySize
            | Self::WorkHistory
            | Self::WorkHistorySize
            | Self::SkillNudges => P::Memory,
            Self::BranchPrefix => P::VersionControl,
            Self::Theme
            | Self::Sky
            | Self::Mist
            | Self::IdleMinutes
            | Self::Fireflies
            | Self::ReduceMotion
            | Self::EditDiffs
            | Self::AnswerTime
            | Self::MessageTime
            | Self::ComposerGlow
            | Self::LinkPreviews
            | Self::TimeFormat
            | Self::InterfaceSize
            | Self::CodeSize
            | Self::InterfaceFont => P::Appearance,
            Self::Notifications | Self::Sound | Self::NotificationSound => P::Notifications,
            Self::DevBuilds => P::Updates,
            Self::LogFiles | Self::KeepReasoning | Self::RecordChanges | Self::OpenFilesWith => {
                P::Advanced
            }
        }
    }

    /// The row's name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Model => "Model for new chats",
            Self::Effort => "Effort",
            Self::ContextWindow => "Context window",
            Self::ModelByName => "Use a model by name",
            Self::StrongModel => "Strong",
            Self::DefaultModel => "Default",
            Self::WeakModel => "Weak",
            Self::Mode => "Mode",
            Self::AutoCompact => "Auto-compaction",
            Self::CompactAt => "Compact at",
            Self::DropOldOutputs => "Drop old tool outputs",
            Self::DropKeepTurns => "Keep outputs of the last turns",
            Self::StubResults => "Put away long results",
            Self::ShapeOutput => "Trim command output",
            Self::CompactEarly => "Compact between turns",
            Self::StablePrefix => "Keep tool descriptions fixed",
            Self::Approvals => "Approval mode",
            Self::ArbiterModel => "Arbiter model",
            Self::ArbiterPrompt => "Review prompt",
            Self::ServeChats => "Serve the chats",
            Self::OtherDevices => "Other devices",
            Self::HideKeys => "Hide keys in chat",
            Self::AgentsAtOnce => "Agents at work at once",
            Self::Teams => "Teams",
            Self::TeamAtOnce => "Team members at once",
            Self::PlanText => "Plan text limit, characters",
            Self::ModelTimeout => "Model timeout, seconds",
            Self::Attempts => "Tries per call",
            Self::WaitForProvider => "Wait for the provider",
            Self::ResumeWithin => "Resume within, minutes",
            Self::Memory => "Memory",
            Self::MemorySize => "Memory size",
            Self::WorkHistory => "Work history",
            Self::WorkHistorySize => "Work history size",
            Self::SkillNudges => "Skill fixes",
            Self::BranchPrefix => "Branch prefix",
            Self::Theme => "Theme",
            Self::Sky => "Sky",
            Self::Mist => "Mist",
            Self::IdleMinutes => "Idle screen after, minutes",
            Self::Fireflies => "Fireflies",
            Self::ReduceMotion => "Reduce motion",
            Self::EditDiffs => "Show edits as diffs in chat",
            Self::AnswerTime => "Show answer time on hover",
            Self::MessageTime => "Show my message time on hover",
            Self::ComposerGlow => "Composer glow on focus",
            Self::LinkPreviews => "Show link previews on hover",
            Self::TimeFormat => "Time format",
            Self::InterfaceSize => "Interface size",
            Self::CodeSize => "Code size",
            Self::InterfaceFont => "Interface font",
            Self::Notifications => "Notifications",
            Self::Sound => "Sound",
            Self::NotificationSound => "Notification sound",
            Self::DevBuilds => "Dev builds",
            Self::LogFiles => "Log files",
            Self::KeepReasoning => "Keep reasoning",
            Self::RecordChanges => "Record file changes",
            Self::OpenFilesWith => "Open files in",
        }
    }

    /// What the row does, in one line under its name.
    pub fn hint(self) -> &'static str {
        match self {
            Self::Model => "The model a new chat starts with",
            Self::Effort => "How hard the model thinks",
            Self::ContextWindow => "How much of the model's window a request may fill",
            Self::ModelByName => "For providers that don't list their models",
            Self::StrongModel => "Subagents for design, review and hard debugging",
            Self::DefaultModel => "Subagents for most of the work an agent hands off",
            Self::WeakModel => "Subagents for mechanical work and read-only scouting",
            Self::Mode => "What the chat may do and how it is told",
            Self::AutoCompact => "Summarize older messages when the context fills up",
            Self::CompactAt => "How full the context gets before it is summarized",
            Self::DropOldOutputs => {
                "When you send a message, earlier turns' tool outputs reach the model as one \
                 line each. The chat still shows them; the agent may have to read one again"
            }
            Self::DropKeepTurns => "Turns whose tool outputs stay whole, the new one included",
            Self::StubResults => {
                "Long results from older steps reach the model as one line, when that saves \
                 more than it costs the provider's cache"
            }
            Self::ShapeOutput => {
                "Passing tests, progress and repeats are left out of cargo, pytest, npm and git \
                 output"
            }
            Self::CompactEarly => {
                "Past 60% full, the summary is written in the pause, not in the middle of a turn"
            }
            Self::StablePrefix => {
                "Changes to memory and skills reach the tools after the next compaction, so the \
                 provider's cache keeps working"
            }
            Self::Approvals => "Ask, Sandbox, Auto or Full access",
            Self::ArbiterModel => "Judges the approvals in Auto mode; empty uses the chat's",
            Self::ArbiterPrompt => "How the arbiter judges in Auto mode",
            Self::ServeChats => "Opens the chats in a browser on this machine, beside this window",
            Self::OtherDevices => {
                "Off: only this machine. On: phones and computers on your network too"
            }
            Self::HideKeys => {
                "API keys and tokens in messages show as their first characters; click one to \
                 see it. Copying a message copies it whole"
            }
            Self::AgentsAtOnce => "Subagents that may run at the same time, in all chats",
            Self::Teams => {
                "In TEAM mode, a plan runs as a team of agents. Off, it stays a task list"
            }
            Self::TeamAtOnce => {
                "Members of one team at work together, never more than the agents above"
            }
            Self::PlanText => {
                "The longest a task's text, its acceptance or its brief may be in a team's plan"
            }
            Self::ModelTimeout => "How long a silent model call waits before it is given up on",
            Self::Attempts => "Tries of one model call that wrote nothing, the first included",
            Self::WaitForProvider => {
                "When a provider is busy, out of quota or out of reach, wait and go on by \
                 itself instead of failing"
            }
            Self::ResumeWithin => {
                "A turn cut off by a restart goes on by itself if it was this recent; an older \
                 one asks first"
            }
            Self::Memory => "What the agents remember between chats",
            Self::MemorySize => "Characters kept; every request carries them",
            Self::WorkHistory => "A summary of past work in each project",
            Self::WorkHistorySize => "Characters kept for each project",
            Self::SkillNudges => {
                "After you correct the agent, it may propose a small fix to the skill it used"
            }
            Self::BranchPrefix => "The start of the branch names the agents create, such as dusk/",
            Self::Theme => "The colors of every client: Dusk, GitHub, Dracula, Catppuccin and more",
            Self::Sky => "While the agent works, the header glows and fills with stars",
            Self::Mist => "Rises at the foot of the window left alone; a click clears it",
            Self::IdleMinutes => {
                "The idle time before the mist rises or the terminal's idle screen starts; 0 \
                 never"
            }
            Self::Fireflies => "A light over the message box for each subagent at work",
            Self::ReduceMotion => {
                "Rings, lights and transitions stand still; the system's setting does this too"
            }
            Self::EditDiffs => {
                "Draw what each edit changed under its step. The terminal client always shows them"
            }
            Self::AnswerTime => {
                "The local time a turn's final answer was received, beside its buttons"
            }
            Self::MessageTime => {
                "The local time each of your messages was sent, beside its buttons"
            }
            Self::ComposerGlow => "A soft light around the message box while it is written in",
            Self::LinkPreviews => {
                "A web link under the pointer shows its page's title and description, fetched by the core"
            }
            Self::TimeFormat => "How long ago, or the date and time, for messages and answers",
            Self::InterfaceSize => "Text in every column",
            Self::CodeSize => "Commands, paths and code",
            Self::InterfaceFont => "The font of the interface",
            Self::Notifications => {
                "Tell when a turn ends or a question waits, while the window is away"
            }
            Self::Sound => "A short sound with each notification",
            Self::NotificationSound => "Which of the system's sounds plays",
            Self::DevBuilds => "Every build of the main branch, before it is released",
            Self::LogFiles => "Written on this machine only",
            Self::KeepReasoning => {
                "Chats keep the model's reasoning and tool calls. Off, only its answers"
            }
            Self::RecordChanges => {
                "Files a command changes are noted with their diffs, for the changes list"
            }
            Self::OpenFilesWith => {
                "Where Cmd+click on a file in a chat opens it; a plain click shows it in its folder"
            }
        }
    }

    /// Other words a client shows for the row, and words people search it by: search
    /// finds a row by what any page shows of it.
    pub fn keywords(self) -> &'static str {
        match self {
            Self::Model => "default model new chat provider",
            Self::Effort => "reasoning thinking level low medium high",
            Self::ContextWindow => "context size tokens limit",
            Self::ModelByName => "custom model name unlisted",
            Self::StrongModel | Self::DefaultModel | Self::WeakModel => "subagent tier model",
            Self::Mode => "agent mode plan code team",
            Self::AutoCompact | Self::CompactAt | Self::CompactEarly => "compact summary context",
            Self::DropOldOutputs | Self::DropKeepTurns | Self::StubResults => {
                "tool outputs results context"
            }
            Self::ShapeOutput => "command output trim",
            Self::StablePrefix => "cache prefix tools",
            Self::Approvals => "access permissions ask sandbox auto full",
            Self::ArbiterModel | Self::ArbiterPrompt => "arbiter auto approvals review",
            Self::ServeChats => "web browser serve address server",
            Self::OtherDevices => "network lan phone remote",
            Self::AgentsAtOnce => "concurrent agents subagents parallel",
            Self::Teams | Self::TeamAtOnce => "team members concurrent parallel",
            Self::PlanText => "plan task brief acceptance length size",
            Self::ModelTimeout => "timeout seconds",
            Self::Attempts => "retries retry attempts",
            Self::WaitForProvider => "wait quota rate limit retry",
            Self::ResumeWithin => "restart resume",
            Self::Memory | Self::MemorySize => "memory remember",
            Self::WorkHistory | Self::WorkHistorySize => "work history episodes",
            Self::SkillNudges => "skill fixes nudges",
            Self::BranchPrefix => "branch git prefix",
            Self::Theme => "theme colors dark light",
            Self::Sky | Self::Mist | Self::Fireflies => "animation effects",
            Self::IdleMinutes => "idle screen screensaver",
            Self::ReduceMotion => "motion animation",
            Self::EditDiffs => "diff edit changes",
            Self::AnswerTime => "time clock timestamp answer received",
            Self::MessageTime => "time clock timestamp message sent",
            Self::ComposerGlow => "glow light halo shadow focus composer message box",
            Self::LinkPreviews => "link url preview hover card title website privacy",
            Self::TimeFormat => "time date clock format relative ago 24h timestamp",
            Self::HideKeys => "mask api key token secret eye",
            Self::InterfaceSize | Self::CodeSize => "font size zoom text",
            Self::InterfaceFont => "font typeface",
            Self::Notifications => "notify alerts",
            Self::Sound => "bell ring beep audio sound",
            Self::NotificationSound => "audio tone chime glass ping",
            Self::DevBuilds => "dev channel nightly pre-release updates",
            Self::LogFiles => "logs logging",
            Self::KeepReasoning => "reasoning thinking history record",
            Self::RecordChanges => "file changes diffs",
            Self::OpenFilesWith => "editor ide vscode cursor zed xcode sublime jetbrains nova",
        }
    }

    /// The key of `config.yml` the row sets, as a dotted path; `None` for a row the app
    /// keeps or the core does not save there. Resetting the row removes this key.
    pub fn key(self) -> Option<&'static str> {
        Some(match self {
            Self::Effort => "effort",
            Self::StrongModel => "models.strong",
            Self::DefaultModel => "models.default",
            Self::WeakModel => "models.weak",
            Self::Mode => "mode",
            Self::AutoCompact => "limits.auto_compact",
            Self::CompactAt => "limits.auto_compact_percent",
            Self::DropOldOutputs => "limits.drop_old_outputs",
            Self::DropKeepTurns => "limits.drop_keep_turns",
            Self::StubResults => "limits.stub_results",
            Self::ShapeOutput => "limits.shape_output",
            Self::CompactEarly => "limits.compact_early",
            Self::StablePrefix => "limits.stable_prefix",
            Self::Approvals => "approvals",
            Self::ArbiterModel => "arbiter.model",
            Self::ArbiterPrompt => "arbiter.prompt",
            Self::HideKeys => "hide_keys",
            Self::AgentsAtOnce => "limits.max_agents_at_work",
            Self::Teams => "limits.plan_graph",
            Self::TeamAtOnce => "limits.team_at_once",
            Self::PlanText => "limits.plan_text_chars",
            Self::ModelTimeout => "limits.model_timeout_seconds",
            Self::Attempts => "limits.max_attempts",
            Self::WaitForProvider => "limits.wait_for_provider",
            Self::ResumeWithin => "limits.resume_within_seconds",
            Self::Memory => "memory.enabled",
            Self::MemorySize => "memory.max_chars",
            Self::WorkHistory => "work_history.enabled",
            Self::WorkHistorySize => "work_history.max_chars",
            Self::SkillNudges => "limits.skill_nudges",
            Self::BranchPrefix => "version_control.branch_prefix",
            Self::Theme => "appearance.theme",
            Self::IdleMinutes => "appearance.idle_screen_minutes",
            Self::EditDiffs => "appearance.edit_diffs",
            Self::AnswerTime => "appearance.answer_time",
            Self::MessageTime => "appearance.message_time",
            Self::ComposerGlow => "appearance.composer_glow",
            Self::LinkPreviews => "appearance.link_previews",
            Self::TimeFormat => "appearance.time_format",
            Self::Notifications => "notifications",
            Self::Sound => "sound_notifications",
            Self::NotificationSound => "notification_sound",
            Self::DevBuilds => "update_channel",
            Self::LogFiles => "logging.enabled",
            Self::KeepReasoning => "thread.record",
            Self::RecordChanges => "limits.record_changes",
            Self::OpenFilesWith => "open_files_with",
            // The launcher keeps the chosen model too; it is changed by choosing one.
            Self::Model
            | Self::ContextWindow
            | Self::ModelByName
            | Self::ServeChats
            | Self::OtherDevices
            | Self::Sky
            | Self::Mist
            | Self::Fireflies
            | Self::ReduceMotion
            | Self::InterfaceSize
            | Self::CodeSize
            | Self::InterfaceFont => return None,
        })
    }

    /// The row whose key this is.
    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|row| row.key() == Some(key))
    }

    /// The keys a reset of the page removes.
    pub fn page_keys(page: SettingsPage) -> Vec<String> {
        Self::ALL
            .into_iter()
            .filter(|row| row.page() == page)
            .filter_map(Self::key)
            .map(str::to_owned)
            .collect()
    }
}

/// What a search of the settings found: a page, or a row on one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchHit {
    Page(SettingsPage),
    Row(SettingRow),
}

impl SearchHit {
    pub fn page(self) -> SettingsPage {
        match self {
            Self::Page(page) => page,
            Self::Row(row) => row.page(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Page(page) => page.label(),
            Self::Row(row) => row.label(),
        }
    }
}

/// The pages and rows whose name, line or keywords hold every word of the query,
/// whatever the case. Best first: a name that is the query, a name that starts with it, a
/// keyword that is it, a name that holds it, then the rest; within each, menu order. An
/// empty query finds nothing.
pub fn search(query: &str) -> Vec<SearchHit> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let query = words.join(" ");
    let holds = |text: &str| {
        let text = text.to_lowercase();
        words.iter().all(|word| text.contains(word.as_str()))
    };
    let pages = SettingsPage::ALL.into_iter().map(|page| {
        let line = format!("{} {}", page.about(), page.keywords());
        (SearchHit::Page(page), page.label(), page.keywords(), line)
    });
    let rows = SettingRow::ALL.into_iter().map(|row| {
        let line = format!("{} {}", row.hint(), row.keywords());
        (SearchHit::Row(row), row.label(), row.keywords(), line)
    });
    let rank = |label: &str, keywords: &str, line: &str| {
        let label = label.to_lowercase();
        if label == query {
            Some(0)
        } else if label.starts_with(&query) {
            Some(1)
        } else if keywords.split_whitespace().any(|word| word == query) {
            Some(2)
        } else if holds(&label) {
            Some(3)
        } else if holds(&format!("{label} {line}")) {
            Some(4)
        } else {
            None
        }
    };
    let order = |hit: &SearchHit| {
        let page = SettingsPage::ALL
            .iter()
            .position(|page| *page == hit.page());
        let row = match hit {
            SearchHit::Page(_) => None,
            SearchHit::Row(row) => SettingRow::ALL.iter().position(|r| r == row),
        };
        (page, row)
    };
    let mut hits: Vec<(u8, SearchHit)> = pages
        .chain(rows)
        .filter_map(|(hit, label, keywords, line)| Some((rank(label, keywords, &line)?, hit)))
        .collect();
    hits.sort_by_key(|(rank, hit)| (*rank, order(hit)));
    hits.into_iter().map(|(_, hit)| hit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_follow_the_pages() {
        let pages: Vec<_> = SettingRow::ALL
            .iter()
            .map(|row| SettingsPage::ALL.iter().position(|p| *p == row.page()))
            .collect();
        assert!(pages.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    #[test]
    fn keys_are_unique() {
        let keys: Vec<_> = SettingRow::ALL.iter().filter_map(|row| row.key()).collect();
        let mut unique = keys.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(keys.len(), unique.len());
    }

    #[test]
    fn search_finds_names_first() {
        let hits = search("timeout");
        assert_eq!(
            hits.first(),
            Some(&SearchHit::Row(SettingRow::ModelTimeout))
        );
        assert!(search("  ").is_empty());
        // Every word must be there, in the name or the line.
        assert_eq!(
            search("SILENT model"),
            vec![SearchHit::Row(SettingRow::ModelTimeout)]
        );
        assert!(search("limits").contains(&SearchHit::Page(SettingsPage::Limits)));
        // A client shows the sound row as "bell"; search finds it by that word.
        assert_eq!(search("bell"), vec![SearchHit::Row(SettingRow::Sound)]);
        // A page's other name comes before a page whose name only holds the word.
        assert_eq!(
            search("access").first(),
            Some(&SearchHit::Page(SettingsPage::Approvals))
        );
        assert_eq!(
            search("theme").first(),
            Some(&SearchHit::Row(SettingRow::Theme))
        );
    }
}
