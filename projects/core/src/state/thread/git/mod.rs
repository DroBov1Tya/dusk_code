//! A thread's git: the worktree it works in when it branched off its folder, and the pull
//! requests of the chat.

pub(super) mod pulls;
mod worktrees;

pub use pulls::slim_pull;
pub use worktrees::ThreadWorktree;

use super::{State, threads, timestamp_ms};
