//! A button a plugin adds to the window: where it shows, what the client sends with a
//! press and what the core answers. The action itself stays in the core, which read it
//! from the plugin's manifest; a client only learns what is left for it to do.

use serde::{Deserialize, Serialize};

/// The longest text of a press's context, each.
pub const MAX_CONTEXT: usize = 4096;

/// The places a button may show; every client has them or lists the buttons in a menu.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonPlace {
    /// Among the header's tools.
    Header,
    /// In the rail of places.
    Rail,
    /// Beside the message box.
    Composer,
    /// In the menu of the open chat.
    ChatMenu,
}

impl ButtonPlace {
    pub const ALL: [Self; 4] = [Self::Header, Self::Rail, Self::Composer, Self::ChatMenu];

    /// As a consent line and a list name it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Header => "the header",
            Self::Rail => "the rail",
            Self::Composer => "the message box",
            Self::ChatMenu => "the chat's menu",
        }
    }
}

/// One button of a plugin that is on, as the core found it in the plugin's manifest.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Button {
    pub plugin: String,
    /// Unique within the plugin.
    pub id: String,
    pub title: String,
    /// A longer line shown on hover; the title when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    /// The icon as SVG text, checked by the core: small and with nothing it loads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub place: ButtonPlace,
    /// The clients that can show it; all when empty.
    #[serde(default, deserialize_with = "crate::plugin::known_clients")]
    pub clients: Vec<crate::plugin::Client>,
}

impl Button {
    pub fn shown_in(&self, client: crate::plugin::Client) -> bool {
        crate::plugin::allows(&self.clients, &client)
    }

    /// The line shown on hover.
    pub fn tip(&self) -> &str {
        self.tooltip.as_deref().unwrap_or(&self.title)
    }
}

/// What the user was looking at when the button was pressed; a client leaves out what it
/// does not have. A program the button runs gets these, and nothing else of the window.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PressContext {
    /// The folder of the current project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The id of the open chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    /// The path of the file that is selected or shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// The answer to a press: what the core did, or what only the client can do, which the
/// core read from the manifest and checked.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Pressed {
    /// The button's program ran to its end; the note it printed, when it printed one.
    Ran {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        notice: Option<String>,
    },
    /// Open this part of the same plugin.
    Open { part: String },
    /// Send this text to the open chat as if the user typed it; a slash command runs as
    /// one.
    Prompt { text: String },
    /// Open this `http` or `https` link in the user's browser.
    Link { url: String },
    /// The button's program opens a window of its own and talks to the core as a client:
    /// only the desktop app starts it; another client says so.
    Window,
}
