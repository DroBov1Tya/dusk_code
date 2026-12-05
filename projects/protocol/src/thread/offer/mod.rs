//! What the agent offers the user in a chat: a new session to start, and the likely next
//! message.

mod proposal;
mod suggestion;

pub use proposal::{
    MAX_PENDING_PROPOSALS, MAX_PROPOSAL_BRIEF, MAX_PROPOSAL_TITLE, PROPOSE_SESSION_TOOL, Proposal,
    ProposalCalls, ProposalState, ProposeSession, outcome_note, proposals, read_outcome,
};
pub use suggestion::{SUGGEST_NEXT_TOOL, SUGGESTION_CHARS, SuggestNext, Suggestion};
