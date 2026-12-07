//! The apps of this machine an update covers: the running one, and the other one when it
//! is installed where the installers put it. The terminal client is a binary under the
//! data folder (`install-tui.sh`), linked from a folder on PATH; the desktop app is
//! `Duskcode.app` in `/Applications` or `~/Applications` on macOS (`install-gui.sh`, or
//! dragged out of the disk image), and an AppImage beside the terminal client on Linux
//! (`install-gui.sh`), or wherever it runs from.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use dusk_protocol::release::{App, AppVersion};

use super::{
    super::{app_update, update::VERSION},
    appimage,
};

/// How to update each app by hand, when an update from here cannot.
const TERMINAL_BY_HAND: &str = "run `duskcode --update`, or install.sh again";
const DESKTOP_BY_HAND: &str =
    "open the desktop app and install the update in Settings, or run install.sh again";

/// An installed app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub app: App,
    /// The terminal client's binary, or the desktop app's bundle (its AppImage on Linux).
    pub path: PathBuf,
    /// As a tag, such as `v0.78.1`.
    pub version: Option<String>,
    /// Why an update from here cannot replace it, and how to update it instead.
    pub blocked: Option<String>,
}

impl Found {
    pub fn to_version(&self) -> AppVersion {
        AppVersion {
            app: self.app,
            current: self.version.clone(),
            blocked: self.blocked.clone(),
        }
    }

    /// How to update this app by hand.
    pub fn by_hand(&self) -> &'static str {
        match self.app {
            App::Terminal => TERMINAL_BY_HAND,
            App::Desktop => DESKTOP_BY_HAND,
        }
    }
}

/// Where each app is looked for, the first match winning.
#[derive(Debug, Clone, Default)]
pub struct Places {
    pub terminal: Vec<PathBuf>,
    pub desktop: Vec<PathBuf>,
}

impl Places {
    /// Where the installers put the apps on this machine.
    pub fn of_this_machine() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|home| home.is_absolute());
        let mut places = Self::default();
        if let Ok(data) = super::super::resources::data_root() {
            places.terminal.push(data.join("bin/duskcode"));
            if !cfg!(target_os = "macos") {
                places.desktop.push(data.join("bin/duskcode-gui"));
            }
        }
        // The links install-tui.sh makes, for a data folder set only in the shell.
        if let Some(home) = &home {
            places.terminal.push(home.join(".local/bin/duskcode"));
        }
        places
            .terminal
            .push(PathBuf::from("/usr/local/bin/duskcode"));
        if cfg!(target_os = "macos") {
            places
                .desktop
                .push(PathBuf::from("/Applications/Duskcode.app"));
            if let Some(home) = &home {
                places.desktop.push(home.join("Applications/Duskcode.app"));
            }
        }
        places
    }
}

/// The app this process is, where it is, and whether it can replace itself.
pub fn this_app() -> Found {
    let version = Some(format!("v{VERSION}"));
    if let Some(bundle) = app_update::running_bundle() {
        return Found {
            app: App::Desktop,
            path: bundle,
            version,
            blocked: None,
        };
    }
    let exe = std::env::current_exe()
        .and_then(fs::canonicalize)
        .unwrap_or_default();
    let name = exe
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let desktop = name.starts_with("duskcode-gui") || name.starts_with("Duskcode");
    let (app, blocked) = match (desktop, name) {
        (true, _) if cfg!(target_os = "linux") => (
            App::Desktop,
            Some(
                "it does not run as an AppImage; updates come from the AppImage of a release"
                    .to_owned(),
            ),
        ),
        (true, _) => (
            App::Desktop,
            Some("it does not run from its app bundle; run install.sh again".to_owned()),
        ),
        (false, "duskcode") => (App::Terminal, None),
        (false, _) => (
            App::Terminal,
            Some("this build is not an installed duskcode; run install.sh".to_owned()),
        ),
    };
    Found {
        app,
        path: exe,
        version,
        blocked,
    }
}

/// The running app first, then the other one if it is installed.
pub fn installed(places: &Places) -> Vec<Found> {
    let this = this_app();
    let other = find(places, this.app.other()).filter(|other| other.path != this.path);
    std::iter::once(this).chain(other).collect()
}

/// `app` where `places` say it may be.
pub fn find(places: &Places, app: App) -> Option<Found> {
    match app {
        App::Terminal => places.terminal.iter().find_map(|place| terminal_at(place)),
        App::Desktop => places.desktop.iter().find_map(|place| desktop_at(place)),
    }
}

fn terminal_at(place: &Path) -> Option<Found> {
    // A link is followed to the binary it names, which is what an update replaces.
    let path = fs::canonicalize(place).ok()?;
    let named = path.file_name().is_some_and(|name| name == "duskcode");
    (named && path.is_file()).then(|| Found {
        app: App::Terminal,
        version: terminal_version(&path),
        path,
        blocked: None,
    })
}

fn desktop_at(place: &Path) -> Option<Found> {
    // An AppImage on Linux, or a binary install-gui.sh built from source in its place,
    // which the release's image would replace.
    if place.extension().is_none_or(|extension| extension != "app") {
        if !place.is_file() {
            return None;
        }
        let image = appimage::is_appimage(place);
        return Some(Found {
            app: App::Desktop,
            path: place.to_path_buf(),
            version: image.then(|| desktop_version(place)).flatten(),
            blocked: (!image).then(|| {
                "it was built from source; run scripts/install-gui.sh in the checkout again"
                    .to_owned()
            }),
        });
    }
    let binary = place.join("Contents/MacOS/duskcode-gui");
    let link = fs::symlink_metadata(&binary).ok()?;
    // install-gui.sh builds a bundle from source around a link to its binary; the
    // release's app would replace a build the user made.
    let blocked = link.file_type().is_symlink().then(|| {
        "it was built from source; run scripts/install-gui.sh in the checkout again".to_owned()
    });
    Some(Found {
        app: App::Desktop,
        path: place.to_path_buf(),
        version: bundle_version(place),
        blocked,
    })
}

