//! A describe run: the agent writing the graph in the background, in a thread of its own
//! that no list of chats shows. A client starts one (`ProjectRequest::GraphDescribe`, or
//! `/graph`), reads it (`ProjectRequest::GraphRun`), stops it (`ProjectRequest::GraphStop`)
//! and hears of its start and its end (`Event::GraphRun`). The core keeps one per project
//! in memory: the last run is read until the next starts or the core stops.

use serde::{Deserialize, Serialize};

/// How a run stands.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphRunState {
    Running,
    /// The agent's turn ended by itself.
    Done,
    /// A client stopped it.
    Stopped,
    /// The turn failed, or asked for something nobody is there to allow; safe to show.
    Failed {
        error: String,
    },
}

/// How much of the project is described, read when the run is.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphProgress {
    /// Files the graph may describe.
    pub files: u32,
    /// Of them, files with a record, stale ones counted too.
    pub described: u32,
    pub stale: u32,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphRun {
    pub project_id: String,
    /// What was asked, as after `/graph`: empty for every file with no record,
    /// `update` for the stale ones, else a path.
    pub argument: String,
    /// The model the run works on, as `provider/model`; none when it could not be told.
    pub model: Option<String>,
    pub state: GraphRunState,
    /// Unix milliseconds.
    pub started_at: i64,
    /// None while it runs.
    pub ended_at: Option<i64>,
    /// The counts as they stood when the run started, and as they stand now.
    pub before: GraphProgress,
    pub now: GraphProgress,
}

impl GraphRun {
    pub fn running(&self) -> bool {
        self.state == GraphRunState::Running
    }

    /// What the run does, for a line of status: "Describing the project",
    /// "Updating stale files" or "Describing src/tools".
    pub fn title(&self) -> String {
        match self.argument.as_str() {
            "" => "Describing the project".to_owned(),
            "update" => "Updating stale files".to_owned(),
            path => format!("Describing {path}"),
        }
    }
}
