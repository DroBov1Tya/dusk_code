//! The newest release against the running one.

use serde::{Deserialize, Serialize};

use crate::release::{AppVersion, Channel};
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current: String,
    pub channel: Channel,
    /// The newest version on the channel, as its tag.
    pub latest: String,
    pub prerelease: bool,
    /// Commits from the running version to a newer `latest`, when GitHub knows both.
    pub commits_behind: Option<u64>,
    /// `latest` is newer than the running version.
    pub newer: bool,
    /// The release has the archive for this target; right after a tag it may still be
    /// building on GitHub.
    pub ready: bool,
    /// The apps on this machine an install of `latest` covers, the running one first.
    #[serde(default)]
    pub apps: Vec<AppVersion>,
}

impl UpdateInfo {
    /// An install of `latest` would change something: the running app or another one
    /// on this machine is older, and the build is ready.
    pub fn to_install(&self) -> bool {
        let other_behind = self
            .apps
            .iter()
            .any(|app| app.blocked.is_none() && app.behind(&self.latest));
        self.ready && (self.newer || other_behind)
    }

    /// One line per app: `Terminal 0.78.1 → 0.79.0`.
    pub fn app_lines(&self) -> Vec<String> {
        self.apps.iter().map(|app| app.line(&self.latest)).collect()
    }
}
