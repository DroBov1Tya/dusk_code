//! The provider panels: /model with the models of every provider, and /connect with the
//! fields a provider needs.

mod connection;
mod models;

pub use connection::connection;
pub use models::{model_hints, models};
