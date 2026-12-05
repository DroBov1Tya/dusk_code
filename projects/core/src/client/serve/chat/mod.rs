//! Requests about chats: one thread and its work, the user's own runs in it, the archive,
//! scheduled runs and unread marks.

pub(super) mod archive;
pub(super) mod schedules;
pub(super) mod thread;
pub(super) mod unread;
pub(super) mod user_runs;
pub(super) mod work;
