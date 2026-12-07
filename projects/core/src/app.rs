//! What a client's process takes from the core besides the protocol: its folders and
//! logs, the start of the core, the commands that run without a thread such as an
//! update or a restore, and the few helpers that work on the client's own machine.
//! Nothing here reaches a running thread; that goes through `client`.

use std::path::PathBuf;

use anyhow::Result;
use dusk_protocol::client::Hello;

pub use crate::plugins::ui::PhoneDependency;
#[cfg(target_os = "macos")]
pub use crate::tools::run_overlay_if_asked;
pub use crate::{
    backup::{
        Uninstall,
        archive::{RestoreGuard, recover, resolve_state_db, restore},
    },
    catalog::mentions::complete as complete_mention,
    init::{
        files::write_private,
        logs::{LogRole, Telemetry, init as init_logs},
        paths::{Paths, expand_home},
    },
    message::path_completion,
    platform::{notify, usage::process as process_usage},
    project::{git_summary, within as resolve_project_path},
    release::{
        app_update::running_bundle,
        complete::{Step, complete, ensure_installed},
        desktop_entry,
        mismatch::{Mismatch, find as find_mismatch},
        notes::{Notes, notes_since},
        resources::install_snapshot,
        update::{
            VERSION, check_update, configured_channel, install as install_update,
            install_with_progress as install_update_with_progress,
        },
    },
    state::artifacts::ArtifactStore,
};
use crate::{
    client::{self, Client, Hub},
    config::Config,
    platform::temp_folders,
    runtime::Runtime,
};
use std::sync::Arc;

/// Starts the core over `paths` and serves the client that said `hello`: the one client
/// of the core's own process, so with the full scope.
pub async fn start(paths: Paths, state_db: Option<PathBuf>, hello: Hello) -> Result<Client> {
    let runtime = Runtime::start(paths, state_db).await?;
    client::serve(runtime, hello, client::Scope::full())
}

/// Starts the core over `paths` for several clients: each one attaches to the hub.
pub async fn start_hub(paths: Paths, state_db: Option<PathBuf>) -> Result<Arc<Hub>> {
    Ok(Hub::start(Runtime::start(paths, state_db).await?))
}

/// The folders every command a thread runs may write in (see `Confinement::around`): the
/// workspace root and the temporary folders. A thread's own working directory adds to
/// these per command. The core's socket must never lie in one of them.
pub fn command_writable_folders(paths: &Paths) -> Vec<PathBuf> {
    let mut folders = vec![paths.workspace_root().to_path_buf()];
    folders.extend(temp_folders());
    folders
}

/// Whether `core.shared` is on in the config file; off when there is no file yet.
pub fn shared_core(paths: &Paths) -> Result<bool> {
    let file = paths.config_file();
    if let Err(error) = std::fs::symlink_metadata(&file)
        && error.kind() == std::io::ErrorKind::NotFound
    {
        return Ok(false);
    }
    Ok(Config::load_from(&file)?.shared_core())
}
