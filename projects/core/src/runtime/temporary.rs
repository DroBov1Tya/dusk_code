//! Where temporary chats keep their files: a private folder in the system's temporary
//! folder, removed when this process ends. A lock held for as long as the process lives
//! tells the next start which folders a crash left behind.

use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result};
use uuid::Uuid;

use crate::init::create_private_dir;

const PREFIX: &str = "duskcode-temp-";
/// A folder takes its name only once its lock is held; until then it is made under this.
const MAKING: &str = "duskcode-making-";
const ALIVE: &str = "alive.lock";
/// A folder with no lock file yet may be one another process is still making.
const BEING_MADE: Duration = Duration::from_secs(60);

pub struct TemporaryRoot {
    pub path: PathBuf,
    _alive: File,
}

impl TemporaryRoot {
    /// Removes the folders dead processes left, then makes this one's.
    ///
    /// A sweep takes a mark it can lock for a dead owner's, so the folder must never be
    /// seen with its mark not yet locked: another start in that moment removed it, and
    /// this one failed on the missing folder. It is made under a name no sweep reads as
    /// a temporary folder and renamed once the lock is held; the lock stays with the file.
    pub fn make() -> Result<Self> {
        Self::make_in(&std::env::temp_dir())
    }

    fn make_in(base: &Path) -> Result<Self> {
        sweep(base);
        let id = Uuid::now_v7();
        let making = base.join(format!("{MAKING}{id}"));
        let path = base.join(format!("{PREFIX}{id}"));
        create_private_dir(&making)?;
        let alive = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(making.join(ALIVE))
            .context("mark the temporary folder as in use")
            .and_then(|alive| {
                alive
                    .try_lock()
                    .context("lock the temporary folder's mark")?;
                fs::rename(&making, &path).context("name the temporary folder")?;
                Ok(alive)
            });
        let alive = match alive {
            Ok(alive) => alive,
            Err(error) => {
                let _ = fs::remove_dir_all(&making);
                return Err(error);
            }
        };
        Ok(Self {
            path,
            _alive: alive,
        })
    }

    /// The file whose lock says this process lives; it exists for as long as the folder.
    pub fn mark(&self) -> PathBuf {
        self.path.join(ALIVE)
    }
}

impl Drop for TemporaryRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Every temporary chat's folder in the temporary folder, this process's and others',
/// resolved: what a plugin's call must not see. Only real folders, never a link.
pub fn folders() -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(std::env::temp_dir()) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(PREFIX))
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.path().canonicalize().ok())
        .collect()
}

/// A folder is abandoned when nobody holds its lock. The temporary folder may be shared
/// with other users, so only real folders are touched, never a link to one.
fn sweep(base: &Path) {
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let making = name.starts_with(MAKING);
        if !making && !name.starts_with(PREFIX) {
            continue;
        }
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !metadata.is_dir() {
            continue;
        }
        let stale = || {
            metadata
                .modified()
                .ok()
                .and_then(|made| made.elapsed().ok())
                .is_some_and(|age| age > BEING_MADE)
        };
        // A folder still being made is judged by its age alone: its mark may exist
        // and not be locked yet.
        let abandoned = match File::open(path.join(ALIVE)) {
            _ if making => stale(),
            Ok(alive) => alive.try_lock().is_ok(),
            Err(_) => stale(),
        };
        if abandoned {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_goes_with_its_owner_and_a_live_one_is_left_alone() {
        let first = TemporaryRoot::make().unwrap();
        let kept = first.path.clone();
        fs::write(kept.join("note"), "secret").unwrap();
        // Another start sweeps: the first is alive, so it stays.
        let second = TemporaryRoot::make().unwrap();
        assert!(kept.join("note").exists());
        drop(first);
        assert!(!kept.exists());
        drop(second);
    }

    /// Starts at once sweep each other's folders: none may take one whose mark its
    /// owner has made and not yet locked. In a folder of its own, so each sweep is short
    /// and the starts meet often.
    #[test]
    fn starts_at_once_never_remove_each_others_folder() {
        let base = std::env::temp_dir().join(format!("dusk_temporary_{}", Uuid::now_v7()));
        fs::create_dir(&base).unwrap();
        let starts: Vec<_> = (0..16)
            .map(|_| {
                let base = base.clone();
                std::thread::spawn(move || {
                    for _ in 0..200 {
                        let root = TemporaryRoot::make_in(&base).unwrap();
                        assert!(root.mark().exists(), "{:?}", root.path);
                    }
                })
            })
            .collect();
        let held: Vec<_> = starts.into_iter().map(|start| start.join()).collect();
        fs::remove_dir_all(&base).unwrap();
        for start in held {
            start.unwrap();
        }
    }
}
