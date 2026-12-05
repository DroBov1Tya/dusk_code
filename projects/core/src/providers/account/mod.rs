//! What a provider account has and allows: the rate limits its answers report (`limits`),
//! the money left on it (`balance`) and the usage windows of a subscription (`usage`),
//! read from the provider's own endpoints.

pub mod balance;
pub(super) mod limits;
pub mod usage;

pub use limits::Account;
