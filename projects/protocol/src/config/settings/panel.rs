//! The settings window: limits, policies and every tool, skill, agent and server.

use serde::{Deserialize, Serialize};

use crate::catalog::{AgentTree, SkillInfo};
use crate::config::{ApprovalPolicy, Arbiter, McpInfo, Memory, VersionControl, WorkHistory};
use crate::release::Channel;
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub max_agents_at_work: usize,
    /// Seconds a model call may stay silent before it is given up on.
    pub model_timeout_seconds: u32,
    /// Tries of one model call that wrote nothing, the first included.
    pub max_attempts: u32,
    /// Whether the core compacts a chat's context on its own as it fills up. Off, a chat
    /// stops once its context is full, until it is compacted by hand.
    #[serde(default = "crate::config::yes")]
    pub auto_compact: bool,
    /// The share of the model's input limit, in percent, at which the context is
    /// compacted, within `MIN_AUTO_COMPACT_PERCENT..=MAX_AUTO_COMPACT_PERCENT`.
    #[serde(default = "auto_compact_percent")]
    pub auto_compact_percent: u64,
    /// A copy of `Status.idle_screen_minutes` for clients of protocol 40 and older; read
    /// the status, which is sent again whenever it changes.
    pub idle_screen_minutes: u32,
    pub memory: Memory,
    pub work_history: WorkHistory,
    pub update_channel: Channel,
    /// A copy of `Status.approvals` for clients of protocol 40 and older; read the status.
    pub approvals: ApprovalPolicy,
    /// Version control settings, shown as their own section.
    pub version_control: VersionControl,
    /// How auto mode's arbiter judges.
    pub arbiter: Arbiter,
    /// The built-in review prompt, for an editor to show and reset to.
    pub arbiter_default_prompt: String,
    /// Whether clients notify at all; the bell is the TUI's notification. A copy of
    /// `Status.notifications` for clients of protocol 40 and older; read the status.
    pub notifications: bool,
    /// Whether notifications ring the terminal bell; off stays silent. A copy of
    /// `Status.sound_notifications` for clients of protocol 40 and older; read the status.
    pub sound_notifications: bool,
    /// A plugin that confines commands is on, such as the Workshop's Sandbox: the
    /// Sandbox mode is offered only then.
    pub sandbox: bool,
    /// Log files and traces; off writes and sends nothing.
    pub logging: bool,
    /// The OpenTelemetry collector traces go to, `logging.traces.endpoint`; none sends no
    /// traces. Read when the core starts.
    #[serde(default)]
    pub traces_endpoint: Option<String>,
    /// Whether a chat keeps the model's reasoning and tool calls (`thread.record: full`);
    /// off keeps only its answers.
    #[serde(default = "crate::config::yes")]
    pub record_reasoning: bool,
    /// Whether the files a command changes in the project are recorded, with their diffs.
    #[serde(default = "crate::config::yes")]
    pub record_changes: bool,
    /// Whether the agent is asked, once per skill and chat, to propose a fix to a skill
    /// in use after the user corrected it (`limits.skill_nudges`).
    #[serde(default = "crate::config::yes")]
    pub skill_nudges: bool,
    /// Members of one team at work at once, within `bounds::MIN_TEAM_AT_ONCE` and
    /// `bounds::MAX_TEAM_AT_ONCE`, and never above `max_agents_at_work`.
    #[serde(default = "team_at_once")]
    pub team_at_once: u32,
    /// Characters a task's text, its acceptance or its brief may take in a team's plan,
    /// within `bounds::MIN_PLAN_TEXT_CHARS` and `bounds::MAX_PLAN_TEXT_CHARS`.
    #[serde(default = "plan_text_chars")]
    pub plan_text_chars: u32,
    /// Whether teams run at all (`limits.plan_graph`); off, TEAM mode plans on a board
    /// like any other mode.
    #[serde(default = "crate::config::yes")]
    pub teams: bool,
    /// Seconds after its last activity within which a turn a restart cut off goes on by
    /// itself; an older one asks first.
    #[serde(default = "resume_within_seconds")]
    pub resume_within_seconds: u32,
    /// Whether a turn whose provider cannot serve it now waits and goes on by itself.
    #[serde(default = "crate::config::yes")]
    pub wait_for_provider: bool,
    /// Whether earlier turns' tool outputs go to the model as stubs once the user writes
    /// (`limits.drop_old_outputs`).
    #[serde(default)]
    pub drop_old_outputs: bool,
    /// Turns whose outputs that keeps whole, within `bounds::MIN_DROP_KEEP_TURNS` and
    /// `bounds::MAX_DROP_KEEP_TURNS`.
    #[serde(default = "drop_keep_turns")]
    pub drop_keep_turns: u32,
    /// Whether old long results go as stubs when that pays (`limits.stub_results`).
    #[serde(default = "crate::config::yes")]
    pub stub_results: bool,
    /// Whether known commands' output is sent shaped (`limits.shape_output`).
    #[serde(default = "crate::config::yes")]
    pub shape_output: bool,
    /// Whether the context is also compacted between turns (`limits.compact_early`).
    #[serde(default = "crate::config::yes")]
    pub compact_early: bool,
    /// Whether tool descriptions stay fixed until the next compaction
    /// (`limits.stable_prefix`).
    #[serde(default = "crate::config::yes")]
    pub stable_prefix: bool,
    /// The keys of `SettingRow`s whose value differs from the default, for a client to
    /// mark them and offer a reset.
    #[serde(default)]
    pub changed: Vec<String>,
    /// The mode whose switches `tools` shows, as it was when these settings were read. The
    /// chosen mode itself is `Status.mode`.
    pub mode: String,
    /// Every mode, in the order Tab walks them.
    pub modes: Vec<ModeInfo>,
    /// Every tool by kind and then by name.
    pub tools: Vec<ToolInfo>,
    pub skills: Vec<SkillInfo>,
    pub agents: AgentTree,
    pub mcp: Vec<McpInfo>,
}

fn auto_compact_percent() -> u64 {
    crate::thread::AUTO_COMPACT_PERCENT
}

fn team_at_once() -> u32 {
    crate::config::bounds::DEFAULT_TEAM_AT_ONCE
}

fn plan_text_chars() -> u32 {
    crate::config::bounds::DEFAULT_PLAN_TEXT_CHARS
}

fn drop_keep_turns() -> u32 {
    crate::config::bounds::DEFAULT_DROP_KEEP_TURNS
}

fn resume_within_seconds() -> u32 {
    crate::config::bounds::DEFAULT_RESUME_WITHIN_SECONDS
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeInfo {
    pub name: String,
    /// The first sentence of its prompt.
    pub summary: String,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolInfo {
    pub name: String,
    pub kind: ToolKind,
    pub enabled: bool,
    /// What the model is told the tool does.
    pub description: String,
}

/// What a tool works on, for clients to group tools by; in the order they are shown.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ToolKind {
    Files,
    Console,
    Agents,
    /// The thread itself: its history, tasks and skills.
    Harness,
    Mcp,
    /// The screen: screenshots, mouse and keyboard. Heavy, so off until switched on.
    Computer,
}

impl ToolKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Console => "console",
            Self::Agents => "agents",
            Self::Harness => "harness",
            Self::Mcp => "mcp",
            Self::Computer => "computer",
        }
    }

    /// Whether a tool of this kind is on before the user switches it.
    pub fn on_by_default(self) -> bool {
        self != Self::Computer
    }
}
