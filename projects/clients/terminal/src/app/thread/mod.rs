//! What the open thread holds besides the box: its transcript, the standing goal, the
//! queue of messages waiting for the turn, a question asked, requests for approval and what
//! the chats list asks of the core. The transcript holds its entries, their image cards and
//! what each entry offers.

pub mod approval;
pub mod goal;
pub mod poll;
pub mod queue;
pub mod requests;
pub mod transcript;

use super::*;
