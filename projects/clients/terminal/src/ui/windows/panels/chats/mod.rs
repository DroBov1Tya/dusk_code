//! The chats panels: the chats list with a preview of the chosen chat (`threads`), the
//! archive inside it (`archive`), and the small windows of the chats work (`sheet`).

mod archive;
pub mod sheet;
#[cfg(test)]
mod tests;
mod threads;

pub use threads::{PULL_MARK, draw_threads};
