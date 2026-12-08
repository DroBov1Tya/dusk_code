//! A project's repository: its git state as a client shows it, and its pull requests and
//! CI from whichever forge serves its remote.

mod forge;
mod git;

pub use forge::{
    Check, CheckStage, CheckState, Checks, Forge, ForgeOffer, ForgeSignIn, ForgeStatus, PullState,
    PullStatus, PullSummary, RepositoryStatus, ThreadPull, pull_number, pull_numbers,
};
pub use git::{
    Change, ChangeKind, ChatBranch, ChatChanges, CommitPatch, GitCommit, GitHistory, GitInfo,
    GitOutcome, GitSummary, ThreadBranch, Worktree,
};
