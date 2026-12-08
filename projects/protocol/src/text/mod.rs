//! Text as every part of the system handles it the same way: bytes written as hex, text
//! cut to a number of characters, the characters that hide or reorder text, and the keys
//! a text may hold.

mod clip;
mod hex;
mod hidden;
mod keys;
mod list;

pub use clip::clip_chars;
pub use hex::{hex, sha256_hex};
pub use hidden::{is_hidden, is_plain, is_plain_line};
pub use keys::{
    KEY_DOTS, KeySpan, Shown, ShownKey, find_keys, find_keys_growing, mask_keys, show_keys,
};
pub use list::{ListEdit, ListKey, list_edit};
