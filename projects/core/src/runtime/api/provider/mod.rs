//! The calls about providers: connecting and forgetting them (`providers`), signing in to
//! a plugin's kind of provider (`sign_in`), and the model threads talk to (`model`).

pub(super) mod model;
pub(super) mod providers;
pub(super) mod sign_in;
