//! Installing a newer release for every app of this machine: the binary and the desktop
//! app (its AppImage on Linux), the apps one update covers, the look for one in the
//! background, and a start refused because another app is newer.

pub mod app_update;
mod appimage;
pub mod apps;
pub mod both;
pub mod mismatch;
pub mod update;
pub mod watch;
