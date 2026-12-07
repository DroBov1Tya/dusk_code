//! The core's side of the protocol. `Hub` (in `hub`) is the running core that clients
//! attach to; `Client` (in `handle/connection`) is one client's handle, with a part per
//! area in `handle`: `catalog`, `plugins`, `projects`, `settings`, `terminal`, `threads`
//! and `work`. `remote` links a client to a core over a socket.
//! `serve` answers the calls inside the core, each one first checked against the `Scope`
//! (in `scope`) its client was attached with.

use anyhow::Result;
use dusk_protocol::client::Hello;

use crate::runtime::Runtime;

mod handle;
mod hub;
mod remote;
mod scope;
mod serve;

use self::handle::{catalog, connection, plugins, projects, settings, terminal, threads, work};

use connection::unexpected;

pub(crate) use serve::ClientId;

pub use catalog::Catalog;
pub use connection::Client;
pub use hub::Hub;
pub use plugins::Plugins;
pub use projects::Projects;
pub use scope::{Area, Need, Scope};
pub use serve::Shown;
pub use settings::Settings;
pub use terminal::Terminal;
pub use threads::Threads;
pub use work::Work;

/// What the server is handed to start a plugin's desktop interface, and how it runs.
pub use crate::plugins::{Isolation, interface::InterfaceSpec};

/// How the web server reads a card by its id, by the core's own rule.
pub use crate::state::artifacts::ArtifactStore;

/// Starts the core's side of the protocol over `runtime` for the one client that said
/// `hello`, with `scope`. The core stops when that client goes away.
pub fn serve(runtime: Runtime, hello: Hello, scope: Scope) -> Result<Client> {
    Hub::start(runtime).attach_owner(hello, scope)
}
