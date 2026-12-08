//! Notes for the user from a start, each said once ever: a file in the records folder
//! keeps that it was said.

use dusk_protocol::config::ApprovalPolicy;
use reqwest::Url;
use tracing::warn;

use crate::{
    config::{BalanceApi, Config, ProviderConfig},
    init::paths::Paths,
    runtime::Runtime,
};

/// Kept once the note on the sandbox was said.
const SANDBOX_SAID: &str = "sandbox-notice";
const SANDBOX: &str = "Commands are no longer confined by Dusk Code itself. Your approval \
    mode is Sandbox, which asks before each command until the Sandbox plugin confines \
    them: install it under Plugins, Workshop.";

/// Kept once the note on NanoGPT's balance was said.
const NANOGPT_SAID: &str = "nanogpt-notice";
const NANOGPT: &str = "NanoGPT keeps working, but its balance and usage limits now come \
    from the NanoGPT plugin: install it under Plugins, Workshop.";

/// The notes this start has, after the plugins were read: the sandbox's while the config
/// still chooses Sandbox and no plugin confines commands, and NanoGPT's while a NanoGPT
/// provider has no plugin to read its account.
pub(super) fn at_start(paths: &Paths, config: &Config) -> Vec<String> {
    let mut notices = Vec::new();
    if config.approvals() == ApprovalPolicy::Sandbox && config.command_wrapper().is_none() {
        say_once(paths, SANDBOX_SAID, SANDBOX, &mut notices);
    }
    let unread_nanogpt = config.all_providers().values().any(|provider| {
        was_nanogpt(provider) && crate::providers::plugged::account_kind(provider).is_none()
    });
    if unread_nanogpt {
        say_once(paths, NANOGPT_SAID, NANOGPT, &mut notices);
    }
    notices
}

/// A provider whose balance and usage the core read itself before the NanoGPT plugin.
fn was_nanogpt(provider: &ProviderConfig) -> bool {
    let host = Url::parse(&provider.base_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned));
    provider.balance == Some(BalanceApi::Nanogpt)
        || matches!(host.as_deref(), Some("nano-gpt.com" | "api.nano-gpt.com"))
}

fn say_once(paths: &Paths, said: &str, notice: &str, notices: &mut Vec<String>) {
    let said = paths.records_dir().join(said);
    if said.exists() {
        return;
    }
    notices.push(notice.to_owned());
    let kept =
        std::fs::create_dir_all(paths.records_dir()).and_then(|()| std::fs::write(&said, ""));
    if let Err(error) = kept {
        warn!("cannot keep that a note was said: {error}");
    }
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

    #[test]
    fn a_nanogpt_provider_is_told_once_where_its_balance_went() {
        let paths = crate::testing::temp_paths("notices-nanogpt");
        let other =
            Config::parse(b"providers:\n  local:\n    base_url: http://127.0.0.1:1/v1\n").unwrap();
        assert!(at_start(&paths, &other).is_empty());
        // Saved before the plugin: the key and the address load as they are.
        let config = Config::parse(
            b"providers:\n  nano:\n    base_url: https://nano-gpt.com/api/v1\n    \
              api_key: k\n    balance: nanogpt\n",
        )
        .unwrap();
        let nano = &config.all_providers()["nano"];
        assert_eq!(nano.api_key.0, "k");
        assert_eq!(crate::providers::balance::api(nano), None);
        assert_eq!(at_start(&paths, &config), [NANOGPT]);
        assert!(at_start(&paths, &config).is_empty(), "said once");
    }
}
