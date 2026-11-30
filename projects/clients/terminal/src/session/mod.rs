//! The client's session with the core: `run` is the loop, `actions` what each action
//! does, `answers` what the core answers to commands, `thread` the thread on screen,
//! `tabs` the threads of the other tabs, `saved_tabs` which were open at the last exit,
//! `seen` marking the shown chat read, `web` the web server this process serves.

mod actions;
mod answers;
mod prefs;
mod run;
mod runs;
mod saved_tabs;
mod schedules;
mod seen;
mod tabs;
mod thread;
pub mod web;
mod welcome;

pub use run::{THREAD_SOURCE, run};
