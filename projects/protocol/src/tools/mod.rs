//! What tools hand back and ask for: results, approvals, questions and cards.
//!
//! - `question`: the agent's question and its answer;
//! - `call`: how a call is named and followed in every client.

mod approval;
mod call;
mod card;
mod description;
mod question;
mod result;

pub use approval::{ApprovalRequest, ApprovalStep, Decision, Request};
pub use call::{
    EDIT_FILE, MCP_SEPARATOR, WRITE_FILE, is_agent_tool, is_edit_tool, mcp_call, phrase,
};
pub use card::{Card, CardKind};
pub use description::{
    DESCRIPTION, DESCRIPTION_CHARS, call_description, streamed_string, tidy_description,
};
pub use question::{
    Answered, Asked, DECLINED, MAX_OPTION_CHARS, MAX_OPTIONS, MAX_QUESTION_CHARS, MIN_OPTIONS,
    Question, QuestionQueue, SKIPPED,
};
pub use result::{ToolResult, WindowAccess};
