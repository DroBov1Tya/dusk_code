//! File tools: read, search, edit and write files inside the tool scope, ask the change
//! ledger what changed, and map what lies where in the project. A command may change
//! files too; the sandbox confines it to the same folders.

mod change;
mod changes;
mod graph;
mod known;
mod read;
mod search;
mod text;

pub use change::{EditFile, WriteFile};
pub use changes::Changes;
pub use graph::ProjectGraph;
pub use read::ReadFile;
pub use search::SearchFiles;
pub use text::read_text;
