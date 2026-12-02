//! Drawing the app. The statistics rail fills the left edge on a colour of its own; the
//! thread and the message card take the rest, with air between them and no rule.

mod frame;
mod layout;
mod loader;
mod sidebar;
#[cfg(test)]
mod sizes_tests;
mod text;
pub mod theme;
mod thread;
mod windows;

pub use frame::{draw, tab_title};
pub use text::diff::summary as changes_summary;
