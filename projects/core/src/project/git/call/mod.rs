//! How git is called: what a client names checked against an allowlist first, then git
//! run with an argument vector, no shell, no prompts and a time limit.

pub(super) mod check;
pub(super) mod run;
