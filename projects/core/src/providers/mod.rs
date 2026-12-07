//! Model providers: one interface for catalogue discovery and streamed chat, with one
//! event type for everything a model sends back.
//!
//! `registry` builds the configured providers and dispatches to their protocol,
//! `openai` (Chat Completions), `responses`, `anthropic` or `google`; `plugged` holds the
//! kinds plugins bring and the sign-ins their programs keep. Each sends a `request`, reaches its server through
//! `transport` and turns what comes back into the events of `output`; `errors` names the
//! failures the agent tells apart, `account` remembers the rate limits an answer reports
//! and reads what an account has left from its own endpoints (`balance`, `usage`),
//! `health` whether each provider's calls are answered, `windows` the context windows a
//! catalogue leaves out.

mod account;
mod anthropic;
pub mod cost;
mod errors;
mod google;
mod health;
pub mod openai;
pub mod output;
pub mod plugged;
mod rate;
mod registry;
mod request;
mod responses;
pub(crate) mod transport;
mod windows;

pub use account::{Account, balance, usage};
#[cfg(test)]
pub use errors::RefusedEffort;
#[cfg(test)]
pub use errors::is_transient;
pub use errors::{
    ProviderError, ProviderErrorKind, is_output_limit, is_refused_effort, is_unsupported_effort,
    is_unsupported_pictures, provider_error, stream_error,
};
pub use health::Health;
#[cfg(test)]
pub use output::{ChatStream, FinishReason};
pub use output::{ModelEvent, ModelOutput, ToolCall, Usage, text_calls, unique_ids};
pub use registry::{Model, ModelProvider, Provider, ProviderRegistry, validate_provider};
pub use request::{ChatMessage, ChatRequest, Picture, ToolSpec};
pub use transport::http::is_loopback;
pub use windows::{known_window, refused_window};
