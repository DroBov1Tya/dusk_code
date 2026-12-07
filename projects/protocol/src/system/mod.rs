//! What the process and its data take on this machine, what the system lets it do, and
//! its clock.

mod clock;
mod permissions;
mod preview;
mod report;

#[cfg(not(target_arch = "wasm32"))]
pub use clock::now_ms;
pub use permissions::{
    Permission, PermissionKind, PermissionStatus, PermissionsReport, PermissionsRequest,
};
pub use preview::LinkPreview;
pub use report::{Children, ProcessUsage, SystemReport, UsageBucket};
