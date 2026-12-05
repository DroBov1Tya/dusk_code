//! Projects: named folders the user works in, their git state, diffs and files.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The longest name and description a project may have, in characters.
pub const MAX_NAME_CHARS: usize = 80;

pub const MAX_DESCRIPTION_CHARS: usize = 2000;

/// What a project's environment variables may hold.
pub const MAX_ENV_VARS: usize = 64;

pub const MAX_ENV_NAME_CHARS: usize = 64;

pub const MAX_ENV_VALUE_BYTES: usize = 8 * 1024;

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Absolute and resolved, with no symbolic links.
    pub dir: PathBuf,
    /// Unix timestamp in milliseconds.
    pub created_at: i64,
}

mod archive;
mod diff;
mod files;
mod forge;
mod git;
pub mod graph;
mod ledger;
mod path;
mod removal;
mod schedule;
mod unified;

pub use archive::{Archive, ArchiveEffect, ArchivedChat, ArchivedProject};
pub use diff::{DiffKind, DiffLine, DiffStat, FileDiff, Hunk};
pub use files::{
    FileEntry, FileStamp, FileText, MAX_EDIT_BYTES, MAX_PREVIEW_BYTES, OutputFile, OutputKind,
    OutputPreview,
};
pub use forge::{
    Check, CheckStage, CheckState, Checks, Forge, ForgeOffer, ForgeSignIn, ForgeStatus, PullState,
    PullStatus, PullSummary, RepositoryStatus, ThreadPull, pull_number, pull_numbers,
};
pub use git::{
    Change, ChangeKind, CommitPatch, GitCommit, GitHistory, GitInfo, GitOutcome, GitSummary,
    ThreadBranch, Worktree,
};
pub use graph::{
    GraphAsk, GraphBranch, GraphCommit, GraphEntry, GraphFile, GraphFix, GraphHit, GraphLink,
    GraphMark, GraphNode, GraphOverview, GraphTree, Reach,
};
pub use ledger::{EditKind, FileChange, MAX_FILE_CHANGES};
pub use path::{PathCompletion, PathEntry};
pub use removal::{KeptBranch, ProjectRemoval};
pub use schedule::{
    Clock, DAY_NAMES, EVERY_DAY, MAX_INTERVAL_MINUTES, MAX_PROMPT_CHARS, MAX_SCHEDULES,
    MIN_INTERVAL_MINUTES, Repeat, RepeatKind, SCHEDULE_USAGE, Schedule, ScheduleDraft, WEEKDAYS,
    WEEKENDS, When, interval_name, parse_schedule,
};
pub use unified::{rewritten, rewritten_parts, unified_counts, unified_hunks};
