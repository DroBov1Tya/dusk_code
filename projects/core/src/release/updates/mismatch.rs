//! A start that failed because another app of this machine is newer. The terminal client
//! and the desktop app share the settings file and the database; when one is updated and
//! the other is not, the newer one may write what the older one cannot read. Such a
//! failure is told as what it is, with the versions and the way out, instead of the raw
//! error, and nothing is deleted or downgraded to let the older app start.
//!
//! The settings file says which version wrote it on a comment line, which every version
//! skips; the database says it by the migrations it records.

use std::{
    fmt,
    path::{Path, PathBuf},
};

use dusk_protocol::release::{App, AppVersion, tag_version};

use super::super::{apps, update::VERSION};

/// The comment line of the settings file that names the version that wrote it.
pub const STAMP: &str = "# written by duskcode ";

/// What could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Config,
    Database,
    /// The core another app serves on the local socket.
    Core,
}

/// The failure, with what is known about the newer version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    pub part: Part,
    /// The file; none for the core.
    pub path: Option<PathBuf>,
    /// The version that wrote it, as a tag, when it says.
    pub writer: Option<String>,
    /// This app's version, as a tag.
    pub this: String,
    /// What failed, as the error said.
    pub detail: String,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.what())
    }
}

impl std::error::Error for Mismatch {}

impl Mismatch {
    fn new(part: Part, path: Option<&Path>, writer: Option<String>, detail: String) -> Self {
        Self {
            part,
            path: path.map(Path::to_path_buf),
            writer,
            this: format!("v{VERSION}"),
            detail,
        }
    }

    /// The core on the socket is `version`, newer than this app.
    pub fn core(version: &str, detail: String) -> Self {
        let writer = Some(format!("v{}", version.trim_start_matches('v')));
        Self::new(Part::Core, None, writer, detail)
    }

    /// What failed, in one line.
    pub fn what(&self) -> String {
        let this = plain(&self.this);
        let shown = |path: &Option<PathBuf>| {
            path.as_deref()
                .map(|path| format!(" {}", path.display()))
                .unwrap_or_default()
        };
        match (self.part, self.writer.as_deref()) {
            (Part::Config, Some(writer)) => format!(
                "Dusk Code {this} cannot read its settings file{}: it was saved by Dusk Code {}.",
                shown(&self.path),
                plain(writer)
            ),
            (Part::Config, None) => format!(
                "Dusk Code {this} cannot read its settings file{}: it holds settings this version does not know.",
                shown(&self.path)
            ),
            (Part::Database, _) => format!(
                "Dusk Code {this} cannot open its database{}: a newer version has changed it.",
                shown(&self.path)
            ),
            (Part::Core, writer) => format!(
                "Dusk Code {this} cannot use the Dusk Code core that is running: it is {}, a newer version.",
                writer.map_or("newer", plain)
            ),
        }
    }

    /// The whole message for the running app, with the other app as it is installed.
    pub fn message(&self) -> String {
        let installed = apps::installed(&apps::Places::of_this_machine());
        let me = installed.first().map_or(App::Terminal, |this| this.app);
        let other = installed.get(1).map(apps::Found::to_version);
        self.message_for(me, other.as_ref())
    }

