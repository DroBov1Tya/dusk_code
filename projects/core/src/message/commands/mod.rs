//! Commands a client sends as a message: a known `/word` at the very start, optionally
//! followed by an argument. Anything else is an ordinary message, `/etc/hosts` included.
//!
//! Each command has a file of its own with what it does. Thread commands run in the
//! thread, in order with its messages; client commands answer the client at once, which
//! only shows the answer.

mod command;
mod compact;
mod context;
mod goal;
mod graph;
mod model;
mod resume;
mod settings;
mod undo;

pub use command::{answer, parse, run_in_thread};
pub use context::{
    ContextDetail, ContextReport, McpServerDetail, MemoryFile, report as context_report,
};
