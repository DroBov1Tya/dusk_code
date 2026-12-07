//! Small pieces every page uses: controls, number and time formatting, calls run in the
//! background, and the page's theme.

mod avatar;
mod format;
mod icons;
pub mod presses;
mod task;
pub mod theme;
mod usage;
mod widgets;

pub use avatar::Avatar;
pub use format::{clock, compact, size, when};
pub use icons::{Icon, IconDefinitions, IconName};
pub use task::{run, sleep};
pub use usage::{UsageStrip, window_tone};
pub use widgets::{Empty, Fold, Row, Section, Switch, Wordmark, confirm, tone_text};
