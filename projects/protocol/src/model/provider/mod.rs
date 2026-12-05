//! The providers that offer models: their models, health and balance, and why a call to
//! one failed.

mod error;
mod models;

pub use error::{ProviderErrorKind, ProviderFailure, ProviderWaitKind};
pub use models::{
    Balance, CallHealth, CheckFailure, Model, ProviderHealth, ProviderStatus, chats_moved_note,
};
