//! The Agent group of settings: the model page with its subagent tiers, chat, and the
//! plugins' own settings.

mod chat;
mod connect;
mod model;
mod model_tiers;
pub mod plugins;

pub use chat::ChatPage;
pub use connect::{ConnectForm, MissingPlugins};
pub use model::ModelPage;
pub use plugins::PluginsPage;
