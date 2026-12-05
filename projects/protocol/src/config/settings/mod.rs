//! The settings window every client draws: the `Settings` it shows, its pages and their
//! rows, and the search over them.

mod pages;
mod panel;
mod rows;

pub use pages::{SettingsGroup, SettingsPage};
pub use panel::{ModeInfo, Settings, ToolInfo, ToolKind};
pub use rows::{SearchHit, SettingRow, search};
