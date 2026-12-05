//! Messages that wait: those a client or another agent sent that the thread has not taken
//! in yet, and durable client messages not offered to any provider.

mod local_unsent;
mod pending;

pub use local_unsent::LocalUnsent;
pub use pending::{Delivery, PendingMessage};

use super::{Message, State, messages, sources, timestamp_ms};
