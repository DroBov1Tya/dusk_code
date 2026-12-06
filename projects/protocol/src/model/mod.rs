//! What a model streams and does, what it costs, and the providers that offer it.
//!
//! - `stream`: the events a model streams and its tool calls;
//! - `spend`: usage, cost and the limits of an account;
//! - `provider`: the models a provider offers, its health and its failures;
//! - `effort`: how hard a model reasons.

mod effort;
mod provider;
mod spend;
mod stream;

pub use effort::{Effort, gemini_takes_levels};
pub use provider::{
    Balance, CallHealth, CheckFailure, Model, ProviderErrorKind, ProviderFailure, ProviderHealth,
    ProviderStatus, ProviderWaitKind, chats_moved_note,
};
pub use spend::{
    Cost, CostSource, PlanWindow, RateLimit, RateLimits, Usage, UsageUnit, WARN_PERCENT,
    WindowAmount, WindowKind, WindowSource, reset_words,
};
pub use stream::{FinishReason, ModelEvent, ToolCall};
