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

/// A release tag as it orders: the three numbers, then a pre-release before its own full
/// release, as semver has it (`0.79.1-beta.1` < `0.79.1-beta.2` < `0.79.1`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TagVersion {
    numbers: (u64, u64, u64),
    stage: Stage,
}

/// The order of the variants is the order of the versions.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    /// The parts of the suffix between its dots; of two that start alike the longer is
    /// the later.
    Pre(Vec<Part>),
    Full,
}

/// A number is before any word, and numbers order as numbers: `beta.2` < `beta.10`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Word(String),
}

impl TagVersion {
    /// Whether the tag has a suffix, such as `-beta.1`.
    pub fn is_prerelease(&self) -> bool {
        self.stage != Stage::Full
    }
}

/// `v1.2.3` or `v1.2.3-beta.1`, for ordering; `None` for anything else, which orders
/// first. The suffix is parts of `0-9 A-Z a-z -` between dots, none empty.
pub fn tag_version(tag: &str) -> Option<TagVersion> {
    let tag = tag.strip_prefix('v')?;
    let (numbers, suffix) = match tag.split_once('-') {
        Some((numbers, suffix)) => (numbers, Some(suffix)),
        None => (tag, None),
    };
    let mut parts = numbers.split('.').map(number);
    let numbers = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() {
        return None;
    }
    let stage = match suffix {
        None => Stage::Full,
        Some(suffix) => Stage::Pre(suffix.split('.').map(part).collect::<Option<_>>()?),
    };
    Some(TagVersion { numbers, stage })
}

/// Digits only: `str::parse` alone would take `+1`.
fn number(text: &str) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok())?
}

fn part(text: &str) -> Option<Part> {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    if text.is_empty() || !text.bytes().all(plain) {
        return None;
    }
    Some(match text.bytes().all(|byte| byte.is_ascii_digit()) {
        true => Part::Number(text.parse().ok()?),
        false => Part::Word(text.to_owned()),
    })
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
    fn a_prerelease_is_between_the_release_before_and_its_own() {
        let ordered = [
            "v0.79.0",
            "v0.79.1-alpha",
            "v0.79.1-alpha.1",
            "v0.79.1-beta.1",
            "v0.79.1-beta.2",
            "v0.79.1-beta.10",
            "v0.79.1-beta.x",
            "v0.79.1-nightly-20261206",
            "v0.79.1-rc.1",
            "v0.79.1",
            "v0.79.2-beta.1",
            "v0.80.0",
        ];
        for pair in ordered.windows(2) {
            let (older, newer) = (tag_version(pair[0]), tag_version(pair[1]));
            assert!(older.is_some() && older < newer, "{pair:?}");
        }
        assert!(tag_version("v0.79.1-beta.1").unwrap().is_prerelease());
        assert!(!tag_version("v0.79.1").unwrap().is_prerelease());
        assert_eq!(tag_version("v0.79.1-beta.1"), tag_version("v0.79.1-beta.1"));
    }

    #[test]
    fn what_is_not_a_tag_is_no_version() {
        for tag in [
            "0.79.1",
            "v1.2",
            "v1.2.3.4",
            "v1.2.x",
            "v+1.2.3",
            "v1.2.3-",
            "v1.2.3-beta..1",
            "v1.2.3-beta/1",
            "v1.2.3-beta 1",
            "v1.2.3+build",
            "v1.2.3-99999999999999999999999",
            "",
        ] {
            assert_eq!(tag_version(tag), None, "{tag}");
        }
    }

    #[test]
    fn a_prerelease_is_behind_its_release_and_ahead_of_the_one_before() {
        let beta = app(Some("v0.79.1-beta.1"), None);
        assert!(beta.behind("v0.79.1"));
        assert!(beta.behind("v0.79.1-beta.2"));
        assert!(!beta.behind("v0.79.0"));
        assert_eq!(
            beta.line("v0.79.1"),
            "Desktop 0.79.1-beta.1 \u{2192} 0.79.1"
        );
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
