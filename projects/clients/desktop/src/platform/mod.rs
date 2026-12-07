//! What the window takes from the machine it runs on: its icon, its place in the Dock or
//! the applications list, its notifications and whether motion is to be spared.

pub mod appimage;
#[cfg(any(test, target_os = "macos"))]
pub mod badge;
pub mod dock;
pub mod editors;
pub mod icon;
pub mod motion;
pub mod notify;
