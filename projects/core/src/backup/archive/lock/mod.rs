//! The locks around an offline restore and around `duskcode remove`, and which data
//! roots two paths share, which a lock is checked against.

pub(super) mod overlap;
pub(super) mod removal_guard;
pub(super) mod restore_guard;
