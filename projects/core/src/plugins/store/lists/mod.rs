//! Where listings come from: the official list and the mirrors the user added, each
//! signed by its key, and the sources without a key, held to what they pin.

pub mod add;
pub(super) mod guard;
pub mod index;
pub(super) mod source;
