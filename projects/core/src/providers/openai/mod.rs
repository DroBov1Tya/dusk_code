//! OpenAI-compatible Chat Completions API (OpenAI, LiteLLM, vLLM and others), and the
//! Responses API on a ChatGPT plan with the sign-in that opens it.

mod chatgpt;
mod client;
mod request;
mod stream;

pub use chatgpt::{ChatGpt, sign_in};
pub use client::OpenAiCompatible;
