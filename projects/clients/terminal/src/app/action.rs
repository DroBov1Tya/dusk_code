//! What the app asks the session to do, and the commands the box offers.

use dusk_protocol::{
    client::{COMMANDS, Command},
    config::{ContextPolicy, ModelTier, ProviderType},
    tools::Decision,
};

use super::SwitchKind;

/// What the session does for the app.
pub enum Action {
    None,
    Quit,
    Send(String),
    SendNow(String),
    Cancel,
    /// Starts (`true`) or dismisses the session the agent proposed as `proposal_id`.
    Proposal {
        proposal_id: String,
        start: bool,
    },
    /// The answer to a tool's request for approval.
    Approve {
        thread_id: String,
        id: u64,
        decision: Decision,
    },
    /// Switches the plugin named on or off.
    TogglePlugin(String),
    /// Presses a plugin's button, named `plugin/id` as `/buttons` lists it.
    PressButton {
        plugin: String,
        button: String,
    },
    /// Keeps a plugin's secret setting for this session; it is never saved.
    SetPluginSecret {
        plugin: String,
        key: String,
        value: String,
    },
    /// Sets a setting of a plugin's manifest; an empty value clears it to its default.
    SetPluginSetting {
        plugin: String,
        key: String,
        value: Option<String>,
    },
    /// Reads the store and the skill packs into the Workshop.
    LoadStore,
    /// Installs or updates a plugin from the store at the version the user saw, with the
    /// hash of the files shown for an Unverified one.
    InstallPlugin(Box<dusk_protocol::plugin::Listing>, Option<String>),
    /// Reads what installing an Unverified listing would write, for its question.
    ReviewListing {
        source: String,
        name: String,
    },
    /// Removes a plugin the store installed.
    RemovePlugin(String),
    /// Updates what asks for nothing more, and says what was done and left.
    UpdateAll,
    /// Switches a skill pack or a skill of one from the Workshop.
    PackSwitch(dusk_protocol::client::Switch, bool),
    /// Switches an installed plugin, connector, skill or agent on or off from the Workshop.
    WorkshopSwitch(super::Item, bool),
    Connect {
        kind: ProviderType,
        /// `None` takes the next free `provider-N`.
        name: Option<String>,
        base_url: String,
        api_key: Option<String>,
    },
    SetAgentLimit(usize),
    SetModelTimeout(u32),
    SetMaxAttempts(u32),
    SetAutoCompactPercent(u64),
    SetIdleMinutes(u32),
    /// Wears the theme of this id in every client.
    SetTheme(String),
    SetBranchPrefix(String),
    /// Members of one team at work at once, for teams that start from now.
    SetDefaultTeamAtOnce(u32),
    /// Minutes within which a turn cut off by a restart goes on by itself.
    SetResumeMinutes(u32),
    /// Turns whose tool outputs stay whole while old ones are dropped.
    SetDropKeepTurns(u32),
    /// Removes these keys of `config.yml`, so they take their defaults.
    ResetSettings(Vec<String>),
    /// `/config key=value`: sets one key of `config.yml` as typed.
    SetConfig {
        key: String,
        value: String,
    },
    /// `/plan`: open the chat's pinned plan in the editor.
    OpenPlan,
    /// `/plans`: list the chat's plans to delete old ones.
    OpenPlans,
    /// Delete one plan of the chat by its source ID.
    RemovePlan(String),
    /// Delete the chat's plans a newer one replaced and finished ones.
    RemoveOldPlans,
    /// Read the Overview and open its panel.
    Overview,
    /// Stop the chat's running team, after `s` and `y`; with `turn`, after Esc and `y`,
    /// the chat's own turn stops too.
    StopTeam {
        turn: bool,
    },
    /// Retry these failed tasks of the chat's plan in place, after `r` and `y`.
    RetryTasks(Vec<String>),
    /// Let this many members of the chat's running team work at once.
    SetTeamAtOnce(u32),
    /// `/projects` and the keys of its panel.
    Project(super::ProjectAction),
    /// `/diff` and its git actions.
    Git(super::GitAction),
    /// `/files`: the project's files, this chat's changes and the outputs.
    Files(super::FilesAction),
    /// A store listing's files, or one of them by path, for the contents panel.
    Contents(Option<String>),
    /// `/me`: what `@me` says about the user, in the editor.
    OpenMe,
    /// `/snippet name`: a snippet for `@name`, new or as it is.
    OpenSnippet(String),
    SaveMe(String),
    SaveSnippet(String, String),
    /// `/agents clear` put these finished agents away: the core keeps it.
    ClearAgents(Vec<String>),
    /// Switches a provider on or off; its key stays.
    ProviderEnabled(String, bool),
    /// `/disconnect name`: forget a provider.
    Disconnect(String),
    /// Check, reconnect or hide the models of a provider: `providers.rs`.
    Provider(super::providers::ProviderAsk),
    /// The plan as the editor saved it; empty text removes it.
    SavePlan(String),
    /// `/pins`, `/pin` and `/unpin N`: the chat's pinned messages.
    Pin(PinAsk),
    /// `/access`: this chat's own approval mode, or the one it has now when none is named.
    Access(Option<String>),
    /// `/tier`: shows the subagent tiers' models, or sets one; `None` unsets it.
    Tier(Option<(ModelTier, Option<String>)>),
    SetMemoryChars(usize),
    SetWorkHistoryChars(usize),
    PinSource {
        id: String,
        pinned: bool,
    },
    RemoveSource(String),
    /// A part of a source from byte `offset`, for the reader.
    ReadSource {
        id: String,
        offset: u64,
    },
    /// `/schedule`, `/schedules` and the keys of their panel.
    Schedule(crate::app::schedule::ScheduleAction),
    /// Ask a running background job of the open thread to stop.
    StopJob(String),
    /// Send the agent's running command, by its tool call, to the background.
    Background(String),
    /// Open, close or switch a tab.
    Tab(super::TabMove),
    SetContextPolicy(ContextPolicy),
    /// Turn an agent, a tool, a skill or an MCP server on or off.
    Switch {
        kind: SwitchKind,
        name: String,
        on: bool,
    },
    /// Read a skill from disk into the settings, dropping unsaved edits.
    OpenSkill(String),
    SaveSkill {
        name: String,
        text: String,
    },
    /// Read an agent's AGENT.md into the settings, dropping unsaved edits.
    OpenAgentFile(String),
    SaveAgentFile {
        name: String,
        text: String,
    },
    /// Read an MCP server's YAML into the settings; `None` starts a new one.
    OpenMcp(Option<String>),
    /// Save an MCP server in place of `old`; empty text removes it.
    SaveMcp {
        old: Option<String>,
        text: String,
    },
    RestartMcp(String),
    /// Opens the OAuth sign-in of a remote MCP server in the browser.
    SignInMcp(String),
    /// Open the sign-in page of a plugin's kind of provider; the provider is saved once
    /// the browser comes back.
    SignIn(String),
    Resend(String),
    /// A command the core answers for the client, such as the threads for /resume.
    Command(Command),
    OpenThread(String),
    /// Open a thread in a tab of its own, or show the tab that holds it.
    OpenInTab(String),
    /// Download a release and put it in place of the running binary.
    InstallUpdate(String),
    /// Open a page in the system's browser.
    OpenLink(String),
    /// Move the chat to its next mode.
    NextMode,
    /// Stop one subagent and the agents it asked.
    StopAgent(String),
    Copy(String),
    /// Open the window of the subagent working in this thread.
    OpenAgent(String),
    /// What the user wrote to a subagent in its view, for its own thread.
    WriteAgent {
        thread_id: String,
        text: String,
    },
    /// Up over the empty box of an agent's view: its newest unread message comes back.
    UnqueueAgent(String),
    /// Load the thread the threads panel points at, for its preview.
    Preview(String),
    /// What a later page of the settings asks of the core.
    Settings(super::settings::SettingsAsk),
    /// The chats list, the transcript's entries and the first run; see `thread::requests`.
    Chats(super::ChatAction),
    /// What the team's panels ask: confirm a task, read the log or the pull requests.
    Work(super::WorkAction),
}

