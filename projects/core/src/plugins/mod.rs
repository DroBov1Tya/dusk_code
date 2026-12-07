//! Plugins: what the community adds to duskcode without changing its code. A plugin is a
//! folder under `rules/plugins/` with a `plugin.yml`; switched on under `plugins:` in the
//! config, it can bring skills and agents, MCP servers for tools, providers, hooks run
//! when something happens in a thread, and a platform such as a chat bot. Its programs
//! run as processes of their own, so no plugin runs inside the core.
//!
//! - `installed` — the plugins in the rules folder: `manifest` (what `plugin.yml` says),
//!   `catalog` (finding plugins and applying those that are on) and `install` (their
//!   skills and agents in the config folder);
//! - `hooks` — programs run on thread events;
//! - `buttons` — buttons in the window's places, and what a press of one does;
//! - `platform` — programs that bring the user in from elsewhere;
//! - `ui` — programs that draw parts of the window;
//! - `interface` — programs that open a whole desktop interface of their own;
//! - `process` — a plugin's programs as they run: `isolation` (how every program is
//!   confined) and `lines` (reading a program's lines with a hard cap);
//! - `broker` — a plugin's only way to the network, which holds its keys;
//! - `contract` — calling a program that serves a contract, once per call;
//! - `store` — installing plugins from the signed store.

pub mod broker;
pub mod buttons;
pub mod contract;
pub mod hooks;
mod installed;
pub mod interface;
pub mod platform;
mod process;
pub mod store;
pub mod ui;

use self::installed::install;
pub use self::installed::{catalog, manifest};
pub use self::process::isolation;
use self::process::lines;

pub use buttons::Buttons;
pub use catalog::{PluginInfo, Plugins};
pub use hooks::Hooks;
pub use isolation::Isolation;
pub use manifest::HookEvent;
pub use platform::Platforms;
pub use ui::UiHost;
