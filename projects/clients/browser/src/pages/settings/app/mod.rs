//! The App group of settings: appearance, notifications, updates and usage, advanced.

mod advanced;
mod appearance;
mod notifications;
mod system;

pub use advanced::Advanced;
pub use appearance::Appearance;
pub use notifications::Notifications;
pub use system::{Updates, Usage};
