//! The Safety group of settings: approvals, secrets and limits.

mod approvals;
mod limits;
mod secrets;

pub use approvals::Safety;
pub use limits::Limits;
pub use secrets::Secrets;
