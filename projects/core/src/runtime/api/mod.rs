//! The runtime's calls, one file for each area a client asks about, the areas of threads,
//! providers and the catalog grouped in `thread`, `provider` and `catalog`. Each file is an `impl Runtime`
//! block: the struct and its start are in `runtime/start.rs`.

mod catalog;
mod mcp;
mod plugins;
mod projects;
mod provider;
mod secrets;
mod settings;
mod system;
mod thread;
mod updates;
mod voice;

pub(super) use provider::chatgpt::keep_renewed as keep_renewed_chatgpt;

use super::{Launcher, Runtime};

impl Runtime {
    /// The launcher that holds `thread_id`: the temporary one for a temporary chat and
    /// its agents, the stored one for everything else.
    pub(super) async fn of(&self, thread_id: &str) -> &Launcher {
        match self.temporary.state.load_thread(thread_id).await {
            Ok(Some(_)) => &self.temporary,
            _ => &self.launcher,
        }
    }
}
