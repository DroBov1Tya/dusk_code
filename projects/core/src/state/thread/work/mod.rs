//! What the agent does in a thread: its turns with their tool calls, the tokens each
//! model call used, the task board, the plan's team, the background jobs and the
//! Overview counted from them.

mod jobs;
mod overview;
mod tasks;
mod teams;
mod tokens;
mod turns;

pub use jobs::{BackgroundJob, JobCall, JobSummary};
pub use tasks::{
    BlockedOn, Claim, Duty, LEASE_MS, MAX_ATTEMPTS, MAX_DEPENDENCIES, MAX_FILES, MAX_GOAL,
    MAX_NOTE, MAX_OPEN_TASKS, MAX_PLAN_TEXT, MAX_RESULT, MAX_REWORKS, MAX_TASKS_AN_ADD, NewTask,
    PassedBy, PlanError, PlanStatus, PlanTask, Task, TaskEdit, TaskFiles, Unclaimable, WaitsOn,
    current_wave, overlaps, short_task_id, waves,
};
pub use tasks::{QUEUE_TRIES, QueueStep, SentBack, queued};
pub use teams::{
    StoppedBy, TeamAsk, TeamBranchRow, TeamCheck, TeamCounts, TeamError, TeamRun, WindWhy, Winding,
    member_summary,
};
pub use tokens::{CallPurpose, LastPrompt, ModelCall};
pub use turns::{
    CHECK_NOTE, CUT_OFF, ProviderFailure, Settle, Turn, TurnAnswer, TurnFailure, TurnOutcome,
    TurnStatus, Unfinished,
};

use super::{Message, State, conversation::messages, timestamp_ms};
