//! The plugins in the rules folder: what each `plugin.yml` says, finding them and
//! applying those that are on, and their skills and agents in the config folder.

pub mod catalog;
mod fields;
pub(super) mod install;
pub mod manifest;
