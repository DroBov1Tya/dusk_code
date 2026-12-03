//! What a release brings beside the binary: its resources, checked against the tag on
//! GitHub, their sync into the config folder, installing a newer release for every app
//! of this machine, looking for one in the background, and telling a start that failed
//! because another app is newer.

pub mod app_update;
pub mod apps;
pub mod both;
pub mod complete;
pub mod mismatch;
pub mod notes;
pub mod resources;
pub mod shipped;
pub mod update;
pub mod watch;
