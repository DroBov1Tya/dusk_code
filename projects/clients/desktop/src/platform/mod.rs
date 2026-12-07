//! What the window takes from the machine it runs on: its icon, its place in the Dock, its
//! notifications and whether motion is to be spared.

#[cfg(any(test, target_os = "macos"))]
pub mod badge;
pub mod dock;
pub mod editors;
pub mod icon;
pub mod motion;
pub mod notify;
