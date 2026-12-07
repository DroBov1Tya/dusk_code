//! What a client asks the core; every request gets exactly one response.

use serde::{Deserialize, Serialize};

use crate::client::Command;
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    Thread(ThreadRequest),
    Settings(SettingsRequest),
    Catalog(CatalogRequest),
    Work(WorkRequest),
    Project(ProjectRequest),
    /// A slash command that does not run in a thread.
    Command(Command),
    SystemReport,
    /// What the operating system lets the app do, and asking it for more.
    Permissions(crate::system::PermissionsRequest),
    /// Daily model usage from calls recorded at or after this Unix millisecond.
    UsageReport {
        since_ms: i64,
    },
    /// Recordings in, speech out.
    Voice(VoiceRequest),
    /// The user's own shell in the window; the agents never see it.
    Terminal(TerminalRequest),
    /// The parts plugins add to the window.
    Plugin(PluginRequest),
    /// The plugin store; it goes to the network, so it is answered beside the loop.
    Store(crate::plugin::StoreRequest),
    /// Installs release `tag`; progress shows in the status until it is done.
    InstallUpdate {
        tag: String,
    },
    /// Closes every thread and stops the core for every attached client; the last
    /// request a client sends. Full access only.
    Shutdown,
    /// A control of the client was used, by its stable id such as `composer.send`
    /// (`is_control`). The core hands it to the plugins that observe events and drops it
    /// when none does; clients send it only while `Status::ui_events` is on.
    Pressed {
        control: String,
    },
    /// The title and description of the web page at `url`, for a link's hover card;
    /// answers `Response::LinkPreview`, none while `appearance.link_previews` is off.
    LinkPreview {
        url: String,
    },
    /// The clients attached to the core now.
    Clients,
    /// Detaches client `id`, closing its events. Full access only.
    Disconnect {
        id: u64,
    },
}

/// The longest id of a control.
pub const MAX_CONTROL: usize = 64;

/// Whether `id` is a control's id: `area.name` words of lowercase letters, digits, `_` and
/// `-`, joined by dots, starting with a letter. It names a place in the interface, never
/// what the user wrote there.
pub fn is_control(id: &str) -> bool {
    id.len() <= MAX_CONTROL
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.split('.').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
        })
}

mod catalog;
mod git;
mod plugin;
mod project;
mod settings;
mod terminal;
mod thread;
mod voice;
mod work;

pub use catalog::CatalogRequest;
pub use git::GitRequest;
pub use plugin::PluginRequest;
pub use project::ProjectRequest;
pub use settings::{ProviderTarget, Saver, SettingsRequest, Switch};
pub use terminal::{MAX_TERMINAL_INPUT, MAX_TERMINAL_SIDE, MAX_TERMINALS, TerminalRequest};
pub use thread::ThreadRequest;
pub use voice::{VoiceRequest, wav};
pub use work::{MAX_PICTURE_UPLOAD, WorkRequest};
