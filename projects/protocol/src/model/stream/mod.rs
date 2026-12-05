//! What a model streams: its events, how it finished and the tool calls it makes.

mod call;
mod event;

pub use call::ToolCall;
pub use event::{FinishReason, ModelEvent};
