//! A thread at work: its turns, what it is doing right now and its background commands.

mod background;
mod job;
mod live;
mod turn;

pub use background::{Background, BackgroundTask, TaskEnd, TaskKind};
pub use job::{
    JobInfo, JobResult, MAX_JOB_NAME_CHARS, check_job_name, job_message, job_name_from_command,
};
pub use live::{LIVE_KINDS, LiveKind, LiveTurn, STALLED_AFTER_MS, Work, WorkKind, activity};
pub use turn::{
    Turn, TurnFailure, TurnStatus, TurnWait, age_words, ago_words, clock_words, duration_words,
    duration_words_secs,
};
