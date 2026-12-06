//! What a thread is made of: its record, then in three parts the conversation (its
//! messages, the messages waiting for it, compactions, undo points and sources), the
//! work done in it (turns, token usage, the task board and background jobs) and its
//! standing goal. `ledger` keeps the files its commands touched and what they changed in
//! them, `git` the branch a thread works on in a folder of its own and its pull requests,
//! `settings` the chat's own mode, model and approval mode.

mod cleared;
mod conversation;
mod git;
mod goal;
mod ledger;
mod settings;
mod threads;
mod unread;
mod work;

pub use conversation::{
    CallEnd, Compaction, Delivery, Ended, LocalUnsent, Message, MessageRole, NewStub,
    PendingMessage, ShapedResult, Source, Stub, UndoPoint, calls_of, estimate_bytes,
    estimate_tokens, saved_tokens,
};
pub use git::ThreadWorktree;
pub use git::slim_pull;
pub use goal::{Goal, GoalCheck, GoalEvaluation, GoalStatus, GoalVerdict};
pub use ledger::ChangeQuery;
pub use threads::{MEMBER_SOURCE, Thread};
pub(crate) use threads::{chat_of, erase_chat};
pub use work::{
    BackgroundJob, CHECK_NOTE, CUT_OFF, CallPurpose, JobCall, JobSummary, LastPrompt, ModelCall,
    ProviderFailure, Settle, Task, Turn, TurnAnswer, TurnFailure, TurnOutcome, TurnStatus,
    Unfinished,
};
pub use work::{
    BlockedOn, Claim, Duty, LEASE_MS, MAX_ATTEMPTS, MAX_DEPENDENCIES, MAX_FILES, MAX_GOAL,
    MAX_NOTE, MAX_OPEN_TASKS, MAX_PLAN_TEXT, MAX_RESULT, MAX_REWORKS, MAX_TASKS_AN_ADD, NewTask,
    PassedBy, PlanError, PlanStatus, PlanTask, TaskEdit, TaskFiles, Unclaimable, WaitsOn,
    current_wave, overlaps, short_task_id, waves,
};
pub use work::{QUEUE_TRIES, QueueStep, SentBack, queued};
pub use work::{
    StoppedBy, TeamAsk, TeamBranchRow, TeamCheck, TeamCounts, TeamError, TeamRun, WindWhy, Winding,
    member_summary,
};

use super::{State, timestamp_ms};
