//! What the agent puts to the user: a question with options (`ask_user`), the likely
//! next message (`suggest_next`) and a new session to start (`propose_session`).

mod ask_user;
pub(crate) mod propose_session;
mod suggest_next;

pub use ask_user::{AskUser, Question};
pub use propose_session::ProposeSession;
pub use suggest_next::SuggestNext;
