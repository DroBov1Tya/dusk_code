//! Notes for the user from a start, each said once ever: a file in the records folder
//! keeps that it was said.

use dusk_protocol::config::ApprovalPolicy;
use tracing::warn;

use crate::{config::Config, init::paths::Paths, runtime::Runtime};

/// Kept once the note on the sandbox was said.
const SANDBOX_SAID: &str = "sandbox-notice";
const SANDBOX: &str = "Commands are no longer confined by Dusk Code itself. Your approval \
    mode is Sandbox, which asks before each command until the Sandbox plugin confines \
    them: install it under Plugins, Workshop.";

/// The notes this start has, after the plugins were read: the sandbox's while the config
/// still chooses Sandbox and no plugin confines commands.
pub(super) fn at_start(paths: &Paths, config: &Config) -> Vec<String> {
    let mut notices = Vec::new();
    if config.approvals() == ApprovalPolicy::Sandbox && config.command_wrapper().is_none() {
        let said = paths.records_dir().join(SANDBOX_SAID);
        if !said.exists() {
            notices.push(SANDBOX.to_owned());
            let kept = std::fs::create_dir_all(paths.records_dir())
                .and_then(|()| std::fs::write(&said, ""));
            if let Err(error) = kept {
                warn!("cannot keep that the sandbox note was said: {error}");
            }
        }
    }
    notices
}

impl Runtime {
    /// What this start has to tell the user once.
    pub fn notices(&self) -> &[String] {
        &self.notices
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Plugged;

    #[test]
    fn the_sandbox_note_is_said_once_and_only_without_a_wrapper() {
        let paths = crate::testing::temp_paths("notices");
        let mut config = Config::parse(b"{}\n").unwrap();
        assert!(
            at_start(&paths, &config).is_empty(),
            "Ask has nothing to say"
        );
        config.set_approvals(ApprovalPolicy::Sandbox);
        let wrapped = Plugged {
            command_wrapper: Some(vec!["/p/bin/sandbox".into()]),
            ..Plugged::default()
        };
        let mut with_plugin = config.clone();
        with_plugin.set_plugged(wrapped);
        assert!(at_start(&paths, &with_plugin).is_empty());
        assert_eq!(at_start(&paths, &config), [SANDBOX]);
        assert!(at_start(&paths, &config).is_empty(), "said once");
    }
}
