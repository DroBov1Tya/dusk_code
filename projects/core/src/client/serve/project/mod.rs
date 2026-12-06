//! Requests about projects: their files, their repository, the pull requests of the
//! project and of each of its chats, and the runs that describe a project into its graph.

pub(super) mod git;
pub(super) mod graph_runs;
pub(super) mod projects;
pub(super) mod pulls;
pub(super) mod thread_pulls;
