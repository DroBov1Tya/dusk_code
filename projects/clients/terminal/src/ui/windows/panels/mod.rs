//! Panels over the transcript, one file each; `frame` picks the one to draw.

mod archive;
#[cfg(test)]
mod chats_tests;
mod connection;
mod context;
mod diff;
mod files;
mod folder_sheet;
mod frame;
mod graph;
#[cfg(test)]
mod graph_shots;
mod help;
mod jobs;
mod models;
pub mod overview;
mod paste;
mod plugins;
mod projects;
mod schedule_editor;
mod schedules;
mod sheet;
#[cfg(test)]
mod sheet_shots;
mod source;
mod threads;
mod unsent;
mod update;
mod work;
mod workshop;

pub use frame::{draw, fit};
