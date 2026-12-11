//! What a plugin runs on: the systems its programs are built for and the clients it is
//! for. Empty lists mean all of them, except that a plugin bringing a desktop interface
//! is for the desktop app alone.

use serde::{Deserialize, Deserializer, Serialize};

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Os {
    Macos,
    Linux,
    Windows,
}

impl Os {
    pub fn name(self) -> &'static str {
        match self {
            Self::Macos => "macos",
            Self::Linux => "linux",
            Self::Windows => "windows",
        }
    }

    pub fn current() -> Option<Self> {
        match std::env::consts::OS {
            "macos" => Some(Self::Macos),
            "linux" => Some(Self::Linux),
            "windows" => Some(Self::Windows),
            _ => None,
        }
    }
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Client {
    /// The desktop window.
    Gui,
    /// The terminal.
    Tui,
    /// The browser.
    Web,
}

impl Client {
    pub fn name(self) -> &'static str {
        match self {
            Self::Gui => "gui",
            Self::Tui => "tui",
            Self::Web => "web",
        }
    }
}

/// Whether a plugin that names `clients` is for `client`, and so shows in its lists. One
/// that names none is for every client, unless it brings a desktop interface, which only
/// the desktop app opens.
pub fn supports(clients: &[Client], interface: bool, client: Client) -> bool {
    if clients.is_empty() {
        !interface || client == Client::Gui
    } else {
        clients.contains(&client)
    }
}

/// A list of clients that leaves out the names this build does not know, so a plugin
/// written for a newer client still reads.
pub fn known_clients<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Client>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Named {
        Known(Client),
        Unknown(serde::de::IgnoredAny),
    }
    let named = Vec::<Named>::deserialize(deserializer)?;
    Ok(named
        .into_iter()
        .filter_map(|named| match named {
            Named::Known(client) => Some(client),
            Named::Unknown(_) => None,
        })
        .collect())
}

/// Whether `list` lets `item` in; an empty list lets everything in.
pub fn allows<T: PartialEq>(list: &[T], item: &T) -> bool {
    list.is_empty() || list.contains(item)
}

/// Whether this system is one `platforms` lets in.
pub fn runs_here(platforms: &[Os]) -> bool {
    platforms.is_empty() || Os::current().is_some_and(|os| platforms.contains(&os))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_interface_is_for_the_desktop_unless_it_names_clients() {
        assert!(supports(&[], false, Client::Tui));
        assert!(supports(&[], true, Client::Gui) && !supports(&[], true, Client::Web));
        assert!(supports(&[Client::Tui], false, Client::Tui));
        assert!(!supports(&[Client::Gui], false, Client::Tui));
    }

    #[test]
    fn unknown_clients_are_left_out() {
        #[derive(Deserialize)]
        struct Entry {
            #[serde(deserialize_with = "known_clients")]
            clients: Vec<Client>,
        }
        let entry: Entry = serde_json::from_str(r#"{"clients": ["tui", "phone"]}"#).unwrap();
        assert_eq!(entry.clients, [Client::Tui]);
    }
}
