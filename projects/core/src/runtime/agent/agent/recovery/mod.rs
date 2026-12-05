//! How a turn outlasts failures: `retry` paces a model call tried again, `wait` sleeps
//! through a provider that is down for a while, `resume` goes on with a turn a stopped
//! process left running, and `save` keeps how a turn ended while the database is busy.

pub(super) mod resume;
pub(super) mod retry;
pub(super) mod save;
pub(super) mod wait;
