//! What the user edits as files under the config folder: skills and agents, read as one
//! graph of nodes (`nodes`), the prompts of the modes and what a message names with `@`
//! (`prompts`), and the history of skill edits (`history`).

pub mod history;
mod nodes;
mod prompts;

pub use self::nodes::{agents, graph, packs, skills};
pub use self::prompts::{mentions, modes};
