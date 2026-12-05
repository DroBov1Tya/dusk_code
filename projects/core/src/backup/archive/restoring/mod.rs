//! Restoring an archive offline: staged, verified, then swapped into place by a
//! transaction that recovers after a crash.

pub(super) mod restore;
pub(super) mod transaction;
pub(super) mod verify;
