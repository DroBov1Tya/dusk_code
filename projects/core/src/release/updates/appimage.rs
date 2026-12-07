//! Updating the desktop app on Linux, where it is one AppImage file. The new image is
//! written beside the running one under a temporary name, made runnable and asked its
//! version, and then one rename puts it in place. The running app goes on from the copy
//! mounted when it started until the user restarts it, and any failure leaves the file as
//! it was.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context, Result, ensure};

/// The image a release of `version` carries for the processor `arch`, as
/// `scripts/package-linux.sh` names it: `x86_64` or `aarch64`.
pub(super) fn name(version: &str, arch: &str) -> String {
    format!("Duskcode-{version}-linux-{arch}.AppImage")
}

/// The file beside the image the new one is written to. It is made before the download,
/// so a folder this user cannot write is said before anything is fetched; dropped before
/// it is put in place, it is deleted.
pub(super) struct Staged {
    path: PathBuf,
    file: Option<File>,
}

impl Staged {
    pub(super) fn beside(image: &Path) -> Result<Self> {
        let folder = image.parent().context("the AppImage has no folder")?;
        let path = folder.join(format!(
            ".duskcode-update-{}.AppImage",
            uuid::Uuid::now_v7()
        ));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .with_context(|| {
                format!(
                    "cannot write next to {}, so it cannot be replaced; move the AppImage to a \
                     folder you can write, or download the new one from the release page",
                    image.display()
                )
            })?;
        Ok(Self {
            path,
            file: Some(file),
        })
    }

    /// Writes `bytes`, checks that they run as `version` of the desktop app, and renames
    /// them over `image`.
    pub(super) fn put(mut self, bytes: &[u8], image: &Path, version: &str) -> Result<()> {
        let mut file = self
            .file
            .take()
            .context("the update was already put in place")?;
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .context("cannot write the download")?;
        // A file still open for writing cannot be run.
        drop(file);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&self.path, fs::Permissions::from_mode(0o755))
                .context("cannot make the new AppImage runnable")?;
        }
        let says = version_of(&self.path);
        ensure!(
            says.as_deref() == Some(version),
            "the downloaded AppImage does not run as {version} here; nothing was changed"
        );
        fs::rename(&self.path, image).with_context(|| {
            format!(
                "cannot put the new AppImage in place of {}",
                image.display()
            )
        })?;
        // The rename is kept across a crash only once the folder is written out.
        if let Some(folder) = image.parent()
            && let Ok(folder) = File::open(folder)
        {
            let _ = folder.sync_all();
        }
        Ok(())
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        // Put in place, the file has the image's name and nothing is left at this one.
        let _ = fs::remove_file(&self.path);
    }
}

/// The version the desktop app in the AppImage `image` says it is, as `1.2.3`. The image
/// unpacks itself to run, so this works without FUSE too.
pub(super) fn version_of(image: &Path) -> Option<String> {
    let output = Command::new(image)
        .arg("--version")
        .env("APPIMAGE_EXTRACT_AND_RUN", "1")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    text.trim()
        .strip_prefix("duskcode-gui ")
        .map(|version| version.trim().to_owned())
}

/// Whether `file` is an AppImage: its ELF header carries the AppImage mark (type 2).
pub(super) fn is_appimage(file: &Path) -> bool {
    let mut head = [0u8; 11];
    File::open(file)
        .and_then(|mut file| std::io::Read::read_exact(&mut file, &mut head))
        .is_ok_and(|()| head.starts_with(b"\x7fELF") && head[8..11] == *b"AI\x02")
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_image_is_named_by_version_and_processor() {
        assert_eq!(
            name("0.79.0", "x86_64"),
            "Duskcode-0.79.0-linux-x86_64.AppImage"
        );
        assert_eq!(
            name("0.79.1-beta.1", "aarch64"),
            "Duskcode-0.79.1-beta.1-linux-aarch64.AppImage"
        );
    }

    /// A stand-in for the image: a script that tells `version` as the desktop app does.
    fn image_saying(version: &str) -> Vec<u8> {
        format!("#!/bin/sh\necho 'duskcode-gui {version}'\n").into_bytes()
    }

    #[test]
    fn only_an_image_that_runs_as_the_release_replaces_the_old_one() {
        let dir = crate::testing::temp_dir("appimage");
        fs::create_dir_all(&dir).unwrap();
        let image = dir.join("Duskcode.AppImage");
        fs::write(&image, "old").unwrap();
        let wrong =
            Staged::beside(&image)
                .unwrap()
                .put(&image_saying("998.0.0"), &image, "999.0.0");
        assert!(
            wrong
                .unwrap_err()
                .to_string()
                .contains("does not run as 999.0.0")
        );
        assert_eq!(fs::read_to_string(&image).unwrap(), "old");
        Staged::beside(&image)
            .unwrap()
            .put(&image_saying("999.0.0"), &image, "999.0.0")
            .unwrap();
        assert_eq!(version_of(&image).as_deref(), Some("999.0.0"));
        // Nothing of either try is left beside the image, and one dropped unused goes too.
        drop(Staged::beside(&image).unwrap());
        let left: Vec<_> = fs::read_dir(&dir).unwrap().collect();
        assert_eq!(left.len(), 1);
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_named() {
        let image = Path::new("/proc/Duskcode.AppImage");
        let error = Staged::beside(image).err().unwrap().to_string();
        assert!(error.contains("/proc/Duskcode.AppImage"), "{error}");
    }

    #[test]
    fn an_appimage_is_told_by_its_mark() {
        let dir = crate::testing::temp_dir("appimage_mark");
        fs::create_dir_all(&dir).unwrap();
        let image = dir.join("image");
        fs::write(&image, b"\x7fELF\x02\x01\x01\x00AI\x02rest").unwrap();
        let binary = dir.join("binary");
        fs::write(&binary, b"\x7fELF\x02\x01\x01\x00\x00\x00\x00rest").unwrap();
        assert!(is_appimage(&image));
        assert!(!is_appimage(&binary));
        assert!(!is_appimage(&dir.join("missing")));
    }
}
