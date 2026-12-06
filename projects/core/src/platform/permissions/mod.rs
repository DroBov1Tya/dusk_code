//! What the operating system lets the app do, as the list every client shows: `report`
//! turns what a `Probe` reads from the system and what is switched on (`Needs`) into the
//! protocol's rows. `system` is the probe of this machine: `macos` asks the system's own
//! calls, Linux can only tell whether the programs the tools run are there.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use anyhow::Result;
use dusk_protocol::system::{Permission, PermissionKind, PermissionStatus, PermissionsReport};

/// What the system says about one permission, before what is switched on is weighed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probed {
    /// Never `NotNeeded`: the system does not know what the app uses.
    pub status: PermissionStatus,
    /// Whether asking shows a prompt of the system's own now.
    pub prompts: bool,
    /// Whether the system's settings have a place for it.
    pub settings: bool,
    pub detail: Option<String>,
}

impl Probed {
    pub fn of(status: PermissionStatus) -> Self {
        Self {
            status,
            prompts: false,
            settings: false,
            detail: None,
        }
    }
}

/// The system, as far as permissions go. The tests put a fake in its place.
pub trait Probe: Send + Sync {
    fn read(&self, kind: PermissionKind) -> Probed;
    /// Shows the system's prompt for `kind`; called only when `read` said it prompts.
    fn prompt(&self, kind: PermissionKind) -> Result<()>;
    /// Opens the system's settings at `kind`; called only when `read` said it has them.
    fn open_settings(&self, kind: PermissionKind) -> Result<()>;
    /// Whether a grant of `kind` made in the settings may show only after a restart.
    fn restart_may_be_needed(&self, _kind: PermissionKind) -> bool {
        false
    }
}

/// What is switched on, so only the permissions something uses count as needed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Needs {
    /// A tool that looks at the screen or acts in other apps is on.
    pub screen: bool,
    /// Speech recognition is set up, so dictation can start.
    pub microphone: bool,
    pub notifications: bool,
    /// The folders of the saved projects.
    pub folders: Vec<PathBuf>,
}

impl Needs {
    fn has(&self, kind: PermissionKind) -> bool {
        match kind {
            PermissionKind::ScreenRecording | PermissionKind::Accessibility => self.screen,
            PermissionKind::Microphone => self.microphone,
            PermissionKind::Notifications => self.notifications,
            PermissionKind::Files => !self.folders.is_empty(),
        }
    }
}

/// The rows of the list. A permission nothing uses reads `not_needed` unless the system
/// has granted it already, which is said as it is.
pub fn report(probe: &dyn Probe, needs: &Needs) -> PermissionsReport {
    let permissions = PermissionKind::ALL
        .into_iter()
        .map(|kind| {
            let mut probed = probe.read(kind);
            if kind == PermissionKind::Files {
                // The folders are read here, the same on every system; the probe only
                // says whether the settings have a place for them.
                let (status, detail) = folders(&needs.folders);
                probed.status = status;
                probed.detail = detail;
            }
            let needed = needs.has(kind);
            let status = match probed.status {
                PermissionStatus::Granted => PermissionStatus::Granted,
                _ if !needed => PermissionStatus::NotNeeded,
                status => status,
            };
            let open = !matches!(status, PermissionStatus::Granted);
            Permission {
                kind,
                needed_for: kind.needed_for().to_owned(),
                status,
                can_request: open && (probed.prompts || probed.settings),
                has_settings: probed.settings,
                can_test: kind == PermissionKind::ScreenRecording
                    && cfg!(any(target_os = "macos", target_os = "linux")),
                restart_may_be_needed: open && probe.restart_may_be_needed(kind),
                detail: probed.detail,
            }
        })
        .collect();
    PermissionsReport { permissions }
}

/// Asks the system for `kind`: its own prompt when it has one to show now, else its
/// settings at the right place. An error when this system has neither.
pub fn ask(probe: &dyn Probe, kind: PermissionKind) -> Result<()> {
    let probed = probe.read(kind);
    if probed.prompts {
        probe.prompt(kind)
    } else {
        open_settings(probe, kind)
    }
}

pub fn open_settings(probe: &dyn Probe, kind: PermissionKind) -> Result<()> {
    anyhow::ensure!(
        probe.read(kind).settings,
        "this system has no settings for {}",
        kind.title()
    );
    probe.open_settings(kind)
}

/// Whether every saved project's folder can be listed. A folder that is gone is not a
/// permission's matter and is passed over.
fn folders(folders: &[PathBuf]) -> (PermissionStatus, Option<String>) {
    if folders.is_empty() {
        return (PermissionStatus::Unknown, None);
    }
    let closed = folders.iter().find(|folder| {
        std::fs::read_dir(folder)
            .is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied)
    });
    match closed {
        Some(folder) => (
            PermissionStatus::Denied,
            Some(format!("{} cannot be read.", folder.display())),
        ),
        None => (PermissionStatus::Granted, None),
    }
}

/// This machine.
pub fn system() -> &'static dyn Probe {
    #[cfg(target_os = "macos")]
    return &macos::Mac;
    #[cfg(target_os = "linux")]
    return &Linux;
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    return &Nowhere;
}

/// Linux has no permission to read for any of these outside a sandboxed package: the
/// screen tools run programs, so a row can say whether they are installed, and whether
/// the session lets them work only where X11 always does.
#[cfg(target_os = "linux")]
struct Linux;

#[cfg(target_os = "linux")]
impl Probe for Linux {
    fn read(&self, kind: PermissionKind) -> Probed {
        use crate::tools::screen_access::{self, Ready};
        let ready = |ready: Ready| Probed {
            status: match ready.allowed {
                Some(true) => PermissionStatus::Granted,
                Some(false) => PermissionStatus::Denied,
                None => PermissionStatus::Unknown,
            },
            detail: ready.detail,
            ..Probed::of(PermissionStatus::Unknown)
        };
        match kind {
            PermissionKind::ScreenRecording => ready(screen_access::screen()),
            PermissionKind::Accessibility => ready(screen_access::input()),
            PermissionKind::Microphone | PermissionKind::Notifications | PermissionKind::Files => {
                Probed::of(PermissionStatus::Unknown)
            }
        }
    }

    fn prompt(&self, kind: PermissionKind) -> Result<()> {
        anyhow::bail!("this system has no prompt for {}", kind.title())
    }

    fn open_settings(&self, kind: PermissionKind) -> Result<()> {
        anyhow::bail!("this system has no settings for {}", kind.title())
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
struct Nowhere;

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
impl Probe for Nowhere {
    fn read(&self, _kind: PermissionKind) -> Probed {
        Probed::of(PermissionStatus::Unknown)
    }

    fn prompt(&self, kind: PermissionKind) -> Result<()> {
        anyhow::bail!("this system has no prompt for {}", kind.title())
    }

    fn open_settings(&self, kind: PermissionKind) -> Result<()> {
        anyhow::bail!("this system has no settings for {}", kind.title())
    }
}
