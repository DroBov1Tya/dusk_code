//! The machine: its platform, paths and resource use, and the archive of the data.

use crate::platform::Platform;

use crate::runtime::Runtime;

use crate::{
    init::paths::Paths,
    platform::usage::{self},
};

use anyhow::Result;

pub use dusk_protocol::system::SystemReport;

use std::path::{Path, PathBuf};

impl Runtime {
    /// A SQLite snapshot plus the two standard data roots, without the backup folder.
    pub async fn migrate(&self, destination: Option<PathBuf>) -> Result<PathBuf> {
        crate::backup::archive::export(
            self.paths(),
            &self.launcher.state,
            &self.state_db,
            destination,
        )
        .await
    }

    /// The machine as the core found it at start.
    pub fn platform(&self) -> Platform {
        self.launcher.platform
    }

    /// Samples the process and measures the records; meant for a view refreshed every
    /// few seconds, not for every frame.
    pub async fn system_report(&self) -> Result<SystemReport> {
        let (threads, messages) = self.launcher.state.counts().await?;
        let wal = |suffix: &str| {
            let mut name = self.state_db.clone().into_os_string();
            name.push(suffix);
            usage::disk_bytes(Path::new(&name))
        };
        let paths = &self.launcher.paths;
        let (process, children) = usage::process_tree();
        Ok(SystemReport {
            process,
            children,
            database_bytes: usage::disk_bytes(&self.state_db),
            wal_bytes: wal("-wal") + wal("-shm"),
            artifacts_bytes: usage::disk_bytes(&paths.artifacts_dir()),
            logs_bytes: usage::disk_bytes(&paths.logs_dir()),
            threads,
            messages,
        })
    }

    /// Empties the log files and deletes the ones set aside; answers with the bytes freed.
    /// The open files are cut to nothing rather than deleted, so the running loggers keep
    /// writing to them.
    pub fn clear_logs(&self) -> Result<u64> {
        let directory = self.launcher.paths.logs_dir();
        let entries = match std::fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(error) => return Err(error.into()),
        };
        let mut freed = 0;
        for entry in entries {
            let entry = entry?;
            // A link planted in the folder is left alone; the loggers never follow one.
            let metadata = std::fs::symlink_metadata(entry.path())?;
            if !metadata.is_file() {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.ends_with(".log") {
                let mut options = std::fs::OpenOptions::new();
                options.write(true);
                crate::init::files::open_no_follow(&mut options, &entry.path())?.set_len(0)?;
            } else if name.ends_with(".log.1") {
                std::fs::remove_file(entry.path())?;
            } else {
                continue;
            }
            freed += metadata.len();
        }
        Ok(freed)
    }

    pub fn paths(&self) -> &Paths {
        &self.launcher.paths
    }
}
