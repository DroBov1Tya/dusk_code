//! The transcript of a chat: its items with the tool steps folded, what a step changed
//! in a file or a skill under it, and the working row of a running turn.

pub mod blocks;
pub mod file_diff;
pub mod skill_change;
mod spark;
pub mod working;
