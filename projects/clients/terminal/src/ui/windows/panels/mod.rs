//! Panels over the transcript, one file each; `frame` picks the one to draw.

#[cfg(test)]
mod chats_tests;
mod connection;
mod context;
mod diff;
mod frame;
mod help;
mod jobs;
mod models;
pub mod overview;
mod paste;
mod plugins;
mod schedules;
mod sheet;
mod source;
mod threads;
mod unsent;
mod update;
mod work;
mod workshop;

pub use frame::{draw, fit, window};
