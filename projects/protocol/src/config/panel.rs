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
    /// Commands can run confined on this machine.
    pub sandbox: bool,
    /// Log files and traces; off writes and sends nothing.
    pub logging: bool,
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
