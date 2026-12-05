//! What the team tells: `lead_lines` for the lead, `events` for the clients, and `clean`,
//! which takes secrets out of every text forwarded between threads.

pub(super) mod clean;
pub(super) mod events;
pub(super) mod lead_lines;
