//! Release channels, the newest release, the apps an update covers and how far an
//! install got.

mod apps;
mod channel;
mod info;
mod install;

pub use apps::{App, AppVersion, Installed, TagVersion, tag_version};
pub use channel::Channel;
pub use info::UpdateInfo;
pub use install::{InstallProgress, InstallStage};
