//! The machine: its platform, paths and resource use, and the archive of the data.

use crate::platform::Platform;

use crate::runtime::Runtime;

use crate::{
    init::paths::Paths,
    platform::usage::{self},
};

use anyhow::Result;

pub use dusk_protocol::system::SystemReport;
use dusk_protocol::system::{PermissionKind, PermissionsReport};

/// The long side of the picture a Screen Recording test answers with: enough to see it
/// is the screen, too small to read.
#[cfg(any(target_os = "macos", target_os = "linux"))]
const PERMISSION_TEST_EDGE: u32 = 480;

use std::path::{Path, PathBuf};

impl Runtime {
    /// Aggregate the persisted database and this process's temporary chats.
    pub async fn usage_report(
        &self,
        since_ms: i64,
    ) -> Result<Vec<dusk_protocol::system::UsageBucket>> {
        use std::collections::btree_map::{BTreeMap, Entry};
        let mut days = BTreeMap::new();
        for state in self.states() {
            for row in state.usage_buckets(since_ms).await? {
                match days.entry((row.day_ms, row.provider.clone(), row.model.clone())) {
                    Entry::Vacant(entry) => {
                        entry.insert(row);
                    }
                    Entry::Occupied(mut entry) => {
                        let total = entry.get_mut();
                        total.calls += row.calls;
                        total.prompt_tokens += row.prompt_tokens;
                        total.completion_tokens += row.completion_tokens;
                        total.cost_micro_usd += row.cost_micro_usd;
                        total.unpriced_calls += row.unpriced_calls;
                    }
                }
            }
        }
        Ok(days.into_values().collect())
    }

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

    /// What is switched on that a permission of the system stands behind.
    async fn permission_needs(&self) -> Result<crate::platform::permissions::Needs> {
        let config = self.config().current();
        let screen = self.tool_kinds()?.into_iter().any(|(name, kind, _)| {
            kind == crate::tools::ToolKind::Computer
                && config.mode_tool_enabled(config.mode(), &name, kind)
        });
        let projects = self.launcher.state.shown_projects().await?;
        Ok(crate::platform::permissions::Needs {
            screen,
            microphone: config.voice().stt.is_some(),
            notifications: config.notifications(),
            folders: projects.into_iter().map(|project| project.dir).collect(),
        })
    }

    /// What the operating system lets the app do, read now. The system's calls block, the
    /// notification center for up to a second, so they run off the async threads.
    pub async fn permissions_report(&self) -> Result<PermissionsReport> {
        use crate::platform::permissions;
        let needs = self.permission_needs().await?;
        Ok(
            tokio::task::spawn_blocking(move || permissions::report(permissions::system(), &needs))
                .await?,
        )
    }

    /// Asks the system for a permission, by its prompt or its settings, and reads the
    /// list again.
    pub async fn ask_permission(&self, kind: PermissionKind) -> Result<PermissionsReport> {
        use crate::platform::permissions;
        tokio::task::spawn_blocking(move || permissions::ask(permissions::system(), kind))
            .await??;
        self.permissions_report().await
    }

    /// Opens the system's settings at a permission and reads the list again.
    pub async fn open_permission_settings(
        &self,
        kind: PermissionKind,
    ) -> Result<PermissionsReport> {
        use crate::platform::permissions;
        tokio::task::spawn_blocking(move || {
            permissions::open_settings(permissions::system(), kind)
        })
        .await??;
        self.permissions_report().await
    }

    /// Tries a permission for real: Screen Recording gives a small PNG of the main
    /// display. The others are tested where they are used, in the client.
    pub async fn test_permission(&self, kind: PermissionKind) -> Result<Vec<u8>> {
        anyhow::ensure!(
            kind == PermissionKind::ScreenRecording,
            "{} is tested in the app that uses it",
            kind.title()
        );
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        return tokio::task::spawn_blocking(|| {
            crate::tools::screen_access::thumbnail(PERMISSION_TEST_EDGE)
        })
        .await?;
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        anyhow::bail!("this system has no screenshots")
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
