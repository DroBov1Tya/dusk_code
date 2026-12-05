//! A ChatGPT plan: the sign-in with a ChatGPT account (`sign_in`) and the Responses API
//! it opens (`responses`).

mod responses;
pub mod sign_in;

pub use responses::ChatGpt;
