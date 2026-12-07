//! The files a release carries beside the binary: its resources, checked against the
//! repository at the release's tag, the ones synced into the rules folder, and the
//! desktop app's entry in the applications list on Linux.

pub mod complete;
pub mod desktop_entry;
pub mod resources;
pub mod shipped;
