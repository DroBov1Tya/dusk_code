//! What the operating system lets the app do: the screen, input in other apps, the
//! microphone, notices and project folders. The core reads each with the system's own
//! calls where it has them; a client lists the rows, asks for one, and reads again.

use serde::{Deserialize, Serialize};

/// A thing the system guards.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionKind {
    /// Pictures of the screen, for the `screen` tools' screenshots.
    ScreenRecording,
    /// Clicks and keys in other apps.
    Accessibility,
    /// Dictation.
    Microphone,
    /// Notices that a chat finished or waits.
    Notifications,
    /// The folders of saved projects the system keeps closed until allowed.
    Files,
}

impl PermissionKind {
    /// Every kind, in the order a client lists them.
    pub const ALL: [Self; 5] = [
        Self::ScreenRecording,
        Self::Accessibility,
        Self::Microphone,
        Self::Notifications,
        Self::Files,
    ];

    /// The name the system's own settings give it.
    pub fn title(self) -> &'static str {
        match self {
            Self::ScreenRecording => "Screen Recording",
            Self::Accessibility => "Accessibility",
            Self::Microphone => "Microphone",
            Self::Notifications => "Notifications",
            Self::Files => "Files and Folders",
        }
    }

    /// What the app does with it, in one line.
    pub fn needed_for(self) -> &'static str {
        match self {
            Self::ScreenRecording => {
                "Lets the agent see your screen when it uses the screen tools."
            }
            Self::Accessibility => "Lets the agent click and type in other apps for you.",
            Self::Microphone => "Lets you dictate a message instead of typing it.",
            Self::Notifications => "Tells you when a chat finishes or waits for you.",
            Self::Files => "Lets the agent read and edit the project folders you added.",
        }
    }

    /// The sentence a tool's error begins with when this permission is what it lacks, so
    /// every client can offer the Permissions page beside it. `named_in` reads it back.
    pub fn missing(self) -> String {
        format!("{} permission is missing", self.title())
    }

    /// The permission an error says is missing, if it says so with `missing`.
    pub fn named_in(error: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| error.contains(&kind.missing()))
    }
}

/// What the system says about one permission.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionStatus {
    Granted,
    /// Refused, or switched off in the system's settings.
    Denied,
    /// Never asked: asking shows the system's own prompt.
    NotDetermined,
    /// Nothing switched on uses it, and the system has not granted it.
    NotNeeded,
    /// The system has no way to tell; a test is the only answer.
    Unknown,
}

impl PermissionStatus {
    /// The word of a status pill.
    pub fn label(self) -> &'static str {
        match self {
            Self::Granted => "Granted",
            Self::Denied | Self::NotDetermined => "Not granted",
            Self::NotNeeded => "Not needed",
            Self::Unknown => "Unknown",
        }
    }
}

/// One row of the permissions list.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Permission {
    pub kind: PermissionKind,
    /// What the app does with it, in one line.
    pub needed_for: String,
    pub status: PermissionStatus,
    /// Whether `PermissionsRequest::Ask` does anything here: shows the system's prompt or
    /// opens its settings at the right place.
    pub can_request: bool,
    /// Whether the system's settings have a place for it that `OpenSettings` opens.
    #[serde(default)]
    pub has_settings: bool,
    /// Whether `PermissionsRequest::Test` tries it for real.
    #[serde(default)]
    pub can_test: bool,
    /// Whether the app may have to start again before a grant made in the system's
    /// settings shows here.
    #[serde(default)]
    pub restart_may_be_needed: bool,
    /// What else there is to say: the program that is missing, the folder that is closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Every permission the app can need on this system.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionsReport {
    pub permissions: Vec<Permission>,
}

impl PermissionsReport {
    pub fn of(&self, kind: PermissionKind) -> Option<&Permission> {
        self.permissions.iter().find(|row| row.kind == kind)
    }

    /// How many rows something switched on needs and the system has not granted.
    pub fn waiting(&self) -> usize {
        self.permissions
            .iter()
            .filter(|row| {
                matches!(
                    row.status,
                    PermissionStatus::Denied | PermissionStatus::NotDetermined
                )
            })
            .count()
    }
}

/// What a client asks about the permissions. All but `Test` answer with the report read
/// afresh.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionsRequest {
    Report,
    /// Shows the system's prompt where it has one to show; otherwise opens its settings
    /// at this permission.
    Ask(PermissionKind),
    /// Opens the system's settings at this permission.
    OpenSettings(PermissionKind),
    /// Tries the permission for real. Screen Recording answers with a small PNG of the
    /// main display (`Response::Picture`); the others are refused, a client tests them.
    Test(PermissionKind),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_names_the_permission_it_lacks() {
        for kind in PermissionKind::ALL {
            let error = format!("{}: switch it on in System Settings", kind.missing());
            assert_eq!(PermissionKind::named_in(&error), Some(kind));
        }
        assert_eq!(PermissionKind::named_in("screencapture failed"), None);
    }
}
