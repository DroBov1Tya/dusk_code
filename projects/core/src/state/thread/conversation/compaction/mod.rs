//! What stands in for older parts of a thread when the model is sent its history:
//! compactions of old messages, stubs for old tool results and shaped command output.

mod compactions;
mod shaped;
mod stubs;

pub use compactions::Compaction;
pub use shaped::ShapedResult;
pub use stubs::{CallEnd, Ended, NewStub, Stub, saved_tokens};

use super::{Message, State, messages};
