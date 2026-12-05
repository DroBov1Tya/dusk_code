//! The team's branches: the `integration` branch isolated tasks land on, the `branch`
//! and worktree of each isolated task, the merge `queue` that lands them one at a time,
//! and the `delivery` question that takes the team branch into the user's.

pub(super) mod branch;
pub(super) mod delivery;
pub(super) mod integration;
pub(super) mod queue;
