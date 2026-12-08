//! What a client shows of a project's git state.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::project::DiffStat;
/// What a project's repository looks like now; `None` fields outside a repository.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitInfo {
    /// `None` on a detached head.
    pub branch: Option<String>,
    pub branches: Vec<String>,
    pub worktrees: Vec<Worktree>,
    /// Commits ahead of and behind the upstream, when there is one.
    pub ahead_behind: Option<(u64, u64)>,
    /// Paths relative to the project folder.
    pub changes: Vec<Change>,
    /// The repository's page, from the `origin` remote: https, no credentials.
    #[serde(default)]
    pub web: Option<String>,
    /// Lines added and removed in all changes against the last commit.
    #[serde(default)]
    pub stat: DiffStat,
    /// Outside a repository: the folders right inside the project that are repositories,
    /// by name, so a client can offer to open each as a project of its own.
    #[serde(default)]
    pub repositories: Vec<String>,
}

/// History for a project's Git panel. Remote URLs and their credentials are never returned.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHistory {
    pub commits: Vec<GitCommit>,
    pub stashes: Vec<String>,
    pub remotes: Vec<String>,
    pub upstream: Option<String>,
    /// Stash and pop operate on a whole checkout.
    pub checkout_root: bool,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitCommit {
    pub id: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitPatch {
    pub patch: String,
    pub cut: bool,
}

/// The repository a client's own folder is in, for a status line.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitSummary {
    /// The name of the repository's top folder.
    pub repository: String,
    /// `None` on a detached head.
    pub branch: Option<String>,
    pub commits: u64,
    /// Changed files in the whole repository; an untracked folder counts once.
    pub changed: usize,
    /// Commits ahead of and behind the upstream, when there is one.
    pub ahead_behind: Option<(u64, u64)>,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: Option<String>,
}

/// One branch a chat worked on and what is changed on it: a worktree's branch against
/// the branch it was made from, or the chat's own folder against its last commit.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatBranch {
    /// `None` on a detached head.
    pub branch: Option<String>,
    /// The branch a worktree was made from; `None` for the chat's own folder.
    pub base: Option<String>,
    pub dir: PathBuf,
    pub stat: DiffStat,
}

/// What a chat changed: the branches it and its agents worked on, and the pull requests
/// they opened or linked.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatChanges {
    pub branches: Vec<ChatBranch>,
    pub pulls: Vec<crate::project::ThreadPull>,
}

/// The branch a thread works on in a worktree of its own, beside the folder it started in,
/// until it is merged back or abandoned.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadBranch {
    pub branch: String,
    /// The branch it was made from and is merged back into.
    pub base: String,
    /// The worktree's folder, where the thread's tools work.
    pub dir: PathBuf,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    Conflicted,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    pub kind: ChangeKind,
    /// Whether the index holds a change of it, all or part.
    #[serde(default)]
    pub staged: bool,
}

/// What a change of the repository left: git's own words, and the files a merge or a
/// pull left in conflict.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitOutcome {
    /// Plain and capped; empty when git said nothing.
    pub message: String,
    /// Relative to the project folder.
    pub conflicts: Vec<String>,
}
