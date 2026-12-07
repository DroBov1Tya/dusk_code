//! Providers as the user sets them up: their kinds, the secrets a client may know of and
//! the model tiers picked from them.

mod kind;
mod secrets;
mod tiers;

pub use kind::{MOVED_KINDS, ProviderKind, ProviderType};
pub use secrets::{HUGGINGFACE, SecretInfo, SecretsInfo};
pub use tiers::{
    ModelTier, ModelTiers, RESERVED_NAME, RESERVED_NAME_WARNING, TierState, TierStates,
    is_model_name, is_reserved_name,
};
