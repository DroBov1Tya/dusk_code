use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow, ensure};

const CONFIG_ROOT: &str = ".config/duskcode";
const CONFIG_FILE: &str = "config.yml";
/// Everything that tells the agents how to work; the rest of the config folder is settings
/// and records.
const RULES_DIR: &str = "rules";
const PROMPTS_DIR: &str = "prompts";
/// Where MAIN.md was before modes; moved into `modes/` at start.
const LEGACY_MAIN_PROMPT: &str = "MAIN.md";
const MODES_DIR: &str = "modes";
const COMPACT_PROMPT: &str = "COMPACT.md";
const FORK_PROMPT: &str = "FORK.md";
const SKILLS_DIR: &str = "skills";
const AGENTS_DIR: &str = "agents";
/// Holds the database; the name is the one the user chose.
const RECORDS_DIR: &str = "session";
const STATE_DB: &str = "state.db";
const WORKSPACE_ROOT: &str = "Documents/duskcode";
const MAX_FOLDER_NAME: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    config_root: PathBuf,
    workspace_root: PathBuf,
    /// Where what is installed lives: the models of speech, which are large.
    data_root: PathBuf,
    /// Set for temporary chats: their pictures and sounds go here, not among the records.
    artifacts: Option<PathBuf>,
    /// Whether the secrets may go to the system keychain: only for the layout under `$HOME`
    /// a client starts with, never for one made with `new` (tests, evals).
    keychain: bool,
}

impl Paths {
    /// The standard layout under `$HOME`.
    pub fn from_home() -> Result<Self> {
        let home = std::env::var_os("HOME").ok_or_else(|| anyhow!("HOME is not set"))?;
        let home = PathBuf::from(home);
        ensure!(home.is_absolute(), "HOME must be an absolute path");
        let mut paths = Self::new(home.join(CONFIG_ROOT), home.join(WORKSPACE_ROOT));
        paths.data_root = crate::release::resources::data_root()?;
        paths.keychain = true;
        Ok(paths)
    }

    /// The same layout under other roots, e.g. for tests. Its secrets never go to the
    /// system keychain.
    pub fn new(config_root: impl Into<PathBuf>, workspace_root: impl Into<PathBuf>) -> Self {
        let config_root = config_root.into();
        Self {
            data_root: config_root.join("data"),
            artifacts: None,
            keychain: false,
            config_root,
            workspace_root: workspace_root.into(),
        }
    }

    pub fn config_root(&self) -> &Path {
        &self.config_root
    }

    /// Whether the secrets of this layout may go to the system keychain (see `secrets::open`).
    pub fn may_use_keychain(&self) -> bool {
        self.keychain
    }

    /// The same layout as `from_home` would mark it, for a test of who gets the keychain.
    #[cfg(test)]
    pub fn with_keychain(mut self) -> Self {
        self.keychain = true;
        self
    }

    /// The speech models installed on this machine.
    pub fn voice_root(&self) -> PathBuf {
        self.data_root.join("voice")
    }

    /// The programs the Workshop's release connectors run, one folder per connector.
    pub fn connectors_root(&self) -> PathBuf {
        self.data_root.join("connectors")
    }

    pub fn rules_root(&self) -> PathBuf {
        self.config_root.join(RULES_DIR)
    }

    fn prompts_dir(&self) -> PathBuf {
        self.rules_root().join(PROMPTS_DIR)
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_root.join(CONFIG_FILE)
    }

    /// The prompt of every mode, one file each.
    pub fn modes_dir(&self) -> PathBuf {
        self.rules_root().join(MODES_DIR)
    }

    /// MAIN mode's prompt, which the general agent works with too.
    pub fn main_prompt(&self) -> PathBuf {
        crate::catalog::modes::Modes::new(&self.modes_dir()).file(crate::catalog::modes::MAIN)
    }

    pub fn legacy_main_prompt(&self) -> PathBuf {
        self.config_root.join(LEGACY_MAIN_PROMPT)
    }

    /// How to summarize a thread when its context is compacted.
    pub fn compact_prompt(&self) -> PathBuf {
        self.prompts_dir().join(COMPACT_PROMPT)
    }

    /// How to describe a thread for /fork, so a new one can go on from it.
    pub fn fork_prompt(&self) -> PathBuf {
        self.prompts_dir().join(FORK_PROMPT)
    }

    /// Tokens of the MCP servers signed in to; inside the folder tools may not touch.
    pub fn mcp_tokens_dir(&self) -> PathBuf {
        self.config_root.join("mcp-auth")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.config_root.join("logs")
    }

    pub fn skills_dir(&self) -> PathBuf {
        self.rules_root().join(SKILLS_DIR)
    }

