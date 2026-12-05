//! The checks of a task and a run, none of them a model call of the core: the command
//! `gate` and the user's one yes for it (`allow`), the independent `review`, the
//! `critic` at the end of a run, and the `footer` lines all of them read.

pub(super) mod allow;
pub(super) mod critic;
pub(super) mod footer;
pub(super) mod gate;
pub(super) mod review;
