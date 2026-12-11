//! The models a thread talks to: `model_choice`, the provider and model each chat is on,
//! and `tiers`, the strong, default and weak models a subagent may be asked on.

pub mod model_choice;
mod sizes;
pub mod tiers;