/// What `duskcode --version` says, as a tag.
pub fn terminal_version(binary: &Path) -> Option<String> {
    let output = Command::new(binary)
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let version = text.trim().strip_prefix("duskcode ")?;
    as_tag(version)
}

/// The version of the desktop app at `path`, as a tag: a bundle's, or an AppImage's.
pub fn desktop_version(path: &Path) -> Option<String> {
    if path.extension().is_some_and(|extension| extension == "app") {
        return bundle_version(path);
    }
    as_tag(&appimage::version_of(path)?)
}

/// The version in a bundle's Info.plist, as a tag. The release's plist is XML, written
/// by the packaging script.
pub fn bundle_version(bundle: &Path) -> Option<String> {
    let plist = fs::read_to_string(bundle.join("Contents/Info.plist")).ok()?;
    let after = plist
        .split("<key>CFBundleShortVersionString</key>")
        .nth(1)?;
    let value = after.trim_start().strip_prefix("<string>")?;
    as_tag(value.split("</string>").next()?)
}

fn as_tag(version: &str) -> Option<String> {
    let tag = format!("v{}", version.trim());
    dusk_protocol::release::tag_version(&tag).map(|_| tag)
}

/// The version of this app now on disk, when it differs from the running one: another
/// app's update replaced it while it runs.
pub fn installed_over(this: &Found) -> Option<String> {
    let on_disk = match this.app {
        App::Desktop => desktop_version(&this.path),
        App::Terminal => terminal_version(&this.path),
    }?;
    let running = dusk_protocol::release::tag_version(this.version.as_deref()?);
    (dusk_protocol::release::tag_version(&on_disk) > running).then_some(on_disk)
}

#[cfg(all(test, unix))]
pub(in crate::release) mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A terminal client that only tells its version.
    pub fn fake_terminal(path: &Path, version: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("#!/bin/sh\necho 'duskcode {version}'\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A desktop app bundle as the release ships it.
    pub fn fake_bundle(path: &Path, version: &str) {
        let contents = path.join("Contents");
        fs::create_dir_all(contents.join("MacOS")).unwrap();
        fs::write(contents.join("MacOS/duskcode-gui"), "").unwrap();
        let plist = format!(
            "<plist><dict>\n  <key>CFBundleShortVersionString</key><string>{version}</string>\n</dict></plist>\n"
        );
        fs::write(contents.join("Info.plist"), plist).unwrap();
    }

    #[test]
    fn apps_are_found_with_their_versions() {
        let dir = crate::testing::temp_dir("apps");
        fs::create_dir_all(&dir).unwrap();
        let binary = dir.join("share/duskcode/bin/duskcode");
        fake_terminal(&binary, "0.78.1");
        let link = dir.join("bin/duskcode");
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&binary, &link).unwrap();
        let bundle = dir.join("Applications/Duskcode.app");
        fake_bundle(&bundle, "0.78.1");
        let places = Places {
            terminal: vec![dir.join("missing/duskcode"), link],
            desktop: vec![dir.join("none/Duskcode.app"), bundle.clone()],
        };
        let terminal = find(&places, App::Terminal).unwrap();
        assert_eq!(terminal.path, fs::canonicalize(&binary).unwrap());
        assert_eq!(terminal.version.as_deref(), Some("v0.78.1"));
        let desktop = find(&places, App::Desktop).unwrap();
        assert_eq!(desktop.path, bundle);
        assert_eq!(desktop.version.as_deref(), Some("v0.78.1"));
        assert_eq!(desktop.blocked, None);
        assert_eq!(find(&Places::default(), App::Desktop), None);
    }

    #[test]
    fn an_appimage_is_updated_and_a_binary_built_from_source_is_left() {
        let dir = crate::testing::temp_dir("apps_linux");
        fs::create_dir_all(&dir).unwrap();
        let image = dir.join("image/duskcode-gui");
        let built = dir.join("built/duskcode-gui");
        for (path, head) in [(&image, b"AI\x02"), (&built, b"\0\0\0")] {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, [b"\x7fELF\x02\x01\x01\x00".as_slice(), head].concat()).unwrap();
        }
        let at = |place: &Path| {
            let places = Places {
                desktop: vec![place.to_path_buf()],
                ..Places::default()
            };
            find(&places, App::Desktop).unwrap()
        };
        assert_eq!(at(&image).blocked, None);
        assert!(at(&built).blocked.unwrap().contains("install-gui.sh"));
    }

    #[test]
    fn a_bundle_built_from_source_is_left_to_its_script() {
        let dir = crate::testing::temp_dir("apps");
        fs::create_dir_all(&dir).unwrap();
        let bundle = dir.join("Duskcode.app");
        fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
        std::os::unix::fs::symlink("/nowhere", bundle.join("Contents/MacOS/duskcode-gui")).unwrap();
        let places = Places {
            desktop: vec![bundle],
            ..Places::default()
        };
        let found = find(&places, App::Desktop).unwrap();
        assert!(found.blocked.unwrap().contains("install-gui.sh"));
        assert_eq!(found.version, None);
    }
}
