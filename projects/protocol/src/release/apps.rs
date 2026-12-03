//! The two apps one machine may have, and how far each is from a release.

use serde::{Deserialize, Serialize};

/// The terminal client, `duskcode`, or the desktop app, `duskcode-gui`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum App {
    Terminal,
    Desktop,
}

impl App {
    /// The name at the start of an update line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Terminal => "Terminal",
            Self::Desktop => "Desktop",
        }
    }

    /// The name inside a sentence.
    pub fn called(self) -> &'static str {
        match self {
            Self::Terminal => "terminal client",
            Self::Desktop => "desktop app",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Terminal => Self::Desktop,
            Self::Desktop => Self::Terminal,
        }
    }
}

/// An app installed on this machine, as an update sees it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppVersion {
    pub app: App,
    /// Its version as a tag, such as `v0.78.1`; `None` when it cannot be told.
    pub current: Option<String>,
    /// Why an update from here cannot replace it, with how to update it instead.
    pub blocked: Option<String>,
}

impl AppVersion {
    /// Older than `latest`, or of a version that cannot be told.
    pub fn behind(&self, latest: &str) -> bool {
        match self.current.as_deref() {
            Some(current) => tag_version(current) < tag_version(latest),
            None => true,
        }
    }

    /// What an update to `latest` does to it: `Terminal 0.78.1 → 0.79.0`.
    pub fn line(&self, latest: &str) -> String {
        let name = self.app.name();
        let current = self
            .current
            .as_deref()
            .map_or("(version unknown)", |tag| tag.trim_start_matches('v'));
        let to = latest.trim_start_matches('v');
        match (&self.blocked, self.behind(latest)) {
            (_, false) => format!("{name} {current}, up to date"),
            (Some(why), true) => format!("{name} {current}, not updated from here: {why}"),
            (None, true) => format!("{name} {current} \u{2192} {to}"),
        }
    }
}

/// `v1.2.3` as numbers, for ordering; `None` for anything else, which orders first.
pub fn tag_version(tag: &str) -> Option<(u64, u64, u64)> {
    let mut parts = tag.strip_prefix('v')?.split('.').map(str::parse);
    let version = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    parts.next().is_none().then_some(version)
}

/// What an update did, one line per app, and what it left on an older version.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    /// Such as `Terminal 0.78.1 → 0.79.0`, the running app first.
    pub lines: Vec<String>,
    /// Each app still on an older version: which one, why, and how to update it.
    pub left: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(current: Option<&str>, blocked: Option<&str>) -> AppVersion {
        AppVersion {
            app: App::Desktop,
            current: current.map(str::to_owned),
            blocked: blocked.map(str::to_owned),
        }
    }

    #[test]
    fn a_line_says_from_and_to() {
        assert_eq!(
            app(Some("v0.78.1"), None).line("v0.79.0"),
            "Desktop 0.78.1 \u{2192} 0.79.0"
        );
        assert_eq!(
            app(Some("v0.79.0"), None).line("v0.79.0"),
            "Desktop 0.79.0, up to date"
        );
        assert_eq!(
            app(None, None).line("v0.79.0"),
            "Desktop (version unknown) \u{2192} 0.79.0"
        );
        assert_eq!(
            app(Some("v0.78.1"), Some("run install.sh")).line("v0.79.0"),
            "Desktop 0.78.1, not updated from here: run install.sh"
        );
    }
}
