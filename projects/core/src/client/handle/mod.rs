//! `Client`, one client's handle on the core, and its part per area: the calls a client
//! makes, each sent over its connection and answered by `serve`.

pub(super) mod catalog;
pub(super) mod connection;
pub(super) mod plugins;
pub(super) mod projects;
pub(super) mod settings;
pub(super) mod terminal;
pub(super) mod threads;
pub(super) mod work;
