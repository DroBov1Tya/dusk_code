//! The Workspace group of settings: memory, about me and version control.

mod about_me;
mod memory;
mod version_control;

pub use about_me::AboutMe;
pub use memory::Memory;
pub use version_control::VersionControl;
