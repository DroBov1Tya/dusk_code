//! What is said in a thread: its messages, those waiting for the next turn or kept
//! unsent, what compactions left of the older ones, the stubs sent in place of old tool
//! results and the shaped text sent in place of command output, the points it can be
//! undone to, the sources attached to it and the messages the user pinned. `waiting` holds
//! the messages not taken in or not sent yet, `compaction` what stands in for older ones.

mod compaction;
mod fork;
pub mod messages;
mod pins;
mod sources;
mod undo;
mod waiting;

pub use compaction::{CallEnd, Compaction, Ended, NewStub, ShapedResult, Stub, saved_tokens};
pub use messages::{Message, MessageRole, calls_of, estimate_bytes, estimate_tokens};
pub use sources::Source;
pub use undo::UndoPoint;
pub use waiting::{Delivery, LocalUnsent, PendingMessage};

use super::{State, timestamp_ms};
