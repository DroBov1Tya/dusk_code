//! Projects: named folders the user works in, their git state, diffs and files.
//!
//! - `repo`: git state, pull requests and CI;
//! - `changes`: diffs, unified diffs read back and the change ledger;
//! - `graph`: what agents wrote about a project's files, as a client draws it.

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
mod changes;
mod files;
pub mod graph;
mod path;
mod removal;
mod repo;
mod schedule;

pub use archive::{Archive, ArchiveEffect, ArchivedChat, ArchivedProject};
pub use changes::{
    DiffKind, DiffLine, DiffStat, EditKind, FileChange, FileDiff, Hunk, MAX_FILE_CHANGES,
    rewritten, rewritten_parts, unified_counts, unified_hunks,
};
pub use files::{
    FileEntry, FileStamp, FileText, MAX_EDIT_BYTES, MAX_PREVIEW_BYTES, OutputFile, OutputKind,
    OutputPreview,
};
pub use graph::{
    GraphAsk, GraphBranch, GraphCommit, GraphEdge, GraphEdges, GraphEntry, GraphFile, GraphFix,
    GraphHit, GraphLink, GraphMark, GraphNode, GraphOverview, GraphProgress, GraphRun,
    GraphRunState, GraphTree, Reach,
};
pub use path::{PathCompletion, PathEntry};
pub use removal::{KeptBranch, ProjectRemoval};
pub use repo::{
    Change, ChangeKind, ChatBranch, ChatChanges, Check, CheckStage, CheckState, Checks,
    CommitPatch, Forge, ForgeOffer, ForgeSignIn, ForgeStatus, GitCommit, GitHistory, GitInfo,
    GitOutcome, GitSummary, PullState, PullStatus, PullSummary, RepositoryStatus, ThreadBranch,
    ThreadPull, Worktree, pull_number, pull_numbers,
};
pub use schedule::{
    Clock, DAY_NAMES, EVERY_DAY, MAX_INTERVAL_MINUTES, MAX_PROMPT_CHARS, MAX_SCHEDULES,
    MIN_INTERVAL_MINUTES, Repeat, RepeatKind, SCHEDULE_USAGE, Schedule, ScheduleDraft, WEEKDAYS,
    WEEKENDS, When, interval_name, parse_schedule,
};
