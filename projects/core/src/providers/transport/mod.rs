//! How a provider reaches its server: the HTTP client every protocol shares, how its
//! requests are let in (`auth`), and the decoder of the event streams they answer with.

pub mod auth;
pub mod http;
pub mod shape;
pub mod sse;
