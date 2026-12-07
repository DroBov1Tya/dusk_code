//! The desktop app's place in the applications list on Linux. Run as an AppImage, it
//! writes `duskcode.desktop` into `applications` of the data folder (`~/.local/share`),
//! pointing at the image, and its icons into the hicolor theme there, copied out of the
//! image. The entry names the version, so it is written again on the first start after
//! an update, and when the image was moved. The user may take the app off the list; that
//! choice is kept in the config folder and holds until the user adds it again.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context, Result};

use crate::{
    init::paths::Paths,
    release::{app_update, resources, update::VERSION},
};

/// The window's app ID, which is the entry's name, its icon's and its `StartupWMClass`:
/// the dock finds the window's entry by it on Wayland and on X11 alike.
pub const APP_ID: &str = "duskcode";

/// The square sizes of the icon the image carries, in pixels; the theme also gets it as SVG.
pub const ICON_SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

/// Kept in the config folder when the user took the app off the list.
const REMOVED: &str = "desktop-entry-removed";

/// Whether the app runs as an AppImage, the one form it puts in the list.
pub fn offered() -> bool {
    cfg!(target_os = "linux") && app_update::running_bundle().is_some()
}

/// Whether the user keeps the app in the list.
pub fn listed(paths: &Paths) -> bool {
    !paths.config_root().join(REMOVED).exists()
}

/// At the start of the app: puts it in the list, or brings its entry up to date, unless
/// the user took it off.
pub fn at_start(paths: &Paths) -> Result<()> {
    if !offered() || !listed(paths) {
        return Ok(());
    }
    write(&data_home()?)
}

/// Puts the app in the list again.
pub fn add(paths: &Paths) -> Result<()> {
    match fs::remove_file(paths.config_root().join(REMOVED)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(error).context("cannot keep the choice");
        }
        _ => {}
    }
    write(&data_home()?)
}

/// Takes the app off the list and keeps it off.
pub fn remove(paths: &Paths) -> Result<()> {
    crate::init::files::write_private(&paths.config_root().join(REMOVED), b"")
        .context("cannot keep the choice")?;
    let home = data_home()?;
    for file in files(&home) {
        match fs::remove_file(&file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(error).with_context(|| format!("cannot remove {}", file.display()));
            }
            _ => {}
        }
    }
    refresh(&home);
    Ok(())
}

/// The entry and the icons in `data_home`, whether they exist or not.
pub fn files(data_home: &Path) -> Vec<PathBuf> {
    std::iter::once(entry_file(data_home))
        .chain(icons().map(|icon| data_home.join(icon)))
        .collect()
}

/// `~/.local/share`, or the data folder XDG_DATA_HOME names.
fn data_home() -> Result<PathBuf> {
    let root = resources::data_root()?;
    root.parent()
        .map(Path::to_path_buf)
        .context("the data folder has no parent")
}

fn entry_file(data_home: &Path) -> PathBuf {
    data_home.join(format!("applications/{APP_ID}.desktop"))
}

/// The icons, relative to a data folder; the image keeps them under `usr/share`.
fn icons() -> impl Iterator<Item = String> {
    ICON_SIZES
        .iter()
        .map(|size| format!("icons/hicolor/{size}x{size}/apps/{APP_ID}.png"))
        .chain(std::iter::once(format!(
            "icons/hicolor/scalable/apps/{APP_ID}.svg"
        )))
}

/// Writes the entry for the running image and its icons, when the entry differs.
fn write(data_home: &Path) -> Result<()> {
    let image = app_update::running_bundle().context("the app does not run as an AppImage")?;
    let text = entry(&image, VERSION).with_context(|| {
        format!(
            "the path {} cannot be named in a desktop entry",
            image.display()
        )
    })?;
    let file = entry_file(data_home);
    if fs::read_to_string(&file).is_ok_and(|was| was == text) {
        return Ok(());
    }
    // The image mounted while it runs, which the runtime names.
    if let Some(mounted) = std::env::var_os("APPDIR").map(PathBuf::from) {
        for icon in icons() {
            let from = mounted.join("usr/share").join(&icon);
            if from.is_file() {
                put(&data_home.join(&icon), &fs::read(&from)?)?;
            }
        }
    }
    put(&file, text.as_bytes())?;
    refresh(data_home);
    Ok(())
}

/// Writes `bytes` at `file` by a rename, so a reader never sees half of it.
fn put(file: &Path, bytes: &[u8]) -> Result<()> {
    let folder = file.parent().context("no folder")?;
    fs::create_dir_all(folder).with_context(|| format!("cannot make {}", folder.display()))?;
    let staged = folder.join(format!(".{APP_ID}-{}", uuid::Uuid::now_v7()));
    let written = fs::write(&staged, bytes).and_then(|()| fs::rename(&staged, file));
    if written.is_err() {
        let _ = fs::remove_file(&staged);
    }
    written.with_context(|| format!("cannot write {}", file.display()))
}

