//! What a release brings beside the binary: its resources, checked against the tag on
//! GitHub, their sync into the config folder, installing a newer release for every app
//! of this machine, looking for one in the background, and telling a start that failed
//! because another app is newer.
//!
//! - `updates` — installing a newer release: the binary (`update`), the desktop app
//!   (`app_update`), the apps an update covers (`apps`, `both`), the background look
//!   (`watch`) and a start refused by a newer app (`mismatch`);
//! - `files` — the files beside the binary: `resources`, checked by `complete`, the
//!   ones synced into the rules folder (`shipped`), and the applications list entry on
//!   Linux (`desktop_entry`);
//! - `notes` — what the releases since a version brought.

mod files;
pub mod notes;
mod updates;

pub use self::files::{complete, desktop_entry, resources, shipped};
pub use self::updates::{app_update, apps, both, mismatch, update, watch};
