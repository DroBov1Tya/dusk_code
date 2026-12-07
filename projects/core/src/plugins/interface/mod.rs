//! Plugins that bring a whole desktop interface: a program that opens and owns its own
//! window and speaks the protocol to the core as a client of its own, with the scope
//! `Scope::interface(needs)`. Only the desktop app starts one (`docs/plugins.md`,
//! "Interfaces"); here is what `plugin.yml` says of it, what the user agrees to, and what
//! the launcher is handed to start it.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use anyhow::{Result, ensure};
use dusk_protocol::plugin::Client;
use serde::Deserialize;

use super::isolation::Isolation;
pub use crate::client::Need;

/// In characters: a row in Settings, not a description.
pub const MAX_TITLE: usize = 40;

/// `interface:` in `plugin.yml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Interface {
    /// The program, then its arguments; `./` is the plugin's folder.
    pub command: Vec<String>,
    /// Shown in Settings → Appearance → Interface.
    pub title: String,
    /// What it may ask beyond what a browser may, each a line the user agrees to.
    #[serde(default)]
    pub needs: Vec<Need>,
}

impl Interface {
    /// Its needs sorted, as they are compared and shown.
    pub fn sorted_needs(&self) -> Vec<Need> {
        self.needs
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
}

/// The rules of `interface:`; `clients` and the other parts of the manifest are checked
/// with it, since an interface is the plugin's whole reason to run.
pub fn check(interface: &Interface, clients: &[Client], others: Others) -> Result<()> {
    ensure!(
        !others.provides && !others.platform && !others.ui,
        "an interface plugin cannot also have provides, a platform or ui (yet)"
    );
    ensure!(
        !interface.command.is_empty() && interface.command.iter().all(|word| !word.is_empty()),
        "the interface has no command"
    );
    ensure!(
        is_title(&interface.title),
        "the interface needs a title of one line of up to {MAX_TITLE} characters"
    );
    let mut seen = BTreeSet::new();
    for need in &interface.needs {
        ensure!(
            seen.insert(need),
            "the interface names the need {} twice",
            name(*need)
        );
    }
    ensure!(
        clients.is_empty() || clients.contains(&Client::Gui),
        "an interface opens only in the desktop app: clients must be empty or name gui"
    );
    Ok(())
}

/// The parts of a manifest an interface plugin may not also have.
#[derive(Debug, Clone, Copy, Default)]
pub struct Others {
    pub provides: bool,
    pub platform: bool,
    pub ui: bool,
}

/// One line, not padded, of up to `MAX_TITLE` characters with none hidden or turning the
/// text around.
pub fn is_title(title: &str) -> bool {
    !title.trim().is_empty()
        && title.trim() == title
        && title.chars().count() <= MAX_TITLE
        && dusk_protocol::text::is_plain_line(title)
}

/// The word `plugin.yml` and the store's list use for `need`.
pub fn name(need: Need) -> &'static str {
    match need {
        Need::Terminal => "terminal",
        Need::FileWrite => "file_write",
        Need::McpConfig => "mcp_config",
    }
}

/// What the user agrees to by switching it on, one line each: the window, the network a
/// window brings, then each need in sorted order.
///
/// The network line is there because a web view loads through a service of the system
/// that runs outside the plugin's sandbox (on macOS `com.apple.WebKit.Networking`), and
/// closing that service breaks the web view: the plugin's network rules do not hold for
/// what its window loads.
pub fn consent(needs: &[Need]) -> Vec<String> {
    let mut lines = vec![
        "open its own window as a Dusk Code interface, where it acts as you: it reads and \
         writes your chats, settings, projects and Git"
            .to_owned(),
        "reach any address on the internet from its window: the system cannot hold a web \
         view to the plugin's network rules"
            .to_owned(),
    ];
    let needs: BTreeSet<Need> = needs.iter().copied().collect();
    lines.extend(needs.into_iter().map(|need| {
        match need {
            Need::Terminal => {
                "run commands in your own shell, outside its sandbox: with this it is fully trusted"
            }
            Need::FileWrite => "write files in your projects",
            Need::McpConfig => "read and change the text of your MCP servers, keys included",
        }
        .to_owned()
    }));
    lines
}

/// What the desktop app is handed to start an interface: a plugin that is here, on, made
/// for this system and without a problem.
#[derive(Debug, Clone)]
pub struct InterfaceSpec {
    pub plugin: String,
    pub title: String,
    /// The program and its arguments, `./` resolved to the plugin's folder.
    pub command: Vec<String>,
    /// How it runs, as every program of the plugin.
    pub isolation: Isolation,
    /// Sorted; what `Scope::interface` is given.
    pub needs: Vec<Need>,
}