    pub fn agents_dir(&self) -> PathBuf {
        self.rules_root().join(AGENTS_DIR)
    }

    pub fn records_dir(&self) -> PathBuf {
        self.config_root.join(RECORDS_DIR)
    }

    pub fn state_db(&self) -> PathBuf {
        self.records_dir().join(STATE_DB)
    }

    pub fn artifacts_dir(&self) -> PathBuf {
        match &self.artifacts {
            Some(artifacts) => artifacts.clone(),
            None => self.records_dir().join("artifacts"),
        }
    }

    /// The same prompts, skills and agents, with everything a chat writes under `root`
    /// instead: its folder and its artifacts. For chats that leave nothing behind.
    pub fn temporary(&self, root: &Path) -> Self {
        Self {
            workspace_root: root.join("chats"),
            artifacts: Some(root.join("artifacts")),
            ..self.clone()
        }
    }

    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    /// Thread IDs are caller-assigned, so only plain folder names are accepted:
    /// nothing like `..` or `a/b` can lead outside the workspace root.
    /// A folder under the workspace root, given as plain names joined by `/`.
    pub fn workspace_folder(&self, folder: &str) -> Result<PathBuf> {
        ensure!(
            folder.split('/').all(is_plain_folder_name),
            "thread folder is not a valid folder path"
        );
        Ok(self.workspace_root.join(folder))
    }

    /// Where a thread's files were before folders were named by date.
    pub fn thread_workspace(&self, thread_id: &str) -> Result<PathBuf> {
        ensure!(
            is_plain_folder_name(thread_id),
            "thread ID is not a valid folder name"
        );
        Ok(self.workspace_root.join(thread_id))
    }
}

pub fn is_plain_folder_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_FOLDER_NAME
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// A leading `~/` as people write it; the rest stays as typed. `None` when the path needs
/// the home folder and HOME is not set or not absolute.
pub fn home_path(path: &str) -> Option<PathBuf> {
    match path.strip_prefix("~/") {
        Some(rest) => Some(home()?.join(rest)),
        None => Some(PathBuf::from(path)),
    }
}

/// `home_path`, or the path as typed when it has no home folder to use.
pub fn expand_home(path: &str) -> PathBuf {
    home_path(path).unwrap_or_else(|| PathBuf::from(path))
}

/// The config folder of the standard install, `~/.config/duskcode` in the home folder of the
/// account the process runs as. On Unix that home is the account's own, not `$HOME`: a run
/// with a throwaway HOME is not the standard install, and the keychain, which belongs to the
/// account, must not take it for one. `None` when there is no such home.
pub fn standard_config_root() -> Option<PathBuf> {
    account_home().map(|home| home.join(CONFIG_ROOT))
}

#[cfg(unix)]
fn account_home() -> Option<PathBuf> {
    use std::{ffi::CStr, os::unix::ffi::OsStrExt};
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut found: *mut libc::passwd = std::ptr::null_mut();
    let mut buffer = vec![0 as libc::c_char; 16 * 1024];
    // SAFETY: every pointer is to memory of this frame that outlives the call; the buffer's
    // length is given, and `found` is set only to `entry`, whose strings live in `buffer`.
    let status = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            &mut entry,
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut found,
        )
    };
    if status != 0 || found.is_null() || entry.pw_dir.is_null() {
        return None;
    }
    // SAFETY: `pw_dir` is a NUL-terminated string inside `buffer`, checked not null above.
    let dir = unsafe { CStr::from_ptr(entry.pw_dir) };
    let home = PathBuf::from(std::ffi::OsStr::from_bytes(dir.to_bytes()));
    home.is_absolute().then_some(home)
}

#[cfg(not(unix))]
fn account_home() -> Option<PathBuf> {
    home()
}

/// HOME when it is an absolute path, as `Paths::from_home` requires; a relative one would
/// resolve against whatever folder the process is in.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths() -> Paths {
        Paths::new(
            "/home/user/.config/duskcode",
            "/home/user/Documents/duskcode",
        )
    }

    #[test]
    fn thread_workspace_stays_inside_its_root() {
        let paths = paths();
        for name in ["", ".", "..", "../x", "a/b", "/etc", "a b", &"x".repeat(65)] {
            assert!(paths.thread_workspace(name).is_err(), "{name:?}");
        }
        for folder in ["", "a//b", "a/../b", "/a", "a/", "03_11_2026/agents/.."] {
            assert!(paths.workspace_folder(folder).is_err(), "{folder:?}");
        }
        assert!(paths.workspace_folder("03_11_2026-1/agents/x").is_ok());
    }
}
