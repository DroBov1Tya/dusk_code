//! Computer use: the model takes a screenshot when it needs to look, then clicks,
//! types, presses keys and scrolls by the coordinates of that picture. Offered only with
//! a screen, to a model that sees pictures, after one yes from the user a session.
//!
//! The desktop is macOS or Linux. On macOS, `window_session` pins captures and
//! semantic clicks to one app window. A macOS click presses the control and leaves the
//! user's pointer alone; only `physical_input`, off until the user switches it on and
//! asked for each time, moves the real pointer. A
//! screenshot can be of one window, and a cursor of dusk's own marks where the agent
//! last acted. On Linux every click moves the pointer, through the X11 or Wayland tools
//! the desktop has.
//!
//! The tools are in `actions` (`click`, `press_keys`, `screenshot`, `physical_input`,
//! `type_text`, and `batch`, several of them in one call) and `window_session`, over
//! `screen`, the screen as the model sees it, `step`, one checked action and what it
//! asks, and `offer`, how they are offered. `access` tells whether the system lets them work. `backend` is the desktop they drive; `overlay` is
//! dusk's own cursor on macOS.

#[macro_use]
mod offer;

pub mod access;
mod actions;
mod backend;
#[cfg(target_os = "macos")]
mod overlay;
mod screen;
mod step;
#[cfg(target_os = "macos")]
mod window_session;

use anyhow::{Context, Result};
use backend::Desktop;

pub use actions::{Click, ComputerActions, PhysicalInput, PressKeys, Screenshot, TypeText};
#[cfg(target_os = "macos")]
pub use overlay::run_overlay_if_asked;
pub use screen::Screen;
#[cfg(target_os = "macos")]
pub use window_session::WindowSession;

/// A place on the display in points, from the top left corner of the main display.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// A part of the display in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// An app's window on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    #[cfg(target_os = "macos")]
    pub pid: i32,
    pub id: u32,
    pub app: String,
    pub title: String,
    pub bounds: Rect,
}

/// Window identity and geometry when a screenshot was taken.
#[derive(Clone, Copy, Debug, PartialEq)]
struct WindowSnapshot {
    id: u32,
    #[cfg(target_os = "macos")]
    pid: i32,
    bounds: Rect,
}

impl From<&Window> for WindowSnapshot {
    fn from(window: &Window) -> Self {
        Self {
            id: window.id,
            #[cfg(target_os = "macos")]
            pid: window.pid,
            bounds: window.bounds,
        }
    }
}

/// One key with its modifiers, by a name every desktop knows: see [`screen::keys`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys {
    pub key: String,
    pub cmd: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// Runs desktop work off the async runtime: every backend call blocks.
pub async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .context("the screen action stopped")?
}
