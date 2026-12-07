//! The Agent group of settings: the model page with its subagent tiers, and chat.

mod chat;
mod connect;
mod model;
mod model_tiers;

pub use chat::ChatPage;
pub use connect::{ConnectForm, MissingPlugins};
pub use model::ModelPage;