/// The desktop's caches of entries and icons, where their tools are installed; without
/// them the desktop finds the files by itself, only later.
fn refresh(data_home: &Path) {
    let run = |command: &mut Command| {
        let _ = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    };
    run(Command::new("update-desktop-database").arg(data_home.join("applications")));
    run(Command::new("gtk-update-icon-cache")
        .args(["--force", "--ignore-theme-index", "--quiet"])
        .arg(data_home.join("icons/hicolor")));
}

/// The entry that starts the AppImage at `image`; `None` for a path an entry cannot name.
fn entry(image: &Path, version: &str) -> Option<String> {
    let exec = exec_argument(image.to_str()?)?;
    Some(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Duskcode\n\
         Comment=An agent system for code\n\
         Exec={exec} %U\n\
         TryExec={try_exec}\n\
         Icon={APP_ID}\n\
         StartupWMClass={APP_ID}\n\
         Categories=Development;IDE;\n\
         Terminal=false\n\
         X-AppImage-Version={version}\n",
        try_exec = escape_value(image.to_str()?),
    ))
}

/// A path as one argument of `Exec`: quoted when it holds a reserved character, and
/// escaped as every string value of an entry is. A line break cannot be written.
fn exec_argument(path: &str) -> Option<String> {
    if path.contains(['\n', '\r']) {
        return None;
    }
    let reserved = |c: char| " \t\"'\\><~|&;$*?#()`".contains(c);
    let argument = if path.contains(reserved) {
        let mut quoted = String::from("\"");
        for c in path.chars() {
            if matches!(c, '"' | '`' | '$' | '\\') {
                quoted.push('\\');
            }
            quoted.push(c);
        }
        quoted.push('"');
        quoted
    } else {
        path.to_owned()
    };
    // `%` starts a field code; a literal one is doubled.
    Some(escape_value(&argument).replace('%', "%%"))
}

/// A string value of an entry: its backslashes doubled.
fn escape_value(value: &str) -> String {
    value.replace('\\', "\\\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_starts_the_image_with_its_icon() {
        let text = entry(Path::new("/home/me/Apps/Duskcode.AppImage"), "0.79.0").unwrap();
        assert_eq!(
            text,
            "[Desktop Entry]\nType=Application\nName=Duskcode\nComment=An agent system for \
             code\nExec=/home/me/Apps/Duskcode.AppImage %U\nTryExec=/home/me/Apps/Duskcode.\
             AppImage\nIcon=duskcode\nStartupWMClass=duskcode\nCategories=Development;IDE;\n\
             Terminal=false\nX-AppImage-Version=0.79.0\n"
        );
    }

    /// A moved image or a new version changes the entry, which is then written again.
    #[test]
    fn the_entry_follows_the_image_and_the_version() {
        let at = |path: &str, version: &str| entry(Path::new(path), version).unwrap();
        assert_ne!(
            at("/a/Duskcode.AppImage", "1.0.0"),
            at("/b/Duskcode.AppImage", "1.0.0")
        );
        assert_ne!(
            at("/a/Duskcode.AppImage", "1.0.0"),
            at("/a/Duskcode.AppImage", "1.0.1")
        );
    }

    #[test]
    fn a_path_is_quoted_and_escaped_as_the_spec_asks() {
        assert_eq!(
            exec_argument("/opt/Duskcode.AppImage").unwrap(),
            "/opt/Duskcode.AppImage"
        );
        assert_eq!(
            exec_argument("/home/me/My Apps/Duskcode.AppImage").unwrap(),
            "\"/home/me/My Apps/Duskcode.AppImage\""
        );
        // `$` is escaped inside the quotes, and that backslash once more as a value.
        assert_eq!(exec_argument("/x/$HOME/a").unwrap(), "\"/x/\\\\$HOME/a\"");
        assert_eq!(exec_argument("/x/100%/a").unwrap(), "/x/100%%/a");
        assert_eq!(exec_argument("/x/a\nb"), None);
    }

    #[test]
    fn the_icons_are_listed_by_size_and_as_svg() {
        let found = files(Path::new("/d"));
        assert_eq!(found[0], Path::new("/d/applications/duskcode.desktop"));
        assert!(found.contains(&PathBuf::from("/d/icons/hicolor/48x48/apps/duskcode.png")));
        assert!(found.contains(&PathBuf::from(
            "/d/icons/hicolor/scalable/apps/duskcode.svg"
        )));
        assert_eq!(found.len(), 2 + ICON_SIZES.len());
    }

    #[test]
    fn the_choice_to_stay_off_the_list_is_kept() {
        let paths = crate::testing::temp_paths("desktop_entry");
        fs::create_dir_all(paths.config_root()).unwrap();
        assert!(listed(&paths));
        fs::write(paths.config_root().join(REMOVED), "").unwrap();
        assert!(!listed(&paths));
    }
}
