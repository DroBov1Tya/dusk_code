//! Commands a client sends as a message: a known `/word` at the very start, optionally
//! followed by an argument. Anything else is an ordinary message, `/etc/hosts` included.
//!
//! Each command has a file of its own with what it does. Thread commands (`thread`) run
//! in the thread, in order with its messages; client commands (`client`) answer the
//! client at once, which only shows the answer.

mod client;
mod command;
mod thread;

use self::client::{context, model, resume, settings};
use self::thread::{compact, goal, undo};

pub use self::thread::graph::instruction as graph_instruction;

pub use command::{answer, parse, run_in_thread};
pub use context::{
    ContextDetail, ContextReport, McpServerDetail, MemoryFile, report as context_report,
};
