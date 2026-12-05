//! What the process and its data take on this machine, and its clock.

mod clock;
mod report;

#[cfg(not(target_arch = "wasm32"))]
pub use clock::now_ms;
pub use report::{Children, ProcessUsage, SystemReport, UsageBucket};
