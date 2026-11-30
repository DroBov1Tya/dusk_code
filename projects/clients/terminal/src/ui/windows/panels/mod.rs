//! Panels over the transcript, one file each; `frame` picks the one to draw.

mod connection;
mod context;
mod diff;
mod files;
mod frame;
mod help;
mod jobs;
mod models;
pub mod overview;
mod paste;
mod plugins;
mod projects;
mod schedule_editor;
mod schedules;
mod folder_sheet;
#[cfg(test)]
mod sheet_shots;
mod source;
mod threads;
mod unsent;
mod update;
mod workshop;

pub use frame::{draw, fit, window};
