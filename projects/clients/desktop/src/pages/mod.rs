//! The pages of the middle column: the chat, the archive, the files the agents made, Customize, the
//! settings, the review of changes, a file open in full, the team of a chat's plan, and the welcome of a clean install. The workspace chooses which one shows;
//! `start_failed` is the window shown instead of it when the core does not start.

pub mod archive;
pub mod artifacts;
pub mod chat;
pub mod customize;
pub mod file;
pub mod graph;
pub mod review;
pub mod schedules;
pub mod settings;
pub mod start_failed;
pub mod team;
pub mod welcome;