/// Every command the box offers, as the core lists them.
pub fn commands() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    const LOCAL: &[(&str, &str)] = &[
        (
            "/connect",
            "add a provider with its URL and optional API key",
        ),
        (
            "/resend",
            "view local unsent messages and explicitly send one",
        ),
        (
            "/plugins",
            "the plugins found, to switch on or off; /plugins store [name] installs more",
        ),
        (
            "/workshop",
            "plugins, connectors, skills and agents to install, remove or switch; F4 too",
        ),
        (
            "/buttons",
            "the buttons plugins add; /button plugin/id presses one",
        ),
        (
            "/tab",
            "a new tab; /tab 2 shows tab 2, /tab next, /tab prev, /tab close",
        ),
        ("/help", "every key and command; F1 and /keys too"),
        (
            "/sidebar",
            "show or hide the statistics sidebar, as F2 does",
        ),
        ("/agent", "open the newest subagent's window, as F3 does"),
        (
            "/background",
            "send the running command to the background, as Ctrl+B does",
        ),
        (
            "/reply",
            "answer with an offered reply by its number: /reply 2, as Alt+2 does",
        ),
        ("/plan", "read and edit this chat's pinned plan"),
        ("/plans", "this chat's plans; delete old ones"),
        (
            "/schedules",
            "the scheduled tasks: new, edit, run now, switch on or off, remove",
        ),
        (
            "/schedule",
            "a task in this folder's project: /schedule daily 09:00 <prompt>",
        ),
        (
            "/overview",
            "how the chat's work stands: plan, tokens, changes, activity, log",
        ),
        (
            "/team",
            "the plan's tasks: a card each, confirm one that waits for you, retry a failed one",
        ),
        (
            "/log",
            "the chat's activity log, newest first, older pages on demand",
        ),
        (
            "/pulls",
            "the chat's pull requests with their checks; enter opens one in the browser",
        ),
        ("/pins", "this chat's pinned messages, numbered"),
        (
            "/pin",
            "pin the agent's last answer; /unpin N takes pin N away",
        ),
        (
            "/files",
            "the project's files, the ones this chat changed, and the outputs, to read",
        ),
        (
            "/projects",
            "the projects: switch, add with variables, delete",
        ),
        (
            "/archive",
            "the archived chats and projects: restore or delete for good",
        ),
        (
            "/link",
            "copy this chat's link, for a message in another chat",
        ),
        (
            "/diff",
            "review the changes in this chat's folder; stage, commit, pull, push",
        ),
        (
            "/disconnect",
            "forget a provider and its key: /disconnect name",
        ),
        (
            "/me",
            "what @me says about you; its files are set in the GUI",
        ),
        ("/snippet", "write a snippet for @name: /snippet name"),
        (
            "/access",
            "this chat's access: ask, sandbox, auto, full or default",
        ),
        ("/agents clear", "take the finished subagents off the list"),
        (
            "/tier",
            "subagent models: /tier strong provider/model, /tier weak unset",
        ),
        (
            "/config",
            "set a key of config.yml: /config limits.max_attempts=3",
        ),
        (
            "/theme",
            "the themes, to wear one in every client; /theme <name> wears it",
        ),
    ];
    COMMANDS.iter().chain(LOCAL.iter())
}

/// What a pin command asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinAsk {
    /// Lists the pins, numbered.
    List,
    /// Pins the agent's last answer.
    Last,
    /// Unpins the pin of this number, from 1.
    Unpin(usize),
}
