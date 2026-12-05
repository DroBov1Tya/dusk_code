//! One thread's agent: the loop of model calls and tool calls, compaction of its context,
//! the `messages` that reach it (inbox, mailboxes, and the `mail` between agents), and
//! the `model_call` it makes, with what watches that call.

// Named after its primary item, `Agent`, as the style guide asks.
#[allow(clippy::module_inception)]
mod agent;
mod compaction;
mod messages;
mod model_call;
mod repeats;
mod skill_nudge;

pub(crate) use agent::Admit;
pub use agent::{Agent, Decision, Recovered};
pub use compaction::Keep;
pub(crate) use compaction::Loaded;
pub use messages::inbox::{Inbox, Input, Stop};
pub(crate) use messages::mail::MAX_AGENT_MESSAGES;
pub use messages::mailboxes::{Mailbox, Mailboxes};
pub use model_call::generation;
pub(crate) use repeats::TestOutcome;
