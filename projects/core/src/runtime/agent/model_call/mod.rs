//! One model call and what watches it: `generation` streams the response, `rate` meters
//! its output, `thinking` cuts a call that thinks without end, and `vision` asks once
//! whether a model sees pictures.

pub mod generation;
pub(super) mod rate;
pub(super) mod thinking;
pub(super) mod vision;
