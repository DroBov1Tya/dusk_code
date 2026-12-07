//! Commands confined by a plugin. The core confines no command itself: a plugin that
//! names a `command_wrapper` program (the Workshop's Sandbox) is handed every command a
//! confinement applies to, as
//!
//! ```text
//! <wrapper> --policy <json> -- sh -c <command>
//! ```
//!
//! in the command's folder, with its environment, outside the plugin's own sandbox. The
//! program confines itself as the policy says and then runs the rest of the line in its
//! place, so the core keeps the process group, the output and the timeout as for any
//! command. Without such a plugin commands run unconfined.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;
use tokio::process::Command;

use crate::platform::temp_folders;

/// Where a confined command may write, as the thread's mode and scope say; the wrapper
/// reads it as JSON. Reading stays open everywhere but `hidden`, and so does the network.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandPolicy {
    /// Folders it may write in, with everything under them; `/` is anywhere.
    pub writable: Vec<PathBuf>,
    /// Folders closed to writing inside a writable one; a folder of `writable` under one
    /// of them stays open.
    pub read_only: Vec<PathBuf>,
    /// Folders it may neither read nor write: the config folder, where the keys are.
    pub hidden: Vec<PathBuf>,
}

impl CommandPolicy {
    /// The working directory, the thread's workspace and the temporary folders open;
    /// the protected folder closed.
    pub fn around(cwd: &Path, workspace: &Path, protected: Option<&Path>) -> Self {
        let mut writable = vec![cwd.to_path_buf(), workspace.to_path_buf()];
        writable.extend(temp_folders());
        writable.dedup();
        Self {
            writable,
            read_only: Vec::new(),
            hidden: protected.map(Path::to_path_buf).into_iter().collect(),
        }
    }

    /// Everything as an unconfined command has it, but no write under `closed`; the
    /// folders of `open` stay writable even inside one. `None` on Linux, where Landlock
    /// grants and never denies, so no wrapper can close a folder inside an open one.
    pub fn guard(closed: Vec<PathBuf>, open: Vec<PathBuf>) -> Option<Self> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let mut writable = vec![PathBuf::from("/")];
        writable.extend(open);
        Some(Self {
            writable,
            read_only: closed,
            hidden: Vec::new(),
        })
    }
}

/// A command's policy with the plugin's program that keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confined {
    /// The wrapper and its own arguments, `./` resolved to the plugin's folder.
    wrapper: Vec<String>,
    policy: CommandPolicy,
}

impl Confined {
    /// `None` without a wrapper or without a policy: the command runs unconfined.
    pub fn new(wrapper: Option<&[String]>, policy: Option<CommandPolicy>) -> Option<Self> {
        let wrapper = wrapper.filter(|words| !words.is_empty())?;
        Some(Self {
            wrapper: wrapper.to_vec(),
            policy: policy?,
        })
    }

    /// `sh -c command` started through the wrapper.
    pub fn shell(&self, command: &str) -> Result<Command> {
        let (program, own) = self.wrapper.split_first().context("no command wrapper")?;
        let policy = serde_json::to_string(&self.policy)?;
        let mut wrapped = Command::new(program);
        wrapped
            .args(own)
            .arg("--policy")
            .arg(policy)
            .args(["--", "sh", "-c", command]);
        Ok(wrapped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrapper() -> Vec<String> {
        vec!["/plugins/sandbox/bin/sandbox".into(), "--quiet".into()]
    }

    #[test]
    fn a_command_is_confined_only_with_a_wrapper_and_a_policy() {
        let policy = CommandPolicy::around(Path::new("/p"), Path::new("/w"), None);
        assert!(Confined::new(None, Some(policy.clone())).is_none());
        assert!(Confined::new(Some(&[]), Some(policy.clone())).is_none());
        assert!(Confined::new(Some(&wrapper()), None).is_none());
        assert!(Confined::new(Some(&wrapper()), Some(policy)).is_some());
    }

    /// The line the wrapper gets: its own words, the policy as JSON, then the command.
    #[test]
    fn the_wrapper_gets_the_policy_and_the_command_after_its_own_words() {
        let policy = CommandPolicy::around(Path::new("/p"), Path::new("/w"), Some(Path::new("/c")));
        let confined = Confined::new(Some(&wrapper()), Some(policy.clone())).unwrap();
        let command = confined.shell("echo 'hi there'").unwrap();
        let std = command.as_std();
        assert_eq!(std.get_program(), "/plugins/sandbox/bin/sandbox");
        let words: Vec<String> = std
            .get_args()
            .map(|word| word.to_string_lossy().into_owned())
            .collect();
        assert_eq!(words[..2], ["--quiet", "--policy"]);
        assert_eq!(words[3..], ["--", "sh", "-c", "echo 'hi there'"]);
        let sent: serde_json::Value = serde_json::from_str(&words[2]).unwrap();
        assert_eq!(sent["writable"][0], "/p");
        assert_eq!(sent["writable"][1], "/w");
        assert_eq!(sent["read_only"], serde_json::json!([]));
        assert_eq!(sent["hidden"], serde_json::json!(["/c"]));
    }

    /// A team member's guard: everywhere writable but the closed checkouts, its own
    /// worktree open again inside them. Only where a wrapper can deny inside an open folder.
    #[test]
    fn a_guard_closes_the_checkouts_and_reopens_the_own_worktree() {
        let guard = CommandPolicy::guard(vec!["/main".into()], vec!["/main/wt".into()]);
        if !cfg!(target_os = "macos") {
            assert!(guard.is_none());
            return;
        }
        let guard = guard.unwrap();
        assert_eq!(
            guard.writable,
            [PathBuf::from("/"), PathBuf::from("/main/wt")]
        );
        assert_eq!(guard.read_only, [PathBuf::from("/main")]);
        assert!(guard.hidden.is_empty());
    }
}
