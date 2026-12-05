//! The thread's own history for the model: `read_history` reads its messages, and with
//! `result` one stored tool result (`stored_result`).

mod read_history;
mod stored_result;

pub use read_history::ReadHistory;