    /// The whole message as `me` says it, `other` being the other app when installed:
    /// what failed, the likely reason, the way out, and the raw error last.
    pub fn message_for(&self, me: App, other: Option<&AppVersion>) -> String {
        let thing = match self.part {
            Part::Config => "settings",
            Part::Database => "database",
            Part::Core => "core",
        };
        // The other app is the likely cause only when it is newer, or its version unknown.
        let suspect = other.filter(|other| {
            other
                .current
                .as_deref()
                .is_none_or(|current| tag_version(current) > tag_version(&self.this))
        });
        let newer = self
            .writer
            .clone()
            .or_else(|| suspect.and_then(|other| other.current.clone()))
            .map(|tag| format!(" ({})", plain(&tag)))
            .unwrap_or_default();
        let changed = match self.part {
            Part::Core => "runs a newer core".to_owned(),
            _ => format!("changed the {thing}"),
        };
        let cannot = match self.part {
            Part::Core => "cannot talk to it",
            _ => "cannot read it",
        };
        let why = match suspect {
            Some(other) => format!(
                "Another Dusk Code app on this machine is newer: probably the {}{newer} was \
                 updated and {changed}, and this older {} {cannot}.",
                other.app.called(),
                me.called()
            ),
            None => format!(
                "Another Dusk Code app on this machine is newer{newer}: it {changed}, and this \
                 older {} {cannot}.",
                me.called()
            ),
        };
        let both = other.map(|other| format!(" and the {}", other.app.called()));
        let way_out = match me {
            App::Terminal => format!(
                "Run `duskcode --update` to update the terminal client{} to the newest version.",
                both.unwrap_or_default()
            ),
            App::Desktop => format!(
                "Click Update now to update the desktop app{} to the newest version.",
                both.unwrap_or_default()
            ),
        };
        [
            self.what(),
            why,
            way_out,
            "Nothing was changed or deleted: the settings and the database stay as they are."
                .to_owned(),
            format!("Details: {}", self.detail),
        ]
        .join("\n")
    }
}

/// The mismatch an error is, or was caused by.
pub fn find(error: &anyhow::Error) -> Option<&Mismatch> {
    error
        .chain()
        .find_map(|cause| cause.downcast_ref::<Mismatch>())
}

fn plain(tag: &str) -> &str {
    tag.trim_start_matches('v')
}

/// The version the settings file says wrote it, as a tag. Only the comment lines at its
/// head are read, so a file of any newer format still tells.
pub fn stamp(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    let version = text
        .lines()
        .take_while(|line| line.starts_with('#'))
        .find_map(|line| line.strip_prefix(STAMP))?;
    let tag = format!("v{}", version.trim());
    tag_version(&tag).map(|_| tag)
}

/// A settings file that did not parse: a mismatch when a newer version wrote it, or,
/// unstamped, when it holds a key or value this version does not know and another
/// installed app is newer. Otherwise the error as it was.
pub fn config(
    path: &Path,
    bytes: &[u8],
    error: anyhow::Error,
    ours: &str,
    other: impl FnOnce() -> Option<String>,
) -> anyhow::Error {
    let ours = format!("v{}", plain(ours));
    let newer = |tag: &str| tag_version(tag) > tag_version(&ours);
    let writer = match stamp(bytes) {
        Some(writer) if newer(&writer) => Some(writer),
        Some(_) => return error,
        None => {
            let text = format!("{error:#}");
            let unknown = text.contains("unknown field") || text.contains("expected one of");
            if !unknown || !other().is_some_and(|tag| newer(&tag)) {
                return error;
            }
            None
        }
    };
    let mut mismatch = Mismatch::new(Part::Config, Some(path), writer, format!("{error:#}"));
    mismatch.this = ours;
    anyhow::Error::new(mismatch)
}

/// The version of the other installed app, as a tag.
pub fn other_version() -> Option<String> {
    let installed = apps::installed(&apps::Places::of_this_machine());
    installed.get(1)?.version.clone()
}

