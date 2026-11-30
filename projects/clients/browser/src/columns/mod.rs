//! The columns beside the main view. The left one lists projects, chats and pages; the
//! right one belongs to a chat and lives in `chat::inspector`.

mod chat_pulls;
mod sidebar;

pub use sidebar::Sidebar;

mod workspace;
pub use workspace::Workspace;
