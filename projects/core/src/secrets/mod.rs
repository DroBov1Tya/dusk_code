//! Secrets in the system keychain: macOS Keychain, the Secret Service on Linux, the
//! Credential Manager on Windows. A secret has a name and a text value; the names are
//! `provider/<name>` for a provider's API key and `huggingface` for the Hugging Face
//! token. All of them live in one keychain item, the vault, so the user is asked once; on
//! macOS the vault is kept by the system's `security` tool, so an update is not asked again.
//! Without a keychain nothing is stored here, and the provider keys stay in the private
//! config file as they were. Only the standard install uses the keychain (see `open`); a
//! test build never does.

use std::sync::Arc;

use anyhow::{Result, ensure};

use crate::init::paths::Paths;

pub use dusk_protocol::config::HUGGINGFACE;

mod forget;
mod keychain;
#[cfg(test)]
mod memory;
#[cfg(target_os = "macos")]
mod security_tool;
mod vault;

pub use forget::forget_all;
use keychain::Keychain;
#[cfg(test)]
pub use memory::MemoryStore;

const MAX_NAME: usize = 200;

/// Where the secrets of the config folder of `paths` are kept: the system keychain for the
/// standard install (see `keychain::service`), otherwise none, and its provider keys stay in
/// its config file.
#[cfg(not(test))]
pub fn open(paths: &Paths) -> Option<Arc<dyn SecretStore>> {
    keychain::service(paths).and_then(|service| Keychain::open(paths.config_root(), service))
}

/// In a test build, never the keychain: a store in memory, one per config folder, so a
/// runtime started again over the same folder finds its keys as it would in the keychain.
#[cfg(test)]
pub fn open(paths: &Paths) -> Option<Arc<dyn SecretStore>> {
    Some(memory::for_folder(paths.config_root()))
}

/// Whether the install of `paths` keeps its keys in its config file by design, never in
/// a keychain: an install outside the standard folder that did not ask for one.
pub fn kept_in_config(paths: &Paths) -> bool {
    keychain::service(paths).is_none()
}

pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<String>>;
    fn set(&self, name: &str, value: &str) -> Result<()>;
    /// A secret that is not there is already deleted.
    fn delete(&self, name: &str) -> Result<()>;
    /// Forgets what was read, so the next `get` asks the keychain again: another process may
    /// have changed a secret since.
    fn refresh(&self) {}
}

/// The name a provider's API key is kept under.
pub fn provider_key(provider: &str) -> String {
    format!("provider/{provider}")
}

fn check_name(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty() && name.len() <= MAX_NAME && !name.chars().any(char::is_control),
        "a secret's name is up to {MAX_NAME} characters, without control characters"
    );
    Ok(())
}

/// The read-only count of duskcode's items in the login keychain, for tests that prove they
/// add none. It reads only the items' attributes, never a secret.
#[cfg(test)]
pub(crate) mod keychain_guard {
    /// How many items of a `duskcode` service the login keychain has; `None` off macOS or
    /// when the `security` tool cannot list them, and the guard is then skipped.
    pub fn count() -> Option<usize> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let output = std::process::Command::new("/usr/bin/security")
            .arg("dump-keychain")
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        Some(
            text.lines()
                .filter(|line| line.contains("\"svce\"<blob>=\"duskcode"))
                .count(),
        )
    }

    /// Fails when the keychain has more duskcode items than `before` counted.
    pub fn assert_no_growth(before: Option<usize>) {
        let (Some(before), Some(after)) = (before, count()) else {
            return;
        };
        assert!(
            after <= before,
            "the login keychain gained duskcode items: {before} before, {after} after"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_without_text_or_with_control_characters_is_refused() {
        assert!(check_name("").is_err());
        assert!(check_name("a\nb").is_err());
        assert!(check_name(&"x".repeat(MAX_NAME + 1)).is_err());
        assert!(check_name("provider/main").is_ok());
    }

    /// Only the account's standard folder, in a layout a client made from HOME, goes to the
    /// keychain; nothing here asks the keychain itself.
    #[test]
    fn only_the_standard_install_is_given_a_keychain_service() {
        let temporary = crate::testing::temp_dir("secrets-service");
        let other = Paths::new(temporary.join("config"), temporary.join("work"));
        assert_eq!(keychain::service(&other), None);
        assert_eq!(keychain::service(&other.with_keychain()), None);
        if let Some(standard) = crate::init::paths::standard_config_root() {
            let made_by_a_test = Paths::new(&standard, temporary.join("work"));
            assert_eq!(keychain::service(&made_by_a_test), None);
            assert_eq!(
                keychain::service(&made_by_a_test.with_keychain()).as_deref(),
                Some("duskcode")
            );
        }
    }

    /// A test build keeps every secret in memory, one store per folder, and a runtime over a
    /// folder leaves the login keychain as it was.
    #[tokio::test]
    async fn a_test_build_keeps_secrets_in_memory_and_leaves_the_keychain_alone() {
        let before = keychain_guard::count();
        let root = crate::testing::temp_dir("secrets-memory");
        let paths = Paths::new(root.join("config"), root.join("work"));
        let store = open(&paths).expect("a store");
        store.set(HUGGINGFACE, "hf_value").unwrap();
        assert_eq!(
            open(&paths).unwrap().get(HUGGINGFACE).unwrap().as_deref(),
            Some("hf_value")
        );
        let elsewhere = crate::testing::temp_paths("secrets-memory-other");
        assert_eq!(open(&elsewhere).unwrap().get(HUGGINGFACE).unwrap(), None);
        assert!(forget_all(&paths).is_ok());

        let runtime = crate::runtime::Runtime::start(paths, Some(root.join("state.db")))
            .await
            .unwrap();
        runtime.set_secret(HUGGINGFACE, "hf_other").await.unwrap();
        let yaml = "providers:\n  guard:\n    kind: openai_compatible\n    base_url: 'http://127.0.0.1:9/v1'\n    api_key: 'sk-guard'\n";
        let provider = crate::config::Config::parse(yaml.as_bytes())
            .unwrap()
            .providers()["guard"]
            .clone();
        runtime
            .config()
            .update(|config| config.set_provider("guard".to_owned(), provider))
            .unwrap();
        assert_eq!(
            store.get(&provider_key("guard")).unwrap().as_deref(),
            Some("sk-guard")
        );
        runtime.delete_secret(HUGGINGFACE).await.unwrap();
        runtime.shutdown().await;
        keychain_guard::assert_no_growth(before);
    }

    /// Needs a keychain and may ask the user to allow it, so it runs only on request:
    /// `DUSK_KEYCHAIN_TEST=1 cargo test -p dusk_core keychain_round_trip -- --ignored`. It
    /// deletes what it made.
    #[test]
    #[ignore]
    fn keychain_round_trip() {
        if std::env::var_os("DUSK_KEYCHAIN_TEST").is_none() {
            return;
        }
        let store = Keychain::open(
            std::path::Path::new("/nonexistent/duskcode-test"),
            "duskcode-test-round-trip".to_owned(),
        )
        .expect("a keychain");
        let name = "test/round-trip";
        store.set(name, "value").unwrap();
        assert_eq!(store.get(name).unwrap().as_deref(), Some("value"));
        store.delete(name).unwrap();
        assert_eq!(store.get(name).unwrap(), None);
        Keychain::erase(
            std::path::Path::new("/nonexistent/duskcode-test"),
            "duskcode-test-round-trip".to_owned(),
        )
        .unwrap();
    }
}
