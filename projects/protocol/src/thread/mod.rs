//! What happens in a thread: the events it tells a client, its messages, turns, tasks,
//! the link that names it, a path it wrote as found on disk, the team that runs its plan and its page laid out, token counts,
//! goal and context, the Overview, its pins, the blocks it shows, and the steps of the
//! transcript a client folds them into.
//!
//! - `message`: a thread's messages and their parts;
//! - `run`: turns, what a thread is doing now and its background commands;
//! - `plan`: the task board, the plan a team runs and the standing goal;
//! - `team`, `team_layout`: the team that runs the plan, and its page laid out;
//! - `context`: what a request carries and the token counts;
//! - `offer`: the session the agent proposes and the next message it suggests;
//! - `block`: the blocks a message shows, diagrams among them;
//! - `transcript`: the steps a client folds the events into.

mod block;
mod context;
mod event;
mod file_link;
mod link;
mod message;
mod name;
mod offer;
mod overview;
mod pin;
mod plan;
mod run;
mod summary;
mod team;
pub mod team_layout;
pub mod transcript;

pub use block::diagram;
pub use block::{
    Block, CARD_LINE_CHARS, CARD_TITLE_CHARS, CHECK_DETAIL_CHARS, CHECK_NAME_CHARS, CHOICE_CHARS,
    Check, CheckState, Checks, Choices, Counts, DIAGRAM_TOOL, Diagram, Flow, FlowCard,
    LAYER_SUBTITLE_CHARS, LAYER_TITLE_CHARS, Layer, Line, MAX_CARDS, MAX_CHECKS, MAX_CHOICES,
    MAX_LAYERS, MIN_CHOICES, MIN_LAYERS, SHOW_TOOL, Show,
};
pub use context::{
    AUTO_COMPACT_OFF_HINT, AUTO_COMPACT_PERCENT, ContextItemDetail, ContextReport, ContextSection,
    ContextSource, MAX_AUTO_COMPACT_PERCENT, MIN_AUTO_COMPACT_PERCENT, ThreadTokens, TokenCounts,
    plural, short_count, short_size,
};
pub use event::{EpisodeKind, RepeatRung, ThreadEvent};
pub use file_link::ResolvedPath;
pub use link::{THREAD_LINK_PREFIX, links_in, thread_link, thread_of_link};
pub use message::{
    Compaction, LocalUnsent, Message, MessageRole, Part, PlanFile, SOURCE_CHUNK, Source,
    SourceChunk, SourceKind, UndoPoint, has_pasted, labelled, plain, sound_tag, source_tag, split,
    wrap,
};
pub use name::{ARBITER_THREAD, agent_name, fnv1a, name_seed};
pub use offer::{
    MAX_PENDING_PROPOSALS, MAX_PROPOSAL_BRIEF, MAX_PROPOSAL_TITLE, PROPOSE_SESSION_TOOL, Proposal,
    ProposalCalls, ProposalState, ProposeSession, SUGGEST_NEXT_TOOL, SUGGESTION_CHARS, SuggestNext,
    Suggestion, outcome_note, proposals, read_outcome,
};
pub use overview::{
    Activity, ChangeSum, ChangedPath, EVENTS_PAGE, LOG_CHARS, LogEntry, LogKind, OVERVIEW_LOG,
    OVERVIEW_PATHS, OVERVIEW_TOOLS, Overview, ToolRuns,
};
pub use pin::{MAX_PINS, PIN_CHARS, Pin, excerpt};
pub use plan::{
    Goal, GoalCheck, GoalEvaluation, GoalStatus, GoalVerdict, MAX_GOAL_CHARS, PLAN_PAGE_DONE,
    PlanCounts, PlanPage, Task, TaskBranch, TaskDuty, TaskItem, TaskMerge, TaskOwner, TaskStatus,
    WaitsOn, current_task,
};
pub use run::{
    Background, BackgroundTask, JobInfo, JobResult, LIVE_KINDS, LiveKind, LiveTurn,
    MAX_JOB_NAME_CHARS, STALLED_AFTER_MS, TaskEnd, TaskKind, Turn, TurnFailure, TurnStatus,
    TurnWait, Work, WorkKind, activity, age_words, ago_words, check_job_name, clock_words,
    duration_words, duration_words_secs, job_message, job_name_from_command,
};
pub use summary::{Found, Thread};
pub use team::{
    DeliveryState, GENERAL_ROLE, Joining, KnownAgent, MAX_TEAM_AT_ONCE, MAX_TEAM_MEMBERS,
    MemberRow, QueueEntry, QueueStep, TaskCard, Team, TeamBranch, TeamChange, TeamDelivery,
    TeamEnd, TeamMember, TeamStatus, TeamUsed, conditional_remark, find_task, plan_aside,
    role_name, short_model, task_card, task_in_work, team_call_id,
};
pub use transcript::{
    AgentState, Applied, CHAT_ASKS, ChatLog, DETAIL_KEYS, FAILED_PREFIXES, MAX_MARK_CHARS, Note,
    Retry, RetryRow, Run, RunCard, RunKind, RunMark, SHOWN_CHARS, Span, Subagent, Tone, Tool,
    ToolState, TurnSpend, clip, context_line, marks, note, retry_row, stored_failure, tool_detail,
    turn_spend, unmarked,
};
