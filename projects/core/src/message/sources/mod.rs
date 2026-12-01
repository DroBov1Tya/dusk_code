//! A chat's sources: long pastes and files kept in the `sources` folder of its workspace.
//! A message carries only a tag naming one. The model reads a source with the user's
//! message it came with, once; it stays in the history as part of that message. A pinned
//! one goes with each of the user's messages, never with a message of an agent, a job or
//! the goal, and a request carries it in full once.
//!
//! `store` keeps them (`ThreadSources`), `paths` finds picture paths in pasted text,
//! `picture` decodes and shrinks pictures, `reader` gives one out in parts
//! for a client to read, and `block` builds what a message adds of them.

mod block;
mod paths;
mod picture;
mod reader;
mod store;
#[cfg(test)]
mod tests;

pub use block::{Sent, SourceBlock};
pub(crate) use picture::picture;
pub(crate) use store::{FOLDER, clean_name};
pub use store::{HostFiles, ThreadSources};
