//! The parts plugins add to the window: opening one, closing it, using its widgets. A
//! part belongs to the client that opened it; its views and frames come to that client
//! only. And the buttons plugins add: pressing one.

use serde::{Deserialize, Serialize};

use crate::plugin::{PressContext, UiEvent};

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginRequest {
    /// Starts the plugin's interface when it is not running; its view follows as
    /// `Event::PluginView`.
    Open {
        plugin: String,
        part: String,
    },
    /// Recheck an installed phone dependency and reopen the panel in the new sandbox.
    Redetect {
        plugin: String,
        part: String,
    },
    Close {
        plugin: String,
        part: String,
    },
    Event {
        plugin: String,
        part: String,
        widget: String,
        event: UiEvent,
    },
    /// Presses a button of a plugin that is on. The core does what the button's manifest
    /// says and answers `Response::Pressed` when that is done, which for a program is
    /// when it ends: the client shows the button as running until then.
    Press {
        plugin: String,
        button: String,
        #[serde(default)]
        context: PressContext,
    },
}
