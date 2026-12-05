//! What the agent keeps across conversations: `remember` writes the user's and the
//! project's memory, `recall` reads what ended a problem before in this project.

mod recall;
mod remember;

pub use recall::RecallTool;
pub use remember::Remember;
pub(crate) use remember::project_folder;
