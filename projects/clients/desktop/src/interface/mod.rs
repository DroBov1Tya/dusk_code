//! Which interface the app shows: its own window, or a plugin's (`docs/plugins.md`,
//! "Interfaces"). The app is the only launcher of an interface plugin and stays its owner.
//!
//! - `choice`: the saved choice, its file and the launch flags over it;
//! - `launch`: opening the native window, or running a plugin's interface in its place
//!   with no window of the app's own, and falling back to the native one;
//! - `carry`: one running interface: its host lines answered until it ends;
//! - `handoff`: the host lines the app does for it: a link, a file shown or edited;
//! - `picker`: the list the interface is chosen from, in Settings and from the app menu.

pub mod carry;
mod choice;
mod handoff;
pub mod launch;
pub mod picker;

pub use choice::{Choice, Preference, for_launch};
