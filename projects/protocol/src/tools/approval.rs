//! What a tool asks a yes for.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::tools::WindowAccess;
/// What a tool asks to do.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    /// A path outside the working directory and the workspace.
    Path { path: PathBuf, write: bool },
    /// A shell command line.
    Command { command: String },
    /// Seeing the screen and independent accessibility activation. This never grants
    /// control of the user's system pointer.
    Screen { action: String },
    /// Moving and clicking/scrolling with the shared system pointer. This needs its
    /// own session grant, separate from screen access and independent activation.
    SystemPointer { action: String },
    /// Window metadata, capture or activation. None is a request to end confinement.
    Window {
        grant: Option<WindowAccess>,
        action: String,
    },
    /// Typing or pressing keys, which can do anything a shell can: asked every time,
    /// with what it sends.
    Keyboard { action: String },
    /// Changing the settings, such as adding a Workshop source: asked every time, in
    /// every mode, and answered only by a client that may change them itself.
    Settings { change: String },
    /// Work on an agent's own branch: making it, committing, merging or removing it.
    /// A merge into a branch no agent made, and leaving work behind, are asked every
    /// time, in every mode.
    Git { action: String },
    /// Typing into one of the user's terminals, which can do anything a shell can:
    /// asked with exactly what is typed, in sandbox mode too, since nothing confines a
    /// shell the user opened.
    Terminal { terminal: String, input: String },
}

impl Request {
    /// What `who` asks for, in a line, for any client to show.
    pub fn describe(&self, who: &str) -> String {
        match self {
            Self::Path { path, write: true } => format!("{who} wants to write {}", path.display()),
            Self::Path { path, write: false } => format!("{who} wants to read {}", path.display()),
            Self::Command { command } => format!("{who} wants to run: {command}"),
            Self::Screen { action } => format!("{who} wants to use the screen: {action}"),
            Self::SystemPointer { action } => {
                format!("{who} wants to control your system pointer: {action}")
            }
            Self::Keyboard { action } => format!("{who} wants to use the keyboard: {action}"),
            Self::Window { action, .. } => {
                format!("{who} wants to use window tools: {action}")
            }
            Self::Settings { change } => format!("{who} wants to change your settings: {change}"),
            Self::Git { action } => format!("{who} wants to {action}"),
            Self::Terminal { terminal, input } => {
                format!("{who} wants to type into terminal {terminal}: {input}")
            }
        }
    }

    pub fn what(&self) -> String {
        match self {
            Self::Path { path, write: true } => format!("writing {}", path.display()),
            Self::Path { path, write: false } => format!("reading {}", path.display()),
            Self::Command { command } => format!("running `{command}`"),
            Self::Screen { action } => format!("using the screen: {action}"),
            Self::SystemPointer { action } => format!("controlling the system pointer: {action}"),
            Self::Keyboard { action } => format!("using the keyboard: {action}"),
            Self::Window { action, .. } => format!("using window tools: {action}"),
            Self::Settings { change } => format!("changing your settings: {change}"),
            Self::Git { action } => format!("git: {action}"),
            Self::Terminal { terminal, input } => {
                format!("typing into terminal {terminal}: {input}")
            }
        }
    }
}

/// A request as the client sees it; `id` is what its answer names.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub id: u64,
    pub request: Request,
    /// What a yes for the session covers, as the core decides it: the folder of the
    /// path, or the program of a plain command. `None` when it cannot be offered.
    pub session: Option<String>,
    /// Every step of a batch of screen actions, or every gate command of a plan, in
    /// order; empty for a single request.
    /// The user answers for all of them, so a client shows each one, never a summary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<ApprovalStep>,
    /// For a write of a file: the change as a unified diff without file headers, made
    /// before anything is written. A yes applies exactly this. `None` for every other
    /// request, and for a file whose text is not kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
}

/// One step of a batch as the user sees it before saying yes.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalStep {
    /// Its place in the batch, from 1.
    pub number: usize,
    /// What the step would ask alone: its kind and what it does.
    pub request: Request,
    /// A session grant covers it already; it is listed so the user sees the whole batch.
    pub allowed: bool,
}

impl ApprovalStep {
    /// The step in a line, such as `2. using the keyboard: press enter`.
    pub fn line(&self) -> String {
        let allowed = if self.allowed {
            " (already allowed)"
        } else {
            ""
        };
        format!("{}. {}{allowed}", self.number, self.request.what())
    }
}

impl ApprovalRequest {
    /// What `who` asks for, in a line: for a batch a neutral heading over its steps,
    /// since no one kind says what all of them do. A batch of commands only is a plan's
    /// gates, allowed once to run later.
    pub fn title(&self, who: &str) -> String {
        let commands = self
            .steps
            .iter()
            .all(|step| matches!(step.request, Request::Command { .. }));
        match self.steps.len() {
            0 => self.request.describe(who),
            count if commands => {
                format!("{who} wants {count} commands to run as its plan's gates, unasked")
            }
            count => format!("{who} wants to run {count} computer actions"),
        }
    }

    /// The title and every step, a line each, for a surface that shows plain text only.
    pub fn text(&self, who: &str) -> String {
        let mut text = self.title(who);
        for step in &self.steps {
            text.push('\n');
            text.push_str(&step.line());
        }
        text
    }
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decision {
    Once,
    /// Also yes to the same folder or program until the core stops.
    Session,
    Deny,
}
