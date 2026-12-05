//! Panels over the transcript; `frame` picks the one to draw. A panel is a file of its
//! own, or a directory when several panels share an area:
//!
//! - `chats`: the chats list, its archive and the small windows of the chats work;
//! - `folders`: the panels about projects and their folders, in one window;
//! - `overview`: /overview with /context and /jobs;
//! - `providers`: /model and /connect;
//! - `work`: the team's panels; `workshop`: the store and the skill packs.

mod chats;
mod folders;
mod frame;
mod help;
pub mod overview;
mod paste;
mod plugins;
mod providers;
mod schedules;
mod source;
mod unsent;
mod update;
mod work;
mod workshop;

pub use frame::{draw, fit};
