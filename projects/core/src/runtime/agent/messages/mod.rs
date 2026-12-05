//! The messages that reach an agent: `inbox`, client input as the thread sees it;
//! `mailboxes`, live threads by ID so one can reach another; and `mail`, messages
//! between agents and an agent's answer back to its asker.

pub(super) mod inbox;
pub(super) mod mail;
pub(super) mod mailboxes;
