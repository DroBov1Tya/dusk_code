//! How the chat draws the text of a message: links and pictures over http(s) only, the
//! coloured labels, media cards, hidden keys, the buttons on code blocks and pull request chips.

pub mod code;
pub mod keys;
pub mod links;
pub(super) mod marks;
pub(super) mod media;
pub mod pull_link;
