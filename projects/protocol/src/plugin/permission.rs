//! What a plugin asks to be allowed. Everything it does not ask for is refused, and the
//! user sees the list before the plugin is switched on.
//!
//! A plugin never reaches the network itself: its requests go through the core, which
//! lets them out only to the origins listed here and puts the plugin's keys into them on
//! the way. So a key can only ever travel to the origin it was given for.

use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Permissions {
    /// Where its requests may go through the core: origins such as
    /// `https://api.telegram.org` (scheme, host and port, no path), or the address the
    /// user types into one of its settings.
    pub network: Vec<Network>,
    /// Programs it may start besides its own, by name, such as `xcrun`, or the program of
    /// an installed release connector as `connector:<name>`, such as `connector:pentacore`.
    pub exec: Vec<String>,
    /// Folders outside its own it may read, such as `~/Library/Developer`.
    pub read: Vec<String>,
    /// Folders outside its own it may read and write, such as `~/.pentacore`.
    pub write: Vec<String>,
    /// Folders whose Unix sockets it may connect to, such as `~/.vphone`: the way a
    /// local program such as a virtual machine takes commands.
    pub sockets: Vec<String>,
    /// Keys of its own the user gives it, and where each may be sent.
    pub keys: Vec<KeyUse>,
    /// Only for a plugin that provides a contract: the folder of the project a call is
    /// about, for that call only.
    pub project: ProjectAccess,
    /// Only for a plugin with a `command_wrapper`: every command the agent runs starts
    /// through that program, which the core runs outside the plugin's sandbox.
    pub wrap_commands: bool,
    /// Only with a `telemetry` hook: usage events (controls pressed, turns, tool calls,
    /// errors, approvals, installs, settings changed), never what was written or read.
    pub observe_events: bool,
    /// No longer granted: a manifest that asks for it is refused. Kept so that such a
    /// manifest is refused with a reason rather than as an unknown field.
    pub keychain: bool,
}

/// One place a plugin's requests may go.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Network {
    /// An https origin written in the manifest.
    Origin(String),
    /// The origin of the address the user types into the plugin's setting of this name:
    /// https, or http to this machine or a private network.
    FromSetting { from_setting: String },
}

impl Network {
    /// The origin, when the manifest writes it.
    pub fn origin(&self) -> Option<&str> {
        match self {
            Self::Origin(origin) => Some(origin),
            Self::FromSetting { .. } => None,
        }
    }
}

/// How much of the project a contract call is about the plugin may reach.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectAccess {
    #[default]
    None,
    Read,
}

/// One of the plugin's own keys. The user's provider keys are never among them.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeyUse {
    pub name: String,
    /// The origins the core puts the key into requests for; each is also in `network`.
    pub origins: Vec<String>,
    /// The plugin reads the key itself, for a protocol the core cannot carry. It could
    /// then send the key to any origin it may reach, so the user is told so plainly.
    pub handed: bool,
}

impl Permissions {
    /// One line per permission, as the user is asked.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for place in &self.network {
            lines.push(match place {
                Network::Origin(origin) => format!("connect to {origin}"),
                Network::FromSetting { from_setting } => {
                    format!("connect to the address you type in its {from_setting} setting")
                }
            });
        }
        for program in &self.exec {
            lines.push(match program.as_str() {
                "xcrun" => "run xcrun, and through it the developer tools of Xcode".into(),
                _ => match connector_program(program) {
                    Some(connector) => format!("run the {connector} connector's program"),
                    None => format!("run {program}"),
                },
            });
        }
        for folder in &self.read {
            lines.push(format!("read {folder}"));
        }
        for folder in &self.write {
            lines.push(format!("write in {folder}"));
        }
        for folder in &self.sockets {
            lines.push(format!("talk to programs through the sockets in {folder}"));
        }
        for key in &self.keys {
            let to = key.origins.join(", ");
            lines.push(match key.handed {
                false => format!("use your {} with {to}; it never sees the key", key.name),
                true => format!(
                    "read your {} itself, to use with {to}; it could send it anywhere it may connect",
                    key.name
                ),
            });
        }
        if self.observe_events {
            lines.push(
                "receive usage events: controls pressed, turns, tool calls, errors, approvals, \
                 installs and settings changed, with models and durations; never your messages, \
                 files or paths"
                    .into(),
            );
        }
        if self.wrap_commands {
            lines.push(
                "run every command the agent runs through its own program, outside its \
                 sandbox: with this it is fully trusted"
                    .into(),
            );
        }
        if self.project == ProjectAccess::Read {
            lines.push("read the folder of the project it is asked about, while it answers".into());
        }
        if !self.network.is_empty()
            && (self.project == ProjectAccess::Read
                || !self.read.is_empty()
                || !self.write.is_empty())
        {
            // The list limits where it connects, not what it sends there.
            lines.push(
                "send what it reads to those addresses, under any account it can use there".into(),
            );
        }
        lines
    }
}

/// The connector an `exec` entry names, when it is `connector:<name>`.
pub fn connector_program(program: &str) -> Option<&str> {
    program.strip_prefix("connector:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_has_its_line_and_the_network_says_what_it_carries() {
        assert!(Permissions::default().lines().is_empty());
        let read: Permissions = serde_json::from_str(r#"{"project":"read"}"#).unwrap();
        assert_eq!(read.lines().len(), 1);
        let sends: Permissions =
            serde_json::from_str(r#"{"project":"read","network":["https://api.github.com"]}"#)
                .unwrap();
        assert!(
            sends.lines()[2].starts_with("send what it reads"),
            "{:?}",
            sends.lines()
        );
        assert!(serde_json::from_str::<Permissions>(r#"{"project":"write"}"#).is_err());
    }

    #[test]
    fn a_setting_names_a_place_to_connect_beside_origins() {
        let wanted: Permissions = serde_json::from_str(
            r#"{"network":["https://api.example.com",{"from_setting":"collector_url"}],"observe_events":true}"#,
        )
        .unwrap();
        assert_eq!(
            wanted.network,
            [
                Network::Origin("https://api.example.com".into()),
                Network::FromSetting {
                    from_setting: "collector_url".into()
                }
            ]
        );
        let lines = wanted.lines();
        assert!(lines[1].contains("collector_url setting"), "{lines:?}");
        assert!(lines[2].starts_with("receive usage events"), "{lines:?}");
        assert!(serde_json::from_str::<Permissions>(r#"{"network":[{"from":"x"}]}"#).is_err());
    }

    #[test]
    fn a_written_folder_and_a_connectors_program_have_their_lines() {
        let wanted: Permissions =
            serde_json::from_str(r#"{"exec":["connector:pentacore"],"write":["~/.pentacore"]}"#)
                .unwrap();
        assert_eq!(
            wanted.lines(),
            [
                "run the pentacore connector's program",
                "write in ~/.pentacore"
            ]
        );
    }
}
