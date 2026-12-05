//! Providers as the user sets them up: their kinds, the secrets a client may know of and
//! the model tiers picked from them.

mod kind;
mod secrets;
mod tiers;

pub use kind::ProviderKind;
pub use secrets::{HUGGINGFACE, SecretInfo, SecretsInfo};
pub use tiers::{ModelTier, ModelTiers, TierState, TierStates, is_model_name};
