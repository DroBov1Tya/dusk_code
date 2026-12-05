//! The client's session with the core: `run` is the loop, `actions` what each action
//! does, `answers` what the core answers to commands, `thread` the thread on screen and
//! marking it read, `tabs` the threads of the other tabs and which were open at the last
//! exit, `web` the web server this process serves.

mod actions;
mod answers;
mod prefs;
mod run;
mod runs;
mod schedules;
mod tabs;
mod thread;
pub mod web;
mod welcome;

pub use run::{THREAD_SOURCE, run};
