//! A project's folder as a client sees it: one folder of its tree at a time, a text file
//! the user edits, the changes as a diff, and what the agents left behind.

pub(super) mod diff;
pub(super) mod edit;
pub(super) mod files;
pub(super) mod outputs;