/// A database that did not open: a mismatch when a newer build recorded migrations this
/// one does not have, or changed one it has.
pub fn database(
    path: &Path,
    newest_recorded: Option<i64>,
    newest_known: i64,
    error: anyhow::Error,
) -> anyhow::Error {
    let changed = error.chain().any(|cause| {
        matches!(
            cause.downcast_ref::<sqlx::migrate::MigrateError>(),
            Some(sqlx::migrate::MigrateError::VersionMismatch(_))
        )
    });
    let ahead = newest_recorded.is_some_and(|recorded| recorded > newest_known);
    if !changed && !ahead {
        return error;
    }
    anyhow::Error::new(Mismatch::new(
        Part::Database,
        Some(path),
        None,
        format!("{error:#}"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop(version: &str) -> AppVersion {
        AppVersion {
            app: App::Desktop,
            current: Some(version.to_owned()),
            blocked: None,
        }
    }

    #[test]
    fn the_stamp_is_read_from_the_head_only() {
        assert_eq!(
            stamp(b"# settings\n# written by duskcode 0.79.0\nproviders: {}\n").as_deref(),
            Some("v0.79.0")
        );
        assert_eq!(
            stamp(b"providers: {}\n# written by duskcode 0.79.0\n"),
            None
        );
        assert_eq!(stamp(b"# written by duskcode soon\n"), None);
    }

    #[test]
    fn only_a_newer_or_unknown_writer_is_a_mismatch() {
        let path = Path::new("/c/config.yml");
        let failed = || anyhow::anyhow!("invalid configuration YAML: unknown field `x`");
        let newer = b"# written by duskcode 999.0.0\nx: 1\n";
        assert!(find(&config(path, newer, failed(), "0.78.1", || None)).is_some());
        let older = b"# written by duskcode 0.1.0\nx: 1\n";
        assert!(find(&config(path, older, failed(), "0.78.1", || None)).is_none());
        // Unstamped: only when an installed app is newer.
        let bare = b"x: 1\n";
        let newer_other = || Some("v999.0.0".to_owned());
        assert!(find(&config(path, bare, failed(), "0.78.1", newer_other)).is_some());
        assert!(find(&config(path, bare, failed(), "0.78.1", || None)).is_none());
        // A typo is not a version problem.
        let typo = || anyhow::anyhow!("invalid configuration YAML: expected a number");
        assert!(find(&config(path, bare, typo(), "0.78.1", newer_other)).is_none());
    }

    #[test]
    fn the_terminal_message_names_both_versions_and_the_way_out() {
        let path = Path::new("/home/me/.config/duskcode/config.yml");
        let failed = anyhow::anyhow!(
            "invalid configuration YAML: unknown field `fresh` at line 3, column 1"
        );
        let error = config(
            path,
            b"# written by duskcode 0.79.0\nfresh: 1\n",
            failed,
            "0.78.1",
            || None,
        );
        let mismatch = find(&error).unwrap();
        assert_eq!(
            mismatch.message_for(App::Terminal, Some(&desktop("v0.79.0"))),
            "Dusk Code 0.78.1 cannot read its settings file /home/me/.config/duskcode/config.yml: \
             it was saved by Dusk Code 0.79.0.\n\
             Another Dusk Code app on this machine is newer: probably the desktop app (0.79.0) \
             was updated and changed the settings, and this older terminal client cannot read it.\n\
             Run `duskcode --update` to update the terminal client and the desktop app to the \
             newest version.\n\
             Nothing was changed or deleted: the settings and the database stay as they are.\n\
             Details: invalid configuration YAML: unknown field `fresh` at line 3, column 1"
        );
    }

    #[test]
    fn the_desktop_message_offers_the_button() {
        let mut mismatch = Mismatch::new(
            Part::Database,
            Some(Path::new("/s/state.db")),
            None,
            "migrate state database: migration 70 was previously applied but has been modified"
                .to_owned(),
        );
        mismatch.this = "v0.78.1".to_owned();
        let terminal = AppVersion {
            app: App::Terminal,
            current: Some("v0.79.0".to_owned()),
            blocked: None,
        };
        assert_eq!(
            mismatch.message_for(App::Desktop, Some(&terminal)),
            "Dusk Code 0.78.1 cannot open its database /s/state.db: a newer version has changed it.\n\
             Another Dusk Code app on this machine is newer: probably the terminal client \
             (0.79.0) was updated and changed the database, and this older desktop app cannot \
             read it.\n\
             Click Update now to update the desktop app and the terminal client to the newest \
             version.\n\
             Nothing was changed or deleted: the settings and the database stay as they are.\n\
             Details: migrate state database: migration 70 was previously applied but has been \
             modified"
        );
    }

    #[test]
    fn an_older_other_app_is_not_blamed() {
        let mut mismatch = Mismatch::core("0.80.0", "the core speaks 43".to_owned());
        mismatch.this = "v0.78.1".to_owned();
        let message = mismatch.message_for(App::Terminal, Some(&desktop("v0.70.0")));
        assert!(message.starts_with(
            "Dusk Code 0.78.1 cannot use the Dusk Code core that is running: it is 0.80.0, a \
             newer version.\nAnother Dusk Code app on this machine is newer (0.80.0): it runs a \
             newer core, and this older terminal client cannot talk to it."
        ));
    }
}
