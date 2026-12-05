//! The computer tools themselves: each a file, and `batch`, several of them in one call.
//! They act through `screen` and `step` one level up.

mod batch;
pub(super) mod click;
mod physical_input;
mod press_keys;
mod screenshot;
mod type_text;

pub use batch::ComputerActions;
pub use click::Click;
pub use physical_input::PhysicalInput;
pub use press_keys::PressKeys;
pub use screenshot::Screenshot;
pub use type_text::TypeText;
